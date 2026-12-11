use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.string("payment_url").nullable();
        })
        .await?;

    Ok(())
}
