use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::{CampusLocation, Faculty, UserRole, is_unesa_eligible};
use crate::models::{Order, Organizer, Ticket};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub role: UserRole,
    pub nim: Option<String>,
    pub faculty: Option<Faculty>,
    pub study_program: Option<String>,
    pub campus: Option<CampusLocation>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_one]
    pub organizer: HasOne<Option<Organizer>>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
}

impl User {
    /// Returns true if the account has platform admin privileges.
    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }

    /// Returns true if the user qualifies as UNESA civitas via email or student profile.
    pub fn is_unesa_eligible(&self) -> bool {
        is_unesa_eligible(
            &self.email,
            self.nim.as_deref(),
            self.faculty.map(|faculty| faculty.as_str()),
        )
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            role: UserRole::User,
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::Admin))
    }

    pub fn unesa_student(self) -> Self {
        self.state(|user, fake| {
            let suffix = fake.unique().number(10_000..=99_999);
            user.nim(Some(format!("230512{suffix}")))
                .faculty(Some(Faculty::FT))
                .study_program(Some("S1 Teknik Informatika"))
                .campus(Some(CampusLocation::Ketintang))
        })
    }
}
