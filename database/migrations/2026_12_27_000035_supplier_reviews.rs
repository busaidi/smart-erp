use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx,"CREATE TABLE supplier_reviews(
        id bigserial PRIMARY KEY,
        order_id bigint NOT NULL REFERENCES purchase_orders(id),
        entity_id bigint NOT NULL REFERENCES entities(id),
        actor_id bigint NOT NULL REFERENCES users(id), submitted_at timestamptz NOT NULL DEFAULT now(),
        reference text NOT NULL,batch text NOT NULL,preview jsonb NOT NULL,
        state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','approved','rejected')),
        reviewer bigint REFERENCES users(id),reviewed_at timestamptz,document_id bigint UNIQUE REFERENCES trade_documents(id),
        CHECK ((state='pending')=(reviewer IS NULL)),CHECK ((state='approved')=(document_id IS NOT NULL)),
        CHECK (state<>'approved' OR reviewer<>actor_id))").statement().await?;
    db::query!(
        tx,
        "CREATE UNIQUE INDEX supplier_review_ref ON supplier_reviews(entity_id,lower(reference)) WHERE state='pending'"
    )
    .statement()
    .await?;
    Ok(())
}
