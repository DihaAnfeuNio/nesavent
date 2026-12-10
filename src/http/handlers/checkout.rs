use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::domain::unesa::OrderStatus;
use crate::models::{Event, Order, OrderAttendee, TicketTier, User};
use crate::services::ordering::{
    OrderError, ReserveTicketsParams, cancel_pending_order, confirm_simulated_payment, release_all_expired_orders,
    reserve_tickets,
};
use crate::services::payment::{PaymentProvider, active_provider};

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

    let order = match reserve_tickets(ReserveTicketsParams {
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

    if order.status == OrderStatus::Paid {
        let msg = if order.discount_idr > 0 && order.unit_price_idr > 0 {
            "Pesanan dengan kode promo 100% berhasil dikonfirmasi! E-tiket Anda sudah siap."
        } else {
            "Pendaftaran tiket gratis berhasil! E-tiket Anda sudah siap."
        };
        inertia::flash("toast", msg)?;
        Ok(Redirect::to("/tickets"))
    } else {
        let is_simulation = active_provider().is_simulation();
        let toast_msg = if is_simulation {
            "Tiket berhasil ditahan selama 15 menit. Selesaikan pembayaran QRIS simulasi sebelum waktu habis."
        } else {
            "Tiket berhasil ditahan selama 15 menit. Pindai kode QRIS sebelum waktu habis untuk menerbitkan e-tiket."
        };
        inertia::flash("toast", toast_msg)?;
        Ok(Redirect::to(format!("/orders/{}/pay", order.order_code)))
    }
}

/// Displays the simulated QRIS payment countdown page (`GET /orders/{order}/pay`).
pub async fn show_pay(Authenticated(user): Authenticated<User>, mut order: Order) -> laravel::Result<Page> {
    laravel::abort_unless(order.user_id == user.id, 403)?;

    let now = laravel::now().timestamp();
    if order.status == OrderStatus::Pending && order.expires_at <= now {
        let _ = release_all_expired_orders(now).await;
        order = Order::find_or_fail(order.id).await?;
    }

    order.load((Order::event, Order::ticket_tier)).await?;
    let event: &Event = &order.event;
    let tier: &TicketTier = &order.ticket_tier;

    let provider = active_provider();
    let is_simulation = provider.is_simulation();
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
            is_expired,
            is_simulation,
            server_now_ts,
        },
    ))
}

/// Simulates instant QRIS settlement (`POST /orders/{order}/pay/simulate`).
pub async fn simulate_pay(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    laravel::abort_unless(order.user_id == user.id, 403)?;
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
