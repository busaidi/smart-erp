use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("employees", |table| {
            table.id();
            table.string("name");
            table.string("job_title");
            table.string("department");
            table.string("email").nullable();
            table.string("phone").nullable();
            table.decimal("salary", 12, 2);
            table.date("hire_date");
            table.timestamps();

            table.index(["department"]);
        })
        .await
}
