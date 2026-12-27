use crate::models::{AccessEvent, InventoryMovement, JournalEntry, JournalEntryLine};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::json;
use std::collections::BTreeMap;

pub async fn today() -> laravel::Result<Date> {
    db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date")
        .scalar::<Date>()
        .await?
        .ok_or_else(|| laravel::abort(500))
}

pub async fn enabled(date: Date) -> laravel::Result<bool> {
    let start = db::query!("SELECT posting_from FROM company_settings WHERE id=1 FOR SHARE")
        .scalar::<Option<Date>>()
        .await?
        .flatten();
    if start.is_some_and(|d| date < d) {
        invalid!(status=>lang::get!("The fiscal period is closed."));
    }
    Ok(start.is_some())
}

// A positive amount is a debit. Every pair is created inside its source transaction.
#[derive(Default)]
pub struct Entry(BTreeMap<String, Decimal>, BTreeMap<u64, Decimal>);
impl Entry {
    pub fn pair(&mut self, debit: &str, credit: &str, amount: Decimal) {
        *self.0.entry(debit.to_owned()).or_default() += &amount;
        *self.0.entry(credit.to_owned()).or_default() -= amount;
    }
    pub async fn post(self, kind: &str, id: u64, actor: u64, date: Date) -> laravel::Result<()> {
        super::settings::ensure_open(date).await?;
        let mut lines = self.1;
        for (purpose, amount) in self.0 {
            if amount == Decimal::default() {
                continue;
            }
            let Some(account)=db::query!("SELECT a.id FROM posting_accounts p JOIN accounts a ON a.id=p.account_id WHERE p.purpose={purpose} AND NOT a.is_group FOR SHARE").scalar::<u64>().await? else{
                invalid!(status=>lang::get!("Check the default posting accounts."));
            };
            *lines.entry(account).or_default() += amount;
        }
        if lines.is_empty() {
            return Ok(());
        }
        if lines.len() < 2 || lines.values().any(|v| *v == Decimal::default()) {
            invalid!(status=>lang::get!("Check the default posting accounts."));
        }
        write(kind, id, actor, date, lines).await
    }
}

async fn write(kind: &str, id: u64, actor: u64, date: Date, lines: BTreeMap<u64, Decimal>) -> laravel::Result<()> {
    let mode = match kind {
        "document" | "movement" | "payroll" => super::policies::value(&format!("{kind}_posting"), None).await?,
        "voucher" => {
            if db::query!("SELECT EXISTS(SELECT 1 FROM journal_sources s JOIN journal_entries j ON j.id=s.journal_id WHERE j.status='draft' AND j.entry_date<=(now() AT TIME ZONE 'Asia/Muscat')::date)").scalar::<bool>().await?==Some(true){
                invalid!(status=>lang::get!("Post pending source journals first."));
            }
            "immediate".to_owned()
        }
        _ => "immediate".to_owned(),
    };
    let pending = mode != "immediate";
    let status = if pending { "draft" } else { "posted" };
    let reference = format!("{kind}:{id}");
    let entry = create!(JournalEntry {
        entry_date: date,
        description: &reference,
        reference: Some(reference.clone()),
        status: status
    })
    .await?;
    let journal = entry.id;
    db::query!(
        "INSERT INTO journal_sources(journal_id,source_kind,source_id,actor_id,posting_mode) VALUES({journal},{kind},{id},{actor},{mode})"
    )
    .insert()
    .await?;
    if pending {
        super::controls::author("journal", journal, actor).await?;
    }
    let mut balance = Decimal::default();
    for (account_id, value) in lines {
        balance += &value;
        let (debit, credit) = if value > Decimal::default() {
            (value, Decimal::default())
        } else {
            (Decimal::default(), -value)
        };
        create!(JournalEntryLine {
            journal_entry_id: journal,
            account_id,
            debit,
            credit
        })
        .await?;
    }
    if balance != Decimal::default() {
        invalid!(status=>lang::get!("Check the default posting accounts."));
    }
    AccessEvent::record(
        &format!("#{actor}"),
        if pending { "journal.pending" } else { "journal.posted" },
        &format!("journal:{journal}"),
        json!({"source":reference,"mode":mode}),
    )
    .await
}

pub async fn reverse(journal: u64, actor: u64, date: Date) -> laravel::Result<()> {
    super::settings::ensure_open(date).await?;
    let row = db::query!(
        "SELECT id FROM journal_entries WHERE id={journal} AND status='posted' AND entry_date<={date} FOR UPDATE"
    )
    .scalar::<u64>()
    .await?;
    if row.is_none()
        || db::query!("SELECT journal_id FROM journal_sources WHERE source_kind='reversal' AND source_id={journal}")
            .scalar::<u64>()
            .await?
            .is_some()
    {
        invalid!(status=>lang::get!("Check the reversal reference."));
    }
    let lines=db::query!("SELECT account_id,sum(credit-debit) FROM journal_entry_lines WHERE journal_entry_id={journal} GROUP BY account_id HAVING sum(credit-debit)<>0").select_as::<(u64,Decimal)>().await?;
    if lines.len() < 2 {
        invalid!(status=>lang::get!("Check the reversal reference."));
    }
    write("reversal", journal, actor, date, lines.into_iter().collect()).await
}

// Allocate delivered quantities to invoices in issue order; the unmatched portion
// stays deferred. Outstanding units use the original order price until invoiced.
async fn recognize(entry: &mut Entry, line: u64) -> laravel::Result<()> {
    let (deferred,unbilled)=db::query!("WITH units AS (
        SELECT coalesce(sum(CASE WHEN source='sale' THEN quantity ELSE -quantity END),0) done
        FROM inventory_movements WHERE line_id={line} AND source IN ('sale','sale_return')),
        bills AS (SELECT d.id,d.quantity-coalesce(sum(n.quantity),0) qty,d.net-coalesce(sum(n.net),0) net
        FROM trade_documents d LEFT JOIN trade_documents n ON n.original_id=d.id WHERE d.sale_id={line} AND d.kind='invoice' GROUP BY d.id),
        running AS (SELECT *,sum(qty) OVER(ORDER BY id) cumulative FROM bills WHERE qty>0)
        SELECT coalesce((SELECT sum(round(net*least(qty,greatest(cumulative-done,0))/qty,3)) FROM running),0),
        round(greatest(done-coalesce((SELECT sum(qty) FROM bills),0),0)*coalesce((l.spec->>'net')::numeric/l.quantity,l.unit_price),3) FROM units,sales_order_items l WHERE l.id={line}")
        .select_as::<(Decimal,Decimal)>().await?.pop().ok_or_else(||laravel::abort(404))?;
    let (old_d, old_u) = db::query!("SELECT deferred,unbilled FROM recognition_state WHERE line_id={line} FOR UPDATE")
        .select_as::<(Decimal, Decimal)>()
        .await?
        .pop()
        .unwrap_or_default();
    entry.pair("sales", "deferred", &deferred - old_d);
    entry.pair("unbilled", "sales", &unbilled - old_u);
    db::query!("INSERT INTO recognition_state VALUES({line},{deferred},{unbilled}) ON CONFLICT(line_id) DO UPDATE SET deferred=excluded.deferred,unbilled=excluded.unbilled").insert().await?;
    Ok(())
}

pub async fn invoice(id: u64, actor: u64) -> laravel::Result<()> {
    let date = today().await?;
    if !enabled(date).await? {
        return Ok(());
    }
    let (sale,line,qty,net,tax)=db::query!("SELECT sale_id IS NOT NULL,coalesce(sale_id,purchase_id),CASE WHEN kind='note' THEN -quantity ELSE quantity END,CASE WHEN kind='note' THEN -net ELSE net END,CASE WHEN kind='note' THEN -tax ELSE tax END FROM trade_documents WHERE id={id}").select_as::<(bool,u64,i64,Decimal,Decimal)>().await?.pop().ok_or_else(||laravel::abort(404))?;
    let mut entry = Entry::default();
    if sale {
        entry.pair("receivable", "sales", net);
        entry.pair("receivable", "output_tax", tax);
        recognize(&mut entry, line).await?;
    } else {
        let base = db::query!("SELECT round(coalesce((spec->>'net')::numeric/quantity,unit_cost)*{qty},3) FROM purchase_order_items WHERE id={line}")
            .scalar::<Decimal>()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        entry.pair("variance", "payable", net - &base);
        entry.pair("received_unbilled", "payable", base);
        let (reverse, blocked) = db::query!(
            "SELECT coalesce(sum((c->>'tax')::numeric) FILTER(WHERE c->>'category'='reverse'),0),
            coalesce(sum((c->>'tax')::numeric-(c->>'deductible')::numeric),0)
            FROM trade_documents d CROSS JOIN LATERAL jsonb_array_elements(d.breakdown) c WHERE d.id={id}"
        )
        .select_as::<(Decimal, Decimal)>()
        .await?
        .pop()
        .unwrap_or_default();
        let sign = Decimal::from(if qty < 0 { -1 } else { 1 });
        entry.pair("input_tax", "payable", tax);
        entry.pair("input_tax", "output_tax", reverse * &sign);
        entry.pair("expense", "input_tax", blocked * sign);
    }
    // Redirect the allocated portion away from the company default.
    for (account, amount) in super::taxes::distributions::allocate(id, sale).await? {
        let purpose = if sale { "output_tax" } else { "input_tax" };
        let debit = if sale { -amount } else { amount };
        *entry.0.entry(purpose.to_owned()).or_default() -= &debit;
        *entry.1.entry(account).or_default() += debit;
    }
    entry.post("document", id, actor, date).await
}

pub async fn movement(m: &InventoryMovement, actor: u64) -> laravel::Result<()> {
    let source = m.source.as_deref().unwrap_or_default();
    if source == "transfer" {
        return Ok(());
    }
    let date = today().await?;
    if !enabled(date).await? {
        return Ok(());
    }
    let mut entry = Entry::default();
    let qty = if m.kind == "in" { m.quantity } else { -m.quantity };
    let value = (m.unit_cost.clone().unwrap_or_default() * Decimal::from(qty)).round(3);
    let line = m.line_id.unwrap_or_default();
    match source {
        "sale" | "sale_return" => {
            entry.pair("inventory", "cost", value);
            recognize(&mut entry, line).await?;
        }
        "purchase" | "purchase_return" => {
            let base = db::query!("SELECT round(coalesce((spec->>'net')::numeric/quantity,unit_cost)*{qty},3) FROM purchase_order_items WHERE id={line}")
                .scalar::<Decimal>()
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            let movement_id = m.id;
            let freight =
                db::query!("SELECT freight FROM inventory_movements WHERE id={movement_id} AND freight IS NOT NULL")
                    .scalar::<Decimal>()
                    .await?
                    .unwrap_or_else(|| value - &base);
            entry.pair("inventory", "freight", freight);
            entry.pair("inventory", "received_unbilled", base);
        }
        _ => entry.pair("inventory", "adjustment", value),
    }
    entry.post("movement", m.id, actor, date).await
}
