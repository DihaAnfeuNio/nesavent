use laravel::console::{Console, command};

/// Seed idempotent UNESA development accounts, organizers, events, and ticket tiers.
#[command("db:seed")]
async fn seed(console: &mut Console) -> laravel::Result<()> {
    crate::database::seed_dev_data().await?;
    console.line("Database UNESA Nesavent berhasil di-seed (akun demo & 5 event publik).");
    Ok(())
}
