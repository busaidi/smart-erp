use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("accounts", |table| {
            table
                .foreign_id("parent_id")
                .nullable()
                .references("accounts")
                .null_on_delete();
            table.string("name_en").nullable();
            table.boolean("is_group").default(false);
            table.index("parent_id");
        })
        .await
}
