use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizers", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.string("org_type");
            table.string("faculty").nullable();
            table.string("campus_location");
            table.text("description");
            table.string("contact_info");
            table.string("status").default("pending");
            table.text("rejection_reason").nullable();
            table
                .foreign_id("reviewed_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("reviewed_at").nullable();
            table.timestamps();
        })
        .await
}
