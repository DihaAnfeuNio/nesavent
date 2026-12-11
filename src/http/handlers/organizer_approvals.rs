use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::organizer_events::require_event_mutator_organizer;
use crate::models::{Event, Order, User};
use crate::services::ordering::{OrderError, approve_pending_registration, reject_pending_registration};

#[laravel::input]
#[validate(authenticated)]
pub struct RejectRegistrationInput {
    #[validate(max_length(500).message("Catatan penolakan maksimal 500 karakter."))]
    pub approval_note: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PendingApprovalOrderProp {
    pub id: i64,
    pub order_code: String,
    pub buyer_name: String,
    pub buyer_email: String,
    pub tier_name: String,
    pub quantity: i64,
    pub total_idr: i64,
    pub attendees: Vec<crate::models::OrderAttendee>,
    pub created_at: laravel::time::Timestamp,
}

fn handle_approval_error(err: OrderError) -> laravel::Result<()> {
    match err {
        OrderError::Validation { message, .. } => laravel::validation::invalid!(approval => message),
        OrderError::Forbidden(msg) => laravel::abort!(403, "{msg}"),
        OrderError::NotFound(msg) => laravel::abort!(404, "{msg}"),
        other => Err(laravel::Error::from(std::io::Error::other(other.to_string()))),
    }
}

/// Approves a pending registration on an approval-gated event (`POST /organizer/events/{event}/registrations/{order}/approve`).
pub async fn approve(
    Authenticated(user): Authenticated<User>,
    event: Event,
    order: Order,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    laravel::abort_unless(order.event_id == event.id, 404)?;

    match approve_pending_registration(order.id, event.id, user.id, laravel::now().timestamp()).await {
        Ok(updated) => {
            let msg = if updated.total_idr == 0 {
                format!(
                    "Pendaftaran {} disetujui dan e-tiket langsung diterbitkan.",
                    updated.order_code
                )
            } else {
                format!(
                    "Pendaftaran {} disetujui. Pembeli diberi waktu 15 menit untuk menyelesaikan pembayaran.",
                    updated.order_code
                )
            };
            inertia::flash("toast", msg)?;
        }
        Err(err) => {
            handle_approval_error(err)?;
        }
    }

    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Rejects a pending registration and releases its held quota (`POST /organizer/events/{event}/registrations/{order}/reject`).
pub async fn reject(
    Authenticated(user): Authenticated<User>,
    event: Event,
    order: Order,
    Valid(form): Valid<RejectRegistrationInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    laravel::abort_unless(order.event_id == event.id, 404)?;

    match reject_pending_registration(
        order.id,
        event.id,
        user.id,
        form.approval_note,
        laravel::now().timestamp(),
    )
    .await
    {
        Ok(updated) => {
            inertia::flash(
                "toast",
                format!(
                    "Pendaftaran {} ditolak dan kuota tier dikembalikan.",
                    updated.order_code
                ),
            )?;
        }
        Err(err) => {
            handle_approval_error(err)?;
        }
    }

    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}
