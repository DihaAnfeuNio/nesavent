use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PaymentWebhookEvent {
    pub id: i64,
    pub provider: String,
    pub external_event_id: String,
    pub order_code: String,
    pub payload_json: String,
    pub processed_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
