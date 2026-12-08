use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tickets", |table| {
            table.id();
            table.foreign_id("order_id").constrained().restrict_on_delete();
            table.foreign_id("event_id").constrained().restrict_on_delete();
            table.foreign_id("ticket_tier_id").constrained().restrict_on_delete();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.string("ticket_code").unique();
            table.string("attendee_name");
            table.string("attendee_nim").nullable();
            table.string("status").default("valid");
            table.timestamp("checked_in_at").nullable();
            table
                .foreign_id("checked_in_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["event_id", "ticket_code"]);
        })
        .await
}
