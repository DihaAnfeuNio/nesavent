use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, User};

#[model]
pub struct EventBookmark {
    pub id: i64,
    pub user_id: i64,
    pub event_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
}

#[factory(EventBookmark)]
pub struct EventBookmarkFactory;

impl EventBookmarkFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventBookmark> {
        create!(EventBookmark {
            user: User::factory(),
            event: Event::factory().published(),
        })
    }
}
