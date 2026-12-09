use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table
                .foreign_id("actor_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("action");
            table.string("target_type");
            table.big_integer("target_id");
            table.text("metadata_json");
            table.string("ip_address").length(45).nullable();
            table.timestamp("created_at");

            table.index(["target_type", "target_id"]);
            table.index("created_at");
        })
        .await
}

