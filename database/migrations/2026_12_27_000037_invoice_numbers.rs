use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE invoice_series(prefix text PRIMARY KEY, last_number bigint NOT NULL CHECK(last_number>0))"
    )
    .statement()
    .await?;
    db::query!(tx, "CREATE TABLE invoice_numbers(header_id bigint PRIMARY KEY REFERENCES trade_documents(id), number text NOT NULL UNIQUE)").statement().await?;
    Ok(())
}
