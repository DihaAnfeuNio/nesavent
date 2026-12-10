use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, TicketTier, User};

#[model]
pub struct EventWaitlist {
    pub id: i64,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub user_id: i64,
    pub notified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(EventWaitlist)]
pub struct EventWaitlistFactory;

impl EventWaitlistFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventWaitlist> {
        create!(EventWaitlist {
            event: Event::factory(),
            ticket_tier: TicketTier::factory(),
            user: User::factory(),
            notified_at: None::<Timestamp>,
        })
    }
}
