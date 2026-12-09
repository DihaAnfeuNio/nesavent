use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct AuditLog {
    pub id: i64,
    pub actor_user_id: Option<i64>,
    pub action: String,
    pub target_type: String,
    pub target_id: i64,
    pub metadata_json: String,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to(foreign_key = "actor_user_id")]
    pub actor: BelongsTo<Option<User>>,
}
