use laravel::http::Json;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::domain::unesa::TicketStatus;
use crate::http::handlers::organizer_events::parse_optional_timestamp;
use crate::models::{Event, Organizer, Ticket, TicketTier, User};
use crate::policies::{can_scan_organizer_event_with_role, resolve_user_role_for_organizer};
use crate::services::checkin::{CheckInError, CheckInInput, CheckedInTicketInfo, verify_and_check_in_with_scanned_at};
use crate::services::ticket_crypto::app_signing_key;

#[derive(Clone, Debug, Serialize)]
pub struct CheckInStatsProp {
    pub total_valid: usize,
    pub checked_in: usize,
    pub remaining: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckInAttendeeRow {
    pub id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub tier_name: String,
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckInScanResponse {
    pub outcome: &'static str,
    pub message: String,
    pub ticket: Option<CheckedInTicketInfo>,
    pub stats: CheckInStatsProp,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfflineCheckInSnapshotTicket {
    pub ticket_id: i64,
    pub ticket_code_hash: String,
    pub masked_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub tier_name: String,
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfflineCheckInSnapshot {
    pub event_id: i64,
    pub generated_at: Timestamp,
    pub tickets: Vec<OfflineCheckInSnapshotTicket>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ScanCheckInInput {
    #[validate(max_length(255))]
    pub qr_payload: Option<String>,
    #[validate(max_length(64))]
    pub ticket_code: Option<String>,
    #[validate(max_length(64))]
    pub scanned_at: Option<String>,
}

fn hash_ticket_code(ticket_code: &str) -> String {
    let normalized = ticket_code.trim().to_ascii_uppercase();
    let digest = Sha256::digest(normalized.as_bytes());
    hex::encode(digest)
}

fn mask_ticket_code(ticket_code: &str) -> String {
    let trimmed = ticket_code.trim();
    if trimmed.chars().count() <= 4 {
        return "****".to_string();
    }
    let mut tail_chars: Vec<char> = trimmed.chars().rev().take(4).collect();
    tail_chars.reverse();
    let tail: String = tail_chars.into_iter().collect();
    format!("***{tail}")
}

async fn load_stats_and_attendees(event_id: i64) -> laravel::Result<(CheckInStatsProp, Vec<CheckInAttendeeRow>)> {
    let tickets = Ticket::query()
        .with(Ticket::ticket_tier)
        .filter(Ticket::event_id.eq(event_id))
        .order_by(Ticket::id.desc())
        .get()
        .await?;

    let mut total_valid = 0usize;
    let mut checked_in = 0usize;
    let mut rows = Vec::with_capacity(tickets.len());

    for t in tickets {
        let tier: &TicketTier = &t.ticket_tier;
        if t.status == TicketStatus::Valid {
            total_valid += 1;
            if t.checked_in_at.is_some() {
                checked_in += 1;
            }
        }
        rows.push(CheckInAttendeeRow {
            id: t.id,
            ticket_code: t.ticket_code,
            attendee_name: t.attendee_name,
            attendee_nim: t.attendee_nim,
            tier_name: tier.name.clone(),
            status: t.status,
            checked_in_at: t.checked_in_at,
        });
    }

    let stats = CheckInStatsProp {
        total_valid,
        checked_in,
        remaining: total_valid.saturating_sub(checked_in),
    };
    Ok((stats, rows))
}

/// Renders the organizer event check-in console (`GET /organizer/events/{event}/check-in`).
pub async fn index(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Page> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;
    let role = resolve_user_role_for_organizer(user.id, org).await?;
    let Some(member_role) = role.filter(|r| can_scan_organizer_event_with_role(*r, org, &event)) else {
        laravel::abort!(403, "Anda tidak memiliki izin check-in untuk event ini.");
    };

    let (stats, attendees) = load_stats_and_attendees(event.id).await?;

    Ok(inertia::render(
        "Organizer/CheckIn",
        props! {
            event,
            member_role,
            stats,
            attendees,
        },
    ))
}

/// Returns an offline verification snapshot using SHA-256 hashes of normalized ticket codes
/// (`GET /organizer/events/{event}/check-in/snapshot`), omitting raw codes and HMAC secrets.
pub async fn snapshot(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
) -> laravel::Result<Json<OfflineCheckInSnapshot>> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;
    let role = resolve_user_role_for_organizer(user.id, org).await?;
    laravel::abort_unless(
        role.is_some_and(|r| can_scan_organizer_event_with_role(r, org, &event)),
        403,
    )?;

    let tickets = Ticket::query()
        .with(Ticket::ticket_tier)
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::id.desc())
        .get()
        .await?;

    let rows = tickets
        .into_iter()
        .map(|t| {
            let tier: &TicketTier = &t.ticket_tier;
            OfflineCheckInSnapshotTicket {
                ticket_id: t.id,
                ticket_code_hash: hash_ticket_code(&t.ticket_code),
                masked_code: mask_ticket_code(&t.ticket_code),
                attendee_name: t.attendee_name,
                attendee_nim: t.attendee_nim,
                tier_name: tier.name.clone(),
                status: t.status,
                checked_in_at: t.checked_in_at,
            }
        })
        .collect();

    Ok(Json(OfflineCheckInSnapshot {
        event_id: event.id,
        generated_at: laravel::now().timestamp(),
        tickets: rows,
    }))
}

/// Verifies a QR payload or manual ticket code and checks the attendee in (`POST /organizer/events/{event}/check-in`).
pub async fn scan(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Valid(form): Valid<ScanCheckInInput>,
) -> laravel::Result<Json<CheckInScanResponse>> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;
    let role = resolve_user_role_for_organizer(user.id, org).await?;
    laravel::abort_unless(
        role.is_some_and(|r| can_scan_organizer_event_with_role(r, org, &event)),
        403,
    )?;

    let check_input = if let Some(payload) = form.qr_payload.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        CheckInInput::QrPayload(payload.to_string())
    } else if let Some(code) = form.ticket_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        CheckInInput::ManualCode(code.to_string())
    } else {
        laravel::validation::invalid!(
            ticket_code => "Masukkan kode tiket atau pindai QR terlebih dahulu."
        );
    };

    let scanned_at = parse_optional_timestamp("scanned_at", form.scanned_at.as_deref())?;

    let outcome = match verify_and_check_in_with_scanned_at(
        &app_signing_key(),
        user.id,
        event.id,
        check_input,
        laravel::now().timestamp(),
        scanned_at,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(CheckInError::Forbidden(msg)) => laravel::abort!(403, "{msg}"),
        Err(CheckInError::NotFound(msg)) => laravel::abort!(404, "{msg}"),
        Err(CheckInError::Internal(msg)) => return Err(laravel::Error::from(std::io::Error::other(msg))),
    };

    let (stats, _) = load_stats_and_attendees(event.id).await?;

    Ok(Json(CheckInScanResponse {
        outcome: outcome.code(),
        message: outcome.message(),
        ticket: outcome.ticket().cloned(),
        stats,
    }))
}
