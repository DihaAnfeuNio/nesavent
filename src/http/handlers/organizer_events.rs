use std::collections::{BTreeMap, HashSet};

use laravel::http::{Query, Response, StatusCode, UploadedFile, header};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrderApprovalStatus, OrderStatus,
    OrganizerMemberRole, OrganizerStatus, RefundStatus, TicketStatus, unesa_reference_options,
};
use crate::http::handlers::organizer_approvals::PendingApprovalOrderProp;
use crate::http::handlers::organizer_finance::{EventPayoutSummaryProp, compute_event_payout_summary};
use crate::jobs::{NotifyOrganizerFollowers, SendEventAnnouncement};
use crate::models::{
    Event, EventAnnouncement, EventFeedback, Order, Organizer, PayoutRequest, RefundRequest, Ticket, TicketTier, User,
    parse_and_validate_custom_fields,
};
use crate::policies::{
    OrganizerMembership, can_create_organizer_event_with_role, can_export_organizer_attendees_with_role,
    can_mutate_organizer_event_with_role, can_view_organizer_event_with_role, resolve_user_organizer_membership,
    resolve_user_role_for_organizer,
};
use crate::services::audit::{self, AuditContext};
use crate::services::event_lifecycle::{
    LifecycleError, UpdateTierParams, UploadError, delete_event, delete_ticket_tier, is_safe_poster_filename,
    poster_content_type, transition_event_status, update_ticket_tier, validate_and_store_certificate_bg,
    validate_and_store_poster,
};
use crate::services::exports::{build_attendees_csv, build_feedbacks_csv};

#[laravel::input]
#[validate(authenticated)]
pub struct EventUpsertInput {
    #[validate(
        required.message("Judul event wajib diisi."),
        min_length(3).message("Judul event minimal 3 karakter."),
        max_length(180).message("Judul event maksimal 180 karakter.")
    )]
    pub title: String,
    #[validate(
        required.message("Ringkasan event wajib diisi."),
        min_length(10).message("Ringkasan event minimal 10 karakter."),
        max_length(400).message("Ringkasan event maksimal 400 karakter.")
    )]
    pub summary: String,
    #[validate(
        required.message("Deskripsi lengkap event wajib diisi."),
        min_length(10).message("Deskripsi lengkap event minimal 10 karakter."),
        max_length(10000).message("Deskripsi event maksimal 10000 karakter.")
    )]
    pub description: String,
    #[validate(invalid = "Kategori event tidak valid.")]
    pub category: EventCategory,
    #[validate(invalid = "Lokasi kampus UNESA tidak valid.")]
    pub campus_location: CampusLocation,
    #[validate(invalid = "Pilihan fakultas tidak valid.")]
    pub faculty: Faculty,
    #[validate(
        required.message("Nama tempat/ruang acara wajib diisi."),
        min_length(2).message("Nama tempat acara minimal 2 karakter."),
        max_length(255).message("Nama tempat acara maksimal 255 karakter.")
    )]
    pub venue_name: String,
    #[validate(invalid = "Pilihan target peserta tidak valid.")]
    pub audience_type: AudienceType,
    #[validate(required.message("Waktu mulai acara wajib diisi."))]
    pub start_at: Timestamp,
    #[validate(required.message("Waktu selesai acara wajib diisi."))]
    pub end_at: Timestamp,
    pub poster: Option<UploadedFile>,
    #[serde(default)]
    pub certificate_enabled: bool,
    #[validate(max_length(180).message("Judul khusus e-sertifikat maksimal 180 karakter."))]
    pub certificate_title_override: Option<String>,
    pub certificate_bg: Option<UploadedFile>,
    #[serde(default)]
    pub remove_certificate_bg: bool,
    pub custom_fields_json: Option<String>,
    #[validate(max_length(500).message("Tautan akses peserta maksimal 500 karakter."))]
    pub attendee_access_url: Option<String>,
    #[validate(max_length(120).message("Label tautan peserta maksimal 120 karakter."))]
    pub attendee_access_label: Option<String>,
    #[serde(default)]
    pub require_feedback_for_certificate: bool,
    #[serde(default)]
    pub requires_approval: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EventAnnouncementInput {
    #[validate(
        required.message("Judul pengumuman wajib diisi."),
        min_length(3).message("Judul pengumuman minimal 3 karakter."),
        max_length(150).message("Judul pengumuman maksimal 150 karakter.")
    )]
    pub subject: String,
    #[validate(
        required.message("Isi pengumuman wajib diisi."),
        min_length(5).message("Isi pengumuman minimal 5 karakter."),
        max_length(5000).message("Isi pengumuman maksimal 5000 karakter.")
    )]
    pub body: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TierAnalyticsItem {
    pub id: i64,
    pub name: String,
    pub price_idr: i64,
    pub quota: i64,
    pub sold_count: i64,
    pub reserved_count: i64,
    pub revenue_idr: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DailySalesPoint {
    pub date_iso: String,
    pub tickets_sold: i64,
    pub revenue_idr: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventAnalyticsProp {
    pub total_quota: i64,
    pub total_sold: i64,
    pub total_reserved: i64,
    pub total_checked_in: i64,
    pub checkin_rate_pct: i64,
    pub total_revenue_idr: i64,
    pub total_discount_idr: i64,
    pub unique_buyers: usize,
    pub tier_breakdown: Vec<TierAnalyticsItem>,
    pub daily_sales: Vec<DailySalesPoint>,
}

#[derive(Clone, Debug, Default)]
#[laravel::query]
pub struct AttendeeExportQuery {
    pub format: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EventStatusInput {
    #[validate(invalid = "Status event target tidak valid.")]
    pub status: EventStatus,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TicketTierUpsertInput {
    #[validate(
        required.message("Nama tier tiket wajib diisi."),
        min_length(2).message("Nama tier tiket minimal 2 karakter."),
        max_length(120).message("Nama tier tiket maksimal 120 karakter.")
    )]
    pub name: String,
    #[validate(max_length(500).message("Deskripsi tier maksimal 500 karakter."))]
    pub description: Option<String>,
    #[validate(min_value(0).message("Harga tiket tidak boleh negatif."))]
    pub price_idr: i64,
    #[validate(min_value(1).message("Kuota tiket minimal 1."))]
    pub quota: i64,
    #[serde(default = "default_max_per_order")]
    #[validate(min_value(1).message("Batas per pesanan minimal 1 tiket."))]
    pub max_per_order: i64,
    pub sales_start_at: Option<String>,
    pub sales_end_at: Option<String>,
    #[serde(default = "default_is_active")]
    pub is_active: bool,
    #[serde(default)]
    pub sort_order: i64,
}

const fn default_max_per_order() -> i64 {
    4
}

const fn default_is_active() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
struct OrganizerDashboardStats {
    total_events: usize,
    published_events: usize,
    total_tickets_sold: i64,
    total_tickets_checked_in: i64,
}

async fn require_portal_membership(user: &User) -> laravel::Result<Option<OrganizerMembership>> {
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Ok(None);
    };
    if matches!(
        membership.organizer.status,
        OrganizerStatus::Approved | OrganizerStatus::Suspended
    ) {
        Ok(Some(membership))
    } else {
        Ok(None)
    }
}

async fn require_event_creator_organizer(user: &User) -> laravel::Result<(Organizer, OrganizerMemberRole)> {
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        laravel::abort!(403, "Anda belum terdaftar sebagai anggota organizer.");
    };
    laravel::abort_unless(
        can_create_organizer_event_with_role(membership.role, &membership.organizer),
        403,
    )?;
    Ok((membership.organizer, membership.role))
}

pub(crate) async fn require_event_mutator_organizer(user: &User, event: &Event) -> laravel::Result<Organizer> {
    let organizer = Organizer::find_or_fail(event.organizer_id).await?;
    let role = resolve_user_role_for_organizer(user.id, &organizer).await?;
    laravel::abort_unless(
        role.is_some_and(|r| can_mutate_organizer_event_with_role(r, &organizer, event)),
        403,
    )?;
    Ok(organizer)
}

async fn slug_exists(slug: &str, exclude_id: Option<i64>) -> laravel::Result<bool> {
    let mut query = Event::query().filter(Event::slug.eq(slug));
    if let Some(id) = exclude_id {
        query = query.filter(Event::id.ne(id));
    }
    query.exists().await
}

async fn generate_unique_event_slug(title: &str, exclude_id: Option<i64>) -> laravel::Result<String> {
    let raw = title.ascii().slug();
    let base = if raw.is_empty() { "event-unesa".to_string() } else { raw };

    for attempt in 0..25 {
        let candidate = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{}", attempt + 1)
        };
        if !slug_exists(&candidate, exclude_id).await? {
            return Ok(candidate);
        }
    }

    Ok(format!("{base}-{}", laravel::str::random(6).to_ascii_lowercase()))
}

fn handle_lifecycle_err(err: LifecycleError) -> laravel::Result<()> {
    match err {
        LifecycleError::Validation { field, message } => match field {
            "quota" => laravel::validation::invalid!(quota => message),
            "price_idr" => laravel::validation::invalid!(price_idr => message),
            "max_per_order" => laravel::validation::invalid!(max_per_order => message),
            "sales_start_at" => laravel::validation::invalid!(sales_start_at => message),
            "sales_end_at" => laravel::validation::invalid!(sales_end_at => message),
            "tier" => laravel::validation::invalid!(tier => message),
            _ => laravel::validation::invalid!(status => message),
        },
        LifecycleError::NotFound(msg) => laravel::abort!(404, "{msg}"),
        LifecycleError::Internal(msg) => Err(laravel::Error::from(std::io::Error::other(msg))),
    }
}

fn invalid_timestamp_field(field: &str, message: &str) -> laravel::Result<()> {
    match field {
        "sales_start_at" => laravel::validation::invalid!(sales_start_at => message),
        "sales_end_at" => laravel::validation::invalid!(sales_end_at => message),
        "scanned_at" => laravel::validation::invalid!(scanned_at => message),
        _ => laravel::validation::invalid!(expires_at => message),
    }
}

pub(crate) fn parse_optional_timestamp(field: &str, raw: Option<&str>) -> laravel::Result<Option<Timestamp>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    if let Ok(ts) = trimmed.parse::<Timestamp>() {
        return Ok(Some(ts));
    }

    if trimmed.len() == 16
        && trimmed.as_bytes().get(10) == Some(&b'T')
        && trimmed.as_bytes().get(13) == Some(&b':')
        && let Ok(ts) = format!("{trimmed}:00+07:00").parse::<Timestamp>()
    {
        return Ok(Some(ts));
    }

    invalid_timestamp_field(field, "Format tanggal dan waktu tidak valid.")?;
    unreachable!()
}

fn validate_tier_sales_window(
    sales_start_at: Option<Timestamp>,
    sales_end_at: Option<Timestamp>,
) -> laravel::Result<()> {
    if let (Some(start), Some(end)) = (sales_start_at, sales_end_at)
        && end <= start
    {
        laravel::validation::invalid!(
            sales_end_at => "Waktu berakhir penjualan tier harus setelah waktu mulai penjualan."
        );
    }
    Ok(())
}

fn handle_upload_err(err: UploadError) -> laravel::Result<()> {
    match err {
        UploadError::InvalidPoster(message) => laravel::validation::invalid!(poster => message),
        UploadError::Storage(msg) => Err(laravel::Error::from(std::io::Error::other(msg))),
    }
}

fn handle_cert_bg_err(err: UploadError) -> laravel::Result<()> {
    match err {
        UploadError::InvalidPoster(message) => laravel::validation::invalid!(certificate_bg => message),
        UploadError::Storage(msg) => Err(laravel::Error::from(std::io::Error::other(msg))),
    }
}

fn normalize_optional_text(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn normalize_and_validate_access_url(raw: Option<String>) -> laravel::Result<Option<String>> {
    let Some(clean) = normalize_optional_text(raw) else {
        return Ok(None);
    };
    if !(clean.starts_with("https://") || clean.starts_with("http://")) || clean.chars().any(char::is_whitespace) {
        laravel::validation::invalid!(
            attendee_access_url => "Tautan akses peserta harus dimulai dengan http:// atau https:// tanpa spasi."
        );
    }
    Ok(Some(clean))
}

fn validate_event_schedule(start_at: Timestamp, end_at: Timestamp) -> laravel::Result<()> {
    if end_at <= start_at {
        laravel::validation::invalid!(end_at => "Waktu selesai harus setelah waktu mulai acara.");
    }
    Ok(())
}

/// Renders the organizer event management dashboard (`/organizer`).
pub async fn dashboard(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let Some(membership) = require_portal_membership(&user).await? else {
        return Ok(Redirect::to("/organizer/apply").into_response());
    };
    let organizer = membership.organizer;
    let member_role = membership.role;

    let events = Event::query()
        .with((Event::ticket_tiers, Event::tickets))
        .filter(Event::organizer_id.eq(organizer.id))
        .order_by(Event::created_at.desc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let stats = OrganizerDashboardStats {
        total_events: events.len(),
        published_events: events.iter().filter(|ev| ev.status == EventStatus::Published).count(),
        total_tickets_sold: events
            .iter()
            .flat_map(|ev| &ev.ticket_tiers)
            .map(|tier| tier.sold_count)
            .sum(),
        total_tickets_checked_in: events
            .iter()
            .flat_map(|ev| &ev.tickets)
            .filter(|ticket| ticket.checked_in_at.is_some())
            .count() as i64,
    };

    let is_suspended = organizer.status == OrganizerStatus::Suspended;

    Ok(inertia::render(
        "Organizer/Dashboard",
        props! {
            organizer,
            member_role,
            events,
            is_suspended,
            stats,
        },
    )
    .into_response())
}

/// Renders the event creation form for approved organizers (`/organizer/events/create`).
pub async fn create_form(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let _ = require_event_creator_organizer(&user).await?;

    Ok(inertia::render(
        "Organizer/Events/Form",
        props! {
            event => Option::<Event>::None,
            options => unesa_reference_options(),
        },
    ))
}

/// Stores a new draft event for the authenticated approved organizer (`POST /organizer/events`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EventUpsertInput>,
) -> laravel::Result<Redirect> {
    let (organizer, _) = require_event_creator_organizer(&user).await?;

    validate_event_schedule(form.start_at, form.end_at)?;

    let custom_fields_json = match parse_and_validate_custom_fields(form.custom_fields_json.as_deref()) {
        Ok(val) => val,
        Err(msg) => {
            laravel::validation::invalid!(custom_fields_json => msg);
        }
    };

    let poster_path = match form.poster.as_ref() {
        Some(file) => match validate_and_store_poster(file).await {
            Ok(path) => Some(path),
            Err(err) => {
                handle_upload_err(err)?;
                unreachable!()
            }
        },
        None => None,
    };

    let certificate_bg_path = match form.certificate_bg.as_ref() {
        Some(file) => match validate_and_store_certificate_bg(file).await {
            Ok(path) => Some(path),
            Err(err) => {
                handle_cert_bg_err(err)?;
                unreachable!()
            }
        },
        None => None,
    };

    let slug = generate_unique_event_slug(&form.title, None).await?;
    let certificate_title_override = normalize_optional_text(form.certificate_title_override);
    let attendee_access_url = normalize_and_validate_access_url(form.attendee_access_url)?;
    let attendee_access_label = normalize_optional_text(form.attendee_access_label);

    let event = create!(Event {
        organizer_id: organizer.id,
        title: form.title,
        slug,
        summary: form.summary,
        description: form.description,
        poster_path,
        category: form.category,
        campus_location: form.campus_location,
        faculty: form.faculty,
        venue_name: form.venue_name,
        audience_type: form.audience_type,
        start_at: form.start_at,
        end_at: form.end_at,
        status: EventStatus::Draft,
        certificate_enabled: form.certificate_enabled,
        certificate_title_override,
        certificate_bg_path,
        custom_fields_json,
        attendee_access_url,
        attendee_access_label,
        require_feedback_for_certificate: form.require_feedback_for_certificate,
        requires_approval: form.requires_approval,
    })
    .await?;

    inertia::flash(
        "toast",
        "Event draf berhasil dibuat. Tambahkan tier tiket sebelum publikasi.",
    )?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

fn compute_event_analytics(event: &Event) -> EventAnalyticsProp {
    let tiers: &[TicketTier] = &event.ticket_tiers;
    let orders: &[Order] = &event.orders;
    let tickets: &[Ticket] = &event.tickets;

    let mut sorted_tiers: Vec<&TicketTier> = tiers.iter().collect();
    sorted_tiers.sort_by_key(|t| (t.sort_order, t.id));

    let total_quota: i64 = sorted_tiers.iter().map(|t| t.quota).sum();
    let total_sold: i64 = sorted_tiers.iter().map(|t| t.sold_count).sum();
    let total_reserved: i64 = sorted_tiers.iter().map(|t| t.reserved_count).sum();

    let valid_tickets: Vec<&Ticket> = tickets.iter().filter(|t| t.status == TicketStatus::Valid).collect();
    let total_valid = valid_tickets.len() as i64;
    let total_checked_in = valid_tickets.iter().filter(|t| t.checked_in_at.is_some()).count() as i64;
    let checkin_rate_pct = if total_valid > 0 {
        ((total_checked_in * 100) / total_valid).clamp(0, 100)
    } else {
        0
    };

    let paid_orders: Vec<&Order> = orders.iter().filter(|o| o.status == OrderStatus::Paid).collect();
    let total_revenue_idr: i64 = paid_orders.iter().map(|o| o.total_idr).sum();
    let total_discount_idr: i64 = paid_orders.iter().map(|o| o.discount_idr).sum();
    let unique_buyers = paid_orders.iter().map(|o| o.user_id).collect::<HashSet<i64>>().len();

    let tier_breakdown: Vec<TierAnalyticsItem> = sorted_tiers
        .into_iter()
        .map(|tier| {
            let revenue_idr = paid_orders
                .iter()
                .filter(|o| o.ticket_tier_id == tier.id)
                .map(|o| o.total_idr)
                .sum();
            TierAnalyticsItem {
                id: tier.id,
                name: tier.name.clone(),
                price_idr: tier.price_idr,
                quota: tier.quota,
                sold_count: tier.sold_count,
                reserved_count: tier.reserved_count,
                revenue_idr,
            }
        })
        .collect();

    let mut by_day: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for order in &paid_orders {
        let ts = order.paid_at.unwrap_or(order.created_at).plus(7.hours());
        let date_iso = ts.strftime("%Y-%m-%d").to_string();
        let entry = by_day.entry(date_iso).or_insert((0, 0));
        entry.0 += order.quantity;
        entry.1 += order.total_idr;
    }

    let mut daily_sales: Vec<DailySalesPoint> = by_day
        .into_iter()
        .map(|(date_iso, (tickets_sold, revenue_idr))| DailySalesPoint {
            date_iso,
            tickets_sold,
            revenue_idr,
        })
        .collect();
    if daily_sales.len() > 14 {
        daily_sales = daily_sales.split_off(daily_sales.len() - 14);
    }

    EventAnalyticsProp {
        total_quota,
        total_sold,
        total_reserved,
        total_checked_in,
        checkin_rate_pct,
        total_revenue_idr,
        total_discount_idr,
        unique_buyers,
        tier_breakdown,
        daily_sales,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct OrganizerAttendeeRowProp {
    pub id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub tier_name: String,
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
    pub custom_answers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RefundRequestRowProp {
    pub id: i64,
    pub order_code: String,
    pub buyer_name: String,
    pub buyer_email: String,
    pub amount_idr: i64,
    pub reason: String,
    pub bank_destination: String,
    pub status: RefundStatus,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub reviewed_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrganizerFeedbackRowProp {
    pub id: i64,
    pub attendee_name: String,
    pub ticket_code: String,
    pub rating: i64,
    pub comment: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventFeedbackSummaryProp {
    pub total_count: usize,
    pub average_rating: f64,
    pub items: Vec<OrganizerFeedbackRowProp>,
}

/// Displays an organizer's event management detail page (`/organizer/events/{event}`).
pub async fn show(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Page> {
    let organizer = Organizer::find_or_fail(event.organizer_id).await?;
    let role = resolve_user_role_for_organizer(user.id, &organizer).await?;
    let Some(member_role) = role.filter(|r| can_view_organizer_event_with_role(*r, &organizer, &event)) else {
        laravel::abort!(403, "Anda tidak memiliki akses ke event organizer ini.");
    };

    event
        .load((Event::ticket_tiers, Event::orders, Event::tickets, Event::promo_codes))
        .await?;
    let announcements = EventAnnouncement::query()
        .filter(EventAnnouncement::event_id.eq(event.id))
        .order_by(EventAnnouncement::id.desc())
        .get()
        .await?;
    let tier_names: BTreeMap<i64, String> = event.ticket_tiers.iter().map(|t| (t.id, t.name.clone())).collect();
    let mut sorted_tickets: Vec<&Ticket> = event.tickets.iter().collect();
    sorted_tickets.sort_by_key(|t| t.id);
    let attendee_rows: Vec<OrganizerAttendeeRowProp> = sorted_tickets
        .into_iter()
        .map(|t| {
            let custom_answers = t
                .custom_answers_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<BTreeMap<String, String>>(raw).ok())
                .unwrap_or_default();
            OrganizerAttendeeRowProp {
                id: t.id,
                ticket_code: t.ticket_code.clone(),
                attendee_name: t.attendee_name.clone(),
                attendee_nim: t.attendee_nim.clone(),
                tier_name: tier_names.get(&t.ticket_tier_id).cloned().unwrap_or_default(),
                status: t.status,
                checked_in_at: t.checked_in_at,
                custom_answers,
            }
        })
        .collect();

    let payout_requests = PayoutRequest::query()
        .filter(PayoutRequest::event_id.eq(event.id))
        .order_by(PayoutRequest::id.desc())
        .get()
        .await?;
    let payout_summary: EventPayoutSummaryProp = compute_event_payout_summary(event.id).await?;

    let raw_refunds = RefundRequest::query()
        .with((RefundRequest::order, RefundRequest::user))
        .filter(RefundRequest::event_id.eq(event.id))
        .order_by(RefundRequest::id.desc())
        .get()
        .await?;
    let refund_requests: Vec<RefundRequestRowProp> = raw_refunds
        .into_iter()
        .map(|rr| RefundRequestRowProp {
            id: rr.id,
            order_code: rr.order.order_code.clone(),
            buyer_name: rr.user.name.clone(),
            buyer_email: rr.user.email.clone(),
            amount_idr: rr.amount_idr,
            reason: rr.reason,
            bank_destination: rr.bank_destination,
            status: rr.status,
            review_note: rr.review_note,
            created_at: rr.created_at,
            reviewed_at: rr.reviewed_at,
        })
        .collect();

    let analytics = compute_event_analytics(&event);
    let is_suspended = organizer.status == OrganizerStatus::Suspended;

    let raw_pending_approvals = Order::query()
        .with(Order::user)
        .filter(
            Order::event_id.eq(event.id)
                & Order::status.eq(OrderStatus::Pending)
                & Order::approval_status.eq(OrderApprovalStatus::PendingApproval),
        )
        .order_by(Order::id.asc())
        .get()
        .await?;
    let pending_approval_orders: Vec<PendingApprovalOrderProp> = raw_pending_approvals
        .into_iter()
        .map(|ord| {
            let attendees = ord.attendees().unwrap_or_default();
            PendingApprovalOrderProp {
                id: ord.id,
                order_code: ord.order_code,
                buyer_name: ord.user.name.clone(),
                buyer_email: ord.user.email.clone(),
                tier_name: tier_names.get(&ord.ticket_tier_id).cloned().unwrap_or_default(),
                quantity: ord.quantity,
                total_idr: ord.total_idr,
                attendees,
                created_at: ord.created_at,
            }
        })
        .collect();

    let raw_feedbacks = EventFeedback::query()
        .with(EventFeedback::ticket)
        .filter(EventFeedback::event_id.eq(event.id))
        .order_by(EventFeedback::id.desc())
        .get()
        .await?;
    let total_feedback_count = raw_feedbacks.len();
    let rating_sum: i64 = raw_feedbacks.iter().map(|f| f.rating).sum();
    let average_rating = if total_feedback_count > 0 {
        ((rating_sum as f64 / total_feedback_count as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };
    let feedback_items: Vec<OrganizerFeedbackRowProp> = raw_feedbacks
        .into_iter()
        .take(50)
        .map(|fb| OrganizerFeedbackRowProp {
            id: fb.id,
            attendee_name: fb.ticket.attendee_name.clone(),
            ticket_code: fb.ticket.ticket_code.clone(),
            rating: fb.rating,
            comment: fb.comment,
            created_at: fb.created_at,
        })
        .collect();
    let feedback_summary = EventFeedbackSummaryProp {
        total_count: total_feedback_count,
        average_rating,
        items: feedback_items,
    };

    Ok(inertia::render(
        "Organizer/Events/Show",
        props! {
            event,
            organizer,
            member_role,
            is_suspended,
            announcements,
            analytics,
            attendee_rows,
            payout_requests,
            payout_summary,
            refund_requests,
            pending_approval_orders,
            feedback_summary,
            options => unesa_reference_options(),
        },
    ))
}

/// Renders the event edit form (`/organizer/events/{event}/edit`).
pub async fn edit_form(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Page> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    event.load(Event::ticket_tiers).await?;

    Ok(inertia::render(
        "Organizer/Events/Form",
        props! {
            event,
            options => unesa_reference_options(),
        },
    ))
}

/// Updates event metadata and optional poster (`PATCH /organizer/events/{event}`).
pub async fn update_event(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Valid(form): Valid<EventUpsertInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    if event.status == EventStatus::Cancelled {
        laravel::validation::invalid!(status => "Event yang sudah dibatalkan tidak dapat diubah.");
    }

    validate_event_schedule(form.start_at, form.end_at)?;

    let custom_fields_json = match parse_and_validate_custom_fields(form.custom_fields_json.as_deref()) {
        Ok(val) => val,
        Err(msg) => {
            laravel::validation::invalid!(custom_fields_json => msg);
        }
    };

    let next_poster = match form.poster.as_ref() {
        Some(file) => match validate_and_store_poster(file).await {
            Ok(path) => Some(path),
            Err(err) => {
                handle_upload_err(err)?;
                unreachable!()
            }
        },
        None => event.poster_path.clone(),
    };
    let old_poster = if form.poster.is_some() {
        event.poster_path.clone()
    } else {
        None
    };

    let (next_cert_bg, old_cert_bg) = if let Some(file) = form.certificate_bg.as_ref() {
        let uploaded = match validate_and_store_certificate_bg(file).await {
            Ok(path) => path,
            Err(err) => {
                handle_cert_bg_err(err)?;
                unreachable!()
            }
        };
        (Some(uploaded), event.certificate_bg_path.clone())
    } else if form.remove_certificate_bg {
        (None, event.certificate_bg_path.clone())
    } else {
        (event.certificate_bg_path.clone(), None)
    };

    let certificate_title_override = normalize_optional_text(form.certificate_title_override);
    let attendee_access_url = normalize_and_validate_access_url(form.attendee_access_url)?;
    let attendee_access_label = normalize_optional_text(form.attendee_access_label);

    update!(event {
        title: form.title,
        summary: form.summary,
        description: form.description,
        poster_path: next_poster,
        category: form.category,
        campus_location: form.campus_location,
        faculty: form.faculty,
        venue_name: form.venue_name,
        audience_type: form.audience_type,
        start_at: form.start_at,
        end_at: form.end_at,
        certificate_enabled: form.certificate_enabled,
        certificate_title_override,
        certificate_bg_path: next_cert_bg,
        custom_fields_json,
        attendee_access_url,
        attendee_access_label,
        require_feedback_for_certificate: form.require_feedback_for_certificate,
        requires_approval: form.requires_approval,
    })
    .await?;

    if let Some(old_path) = old_poster {
        let _ = storage::disk("public")?.delete(&old_path).await;
    }
    if let Some(old_bg) = old_cert_bg {
        let _ = storage::disk("public")?.delete(&old_bg).await;
    }

    inertia::flash("toast", "Detail event berhasil diperbarui.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Hard-deletes an unused draft event (`DELETE /organizer/events/{event}`).
pub async fn destroy(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    if let Err(err) = delete_event(&event).await {
        handle_lifecycle_err(err)?;
    }

    inertia::flash("toast", "Event draf berhasil dihapus.")?;
    Ok(Redirect::to("/organizer"))
}

/// Transitions an event status (`POST /organizer/events/{event}/status`).
pub async fn update_status(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<EventStatusInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    let (form, request) = input.into_parts();
    let audit_ctx = AuditContext {
        actor_user_id: Some(user.id),
        ip: Some(request.ip().to_string()),
    };

    let was_draft = event.status == EventStatus::Draft;

    if let Err(err) = transition_event_status(event.id, form.status, Some(&audit_ctx)).await {
        handle_lifecycle_err(err)?;
    }

    if was_draft
        && form.status == EventStatus::Published
        && let Err(err) = (NotifyOrganizerFollowers {
            organizer_id: event.organizer_id,
            event_id: event.id,
        })
        .dispatch()
        .await
    {
        laravel::report(err);
    }

    let message = match form.status {
        EventStatus::Published => "Event berhasil dipublikasikan ke katalog UNESA.",
        EventStatus::Closed => "Penjualan tiket event telah ditutup.",
        EventStatus::Cancelled => "Event telah dibatalkan; pesanan tertunda dan tiket aktif otomatis dibatalkan.",
        EventStatus::Draft => "Status event diperbarui.",
    };
    inertia::flash("toast", message)?;

    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Creates a ticket tier for an event (`POST /organizer/events/{event}/tiers`).
pub async fn store_tier(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<TicketTierUpsertInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    if event.status == EventStatus::Cancelled {
        laravel::validation::invalid!(status => "Tidak dapat menambah tier pada event yang sudah dibatalkan.");
    }

    let sales_start_at = parse_optional_timestamp("sales_start_at", form.sales_start_at.as_deref())?;
    let sales_end_at = parse_optional_timestamp("sales_end_at", form.sales_end_at.as_deref())?;
    validate_tier_sales_window(sales_start_at, sales_end_at)?;

    create!(TicketTier {
        event_id: event.id,
        name: form.name,
        description: form.description,
        price_idr: form.price_idr,
        quota: form.quota,
        sold_count: 0,
        reserved_count: 0,
        max_per_order: form.max_per_order,
        sales_start_at,
        sales_end_at,
        is_active: form.is_active,
        sort_order: form.sort_order,
    })
    .await?;

    inertia::flash("toast", "Tier tiket berhasil ditambahkan.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Updates an existing ticket tier (`PATCH /organizer/events/{event}/tiers/{ticket_tier}`).
pub async fn update_tier(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticket_tier: TicketTier,
    input: ValidRequest<TicketTierUpsertInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    let (form, request) = input.into_parts();
    let sales_start_at = parse_optional_timestamp("sales_start_at", form.sales_start_at.as_deref())?;
    let sales_end_at = parse_optional_timestamp("sales_end_at", form.sales_end_at.as_deref())?;
    validate_tier_sales_window(sales_start_at, sales_end_at)?;

    let audit_ctx = AuditContext {
        actor_user_id: Some(user.id),
        ip: Some(request.ip().to_string()),
    };

    if let Err(err) = update_ticket_tier(
        &event,
        ticket_tier.id,
        UpdateTierParams {
            name: form.name,
            description: form.description,
            price_idr: form.price_idr,
            quota: form.quota,
            max_per_order: form.max_per_order,
            sales_start_at,
            sales_end_at,
            is_active: form.is_active,
            sort_order: form.sort_order,
        },
        Some(&audit_ctx),
    )
    .await
    {
        handle_lifecycle_err(err)?;
    }

    inertia::flash("toast", "Tier tiket berhasil diperbarui.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Deletes an unused ticket tier (`DELETE /organizer/events/{event}/tiers/{ticket_tier}`).
pub async fn destroy_tier(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticket_tier: TicketTier,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;

    if let Err(err) = delete_ticket_tier(&event, ticket_tier.id).await {
        handle_lifecycle_err(err)?;
    }

    inertia::flash("toast", "Tier tiket berhasil dihapus.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Exports event attendees as an Excel-compatible UTF-8 BOM CSV (`GET /organizer/events/{event}/attendees/export`).
pub async fn export_attendees(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Query(query): Query<AttendeeExportQuery>,
) -> laravel::Result<Response> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;
    let role = resolve_user_role_for_organizer(user.id, org).await?;
    laravel::abort_unless(
        role.is_some_and(|r| can_export_organizer_attendees_with_role(r, org, &event)),
        403,
    )?;

    let _requested_format = query
        .format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("csv");

    let csv = build_attendees_csv(event.id).await?;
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
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"peserta-{filename}.csv\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        csv,
    )
        .into_response())
}

/// Streams UTF-8 BOM CSV of participant feedback and ratings (`GET /organizer/events/{event}/feedbacks/export`).
pub async fn export_feedbacks(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Response> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;
    let role = resolve_user_role_for_organizer(user.id, org).await?;
    laravel::abort_unless(
        role.is_some_and(|r| can_export_organizer_attendees_with_role(r, org, &event)),
        403,
    )?;

    let csv = build_feedbacks_csv(event.id).await?;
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
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"ulasan-{filename}.csv\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        csv,
    )
        .into_response())
}

pub(crate) async fn serve_public_image(dir: &str, filename: &str) -> laravel::Result<Response> {
    if !is_safe_poster_filename(filename) {
        return Err(laravel::abort(404));
    }

    let Some(content_type) = poster_content_type(filename) else {
        return Err(laravel::abort(404));
    };

    let path = format!("{dir}/{filename}");
    let disk = storage::disk("public")?;
    if !disk.exists(&path).await? {
        return Err(laravel::abort(404));
    }

    let bytes = disk.get(&path).await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

/// Safely serves uploaded event posters from the `public` storage disk (`/storage/posters/{filename}`).
pub async fn serve_poster(request: Request) -> laravel::Result<Response> {
    let filename = request
        .uri()
        .path()
        .strip_prefix("/storage/posters/")
        .unwrap_or_default();
    serve_public_image("posters", filename).await
}

/// Safely serves uploaded custom JPEG certificate backgrounds (`/storage/certificates/{filename}`).
pub async fn serve_certificate_bg(request: Request) -> laravel::Result<Response> {
    let filename = request
        .uri()
        .path()
        .strip_prefix("/storage/certificates/")
        .unwrap_or_default();
    if !is_safe_poster_filename(filename) || !filename.to_ascii_lowercase().ends_with(".jpg") {
        return Err(laravel::abort(404));
    }

    let path = format!("certificates/{filename}");
    let disk = storage::disk("public")?;
    if !disk.exists(&path).await? {
        return Err(laravel::abort(404));
    }

    let bytes = disk.get(&path).await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

/// Dispatches an announcement email to all unique valid ticket holders (`POST /organizer/events/{event}/announcements`).
pub async fn store_announcement(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<EventAnnouncementInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    let (form, request) = input.into_parts();

    let announcement = create!(EventAnnouncement {
        event_id: event.id,
        sent_by_user_id: user.id,
        subject: form.subject.trim().to_string(),
        body: form.body.trim().to_string(),
        recipient_count: 0,
    })
    .await?;

    SendEventAnnouncement {
        announcement_id: announcement.id,
    }
    .dispatch()
    .await?;

    let ip = request.ip().to_string();
    let _ = audit::record(
        Some(user.id),
        "event.announcement_sent",
        "event",
        event.id,
        serde_json::json!({
            "announcement_id": announcement.id,
            "subject": announcement.subject,
        }),
        Some(ip.as_str()),
    )
    .await;

    inertia::flash("toast", "Pengumuman dikirimkan ke antrean pengiriman email peserta.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}
