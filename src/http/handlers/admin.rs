use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{EventStatus, OrderStatus, OrganizerStatus};
use crate::models::{AuditLog, Event, Order, Organizer, User};
use crate::policies::AdminPolicy;
use crate::services::audit;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct RejectOrganizerInput {
    #[validate(
        required.message("Alasan penolakan wajib diisi."),
        max_length(1000).message("Alasan penolakan maksimal 1000 karakter.")
    )]
    pub rejection_reason: String,
}

#[derive(Clone, Debug, Serialize)]
struct AdminPlatformStats {
    total_organizers: usize,
    pending_organizers: usize,
    approved_organizers: usize,
    suspended_organizers: usize,
    total_events: usize,
    published_events: usize,
    total_tickets_sold: i64,
    total_revenue_idr: i64,
}

/// Renders the platform admin moderation dashboard with eager-loaded organizers and events.
pub async fn dashboard(Authenticated(admin): Authenticated<User>) -> laravel::Result<Page> {
    admin.authorize(AdminPolicy::access, ()).await?;

    let organizers = Organizer::query()
        .with((Organizer::user, Organizer::reviewer))
        .order_by(Organizer::created_at.desc())
        .order_by(Organizer::id.desc())
        .get()
        .await?;

    let events = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .order_by(Event::created_at.desc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let total_revenue_idr = Order::query()
        .filter(Order::status.eq(OrderStatus::Paid))
        .sum(Order::total_idr)
        .await?
        .unwrap_or(0);

    let stats = AdminPlatformStats {
        total_organizers: organizers.len(),
        pending_organizers: organizers
            .iter()
            .filter(|org| org.status == OrganizerStatus::Pending)
            .count(),
        approved_organizers: organizers
            .iter()
            .filter(|org| org.status == OrganizerStatus::Approved)
            .count(),
        suspended_organizers: organizers
            .iter()
            .filter(|org| org.status == OrganizerStatus::Suspended)
            .count(),
        total_events: events.len(),
        published_events: events
            .iter()
            .filter(|event| event.status == EventStatus::Published)
            .count(),
        total_tickets_sold: events
            .iter()
            .flat_map(|event| &event.ticket_tiers)
            .map(|tier| tier.sold_count)
            .sum(),
        total_revenue_idr,
    };

    let audit_logs = AuditLog::query()
        .with(AuditLog::actor)
        .order_by(AuditLog::created_at.desc())
        .order_by(AuditLog::id.desc())
        .limit(100)
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Dashboard",
        props! {
            organizers,
            events,
            stats,
            audit_logs,
        },
    ))
}

/// Approves a pending organizer application and records reviewer metadata.
pub async fn approve(
    Authenticated(admin): Authenticated<User>,
    mut organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    if organizer.status != OrganizerStatus::Pending {
        laravel::validation::invalid!(
            status => "Hanya pengajuan berstatus menunggu persetujuan yang dapat disetujui."
        );
    }

    let organizer_id = organizer.id;
    let organizer_name = organizer.name.clone();

    update!(organizer {
        status: OrganizerStatus::Approved,
        rejection_reason: None::<String>,
        reviewed_by: Some(admin.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let ip = request.ip().to_string();
    audit::record(
        Some(admin.id),
        "organizer.approve",
        "organizer",
        organizer_id,
        serde_json::json!({
            "organizer_name": organizer_name,
            "previous_status": "pending",
            "new_status": "approved",
        }),
        Some(&ip),
    )
    .await?;

    inertia::flash("toast", "Pengajuan organizer berhasil disetujui.")?;

    Ok(Redirect::to("/admin"))
}

/// Rejects a pending organizer application with a mandatory revision reason.
pub async fn reject(
    Authenticated(admin): Authenticated<User>,
    mut organizer: Organizer,
    input: ValidRequest<RejectOrganizerInput>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    if organizer.status != OrganizerStatus::Pending {
        laravel::validation::invalid!(
            status => "Hanya pengajuan berstatus menunggu persetujuan yang dapat ditolak."
        );
    }

    let (form, request) = input.into_parts();
    let reason = form.rejection_reason;
    let organizer_id = organizer.id;
    let organizer_name = organizer.name.clone();

    update!(organizer {
        status: OrganizerStatus::Rejected,
        rejection_reason: Some(reason.clone()),
        reviewed_by: Some(admin.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let ip = request.ip().to_string();
    audit::record(
        Some(admin.id),
        "organizer.reject",
        "organizer",
        organizer_id,
        serde_json::json!({
            "organizer_name": organizer_name,
            "previous_status": "pending",
            "new_status": "rejected",
            "reason": reason,
        }),
        Some(&ip),
    )
    .await?;

    inertia::flash("toast", "Pengajuan organizer telah ditolak dengan catatan revisi.")?;

    Ok(Redirect::to("/admin"))
}

/// Suspends an approved organizer account.
pub async fn suspend(
    Authenticated(admin): Authenticated<User>,
    mut organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    if organizer.status != OrganizerStatus::Approved {
        laravel::validation::invalid!(status => "Hanya organizer aktif yang dapat ditangguhkan.");
    }

    let organizer_id = organizer.id;
    let organizer_name = organizer.name.clone();

    update!(organizer {
        status: OrganizerStatus::Suspended,
        reviewed_by: Some(admin.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let ip = request.ip().to_string();
    audit::record(
        Some(admin.id),
        "organizer.suspend",
        "organizer",
        organizer_id,
        serde_json::json!({
            "organizer_name": organizer_name,
            "previous_status": "approved",
            "new_status": "suspended",
        }),
        Some(&ip),
    )
    .await?;

    inertia::flash("toast", "Akun organizer berhasil ditangguhkan.")?;

    Ok(Redirect::to("/admin"))
}

/// Reactivates a suspended organizer back to approved status.
pub async fn unsuspend(
    Authenticated(admin): Authenticated<User>,
    mut organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    if organizer.status != OrganizerStatus::Suspended {
        laravel::validation::invalid!(
            status => "Hanya organizer yang ditangguhkan yang dapat diaktifkan kembali."
        );
    }

    let organizer_id = organizer.id;
    let organizer_name = organizer.name.clone();

    update!(organizer {
        status: OrganizerStatus::Approved,
        reviewed_by: Some(admin.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let ip = request.ip().to_string();
    audit::record(
        Some(admin.id),
        "organizer.unsuspend",
        "organizer",
        organizer_id,
        serde_json::json!({
            "organizer_name": organizer_name,
            "previous_status": "suspended",
            "new_status": "approved",
        }),
        Some(&ip),
    )
    .await?;

    inertia::flash("toast", "Akun organizer berhasil diaktifkan kembali.")?;

    Ok(Redirect::to("/admin"))
}
