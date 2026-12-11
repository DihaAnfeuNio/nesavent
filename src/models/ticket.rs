use laravel::model::{BelongsTo, Faker, HasOne, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::TicketStatus;
use crate::models::{Certificate, Event, Order, TicketTier, User};

#[model]
pub struct Ticket {
    pub id: i64,
    pub order_id: i64,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub user_id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub custom_answers_json: Option<String>,
    #[default]
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
    pub checked_in_by: Option<i64>,
    pub reminder_sent_at: Option<Timestamp>,
    pub transferred_from_user_id: Option<i64>,
    pub transferred_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "checked_in_by")]
    pub checked_in_staff: BelongsTo<Option<User>>,
    #[has_one]
    pub certificate: HasOne<Option<Certificate>>,
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        let left = fake.unique().alphanumeric(4).to_ascii_uppercase();
        let right = fake.unique().alphanumeric(4).to_ascii_uppercase();

        create!(Ticket {
            order: Order::factory().paid(),
            event: Event::factory().published(),
            ticket_tier: TicketTier::factory(),
            user: User::factory(),
            ticket_code: format!("NSV-{left}-{right}"),
            attendee_name: fake.name(),
            status: TicketStatus::Valid,
        })
    }

    pub fn cancelled(self) -> Self {
        self.state(|ticket, _| ticket.status(TicketStatus::Cancelled))
    }

    pub fn checked_in(self, staff_user_id: i64) -> Self {
        self.state(move |ticket, _| {
            ticket
                .checked_in_at(Some(laravel::now().timestamp()))
                .checked_in_by(Some(staff_user_id))
        })
    }
}
