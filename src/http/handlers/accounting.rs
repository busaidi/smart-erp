use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use serde::Serialize;

use crate::models::{Account, JournalEntry};
use laravel::db::{self, col};
use laravel::prelude::*;

#[laravel::query]
pub struct JournalPage {
    page: Option<u32>,
}

#[derive(Serialize)]
struct EntrySummary {
    #[serde(flatten)]
    entry: JournalEntry,
    total: Decimal,
}

#[derive(Serialize)]
struct AccountBalance {
    #[serde(flatten)]
    account: Account,
    balance: Decimal,
}

#[derive(Serialize)]
struct AccountingSummary {
    total_debit: Decimal,
    total_credit: Decimal,
    balance: Decimal,
    accounts: usize,
    entries: usize,
}

pub async fn index(Query(params): Query<JournalPage>) -> laravel::Result<Page> {
    let count = JournalEntry::query().count().await? as usize;
    let pages = count.div_ceil(50).max(1);
    let page = (params.page.unwrap_or(1) as usize).clamp(1, pages);
    let accounts = Account::query().order_by(Account::code.asc()).get().await?;
    let entries = JournalEntry::query()
        .order_by(JournalEntry::entry_date.desc())
        .order_by(JournalEntry::id.desc())
        .limit(50)
        .offset(((page - 1) * 50) as _)
        .get()
        .await?;

    let mut balances: HashMap<u64, Decimal> = HashMap::new();
    let mut total_debit = Decimal::from(0);
    let mut total_credit = Decimal::from(0);

    let mut amounts = HashMap::<u64, Decimal>::new();
    if !entries.is_empty() {
        let ids: Vec<_> = entries.iter().map(|entry| entry.id).collect();
        amounts.extend(
            db::table("journal_entry_lines")
                .filter(col("journal_entry_id").is_in(&ids))
                .select(("journal_entry_id", col("debit").sum().alias("total")))
                .group_by(["journal_entry_id"])
                .get::<(u64, Decimal)>()
                .await?,
        );
    }
    for row in super::financial_reports::posted(None, None, None).await? {
        balances.insert(row.account_id, &row.debit - &row.credit);
        total_debit += row.debit;
        total_credit += row.credit;
    }
    let entries: Vec<_> = entries
        .into_iter()
        .map(|entry| EntrySummary {
            total: amounts.remove(&entry.id).unwrap_or_default(),
            entry,
        })
        .collect();

    let mut rollups: HashMap<u64, Decimal> = HashMap::new();
    let parents: HashMap<u64, Option<u64>> = accounts.iter().map(|account| (account.id, account.parent_id)).collect();

    for (account_id, balance) in &balances {
        let mut parent_id = parents.get(account_id).copied().flatten();

        while let Some(id) = parent_id {
            *rollups.entry(id).or_default() += balance;
            parent_id = parents.get(&id).copied().flatten();
        }
    }

    let accounts: Vec<AccountBalance> = accounts
        .into_iter()
        .map(|account| {
            let direct = balances.remove(&account.id).unwrap_or_default();
            let balance = if account.is_group {
                direct + rollups.remove(&account.id).unwrap_or_default()
            } else {
                direct
            };

            AccountBalance { account, balance }
        })
        .collect();

    let summary = AccountingSummary {
        balance: &total_debit - &total_credit,
        total_debit,
        total_credit,
        accounts: accounts.len(),
        entries: count,
    };

    Ok(inertia::render(
        "Apps/Accounting/Index",
        props! { accounts, entries, summary, page, pages },
    ))
}
