use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::domain::unesa::{AudienceType, CampusLocation, EventCategory, EventStatus, Faculty};
use crate::models::{Certificate, EventWaitlist, Order, Organizer, PromoCode, Ticket, TicketTier};

#[model(route_key = "slug")]
pub struct Event {
    pub id: i64,
    pub organizer_id: i64,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub description: String,
    pub poster_path: Option<String>,
    pub category: EventCategory,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub venue_name: String,
    pub audience_type: AudienceType,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    #[default]
    pub status: EventStatus,
    #[default]
    pub certificate_enabled: bool,
    pub certificate_title_override: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<Organizer>,
    #[has_many]
    pub ticket_tiers: HasMany<TicketTier>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub promo_codes: HasMany<PromoCode>,
    #[has_many]
    pub waitlists: HasMany<EventWaitlist>,
    #[has_many]
    pub certificates: HasMany<Certificate>,
}

#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        let code = fake.unique().alphanumeric(6).to_ascii_lowercase();
        let title = format!("Kegiatan Kampus UNESA {code}");
        let slug = title.slug();
        let start_at = fake.future(14.days());
        let end_at = start_at.plus(3.hours());

        create!(Event {
            organizer: Organizer::factory().approved(),
            title,
            slug,
            summary: "Agenda kegiatan mahasiswa dan civitas akademika Universitas Negeri Surabaya.",
            description: "Deskripsi lengkap acara kampus UNESA lengkap dengan informasi pembicara dan jadwal.",
            category: EventCategory::SeminarWorkshop,
            campus_location: CampusLocation::Ketintang,
            faculty: Faculty::FT,
            venue_name: "Auditorium Utama Kampus Ketintang UNESA",
            audience_type: AudienceType::Public,
            start_at,
            end_at,
            status: EventStatus::Draft,
        })
    }

    pub fn published(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Published))
    }

    pub fn closed(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Closed))
    }

    pub fn cancelled(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Cancelled))
    }

    pub fn unesa_only(self) -> Self {
        self.state(|event, _| event.audience_type(AudienceType::UnesaOnly))
    }
}
