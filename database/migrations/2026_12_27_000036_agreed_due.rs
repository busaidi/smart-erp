use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE sales_orders ADD COLUMN agreed_due date CHECK (agreed_due IS NULL OR terms IS NULL)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE purchase_orders ADD COLUMN agreed_due date CHECK (agreed_due IS NULL OR terms IS NULL)"
    )
    .statement()
    .await?;
    Ok(())
}
