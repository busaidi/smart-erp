use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("entities", |table| {
            table.id();
            table.string("name");
            table.string("kind");
            table.string("phone").nullable();
            table.string("email").nullable();
            table.string("address").nullable();
            table.text("notes").nullable();
            table.timestamps();

            table.index(["kind"]);
        })
        .await
}
