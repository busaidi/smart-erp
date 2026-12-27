use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Account, JournalEntryLine};

#[laravel::input(fills = Account)]
#[validate(authenticated)]
pub struct StoreAccount {
    #[validate(required, max_length(20), unique(Account::code))]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(255))]
    name_en: Option<String>,
    #[validate(required, one_of(["asset", "liability", "equity", "revenue", "expense"]), label = "account type")]
    kind: String,
    #[validate(exists(Account::id), label = "parent account")]
    parent_id: Option<u64>,
    #[serde(default)]
    is_group: bool,
}

#[laravel::input(fills = Account)]
#[validate(authenticated)]
pub struct UpdateAccount {
    #[validate(required, max_length(20), unique(Account::code, ignore = route("account")))]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(255))]
    name_en: Option<String>,
    #[validate(required, one_of(["asset", "liability", "equity", "revenue", "expense"]), label = "account type")]
    kind: String,
    #[validate(exists(Account::id), label = "parent account")]
    parent_id: Option<u64>,
    #[serde(default)]
    is_group: bool,
}

pub async fn create() -> laravel::Result<Page> {
    let accounts = Account::query().order_by(Account::code.asc()).get().await?;

    Ok(inertia::render(
        "Apps/Accounting/AccountForm",
        props! { account => None::<Account>, accounts },
    ))
}

pub async fn store(Valid(form): Valid<StoreAccount>) -> laravel::Result<Redirect> {
    ensure_parent(form.parent_id, None).await?;

    create!(Account { ..form }).await?;

    Ok(Redirect::to("/accounting").with("status", lang::get!("Account created successfully.")))
}

pub async fn edit(account: Account) -> laravel::Result<Page> {
    let accounts = Account::query()
        .filter(Account::id.ne(account.id))
        .order_by(Account::code.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Apps/Accounting/AccountForm",
        props! { account, accounts },
    ))
}

pub async fn update(mut account: Account, Valid(form): Valid<UpdateAccount>) -> laravel::Result<Redirect> {
    ensure_parent(form.parent_id, Some(&account)).await?;

    let has_children = Account::query()
        .filter(Account::parent_id.eq(account.id))
        .exists()
        .await?;

    if !form.is_group && has_children {
        invalid!(is_group => lang::get!("An account with sub-accounts must remain a group account."));
    }

    let used = has_lines(account.id).await?;
    if (form.is_group || form.kind != account.kind) && mapped(account.id).await? {
        invalid!(kind=>lang::get!("Reassign this default account first."));
    }
    if form.is_group && !account.is_group && used {
        invalid!(is_group => lang::get!("An account with journal entries cannot be turned into a group account."));
    }
    if used && form.kind != account.kind {
        invalid!(kind => lang::get!("Cannot reclassify an account used in journal entries."));
    }

    update!(account { ..form }).await?;

    Ok(Redirect::to("/accounting").with("status", lang::get!("Account updated successfully.")))
}

pub async fn destroy(account: Account) -> laravel::Result<Redirect> {
    if Account::query()
        .filter(Account::parent_id.eq(account.id))
        .exists()
        .await?
    {
        invalid!(account => lang::get!("Cannot delete an account that has sub-accounts."));
    }

    if mapped(account.id).await? {
        invalid!(account=>lang::get!("Reassign this default account first."));
    }
    if has_lines(account.id).await? {
        invalid!(account => lang::get!("Cannot delete an account used in journal entries."));
    }
    account.delete().await?;

    Ok(Redirect::to("/accounting").with("status", lang::get!("Account deleted successfully.")))
}

async fn mapped(id: u64) -> laravel::Result<bool> {
    Ok(
        laravel::db::query!("SELECT EXISTS(SELECT 1 FROM posting_accounts WHERE account_id={id} UNION ALL SELECT 1 FROM vat_distributions WHERE account_id={id} UNION ALL SELECT 1 FROM vat_allocations WHERE account_id={id})")
            .scalar::<bool>()
            .await?
            == Some(true),
    )
}

async fn has_lines(id: u64) -> laravel::Result<bool> {
    JournalEntryLine::query()
        .filter(JournalEntryLine::account_id.eq(id))
        .exists()
        .await
}

async fn ensure_parent(parent_id: Option<u64>, account: Option<&Account>) -> laravel::Result<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };

    let accounts = Account::query().get().await?;
    let Some(parent) = accounts.iter().find(|candidate| candidate.id == parent_id) else {
        return Ok(());
    };

    if !parent.is_group {
        invalid!(parent_id => lang::get!("The parent account must be a group account."));
    }

    if let Some(account) = account {
        if parent_id == account.id {
            invalid!(parent_id => lang::get!("An account cannot be its own parent."));
        }

        let parents: HashMap<u64, Option<u64>> = accounts
            .iter()
            .map(|candidate| (candidate.id, candidate.parent_id))
            .collect();
        let mut cursor = Some(parent_id);

        while let Some(id) = cursor {
            if id == account.id {
                invalid!(parent_id => lang::get!("The selected parent account would create a cycle."));
            }
            cursor = parents.get(&id).copied().flatten();
        }
    }

    Ok(())
}
