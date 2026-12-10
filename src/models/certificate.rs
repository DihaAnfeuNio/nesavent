use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, Ticket, User};

#[model(route_key = "certificate_code")]
pub struct Certificate {
    pub id: i64,
    pub ticket_id: i64,
    pub event_id: i64,
    pub user_id: i64,
    pub certificate_code: String,
    pub recipient_name: String,
    pub issued_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(Certificate)]
pub struct CertificateFactory;

impl CertificateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Certificate> {
        let left = fake.unique().alphanumeric(4).to_ascii_uppercase();
        let right = fake.unique().alphanumeric(4).to_ascii_uppercase();

        create!(Certificate {
            ticket: Ticket::factory(),
            event: Event::factory().published(),
            user: User::factory(),
            certificate_code: format!("NSV-CERT-{left}-{right}"),
            recipient_name: fake.name(),
            issued_at: laravel::now().timestamp(),
        })
    }
}
