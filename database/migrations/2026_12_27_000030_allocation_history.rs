use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE allocation_history(
        voucher_id bigint NOT NULL REFERENCES treasury_vouchers(id),
        invoice_id bigint NOT NULL REFERENCES trade_documents(id),
        recorded_on date DEFAULT ((now() AT TIME ZONE 'Asia/Muscat')::date),
        delta numeric(15,3) NOT NULL)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE INDEX dated_allocations ON allocation_history(invoice_id, recorded_on)"
    )
    .statement()
    .await?;
    // Existing aggregate allocations have no event dates. Keep their provenance explicit.
    db::query!(tx, "LOCK TABLE voucher_allocations IN SHARE ROW EXCLUSIVE MODE")
        .statement()
        .await?;
    db::query!(
        tx,
        "INSERT INTO allocation_history(voucher_id,invoice_id,recorded_on,delta)
        SELECT voucher_id,invoice_id,NULL,amount FROM voucher_allocations"
    )
    .insert()
    .await?;
    db::query!(tx,"CREATE FUNCTION record_allocation_delta() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF TG_OP <> 'INSERT' THEN
                INSERT INTO allocation_history(voucher_id,invoice_id,delta) VALUES(OLD.voucher_id,OLD.invoice_id,-OLD.amount);
            END IF;
            IF TG_OP <> 'DELETE' THEN
                INSERT INTO allocation_history(voucher_id,invoice_id,delta) VALUES(NEW.voucher_id,NEW.invoice_id,NEW.amount);
            END IF;
            RETURN NULL;
        END $$").statement().await?;
    db::query!(
        tx,
        "CREATE TRIGGER allocation_delta AFTER INSERT OR UPDATE OR DELETE ON voucher_allocations
        FOR EACH ROW EXECUTE FUNCTION record_allocation_delta()"
    )
    .statement()
    .await?;
    Ok(())
}
