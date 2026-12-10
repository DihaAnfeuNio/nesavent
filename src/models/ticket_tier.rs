use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, EventWaitlist, Order, Ticket};

#[model]
pub struct TicketTier {
    pub id: i64,
    pub event_id: i64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub price_idr: i64,
    pub quota: i64,
    #[default]
    pub sold_count: i64,
    #[default]
    pub reserved_count: i64,
    #[default]
    pub max_per_order: i64,
    pub sales_start_at: Option<Timestamp>,
    pub sales_end_at: Option<Timestamp>,
    #[default]
    pub is_active: bool,
    #[default]
    pub sort_order: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub waitlists: HasMany<EventWaitlist>,
}

impl TicketTier {
    /// Returns remaining purchasable capacity after subtracting sold and active reservations.
    pub fn available_quota(&self) -> i64 {
        (self.quota - self.sold_count - self.reserved_count).max(0)
    }
}

#[factory(TicketTier)]
pub struct TicketTierFactory;

impl TicketTierFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TicketTier> {
        let code = fake.unique().alphanumeric(4).to_ascii_uppercase();
        create!(TicketTier {
            event: Event::factory(),
            name: format!("Reguler {code}"),
            price_idr: 25_000,
            quota: 50,
            sold_count: 0,
            reserved_count: 0,
            max_per_order: 4,
            is_active: true,
            sort_order: 0,
        })
    }

    pub fn free(self) -> Self {
        self.state(|tier, _| tier.price_idr(0))
    }

    pub fn paid(self, price_idr: i64) -> Self {
        self.state(move |tier, _| tier.price_idr(price_idr))
    }
}
