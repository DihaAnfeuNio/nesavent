use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.text("custom_fields_json").nullable();
            table.string("certificate_bg_path").nullable();
        })
        .await?;

    tx.schema()
        .alter("tickets", |table| {
            table.text("custom_answers_json").nullable();
        })
        .await?;

    tx.schema()
        .create("event_bookmarks", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "event_id"]);
            table.index("event_id");
        })
        .await?;

    tx.schema()
        .create("event_announcements", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("sent_by_user_id").references("users").cascade_on_delete();
            table.string("subject");
            table.text("body");
            table.integer("recipient_count").default(0);
            table.timestamp("sent_at").nullable();
            table.timestamps();

            table.index(["event_id", "sent_at"]);
        })
        .await?;

    Ok(())
}
