use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizer_members", |table| {
            table.id();
            table.foreign_id("organizer_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").default("scanner_staff");
            table
                .foreign_id("invited_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["organizer_id", "user_id"]);
            table.index("user_id");
        })
        .await?;

    tx.query(
        "INSERT INTO organizer_members (organizer_id, user_id, role, invited_by, created_at, updated_at) \
         SELECT o.id, o.user_id, 'owner', NULL, o.created_at, o.updated_at \
         FROM organizers o \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM organizer_members m WHERE m.organizer_id = o.id AND m.user_id = o.user_id \
         )",
    )
    .statement()
    .await?;

    Ok(())
}
