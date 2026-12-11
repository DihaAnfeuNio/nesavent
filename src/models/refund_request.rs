use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::RefundStatus;
use crate::models::{Event, Order, User};

#[model]
pub struct RefundRequest {
    pub id: i64,
    pub order_id: i64,
    pub user_id: i64,
    pub event_id: i64,
    pub reviewed_by_user_id: Option<i64>,
    pub amount_idr: i64,
    pub reason: String,
    pub bank_destination: String,
    #[default]
    pub status: RefundStatus,
    pub review_note: Option<String>,
    pub reviewed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to(foreign_key = "reviewed_by_user_id")]
    pub reviewer: BelongsTo<Option<User>>,
}

#[factory(RefundRequest)]
pub struct RefundRequestFactory;

impl RefundRequestFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<RefundRequest> {
        create!(RefundRequest {
            order: Order::factory().paid(),
            user: User::factory(),
            event: Event::factory().published(),
            amount_idr: 50_000,
            reason: "Berhalangan hadir karena jadwal kuliah pengganti.",
            bank_destination: "BCA 1234567890 a.n. Mahasiswa UNESA",
            status: RefundStatus::Pending,
        })
    }
}
