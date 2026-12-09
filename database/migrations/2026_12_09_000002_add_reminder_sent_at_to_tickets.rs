use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tickets", |table| {
            table.timestamp("reminder_sent_at").nullable();
            table.index(["event_id", "status", "reminder_sent_at"]);
        })
        .await
}
