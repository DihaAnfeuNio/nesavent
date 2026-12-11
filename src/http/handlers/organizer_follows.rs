use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::domain::unesa::OrganizerStatus;
use crate::models::{Organizer, OrganizerFollower, User};

/// Toggles the authenticated user's follow subscription on an approved organizer (`POST /organizers/{organizer:slug}/follow`).
pub async fn toggle(Authenticated(user): Authenticated<User>, organizer: Organizer) -> laravel::Result<Redirect> {
    if organizer.status != OrganizerStatus::Approved {
        return Err(laravel::abort(404));
    }

    let existing = OrganizerFollower::query()
        .filter(OrganizerFollower::organizer_id.eq(organizer.id) & OrganizerFollower::user_id.eq(user.id))
        .first()
        .await?;

    if let Some(row) = existing {
        row.delete().await?;
        inertia::flash("toast", format!("Berhenti mengikuti {}.", organizer.name))?;
    } else {
        create!(OrganizerFollower {
            organizer_id: organizer.id,
            user_id: user.id,
        })
        .await?;
        inertia::flash(
            "toast",
            format!(
                "Anda kini mengikuti {}. Acara baru akan dikirim lewat email.",
                organizer.name
            ),
        )?;
    }

    Ok(Redirect::to(format!("/organizers/{}", organizer.slug)))
}
