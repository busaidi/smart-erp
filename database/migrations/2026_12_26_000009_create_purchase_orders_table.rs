use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("purchase_orders", |table| {
            table.id();
            table.foreign_id("entity_id").constrained().cascade_on_delete();
            table.string("order_number").unique();
            table.string("status").default("draft");
            table.date("order_date");
            table.text("notes").nullable();
            table.timestamps();

            table.index(["status"]);
        })
        .await
}
