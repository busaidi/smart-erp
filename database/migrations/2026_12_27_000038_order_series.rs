use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A bigint branch id plus the document type and year can exceed ten characters.
    db::query!(tx, "ALTER TABLE document_numbers ALTER COLUMN prefix TYPE text")
        .statement()
        .await?;
    Ok(())
}
