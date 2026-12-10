use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::unesa::{CampusLocation, EventStatus, Faculty, OrderStatus, TicketStatus};
use crate::models::{Event, Order, Ticket, TicketTier, User};
use crate::services::ordering::release_all_expired_orders;
use crate::services::ticket_crypto::{app_signing_key, sign_qr_payload};

#[derive(Clone, Debug, Serialize)]
pub struct MyTicketEventSummary {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub venue_name: String,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    pub status: EventStatus,
    pub certificate_enabled: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MyTicketItemProp {
    pub id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub qr_payload: String,
    pub tier_name: String,
    pub price_idr: i64,
    pub order_code: String,
    pub certificate_eligible: bool,
    pub certificate_code: Option<String>,
    pub certificate_download_url: Option<String>,
    pub event: MyTicketEventSummary,
}

#[derive(Clone, Debug, Serialize)]
pub struct PendingOrderSummaryProp {
    pub id: i64,
    pub order_code: String,
    pub quantity: i64,
    pub total_idr: i64,
    pub expires_at: Timestamp,
    pub event_title: String,
    pub event_slug: String,
    pub tier_name: String,
}

/// Lists the authenticated user's issued digital e-tickets and pending orders (`GET /tickets`).
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let now = laravel::now().timestamp();
    let _ = release_all_expired_orders(now).await;

    let raw_tickets = Ticket::query()
        .with((Ticket::event, Ticket::ticket_tier, Ticket::order, Ticket::certificate))
        .filter(Ticket::user_id.eq(user.id))
        .order_by(Ticket::id.desc())
        .get()
        .await?;

    let key = app_signing_key();
    let tickets: Vec<MyTicketItemProp> = raw_tickets
        .into_iter()
        .map(|ticket| {
            let ev: &Event = &ticket.event;
            let tier: &TicketTier = &ticket.ticket_tier;
            let order: &Order = &ticket.order;
            let qr_payload = sign_qr_payload(&key, ticket.event_id, &ticket.ticket_code);
            let certificate_eligible = ev.certificate_enabled
                && ev.status != EventStatus::Cancelled
                && ticket.status == TicketStatus::Valid
                && ticket.checked_in_at.is_some();
            let certificate_code = if certificate_eligible {
                ticket.certificate.as_ref().map(|c| c.certificate_code.clone())
            } else {
                None
            };
            let certificate_download_url =
                certificate_eligible.then(|| format!("/tickets/{}/certificate.pdf", ticket.id));

            MyTicketItemProp {
                id: ticket.id,
                ticket_code: ticket.ticket_code,
                attendee_name: ticket.attendee_name,
                attendee_nim: ticket.attendee_nim,
                status: ticket.status,
                checked_in_at: ticket.checked_in_at,
                created_at: ticket.created_at,
                qr_payload,
                tier_name: tier.name.clone(),
                price_idr: tier.price_idr,
                order_code: order.order_code.clone(),
                certificate_eligible,
                certificate_code,
                certificate_download_url,
                event: MyTicketEventSummary {
                    id: ev.id,
                    title: ev.title.clone(),
                    slug: ev.slug.clone(),
                    venue_name: ev.venue_name.clone(),
                    campus_location: ev.campus_location,
                    faculty: ev.faculty,
                    start_at: ev.start_at,
                    end_at: ev.end_at,
                    status: ev.status,
                    certificate_enabled: ev.certificate_enabled,
                },
            }
        })
        .collect();

    let raw_pending = Order::query()
        .with((Order::event, Order::ticket_tier))
        .filter(Order::user_id.eq(user.id) & Order::status.eq(OrderStatus::Pending))
        .order_by(Order::id.desc())
        .get()
        .await?;

    let pending_orders: Vec<PendingOrderSummaryProp> = raw_pending
        .into_iter()
        .map(|order| PendingOrderSummaryProp {
            id: order.id,
            order_code: order.order_code,
            quantity: order.quantity,
            total_idr: order.total_idr,
            expires_at: order.expires_at,
            event_title: order.event.title.clone(),
            event_slug: order.event.slug.clone(),
            tier_name: order.ticket_tier.name.clone(),
        })
        .collect();

    Ok(inertia::render(
        "Tickets/Index",
        props! {
            tickets,
            pending_orders,
        },
    ))
}
