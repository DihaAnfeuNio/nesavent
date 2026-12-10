use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_webhook_events", |table| {
            table.id();
            table.string("provider");
            table.string("external_event_id");
            table.string("order_code");
            table.text("payload_json");
            table.timestamp("processed_at");
            table.timestamps();

            table.unique(["provider", "external_event_id"]);
            table.index("order_code");
        })
        .await
}
