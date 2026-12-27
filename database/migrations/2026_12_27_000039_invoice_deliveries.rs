use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The first stock movement identifies a single delivery or receipt transaction.
    // Older orders retain their original invoicing policy and need no inferred grouping.
    db::query!(
        tx,
        "ALTER TABLE inventory_movements ADD delivery_id bigint REFERENCES inventory_movements(id)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE UNIQUE INDEX delivery_lines ON inventory_movements(delivery_id,line_id) WHERE delivery_id IS NOT NULL"
    )
    .statement()
    .await?;
    db::query!(tx,"ALTER TABLE trade_documents ADD delivery_id bigint UNIQUE REFERENCES inventory_movements(id),
        ADD CONSTRAINT delivery_invoice_header CHECK(delivery_id IS NULL OR (kind='invoice' AND header_id IS NOT NULL AND id=header_id))").statement().await?;
    Ok(())
}
