use crate::models::{AccessEvent, Account, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::json;

pub(super) const PURPOSES: &[(&str, &str)] = &[
    ("receivable", "asset"),
    ("payable", "liability"),
    ("inventory", "asset"),
    ("sales", "revenue"),
    ("cost", "expense"),
    ("cash", "asset"),
    ("bank", "asset"),
    ("input_tax", "asset"),
    ("output_tax", "liability"),
    ("vat_settlement", "liability"),
    ("received_unbilled", "liability"),
    ("deferred", "liability"),
    ("unbilled", "asset"),
    ("variance", "expense"),
    ("expense", "expense"),
    ("freight", "liability"),
    ("adjustment", "expense"),
    ("wages", "expense"),
    ("wages_due", "liability"),
    ("staff_advances", "asset"),
    ("withholding", "liability"),
];

pub(super) async fn order_number(
    prefix: &str,
    date: Date,
    input: &str,
    previous: Option<&str>,
    data: Option<&str>,
) -> laravel::Result<String> {
    let mode = super::policies::value(
        if prefix == "SO" {
            "sale_numbers"
        } else {
            "purchase_numbers"
        },
        None,
    )
    .await?;
    if let Some(old) = previous {
        if input == "AUTO" || mode != "optional" && old != input {
            invalid!(order_number=>lang::get!("Keep the assigned order number."));
        }
        return Ok(input.to_owned());
    }
    if input != "AUTO" {
        if mode != "optional" {
            invalid!(order_number=>lang::get!("Use AUTO for this order."));
        }
        return Ok(input.to_owned());
    }
    let series = match mode.as_str() {
        "annual" => format!("{prefix}-{}", date.year()),
        "branch_year" => {
            let branch = super::order_lines::numbering_branch(data).await?;
            format!("{prefix}-B{branch}-{}", date.year())
        }
        _ => prefix.to_owned(),
    };
    loop {
        let n = db::query!(
            "INSERT INTO document_numbers VALUES({series},1) ON CONFLICT(prefix) DO UPDATE SET last_number=document_numbers.last_number+1 RETURNING last_number"
        )
        .scalar::<i64>()
        .await?
        .ok_or_else(|| std::io::Error::other("Missing document counter"))?;
        let number = format!("{series}-{n:04}");
        let used = match prefix {
            "SO" => {
                db::query!("SELECT id FROM sales_orders WHERE order_number={number}")
                    .scalar::<i64>()
                    .await?
            }
            "PO" => {
                db::query!("SELECT id FROM purchase_orders WHERE order_number={number}")
                    .scalar::<i64>()
                    .await?
            }
            _ => return Err(laravel::abort(400)),
        };
        if used.is_none() {
            return Ok(number);
        }
    }
}

#[derive(db::FromRow, serde::Serialize)]
struct Company {
    name: String,
    currency: String,
    country: String,
    tax_number: Option<String>,
    tax_rate: Option<Decimal>,
}

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    let explicit = super::policies::value("period_mode", None).await? == "explicit";
    let start = fiscal_start().await?;
    let periods = db::query!(
        "SELECT fiscal_year,fiscal_month,closed,reason FROM fiscal_periods ORDER BY fiscal_year DESC,fiscal_month"
    )
    .select_as::<(i32, i32, bool, String)>()
    .await?;
    if !actor.is_admin() {
        return Ok(inertia::render("Settings", props! {periods,explicit,start}));
    }
    let opening = super::opening::summary().await?;
    let company = db::query!("SELECT name,currency,country,tax_number,tax_rate FROM company_settings WHERE id=1")
        .select_as::<Company>()
        .await?
        .remove(0);
    let branches = db::query!("SELECT name FROM branches ORDER BY id")
        .select_as::<String>()
        .await?;
    let mappings = db::query!("SELECT purpose,account_id FROM posting_accounts")
        .select_as::<(String, u64)>()
        .await?;
    let accounts = Account::query()
        .filter(Account::is_group.eq(false))
        .order_by(Account::code.asc())
        .get()
        .await?;
    Ok(inertia::render(
        "Settings",
        props! {opening,company,branches,periods,explicit,start,mappings,accounts,purposes=>PURPOSES},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Profile {
    #[validate(required, max_length(150))]
    name: String,
    #[validate(max_length(50))]
    tax_number: Option<String>,
    #[validate(decimal(0, 3), min_value(0), max_value(100))]
    tax_rate: Option<Decimal>,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Profile>,
) -> laravel::Result<Redirect> {
    let Profile {
        name,
        tax_number,
        tax_rate,
    } = form;
    db::transaction(async |_| {
        let before =
            db::query!("SELECT name,currency,country,tax_number,tax_rate FROM company_settings WHERE id=1 FOR UPDATE")
                .select_as::<Company>()
                .await?;
        if tax_rate.is_some() && super::taxes::mode().await?.0 {
            invalid!(tax_rate=>lang::get!("Line taxes are enabled. Leave the flat rate empty."));
        }
        db::query!("UPDATE company_settings SET name={name},tax_number={tax_number},tax_rate={tax_rate} WHERE id=1")
            .update()
            .await?;
        AccessEvent::record(
            &format!("#{}", actor.id),
            "company.updated",
            "company",
            json!({"before":before,"after":{"name":name,"tax_number":tax_number,"tax_rate":tax_rate}}),
        )
        .await
    })
    .await?;
    Ok(Redirect::to("/admin/settings"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Branch {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn branch(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Branch>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim();
    db::transaction(async |_| {
        if name.is_empty()
            || db::query!("INSERT INTO branches(name) VALUES ({name}) ON CONFLICT DO NOTHING RETURNING id")
                .scalar::<i64>()
                .await?
                .is_none()
        {
            invalid!(name=>lang::get!("Enter a unique branch name."));
        }
        AccessEvent::record(&format!("#{}", actor.id), "branch.created", name, json!({"name":name})).await
    })
    .await?;
    Ok(Redirect::to("/admin/settings"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Period {
    #[validate(required, min_value(1900), max_value(9999))]
    year: i32,
    #[validate(required, min_value(0), max_value(12))]
    month: i32,
    #[validate(required,one_of(["close","reopen"]))]
    action: String,
    #[validate(required, max_length(250))]
    reason: String,
}

pub async fn period(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Period>,
) -> laravel::Result<Redirect> {
    let Period {
        year,
        month,
        action,
        reason,
    } = form;
    change_period(year, month, action == "close", reason, Some(actor.id)).await?;
    Ok(Redirect::to("/admin/settings"))
}

// Only the first Muscat day is eligible. Never undo a deliberate reopening.
pub async fn scheduled_close(today: Date) -> laravel::Result<()> {
    if today.day() != 1 {
        return Ok(());
    }
    let month = i32::from(today.month());
    change_period(
        i32::from(today.year()) - i32::from(month == 1),
        if month == 1 { 12 } else { month - 1 },
        true,
        "Scheduled month close".into(),
        None,
    )
    .await
}

async fn change_period(year: i32, month: i32, closed: bool, reason: String, actor: Option<u64>) -> laravel::Result<()> {
    db::transaction(async |_| {
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE").scalar::<i64>().await?;
        let first=fiscal_start().await?;
        let fiscal=year-i32::from(month!=0 && month<first);
        let default_closed=month!=0 && super::policies::value("period_mode",None).await?=="explicit";
        let old=db::query!("SELECT closed FROM fiscal_periods WHERE fiscal_year={year} AND fiscal_month={month}").scalar::<bool>().await?.unwrap_or(default_closed);
        let target=format!("{year}-{month:02}");
        if actor.is_none() && (old || super::policies::value("month_close", None).await?!="scheduled"
            || db::query!("SELECT EXISTS(SELECT 1 FROM access_events WHERE action='period.changed' AND target={target} AND details::jsonb->>'after'='true')").scalar::<bool>().await?==Some(true)){
            return Ok(())
        }
        if old==closed || reason.trim().is_empty() {
            invalid!(reason=>lang::get!("Select a different period state and enter a reason."));
        }
        if closed && db::query!("SELECT EXISTS(SELECT 1 FROM journal_entries j JOIN journal_sources s ON j.id=s.journal_id WHERE j.status='draft' AND j.entry_date < CASE WHEN {month}=0 THEN make_date({year}+1,{first},1) ELSE make_date({year},nullif({month},0),1)+interval '1 month' END)").scalar::<bool>().await?==Some(true){
            invalid!(reason=>lang::get!("Post pending source journals first."));
        }
        if closed && db::query!("SELECT EXISTS(SELECT 1 FROM company_settings WHERE posting_from IS NOT NULL) AND EXISTS(SELECT 1 FROM ledger_checks WHERE account_id IS NULL OR expected<>actual)").scalar::<bool>().await?==Some(true){
            invalid!(reason=>lang::get!("Reconcile inventory and party balances before closing."));
        }
        if !closed && month!=0 && db::query!("SELECT closed FROM fiscal_periods WHERE fiscal_year={fiscal} AND fiscal_month=0").scalar::<bool>().await?.unwrap_or(false){
            invalid!(year=>lang::get!("Reopen the fiscal year first."));
        }
        db::query!("INSERT INTO fiscal_periods VALUES ({year},{month},{closed},{reason}) ON CONFLICT(fiscal_year,fiscal_month) DO UPDATE SET closed=excluded.closed,reason=excluded.reason").insert().await?;
        AccessEvent::record(&actor.map_or_else(||"scheduler".into(),|id|format!("#{id}")),"period.changed",&target,json!({"before":old,"after":closed,"reason":reason})).await
    }).await
}

async fn fiscal_start() -> laravel::Result<i32> {
    super::policies::value("fiscal_start", None)
        .await?
        .parse()
        .map_err(|_| laravel::abort(500))
}

pub async fn ensure_open(date: Date) -> laravel::Result<()> {
    // Share the same lock as closing, including when no period row exists yet.
    if db::query!("SELECT coalesce(posting_from>{date},false) FROM company_settings WHERE id=1 FOR SHARE")
        .scalar::<bool>()
        .await?
        == Some(true)
    {
        invalid!(status=>lang::get!("The fiscal period is closed."));
    }
    let year = i32::from(date.year());
    let month = i32::from(date.month());
    let fiscal = year - i32::from(month < fiscal_start().await?);
    let explicit = super::policies::value("period_mode", None).await? == "explicit";
    if db::query!(
        "SELECT EXISTS(SELECT 1 FROM fiscal_periods WHERE fiscal_year={fiscal} AND fiscal_month=0 AND closed)
        OR coalesce((SELECT closed FROM fiscal_periods WHERE fiscal_year={year} AND fiscal_month={month}),{explicit})"
    )
    .scalar::<bool>()
    .await?
        == Some(true)
    {
        invalid!(status=>lang::get!("The fiscal period is closed."));
    }
    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Mapping {
    #[validate(required)]
    purpose: String,
    #[validate(required, exists(Account::id))]
    account_id: u64,
}

pub async fn mapping(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Mapping>,
) -> laravel::Result<Redirect> {
    let Mapping { purpose, account_id } = form;
    db::transaction(async |_| {
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE").scalar::<i64>().await?;
        let account=Account::query().filter(Account::id.eq(account_id)).shared_lock().first_or_fail().await?;
        let additional=matches!(purpose.as_str(),"additional_bank"|"additional_cash");
        let purpose=if additional{format!("{}:{account_id}",purpose.trim_start_matches("additional_"))}else{purpose};
        if account.is_group || (additional && account.kind!="asset") || (!additional && !PURPOSES.contains(&(purpose.as_str(),account.kind.as_str()))){
            invalid!(account_id=>lang::get!("Choose a posting account of the required type."));
        }
        if db::query!("SELECT EXISTS(SELECT 1 FROM posting_accounts WHERE account_id={account_id} AND purpose<>{purpose})
            OR EXISTS(SELECT 1 FROM vat_distributions d JOIN tax_codes t ON t.id=d.tax_id WHERE d.account_id={account_id} AND {purpose}<>CASE WHEN t.side='sale' THEN 'output_tax' ELSE 'input_tax' END)
            OR EXISTS(SELECT 1 FROM vat_ledger_accounts WHERE account_id={account_id} AND purpose<>{purpose}) OR EXISTS(SELECT 1 FROM treasury_vouchers WHERE fund={purpose} OR destination={purpose})").scalar::<bool>().await?==Some(true){
            invalid!(account_id=>lang::get!("Choose a posting account of the required type."));
        }
        let before=db::query!("SELECT account_id FROM posting_accounts WHERE purpose={purpose}").scalar::<i64>().await?;
        if before.is_some_and(|old|old!=account_id as i64) && db::query!("SELECT posting_from IS NOT NULL FROM company_settings WHERE id=1").scalar::<bool>().await?==Some(true){
            invalid!(account_id=>lang::get!("Reconcile balances before replacing a live account mapping."));
        }
        db::query!("INSERT INTO posting_accounts VALUES ({purpose},{account_id}) ON CONFLICT(purpose) DO UPDATE SET account_id=excluded.account_id").insert().await?;
        AccessEvent::record(&format!("#{}",actor.id),"mapping.updated",&purpose,json!({"before":before,"after":account_id})).await
    }).await?;
    Ok(Redirect::to("/admin/settings"))
}
