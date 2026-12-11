use laravel::db::{self, col};
use laravel::inertia;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::unesa::{OrderStatus, PayoutStatus, RefundStatus, TicketStatus};
use crate::http::handlers::organizer_events::require_event_mutator_organizer;
use crate::models::{Event, PayoutRequest, RefundRequest, TicketTier, User};
use crate::services::audit;
use crate::services::db_tx::with_write_tx;
use crate::services::mail_template::build_branded_message;
use crate::services::ordering::{dispatch_tier_quota_updates, dispatch_waitlist_notifications};

#[derive(Clone, Debug, Serialize)]
pub struct EventPayoutSummaryProp {
    pub paid_revenue_idr: i64,
    pub committed_payout_idr: i64,
    pub pending_refund_idr: i64,
    pub available_idr: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePayoutInput {
    #[validate(min_value(1).message("Nominal pencairan harus lebih dari Rp 0."))]
    pub amount_idr: i64,
    #[validate(
        required.message("Nama bank / e-wallet tujuan wajib diisi."),
        min_length(2).message("Nama bank minimal 2 karakter."),
        max_length(80).message("Nama bank maksimal 80 karakter.")
    )]
    pub bank_name: String,
    #[validate(
        required.message("Nomor rekening tujuan wajib diisi."),
        min_length(4).message("Nomor rekening minimal 4 karakter."),
        max_length(50).message("Nomor rekening maksimal 50 karakter.")
    )]
    pub account_number: String,
    #[validate(
        required.message("Nama pemilik rekening wajib diisi."),
        min_length(2).message("Nama pemilik rekening minimal 2 karakter."),
        max_length(120).message("Nama pemilik rekening maksimal 120 karakter.")
    )]
    pub account_holder: String,
    #[validate(max_length(500).message("Catatan maksimal 500 karakter."))]
    pub notes: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RejectRefundInput {
    #[validate(
        required.message("Alasan penolakan refund wajib diisi."),
        min_length(5).message("Alasan penolakan minimal 5 karakter."),
        max_length(500).message("Alasan penolakan maksimal 500 karakter.")
    )]
    pub review_note: String,
}

#[derive(Debug)]
enum FinanceError {
    Validation(&'static str, String),
    NotFound,
    Internal(laravel::Error),
}

impl From<laravel::Error> for FinanceError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err)
    }
}

/// Computes available net revenue for payout requests on a specific event.
pub(crate) async fn compute_event_payout_summary(event_id: i64) -> laravel::Result<EventPayoutSummaryProp> {
    let paid_revenue_idr = db::query!(
        "SELECT CAST(COALESCE(SUM(total_idr), 0) AS BIGINT) AS total FROM orders WHERE event_id = {event_id} AND status = 'paid'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let committed_payout_idr = db::query!(
        "SELECT CAST(COALESCE(SUM(gross_amount_idr), 0) AS BIGINT) AS total FROM payout_requests \
         WHERE event_id = {event_id} AND status IN ('pending', 'approved', 'paid')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let pending_refund_idr = db::query!(
        "SELECT CAST(COALESCE(SUM(amount_idr), 0) AS BIGINT) AS total FROM refund_requests \
         WHERE event_id = {event_id} AND status = 'pending'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let available_idr = (paid_revenue_idr - committed_payout_idr - pending_refund_idr).max(0);

    Ok(EventPayoutSummaryProp {
        paid_revenue_idr,
        committed_payout_idr,
        pending_refund_idr,
        available_idr,
    })
}

/// Submits an organizer payout request (`POST /organizer/events/{event}/payouts`).
pub async fn store_payout(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<StorePayoutInput>,
) -> laravel::Result<Redirect> {
    let organizer = require_event_mutator_organizer(&user, &event).await?;
    let (form, request) = input.into_parts();
    let ip = request.ip().to_string();

    let bank_name = form.bank_name.trim().to_string();
    let account_number = form.account_number.trim().to_string();
    let account_holder = form.account_holder.trim().to_string();
    let notes = form
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let result = with_write_tx::<(), FinanceError, _, _>(|| {
        let bank_name = bank_name.clone();
        let account_number = account_number.clone();
        let account_holder = account_holder.clone();
        let notes = notes.clone();
        let event_slug = event.slug.clone();
        let ip = ip.clone();
        async move {
            let summary = compute_event_payout_summary(event.id).await?;
            if summary.available_idr <= 0 {
                return Err(FinanceError::Validation(
                    "amount_idr",
                    "Belum ada saldo penjualan yang tersedia untuk dicairkan.".to_string(),
                ));
            }
            if form.amount_idr > summary.available_idr {
                return Err(FinanceError::Validation(
                    "amount_idr",
                    format!(
                        "Nominal pencairan melebihi saldo tersedia (maksimal Rp {}).",
                        summary.available_idr
                    ),
                ));
            }
            if summary.available_idr >= 10_000 && form.amount_idr < 10_000 {
                return Err(FinanceError::Validation(
                    "amount_idr",
                    "Minimal pengajuan pencairan dana adalah Rp 10.000.".to_string(),
                ));
            }
            if summary.available_idr < 10_000 && form.amount_idr != summary.available_idr {
                return Err(FinanceError::Validation(
                    "amount_idr",
                    "Saldo di bawah Rp 10.000 harus diajukan sekaligus sesuai total saldo tersedia.".to_string(),
                ));
            }

            let created = create!(PayoutRequest {
                organizer_id: organizer.id,
                event_id: event.id,
                requested_by_user_id: user.id,
                gross_amount_idr: form.amount_idr,
                platform_fee_idr: 0,
                net_amount_idr: form.amount_idr,
                bank_name: bank_name.clone(),
                account_number: account_number.clone(),
                account_holder: account_holder.clone(),
                notes: notes.clone(),
                status: PayoutStatus::Pending,
            })
            .await?;

            audit::record_in_tx(
                Some(user.id),
                "payout.requested",
                "payout_request",
                created.id,
                serde_json::json!({
                    "event_id": event.id,
                    "event_slug": event_slug,
                    "amount_idr": form.amount_idr,
                    "bank_name": bank_name,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match result {
        Ok(()) => {
            inertia::flash("toast", "Pengajuan pencairan dana dikirim ke admin untuk verifikasi.")?;
            Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
        }
        Err(FinanceError::Validation(field, msg)) => match field {
            "amount_idr" => laravel::validation::invalid!(amount_idr => msg),
            _ => laravel::validation::invalid!(status => msg),
        },
        Err(FinanceError::NotFound) => Err(laravel::abort(404)),
        Err(FinanceError::Internal(err)) => Err(err),
    }
}

/// Approves a pending paid-order refund, cancels its order/tickets, and restores quota (`POST /organizer/events/{event}/refunds/{refund}/approve`).
pub async fn approve_refund(
    Authenticated(user): Authenticated<User>,
    event: Event,
    refund: RefundRequest,
    request: Request,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    if refund.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();
    let refund_id = refund.id;
    let order_id = refund.order_id;
    let buyer_id = refund.user_id;

    let tx_res = with_write_tx::<(i64, i64, i64), FinanceError, _, _>(|| {
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct RefundLockRow {
                status: String,
                amount_idr: i64,
            }

            let row: Option<RefundLockRow> = db::table("refund_requests")
                .select(["status", "amount_idr"])
                .filter(col("id").eq(refund_id) & col("event_id").eq(event.id))
                .lock_for_update()
                .first()
                .await?;

            let Some(ref_row) = row else {
                return Err(FinanceError::NotFound);
            };
            let current_status: RefundStatus = ref_row
                .status
                .parse()
                .map_err(|_| FinanceError::Validation("refund", "Status refund tidak valid.".to_string()))?;
            if current_status != RefundStatus::Pending {
                return Err(FinanceError::Validation(
                    "refund",
                    "Hanya pengajuan refund yang masih menunggu persetujuan yang dapat diproses.".to_string(),
                ));
            }

            #[derive(db::FromRow)]
            struct OrderLockRow {
                ticket_tier_id: i64,
                quantity: i64,
                status: String,
                order_code: String,
            }

            let order_row: Option<OrderLockRow> = db::table("orders")
                .select(["ticket_tier_id", "quantity", "status", "order_code"])
                .filter(col("id").eq(order_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(ord) = order_row else {
                return Err(FinanceError::NotFound);
            };
            if ord.status != OrderStatus::Paid.as_str() {
                return Err(FinanceError::Validation(
                    "refund",
                    "Pesanan ini tidak lagi berstatus lunas.".to_string(),
                ));
            }

            let checked_in_count = db::query!(
                "SELECT COUNT(*) AS cnt FROM tickets WHERE order_id = {order_id} AND checked_in_at IS NOT NULL"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
            if checked_in_count > 0 {
                return Err(FinanceError::Validation(
                    "refund",
                    "Tiket pada pesanan ini sudah melakukan check-in dan tidak dapat direfund.".to_string(),
                ));
            }

            let tier_id = ord.ticket_tier_id;
            let qty = ord.quantity;
            let _ = TicketTier::query()
                .filter(TicketTier::id.eq(tier_id))
                .first()
                .await?;

            let approved_str = RefundStatus::Approved.as_str();
            let reviewer_id = user.id;
            let note = "Refund disetujui panitia.";
            db::query!(
                "UPDATE refund_requests \
                 SET status = {approved_str}, reviewed_by_user_id = {reviewer_id}, review_note = {note}, \
                     reviewed_at = {now}, updated_at = {now} \
                 WHERE id = {refund_id} AND status = 'pending'"
            )
            .update()
            .await?;

            let cancelled_order = OrderStatus::Cancelled.as_str();
            db::query!(
                "UPDATE orders SET status = {cancelled_order}, updated_at = {now} WHERE id = {order_id} AND status = 'paid'"
            )
            .update()
            .await?;

            let cancelled_ticket = TicketStatus::Cancelled.as_str();
            db::query!(
                "UPDATE tickets SET status = {cancelled_ticket}, updated_at = {now} WHERE order_id = {order_id}"
            )
            .update()
            .await?;

            db::query!(
                "UPDATE ticket_tiers \
                 SET sold_count = CASE WHEN sold_count >= {qty} THEN sold_count - {qty} ELSE 0 END, \
                     updated_at = {now} \
                 WHERE id = {tier_id}"
            )
            .update()
            .await?;

            audit::record_in_tx(
                Some(reviewer_id),
                "refund.approved",
                "refund_request",
                refund_id,
                serde_json::json!({
                    "event_id": event.id,
                    "order_code": ord.order_code,
                    "amount_idr": ref_row.amount_idr,
                }),
                Some(&ip),
            )
            .await?;

            Ok((event.id, tier_id, ref_row.amount_idr))
        }
    })
    .await;

    match tx_res {
        Ok((ev_id, tier_id, amount_idr)) => {
            dispatch_waitlist_notifications(vec![(ev_id, tier_id)]).await;
            dispatch_tier_quota_updates([(ev_id, tier_id)]).await;

            if let Ok(Some(buyer)) = User::find(buyer_id).await {
                let _ = mail::to(&buyer)
                    .send(build_branded_message(
                        format!("[Nesavent] Pengajuan Refund Disetujui - {}", event.title),
                        format!("Pengajuan Refund Disetujui: {}", event.title),
                        format!(
                            "Halo {},\n\n\
                            Pengajuan refund Anda sebesar Rp {} untuk acara {} telah disetujui panitia. \
                            Tiket pada pesanan terkait otomatis dibatalkan dan dana akan diproses ke rekening tujuan.\n\n\
                            Terima kasih.",
                            buyer.name, amount_idr, event.title
                        ),
                        None,
                    ))
                    .await;
            }

            inertia::flash("toast", "Pengajuan refund disetujui dan kuota tier dikembalikan.")?;
            Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
        }
        Err(FinanceError::Validation(_, msg)) => laravel::validation::invalid!(status => msg),
        Err(FinanceError::NotFound) => Err(laravel::abort(404)),
        Err(FinanceError::Internal(err)) => Err(err),
    }
}

/// Rejects a pending paid-order refund with a review note (`POST /organizer/events/{event}/refunds/{refund}/reject`).
pub async fn reject_refund(
    Authenticated(user): Authenticated<User>,
    event: Event,
    refund: RefundRequest,
    input: ValidRequest<RejectRefundInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    if refund.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let (form, request) = input.into_parts();
    let review_note = form.review_note.trim().to_string();
    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();
    let refund_id = refund.id;
    let buyer_id = refund.user_id;

    let tx_res = with_write_tx::<(), FinanceError, _, _>(|| {
        let review_note = review_note.clone();
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct StatusRow {
                status: String,
            }
            let current: Option<StatusRow> = db::table("refund_requests")
                .select(["status"])
                .filter(col("id").eq(refund_id) & col("event_id").eq(event.id))
                .lock_for_update()
                .first()
                .await?;
            let Some(row) = current else {
                return Err(FinanceError::NotFound);
            };
            if row.status != RefundStatus::Pending.as_str() {
                return Err(FinanceError::Validation(
                    "refund",
                    "Hanya pengajuan refund yang masih menunggu persetujuan yang dapat ditolak.".to_string(),
                ));
            }

            let rejected_str = RefundStatus::Rejected.as_str();
            let reviewer_id = user.id;
            db::query!(
                "UPDATE refund_requests \
                 SET status = {rejected_str}, reviewed_by_user_id = {reviewer_id}, review_note = {review_note}, \
                     reviewed_at = {now}, updated_at = {now} \
                 WHERE id = {refund_id} AND status = 'pending'"
            )
            .update()
            .await?;

            audit::record_in_tx(
                Some(reviewer_id),
                "refund.rejected",
                "refund_request",
                refund_id,
                serde_json::json!({
                    "event_id": event.id,
                    "review_note": review_note,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match tx_res {
        Ok(()) => {
            if let Ok(Some(buyer)) = User::find(buyer_id).await {
                let _ = mail::to(&buyer)
                    .send(build_branded_message(
                        format!("[Nesavent] Pengajuan Refund Ditolak - {}", event.title),
                        format!("Pengajuan Refund Ditolak: {}", event.title),
                        format!(
                            "Halo {},\n\n\
                            Pengajuan refund Anda untuk acara {} ditolak oleh panitia dengan catatan:\n{}\n\n\
                            Tiket Anda tetap aktif dan dapat digunakan untuk check-in.",
                            buyer.name, event.title, review_note
                        ),
                        None,
                    ))
                    .await;
            }

            inertia::flash("toast", "Pengajuan refund ditolak dengan catatan untuk pembeli.")?;
            Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
        }
        Err(FinanceError::Validation(_, msg)) => laravel::validation::invalid!(review_note => msg),
        Err(FinanceError::NotFound) => Err(laravel::abort(404)),
        Err(FinanceError::Internal(err)) => Err(err),
    }
}
