use laravel::auth::Authenticated;
use laravel::lang;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use super::stock::{self, Movement};
use crate::models::{InventoryItem, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMovement {
    #[validate(required, one_of(["in", "out","transfer"]), label = "movement type")]
    kind: String,
    #[validate(required, min_value(0.000001), decimal(0, 6))]
    quantity: Decimal,
    warehouse_id: Option<u64>,
    destination: Option<u64>,
    #[validate(max_length(100))]
    tag: Option<String>,
    expires: Option<Date>,
    #[serde(default)]
    pack: bool,
    #[validate(max_length(255))]
    note: Option<String>,
}

pub(super) async fn lock_item(id: u64) -> laravel::Result<InventoryItem> {
    InventoryItem::query()
        .filter(InventoryItem::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    item: InventoryItem,
    Valid(form): Valid<StoreMovement>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let mut item = lock_item(item.id).await?;
        let qty = stock::base_units(&item, &form.quantity, form.pack)?;
        let wh = form.warehouse_id.unwrap_or(1);
        let tag = form.tag.as_deref().unwrap_or("").trim();
        let transfer = form.kind == "transfer";
        let delta = if form.kind == "in" { qty } else { -qty };
        let source = if transfer { "transfer" } else { "manual" };
        let document = laravel::db::query!("SELECT nextval('stock_document_seq')")
            .scalar::<u64>()
            .await?;
        let movement = |wh, delta| Movement {
            wh,
            delta,
            tag,
            source,
            document,
            actor: actor.id,
            expires: form.expires,
            line: None,
            note: form.note.clone(),
            cost: None,
        };
        stock::apply(&mut item, movement(wh, delta)).await?;
        if transfer {
            let Some(dest) = form.destination.filter(|d| *d != wh) else {
                invalid!(destination=>lang::get!("Select a different destination."));
            };
            stock::apply(&mut item, movement(dest, qty)).await?;
        }
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/inventory/{}", item.id))
        .with("status", lang::get!("Stock movement recorded successfully.")))
}
