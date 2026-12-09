use laravel::db::sqlx;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{EventStatus, OrderStatus, OrganizerStatus};
use crate::events::OrganizerStatusChanged;
use crate::models::{AuditLog, Event, Order, Organizer, User};
use crate::policies::AdminPolicy;
use crate::services::audit;
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};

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

enum RejectionReasonOp {
    Clear,
    Set(String),
    Keep,
}

enum ModerationError {
    Validation(&'static str),
    NotFound,
    Internal(laravel::Error),
}

impl From<laravel::Error> for ModerationError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err)
    }
}

struct ModerationCommand {
    admin_id: i64,
    organizer_id: i64,
    expected_status: OrganizerStatus,
    invalid_status_msg: &'static str,
    next_status: OrganizerStatus,
    reason_op: RejectionReasonOp,
    audit_action: &'static str,
    ip: String,
}

async fn moderate_organizer(cmd: ModerationCommand) -> laravel::Result<()> {
    let ModerationCommand {
        admin_id,
        organizer_id,
        expected_status,
        invalid_status_msg,
        next_status,
        reason_op,
        audit_action,
        ip,
    } = cmd;
    let now_str = format_sqlite_timestamp(laravel::now().timestamp());

    let rejection_reason_for_event = match &reason_op {
        RejectionReasonOp::Set(reason) => Some(reason.clone()),
        _ => None,
    };

    let res = with_immediate_tx::<(), ModerationError, _>(move |conn| {
        Box::pin(async move {
            let row: Option<(String, String)> = sqlx::query_as("SELECT name, status FROM organizers WHERE id = ?")
                .bind(organizer_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

            let Some((organizer_name, status_raw)) = row else {
                return Err(ModerationError::NotFound);
            };

            let current_status: OrganizerStatus = status_raw
                .parse()
                .map_err(|_| ModerationError::Validation("Status organizer di basis data tidak valid."))?;

            if current_status != expected_status {
                return Err(ModerationError::Validation(invalid_status_msg));
            }

            let mut metadata = serde_json::json!({
                "organizer_name": organizer_name,
                "previous_status": current_status.as_str(),
                "new_status": next_status.as_str(),
            });

            let updated = match reason_op {
                RejectionReasonOp::Clear => sqlx::query(
                    "UPDATE organizers \
                         SET status = ?, rejection_reason = NULL, reviewed_by = ?, reviewed_at = ?, updated_at = ? \
                         WHERE id = ? AND status = ?",
                )
                .bind(next_status.as_str())
                .bind(admin_id)
                .bind(&now_str)
                .bind(&now_str)
                .bind(organizer_id)
                .bind(expected_status.as_str())
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?,
                RejectionReasonOp::Set(reason) => {
                    metadata["reason"] = serde_json::Value::String(reason.clone());
                    sqlx::query(
                        "UPDATE organizers \
                         SET status = ?, rejection_reason = ?, reviewed_by = ?, reviewed_at = ?, updated_at = ? \
                         WHERE id = ? AND status = ?",
                    )
                    .bind(next_status.as_str())
                    .bind(reason)
                    .bind(admin_id)
                    .bind(&now_str)
                    .bind(&now_str)
                    .bind(organizer_id)
                    .bind(expected_status.as_str())
                    .execute(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?
                }
                RejectionReasonOp::Keep => sqlx::query(
                    "UPDATE organizers \
                         SET status = ?, reviewed_by = ?, reviewed_at = ?, updated_at = ? \
                         WHERE id = ? AND status = ?",
                )
                .bind(next_status.as_str())
                .bind(admin_id)
                .bind(&now_str)
                .bind(&now_str)
                .bind(organizer_id)
                .bind(expected_status.as_str())
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?,
            };

            if updated.rows_affected() != 1 {
                return Err(ModerationError::Validation(invalid_status_msg));
            }

            audit::record_in_tx(
                conn,
                Some(admin_id),
                audit_action,
                "organizer",
                organizer_id,
                metadata,
                Some(&ip),
            )
            .await?;

            Ok(())
        })
    })
    .await;

    match res {
        Ok(()) => {
            if let Err(err) = (OrganizerStatusChanged {
                organizer_id,
                status: next_status.as_str().to_string(),
                rejection_reason: rejection_reason_for_event,
            })
            .dispatch()
            .await
            {
                laravel::report(err);
            }
            Ok(())
        }
        Err(ModerationError::Validation(msg)) => laravel::validation::invalid!(status => msg),
        Err(ModerationError::NotFound) => laravel::abort!(404, "Pengajuan organizer tidak ditemukan."),
        Err(ModerationError::Internal(err)) => Err(err),
    }
}

/// Approves a pending organizer application and records reviewer metadata atomically with audit log.
pub async fn approve(
    Authenticated(admin): Authenticated<User>,
    organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    moderate_organizer(ModerationCommand {
        admin_id: admin.id,
        organizer_id: organizer.id,
        expected_status: OrganizerStatus::Pending,
        invalid_status_msg: "Hanya pengajuan berstatus menunggu persetujuan yang dapat disetujui.",
        next_status: OrganizerStatus::Approved,
        reason_op: RejectionReasonOp::Clear,
        audit_action: "organizer.approve",
        ip: request.ip().to_string(),
    })
    .await?;

    inertia::flash("toast", "Pengajuan organizer berhasil disetujui.")?;

    Ok(Redirect::to("/admin"))
}

/// Rejects a pending organizer application with a mandatory revision reason atomically with audit log.
pub async fn reject(
    Authenticated(admin): Authenticated<User>,
    organizer: Organizer,
    input: ValidRequest<RejectOrganizerInput>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    let (form, request) = input.into_parts();
    moderate_organizer(ModerationCommand {
        admin_id: admin.id,
        organizer_id: organizer.id,
        expected_status: OrganizerStatus::Pending,
        invalid_status_msg: "Hanya pengajuan berstatus menunggu persetujuan yang dapat ditolak.",
        next_status: OrganizerStatus::Rejected,
        reason_op: RejectionReasonOp::Set(form.rejection_reason),
        audit_action: "organizer.reject",
        ip: request.ip().to_string(),
    })
    .await?;

    inertia::flash("toast", "Pengajuan organizer telah ditolak dengan catatan revisi.")?;

    Ok(Redirect::to("/admin"))
}

/// Suspends an approved organizer account atomically with audit log.
pub async fn suspend(
    Authenticated(admin): Authenticated<User>,
    organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    moderate_organizer(ModerationCommand {
        admin_id: admin.id,
        organizer_id: organizer.id,
        expected_status: OrganizerStatus::Approved,
        invalid_status_msg: "Hanya organizer aktif yang dapat ditangguhkan.",
        next_status: OrganizerStatus::Suspended,
        reason_op: RejectionReasonOp::Keep,
        audit_action: "organizer.suspend",
        ip: request.ip().to_string(),
    })
    .await?;

    inertia::flash("toast", "Akun organizer berhasil ditangguhkan.")?;

    Ok(Redirect::to("/admin"))
}

/// Reactivates a suspended organizer back to approved status atomically with audit log.
pub async fn unsuspend(
    Authenticated(admin): Authenticated<User>,
    organizer: Organizer,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    moderate_organizer(ModerationCommand {
        admin_id: admin.id,
        organizer_id: organizer.id,
        expected_status: OrganizerStatus::Suspended,
        invalid_status_msg: "Hanya organizer yang ditangguhkan yang dapat diaktifkan kembali.",
        next_status: OrganizerStatus::Approved,
        reason_op: RejectionReasonOp::Keep,
        audit_action: "organizer.unsuspend",
        ip: request.ip().to_string(),
    })
    .await?;

    inertia::flash("toast", "Akun organizer berhasil diaktifkan kembali.")?;

    Ok(Redirect::to("/admin"))
}
