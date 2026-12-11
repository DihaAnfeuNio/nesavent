use laravel::head::{self, Head, OgImage, OgType};
use laravel::http::{Query, Response, StatusCode, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrgType, OrganizerStatus,
    unesa_reference_options,
};
use crate::models::{CustomRegistrationField, Event, EventBookmark, EventWaitlist, Organizer, TicketTier, User};

const CATALOG_PER_PAGE: usize = 9;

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
    pub sort: Option<String>,
    pub page: Option<usize>,
}

/// Pagination metadata for `Events/Index`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CatalogPaginationProp {
    pub current_page: usize,
    pub last_page: usize,
    pub per_page: usize,
    pub total: usize,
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
    pub logo_path: Option<String>,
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
            logo_path: org.logo_path.clone(),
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
    pub certificate_enabled: bool,
    pub certificate_title_override: Option<String>,
    pub certificate_bg_path: Option<String>,
    pub requires_approval: bool,
    pub custom_fields: Vec<CustomRegistrationField>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub organizer: PublicOrganizerSummary,
}

fn sorted_active_tiers(event: &Event) -> Vec<PublicTierProp> {
    let mut tiers: Vec<&TicketTier> = event.ticket_tiers.iter().filter(|t| t.is_active).collect();
    tiers.sort_by_key(|t| (t.sort_order, t.id));
    tiers.into_iter().map(PublicTierProp::from).collect()
}

/// Converts an eager-loaded `Event` (with `organizer` and `ticket_tiers`) into a public card prop.
pub fn to_public_event_card(event: &Event) -> PublicEventCard {
    let org: &Organizer = &event.organizer;
    let tiers = sorted_active_tiers(event);
    let min_price_idr = tiers.iter().map(|t| t.price_idr).min();
    let has_free_tier = tiers.iter().any(|t| t.price_idr == 0);
    let available_quota = tiers.iter().map(|t| t.available_quota).sum();

    PublicEventCard {
        id: event.id,
        title: event.title.clone(),
        slug: event.slug.clone(),
        summary: event.summary.clone(),
        poster_path: event.poster_path.clone(),
        category: event.category,
        campus_location: event.campus_location,
        faculty: event.faculty,
        venue_name: event.venue_name.clone(),
        audience_type: event.audience_type,
        start_at: event.start_at,
        end_at: event.end_at,
        status: event.status,
        organizer: PublicOrganizerSummary::from(org),
        min_price_idr,
        has_free_tier,
        available_quota,
        tiers,
    }
}

/// Collapses whitespace and truncates metadata descriptions safely to 160 characters.
pub(crate) fn trimmed_meta_description(primary: &str, fallback: &str) -> String {
    let source = if !primary.trim().is_empty() { primary } else { fallback };
    let compact: String = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = compact.chars();
    let truncated: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

fn resolve_poster_url(poster_path: &str) -> Option<String> {
    let trimmed = poster_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") || trimmed.starts_with('/') {
        Some(trimmed.to_string())
    } else if let Some(rest) = trimmed.strip_prefix("posters/") {
        Some(format!("/storage/posters/{rest}"))
    } else {
        Some(format!("/storage/posters/{trimmed}"))
    }
}

/// Category summary card payload for the dedicated Beranda homepage (`GET /`).
#[derive(Clone, Debug, Serialize)]
pub struct HomeCategoryItem {
    pub value: &'static str,
    pub label: &'static str,
    pub event_count: usize,
}

/// Campus quick-jump summary payload for the dedicated Beranda homepage (`GET /`).
#[derive(Clone, Debug, Serialize)]
pub struct HomeCampusItem {
    pub value: &'static str,
    pub label: &'static str,
    pub event_count: usize,
}

async fn user_bookmarked_event_ids(user: Option<&User>) -> laravel::Result<Vec<i64>> {
    let Some(auth_user) = user else {
        return Ok(Vec::new());
    };
    let rows = EventBookmark::query()
        .filter(EventBookmark::user_id.eq(auth_user.id))
        .get()
        .await?;
    Ok(rows.into_iter().map(|b| b.event_id).collect())
}

/// Renders the dedicated ticket-portal homepage (`GET /`).
pub async fn home(request: Request) -> laravel::Result<Page> {
    let user = request.user::<User>().await?;
    let bookmarked_event_ids = user_bookmarked_event_ids(user.as_ref()).await?;

    let all_published = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .filter(Event::status.eq(EventStatus::Published))
        .order_by(Event::start_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let approved_events: Vec<&Event> = all_published
        .iter()
        .filter(|ev| ev.organizer.status == OrganizerStatus::Approved)
        .collect();

    let cards: Vec<PublicEventCard> = approved_events.iter().map(|ev| to_public_event_card(ev)).collect();
    let total_published_events = cards.len();

    let categories: Vec<HomeCategoryItem> = EventCategory::ALL
        .iter()
        .map(|&cat| HomeCategoryItem {
            value: cat.as_str(),
            label: cat.label(),
            event_count: cards.iter().filter(|card| card.category == cat).count(),
        })
        .collect();

    let campuses: Vec<HomeCampusItem> = CampusLocation::ALL
        .iter()
        .map(|&campus| HomeCampusItem {
            value: campus.as_str(),
            label: campus.label(),
            event_count: cards.iter().filter(|card| card.campus_location == campus).count(),
        })
        .collect();

    let featured_lookup: std::collections::HashMap<i64, (bool, Option<i64>)> = approved_events
        .iter()
        .map(|ev| (ev.id, (ev.is_featured, ev.featured_rank)))
        .collect();

    let mut banner_candidates = cards.clone();
    banner_candidates.sort_by_key(|card| {
        let (is_featured, featured_rank) = featured_lookup.get(&card.id).copied().unwrap_or((false, None));
        let has_poster = card.poster_path.as_deref().is_some_and(|path| !path.trim().is_empty());
        (
            !is_featured,
            featured_rank.unwrap_or(i64::MAX),
            !has_poster,
            card.start_at,
            std::cmp::Reverse(card.id),
        )
    });
    let featured_banners: Vec<PublicEventCard> = banner_candidates.into_iter().take(4).collect();

    let mut recommendation_candidates = cards.clone();
    recommendation_candidates.sort_by_key(|card| {
        let has_quota = card.available_quota > 0;
        (!has_quota, card.start_at, std::cmp::Reverse(card.id))
    });
    let recommended_events: Vec<PublicEventCard> = recommendation_candidates.into_iter().take(6).collect();

    let free_events: Vec<PublicEventCard> = cards.into_iter().filter(|card| card.has_free_tier).take(3).collect();

    let mut head_meta = Head::new()
        .title("Beranda")
        .description("Temukan banner acara terbaru, pilih kategori kegiatan, dan pesan e-tiket event mahasiswa lintas kampus UNESA di Nesavent.")
        .og_type(OgType::Website);
    if let Some(first_banner) = featured_banners.first()
        && let Some(poster_url) = first_banner.poster_path.as_deref().and_then(resolve_poster_url)
    {
        head_meta = head_meta.og_image(OgImage::new(poster_url).alt(&first_banner.title));
    }
    head::merge(head_meta);

    Ok(inertia::render(
        "Home",
        props! {
            featured_banners,
            recommended_events,
            free_events,
            categories,
            campuses,
            total_published_events,
            bookmarked_event_ids,
        },
    ))
}

/// Renders the public UNESA event catalog (`GET /events`).
pub async fn index(Query(filters): Query<CatalogFilters>, request: Request) -> laravel::Result<Page> {
    let user = request.user::<User>().await?;
    let bookmarked_event_ids = user_bookmarked_event_ids(user.as_ref()).await?;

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

    let mut matched = Vec::new();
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

        matched.push(to_public_event_card(ev));
    }

    let sort_mode = filters.sort.as_deref().map(str::trim).unwrap_or("soonest");
    match sort_mode {
        "newest" => matched.sort_by_key(|c| std::cmp::Reverse(c.id)),
        "price_asc" => {
            matched.sort_by_key(|c| (c.min_price_idr.unwrap_or(i64::MAX), c.start_at, std::cmp::Reverse(c.id)))
        }
        "free_first" => matched.sort_by_key(|c| (!c.has_free_tier, c.start_at, std::cmp::Reverse(c.id))),
        _ => matched.sort_by_key(|c| (c.start_at, std::cmp::Reverse(c.id))),
    }

    let total = matched.len();
    let last_page = total.div_ceil(CATALOG_PER_PAGE).max(1);
    let current_page = filters.page.unwrap_or(1).clamp(1, last_page);
    let start = (current_page - 1) * CATALOG_PER_PAGE;
    let events: Vec<PublicEventCard> = matched.into_iter().skip(start).take(CATALOG_PER_PAGE).collect();
    let pagination = CatalogPaginationProp {
        current_page,
        last_page,
        per_page: CATALOG_PER_PAGE,
        total,
    };

    head::merge(
        Head::new()
            .title("Katalog Event Kampus")
            .description("Jelajahi seminar, festival, lomba, dan pelatihan mahasiswa lintas kampus UNESA di Nesavent."),
    );

    Ok(inertia::render(
        "Events/Index",
        props! {
            events,
            pagination,
            bookmarked_event_ids,
            filters,
            options => unesa_reference_options(),
        },
    ))
}

/// Query-string parameters for the public monthly event calendar (`GET /calendar`).
#[derive(Clone, Debug, Default, Serialize)]
#[laravel::query]
pub struct CalendarQuery {
    pub month: Option<String>,
    pub campus: Option<CampusLocation>,
}

/// Event entry rendered inside the monthly calendar grid and selected-day agenda (`Events/Calendar`).
#[derive(Clone, Debug, Serialize)]
pub struct CalendarEventItem {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub category: EventCategory,
    pub campus_location: CampusLocation,
    pub venue_name: String,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    pub start_date_iso: String,
    pub end_date_iso: String,
    pub start_time_wib: String,
    pub organizer_name: String,
    pub min_price_idr: Option<i64>,
    pub has_free_tier: bool,
}

fn parse_year_month(raw: Option<&str>, fallback: (i32, u32)) -> (i32, u32) {
    let Some(text) = raw.map(str::trim).filter(|s| s.len() == 7) else {
        return fallback;
    };
    let Some((y_str, m_str)) = text.split_once('-') else {
        return fallback;
    };
    let (Ok(year), Ok(month)) = (y_str.parse::<i32>(), m_str.parse::<u32>()) else {
        return fallback;
    };
    if !(1970..=2100).contains(&year) || !(1..=12).contains(&month) {
        return fallback;
    }
    (year, month)
}

fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    let next_year = total.div_euclid(12);
    let next_month = (total.rem_euclid(12) + 1) as u32;
    (next_year, next_month)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if is_leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

fn first_weekday_monday_zero(year: i32, month: u32) -> u32 {
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let adjusted_year = if month < 3 { year - 1 } else { year };
    let dow_sunday_zero = (adjusted_year + adjusted_year / 4 - adjusted_year / 100
        + adjusted_year / 400
        + OFFSETS[(month - 1) as usize]
        + 1)
    .rem_euclid(7) as u32;
    (dow_sunday_zero + 6) % 7
}

/// Renders the public monthly event calendar (`GET /calendar`).
pub async fn calendar(Query(query): Query<CalendarQuery>) -> laravel::Result<Page> {
    let wib_now = laravel::now().timestamp().plus(7.hours());
    let today_iso = wib_now.strftime("%Y-%m-%d").to_string();
    let fallback_year = wib_now.strftime("%Y").to_string().parse::<i32>().unwrap_or(2026);
    let fallback_month = wib_now.strftime("%m").to_string().parse::<u32>().unwrap_or(1);

    let (year, month) = parse_year_month(query.month.as_deref(), (fallback_year, fallback_month));
    let (prev_year, prev_m) = shift_month(year, month, -1);
    let (next_year, next_m) = shift_month(year, month, 1);

    let current_month = format!("{year:04}-{month:02}");
    let prev_month = format!("{prev_year:04}-{prev_m:02}");
    let next_month = format!("{next_year:04}-{next_m:02}");
    let month_days = days_in_month(year, month);
    let first_weekday = first_weekday_monday_zero(year, month);
    let month_first_iso = format!("{year:04}-{month:02}-01");
    let month_last_iso = format!("{year:04}-{month:02}-{month_days:02}");

    let all_published = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .filter(Event::status.eq(EventStatus::Published))
        .order_by(Event::start_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let mut events: Vec<CalendarEventItem> = Vec::new();
    for ev in &all_published {
        let org: &Organizer = &ev.organizer;
        if org.status != OrganizerStatus::Approved {
            continue;
        }
        if query.campus.is_some_and(|c| ev.campus_location != c) {
            continue;
        }

        let start_wib = ev.start_at.plus(7.hours());
        let end_wib = ev.end_at.plus(7.hours());
        let start_date_iso = start_wib.strftime("%Y-%m-%d").to_string();
        let end_date_iso = end_wib.strftime("%Y-%m-%d").to_string();

        if start_date_iso > month_last_iso || end_date_iso < month_first_iso {
            continue;
        }

        let tiers = sorted_active_tiers(ev);
        let min_price_idr = tiers.iter().map(|t| t.price_idr).min();
        let has_free_tier = tiers.iter().any(|t| t.price_idr == 0);

        events.push(CalendarEventItem {
            id: ev.id,
            title: ev.title.clone(),
            slug: ev.slug.clone(),
            category: ev.category,
            campus_location: ev.campus_location,
            venue_name: ev.venue_name.clone(),
            start_at: ev.start_at,
            end_at: ev.end_at,
            start_date_iso,
            end_date_iso,
            start_time_wib: start_wib.strftime("%H:%M").to_string(),
            organizer_name: org.name.clone(),
            min_price_idr,
            has_free_tier,
        });
    }

    head::merge(
        Head::new()
            .title("Kalender Event Kampus")
            .description(
                "Lihat jadwal bulanan seminar, konser, lomba, dan kegiatan mahasiswa lintas kampus UNESA di Nesavent.",
            )
            .og_type(OgType::Website),
    );

    Ok(inertia::render(
        "Events/Calendar",
        props! {
            events,
            current_month,
            prev_month,
            next_month,
            today_iso,
            year,
            month,
            days_in_month => month_days,
            first_weekday,
            filters => query,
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

    let meta_desc = trimmed_meta_description(&event.summary, &event.description);
    let mut page_head = Head::new().title(&event.title).og_type(OgType::Website);
    if !meta_desc.is_empty() {
        page_head = page_head.description(meta_desc);
    }
    if let Some(poster_url) = event.poster_path.as_deref().and_then(resolve_poster_url) {
        page_head = page_head.og_image(OgImage::new(poster_url).alt(&event.title));
    }
    if event.status == EventStatus::Draft {
        page_head = page_head.hidden_from_robots();
    }
    head::merge(page_head);

    let is_bookmarked = if let Some(ref auth_user) = user {
        EventBookmark::query()
            .filter(EventBookmark::user_id.eq(auth_user.id) & EventBookmark::event_id.eq(event.id))
            .exists()
            .await?
    } else {
        false
    };
    let custom_fields = event.custom_fields();

    let server_now_ts = laravel::now().timestamp().as_second();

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
        certificate_enabled: event.certificate_enabled,
        certificate_title_override: event.certificate_title_override,
        certificate_bg_path: event.certificate_bg_path,
        requires_approval: event.requires_approval,
        custom_fields,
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
            is_bookmarked,
            waitlisted_tier_ids,
            server_now_ts,
            options => unesa_reference_options(),
        },
    ))
}

fn escape_ics_text(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len() + 16);
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn fold_ics_line(line: &str) -> String {
    const MAX_OCTETS: usize = 75;
    if line.len() <= MAX_OCTETS {
        return line.to_string();
    }

    let mut folded = String::with_capacity(line.len() + 16);
    let mut current_bytes = 0usize;
    let mut first_segment = true;

    for ch in line.chars() {
        let ch_len = ch.len_utf8();
        let limit = if first_segment { MAX_OCTETS } else { MAX_OCTETS - 1 };
        if current_bytes + ch_len > limit && current_bytes > 0 {
            folded.push_str("\r\n ");
            current_bytes = 0;
            first_segment = false;
        }
        folded.push(ch);
        current_bytes += ch_len;
    }

    folded
}

/// Exports a public/closed event as an RFC 5545 `.ics` calendar file (`GET /events/{event}/calendar.ics`).
pub async fn calendar_ics(mut event: Event) -> laravel::Result<Response> {
    event.load(Event::organizer).await?;

    if !matches!(event.status, EventStatus::Published | EventStatus::Closed) {
        return Err(laravel::abort(404));
    }

    let org: &Organizer = &event.organizer;
    if !matches!(org.status, OrganizerStatus::Approved | OrganizerStatus::Suspended) {
        return Err(laravel::abort(404));
    }

    let dtstamp = laravel::now().timestamp().strftime("%Y%m%dT%H%M%SZ").to_string();
    let dtstart = event.start_at.strftime("%Y%m%dT%H%M%SZ").to_string();
    let dtend = event.end_at.strftime("%Y%m%dT%H%M%SZ").to_string();
    let location = format!("{}, {}", event.venue_name, event.campus_location.label());
    let description = format!(
        "{}\n\nPenyelenggara: {}\n\n{}",
        event.summary, org.name, event.description
    );
    let raw_url = route!(show, &event)?;
    let event_url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url
    } else {
        format!("{}{}", laravel::config().app.url.trim_end_matches('/'), raw_url)
    };

    let lines = [
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Nesavent//Agenda Kampus UNESA//ID".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:event-{}@nesavent.id", event.id),
        format!("DTSTAMP:{dtstamp}"),
        format!("DTSTART:{dtstart}"),
        format!("DTEND:{dtend}"),
        format!("SUMMARY:{}", escape_ics_text(&event.title)),
        format!("DESCRIPTION:{}", escape_ics_text(&description)),
        format!("LOCATION:{}", escape_ics_text(&location)),
        format!("URL:{event_url}"),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ];

    let mut payload = lines
        .iter()
        .map(|line| fold_ics_line(line))
        .collect::<Vec<_>>()
        .join("\r\n");
    payload.push_str("\r\n");

    let safe_slug: String = event
        .slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = if safe_slug.is_empty() {
        "event".to_string()
    } else {
        safe_slug
    };

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}.ics\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        payload,
    )
        .into_response())
}
