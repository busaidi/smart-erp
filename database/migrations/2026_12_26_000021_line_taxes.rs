use laravel::db::{self,Transaction};

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()> {
    db::query!(tx,"ALTER TABLE company_settings ADD detailed_vat boolean NOT NULL DEFAULT false").statement().await?;
    db::query!(tx,"CREATE TABLE tax_codes(
      id bigserial PRIMARY KEY, code varchar(40) NOT NULL, ar varchar(120) NOT NULL,en varchar(120) NOT NULL,
      label varchar(100) NOT NULL,side text NOT NULL CHECK(side IN ('sale','purchase','internal')),
      category text NOT NULL CHECK(category IN ('standard','zero','exempt','outside','extra','group','reverse','import')),
      scope text NOT NULL, method text NOT NULL, amount numeric(13,3) NOT NULL CHECK(amount>=0),
      included boolean NOT NULL, compound boolean NOT NULL, position integer NOT NULL,
      recover numeric(6,3) NOT NULL CHECK(recover BETWEEN 0 AND 100),
      bucket varchar(60) NOT NULL,box varchar(30) NOT NULL,refund_box varchar(30) NOT NULL,
      starts date NOT NULL,ends date CHECK(ends>=starts), active boolean NOT NULL DEFAULT true,
      preferred boolean NOT NULL, children jsonb NOT NULL, UNIQUE(code,starts))").statement().await?;
    db::query!(tx,"CREATE INDEX tax_lookup ON tax_codes(side,active,starts)").statement().await?;
    db::query!(tx,"CREATE TABLE tax_maps(party bigint REFERENCES entities(id) ON DELETE CASCADE,
        source bigint REFERENCES tax_codes(id),replacement bigint NOT NULL REFERENCES tax_codes(id),
        PRIMARY KEY(party,source),CHECK(source<>replacement))").statement().await?;
    db::query!(tx,"CREATE TABLE material_profiles(item bigint PRIMARY KEY REFERENCES inventory_items(id) ON DELETE CASCADE,
        sale text,purchase text,code varchar(80),pack_barcode varchar(80) UNIQUE,
        sales jsonb NOT NULL,purchases jsonb NOT NULL)").statement().await?;
    db::query!(tx,"CREATE TABLE vendor_items(item bigint REFERENCES inventory_items(id) ON DELETE CASCADE,
        vendor bigint REFERENCES entities(id) ON DELETE CASCADE, code varchar(80) NOT NULL, description text,
        PRIMARY KEY(item,vendor), UNIQUE(vendor,code))").statement().await?;
    db::query!(tx,"ALTER TABLE sales_order_items ADD spec jsonb").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_order_items ADD spec jsonb").statement().await?;
    db::query!(tx,"ALTER TABLE sales_orders ADD request_key varchar(80) UNIQUE, ADD terms integer, ADD rebate numeric(16,3) NOT NULL DEFAULT 0").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_orders ADD request_key varchar(80) UNIQUE, ADD terms integer, ADD rebate numeric(16,3) NOT NULL DEFAULT 0").statement().await?;
    db::query!(tx,"CREATE VIEW line_details AS
        SELECT 'sale' side,id,sales_order_id parent,spec,NULL::date expires,0::numeric expenses FROM sales_order_items
        UNION ALL SELECT 'purchase',id,purchase_order_id,spec,expires,expenses FROM purchase_order_items").statement().await?;
    db::query!(tx,"ALTER TABLE trade_documents ADD header_id bigint REFERENCES trade_documents(id),
        ADD supplier_ref varchar(100),ADD breakdown jsonb,ADD tax_date date,ADD classification text DEFAULT 'legacy'").statement().await?;
    db::query!(tx,"UPDATE trade_documents SET header_id=id,tax_date=issued WHERE kind='invoice'").update().await?;
    db::query!(tx,"CREATE UNIQUE INDEX vendor_invoice_reference ON trade_documents(entity_id,lower(supplier_ref)) WHERE supplier_ref IS NOT NULL AND purchase_id IS NOT NULL AND kind='invoice'").statement().await?;
    db::query!(tx,"CREATE INDEX invoice_rows ON trade_documents(header_id)").statement().await?;
    db::query!(tx,"CREATE INDEX note_rows ON trade_documents(original_id)").statement().await?;
    db::query!(tx,"CREATE OR REPLACE VIEW invoice_balances AS
      WITH totals AS (SELECT coalesce(d.header_id,d.id) root,sum(d.net+d.tax) total,
        sum(d.net+d.tax-coalesce((SELECT sum(n.net+n.tax) FROM trade_documents n WHERE n.original_id=d.id AND n.kind='note'),0)) outstanding
        FROM trade_documents d WHERE d.kind='invoice' GROUP BY 1)
      SELECT d.id,d.entity_id,d.party,d.sale_id IS NOT NULL AS sale,d.issued,d.due,t.total,
        t.outstanding-coalesce((SELECT sum(a.amount) FROM voucher_allocations a JOIN treasury_vouchers v ON v.id=a.voucher_id
          WHERE a.invoice_id=d.id AND v.reversed_by IS NULL),0) AS balance,
        (now() AT TIME ZONE 'Asia/Muscat')::date-d.due AS days_late
      FROM totals t JOIN trade_documents d ON d.id=t.root").statement().await?;
    db::query!(tx,"CREATE TABLE vat_periods(id bigserial PRIMARY KEY, starts date NOT NULL, ends date NOT NULL CHECK(ends>=starts),
      state text NOT NULL, snapshot jsonb NOT NULL, prepared bigint NOT NULL REFERENCES users(id),
      reviewed bigint REFERENCES users(id), reason text,created_at timestamptz DEFAULT now())").statement().await?;
    Ok(())
}
