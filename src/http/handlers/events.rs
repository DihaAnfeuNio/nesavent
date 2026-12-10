use laravel::http::Query;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrgType, OrganizerStatus,
    unesa_reference_options,
};
use crate::models::{Event, EventWaitlist, Organizer, TicketTier, User};

/// Query-string filters for the public UNESA event catalog (`/` and `/events`).
#[derive(Clone, Debug, Default, Serialize)]
#[laravel::query]
pub struct CatalogFilters {
    pub q: Option<String>,
    pub campus: Option<CampusLocation>,
    pub faculty: Option<Faculty>,
    pub category: Option<EventCategory>,
    pub audience: Option<AudienceType>,
    pub price_type: Option<String>,
}

/// Public organizer summary exposed safely on catalog and detail pages.
#[derive(Clone, Debug, Serialize)]
pub struct PublicOrganizerSummary {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub org_type: OrgType,
    pub faculty: Option<Faculty>,
    pub campus_location: CampusLocation,
    pub status: OrganizerStatus,
}

impl From<&Organizer> for PublicOrganizerSummary {
    fn from(org: &Organizer) -> Self {
        Self {
            id: org.id,
            name: org.name.clone(),
            slug: org.slug.clone(),
            org_type: org.org_type,
            faculty: org.faculty,
            campus_location: org.campus_location,
            status: org.status,
        }
    }
}

/// Public ticket tier representation including server-computed `available_quota`.
#[derive(Clone, Debug, Serialize)]
pub struct PublicTierProp {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price_idr: i64,
    pub quota: i64,
    pub sold_count: i64,
    pub reserved_count: i64,
    pub available_quota: i64,
    pub max_per_order: i64,
    pub sales_start_at: Option<Timestamp>,
    pub sales_end_at: Option<Timestamp>,
    pub is_active: bool,
    pub sort_order: i64,
}

impl From<&TicketTier> for PublicTierProp {
    fn from(tier: &TicketTier) -> Self {
        Self {
            id: tier.id,
            name: tier.name.clone(),
            description: tier.description.clone(),
            price_idr: tier.price_idr,
            quota: tier.quota,
            sold_count: tier.sold_count,
            reserved_count: tier.reserved_count,
            available_quota: tier.available_quota(),
            max_per_order: tier.max_per_order,
            sales_start_at: tier.sales_start_at,
            sales_end_at: tier.sales_end_at,
            is_active: tier.is_active,
            sort_order: tier.sort_order,
        }
    }
}

/// Event card payload for `Events/Index`.
#[derive(Clone, Debug, Serialize)]
pub struct PublicEventCard {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub poster_path: Option<String>,
    pub category: EventCategory,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub venue_name: String,
    pub audience_type: AudienceType,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    pub status: EventStatus,
    pub organizer: PublicOrganizerSummary,
    pub min_price_idr: Option<i64>,
    pub has_free_tier: bool,
    pub available_quota: i64,
    pub tiers: Vec<PublicTierProp>,
}

/// Full public event detail payload for `Events/Show`.
#[derive(Clone, Debug, Serialize)]
pub struct PublicEventDetail {
    pub id: i64,
    pub organizer_id: i64,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub description: String,
    pub poster_path: Option<String>,
    pub category: EventCategory,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub venue_name: String,
    pub audience_type: AudienceType,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    pub status: EventStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub organizer: PublicOrganizerSummary,
}

fn sorted_active_tiers(event: &Event) -> Vec<PublicTierProp> {
    let mut tiers: Vec<&TicketTier> = event.ticket_tiers.iter().filter(|t| t.is_active).collect();
    tiers.sort_by_key(|t| (t.sort_order, t.id));
    tiers.into_iter().map(PublicTierProp::from).collect()
}

/// Renders the public UNESA event catalog on the homepage (`GET /`).
pub async fn home(filters: Query<CatalogFilters>) -> laravel::Result<Page> {
    index(filters).await
}

/// Renders the public UNESA event catalog (`GET /events`).
pub async fn index(Query(filters): Query<CatalogFilters>) -> laravel::Result<Page> {
    let all_published = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .filter(Event::status.eq(EventStatus::Published))
        .order_by(Event::start_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let search = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let price_filter = filters
        .price_type
        .as_deref()
        .map(str::trim)
        .filter(|s| matches!(*s, "free" | "paid"));

    let mut events = Vec::new();
    for ev in &all_published {
        let org: &Organizer = &ev.organizer;
        if org.status != OrganizerStatus::Approved {
            continue;
        }
        if filters.campus.is_some_and(|c| ev.campus_location != c) {
            continue;
        }
        if filters.faculty.is_some_and(|f| ev.faculty != f) {
            continue;
        }
        if filters.category.is_some_and(|cat| ev.category != cat) {
            continue;
        }
        if filters.audience.is_some_and(|aud| ev.audience_type != aud) {
            continue;
        }

        let tiers = sorted_active_tiers(ev);
        if let Some(pf) = price_filter {
            let matches_price = match pf {
                "free" => tiers.iter().any(|t| t.price_idr == 0),
                "paid" => tiers.iter().any(|t| t.price_idr > 0),
                _ => true,
            };
            if !matches_price {
                continue;
            }
        }

        if let Some(ref query) = search {
            let haystacks = [
                ev.title.to_ascii_lowercase(),
                ev.summary.to_ascii_lowercase(),
                ev.venue_name.to_ascii_lowercase(),
                org.name.to_ascii_lowercase(),
            ];
            if !haystacks.iter().any(|h| h.contains(query)) {
                continue;
            }
        }

        let min_price_idr = tiers.iter().map(|t| t.price_idr).min();
        let has_free_tier = tiers.iter().any(|t| t.price_idr == 0);
        let available_quota = tiers.iter().map(|t| t.available_quota).sum();

        events.push(PublicEventCard {
            id: ev.id,
            title: ev.title.clone(),
            slug: ev.slug.clone(),
            summary: ev.summary.clone(),
            poster_path: ev.poster_path.clone(),
            category: ev.category,
            campus_location: ev.campus_location,
            faculty: ev.faculty,
            venue_name: ev.venue_name.clone(),
            audience_type: ev.audience_type,
            start_at: ev.start_at,
            end_at: ev.end_at,
            status: ev.status,
            organizer: PublicOrganizerSummary::from(org),
            min_price_idr,
            has_free_tier,
            available_quota,
            tiers,
        });
    }

    Ok(inertia::render(
        "Events/Index",
        props! {
            events,
            filters,
            options => unesa_reference_options(),
        },
    ))
}

/// Renders the public event detail & ticket selection page (`GET /events/{event}`).
pub async fn show(mut event: Event, request: Request) -> laravel::Result<Page> {
    let user = request.user::<User>().await?;
    event.load((Event::organizer, Event::ticket_tiers)).await?;

    let org: &Organizer = &event.organizer;

    let is_owner = user.as_ref().is_some_and(|u| org.user_id == u.id);

    if event.status == EventStatus::Draft && !is_owner {
        return Err(laravel::abort(404));
    }

    if !matches!(org.status, OrganizerStatus::Approved | OrganizerStatus::Suspended) && !is_owner {
        return Err(laravel::abort(404));
    }

    let (status_banner, can_checkout) = if event.status == EventStatus::Draft {
        (Some("draft"), false)
    } else if event.status == EventStatus::Cancelled {
        (Some("cancelled"), false)
    } else if org.status != OrganizerStatus::Approved {
        (Some("organizer_suspended"), false)
    } else if event.status == EventStatus::Closed {
        (Some("closed"), false)
    } else {
        (None, true)
    };

    let tiers = sorted_active_tiers(&event);
    let organizer = PublicOrganizerSummary::from(org);
    let user_unesa_eligible = user.as_ref().is_some_and(User::is_unesa_eligible);
    let waitlisted_tier_ids: Vec<i64> = if let Some(ref auth_user) = user {
        EventWaitlist::query()
            .filter(
                EventWaitlist::event_id.eq(event.id)
                    & EventWaitlist::user_id.eq(auth_user.id)
                    & EventWaitlist::notified_at.is_null(),
            )
            .get()
            .await?
            .into_iter()
            .map(|entry| entry.ticket_tier_id)
            .collect()
    } else {
        Vec::new()
    };

    let detail = PublicEventDetail {
        id: event.id,
        organizer_id: event.organizer_id,
        title: event.title,
        slug: event.slug,
        summary: event.summary,
        description: event.description,
        poster_path: event.poster_path,
        category: event.category,
        campus_location: event.campus_location,
        faculty: event.faculty,
        venue_name: event.venue_name,
        audience_type: event.audience_type,
        start_at: event.start_at,
        end_at: event.end_at,
        status: event.status,
        created_at: event.created_at,
        updated_at: event.updated_at,
        organizer: organizer.clone(),
    };

    Ok(inertia::render(
        "Events/Show",
        props! {
            event => detail,
            organizer,
            tiers,
            status_banner,
            can_checkout,
            user_unesa_eligible,
            waitlisted_tier_ids,
            options => unesa_reference_options(),
        },
    ))
}
