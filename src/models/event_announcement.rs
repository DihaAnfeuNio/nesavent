use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, User};

#[model]
pub struct EventAnnouncement {
    pub id: i64,
    pub event_id: i64,
    pub sent_by_user_id: i64,
    pub subject: String,
    pub body: String,
    #[default]
    pub recipient_count: i64,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to(foreign_key = "sent_by_user_id")]
    pub sender: BelongsTo<User>,
}

#[factory(EventAnnouncement)]
pub struct EventAnnouncementFactory;

impl EventAnnouncementFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventAnnouncement> {
        create!(EventAnnouncement {
            event: Event::factory().published(),
            sender: User::factory(),
            subject: "Pembaruan Jadwal Acara",
            body: "Mohon hadir 30 menit sebelum acara dimulai.",
            recipient_count: 0,
        })
    }
}
