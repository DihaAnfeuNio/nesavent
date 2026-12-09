use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use laravel::db::{self, sqlx};
use laravel::time::Timestamp;
use sqlx::Connection as _;

/// Formats a `Timestamp` identically to `laravel-rust`'s SQLite column format (`YYYY-MM-DDTHH:MM:SS.ffffff+00:00`)
/// so raw SQL writes and lexicographical timestamp comparisons match ORM queries.
pub fn format_sqlite_timestamp(ts: Timestamp) -> String {
    ts.strftime("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string()
}

/// Executes `op` inside a SQLite `BEGIN IMMEDIATE` write transaction in production and
/// non-pinned pools, falling back to `db::transaction` (`SAVEPOINT`) when running inside an active
/// outer transaction (such as `refresh_database()` in `#[laravel::test]`).
///
/// IMPORTANT: Do not call `Model::find` / `db::query!` inside `op`, as that can deadlock on
/// single-connection test pools (`max_connections = 1`) while `op` holds the pooled connection.
pub async fn with_immediate_tx<T, E, F>(op: F) -> Result<T, E>
where
    E: From<laravel::Error> + Send,
    F: for<'c> FnOnce(&'c mut sqlx::SqliteConnection) -> Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'c>>,
{
    let connection = db::default_connection_for::<sqlx::Sqlite>().map_err(E::from)?;
    let mut op = Some(op);

    let use_savepoint_only = laravel::config().app.env == laravel::config::app::Environment::Testing;

    if !use_savepoint_only && let Ok(mut native) = connection.acquire().await {
        for attempt in 0..6u64 {
            let begin_res = native.begin_with("BEGIN IMMEDIATE").await;
            match begin_res {
                Ok(mut tx) => {
                    let callback = op.take().expect("transaction callback invoked once");
                    let result = callback(&mut tx).await;
                    return match result {
                        Ok(value) => {
                            tx.commit().await.map_err(|err| E::from(laravel::Error::from(err)))?;
                            connection.set_record_modification_state(true);
                            Ok(value)
                        }
                        Err(err) => {
                            let _ = tx.rollback().await;
                            Err(err)
                        }
                    };
                }
                Err(err) => {
                    let msg = err.to_string();
                    if msg.contains("non-zero transaction depth") {
                        break;
                    }
                    let is_busy = msg.contains("database is locked") || msg.contains("SQLITE_BUSY");
                    if is_busy && attempt < 5 {
                        tokio::time::sleep(Duration::from_millis(15 * (attempt + 1))).await;
                        continue;
                    }
                    return Err(E::from(laravel::Error::from(err)));
                }
            }
        }
    }

    let mut captured_err: Option<E> = None;
    let tx_res: laravel::Result<T> = db::transaction(async |tx| {
        let laravel::db::AnyTransaction::Sqlite(sqlite_tx) = tx else {
            return Err(laravel::abort(500));
        };
        let mut native = sqlite_tx.native().await?;
        let callback = op.take().expect("transaction callback invoked once");
        match callback(&mut native).await {
            Ok(value) => Ok(value),
            Err(err) => {
                captured_err = Some(err);
                Err(laravel::abort(500))
            }
        }
    })
    .await;

    match tx_res {
        Ok(value) => Ok(value),
        Err(err) => match captured_err {
            Some(domain_err) => Err(domain_err),
            None => Err(E::from(err)),
        },
    }
}
