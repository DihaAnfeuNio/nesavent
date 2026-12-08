use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            table.foreign_id("organizer_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug").unique();
            table.text("summary");
            table.text("description");
            table.string("poster_path").nullable();
            table.string("category");
            table.string("campus_location");
            table.string("faculty");
            table.string("venue_name");
            table.string("audience_type");
            table.timestamp("start_at");
            table.timestamp("end_at");
            table.string("status").default("draft");
            table.timestamps();

            table.index(["status", "campus_location", "faculty", "category"]);
        })
        .await
}
