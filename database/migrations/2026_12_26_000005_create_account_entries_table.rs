use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("account_entries", |table| {
            table.id();
            table.foreign_id("account_id").constrained().cascade_on_delete();
            table.string("kind");
            table.decimal("amount", 14, 2);
            table.string("description");
            table.date("entry_date");
            table.timestamps();

            table.index(["account_id", "entry_date"]);
        })
        .await
}
