use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx,"ALTER TABLE company_settings
        ADD require_vat_approval boolean NOT NULL DEFAULT false,
        ADD invoice_stage text NOT NULL DEFAULT 'grouped' CHECK(invoice_stage IN ('drafts','single','grouped')),
        ADD sale_vat_types jsonb NOT NULL DEFAULT '[\"standard\",\"zero\",\"exempt\",\"outside\",\"extra\"]'::jsonb,
        ADD purchase_vat_types jsonb NOT NULL DEFAULT '[\"standard\",\"zero\",\"exempt\",\"outside\",\"extra\"]'::jsonb")
        .statement().await?;
    db::query!(
        tx,
        "CREATE TABLE vat_templates (
        id bigserial PRIMARY KEY, starts date NOT NULL UNIQUE, reference varchar(150) NOT NULL,
        boxes jsonb NOT NULL, recorded_by bigint NOT NULL REFERENCES users(id),
        recorded_at timestamptz NOT NULL DEFAULT now())"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE trade_documents ADD document_language text CHECK(document_language IN ('ar','en','bilingual'))"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE TABLE vat_settlement_entries(
        period_id bigint NOT NULL REFERENCES vat_periods(id),journal_id bigint PRIMARY KEY REFERENCES journal_entries(id),
        reversal boolean NOT NULL,linked_by bigint NOT NULL REFERENCES users(id),linked_at timestamptz NOT NULL DEFAULT now(),
        UNIQUE(period_id,reversal))").statement().await?;
    db::query!(
        tx,
        "CREATE TABLE vat_distributions(tax_id bigint NOT NULL REFERENCES tax_codes(id),
        account_id bigint NOT NULL REFERENCES accounts(id),share numeric(6,3) NOT NULL CHECK(share>0 AND share<=100),
        PRIMARY KEY(tax_id,account_id))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE vat_allocations(document_id bigint NOT NULL REFERENCES trade_documents(id),
        tax_id bigint NOT NULL REFERENCES tax_codes(id),account_id bigint NOT NULL REFERENCES accounts(id),
        amount numeric(26,3) NOT NULL CHECK(amount>0),sale boolean NOT NULL,
        PRIMARY KEY(document_id,tax_id,account_id))"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE VIEW vat_ledger_accounts AS SELECT purpose,account_id FROM posting_accounts WHERE purpose IN ('input_tax','output_tax')
        UNION SELECT CASE WHEN sale THEN 'output_tax' ELSE 'input_tax' END,account_id FROM vat_allocations").statement().await?;
    db::query!(tx,"CREATE TABLE vat_approvals(id bigserial PRIMARY KEY,tax_id bigint NOT NULL REFERENCES tax_codes(id),
        starts date NOT NULL,ends date CHECK(ends>=starts),reference varchar(150) NOT NULL,scope varchar(250) NOT NULL,
        approved_by bigint NOT NULL REFERENCES users(id),approved_at timestamptz NOT NULL DEFAULT now(),revoked_at timestamptz)").statement().await?;
    db::query!(
        tx,
        "CREATE INDEX vat_approval_lookup ON vat_approvals(tax_id,starts) WHERE revoked_at IS NULL"
    )
    .statement()
    .await?;
    Ok(())
}
