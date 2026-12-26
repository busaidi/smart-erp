use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("purchase_order_items", |table| {
            table.id();
            table.foreign_id("purchase_order_id").constrained().cascade_on_delete();
            table.foreign_id("inventory_item_id").constrained().cascade_on_delete();
            table.integer("quantity");
            table.decimal("unit_cost", 12, 2);
            table.timestamps();

            table.index(["purchase_order_id", "inventory_item_id"]);
        })
        .await
}
