use std::collections::BTreeMap;

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::domain::unesa::{OrderApprovalStatus, OrderStatus, PaymentMethod};
use crate::models::{Event, PromoCode, Ticket, TicketTier, User};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderAttendee {
    pub name: String,
    pub nim: Option<String>,
    #[serde(default)]
    pub custom_answers: BTreeMap<String, String>,
}

#[model(route_key = "order_code")]
pub struct Order {
    pub id: i64,
    pub order_code: String,
    pub user_id: i64,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub quantity: i64,
    pub unit_price_idr: i64,
    pub promo_code_id: Option<i64>,
    #[default]
    pub discount_idr: i64,
    pub total_idr: i64,
    #[default]
    pub status: OrderStatus,
    #[default]
    pub approval_status: OrderApprovalStatus,
    pub approval_note: Option<String>,
    pub approved_by_user_id: Option<i64>,
    pub approved_at: Option<Timestamp>,
    pub payment_method: PaymentMethod,
    pub payment_reference: Option<String>,
    pub payment_url: Option<String>,
    pub expires_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub attendees_json: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
    #[belongs_to]
    pub promo_code: BelongsTo<Option<PromoCode>>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
}

impl Order {
    /// Parses the serialized attendee snapshot stored at checkout.
    pub fn attendees(&self) -> serde_json::Result<Vec<OrderAttendee>> {
        serde_json::from_str(&self.attendees_json)
    }
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Order> {
        let code = fake.unique().alphanumeric(8).to_ascii_uppercase();
        let attendees_json = serde_json::to_string(&[OrderAttendee {
            name: fake.name(),
            nim: None,
            custom_answers: BTreeMap::new(),
        }])
        .unwrap_or_else(|_| "[]".to_string());

        create!(Order {
            order_code: format!("ORD-{code}"),
            user: User::factory(),
            event: Event::factory(),
            ticket_tier: TicketTier::factory(),
            quantity: 1,
            unit_price_idr: 25_000,
            total_idr: 25_000,
            status: OrderStatus::Pending,
            payment_method: PaymentMethod::SimulatedQris,
            payment_reference: Some(format!("QRIS-{code}")),
            expires_at: laravel::now().plus(15.minutes()).timestamp(),
            attendees_json,
        })
    }

    pub fn paid(self) -> Self {
        self.state(|order, _| {
            order
                .status(OrderStatus::Paid)
                .paid_at(Some(laravel::now().timestamp()))
        })
    }

    pub fn free(self) -> Self {
        self.state(|order, _| {
            order
                .unit_price_idr(0)
                .total_idr(0)
                .payment_method(PaymentMethod::Free)
                .payment_reference(None::<String>)
                .status(OrderStatus::Paid)
                .paid_at(Some(laravel::now().timestamp()))
        })
    }

    pub fn expired(self) -> Self {
        self.state(|order, _| {
            order
                .status(OrderStatus::Expired)
                .expires_at(laravel::now().minus(5.minutes()).timestamp())
        })
    }

    pub fn cancelled(self) -> Self {
        self.state(|order, _| order.status(OrderStatus::Cancelled))
    }
}
