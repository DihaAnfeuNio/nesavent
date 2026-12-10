use laravel::http::{Query, Response, StatusCode, UploadedFile, header};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrganizerMemberRole, OrganizerStatus,
    unesa_reference_options,
};
use crate::models::{Event, Organizer, TicketTier, User};
use crate::policies::{
    OrganizerMembership, can_create_organizer_event_with_role, can_export_organizer_attendees_with_role,
    can_mutate_organizer_event_with_role, can_view_organizer_event_with_role, resolve_user_organizer_membership,
    resolve_user_role_for_organizer,
};
use crate::services::audit::AuditContext;
use crate::services::event_lifecycle::{
    LifecycleError, UpdateTierParams, UploadError, delete_event, delete_ticket_tier, is_safe_poster_filename,
    poster_content_type, transition_event_status, update_ticket_tier, validate_and_store_poster,
};
use crate::services::exports::build_attendees_csv;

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

fn normalize_optional_text(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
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

    let slug = generate_unique_event_slug(&form.title, None).await?;
    let certificate_title_override = normalize_optional_text(form.certificate_title_override);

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
    })
    .await?;

    inertia::flash(
        "toast",
        "Event draf berhasil dibuat. Tambahkan tier tiket sebelum publikasi.",
    )?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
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
    let is_suspended = organizer.status == OrganizerStatus::Suspended;

    Ok(inertia::render(
        "Organizer/Events/Show",
        props! {
            event,
            organizer,
            member_role,
            is_suspended,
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

    let certificate_title_override = normalize_optional_text(form.certificate_title_override);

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
    })
    .await?;

    if let Some(old_path) = old_poster {
        let _ = storage::disk("public")?.delete(&old_path).await;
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

    if let Err(err) = transition_event_status(event.id, form.status, Some(&audit_ctx)).await {
        handle_lifecycle_err(err)?;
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

/// Safely serves uploaded event posters from the `public` storage disk (`/storage/posters/{filename}`).
pub async fn serve_poster(request: Request) -> laravel::Result<Response> {
    let filename = request
        .uri()
        .path()
        .strip_prefix("/storage/posters/")
        .unwrap_or_default();
    if !is_safe_poster_filename(filename) {
        return Err(laravel::abort(404));
    }

    let Some(content_type) = poster_content_type(filename) else {
        return Err(laravel::abort(404));
    };

    let path = format!("posters/{filename}");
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
