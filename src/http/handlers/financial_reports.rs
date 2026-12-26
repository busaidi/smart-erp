use crate::models::Account;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;
use std::collections::HashMap;

#[derive(db::FromRow, Serialize)]
struct LedgerRow {
    journal_entry_id: u64,
    account_id: u64,
    entry_date: Date,
    description: String,
    memo: Option<String>,
    reference: Option<String>,
    cost_center: Option<String>,
    debit: Decimal,
    credit: Decimal,
    balance: Decimal,
}

#[derive(db::FromRow)]
pub(super) struct AccountTotals {
    pub account_id: u64,
    pub opening: Decimal,
    pub debit: Decimal,
    pub credit: Decimal,
}

pub(super) async fn posted(
    from: Option<Date>,
    to: Option<Date>,
    center: Option<&str>,
) -> laravel::Result<Vec<AccountTotals>> {
    db::query!(
        "SELECT l.account_id,
        SUM(CASE WHEN j.entry_date < {from} THEN l.debit - l.credit ELSE 0 END) AS opening,
        SUM(CASE WHEN j.entry_date < {from} THEN 0 ELSE l.debit END) AS debit,
        SUM(CASE WHEN j.entry_date < {from} THEN 0 ELSE l.credit END) AS credit
        FROM journal_entry_lines l JOIN journal_entries j ON j.id = l.journal_entry_id
        WHERE j.status = 'posted' AND j.entry_date <= COALESCE({to}, j.entry_date)
        AND (CAST({center} AS TEXT) IS NULL OR j.cost_center = {center})
        GROUP BY l.account_id"
    )
    .select_as::<AccountTotals>()
    .await
}

#[laravel::query]
pub struct Period {
    from: Option<Date>,
    to: Option<Date>,
    cost_center: Option<String>,
    account: Option<u64>,
    page: Option<u32>,
}

#[derive(Default, Serialize)]
struct Activity {
    opening: Decimal,
    debit: Decimal,
    credit: Decimal,
    closing: Decimal,
    amount: Decimal,
    ledger: Vec<LedgerRow>,
}
#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    account: Account,
    #[serde(flatten)]
    activity: Activity,
}

#[derive(Default, Serialize)]
struct Totals {
    debit: Decimal,
    credit: Decimal,
    closing_debit: Decimal,
    closing_credit: Decimal,
    assets: Decimal,
    liabilities: Decimal,
    equity: Decimal,
    prior_result: Decimal,
    revenue: Decimal,
    expenses: Decimal,
    profit: Decimal,
    total_equity: Decimal,
    liabilities_and_equity: Decimal,
}

pub async fn index(Query(period): Query<Period>) -> laravel::Result<Page> {
    let Period {
        from,
        to,
        cost_center,
        account,
        page,
    } = period;
    let page = page.unwrap_or(1).max(1);
    let offset = i64::from(page - 1) * 100;
    let center = cost_center.as_deref().filter(|s| !s.is_empty());
    let account = account.filter(|id| *id != 0);
    if matches!((from,to),(Some(a),Some(b)) if a>b) {
        laravel::validation::invalid!(to=>laravel::lang::get!("End date must not precede start date."));
    }
    let accounts = Account::query()
        .filter(Account::is_group.eq(false))
        .order_by(Account::code.asc())
        .get()
        .await?;
    let mut activity = HashMap::<u64, Activity>::new();
    for totals in posted(from, to, center).await? {
        activity.insert(
            totals.account_id,
            Activity {
                closing: &totals.opening + &totals.debit - &totals.credit,
                opening: totals.opening,
                debit: totals.debit,
                credit: totals.credit,
                ..Default::default()
            },
        );
    }
    // Calculate running balances before pagination, including all earlier pages.
    let ledger = db::query!(
        "SELECT l.account_id, l.journal_entry_id, j.entry_date,
        j.description, l.description AS memo, j.reference, j.cost_center, l.debit, l.credit,
        SUM(l.debit - l.credit) OVER (PARTITION BY l.account_id ORDER BY j.entry_date, j.id, l.id) AS balance
        FROM journal_entry_lines l JOIN journal_entries j ON j.id = l.journal_entry_id
        WHERE j.status = 'posted' AND j.entry_date >= COALESCE({from}, j.entry_date)
        AND j.entry_date <= COALESCE({to}, j.entry_date)
        AND (CAST({center} AS TEXT) IS NULL OR j.cost_center = {center})
        AND l.account_id = COALESCE({account}, l.account_id)
        ORDER BY l.account_id, j.entry_date, j.id, l.id LIMIT 101 OFFSET {offset}"
    )
    .select_as::<LedgerRow>()
    .await?;
    let has_more = ledger.len() > 100;
    for mut line in ledger.into_iter().take(100) {
        if let Some(row) = activity.get_mut(&line.account_id) {
            line.balance += &row.opening;
            row.ledger.push(line);
        }
    }
    let mut totals = Totals::default();
    let mut rows = Vec::new();
    for account in accounts {
        let Some(mut a) = activity.remove(&account.id) else {
            continue;
        };
        totals.debit += &a.debit;
        totals.credit += &a.credit;
        if a.closing < Decimal::from(0) {
            totals.closing_credit -= &a.closing;
        } else {
            totals.closing_debit += &a.closing;
        }
        a.amount = match account.kind.as_str() {
            "asset" => {
                totals.assets += &a.closing;
                a.closing.clone()
            }
            "liability" => {
                totals.liabilities -= &a.closing;
                -a.closing.clone()
            }
            "equity" => {
                totals.equity -= &a.closing;
                -a.closing.clone()
            }
            "revenue" => {
                totals.prior_result -= &a.opening;
                totals.revenue += &a.credit - &a.debit;
                &a.credit - &a.debit
            }
            _ => {
                totals.prior_result -= &a.opening;
                totals.expenses += &a.debit - &a.credit;
                &a.debit - &a.credit
            }
        };
        rows.push(Row { account, activity: a });
    }
    totals.profit = &totals.revenue - &totals.expenses;
    totals.total_equity = &totals.equity + &totals.prior_result + &totals.profit;
    totals.liabilities_and_equity = &totals.liabilities + &totals.total_equity;
    Ok(inertia::render(
        "Apps/Reports/Financial",
        props! {rows,totals,from,to,cost_center,account,page,has_more},
    ))
}
