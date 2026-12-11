#[cfg(feature = "sqlite")]
use std::path::PathBuf;
#[cfg(feature = "sqlite")]
use std::time::{SystemTime, UNIX_EPOCH};

use app::models::{Event, Organizer, TicketTier, User};
use app::services::db_tx::{self, with_write_tx};
use laravel::db::{self, col};
use laravel::testing::prelude::*;

#[cfg(feature = "sqlite")]
struct TempSqliteCleanup(PathBuf);

#[cfg(feature = "sqlite")]
impl Drop for TempSqliteCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

#[derive(Debug, PartialEq, Eq)]
enum TxProbeErr {
    DomainRejected,
    #[cfg(feature = "sqlite")]
    Exhausted,
    Db(String),
}

impl From<laravel::Error> for TxProbeErr {
    fn from(err: laravel::Error) -> Self {
        Self::Db(err.to_string())
    }
}

#[laravel::test]
async fn db_tx_commits_and_rolls_back_domain_errors(_app: Application) -> laravel::Result<()> {
    let org_owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .create()
        .await?;
    let ev = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &ev)
        .state(|t, _| t.quota(10).sold_count(0))
        .create()
        .await?;
    let tier_id = tier.id;

    let commit_res = with_write_tx::<i64, TxProbeErr, _, _>(|| async {
        db::query!("UPDATE ticket_tiers SET sold_count = 1 WHERE id = {tier_id}")
            .update()
            .await?;
        Ok(1)
    })
    .await;
    assert_eq!(commit_res, Ok(1));
    assert_eq!(TicketTier::find_or_fail(tier_id).await?.sold_count, 1);

    let rollback_res = with_write_tx::<(), TxProbeErr, _, _>(|| async {
        db::query!("UPDATE ticket_tiers SET sold_count = 9 WHERE id = {tier_id}")
            .update()
            .await?;
        Err(TxProbeErr::DomainRejected)
    })
    .await;
    assert_eq!(rollback_res, Err(TxProbeErr::DomainRejected));
    assert_eq!(
        TicketTier::find_or_fail(tier_id).await?.sold_count,
        1,
        "mutation inside failed with_write_tx must roll back"
    );

    Ok(())
}

#[laravel::test]
async fn lock_for_update_generates_valid_sql(_app: Application) -> laravel::Result<()> {
    let sql = db::table("ticket_tiers")
        .filter(col("id").eq(1_i64))
        .lock_for_update()
        .to_sql()?;

    let text = sql.text().to_ascii_lowercase();
    assert!(
        text.contains("ticket_tiers") && text.contains("where"),
        "unexpected lock_for_update SQL: {text}"
    );
    if db_tx::is_postgres() {
        assert!(
            text.contains("for update"),
            "expected FOR UPDATE on PostgreSQL, got: {text}"
        );
    }

    Ok(())
}

#[cfg(feature = "sqlite")]
#[laravel::test]
async fn db_tx_ten_way_concurrent_decrement_respects_quota() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-parity-{}-{unique}.sqlite", std::process::id()));
    let _cleanup = TempSqliteCleanup(db_path.clone());
    let db_url = format!("sqlite://{}?mode=rwc", db_path.display());

    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "concurrency"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", db_url.as_str()),
            ("DB_MAX_CONNECTIONS", "4"),
        ])
        .create();

    app.command("migrate").await.assert_successful();

    let app_outer = app.clone();
    app_outer
        .scope(async || -> laravel::Result<()> {
            let org_owner = User::factory().unesa_student().create().await?;
            let org = Organizer::factory()
                .for_(Organizer::user, &org_owner)
                .approved()
                .create()
                .await?;
            let ev = Event::factory()
                .for_(Event::organizer, &org)
                .published()
                .create()
                .await?;
            let tier = TicketTier::factory()
                .for_(TicketTier::event, &ev)
                .state(|t, _| t.quota(4).sold_count(0).reserved_count(0))
                .create()
                .await?;
            let tier_id = tier.id;

            let mut handles = Vec::with_capacity(10);
            for _ in 0..10 {
                let app_clone = app.clone();
                handles.push(tokio::spawn(async move {
                    app_clone
                        .scope(async || {
                            with_write_tx::<(), TxProbeErr, _, _>(|| async {
                                #[derive(db::FromRow)]
                                struct TierQuotaRow {
                                    quota: i64,
                                    sold_count: i64,
                                }

                                let row: TierQuotaRow = db::table("ticket_tiers")
                                    .select(["quota", "sold_count"])
                                    .filter(col("id").eq(tier_id))
                                    .lock_for_update()
                                    .first()
                                    .await?
                                    .ok_or(TxProbeErr::Exhausted)?;

                                if row.sold_count >= row.quota {
                                    return Err(TxProbeErr::Exhausted);
                                }

                                let updated = db::query!(
                                    "UPDATE ticket_tiers SET sold_count = sold_count + 1 \
                                     WHERE id = {tier_id} AND sold_count < quota"
                                )
                                .update()
                                .await?;

                                if updated == 1 {
                                    Ok(())
                                } else {
                                    Err(TxProbeErr::Exhausted)
                                }
                            })
                            .await
                        })
                        .await
                }));
            }

            let mut successes = 0usize;
            let mut exhausted = 0usize;
            for h in handles {
                match h.await.expect("concurrent worker panicked") {
                    Ok(()) => successes += 1,
                    Err(TxProbeErr::Exhausted) => exhausted += 1,
                    Err(other) => panic!("unexpected error in concurrent quota test: {other:?}"),
                }
            }

            assert_eq!(successes, 4, "strictly 4 callers may win quota=4");
            assert_eq!(exhausted, 6, "remaining 6 callers must receive Exhausted");
            assert_eq!(TicketTier::find_or_fail(tier_id).await?.sold_count, 4);

            Ok(())
        })
        .await
}
