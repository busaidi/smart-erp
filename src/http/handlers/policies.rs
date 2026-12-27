use crate::models::{AccessEvent, Role, User};
use laravel::{
    auth::Authenticated,
    db,
    inertia::{self, Page, props},
    lang,
    numeric::Decimal,
    prelude::*,
    time::civil::Date,
    validation::invalid,
};
use serde_json::{Value, json};

// The first choice preserves the behavior of orders predating this registry.
// Empty choices denote an unsigned number. Only trade policies permit party overrides.
const RULES: &[(&str, &[&str], &str)] = &[
    (
        "sale_billing",
        &["either", "after_execution", "before_execution"],
        "customer",
    ),
    (
        "purchase_billing",
        &["either", "after_execution", "before_execution"],
        "supplier",
    ),
    ("delivery_parts", &["partial", "line", "order"], "customer"),
    ("receipt_parts", &["partial", "line", "order"], "supplier"),
    (
        "sale_invoice_parts",
        &["partial", "line", "order", "delivery"],
        "customer",
    ),
    (
        "purchase_invoice_parts",
        &["partial", "line", "order", "delivery"],
        "supplier",
    ),
    ("sale_review", &["single", "dual"], ""),
    ("purchase_review", &["single", "dual"], ""),
    ("credit_mode", &["warn", "block", "review"], "customer"),
    ("credit_basis", &["commitments", "receivables"], "customer"),
    ("credit_exception", &[], "customer"),
    (
        "supplier_variance",
        &["reason", "exact", "percent", "amount", "review"],
        "supplier",
    ),
    ("purchase_tax_review", &["reason", "review"], ""),
    ("supplier_tolerance", &[], "supplier"),
    ("quote_threshold", &[], "supplier"),
    ("minimum_quotes", &[], "supplier"),
    ("sale_due", &["days", "month_end"], "customer"),
    ("purchase_due", &["days", "month_end"], "supplier"),
    ("sale_tax_selection", &["flexible", "automatic", "manual"], "customer"),
    (
        "purchase_tax_selection",
        &["flexible", "automatic", "manual"],
        "supplier",
    ),
    ("document_language", &["interface", "ar", "en", "bilingual"], "customer"),
    ("movement_posting", &["immediate", "draft", "independent"], ""),
    ("document_posting", &["immediate", "draft", "independent"], ""),
    ("payroll_posting", &["immediate", "draft", "independent"], ""),
    ("allocation_order", &["manual", "due", "issue"], ""),
    ("bank_review", &["standard", "independent"], ""),
    ("approval_basis", &["conservative", "gross", "net", "total"], ""),
    ("month_close", &["manual", "scheduled"], ""),
    ("period_mode", &["open", "explicit"], ""),
    ("sale_invoice_numbers", &["sequence", "annual", "branch_year"], ""),
    ("purchase_invoice_numbers", &["sequence", "annual", "branch_year"], ""),
    ("sale_numbers", &["optional", "required", "annual", "branch_year"], ""),
    (
        "purchase_numbers",
        &["optional", "required", "annual", "branch_year"],
        "",
    ),
    ("report_compare", &["previous", "annual"], ""),
    ("idle_basis", &["movement", "sale"], ""),
    ("age_step_days", &[], ""),
    ("work_schedule", &["daily", "shifts"], ""),
    ("leave_unit", &["day", "half_day", "hour"], ""),
    ("workday_minutes", &[], ""),
    ("payroll_mode", &["manual", "attendance", "mixed"], ""),
    ("payroll_hour_rate", &[], ""),
    ("payroll_extra_rate", &[], ""),
    ("payroll_pay", &["single", "parts"], ""),
    (
        "fiscal_start",
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"],
        "",
    ),
    ("stock_transfer", &["direct", "staged"], ""),
    ("lot_suggestion", &["manual", "expiry", "oldest"], ""),
    ("reorder_basis", &["physical", "available"], ""),
    ("expense_split", &["manual", "quantity", "value", "weight"], ""),
];

fn default_value(key: &str) -> laravel::Result<String> {
    let rule = RULES.iter().find(|r| r.0 == key).ok_or_else(|| laravel::abort(500))?;
    Ok(rule.1.first().copied().unwrap_or("0").to_owned())
}

pub async fn value(key: &str, party: Option<u64>) -> laravel::Result<String> {
    value_on(key, party, super::posting::today().await?).await
}

pub async fn value_on(key: &str, party: Option<u64>, day: Date) -> laravel::Result<String> {
    let fallback = default_value(key)?;
    Ok(db::query!(
        "SELECT value FROM (
        SELECT DISTINCT ON (party) party,value FROM operating_policies
        WHERE key={key} AND (party IS NULL OR party={party}) AND effective_on<={day}
        ORDER BY party,effective_on DESC,id DESC
    ) p WHERE value IS NOT NULL ORDER BY party NULLS LAST LIMIT 1"
    )
    .scalar::<String>()
    .await?
    .unwrap_or(fallback))
}

pub async fn freeze(sale: bool, id: u64, party: u64) -> laravel::Result<()> {
    db::query!("LOCK TABLE operating_policies IN SHARE MODE")
        .statement()
        .await?;
    let mut defaults = json!({});
    for &(key, choices, scope) in RULES {
        if scope == if sale { "customer" } else { "supplier" }
            || matches!(
                key,
                "purchase_tax_review" | "approval_basis" | "sale_review" | "purchase_review"
            )
        {
            defaults[key] = json!({"value":choices.first().copied().unwrap_or("0"),"revision":0});
        }
    }
    let defaults = defaults.to_string();
    db::query!("INSERT INTO order_policies(sale,order_id,terms)
        SELECT {sale},{id},{defaults}::text::jsonb || coalesce(jsonb_object_agg(key,jsonb_build_object('value',value,'revision',id)),jsonb_build_object())
        FROM (SELECT DISTINCT ON (key) key,value,id FROM (
            SELECT DISTINCT ON (key,party) key,party,id,value FROM operating_policies
            WHERE jsonb_exists({defaults}::text::jsonb,key) AND (party IS NULL OR party={party}) AND effective_on<=(now() AT TIME ZONE 'Asia/Muscat')::date
            ORDER BY key,party,effective_on DESC,id DESC
        ) p WHERE value IS NOT NULL ORDER BY key,party NULLS LAST) t").insert().await?;
    Ok(())
}

pub async fn for_order(sale: bool, id: u64, key: &str) -> laravel::Result<String> {
    let fallback = default_value(key)?;
    Ok(db::query!(
        "SELECT terms->{key}::text->>'value' FROM order_policies
        WHERE sale={sale} AND order_id={id} AND jsonb_exists(terms,{key}::text)"
    )
    .scalar::<String>()
    .await?
    .unwrap_or(fallback))
}

pub async fn index() -> laravel::Result<Page> {
    let parties = db::query!("SELECT id,name,kind FROM entities ORDER BY name,id")
        .select_as::<(u64, String, String)>()
        .await?;
    let raw = db::query!(
        "SELECT coalesce(jsonb_agg(to_jsonb(p) ORDER BY effective_on DESC,id DESC),jsonb_build_array())::text
        FROM (SELECT DISTINCT ON (key,party,effective_on) id,key,party,value,effective_on,actor,reason FROM operating_policies
        ORDER BY key,party,effective_on,id DESC) p"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let revisions: Value = serde_json::from_str(&raw)?;
    let today = super::posting::today().await?;
    Ok(inertia::render(
        "Policies",
        props! {parties,revisions,today,rules=>RULES},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required)]
    key: String,
    party: Option<u64>,
    value: Option<String>,
    effective_on: Option<Date>,
    expected: Option<u64>,
    #[validate(required, max_length(200))]
    reason: String,
}

pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Change>) -> laravel::Result<Redirect> {
    let Change {
        key,
        party,
        value: choice,
        effective_on,
        expected,
        reason,
    } = form;
    let Some(&(_, options, scope)) = RULES.iter().find(|r| r.0 == key) else {
        return Err(laravel::abort(400));
    };
    let day = effective_on.unwrap_or(super::posting::today().await?);
    if day < super::posting::today().await? || reason.trim().is_empty() {
        invalid!(reason=>lang::get!("Enter a reason and a current or future date."));
    }
    let choice = choice.filter(|v| !v.is_empty());
    if let Some(v) = choice.as_deref() {
        let valid = if !options.is_empty() {
            options.contains(&v)
        } else if key == "age_step_days" {
            v.parse::<u32>().is_ok_and(|n| n <= 365)
        } else if key == "workday_minutes" {
            v.parse::<u32>().is_ok_and(|n| n <= 1440)
        } else if key == "minimum_quotes" {
            v.parse::<u32>().is_ok_and(|n| n <= 100)
        } else {
            v.len() <= 16
                && v.split_once('.').is_none_or(|(_, fraction)| fraction.len() <= 3)
                && v.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                && v.parse::<Decimal>().is_ok()
        };
        if !valid {
            invalid!(value=>lang::get!("Choose a valid policy value."));
        }
    }
    db::transaction(async |_|{
        Role::lock_access(Some(actor.id)).await?;
        if matches!(key.as_str(),"fiscal_start"|"period_mode"){
            db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE").scalar::<i64>().await?;
            if key=="fiscal_start" && (day!=super::posting::today().await? || db::query!("SELECT EXISTS(SELECT 1 FROM fiscal_periods) OR EXISTS(SELECT 1 FROM journal_entries WHERE status='posted')").scalar::<bool>().await?==Some(true)){
                invalid!(value=>lang::get!("Set the starting month before opening periods or posting entries."));
            }
        }
        if choice.as_deref()==Some("dual"){super::controls::ensure_reviewers(if key=="sale_review"{"sales.approve"}else{"purchases.approve"}).await?;}
        if choice.as_deref()==Some("independent"){super::controls::ensure_approvers("accounting.approve").await?;}
        if matches!(key.as_str(),"sale_invoice_parts"|"purchase_invoice_parts") && matches!(choice.as_deref(),Some("order"|"delivery")) && db::query!("SELECT invoice_stage FROM company_settings WHERE id=1 FOR SHARE").scalar::<String>().await?.as_deref()==Some("single"){
            invalid!(value=>lang::get!("Choose a valid policy value."));
        }
        db::query!("LOCK TABLE operating_policies IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        if let Some(id)=party && (scope.is_empty() || db::query!("SELECT id FROM entities WHERE id={id} AND kind IN ('both',{scope}) FOR SHARE").scalar::<u64>().await?.is_none()){
            invalid!(party=>lang::get!("Choose a valid party."));
        }
        if choice.as_deref()==Some("review"){super::controls::ensure_approvers(if key=="credit_mode"{"sales.approve"}else{"purchases.approve"}).await?;}
        let latest=db::query!("SELECT coalesce(max(id),0) FROM operating_policies WHERE key={key} AND party IS NOT DISTINCT FROM {party}::bigint").scalar::<u64>().await?.unwrap_or(0);
        if expected.is_some_and(|e|e!=latest){invalid!(value=>lang::get!("Record saved elsewhere. Refresh and try again."));}
        let before=value(&key,party).await?;
        let user=actor.id;
        db::query!("INSERT INTO operating_policies(key,party,value,effective_on,actor,reason) VALUES({key},{party},{choice},{day},{user},{reason})").insert().await?;
        AccessEvent::record(&format!("#{user}"),"policy.changed",&key,json!({"party":party,"previous_effective":before,"choice":choice,"effective_on":day,"reason":reason})).await
    }).await?;
    Ok(Redirect::to("/admin/settings/policies").with("status", lang::get!("Record saved.")))
}

// Outstanding invoices already include credits and receipts. Only add unbilled
// quantities, including this draft exactly once, when commitments are requested.
pub async fn exposure(id: u64, party: u64) -> laravel::Result<Decimal> {
    let commitments = value("credit_basis", Some(party)).await? == "commitments";
    calculate_exposure(id, party, commitments).await
}

pub(super) async fn calculate_exposure(id: u64, party: u64, commitments: bool) -> laravel::Result<Decimal> {
    Ok(db::query!("SELECT coalesce((SELECT balance FROM party_balances WHERE entity_id=e.id AND sale),0)
        + CASE WHEN {commitments} THEN coalesce((
            SELECT sum(round((l.quantity-coalesce(d.billed,0))*coalesce((l.spec->>'total')::numeric/l.quantity,l.unit_price),3))
            FROM sales_orders o JOIN sales_order_items l ON l.sales_order_id=o.id
            LEFT JOIN LATERAL (SELECT sum(quantity) billed FROM trade_documents WHERE sale_id=l.id AND kind='invoice') d ON true
            WHERE o.entity_id=e.id AND (o.status IN ('confirmed','fulfilled') OR (o.id={id} AND o.status='draft'))
        ),0) ELSE 0 END - e.credit_limit FROM entities e WHERE e.id={party} AND e.credit_limit IS NOT NULL")
        .scalar::<Decimal>().await?.unwrap_or_default())
}

pub async fn check_credit(id: u64, party: u64, actor: u64, reason: Option<&str>) -> laravel::Result<()> {
    db::query!("LOCK TABLE operating_policies IN SHARE MODE")
        .statement()
        .await?;
    db::query!("SELECT id FROM entities WHERE id={party} FOR NO KEY UPDATE")
        .scalar::<u64>()
        .await?;
    let excess = exposure(id, party).await?;
    if excess <= Decimal::default() {
        return Ok(());
    }
    let mode = value("credit_mode", Some(party)).await?;
    if mode == "warn" {
        return Ok(());
    }
    let cap = value("credit_exception", Some(party))
        .await?
        .parse::<Decimal>()
        .map_err(|_| laravel::abort(500))?;
    if mode != "review" || excess > cap {
        invalid!(status=>lang::get!("This order exceeds the allowed credit limit."));
    }
    let author = db::query!("SELECT actor_id FROM document_authors WHERE kind='sale' AND document_id={id}")
        .scalar::<u64>()
        .await?;
    if author.is_none_or(|a| a == actor) || reason.is_none_or(|v| v.trim().is_empty()) {
        invalid!(status=>lang::get!("A different approver must justify this credit exception."));
    }
    AccessEvent::record(
        &format!("#{actor}"),
        "credit.exception",
        &format!("sale:{id}"),
        json!({"excess":excess,"limit":cap,"reason":reason,"party":party}),
    )
    .await
}

// A series belongs to one company database and increments only on successful issuance.
pub(super) async fn number_invoice(sale: bool, header: u64, year: i16) -> laravel::Result<()> {
    let mode = value(
        if sale {
            "sale_invoice_numbers"
        } else {
            "purchase_invoice_numbers"
        },
        None,
    )
    .await?;
    let kind = if sale { "SI" } else { "PI" };
    let prefix = match mode.as_str() {
        "sequence" => kind.to_owned(),
        "annual" => format!("{kind}-{year}"),
        "branch_year" => {
            let branches = db::query!(
                "SELECT DISTINCT w.branch_id FROM trade_documents d
                JOIN trade_lines l ON (l.side='sale' AND d.sale_id=l.id) OR (l.side='purchase' AND d.purchase_id=l.id)
                JOIN warehouses w ON w.id=l.warehouse_id WHERE d.header_id={header}"
            )
            .select_as::<u64>()
            .await?;
            let [branch] = branches.as_slice() else {
                invalid!(data=>lang::get!("A branch-numbered invoice must use a single branch."));
            };
            format!("{kind}-B{branch}-{year}")
        }
        _ => return Err(laravel::abort(500)),
    };
    let n=db::query!("INSERT INTO invoice_series VALUES({prefix},1) ON CONFLICT(prefix) DO UPDATE SET last_number=invoice_series.last_number+1 RETURNING last_number").scalar::<i64>().await?.ok_or_else(||laravel::abort(500))?;
    let number = format!("{prefix}-{n:06}");
    db::query!("INSERT INTO invoice_numbers VALUES({header},{number})")
        .insert()
        .await?;
    Ok(())
}
