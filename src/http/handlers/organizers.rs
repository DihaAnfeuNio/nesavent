use std::cmp::Reverse;
use std::collections::HashMap;

use laravel::head::{self, Head, OgType};
use laravel::http::{Query, Request};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::domain::unesa::{CampusLocation, EventStatus, Faculty, OrgType, OrganizerStatus, unesa_reference_options};
use crate::http::handlers::events::{PublicEventCard, to_public_event_card, trimmed_meta_description};
use crate::models::{Event, Organizer, OrganizerFollower, User};

/// Query-string filters for the public organizer directory (`GET /organizers`).
#[derive(Clone, Debug, Default, Serialize)]
#[laravel::query]
pub struct OrganizerDirectoryFilters {
    pub q: Option<String>,
    pub campus: Option<CampusLocation>,
    pub org_type: Option<OrgType>,
    pub faculty: Option<Faculty>,
}

/// Public organizer directory card payload without private moderation or owner fields.
#[derive(Clone, Debug, Serialize)]
pub struct PublicOrganizerDirectoryItem {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub org_type: OrgType,
    pub faculty: Option<Faculty>,
    pub campus_location: CampusLocation,
    pub logo_path: Option<String>,
    pub description: String,
    pub upcoming_event_count: usize,
    pub total_event_count: usize,
}

/// Renders the public directory of approved UNESA organizers (`GET /organizers`).
pub async fn index(Query(filters): Query<OrganizerDirectoryFilters>) -> laravel::Result<Page> {
    let approved_orgs = Organizer::query()
        .filter(Organizer::status.eq(OrganizerStatus::Approved))
        .order_by(Organizer::name.asc())
        .get()
        .await?;

    let visible_events = Event::query()
        .filter(Event::status.eq(EventStatus::Published) | Event::status.eq(EventStatus::Closed))
        .get()
        .await?;

    let now = laravel::now().timestamp();
    let mut counts: HashMap<i64, (usize, usize)> = HashMap::new();
    for ev in &visible_events {
        let entry = counts.entry(ev.organizer_id).or_insert((0, 0));
        if ev.end_at >= now {
            entry.0 += 1;
        }
        entry.1 += 1;
    }

    let search = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut organizers: Vec<PublicOrganizerDirectoryItem> = Vec::new();
    for org in &approved_orgs {
        if filters.campus.is_some_and(|c| org.campus_location != c) {
            continue;
        }
        if filters.org_type.is_some_and(|t| org.org_type != t) {
            continue;
        }
        if filters.faculty.is_some_and(|f| org.faculty != Some(f)) {
            continue;
        }
        if let Some(ref query) = search {
            let name_lc = org.name.to_ascii_lowercase();
            let desc_lc = org.description.to_ascii_lowercase();
            if !name_lc.contains(query) && !desc_lc.contains(query) {
                continue;
            }
        }

        let (upcoming_event_count, total_event_count) = counts.get(&org.id).copied().unwrap_or((0, 0));
        organizers.push(PublicOrganizerDirectoryItem {
            id: org.id,
            name: org.name.clone(),
            slug: org.slug.clone(),
            org_type: org.org_type,
            faculty: org.faculty,
            campus_location: org.campus_location,
            logo_path: org.logo_path.clone(),
            description: trimmed_meta_description(&org.description, ""),
            upcoming_event_count,
            total_event_count,
        });
    }

    organizers.sort_by(|a, b| {
        Reverse(a.upcoming_event_count)
            .cmp(&Reverse(b.upcoming_event_count))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    head::merge(
        Head::new()
            .title("Direktori Penyelenggara")
            .description(
                "Jelajahi UKM, BEM, DPM, HMP, fakultas, dan komunitas mahasiswa terverifikasi di lingkungan UNESA.",
            )
            .og_type(OgType::Website),
    );

    Ok(inertia::render(
        "Organizers/Index",
        props! {
            organizers,
            filters,
            options => unesa_reference_options(),
        },
    ))
}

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
    pub logo_path: Option<String>,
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
            logo_path: org.logo_path.clone(),
            status: org.status,
        }
    }
}

/// Renders the public organizer profile page (`GET /organizers/{organizer:slug}`).
pub async fn show(organizer: Organizer, request: Request) -> laravel::Result<Page> {
    if !matches!(organizer.status, OrganizerStatus::Approved | OrganizerStatus::Suspended) {
        return Err(laravel::abort(404));
    }

    let viewer = request.user::<User>().await?;
    let follower_count = OrganizerFollower::query()
        .filter(OrganizerFollower::organizer_id.eq(organizer.id))
        .count()
        .await?;
    let is_following = if let Some(ref auth_user) = viewer {
        OrganizerFollower::query()
            .filter(OrganizerFollower::organizer_id.eq(organizer.id) & OrganizerFollower::user_id.eq(auth_user.id))
            .exists()
            .await?
    } else {
        false
    };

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
            follower_count,
            is_following,
            upcoming_events,
            past_events,
        },
    ))
}
