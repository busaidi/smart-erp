use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("inventory_movements", |table| {
            table.id();
            table.foreign_id("inventory_item_id").constrained().cascade_on_delete();
            table.string("kind");
            table.integer("quantity");
            table.string("note").nullable();
            table.timestamps();

            table.index(["inventory_item_id", "created_at"]);
        })
        .await
}
