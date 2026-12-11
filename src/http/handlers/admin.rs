use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{EventStatus, OrderStatus, OrganizerStatus, PayoutStatus};
use crate::events::OrganizerStatusChanged;
use crate::models::{AuditLog, Event, Order, Organizer, PayoutRequest, User};
use crate::policies::AdminPolicy;
use crate::services::audit;
use crate::services::db_tx::with_write_tx;
use crate::services::mail_template::build_branded_message;

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct RejectOrganizerInput {
    #[validate(
        required.message("Alasan penolakan wajib diisi."),
        max_length(1000).message("Alasan penolakan maksimal 1000 karakter.")
    )]
    pub rejection_reason: String,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct ToggleFeaturedInput {
    #[serde(default)]
    pub is_featured: bool,
    pub featured_rank: Option<i64>,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct MarkPayoutPaidInput {
    #[validate(
        required.message("Nomor referensi transfer wajib diisi."),
        min_length(3).message("Referensi transfer minimal 3 karakter."),
        max_length(120).message("Referensi transfer maksimal 120 karakter.")
    )]
    pub transfer_reference: String,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access))]
pub struct RejectPayoutInput {
    #[validate(
        required.message("Catatan penolakan payout wajib diisi."),
        min_length(5).message("Catatan penolakan minimal 5 karakter."),
        max_length(500).message("Catatan penolakan maksimal 500 karakter.")
    )]
    pub admin_note: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AdminPayoutRowProp {
    pub id: i64,
    pub organizer_name: String,
    pub organizer_slug: String,
    pub event_title: String,
    pub event_slug: String,
    pub requester_name: String,
    pub gross_amount_idr: i64,
    pub platform_fee_idr: i64,
    pub net_amount_idr: i64,
    pub bank_name: String,
    pub account_number: String,
    pub account_holder: String,
    pub notes: Option<String>,
    pub status: PayoutStatus,
    pub admin_note: Option<String>,
    pub transfer_reference: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub created_at: Timestamp,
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
    pending_payouts: usize,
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

    let raw_payouts = PayoutRequest::query()
        .with((PayoutRequest::organizer, PayoutRequest::event, PayoutRequest::requester))
        .order_by(PayoutRequest::id.desc())
        .get()
        .await?;
    let payout_requests: Vec<AdminPayoutRowProp> = raw_payouts
        .into_iter()
        .map(|pr| AdminPayoutRowProp {
            id: pr.id,
            organizer_name: pr.organizer.name.clone(),
            organizer_slug: pr.organizer.slug.clone(),
            event_title: pr.event.title.clone(),
            event_slug: pr.event.slug.clone(),
            requester_name: pr.requester.name.clone(),
            gross_amount_idr: pr.gross_amount_idr,
            platform_fee_idr: pr.platform_fee_idr,
            net_amount_idr: pr.net_amount_idr,
            bank_name: pr.bank_name,
            account_number: pr.account_number,
            account_holder: pr.account_holder,
            notes: pr.notes,
            status: pr.status,
            admin_note: pr.admin_note,
            transfer_reference: pr.transfer_reference,
            paid_at: pr.paid_at,
            created_at: pr.created_at,
        })
        .collect();
    let pending_payouts = payout_requests
        .iter()
        .filter(|p| matches!(p.status, PayoutStatus::Pending | PayoutStatus::Approved))
        .count();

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
        pending_payouts,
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
            payout_requests,
        },
    ))
}

#[derive(Clone)]
enum RejectionReasonOp {
    Clear,
    Set(String),
    Keep,
}

#[derive(Debug)]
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
    let now = laravel::now().timestamp();

    let rejection_reason_for_event = match &reason_op {
        RejectionReasonOp::Set(reason) => Some(reason.clone()),
        _ => None,
    };

    let res = with_write_tx::<(), ModerationError, _, _>(|| {
        let reason_op = reason_op.clone();
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct OrgRow {
                name: String,
                status: String,
            }

            let row: Option<OrgRow> = db::table("organizers")
                .select(["name", "status"])
                .filter(col("id").eq(organizer_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(org_row) = row else {
                return Err(ModerationError::NotFound);
            };

            let current_status: OrganizerStatus = org_row
                .status
                .parse()
                .map_err(|_| ModerationError::Validation("Status organizer di basis data tidak valid."))?;

            if current_status != expected_status {
                return Err(ModerationError::Validation(invalid_status_msg));
            }

            let mut metadata = serde_json::json!({
                "organizer_name": org_row.name,
                "previous_status": current_status.as_str(),
                "new_status": next_status.as_str(),
            });

            let next_status_str = next_status.as_str();
            let expected_status_str = expected_status.as_str();

            let updated = match reason_op {
                RejectionReasonOp::Clear => {
                    db::query!(
                        "UPDATE organizers \
                         SET status = {next_status_str}, rejection_reason = NULL, \
                             reviewed_by = {admin_id}, reviewed_at = {now}, updated_at = {now} \
                         WHERE id = {organizer_id} AND status = {expected_status_str}"
                    )
                    .update()
                    .await?
                }
                RejectionReasonOp::Set(reason) => {
                    metadata["reason"] = serde_json::Value::String(reason.clone());
                    db::query!(
                        "UPDATE organizers \
                         SET status = {next_status_str}, rejection_reason = {reason}, \
                             reviewed_by = {admin_id}, reviewed_at = {now}, updated_at = {now} \
                         WHERE id = {organizer_id} AND status = {expected_status_str}"
                    )
                    .update()
                    .await?
                }
                RejectionReasonOp::Keep => {
                    db::query!(
                        "UPDATE organizers \
                         SET status = {next_status_str}, \
                             reviewed_by = {admin_id}, reviewed_at = {now}, updated_at = {now} \
                         WHERE id = {organizer_id} AND status = {expected_status_str}"
                    )
                    .update()
                    .await?
                }
            };

            if updated != 1 {
                return Err(ModerationError::Validation(invalid_status_msg));
            }

            audit::record_in_tx(
                Some(admin_id),
                audit_action,
                "organizer",
                organizer_id,
                metadata,
                Some(&ip),
            )
            .await?;

            Ok(())
        }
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

/// Curates homepage banner featuring status and priority rank for an event (`POST /admin/events/{event}/feature`).
pub async fn toggle_featured(
    Authenticated(admin): Authenticated<User>,
    mut event: Event,
    input: ValidRequest<ToggleFeaturedInput>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;
    let (form, request) = input.into_parts();
    let featured_rank = if form.is_featured {
        form.featured_rank.map(|r| r.clamp(1, 999))
    } else {
        None
    };

    update!(event {
        is_featured: form.is_featured,
        featured_rank,
    })
    .await?;

    let ip = request.ip().to_string();
    let _ = audit::record(
        Some(admin.id),
        "event.feature_updated",
        "event",
        event.id,
        serde_json::json!({
            "event_slug": event.slug,
            "is_featured": event.is_featured,
            "featured_rank": event.featured_rank,
        }),
        Some(ip.as_str()),
    )
    .await;

    inertia::flash(
        "toast",
        if event.is_featured {
            "Event disorot pada banner beranda."
        } else {
            "Sorotan banner beranda untuk event dihapus."
        },
    )?;

    Ok(Redirect::to("/admin"))
}

/// Approves a pending organizer payout request (`POST /admin/payouts/{payout}/approve`).
pub async fn approve_payout(
    Authenticated(admin): Authenticated<User>,
    payout: PayoutRequest,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;

    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();
    let payout_id = payout.id;

    let res = with_write_tx::<(), ModerationError, _, _>(|| {
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct StatusRow {
                status: String,
            }
            let status: Option<StatusRow> = db::table("payout_requests")
                .select(["status"])
                .filter(col("id").eq(payout_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(row) = status else {
                return Err(ModerationError::NotFound);
            };
            if row.status != PayoutStatus::Pending.as_str() {
                return Err(ModerationError::Validation(
                    "Hanya pengajuan pencairan menunggu verifikasi yang dapat disetujui.",
                ));
            }
            let approved_str = PayoutStatus::Approved.as_str();
            let admin_id = admin.id;
            db::query!(
                "UPDATE payout_requests \
                 SET status = {approved_str}, reviewed_by_user_id = {admin_id}, updated_at = {now} \
                 WHERE id = {payout_id} AND status = 'pending'"
            )
            .update()
            .await?;

            audit::record_in_tx(
                Some(admin.id),
                "payout.approved",
                "payout_request",
                payout_id,
                serde_json::json!({ "amount_idr": payout.net_amount_idr }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {
            inertia::flash("toast", "Pengajuan pencairan dana disetujui dan siap ditransfer.")?;
            Ok(Redirect::to("/admin"))
        }
        Err(ModerationError::Validation(msg)) => laravel::validation::invalid!(status => msg),
        Err(ModerationError::NotFound) => Err(laravel::abort(404)),
        Err(ModerationError::Internal(err)) => Err(err),
    }
}

/// Marks an approved/pending payout request as paid with bank transfer reference (`POST /admin/payouts/{payout}/mark-paid`).
pub async fn mark_payout_paid(
    Authenticated(admin): Authenticated<User>,
    mut payout: PayoutRequest,
    input: ValidRequest<MarkPayoutPaidInput>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;
    payout.load((PayoutRequest::organizer, PayoutRequest::event)).await?;

    let (form, request) = input.into_parts();
    let transfer_ref = form.transfer_reference.trim().to_string();
    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();
    let payout_id = payout.id;

    let res = with_write_tx::<(), ModerationError, _, _>(|| {
        let transfer_ref = transfer_ref.clone();
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct StatusRow {
                status: String,
            }
            let status: Option<StatusRow> = db::table("payout_requests")
                .select(["status"])
                .filter(col("id").eq(payout_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(row) = status else {
                return Err(ModerationError::NotFound);
            };
            if row.status != PayoutStatus::Pending.as_str() && row.status != PayoutStatus::Approved.as_str() {
                return Err(ModerationError::Validation(
                    "Pengajuan pencairan ini sudah selesai atau ditolak.",
                ));
            }
            let paid_str = PayoutStatus::Paid.as_str();
            let admin_id = admin.id;
            db::query!(
                "UPDATE payout_requests \
                 SET status = {paid_str}, reviewed_by_user_id = {admin_id}, transfer_reference = {transfer_ref}, \
                     paid_at = {now}, updated_at = {now} \
                 WHERE id = {payout_id} AND status IN ('pending', 'approved')"
            )
            .update()
            .await?;

            audit::record_in_tx(
                Some(admin_id),
                "payout.paid",
                "payout_request",
                payout_id,
                serde_json::json!({
                    "amount_idr": payout.net_amount_idr,
                    "transfer_reference": transfer_ref,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {
            if let Ok(Some(owner)) = User::find(payout.organizer.user_id).await {
                let _ = mail::to(&owner)
                    .send(build_branded_message(
                        format!("[Nesavent] Dana Pencairan Sudah Ditransfer - {}", payout.event.title),
                        format!("Dana Pencairan Ditransfer: {}", payout.event.title),
                        format!(
                            "Halo {},\n\n\
                            Pencairan dana event {} sebesar Rp {} ke rekening {} ({}) sudah ditransfer dengan nomor referensi: {}.\n\n\
                            Terima kasih.",
                            owner.name,
                            payout.event.title,
                            payout.net_amount_idr,
                            payout.bank_name,
                            payout.account_number,
                            transfer_ref
                        ),
                        None,
                    ))
                    .await;
            }
            inertia::flash("toast", "Pencairan dana ditandai sudah ditransfer.")?;
            Ok(Redirect::to("/admin"))
        }
        Err(ModerationError::Validation(msg)) => laravel::validation::invalid!(transfer_reference => msg),
        Err(ModerationError::NotFound) => Err(laravel::abort(404)),
        Err(ModerationError::Internal(err)) => Err(err),
    }
}

/// Rejects an organizer payout request with an admin explanation (`POST /admin/payouts/{payout}/reject`).
pub async fn reject_payout(
    Authenticated(admin): Authenticated<User>,
    mut payout: PayoutRequest,
    input: ValidRequest<RejectPayoutInput>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::access, ()).await?;
    payout.load((PayoutRequest::organizer, PayoutRequest::event)).await?;

    let (form, request) = input.into_parts();
    let admin_note = form.admin_note.trim().to_string();
    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();
    let payout_id = payout.id;

    let res = with_write_tx::<(), ModerationError, _, _>(|| {
        let admin_note = admin_note.clone();
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct StatusRow {
                status: String,
            }
            let status: Option<StatusRow> = db::table("payout_requests")
                .select(["status"])
                .filter(col("id").eq(payout_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(row) = status else {
                return Err(ModerationError::NotFound);
            };
            if row.status != PayoutStatus::Pending.as_str() && row.status != PayoutStatus::Approved.as_str() {
                return Err(ModerationError::Validation(
                    "Pengajuan pencairan ini sudah selesai atau ditolak.",
                ));
            }
            let rejected_str = PayoutStatus::Rejected.as_str();
            let admin_id = admin.id;
            db::query!(
                "UPDATE payout_requests \
                 SET status = {rejected_str}, reviewed_by_user_id = {admin_id}, admin_note = {admin_note}, updated_at = {now} \
                 WHERE id = {payout_id} AND status IN ('pending', 'approved')"
            )
            .update()
            .await?;

            audit::record_in_tx(
                Some(admin_id),
                "payout.rejected",
                "payout_request",
                payout_id,
                serde_json::json!({
                    "amount_idr": payout.net_amount_idr,
                    "admin_note": admin_note,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {
            if let Ok(Some(owner)) = User::find(payout.organizer.user_id).await {
                let _ = mail::to(&owner)
                    .send(build_branded_message(
                        format!("[Nesavent] Pengajuan Pencairan Ditolak - {}", payout.event.title),
                        format!("Pengajuan Pencairan Ditolak: {}", payout.event.title),
                        format!(
                            "Halo {},\n\n\
                            Pengajuan pencairan dana event {} ditolak oleh admin dengan catatan:\n{}\n\n\
                            Anda dapat mengajukan ulang setelah memperbaiki rincian rekening atau nominal.",
                            owner.name, payout.event.title, admin_note
                        ),
                        None,
                    ))
                    .await;
            }
            inertia::flash("toast", "Pengajuan pencairan dana ditolak.")?;
            Ok(Redirect::to("/admin"))
        }
        Err(ModerationError::Validation(msg)) => laravel::validation::invalid!(admin_note => msg),
        Err(ModerationError::NotFound) => Err(laravel::abort(404)),
        Err(ModerationError::Internal(err)) => Err(err),
    }
}
