use laravel::db::{self,Transaction};

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()>{
    db::query!(tx,"ALTER TABLE company_settings ADD posting_from date").statement().await?;
    db::query!(tx,"CREATE TABLE treasury_vouchers(
        id bigserial PRIMARY KEY,reference varchar(80) UNIQUE NOT NULL,kind text NOT NULL CHECK(kind IN ('receipt','payment','expense','transfer')),
        entity_id bigint REFERENCES entities(id),fund text NOT NULL REFERENCES posting_accounts(purpose),
        destination text REFERENCES posting_accounts(purpose),CHECK((kind='transfer')=(destination IS NOT NULL)),CHECK(fund<>destination),
        amount numeric(15,3) NOT NULL CHECK(amount>0),entry_date date NOT NULL,description varchar(200) NOT NULL,
        actor_id bigint NOT NULL REFERENCES users(id),created_at timestamptz NOT NULL DEFAULT now(),
        reversed_by bigint REFERENCES users(id),reversed_on date,reason varchar(200),
        CHECK((kind IN ('receipt','payment'))=(entity_id IS NOT NULL)))").statement().await?;
    db::query!(tx,"CREATE TABLE bank_matches(voucher_id bigint REFERENCES treasury_vouchers(id),fund text REFERENCES posting_accounts(purpose),
        reference varchar(100) NOT NULL,actor_id bigint NOT NULL REFERENCES users(id),matched_at timestamptz DEFAULT now(),
        PRIMARY KEY(voucher_id,fund),UNIQUE(fund,reference))").statement().await?;
    db::query!(tx,"CREATE TABLE voucher_allocations(
        voucher_id bigint REFERENCES treasury_vouchers(id),invoice_id bigint REFERENCES trade_documents(id),
        amount numeric(15,3) NOT NULL CHECK(amount>0),PRIMARY KEY(voucher_id,invoice_id))").statement().await?;
    db::query!(tx,"CREATE TABLE journal_sources(
        journal_id bigint PRIMARY KEY REFERENCES journal_entries(id),source_kind text NOT NULL,source_id bigint NOT NULL,
        actor_id bigint NOT NULL REFERENCES users(id),UNIQUE(source_kind,source_id))").statement().await?;
    db::query!(tx,"CREATE VIEW voucher_balances AS SELECT v.*,v.amount-coalesce((SELECT sum(a.amount) FROM voucher_allocations a WHERE a.voucher_id=v.id),0) available FROM treasury_vouchers v").statement().await?;
    db::query!(tx,"CREATE VIEW invoice_balances AS
        SELECT d.id,d.entity_id,d.party,d.sale_id IS NOT NULL AS sale,d.issued,d.due,d.net+d.tax AS total,
        d.net+d.tax-coalesce((SELECT sum(n.net+n.tax) FROM trade_documents n WHERE n.original_id=d.id),0)-
        coalesce((SELECT sum(a.amount) FROM voucher_allocations a JOIN treasury_vouchers v ON v.id=a.voucher_id
        WHERE a.invoice_id=d.id AND v.reversed_by IS NULL),0) AS balance,
        (now() AT TIME ZONE 'Asia/Muscat')::date-d.due AS days_late
        FROM trade_documents d WHERE d.kind='invoice'").statement().await?;
    db::query!(tx,"CREATE VIEW party_balances AS
        SELECT entity_id,sale,sum(amount) AS balance FROM (
        SELECT entity_id,sale,balance amount FROM invoice_balances UNION ALL
        SELECT entity_id,kind='receipt',-available FROM voucher_balances WHERE entity_id IS NOT NULL AND reversed_by IS NULL
        ) x GROUP BY entity_id,sale").statement().await?;
    db::query!(tx,"CREATE TABLE recognition_state(line_id bigint PRIMARY KEY REFERENCES sales_order_items(id),deferred numeric(26,3) NOT NULL, unbilled numeric(26,3) NOT NULL)").statement().await?;
    db::query!(tx,"CREATE VIEW ledger_checks AS
        WITH totals AS (
            SELECT 'receivable' purpose,coalesce(sum(balance),0) expected FROM party_balances WHERE sale
            UNION ALL SELECT 'payable',-coalesce(sum(balance),0) FROM party_balances WHERE NOT sale
            UNION ALL SELECT 'inventory',coalesce(sum(quantity*unit_cost),0) FROM inventory_items)
        SELECT t.purpose,t.expected,p.account_id,coalesce(sum(l.debit-l.credit) FILTER(WHERE j.status='posted'),0) actual
        FROM totals t LEFT JOIN posting_accounts p ON p.purpose=t.purpose
        LEFT JOIN journal_entry_lines l ON l.account_id=p.account_id LEFT JOIN journal_entries j ON j.id=l.journal_entry_id
        GROUP BY t.purpose,t.expected,p.account_id").statement().await?;
    Ok(())
}
