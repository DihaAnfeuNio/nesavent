use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.boolean("certificate_enabled").default(false);
            table.string("certificate_title_override").nullable();
        })
        .await?;

    tx.schema()
        .create("certificates", |table| {
            table.id();
            table.foreign_id("ticket_id").unique().constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("certificate_code").unique();
            table.string("recipient_name");
            table.timestamp("issued_at");
            table.timestamps();

            table.index(["event_id", "user_id"]);
        })
        .await?;

    Ok(())
}
