use super::posting;
use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::json;

const URL: &str = "/accounting/treasury";

pub async fn index() -> laravel::Result<Page> {
    let today = posting::today().await?;
    let enabled = posting::enabled(today).await?;
    let checks =
        db::query!("SELECT purpose,expected,actual FROM ledger_checks WHERE account_id IS NOT NULL ORDER BY purpose")
            .select_as::<(String, Decimal, Decimal)>()
            .await?;
    let parties = db::query!("SELECT id,name FROM entities ORDER BY name")
        .select_as::<(u64, String)>()
        .await?;
    let balances = db::query!("SELECT entity_id,sale,balance FROM party_balances ORDER BY entity_id")
        .select_as::<(u64, bool, Decimal)>()
        .await?;
    let allocation_order = super::policies::value("allocation_order", None).await?;
    let independent = super::policies::value("bank_review", None).await? == "independent";
    let issued = db::query!("SELECT id,issued FROM invoice_balances WHERE balance>0")
        .select_as::<(u64, Date)>()
        .await?;
    let installments =
        db::query!("SELECT id,due,amount,balance FROM installment_balances WHERE scheduled ORDER BY due,id")
            .select_as::<(u64, Date, Decimal, Decimal)>()
            .await?;
    let invoices =
        db::query!("SELECT b.id,b.entity_id,b.sale,coalesce(p.due,b.due) due,b.total,b.balance,{today}::date-coalesce(p.due,b.due) days_late
            FROM invoice_balances b LEFT JOIN (SELECT id,min(due) due FROM installment_balances WHERE scheduled AND balance>0 GROUP BY id) p USING(id)
            ORDER BY due,id")
            .select_as::<(u64, u64, bool, Date, Decimal, Decimal, i32)>()
            .await?;
    let vouchers = db::query!(
        "SELECT coalesce(jsonb_agg(to_jsonb(v)||jsonb_build_object('payroll',r.run_id IS NOT NULL) ORDER BY v.id DESC),'[]'::jsonb)::text FROM voucher_balances v LEFT JOIN payroll_payments r ON r.voucher_id=v.id"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let vouchers: serde_json::Value = serde_json::from_str(&vouchers)?;
    let sources = db::query!("SELECT source_kind,source_id,journal_id FROM journal_sources ORDER BY journal_id DESC")
        .select_as::<(String, u64, u64)>()
        .await?;
    let allocations = db::query!("SELECT voucher_id,invoice_id,amount FROM voucher_allocations")
        .select_as::<(u64, u64, Decimal)>()
        .await?;
    let funds=db::query!("SELECT p.purpose,coalesce(sum(l.debit-l.credit) FILTER(WHERE j.status='posted'),0),a.code||' · '||a.name FROM posting_accounts p JOIN accounts a ON a.id=p.account_id LEFT JOIN journal_entry_lines l ON l.account_id=p.account_id LEFT JOIN journal_entries j ON j.id=l.journal_entry_id WHERE split_part(p.purpose,':',1) IN ('bank','cash') GROUP BY p.purpose,a.code,a.name ORDER BY p.purpose").select_as::<(String,Decimal,String)>().await?;
    let matches = db::query!("SELECT voucher_id,fund,reference FROM bank_matches")
        .select_as::<(u64, String, String)>()
        .await?;
    Ok(inertia::render(
        "Apps/Accounting/Treasury",
        props! {installments,issued,allocation_order,independent,today,enabled,parties,balances,invoices,vouchers,sources,allocations,funds,checks,matches},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Voucher {
    #[validate(required, max_length(80))]
    reference: String,
    #[validate(required,one_of(["receipt","payment","expense","transfer"]))]
    kind: String,
    #[validate(required, max_length(40))]
    fund: String,
    destination: Option<String>,
    entity_id: Option<u64>,
    #[validate(required, decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
    amount: Decimal,
    #[validate(required, max_length(200))]
    description: String,
    #[validate(required)]
    entry_date: Date,
    #[serde(default)]
    #[validate(max_items(100))]
    allocations: Vec<Allocation>,
}
#[laravel::input]
pub struct Allocation {
    #[validate(required)]
    invoice_id: u64,
    #[validate(required, decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
    amount: Decimal,
}

async fn allocate(id: u64, items: &mut [Allocation]) -> laravel::Result<()> {
    db::query!("SELECT id FROM treasury_vouchers WHERE id={id} FOR UPDATE")
        .scalar::<u64>()
        .await?;
    items.sort_by_key(|l| l.invoice_id);
    for line in items {
        let invoice = line.invoice_id;
        let amount = &line.amount;
        db::query!("SELECT id FROM trade_documents WHERE id={invoice} FOR UPDATE")
            .scalar::<u64>()
            .await?;
        if db::query!("INSERT INTO voucher_allocations(voucher_id,invoice_id,amount)
            SELECT v.id,d.id,{amount} FROM voucher_balances v JOIN invoice_balances d ON v.entity_id=d.entity_id AND d.sale=(v.kind='receipt')
            WHERE v.id={id} AND d.id={invoice} AND v.reversed_by IS NULL AND v.available>={amount} AND d.balance>={amount}
            ON CONFLICT(voucher_id,invoice_id) DO UPDATE SET amount=voucher_allocations.amount+excluded.amount RETURNING voucher_id").scalar::<u64>().await?.is_none(){
            invalid!(amount=>lang::get!("Check the party, invoice and unallocated amount."));
        }
    }
    Ok(())
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Voucher>) -> laravel::Result<Redirect> {
    let Voucher {
        reference,
        kind,
        fund,
        destination,
        entity_id,
        amount,
        description,
        entry_date,
        mut allocations,
    } = form;
    let actor = user.id;
    db::transaction(async |_|{
        if !posting::enabled(entry_date).await? || entry_date>posting::today().await?{
            invalid!(status=>lang::get!("Financial activation is pending review."));
        }
        if matches!(kind.as_str(),"receipt"|"payment"){
            if db::query!("SELECT id FROM entities WHERE id={entity_id} AND (kind='both' OR kind=CASE WHEN {kind}='receipt' THEN 'customer' ELSE 'supplier' END)").scalar::<u64>().await?.is_none(){
                invalid!(entity_id=>lang::get!("Check the party, invoice and unallocated amount."));
            }
        }else if entity_id.is_some() || !allocations.is_empty(){invalid!(entity_id=>lang::get!("Check the party, invoice and unallocated amount."));}
        if (kind=="transfer")!=destination.is_some() || destination.as_ref()==Some(&fund){
            invalid!(fund=>lang::get!("Check the default posting accounts."));
        }
        for key in std::iter::once(&fund).chain(destination.iter()){
            if db::query!("SELECT account_id FROM posting_accounts WHERE purpose={key} AND split_part(purpose,':',1) IN ('bank','cash') FOR SHARE").scalar::<u64>().await?.is_none(){
                invalid!(fund=>lang::get!("Check the default posting accounts."));
            }
        }
        let id=db::query!("INSERT INTO treasury_vouchers(reference,kind,entity_id,fund,destination,amount,entry_date,description,actor_id)
            VALUES({reference},{kind},{entity_id},{fund},{destination},{amount},{entry_date},{description},{actor}) ON CONFLICT DO NOTHING RETURNING id").scalar::<u64>().await?;
        let Some(id)=id else{invalid!(reference=>lang::get!("This voucher reference already exists."));};
        allocate(id,&mut allocations).await?;
        let mut entry=posting::Entry::default();
        match kind.as_str(){
            "receipt"=>entry.pair(&fund,"receivable",amount),
            "payment"=>entry.pair("payable",&fund,amount),
            "expense"=>entry.pair("expense",&fund,amount),
            _=>entry.pair(destination.as_deref().ok_or_else(||laravel::abort(400))?,&fund,amount),
        }
        entry.post("voucher",id,actor,entry_date).await?;
        AccessEvent::record(&format!("#{actor}"),"voucher.posted",&format!("voucher:{id}"),json!({"reference":reference,"kind":kind})).await
    }).await?;
    Ok(Redirect::to(URL))
}

pub mod allocations {
    use super::*;
    #[laravel::input]
    #[validate(authenticated)]
    pub struct Request {
        #[validate(required)]
        voucher_id: u64,
        #[validate(required)]
        invoice_id: u64,
        #[validate(required, decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
        amount: Decimal,
        #[validate(required, decimal(0, 3), min_value(0.001))]
        expected: Decimal,
    }
    pub async fn store(
        Authenticated(user): Authenticated<User>,
        Valid(form): Valid<Request>,
    ) -> laravel::Result<Redirect> {
        let Request {
            voucher_id: id,
            invoice_id,
            amount,
            expected,
        } = form;
        db::transaction(async |_| {
            if !posting::enabled(posting::today().await?).await? {
                invalid!(status=>lang::get!("Financial activation is pending review."));
            }
            db::query!("SELECT id FROM treasury_vouchers WHERE id={id} FOR UPDATE")
                .scalar::<u64>()
                .await?;
            if db::query!("SELECT available FROM voucher_balances WHERE id={id}")
                .scalar::<Decimal>()
                .await?
                != Some(expected)
            {
                invalid!(amount=>lang::get!("Check the party, invoice and unallocated amount."));
            }
            allocate(
                id,
                &mut [Allocation {
                    invoice_id,
                    amount: amount.clone(),
                }],
            )
            .await?;
            AccessEvent::record(
                &format!("#{}", user.id),
                "voucher.allocated",
                &format!("voucher:{id}"),
                json!({"invoice":invoice_id,"amount":amount}),
            )
            .await
        })
        .await?;
        Ok(Redirect::to(URL))
    }
}

pub mod corrections {
    use super::*;
    #[laravel::input]
    #[validate(authenticated)]
    pub struct Correction {
        #[validate(required)]
        id: u64,
        #[validate(required,one_of(["match","reverse","journal"]))]
        action: String,
        #[validate(required, max_length(100))]
        reason: String,
        #[validate(decimal(0, 3))]
        amount: Option<Decimal>,
        fund: Option<String>,
    }
    pub async fn store(
        Authenticated(user): Authenticated<User>,
        Valid(form): Valid<Correction>,
    ) -> laravel::Result<Redirect> {
        let actor = user.id;
        let Correction {
            id,
            action,
            reason,
            amount,
            fund,
        } = form;
        db::transaction(async |_|{
            let date=posting::today().await?;
            if !posting::enabled(date).await?{invalid!(status=>lang::get!("Financial activation is pending review."));}
            if action=="match"{
                db::query!("SELECT id FROM treasury_vouchers WHERE id={id} FOR UPDATE").scalar::<u64>().await?;
                if super::super::policies::value("bank_review",None).await?=="independent" && db::query!("SELECT actor_id FROM treasury_vouchers WHERE id={id}").scalar::<u64>().await?==Some(actor){
                    invalid!(status=>lang::get!("A different approver is required."));
                }
                if db::query!("INSERT INTO bank_matches(voucher_id,fund,reference,actor_id) SELECT id,coalesce({fund},fund),{reason},{actor} FROM treasury_vouchers WHERE id={id} AND reversed_by IS NULL
                    AND split_part(coalesce({fund},fund),':',1)='bank' AND coalesce({fund},fund) IN(fund,destination)
                    AND {amount}=CASE WHEN kind='receipt' OR {fund}=destination THEN amount ELSE -amount END
                    ON CONFLICT DO NOTHING RETURNING voucher_id").scalar::<u64>().await?.is_none(){
                    invalid!(amount=>lang::get!("Check the signed bank amount and statement reference."));
                }
            }else{
                let journal=if action=="journal"{
                    if db::query!("SELECT journal_id FROM journal_sources WHERE journal_id={id} UNION ALL SELECT journal FROM opening_reviews WHERE approved IS NOT NULL AND journal={id}").scalar::<u64>().await?.is_some(){invalid!(status=>lang::get!("Check the reversal reference."));}
                    id
                }else{
                    db::query!("SELECT id FROM treasury_vouchers WHERE id={id} FOR UPDATE").scalar::<u64>().await?;
                    if db::query!("SELECT run_id FROM payroll_payments WHERE voucher_id={id}").scalar::<u64>().await?.is_some(){invalid!(status=>lang::get!("Check the reversal reference."));}
                    if db::query!("UPDATE treasury_vouchers SET reversed_by={actor},reason={reason},reversed_on={date} WHERE id={id} AND reversed_by IS NULL AND NOT EXISTS(SELECT 1 FROM bank_matches WHERE voucher_id={id}) RETURNING id").scalar::<u64>().await?.is_none(){invalid!(status=>lang::get!("Check the reversal reference."));}
                    db::query!("SELECT journal_id FROM journal_sources WHERE source_kind='voucher' AND source_id={id}").scalar::<u64>().await?.ok_or_else(||laravel::abort(404))?
                };
                posting::reverse(journal,actor,date).await?;
            }
            AccessEvent::record(&format!("#{actor}"),"treasury.review",&format!("{action}:{id}"),json!({"reason":reason})).await
        }).await?;
        Ok(Redirect::to(URL))
    }
}
