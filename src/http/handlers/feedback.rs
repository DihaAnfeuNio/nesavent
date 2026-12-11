use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::domain::unesa::{EventStatus, TicketStatus};
use crate::models::{EventFeedback, Ticket, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FeedbackInput {
    #[validate(
        required.message("Rating wajib diisi."),
        min_value(1).message("Rating minimal 1 bintang."),
        max_value(5).message("Rating maksimal 5 bintang.")
    )]
    pub rating: i64,
    #[validate(max_length(1000).message("Komentar ulasan maksimal 1000 karakter."))]
    pub comment: Option<String>,
}

/// Saves or updates an attendee's rating and comment for a checked-in ticket (`POST /tickets/{ticket}/feedback`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<FeedbackInput>,
) -> laravel::Result<Redirect> {
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }

    ticket.load(Ticket::event).await?;
    if ticket.event.status == EventStatus::Cancelled
        || ticket.status != TicketStatus::Valid
        || ticket.checked_in_at.is_none()
    {
        laravel::validation::invalid!(
            rating => "Ulasan hanya dapat dikirim setelah tiket aktif Anda berhasil check-in."
        );
    }

    let comment = form
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if let Some(mut existing) = EventFeedback::query()
        .filter(EventFeedback::ticket_id.eq(ticket.id))
        .first()
        .await?
    {
        update!(existing {
            rating: form.rating,
            comment,
        })
        .await?;
    } else {
        create!(EventFeedback {
            ticket_id: ticket.id,
            event_id: ticket.event_id,
            user_id: user.id,
            rating: form.rating,
            comment,
        })
        .await?;
    }

    inertia::flash("toast", "Terima kasih! Ulasan acara Anda berhasil disimpan.")?;
    Ok(Redirect::to("/tickets"))
}
