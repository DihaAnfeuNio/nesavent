use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, Ticket, User};

#[model(table = "event_feedbacks")]
pub struct EventFeedback {
    pub id: i64,
    pub ticket_id: i64,
    pub event_id: i64,
    pub user_id: i64,
    pub rating: i64,
    pub comment: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(EventFeedback)]
pub struct EventFeedbackFactory;

impl EventFeedbackFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventFeedback> {
        create!(EventFeedback {
            ticket: Ticket::factory(),
            event: Event::factory(),
            user: User::factory(),
            rating: 5,
            comment: Some("Acara sangat informatif dan tertib."),
        })
    }
}
