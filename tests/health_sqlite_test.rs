#![cfg(feature = "sqlite")]

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::db::{self, sqlx};
use laravel::testing::prelude::*;

struct TempSqliteFiles(PathBuf);

impl Drop for TempSqliteFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let wal = PathBuf::from(format!("{}-wal", self.0.display()));
        let shm = PathBuf::from(format!("{}-shm", self.0.display()));
        let _ = std::fs::remove_file(wal);
        let _ = std::fs::remove_file(shm);
    }
}

#[laravel::test]
async fn health_sqlite_smoke_returns_ok_with_wal_and_foreign_keys(app: Application) -> laravel::Result<()> {
    app.get("/").await.assert_ok();

    let db_list = db::query!("PRAGMA database_list").select().await?;
    let main_file = db_list
        .into_iter()
        .find_map(|row| {
            let name: String = row.try_get("name").ok()?;
            if name == "main" {
                row.try_get::<String>("file").ok()
            } else {
                None
            }
        })
        .unwrap_or_default();
    assert!(
        !main_file.is_empty() && main_file != ":memory:",
        "expected file-backed SQLite database for WAL check, got {main_file:?}"
    );

    let journal_mode = db::query!("PRAGMA journal_mode")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    assert_eq!(journal_mode.to_ascii_lowercase(), "wal");

    let foreign_keys = db::query!("PRAGMA foreign_keys").scalar::<i64>().await?;
    assert_eq!(foreign_keys, Some(1));

    let busy_timeout = db::query!("PRAGMA busy_timeout").scalar::<i64>().await?;
    assert_eq!(busy_timeout, Some(5000));

    Ok(())
}

#[laravel::test]
async fn health_sqlite_applies_pragmas_on_every_pooled_connection() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-pool-check-{unique}.sqlite"));
    let _cleanup = TempSqliteFiles(db_path.clone());

    let url = format!("sqlite://{}?mode=rwc", db_path.display());
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", url.as_str()),
            ("DB_MAX_CONNECTIONS", "2"),
        ])
        .create();

    app.scope(async || -> laravel::Result<()> {
        let connection = db::default_connection_for::<sqlx::Sqlite>()?;

        // Hold two physical connections simultaneously so SQLx opens a second pooled connection.
        let mut conn1 = connection.acquire().await?;
        let mut conn2 = connection.acquire().await?;

        for conn in [&mut conn1, &mut conn2] {
            let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode").fetch_one(&mut **conn).await?;
            let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys").fetch_one(&mut **conn).await?;
            let busy_timeout: i64 = sqlx::query_scalar("PRAGMA busy_timeout").fetch_one(&mut **conn).await?;

            assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
            assert_eq!(foreign_keys, 1);
            assert_eq!(busy_timeout, 5000);
        }

        drop(conn1);
        drop(conn2);
        connection.close().await;

        Ok(())
    })
    .await
}
