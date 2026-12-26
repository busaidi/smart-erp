use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().alter("users", |table| {
        table.string("role").default("pending");
    }).await?;
    tx.schema().alter("journal_entries", |table| {
        table.integer("revision").default(1);
    }).await
}
