use std::future::Future;
use std::time::Duration;

use laravel::db;
use laravel::time::Timestamp;

/// Returns `true` when the active default database connection (or compile-time profile) is PostgreSQL.
pub fn is_postgres() -> bool {
    db::default_connection()
        .map(|c| c.driver() == db::Driver::Postgres)
        .unwrap_or(cfg!(all(feature = "postgres", not(feature = "sqlite"))))
}

/// Formats a `Timestamp` as RFC 3339 with microsecond UTC precision (`YYYY-MM-DDTHH:MM:SS.ffffff+00:00`).
pub fn format_db_timestamp(ts: Timestamp) -> String {
    ts.strftime("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string()
}

fn is_transient_lock_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("database is locked")
        || lower.contains("sqlite_busy")
        || lower.contains("deadlock detected")
        || lower.contains("could not serialize access")
        || lower.contains("40p01")
        || lower.contains("40001")
}

/// Executes `op` inside a driver-neutral `db::transaction` (or savepoint when nested),
/// preserving typed domain errors `E` on rollback and retrying transient lock/deadlock errors.
pub async fn with_write_tx<T, E, F, Fut>(mut op: F) -> Result<T, E>
where
    E: From<laravel::Error> + std::fmt::Debug + Send,
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>> + Send,
{
    const MAX_ATTEMPTS: u64 = 15;

    for attempt in 0..MAX_ATTEMPTS {
        let mut captured_err: Option<E> = None;
        let tx_res: laravel::Result<T> = db::transaction(async |_| match op().await {
            Ok(value) => Ok(value),
            Err(err) => {
                captured_err = Some(err);
                Err(laravel::abort(500))
            }
        })
        .await;

        match tx_res {
            Ok(value) => return Ok(value),
            Err(err) => {
                if let Some(domain_err) = captured_err {
                    let debug_msg = format!("{domain_err:?}");
                    if is_transient_lock_error(&debug_msg) && attempt + 1 < MAX_ATTEMPTS {
                        tokio::time::sleep(Duration::from_millis(15 * (attempt + 1))).await;
                        continue;
                    }
                    return Err(domain_err);
                }
                let msg = err.to_string();
                if is_transient_lock_error(&msg) && attempt + 1 < MAX_ATTEMPTS {
                    tokio::time::sleep(Duration::from_millis(15 * (attempt + 1))).await;
                    continue;
                }
                return Err(E::from(err));
            }
        }
    }

    unreachable!("tx retry loop always returns on final attempt")
}
