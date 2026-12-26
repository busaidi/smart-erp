use laravel::db::{self,Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx,"CREATE TABLE company_settings (
        id bigint PRIMARY KEY CHECK (id=1), name varchar(150) NOT NULL,
        tax_number varchar(50), tax_rate numeric(6,3) CHECK(tax_rate BETWEEN 0 AND 100),
        currency varchar(3) NOT NULL DEFAULT 'OMR' CHECK(currency='OMR'),
        country varchar(2) NOT NULL DEFAULT 'OM' CHECK(country='OM')
    )").statement().await?;
    db::query!(tx,"INSERT INTO company_settings(id,name) VALUES (1,'الشركة الرئيسية')").insert().await?;
    db::query!(tx,"CREATE TABLE branches (id bigserial PRIMARY KEY, name varchar(100) NOT NULL UNIQUE)").statement().await?;
    db::query!(tx,"INSERT INTO branches(name) VALUES ('الفرع الرئيسي')").insert().await?;
    db::query!(tx,"CREATE TABLE fiscal_periods (
        fiscal_year integer NOT NULL, fiscal_month integer NOT NULL CHECK(fiscal_month BETWEEN 0 AND 12),
        closed boolean NOT NULL, reason varchar(250) NOT NULL, PRIMARY KEY(fiscal_year,fiscal_month)
    )").statement().await?;
    db::query!(tx,"CREATE TABLE posting_accounts (
        purpose varchar(40) PRIMARY KEY, account_id bigint NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT
    )").statement().await?;
    db::query!(tx,"ALTER TABLE inventory_items ALTER COLUMN unit_cost TYPE numeric(13,3)").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_order_items ALTER COLUMN unit_cost TYPE numeric(13,3)").statement().await?;
    db::query!(tx,"ALTER TABLE sales_order_items ALTER COLUMN unit_price TYPE numeric(13,3)").statement().await?;
    db::query!(tx,"ALTER TABLE employees ALTER COLUMN salary TYPE numeric(13,3)").statement().await?;
    db::query!(tx,"CREATE TABLE document_numbers (prefix varchar(10) PRIMARY KEY, last_number bigint NOT NULL)").statement().await?;
    db::query!(tx,"INSERT INTO document_numbers SELECT 'SO',COALESCE(MAX(id),0) FROM sales_orders UNION ALL SELECT 'PO',COALESCE(MAX(id),0) FROM purchase_orders").insert().await?;
    Ok(())
}
