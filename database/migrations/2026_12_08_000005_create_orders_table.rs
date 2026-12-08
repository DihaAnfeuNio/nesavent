use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.string("order_code").unique();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.foreign_id("event_id").constrained().restrict_on_delete();
            table.foreign_id("ticket_tier_id").constrained().restrict_on_delete();
            table.integer("quantity");
            table.big_integer("unit_price_idr");
            table.big_integer("total_idr");
            table.string("status").default("pending");
            table.string("payment_method");
            table.string("payment_reference").nullable();
            table.timestamp("expires_at");
            table.timestamp("paid_at").nullable();
            table.text("attendees_json");
            table.timestamps();

            table.index(["status", "expires_at"]);
            table.check("orders_quantity_check", col("quantity").ge(1));
            table.check("orders_unit_price_idr_check", col("unit_price_idr").ge(0));
            table.check("orders_total_idr_check", col("total_idr").ge(0));
        })
        .await
}
