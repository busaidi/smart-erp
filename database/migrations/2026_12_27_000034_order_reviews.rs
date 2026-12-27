use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE order_reviews(
        kind text NOT NULL CHECK(kind IN ('sale','purchase')),document_id bigint NOT NULL,
        reviewer bigint NOT NULL REFERENCES users(id),reviewed_at timestamptz NOT NULL DEFAULT now(),
        proposal bigint REFERENCES order_proposals(id),snapshot jsonb NOT NULL,PRIMARY KEY(kind,document_id),
        FOREIGN KEY(kind,document_id) REFERENCES document_authors(kind,document_id) ON DELETE CASCADE)"
    )
    .statement()
    .await?;
    Ok(())
}
