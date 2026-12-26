use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("inventory_items", |table| {
            table.id();
            table.string("name");
            table.string("sku").nullable().unique();
            table.string("unit");
            table.integer("quantity").default(0);
            table.decimal("unit_cost", 12, 2);
            table.integer("reorder_level").default(0);
            table.text("notes").nullable();
            table.timestamps();
        })
        .await
}
