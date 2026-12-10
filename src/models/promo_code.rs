use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::domain::unesa::PromoDiscountType;
use crate::models::{Event, Order};

#[model]
pub struct PromoCode {
    pub id: i64,
    pub event_id: i64,
    pub code: String,
    pub discount_type: PromoDiscountType,
    pub discount_value: i64,
    pub max_uses: i64,
    #[default]
    pub used_count: i64,
    pub expires_at: Option<Timestamp>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[has_many]
    pub orders: HasMany<Order>,
}

impl PromoCode {
    /// Computes the clamped IDR discount for a given order subtotal (`price_idr * quantity`).
    pub fn calculate_discount_idr(&self, subtotal_idr: i64) -> i64 {
        if subtotal_idr <= 0 || self.discount_value <= 0 {
            return 0;
        }
        let raw = match self.discount_type {
            PromoDiscountType::FixedIdr => self.discount_value,
            PromoDiscountType::Percent => {
                let pct = self.discount_value.clamp(0, 100) as i128;
                ((subtotal_idr as i128 * pct) / 100) as i64
            }
        };
        raw.clamp(0, subtotal_idr)
    }
}

#[factory(PromoCode)]
pub struct PromoCodeFactory;

impl PromoCodeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PromoCode> {
        let suffix = fake.unique().alphanumeric(6).to_ascii_uppercase();
        create!(PromoCode {
            event: Event::factory(),
            code: format!("PROMO{suffix}"),
            discount_type: PromoDiscountType::FixedIdr,
            discount_value: 10_000,
            max_uses: 10,
            used_count: 0,
            expires_at: None::<Timestamp>,
            is_active: true,
        })
    }

    pub fn percent(self, percent: i64) -> Self {
        self.state(move |promo, _| promo.discount_type(PromoDiscountType::Percent).discount_value(percent))
    }

    pub fn fixed_idr(self, amount: i64) -> Self {
        self.state(move |promo, _| promo.discount_type(PromoDiscountType::FixedIdr).discount_value(amount))
    }

    pub fn inactive(self) -> Self {
        self.state(|promo, _| promo.is_active(false))
    }
}
