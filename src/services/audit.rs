use laravel::model::create;

use crate::models::AuditLog;

/// Records an immutable audit trail entry for admin moderation or critical organizer mutations.
pub async fn record(
    actor_user_id: Option<i64>,
    action: &str,
    target_type: &str,
    target_id: i64,
    metadata: serde_json::Value,
    ip: Option<&str>,
) -> laravel::Result<()> {
    let metadata_json = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".to_string());
    let created_at = laravel::now().timestamp();

    create!(AuditLog {
        actor_user_id,
        action: action.to_string(),
        target_type: target_type.to_string(),
        target_id,
        metadata_json,
        ip_address: ip.map(str::to_string),
        created_at,
    })
    .await?;

    Ok(())
}
