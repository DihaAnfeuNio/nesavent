use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.string("attendee_access_url").nullable();
            table.string("attendee_access_label").nullable();
            table.boolean("require_feedback_for_certificate").default(false);
            table.boolean("requires_approval").default(false);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.string("approval_status").default("approved");
            table.text("approval_note").nullable();
            table
                .foreign_id("approved_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("approved_at").nullable();
            table.index(["event_id", "approval_status"]);
        })
        .await?;

    tx.schema()
        .create("event_feedbacks", |table| {
            table.id();
            table.foreign_id("ticket_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("rating");
            table.text("comment").nullable();
            table.timestamps();

            table.unique(["ticket_id"]);
            table.index(["event_id", "rating"]);
        })
        .await?;

    tx.schema()
        .create("organizer_followers", |table| {
            table.id();
            table.foreign_id("organizer_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["organizer_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    Ok(())
}
