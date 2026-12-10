use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::OrganizerMemberRole;
use crate::models::{Organizer, User};

#[model]
pub struct OrganizerMember {
    pub id: i64,
    pub organizer_id: i64,
    pub user_id: i64,
    #[default]
    pub role: OrganizerMemberRole,
    pub invited_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<Organizer>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "invited_by")]
    pub inviter: BelongsTo<Option<User>>,
}

#[factory(OrganizerMember)]
pub struct OrganizerMemberFactory;

impl OrganizerMemberFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<OrganizerMember> {
        create!(OrganizerMember {
            organizer: Organizer::factory().approved(),
            user: User::factory(),
            role: OrganizerMemberRole::ScannerStaff,
            invited_by: None::<i64>,
        })
    }

    pub fn owner(self) -> Self {
        self.state(|member, _| member.role(OrganizerMemberRole::Owner))
    }

    pub fn manager(self) -> Self {
        self.state(|member, _| member.role(OrganizerMemberRole::Manager))
    }

    pub fn scanner_staff(self) -> Self {
        self.state(|member, _| member.role(OrganizerMemberRole::ScannerStaff))
    }
}
