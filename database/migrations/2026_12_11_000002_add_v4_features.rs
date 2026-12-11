use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("organizers", |table| {
            table.string("logo_path").nullable();
        })
        .await?;

    tx.schema()
        .alter("events", |table| {
            table.boolean("is_featured").default(false);
            table.integer("featured_rank").nullable();
            table.index(["is_featured", "featured_rank"]);
        })
        .await?;

    tx.schema()
        .alter("tickets", |table| {
            table
                .foreign_id("transferred_from_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("transferred_at").nullable();
        })
        .await?;

    tx.schema()
        .create("payout_requests", |table| {
            table.id();
            table.foreign_id("organizer_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("requested_by_user_id")
                .references("users")
                .cascade_on_delete();
            table
                .foreign_id("reviewed_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.big_integer("gross_amount_idr");
            table.big_integer("platform_fee_idr").default(0);
            table.big_integer("net_amount_idr");
            table.string("bank_name");
            table.string("account_number");
            table.string("account_holder");
            table.text("notes").nullable();
            table.string("status").default("pending");
            table.text("admin_note").nullable();
            table.string("transfer_reference").nullable();
            table.timestamp("paid_at").nullable();
            table.timestamps();

            table.index(["organizer_id", "status"]);
            table.index(["event_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("refund_requests", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("reviewed_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.big_integer("amount_idr");
            table.text("reason");
            table.string("bank_destination");
            table.string("status").default("pending");
            table.text("review_note").nullable();
            table.timestamp("reviewed_at").nullable();
            table.timestamps();

            table.unique(["order_id"]);
            table.index(["event_id", "status"]);
            table.index(["user_id", "status"]);
        })
        .await?;

    Ok(())
}
