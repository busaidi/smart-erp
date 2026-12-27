use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE sales_orders ADD installments jsonb NOT NULL DEFAULT '[]'
        CHECK(jsonb_array_length(installments)=0 OR (terms IS NULL AND agreed_due IS NULL))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE purchase_orders ADD installments jsonb NOT NULL DEFAULT '[]'
        CHECK(jsonb_array_length(installments)=0 OR (terms IS NULL AND agreed_due IS NULL))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE invoice_installments (
        invoice_id bigint NOT NULL REFERENCES trade_documents(id),
        due date NOT NULL,amount numeric(26,3) NOT NULL CHECK(amount>=0),
        cumulative numeric(26,3) NOT NULL CHECK(cumulative>=amount),PRIMARY KEY(invoice_id,due))"
    )
    .statement()
    .await?;
    // Both statement and aging call this on the balance at their own cutoff.
    // Credits and payments cover the oldest unpaid portion first.
    db::query!(
        tx,
        "CREATE FUNCTION installment_open(total numeric,balance numeric,amount numeric,cumulative numeric)
        RETURNS numeric IMMUTABLE LANGUAGE SQL AS $$
            SELECT CASE WHEN cumulative IS NULL THEN balance
                ELSE greatest(0.000,least(amount,cumulative-(total-balance))) END
        $$"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE VIEW installment_balances AS
        SELECT b.id,b.party,b.sale,coalesce(i.due,b.due) due,coalesce(i.amount,b.total) amount,
            installment_open(b.total,b.balance,i.amount,i.cumulative) balance,i.invoice_id IS NOT NULL scheduled
        FROM invoice_balances b LEFT JOIN invoice_installments i ON i.invoice_id=b.id"
    )
    .statement()
    .await?;
    Ok(())
}
