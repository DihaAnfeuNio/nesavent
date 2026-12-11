use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Organizer, User};

#[model]
pub struct OrganizerFollower {
    pub id: i64,
    pub organizer_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<Organizer>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(OrganizerFollower)]
pub struct OrganizerFollowerFactory;

impl OrganizerFollowerFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<OrganizerFollower> {
        create!(OrganizerFollower {
            organizer: Organizer::factory().approved(),
            user: User::factory(),
        })
    }
}
