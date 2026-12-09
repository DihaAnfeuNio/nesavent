use laravel::db::sqlx;
use laravel::model::create;

use crate::models::AuditLog;
use crate::services::sqlite_tx::format_sqlite_timestamp;

/// Actor and request metadata captured for writing an audit log inside a service transaction.
#[derive(Clone, Debug)]
pub struct AuditContext {
    pub actor_user_id: Option<i64>,
    pub ip: Option<String>,
}

/// Records an immutable audit trail entry using an existing SQLite transaction connection.
pub async fn record_in_tx(
    conn: &mut sqlx::SqliteConnection,
    actor_user_id: Option<i64>,
    action: &str,
    target_type: &str,
    target_id: i64,
    metadata: serde_json::Value,
    ip: Option<&str>,
) -> laravel::Result<()> {
    let metadata_json = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".to_string());
    let created_at = format_sqlite_timestamp(laravel::now().timestamp());

    sqlx::query(
        "INSERT INTO audit_logs (actor_user_id, action, target_type, target_id, metadata_json, ip_address, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(actor_user_id)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(metadata_json)
    .bind(ip)
    .bind(created_at)
    .execute(&mut *conn)
    .await
    .map_err(laravel::Error::from)?;

    Ok(())
}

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
