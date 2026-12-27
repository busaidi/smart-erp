use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE opening_reviews(
        id bigserial PRIMARY KEY, cutover date NOT NULL, prepared bigint NOT NULL REFERENCES users(id),
        journal bigint, snapshot jsonb NOT NULL, evidence text NOT NULL, backup_owner text NOT NULL,
        approved bigint REFERENCES users(id), decision text, CHECK(approved<>prepared))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE UNIQUE INDEX one_cutover ON opening_reviews((true)) WHERE approved IS NOT NULL"
    )
    .statement()
    .await?;
    Ok(())
}
