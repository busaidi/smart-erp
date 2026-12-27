use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE branch_reviews(
        id bigserial PRIMARY KEY, branch_id bigint NOT NULL REFERENCES branches(id),
        kind text NOT NULL CHECK(kind IN ('sale','purchase')),
        threshold numeric(15,3) NOT NULL CHECK(threshold>=0),UNIQUE(branch_id,kind))"
    )
    .statement()
    .await?;
    Ok(())
}
