use std::cmp::Reverse;

use laravel::head::{self, Head, OgType};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::domain::unesa::{CampusLocation, EventStatus, Faculty, OrgType, OrganizerStatus};
use crate::http::handlers::events::{PublicEventCard, to_public_event_card, trimmed_meta_description};
use crate::models::{Event, Organizer};

/// Public organizer profile payload exposed without private moderation or owner fields.
#[derive(Clone, Debug, Serialize)]
pub struct PublicOrganizerProfile {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub org_type: OrgType,
    pub faculty: Option<Faculty>,
    pub campus_location: CampusLocation,
    pub description: String,
    pub contact_info: String,
    pub status: OrganizerStatus,
}

impl From<&Organizer> for PublicOrganizerProfile {
    fn from(org: &Organizer) -> Self {
        Self {
            id: org.id,
            name: org.name.clone(),
            slug: org.slug.clone(),
            org_type: org.org_type,
            faculty: org.faculty,
            campus_location: org.campus_location,
            description: org.description.clone(),
            contact_info: org.contact_info.clone(),
            status: org.status,
        }
    }
}

/// Renders the public organizer profile page (`GET /organizers/{organizer:slug}`).
pub async fn show(organizer: Organizer) -> laravel::Result<Page> {
    if !matches!(organizer.status, OrganizerStatus::Approved | OrganizerStatus::Suspended) {
        return Err(laravel::abort(404));
    }

    let now = laravel::now().timestamp();
    let visible_events = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .filter(
            Event::organizer_id.eq(organizer.id)
                & (Event::status.eq(EventStatus::Published) | Event::status.eq(EventStatus::Closed)),
        )
        .order_by(Event::start_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let mut upcoming_events: Vec<PublicEventCard> = Vec::new();
    let mut past_raw: Vec<Event> = Vec::new();

    for ev in visible_events {
        if ev.end_at >= now {
            upcoming_events.push(to_public_event_card(&ev));
        } else {
            past_raw.push(ev);
        }
    }

    past_raw.sort_by_key(|ev| (Reverse(ev.start_at), Reverse(ev.id)));
    let past_events: Vec<PublicEventCard> = past_raw.iter().map(to_public_event_card).collect();

    let is_suspended = organizer.status == OrganizerStatus::Suspended;
    let profile = PublicOrganizerProfile::from(&organizer);
    let fallback_desc = format!("Profil penyelenggara {} di Nesavent.", organizer.name);
    let meta_desc = trimmed_meta_description(&organizer.description, &fallback_desc);
    head::merge(
        Head::new()
            .title(&organizer.name)
            .description(meta_desc)
            .og_type(OgType::Website),
    );

    Ok(inertia::render(
        "Organizers/Show",
        props! {
            organizer => profile,
            is_suspended,
            upcoming_events,
            past_events,
        },
    ))
}
