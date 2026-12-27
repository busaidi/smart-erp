use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE journal_sources ADD posting_mode text NOT NULL DEFAULT 'immediate'
        CHECK(posting_mode IN ('immediate','draft','independent'))"
    )
    .statement()
    .await?;
    Ok(())
}
