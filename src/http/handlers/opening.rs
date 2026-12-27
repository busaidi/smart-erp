use crate::models::{AccessEvent, Role, User};
use laravel::{auth::Authenticated, db, lang, prelude::*, validation::invalid};
use serde_json::{Value, json};

async fn snapshot() -> laravel::Result<String> {
    db::query!("SELECT jsonb_build_object(
        'historical_payroll',(SELECT jsonb_agg(to_jsonb(r) ORDER BY id) FROM payroll_runs r WHERE state='approved'),
        'company',(SELECT to_jsonb(c) FROM company_settings c WHERE id=1),
        'policies',(SELECT max(id) FROM operating_policies),
        'taxes',(SELECT jsonb_agg(to_jsonb(c) ORDER BY id) FROM tax_codes c),
        'approvals',(SELECT jsonb_agg(to_jsonb(a) ORDER BY id) FROM vat_approvals a),
        'distribution',(SELECT jsonb_agg(to_jsonb(d) ORDER BY tax_id,account_id) FROM vat_distributions d),
        'checks',(SELECT jsonb_agg(to_jsonb(c) ORDER BY purpose) FROM ledger_checks c),
        'accounts',(SELECT jsonb_agg(to_jsonb(p) ORDER BY purpose) FROM posting_accounts p),
        'parties',(SELECT jsonb_agg(to_jsonb(b) ORDER BY entity_id,sale) FROM party_balances b),
        'stock',(SELECT jsonb_agg(jsonb_build_array(i.id,i.quantity,i.unit_cost) ORDER BY i.id) FROM inventory_items i),
        'locations',(SELECT jsonb_agg(to_jsonb(b) ORDER BY item_id,warehouse_id,tag) FROM stock_balances b),
        'journals',(SELECT jsonb_agg(jsonb_build_array(id,revision,status,entry_date) ORDER BY id) FROM journal_entries),
        'lines',(SELECT jsonb_agg(jsonb_build_array(id,journal_entry_id,account_id,debit,credit) ORDER BY id) FROM journal_entry_lines)
    )::text").scalar::<String>().await?.ok_or_else(||laravel::abort(500))
}

pub async fn summary() -> laravel::Result<Value> {
    let raw=db::query!("SELECT jsonb_build_object('active',posting_from,
        'historical_payroll',(SELECT count(*) FROM payroll_runs WHERE state='approved'),
        'checks',(SELECT jsonb_agg(to_jsonb(c) ORDER BY purpose) FROM ledger_checks c),
        'last',(SELECT to_jsonb(r)-'snapshot' FROM opening_reviews r ORDER BY id DESC LIMIT 1),
        'drafts',(SELECT jsonb_agg(jsonb_build_array(id,description) ORDER BY id) FROM journal_entries WHERE status='draft')
        )::text FROM company_settings WHERE id=1").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
    Ok(serde_json::from_str(&raw)?)
}

#[laravel::input]
#[validate(authenticated)]
pub struct Review {
    #[validate(required,one_of(["prepare","approve"]))]
    action: String,
    #[validate(required, max_length(250))]
    evidence: String,
    #[validate(max_length(100))]
    backup_owner: Option<String>,
    journal: Option<u64>,
    review: Option<u64>,
    historical_payroll: Option<u64>,
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Review>) -> laravel::Result<Redirect> {
    let actor = user.id;
    let Review {
        action,
        evidence,
        backup_owner,
        journal,
        review,
        historical_payroll,
    } = form;
    db::transaction(async |_|{
        Role::lock_access(Some(actor)).await?;
        let day=super::posting::today().await?;
        if evidence.trim().is_empty() || db::query!("SELECT id FROM company_settings WHERE posting_from IS NULL FOR UPDATE").scalar::<u64>().await?.is_none(){
            invalid!(evidence=>lang::get!("Check the cutover date, evidence and posting status."));
        }
        super::settings::ensure_open(day).await?;
        // Freeze financial inputs for the short transaction, never across the human review.
        db::query!("LOCK TABLE inventory_items,stock_balances,stock_counts,stock_transfers,sales_orders,purchase_orders,
            trade_documents,operating_policies,tax_codes,vat_approvals,vat_distributions,supplier_reviews,accounts,journal_entry_lines,journal_entries,payroll_runs IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        let historical=db::query!("SELECT count(*) FROM payroll_runs WHERE state='approved'").scalar::<u64>().await?.unwrap_or_default();
        if historical_payroll.unwrap_or_default()!=historical {
            invalid!(historical_payroll=>lang::get!("Review payroll issued before posting and confirm the opening balance."));
        }
        let data=snapshot().await?;
        let preparing=action=="prepare";
        let candidate=if preparing {journal} else {
            let Some((who,draft))=db::query!("SELECT prepared,journal FROM opening_reviews WHERE id={review}
                AND id=(SELECT max(id) FROM opening_reviews) AND cutover={day} AND approved IS NULL AND snapshot={data}::text::jsonb")
                .select_as::<(u64,Option<u64>)>().await?.pop() else {invalid!(review=>lang::get!("Balances or settings changed. Prepare a new review."));};
            if who==actor {invalid!(review=>lang::get!("A different approver is required."));}
            draft
        };
        let mappings=db::query!("SELECT purpose FROM posting_accounts p JOIN accounts a ON a.id=p.account_id WHERE NOT a.is_group").select_as::<String>().await?;
        if super::settings::PURPOSES.iter().any(|(key,_)|!mappings.iter().any(|p|p==key)){
            invalid!(evidence=>lang::get!("Check the default posting accounts."));
        }
        if db::query!("SELECT EXISTS(
            SELECT 1 FROM stock_counts WHERE approved_by IS NULL AND NOT replaced
            UNION ALL SELECT 1 FROM stock_transfers WHERE quantity<>received
            UNION ALL SELECT 1 FROM inventory_items i WHERE quantity<>coalesce((SELECT sum(quantity) FROM stock_balances WHERE item_id=i.id),0)
            UNION ALL SELECT 1 FROM sales_orders WHERE status='confirmed'
            UNION ALL SELECT 1 FROM purchase_orders WHERE status='ordered'
            UNION ALL SELECT 1 FROM supplier_reviews WHERE state='pending'
            UNION ALL SELECT 1 FROM payroll_runs r WHERE state='review' OR (state='approved' AND
                (coalesce(accrued_on,period)>{day} OR EXISTS(SELECT 1 FROM journal_sources s WHERE s.source_kind='payroll' AND s.source_id=r.id)))
            UNION ALL SELECT 1 FROM journal_entries WHERE (status='draft' AND id IS DISTINCT FROM {candidate}::bigint) OR entry_date>{day}
            UNION ALL SELECT 1 FROM trade_lines l WHERE delivered<>coalesce((SELECT sum(CASE WHEN kind='invoice' THEN quantity WHEN kind='note' THEN -quantity ELSE quantity END)
                FROM trade_documents WHERE (l.side='sale' AND sale_id=l.id) OR (l.side='purchase' AND purchase_id=l.id)),0))")
            .scalar::<bool>().await?==Some(true){
            invalid!(evidence=>lang::get!("Resolve open documents and stock differences before cutover."));
        }
        if let Some(id)=candidate{
            let Some(revision)=db::query!("SELECT revision FROM journal_entries WHERE id={id} AND status='draft' AND entry_date={day} AND NOT EXISTS(SELECT 1 FROM journal_sources WHERE journal_id={id})").scalar::<i64>().await? else {
                invalid!(journal=>lang::get!("Check the opening journal."));
            };
            if !preparing{
                if db::query!("SELECT actor_id FROM document_authors WHERE kind='journal' AND document_id={id}").scalar::<u64>().await?.is_none_or(|a|a==actor){
                    invalid!(review=>lang::get!("A different approver is required."));
                }
                super::account_entries::posting::post(id,revision,actor).await?;
            }
        }
        let preview=if preparing{candidate}else{None};
        if db::query!("SELECT EXISTS(SELECT 1 FROM ledger_checks c WHERE account_id IS NULL OR expected<>actual+
           coalesce((SELECT sum(debit-credit) FROM journal_entry_lines WHERE journal_entry_id={preview} AND account_id=c.account_id),0))")
           .scalar::<bool>().await?==Some(true){invalid!(journal=>lang::get!("Reconcile inventory and party balances before closing."));}
        if preparing{
            if backup_owner.as_deref().is_none_or(|s|s.trim().is_empty()){invalid!(backup_owner=>lang::get!("Enter the backup and recovery owner."));}
            db::query!("INSERT INTO opening_reviews(cutover,prepared,journal,snapshot,evidence,backup_owner) VALUES({day},{actor},{journal},{data}::text::jsonb,{evidence},{backup_owner})").insert().await?;
        }else{
            db::query!("UPDATE opening_reviews SET approved={actor},decision={evidence} WHERE id={review}").update().await?;
            db::query!("UPDATE company_settings SET posting_from={day} WHERE id=1").update().await?;
        }
        AccessEvent::record(&format!("#{actor}"),"opening.review",&action,json!({"day":day,"journal":candidate,"evidence":evidence,"review":review,"historical_payroll":historical})).await
    }).await?;
    Ok(Redirect::to("/admin/settings").with("status", lang::get!("Record saved.")))
}
