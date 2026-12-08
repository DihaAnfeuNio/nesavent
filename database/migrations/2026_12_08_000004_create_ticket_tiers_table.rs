use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ticket_tiers", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.big_integer("price_idr").default(0);
            table.integer("quota");
            table.integer("sold_count").default(0);
            table.integer("reserved_count").default(0);
            table.integer("max_per_order").default(4);
            table.timestamp("sales_start_at").nullable();
            table.timestamp("sales_end_at").nullable();
            table.boolean("is_active").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["event_id", "sort_order"]);
            table.check("ticket_tiers_price_idr_check", col("price_idr").ge(0));
            table.check("ticket_tiers_quota_check", col("quota").ge(1));
            table.check("ticket_tiers_sold_count_check", col("sold_count").ge(0));
            table.check("ticket_tiers_reserved_count_check", col("reserved_count").ge(0));
            table.check(
                "ticket_tiers_capacity_check",
                (col("sold_count") + col("reserved_count")).le(col("quota")),
            );
            table.check("ticket_tiers_max_per_order_check", col("max_per_order").ge(1));
        })
        .await
}
