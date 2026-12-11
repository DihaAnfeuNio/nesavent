use std::collections::BTreeMap;

use laravel::db;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::domain::unesa::{OrderApprovalStatus, OrderStatus};
use crate::models::{Event, Order, OrderAttendee, TicketTier, User};
use crate::services::ordering::{
    OrderError, ReserveTicketsParams, WebhookSettlementError, WebhookSettlementOutcome, WebhookSettlementParams,
    cancel_pending_order, confirm_simulated_payment, release_all_expired_orders, reserve_tickets,
    settle_order_from_webhook,
};
use crate::services::payment::{
    ActivePaymentProvider, DuitkuInvoiceParams, DuitkuStatusResponse, PaymentProvider, active_provider,
};

#[laravel::input]
#[validate(authenticated)]
pub struct AttendeeFormItem {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(max_length(20))]
    pub nim: Option<String>,
    #[serde(default)]
    pub custom_answers: BTreeMap<String, String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CheckoutInput {
    #[validate(required, min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(required, min_value(1), max_value(20))]
    pub quantity: i64,
    #[validate(required)]
    pub attendees: Vec<AttendeeFormItem>,
    #[validate(max_length(40))]
    pub promo_code: Option<String>,
}

fn handle_order_error(err: OrderError) -> laravel::Result<()> {
    match err {
        OrderError::Validation { field, message } => match field {
            "quantity" => laravel::validation::invalid!(quantity => message),
            "attendees" => laravel::validation::invalid!(attendees => message),
            "ticket_tier_id" => laravel::validation::invalid!(ticket_tier_id => message),
            "promo_code" => laravel::validation::invalid!(promo_code => message),
            _ => laravel::validation::invalid!(order => message),
        },
        OrderError::QuotaExhausted => {
            laravel::validation::invalid!(quantity => "Kuota tiket untuk tier ini tidak mencukupi atau sudah habis.")
        }
        OrderError::UnesaEligibilityRequired => {
            let msg = OrderError::UnesaEligibilityRequired.to_string();
            laravel::validation::invalid!(order => msg)
        }
        OrderError::Forbidden(msg) => laravel::abort!(403, "{msg}"),
        OrderError::NotFound(msg) => laravel::abort!(404, "{msg}"),
        OrderError::Internal(msg) => Err(laravel::Error::from(std::io::Error::other(msg))),
    }
}

async fn ensure_duitku_invoice(order: &mut Order, event_title: &str, tier_name: &str, user: &User) -> Option<String> {
    let ActivePaymentProvider::Duitku(duitku) = active_provider() else {
        return None;
    };
    if order.status != OrderStatus::Pending || order.payment_url.is_some() {
        return None;
    }
    if !duitku.is_configured() {
        return Some("Konfigurasi merchant Duitku belum lengkap.".to_string());
    }

    let now = laravel::now().timestamp();
    let remaining_secs = (order.expires_at.as_second() - now.as_second()).max(60);
    let expiry_period_minutes = ((remaining_secs + 59) / 60).clamp(1, 15);
    let app_cfg = laravel::config();
    let base_url = app_cfg.app.url.trim_end_matches('/');
    let callback_url = duitku
        .callback_url_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{base_url}/api/webhooks/payments/duitku"));
    let return_url = format!("{base_url}/orders/{}/pay", order.order_code);
    let raw_details = format!("{event_title} - {tier_name} ({}x)", order.quantity);
    let product_details: String = raw_details.chars().take(200).collect();

    match duitku
        .create_invoice(
            DuitkuInvoiceParams {
                order_code: order.order_code.clone(),
                amount_idr: order.total_idr,
                product_details,
                customer_name: user.name.clone(),
                customer_email: user.email.clone(),
                callback_url,
                return_url,
                expiry_period_minutes,
            },
            now.as_second().saturating_mul(1000),
        )
        .await
    {
        Ok(inv) => {
            let order_id = order.id;
            let pref = inv.reference.clone();
            let purl = inv.payment_url.clone();
            if let Err(err) = db::query!(
                "UPDATE orders SET payment_reference = {pref}, payment_url = {purl}, updated_at = {now} \
                 WHERE id = {order_id} AND status = 'pending'"
            )
            .update()
            .await
            {
                tracing::warn!(order_code = %order.order_code, error = %err, "Failed to persist Duitku invoice URL");
            }
            order.payment_reference = Some(inv.reference);
            order.payment_url = Some(inv.payment_url);
            None
        }
        Err(err) => {
            tracing::warn!(order_code = %order.order_code, error = %err, "Duitku createInvoice failed");
            Some("Gagal menghubungi gateway Duitku saat ini. Muat ulang halaman untuk mencoba lagi.".to_string())
        }
    }
}

/// Reserves paid tickets or issues free tickets immediately (`POST /events/{event}/checkout`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<CheckoutInput>,
) -> laravel::Result<Redirect> {
    let attendees = form
        .attendees
        .into_iter()
        .map(|a| OrderAttendee {
            name: a.name,
            nim: a.nim,
            custom_answers: a.custom_answers,
        })
        .collect();

    let mut order = match reserve_tickets(ReserveTicketsParams {
        user_id: user.id,
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        quantity: form.quantity,
        attendees,
        promo_code: form.promo_code,
        now: laravel::now().timestamp(),
    })
    .await
    {
        Ok(order) => order,
        Err(err) => {
            handle_order_error(err)?;
            unreachable!()
        }
    };

    if order.approval_status == OrderApprovalStatus::PendingApproval {
        inertia::flash(
            "toast",
            "Pendaftaran Anda telah diterima dan sedang menunggu persetujuan panitia.",
        )?;
        Ok(Redirect::to("/tickets"))
    } else if order.status == OrderStatus::Paid {
        let msg = if order.discount_idr > 0 && order.unit_price_idr > 0 {
            "Pesanan dengan kode promo 100% berhasil dikonfirmasi! E-tiket Anda sudah siap."
        } else {
            "Pendaftaran tiket gratis berhasil! E-tiket Anda sudah siap."
        };
        inertia::flash("toast", msg)?;
        Ok(Redirect::to("/tickets"))
    } else {
        let provider = active_provider();
        if matches!(provider, ActivePaymentProvider::Duitku(_)) {
            order.load((Order::event, Order::ticket_tier)).await?;
            let event_title = order.event.title.clone();
            let tier_name = order.ticket_tier.name.clone();
            let _ = ensure_duitku_invoice(&mut order, &event_title, &tier_name, &user).await;
        }
        let toast_msg = if provider.is_simulation() {
            "Tiket berhasil ditahan selama 15 menit. Selesaikan pembayaran QRIS simulasi sebelum waktu habis."
        } else if provider.provider_name() == "duitku" {
            "Tiket berhasil ditahan selama 15 menit. Lanjutkan pembayaran melalui halaman Duitku sebelum waktu habis."
        } else {
            "Tiket berhasil ditahan selama 15 menit. Pindai kode QRIS sebelum waktu habis untuk menerbitkan e-tiket."
        };
        inertia::flash("toast", toast_msg)?;
        Ok(Redirect::to(format!("/orders/{}/pay", order.order_code)))
    }
}

/// Displays the payment countdown and QRIS/Duitku checkout page (`GET /orders/{order}/pay`).
pub async fn show_pay(Authenticated(user): Authenticated<User>, mut order: Order) -> laravel::Result<Response> {
    laravel::abort_unless(order.user_id == user.id, 403)?;

    if order.approval_status == OrderApprovalStatus::PendingApproval {
        inertia::flash(
            "toast",
            "Pesanan ini masih menunggu persetujuan panitia sebelum pembayaran dibuka.",
        )?;
        return Ok(Redirect::to("/tickets").into_response());
    }
    if order.approval_status == OrderApprovalStatus::Rejected {
        laravel::abort!(403, "Pengajuan pendaftaran untuk pesanan ini ditolak panitia.");
    }

    let now = laravel::now().timestamp();
    if order.status == OrderStatus::Pending && order.expires_at <= now {
        let _ = release_all_expired_orders(now).await;
        order = Order::find_or_fail(order.id).await?;
    }

    order.load((Order::event, Order::ticket_tier)).await?;
    let event_title = order.event.title.clone();
    let tier_name = order.ticket_tier.name.clone();
    let gateway_error = ensure_duitku_invoice(&mut order, &event_title, &tier_name, &user).await;

    let event: &Event = &order.event;
    let tier: &TicketTier = &order.ticket_tier;

    let provider = active_provider();
    let payment_provider = provider.provider_name().to_string();
    let is_simulation = provider.is_simulation();
    let payment_url = order.payment_url.clone();
    let reference = order
        .payment_reference
        .clone()
        .unwrap_or_else(|| provider.create_qris_reference(&order.order_code, order.total_idr));
    let qris_payload = provider.build_qris_payload(&order.order_code, &reference, order.total_idr);
    let is_expired =
        order.status == OrderStatus::Expired || (order.status == OrderStatus::Pending && order.expires_at <= now);
    let attendees = order.attendees().unwrap_or_default();
    let server_now_ts = now.as_second();

    Ok(inertia::render(
        "Orders/Pay",
        props! {
            order,
            event,
            tier,
            attendees,
            qris_payload,
            payment_url,
            payment_provider,
            gateway_error,
            is_expired,
            is_simulation,
            server_now_ts,
        },
    )
    .into_response())
}

/// Applies a fetched Duitku `transactionStatus` result to a pending order.
/// Returns `Ok(true)` if settled/already paid, `Ok(false)` if still pending, or `Err(message)` on rejection/error.
pub async fn apply_duitku_status_response(
    order: &Order,
    status: DuitkuStatusResponse,
    now: laravel::time::Timestamp,
) -> Result<bool, String> {
    match status.status_code.as_str() {
        "00" => {
            let external_event_id = status
                .reference
                .unwrap_or_else(|| format!("{}:status:00", order.order_code));
            let amount_idr = status.amount_idr.unwrap_or(order.total_idr);

            match settle_order_from_webhook(WebhookSettlementParams {
                provider: "duitku",
                external_event_id,
                order_code: order.order_code.clone(),
                amount_idr,
                payload_json: status.raw_json,
                now,
            })
            .await
            {
                Ok(
                    WebhookSettlementOutcome::Settled { .. }
                    | WebhookSettlementOutcome::AlreadyPaid { .. }
                    | WebhookSettlementOutcome::AlreadyProcessed { .. },
                ) => Ok(true),
                Ok(WebhookSettlementOutcome::Rejected { reason, .. }) => Err(reason.to_string()),
                Err(WebhookSettlementError::AmountMismatch(msg) | WebhookSettlementError::NotFound(msg)) => Err(msg),
                Err(WebhookSettlementError::Internal(msg)) => Err(msg),
            }
        }
        "01" => Ok(false),
        code => Err(format!(
            "Pembayaran belum berhasil di Duitku (kode {code}: {}).",
            status.status_message
        )),
    }
}

/// Actively checks Duitku `transactionStatus` when callback delivery is delayed (`POST /orders/{order}/pay/verify`).
pub async fn verify_payment(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    laravel::abort_unless(order.user_id == user.id, 403)?;
    if order.approval_status != OrderApprovalStatus::Approved {
        laravel::abort!(403, "Pesanan belum disetujui panitia.");
    }

    if order.status == OrderStatus::Paid {
        inertia::flash("toast", "Pembayaran sudah terkonfirmasi! E-tiket Anda siap.")?;
        return Ok(Redirect::to("/tickets"));
    }

    let ActivePaymentProvider::Duitku(duitku) = active_provider() else {
        laravel::abort!(403, "Verifikasi status langsung hanya tersedia pada mode Duitku.");
    };

    let status = match duitku.check_transaction_status(&order.order_code).await {
        Ok(res) => res,
        Err(err) => laravel::validation::invalid!(order => err),
    };

    match apply_duitku_status_response(&order, status, laravel::now().timestamp()).await {
        Ok(true) => {
            inertia::flash("toast", "Pembayaran Duitku terkonfirmasi! E-tiket Anda kini aktif.")?;
            Ok(Redirect::to("/tickets"))
        }
        Ok(false) => {
            inertia::flash(
                "toast",
                "Pembayaran masih menunggu di Duitku. Selesaikan pembayaran lalu coba periksa kembali.",
            )?;
            Ok(Redirect::to(format!("/orders/{}/pay", order.order_code)))
        }
        Err(msg) => laravel::validation::invalid!(order => msg),
    }
}

/// Simulates instant QRIS settlement (`POST /orders/{order}/pay/simulate`).
pub async fn simulate_pay(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    laravel::abort_unless(order.user_id == user.id, 403)?;
    if order.approval_status != OrderApprovalStatus::Approved {
        laravel::abort!(403, "Pesanan belum disetujui panitia.");
    }
    if !active_provider().is_simulation() {
        laravel::abort!(403, "Simulasi pembayaran hanya tersedia pada mode simulator lokal.");
    }

    if let Err(err) = confirm_simulated_payment(order.id, user.id, laravel::now().timestamp()).await {
        handle_order_error(err)?;
    }

    inertia::flash("toast", "Pembayaran QRIS simulasi berhasil! E-tiket Anda kini aktif.")?;
    Ok(Redirect::to("/tickets"))
}

/// Cancels a pending order and releases its reserved quota (`POST /orders/{order}/cancel`).
pub async fn cancel(Authenticated(user): Authenticated<User>, mut order: Order) -> laravel::Result<Redirect> {
    laravel::abort_unless(order.user_id == user.id, 403)?;

    order.load(Order::event).await?;
    let slug = order.event.slug.clone();

    if let Err(err) = cancel_pending_order(order.id, user.id, laravel::now().timestamp()).await {
        handle_order_error(err)?;
    }

    inertia::flash("toast", "Pesanan berhasil dibatalkan dan kuota tiket telah dilepaskan.")?;
    Ok(Redirect::to(format!("/events/{slug}")))
}
