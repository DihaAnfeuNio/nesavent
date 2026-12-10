use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::domain::unesa::{AudienceType, EventStatus, OrganizerStatus};
use crate::models::{Event, EventWaitlist, TicketTier, User};
use crate::services::ordering::release_all_expired_orders;

/// Idempotently registers the authenticated user onto the waitlist for a sold-out published event tier
/// (`POST /events/{event}/tiers/{ticket_tier}/waitlist`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    ticket_tier: TicketTier,
) -> laravel::Result<Redirect> {
    if ticket_tier.event_id != event.id {
        return Err(laravel::abort(404));
    }

    event.load(Event::organizer).await?;
    if event.status != EventStatus::Published || event.organizer.status != OrganizerStatus::Approved {
        laravel::validation::invalid!(waitlist => "Waitlist hanya tersedia untuk event yang sedang dipublikasikan.");
    }
    if !ticket_tier.is_active {
        laravel::validation::invalid!(waitlist => "Tier tiket ini sedang tidak aktif.");
    }
    if event.audience_type == AudienceType::UnesaOnly && !user.is_unesa_eligible() {
        laravel::validation::invalid!(
            waitlist => "Event ini khusus civitas UNESA. Lengkapi profil UNESA sebelum bergabung ke waitlist."
        );
    }

    let now = laravel::now().timestamp();
    if ticket_tier.sales_end_at.is_some_and(|end| now > end) {
        laravel::validation::invalid!(waitlist => "Masa penjualan untuk tier tiket ini telah berakhir.");
    }

    let _ = release_all_expired_orders(now).await;
    let refreshed_tier = TicketTier::find_or_fail(ticket_tier.id).await?;
    if refreshed_tier.available_quota() > 0 {
        laravel::validation::invalid!(
            waitlist => "Kuota tier tiket ini masih tersedia. Anda dapat langsung memesan tiket."
        );
    }

    let existing = EventWaitlist::first_where(
        EventWaitlist::ticket_tier_id.eq(refreshed_tier.id) & EventWaitlist::user_id.eq(user.id),
    )
    .await?;

    if let Some(mut entry) = existing {
        if entry.notified_at.is_some() {
            update!(entry {
                notified_at: None::<Timestamp>,
            })
            .await?;
        }
    } else {
        match create!(EventWaitlist {
            event_id: event.id,
            ticket_tier_id: refreshed_tier.id,
            user_id: user.id,
            notified_at: None::<Timestamp>,
        })
        .await
        {
            Ok(_) => {}
            Err(err) if db::is_unique_violation(&err) => {}
            Err(err) => return Err(err),
        }
    }

    inertia::flash(
        "toast",
        "Anda berhasil bergabung ke waitlist tier ini. Kami akan mengirim email jika kuota tersedia kembali.",
    )?;
    Ok(Redirect::to(format!("/events/{}", event.slug)))
}
