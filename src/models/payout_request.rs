use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::PayoutStatus;
use crate::models::{Event, Organizer, User};

#[model]
pub struct PayoutRequest {
    pub id: i64,
    pub organizer_id: i64,
    pub event_id: i64,
    pub requested_by_user_id: i64,
    pub reviewed_by_user_id: Option<i64>,
    pub gross_amount_idr: i64,
    #[default]
    pub platform_fee_idr: i64,
    pub net_amount_idr: i64,
    pub bank_name: String,
    pub account_number: String,
    pub account_holder: String,
    pub notes: Option<String>,
    #[default]
    pub status: PayoutStatus,
    pub admin_note: Option<String>,
    pub transfer_reference: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<Organizer>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to(foreign_key = "requested_by_user_id")]
    pub requester: BelongsTo<User>,
    #[belongs_to(foreign_key = "reviewed_by_user_id")]
    pub reviewer: BelongsTo<Option<User>>,
}

#[factory(PayoutRequest)]
pub struct PayoutRequestFactory;

impl PayoutRequestFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PayoutRequest> {
        create!(PayoutRequest {
            organizer: Organizer::factory().approved(),
            event: Event::factory().published(),
            requester: User::factory(),
            gross_amount_idr: 100_000,
            platform_fee_idr: 0,
            net_amount_idr: 100_000,
            bank_name: "Bank Jatim",
            account_number: "001122334455",
            account_holder: "Bendahara BEM UNESA",
            status: PayoutStatus::Pending,
        })
    }
}
