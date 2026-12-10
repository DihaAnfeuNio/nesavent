use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("promo_codes", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("code");
            table.string("discount_type");
            table.big_integer("discount_value");
            table.integer("max_uses");
            table.integer("used_count").default(0);
            table.timestamp("expires_at").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["event_id", "code"]);
            table.check("promo_codes_discount_value_check", col("discount_value").ge(0));
            table.check("promo_codes_max_uses_check", col("max_uses").ge(1));
            table.check("promo_codes_used_count_check", col("used_count").ge(0));
            table.check("promo_codes_usage_cap_check", col("used_count").le(col("max_uses")));
        })
        .await?;

    tx.schema()
        .create("event_waitlists", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("ticket_tier_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("notified_at").nullable();
            table.timestamps();

            table.unique(["ticket_tier_id", "user_id"]);
            table.index(["ticket_tier_id", "notified_at"]);
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table
                .foreign_id("promo_code_id")
                .nullable()
                .references("promo_codes")
                .null_on_delete();
            table.big_integer("discount_idr").default(0);
        })
        .await?;

    Ok(())
}
