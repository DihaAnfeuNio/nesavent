use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::domain::unesa::{CampusLocation, Faculty, OrgType, OrganizerStatus};
use crate::models::{Event, OrganizerFollower, OrganizerMember, PayoutRequest, User};

#[model]
pub struct Organizer {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub slug: String,
    pub org_type: OrgType,
    pub faculty: Option<Faculty>,
    pub campus_location: CampusLocation,
    pub description: String,
    pub contact_info: String,
    pub logo_path: Option<String>,
    #[default]
    pub status: OrganizerStatus,
    pub rejection_reason: Option<String>,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "reviewed_by")]
    pub reviewer: BelongsTo<Option<User>>,
    #[has_many]
    pub events: HasMany<Event>,
    #[has_many]
    pub members: HasMany<OrganizerMember>,
    #[has_many]
    pub payout_requests: HasMany<PayoutRequest>,
    #[has_many]
    pub followers: HasMany<OrganizerFollower>,
}

#[factory(Organizer)]
pub struct OrganizerFactory;

impl OrganizerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organizer> {
        let code = fake.unique().alphanumeric(6).to_ascii_lowercase();
        let name = format!("Organisasi Kampus UNESA {code}");
        let slug = name.slug();

        create!(Organizer {
            user: User::factory(),
            name,
            slug,
            org_type: OrgType::Ukm,
            faculty: Some(Faculty::LINTAS_FAKULTAS),
            campus_location: CampusLocation::Ketintang,
            description: "Organisasi kemahasiswaan di lingkungan Universitas Negeri Surabaya.",
            contact_info: format!("@unesa_org_{code} / 081234567890"),
            status: OrganizerStatus::Pending,
        })
    }

    pub fn approved(self) -> Self {
        self.state(|organizer, _| {
            organizer
                .status(OrganizerStatus::Approved)
                .reviewed_at(Some(laravel::now().timestamp()))
        })
    }

    pub fn rejected(self, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        self.state(move |organizer, _| {
            organizer
                .status(OrganizerStatus::Rejected)
                .rejection_reason(Some(reason.as_str()))
                .reviewed_at(Some(laravel::now().timestamp()))
        })
    }

    pub fn suspended(self) -> Self {
        self.state(|organizer, _| organizer.status(OrganizerStatus::Suspended))
    }
}
