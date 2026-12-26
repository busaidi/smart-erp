use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::{Value, json};

pub mod assets;
pub mod crm;
pub mod currencies;
pub mod manufacturing;
pub mod pos;
pub mod projects;

async fn page(module: &str, rows: Vec<String>) -> laravel::Result<Page> {
    let rows = rows
        .iter()
        .map(|r| serde_json::from_str(r))
        .collect::<Result<Vec<Value>, _>>()
        .map_err(|_| laravel::abort(500))?;
    let today = super::posting::today().await?;
    Ok(inertia::render("Apps/Operations/Index", props! {module,rows,today}))
}

async fn audit(actor: u64, module: &str, action: &str, id: Option<u64>) -> laravel::Result<()> {
    let Some(id) = id else {
        invalid!(status=>lang::get!("Duplicate record or invalid state. Refresh and check the entry."));
    };
    AccessEvent::record(
        &format!("#{actor}"),
        &format!("{module}.{action}"),
        &format!("{module}:{id}"),
        json!({}),
    )
    .await
}

fn saved(path: &'static str) -> laravel::Result<Redirect> {
    Ok(Redirect::to(path).with("status", lang::get!("Record saved.")))
}
