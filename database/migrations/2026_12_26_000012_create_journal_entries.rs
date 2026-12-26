use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if db::query!(tx, "SELECT COUNT(*) FROM account_entries").scalar::<i64>().await? != Some(0) {
        return Err(std::io::Error::other("Reconcile legacy account entries before switching to double entry").into());
    }
    tx.schema().drop("account_entries").await?;
    tx.schema().create("journal_entries", |table| {
        table.id();
        table.date("entry_date");
        table.string("description");
        table.string("reference").nullable();
        table.string("cost_center").nullable();
        table.string("attachment").nullable();
        table.string("status").default("draft");
        table.timestamps();
        table.index(["status","entry_date"]);
    }).await?;
    tx.schema().create("journal_entry_lines", |table| {
        table.id();
        table.foreign_id("journal_entry_id").constrained().cascade_on_delete();
        table.foreign_id("account_id").constrained();
        table.string("description").nullable();
        table.decimal("debit", 15, 3);
        table.decimal("credit", 15, 3);
        table.timestamps();
        table.index(["journal_entry_id"]);
        table.index(["account_id"]);
    }).await
}
