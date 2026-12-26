use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::{JournalEntry, Module, User};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut stats = json!({});
    laravel::abort_if(user.disabled, 403)?;
    let grants = user.permissions().await?;
    for (module, table) in [
        (Module::Pos, "pos_shifts"),
        (Module::Crm, "opportunities"),
        (Module::Assets, "fixed_assets"),
        (Module::Projects, "projects"),
        (Module::Manufacturing, "production_orders"),
        (Module::Currencies, "exchange_rates"),
        (Module::Entities, "entities"),
        (Module::Inventory, "inventory_items"),
        (Module::Accounting, "accounts"),
        (Module::Employees, "employees"),
        (Module::Sales, "sales_orders"),
        (Module::Purchases, "purchase_orders"),
    ] {
        if grants.contains(&format!("{}.view", module.key())) {
            stats[table] = json!(db::table(table).count().await?);
        }
    }
    if grants.contains("reports.view") {
        stats["entries"] = json!(
            JournalEntry::query()
                .filter(JournalEntry::status.eq("posted"))
                .count()
                .await?
        );
    }

    Ok(inertia::render("Dashboard", props! { user, stats }))
}
