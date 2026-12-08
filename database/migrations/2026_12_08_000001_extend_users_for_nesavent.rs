use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("role").default("user");
            table.string("nim").nullable();
            table.string("faculty").nullable();
            table.string("study_program").nullable();
            table.string("campus").nullable();
        })
        .await
}
