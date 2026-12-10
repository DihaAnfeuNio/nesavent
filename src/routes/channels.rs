use laravel::broadcast::Channels;
use laravel::prelude::*;
use laravel::routing::Params;

use crate::domain::unesa::OrganizerStatus;
use crate::models::{Event, Organizer, User};
use crate::policies::{can_scan_organizer_event_with_role, resolve_user_role_for_organizer};

pub fn routes(channel: &mut Channels) {
    channel.private("organizer.event.{event}.checkin", authorize_event_checkin);
}

async fn authorize_event_checkin(
    Params(event_key): Params<String>,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<bool> {
    let event = if let Ok(event_id) = event_key.parse::<i64>() {
        Event::query()
            .with(Event::organizer)
            .filter(Event::id.eq(event_id))
            .first()
            .await?
    } else {
        Event::query()
            .with(Event::organizer)
            .filter(Event::slug.eq(&event_key))
            .first()
            .await?
    };

    let Some(event) = event else {
        return Ok(false);
    };

    let org: &Organizer = &event.organizer;
    if org.status != OrganizerStatus::Approved {
        return Ok(false);
    }

    let role = resolve_user_role_for_organizer(user.id, org).await?;
    Ok(role.is_some_and(|r| can_scan_organizer_event_with_role(r, org, &event)))
}
