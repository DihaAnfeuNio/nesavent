use laravel::db::{self, col};
use laravel::errors::Status;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;

use crate::events::TicketCheckedIn;
use crate::services::db_tx::{format_db_timestamp, with_write_tx};
use crate::services::ticket_crypto::{QrVerifyError, verify_qr_payload};

#[derive(Clone, Debug)]
pub enum CheckInInput {
    QrPayload(String),
    ManualCode(String),
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckedInTicketInfo {
    pub id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub tier_name: String,
    pub checked_in_at: String,
}

#[derive(Clone, Debug)]
pub enum CheckInOutcome {
    CheckedIn(CheckedInTicketInfo),
    AlreadyCheckedIn(CheckedInTicketInfo),
    TicketCancelled,
    InvalidSignature,
    WrongEvent,
    NotFound,
    EventUnavailable,
}

impl CheckInOutcome {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::CheckedIn(_) => "checked_in",
            Self::AlreadyCheckedIn(_) => "already_checked_in",
            Self::TicketCancelled => "ticket_cancelled",
            Self::InvalidSignature => "invalid_signature",
            Self::WrongEvent => "wrong_event",
            Self::NotFound => "not_found",
            Self::EventUnavailable => "event_unavailable",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::CheckedIn(t) => format!("Check-in berhasil untuk {} ({}).", t.attendee_name, t.ticket_code),
            Self::AlreadyCheckedIn(t) => format!(
                "Tiket {} ({}) sudah pernah melakukan check-in pada {}.",
                t.ticket_code, t.attendee_name, t.checked_in_at
            ),
            Self::TicketCancelled => "Tiket ini sudah dibatalkan dan tidak berlaku.".to_string(),
            Self::InvalidSignature => "Tanda tangan QR tidak valid atau tiket palsu.".to_string(),
            Self::WrongEvent => "QR tiket ini milik event lain, bukan event ini.".to_string(),
            Self::NotFound => "Kode tiket tidak ditemukan pada daftar peserta event ini.".to_string(),
            Self::EventUnavailable => "Check-in tidak tersedia karena event dibatalkan atau masih draf.".to_string(),
        }
    }

    pub fn ticket(&self) -> Option<&CheckedInTicketInfo> {
        match self {
            Self::CheckedIn(t) | Self::AlreadyCheckedIn(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error, Status)]
pub enum CheckInError {
    #[error("{0}")]
    #[status(403)]
    Forbidden(String),

    #[error("{0}")]
    #[status(404)]
    NotFound(String),

    #[error("Terjadi kesalahan pada server saat memverifikasi tiket.")]
    Internal(String),
}

impl From<laravel::Error> for CheckInError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

/// Atomically verifies a scanned QR payload or manual ticket code and records check-in inside
/// a write transaction with row-level locking on PostgreSQL and busy-retry on SQLite.
pub async fn verify_and_check_in(
    app_key: &[u8],
    staff_user_id: i64,
    event_id: i64,
    input: CheckInInput,
    now: Timestamp,
) -> Result<CheckInOutcome, CheckInError> {
    verify_and_check_in_with_scanned_at(app_key, staff_user_id, event_id, input, now, None).await
}

/// Variant of `verify_and_check_in` accepting an optional offline `scanned_at` timestamp.
/// Preserves earliest existing `checked_in_at` on duplicate sync and clamps future timestamps to `now`.
pub async fn verify_and_check_in_with_scanned_at(
    app_key: &[u8],
    staff_user_id: i64,
    event_id: i64,
    input: CheckInInput,
    now: Timestamp,
    scanned_at: Option<Timestamp>,
) -> Result<CheckInOutcome, CheckInError> {
    let key = app_key.to_vec();
    let thirty_days_ago = now.minus(30.days());

    let (outcome, broadcast_stats) =
        with_write_tx::<(CheckInOutcome, Option<(i64, i64)>), CheckInError, _, _>(|| {
            let key = key.clone();
            let input = input.clone();
            async move {
                #[derive(db::FromRow)]
                struct EventOrgRow {
                    ev_status: String,
                    org_id: i64,
                    org_user_id: i64,
                    org_status: String,
                }

                let ev_row: Option<EventOrgRow> = db::query!(
                    "SELECT e.status AS ev_status, o.id AS org_id, o.user_id AS org_user_id, o.status AS org_status \
                     FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
                     WHERE e.id = {event_id}"
                )
                .select_one_as()
                .await?;

                let Some(ev) = ev_row else {
                    return Err(CheckInError::NotFound("Event tidak ditemukan.".into()));
                };

                let has_staff_access = if ev.org_user_id == staff_user_id {
                    true
                } else {
                    db::table("organizer_members")
                        .filter(
                            col("organizer_id").eq(ev.org_id)
                                & col("user_id").eq(staff_user_id)
                                & col("role").is_in(["owner", "manager", "scanner_staff"]),
                        )
                        .exists()
                        .await?
                };
                if !has_staff_access || ev.org_status != "approved" {
                    return Err(CheckInError::Forbidden(
                        "Anda tidak memiliki izin check-in untuk event ini.".into(),
                    ));
                }
                if !matches!(ev.ev_status.as_str(), "published" | "closed") {
                    return Ok((CheckInOutcome::EventUnavailable, None));
                }

                let (ticket_code, is_qr_mode) = match input {
                    CheckInInput::QrPayload(payload) => match verify_qr_payload(&key, event_id, &payload) {
                        Ok(code) => (code, true),
                        Err(QrVerifyError::InvalidFormat) => return Ok((CheckInOutcome::InvalidSignature, None)),
                        Err(QrVerifyError::InvalidSignature) => {
                            let claimed_code = payload.trim().split('.').nth(1).unwrap_or_default();
                            if !claimed_code.is_empty() {
                                let other_event_id: Option<i64> = db::query!(
                                    "SELECT event_id FROM tickets WHERE UPPER(ticket_code) = UPPER({claimed_code})"
                                )
                                .scalar()
                                .await?;
                                if let Some(other_event_id) = other_event_id
                                    && other_event_id != event_id
                                    && verify_qr_payload(&key, other_event_id, &payload).is_ok()
                                {
                                    return Ok((CheckInOutcome::WrongEvent, None));
                                }
                            }
                            return Ok((CheckInOutcome::InvalidSignature, None));
                        }
                    },
                    CheckInInput::ManualCode(code) => {
                        let trimmed = code.trim().to_string();
                        if trimmed.is_empty() {
                            return Ok((CheckInOutcome::NotFound, None));
                        }
                        (trimmed, false)
                    }
                };

                #[derive(db::FromRow)]
                struct TicketRow {
                    id: i64,
                    event_id: i64,
                    ticket_tier_id: i64,
                    ticket_code: String,
                    attendee_name: String,
                    attendee_nim: Option<String>,
                    status: String,
                    checked_in_at: Option<Timestamp>,
                    created_at: Timestamp,
                }

                let row: Option<TicketRow> = db::table("tickets")
                    .select([
                        "id",
                        "event_id",
                        "ticket_tier_id",
                        "ticket_code",
                        "attendee_name",
                        "attendee_nim",
                        "status",
                        "checked_in_at",
                        "created_at",
                    ])
                    .filter(db::raw!("UPPER(ticket_code) = UPPER({ticket_code})"))
                    .lock_for_update()
                    .first()
                    .await?;

                let Some(ticket) = row else {
                    return Ok((CheckInOutcome::NotFound, None));
                };

                let tier_name: String = db::table("ticket_tiers")
                    .filter(col("id").eq(ticket.ticket_tier_id))
                    .value("name")
                    .await?
                    .unwrap_or_default();

                if ticket.event_id != event_id {
                    return Ok((
                        if is_qr_mode {
                            CheckInOutcome::WrongEvent
                        } else {
                            CheckInOutcome::NotFound
                        },
                        None,
                    ));
                }

                if ticket.status != "valid" {
                    return Ok((CheckInOutcome::TicketCancelled, None));
                }

                if let Some(checked_in_at) = ticket.checked_in_at {
                    return Ok((
                        CheckInOutcome::AlreadyCheckedIn(CheckedInTicketInfo {
                            id: ticket.id,
                            ticket_code: ticket.ticket_code,
                            attendee_name: ticket.attendee_name,
                            attendee_nim: ticket.attendee_nim,
                            tier_name,
                            checked_in_at: format_db_timestamp(checked_in_at),
                        }),
                        None,
                    ));
                }

                let min_allowed = ticket.created_at.max(thirty_days_ago).min(now);
                let effective_checked_in_ts = match scanned_at {
                    Some(ts) => ts.clamp(min_allowed, now),
                    None => now,
                };
                let checked_in_str = format_db_timestamp(effective_checked_in_ts);

                let ticket_id = ticket.id;
                let updated_rows = db::query!(
                    "UPDATE tickets SET checked_in_at = {effective_checked_in_ts}, checked_in_by = {staff_user_id}, updated_at = {now} \
                     WHERE id = {ticket_id} AND event_id = {event_id} AND status = 'valid' AND checked_in_at IS NULL"
                )
                .update()
                .await?;

                if updated_rows == 1 {
                    let total_valid = db::table("tickets")
                        .filter(col("event_id").eq(event_id) & col("status").eq("valid"))
                        .count()
                        .await? as i64;
                    let checked_in = db::table("tickets")
                        .filter(
                            col("event_id").eq(event_id)
                                & col("status").eq("valid")
                                & col("checked_in_at").is_not_null(),
                        )
                        .count()
                        .await? as i64;

                    return Ok((
                        CheckInOutcome::CheckedIn(CheckedInTicketInfo {
                            id: ticket_id,
                            ticket_code: ticket.ticket_code,
                            attendee_name: ticket.attendee_name,
                            attendee_nim: ticket.attendee_nim,
                            tier_name,
                            checked_in_at: checked_in_str,
                        }),
                        Some((total_valid, checked_in)),
                    ));
                }

                #[derive(db::FromRow)]
                struct LatestTicketRow {
                    status: String,
                    checked_in_at: Option<Timestamp>,
                }

                let latest: Option<LatestTicketRow> = db::query!(
                    "SELECT status, checked_in_at FROM tickets WHERE id = {ticket_id}"
                )
                .select_one_as()
                .await?;

                if let Some(latest) = latest {
                    if latest.status != "valid" {
                        return Ok((CheckInOutcome::TicketCancelled, None));
                    }
                    if let Some(ts) = latest.checked_in_at {
                        return Ok((
                            CheckInOutcome::AlreadyCheckedIn(CheckedInTicketInfo {
                                id: ticket_id,
                                ticket_code: ticket.ticket_code,
                                attendee_name: ticket.attendee_name,
                                attendee_nim: ticket.attendee_nim,
                                tier_name,
                                checked_in_at: format_db_timestamp(ts),
                            }),
                            None,
                        ));
                    }
                }

                Ok((CheckInOutcome::NotFound, None))
            }
        })
        .await?;

    if let (CheckInOutcome::CheckedIn(info), Some((total_valid, checked_in))) = (&outcome, broadcast_stats) {
        let remaining = (total_valid - checked_in).max(0);
        if let Err(err) = (TicketCheckedIn {
            event_id,
            ticket_id: info.id,
            ticket_code: info.ticket_code.clone(),
            attendee_name: info.attendee_name.clone(),
            checked_in_at: info.checked_in_at.clone(),
            total_valid,
            checked_in,
            remaining,
        })
        .dispatch()
        .await
        {
            laravel::report(err);
        }
    }

    Ok(outcome)
}
