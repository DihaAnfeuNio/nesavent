use laravel::db::sqlx;
use laravel::errors::Status;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;

use crate::events::TicketCheckedIn;
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};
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
/// SQLite `BEGIN IMMEDIATE` (or `SAVEPOINT` in `APP_ENV=testing`).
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
    let now_str = format_sqlite_timestamp(now);
    let thirty_days_ago = now.minus(30.days());

    let (outcome, broadcast_stats) =
        with_immediate_tx::<(CheckInOutcome, Option<(i64, i64)>), CheckInError, _>(move |conn| {
            Box::pin(async move {
                let ev_row: Option<(String, i64, String, i64)> = sqlx::query_as(
                    "SELECT e.status, o.user_id, o.status, \
                            EXISTS( \
                                SELECT 1 FROM organizer_members om \
                                WHERE om.organizer_id = o.id \
                                  AND om.user_id = ? \
                                  AND om.role IN ('owner', 'manager', 'scanner_staff') \
                            ) AS is_member \
                     FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
                     WHERE e.id = ?",
                )
                .bind(staff_user_id)
                .bind(event_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                let Some((ev_status, org_user_id, org_status, is_member)) = ev_row else {
                    return Err(CheckInError::NotFound("Event tidak ditemukan.".into()));
                };
                let has_staff_access = org_user_id == staff_user_id || is_member != 0;
                if !has_staff_access || org_status != "approved" {
                    return Err(CheckInError::Forbidden(
                        "Anda tidak memiliki izin check-in untuk event ini.".into(),
                    ));
                }
                if !matches!(ev_status.as_str(), "published" | "closed") {
                    return Ok((CheckInOutcome::EventUnavailable, None));
                }

                let (ticket_code, is_qr_mode) = match input {
                    CheckInInput::QrPayload(payload) => match verify_qr_payload(&key, event_id, &payload) {
                        Ok(code) => (code, true),
                        Err(QrVerifyError::InvalidFormat) => return Ok((CheckInOutcome::InvalidSignature, None)),
                        Err(QrVerifyError::InvalidSignature) => {
                            let claimed_code = payload.trim().split('.').nth(1).unwrap_or_default();
                            if !claimed_code.is_empty() {
                                let other: Option<(i64,)> =
                                    sqlx::query_as("SELECT event_id FROM tickets WHERE UPPER(ticket_code) = UPPER(?)")
                                        .bind(claimed_code)
                                        .fetch_optional(&mut *conn)
                                        .await
                                        .map_err(laravel::Error::from)?;
                                if let Some((other_event_id,)) = other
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

                type TicketRow = (
                    i64,
                    i64,
                    String,
                    String,
                    Option<String>,
                    String,
                    Option<String>,
                    String,
                    String,
                );
                let row: Option<TicketRow> = sqlx::query_as(
                    "SELECT t.id, t.event_id, t.ticket_code, t.attendee_name, t.attendee_nim, \
                            t.status, t.checked_in_at, t.created_at, tt.name \
                     FROM tickets t INNER JOIN ticket_tiers tt ON tt.id = t.ticket_tier_id \
                     WHERE UPPER(t.ticket_code) = UPPER(?)",
                )
                .bind(&ticket_code)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                let Some((
                    ticket_id,
                    ticket_event_id,
                    canonical_code,
                    attendee_name,
                    attendee_nim,
                    status,
                    existing_ts,
                    created_at_raw,
                    tier_name,
                )) = row
                else {
                    return Ok((CheckInOutcome::NotFound, None));
                };

                if ticket_event_id != event_id {
                    return Ok((
                        if is_qr_mode {
                            CheckInOutcome::WrongEvent
                        } else {
                            CheckInOutcome::NotFound
                        },
                        None,
                    ));
                }

                if status != "valid" {
                    return Ok((CheckInOutcome::TicketCancelled, None));
                }

                if let Some(checked_in_at) = existing_ts {
                    return Ok((
                        CheckInOutcome::AlreadyCheckedIn(CheckedInTicketInfo {
                            id: ticket_id,
                            ticket_code: canonical_code,
                            attendee_name,
                            attendee_nim,
                            tier_name,
                            checked_in_at,
                        }),
                        None,
                    ));
                }

                let min_allowed = match created_at_raw.parse::<Timestamp>() {
                    Ok(created_ts) => created_ts.max(thirty_days_ago).min(now),
                    Err(_) => thirty_days_ago,
                };
                let effective_checked_in_ts = match scanned_at {
                    Some(ts) => ts.clamp(min_allowed, now),
                    None => now,
                };
                let checked_in_str = format_sqlite_timestamp(effective_checked_in_ts);

                let update_res = sqlx::query(
                    "UPDATE tickets SET checked_in_at = ?, checked_in_by = ?, updated_at = ? \
                     WHERE id = ? AND event_id = ? AND status = 'valid' AND checked_in_at IS NULL",
                )
                .bind(&checked_in_str)
                .bind(staff_user_id)
                .bind(&now_str)
                .bind(ticket_id)
                .bind(event_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if update_res.rows_affected() == 1 {
                    let (total_valid, checked_in): (i64, i64) = sqlx::query_as(
                        "SELECT \
                            COALESCE(SUM(CASE WHEN status = 'valid' THEN 1 ELSE 0 END), 0), \
                            COALESCE(SUM(CASE WHEN status = 'valid' AND checked_in_at IS NOT NULL THEN 1 ELSE 0 END), 0) \
                         FROM tickets WHERE event_id = ?",
                    )
                    .bind(event_id)
                    .fetch_one(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?;

                    return Ok((
                        CheckInOutcome::CheckedIn(CheckedInTicketInfo {
                            id: ticket_id,
                            ticket_code: canonical_code,
                            attendee_name,
                            attendee_nim,
                            tier_name,
                            checked_in_at: checked_in_str,
                        }),
                        Some((total_valid, checked_in)),
                    ));
                }

                let latest: Option<(String, Option<String>)> =
                    sqlx::query_as("SELECT status, checked_in_at FROM tickets WHERE id = ?")
                        .bind(ticket_id)
                        .fetch_optional(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;

                if let Some((latest_status, latest_ts)) = latest {
                    if latest_status != "valid" {
                        return Ok((CheckInOutcome::TicketCancelled, None));
                    }
                    if let Some(ts) = latest_ts {
                        return Ok((
                            CheckInOutcome::AlreadyCheckedIn(CheckedInTicketInfo {
                                id: ticket_id,
                                ticket_code: canonical_code,
                                attendee_name,
                                attendee_nim,
                                tier_name,
                                checked_in_at: ts,
                            }),
                            None,
                        ));
                    }
                }

                Ok((CheckInOutcome::NotFound, None))
            })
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
