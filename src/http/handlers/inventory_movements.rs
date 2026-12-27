use laravel::auth::Authenticated;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};

use super::stock::{self, Movement};
use crate::models::{InventoryItem, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMovement {
    #[validate(required, one_of(["in", "out","transfer","receive_transfer"]), label = "movement type")]
    kind: String,
    #[validate(required, min_value(0.000001), decimal(0, 6))]
    quantity: Decimal,
    warehouse_id: Option<u64>,
    destination: Option<u64>,
    transfer_id: Option<u64>,
    expected: Option<i64>,
    #[validate(max_length(36))]
    request_key: Option<String>,
    #[validate(one_of(["direct","staged"]))]
    method: Option<String>,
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
        let id=item.id;
        if form.kind=="receive_transfer" {
            let transfer=form.transfer_id.unwrap_or_default();
            let expected=form.expected.unwrap_or(-1);
            let row=db::query!("UPDATE stock_transfers SET received=received+{qty} WHERE id={transfer}
                AND item_id={id} AND received={expected} AND quantity-received>={qty}
                RETURNING destination,tag").select_as::<(u64,String)>().await?.pop();
            let Some((wh,tag))=row else{
                invalid!(quantity=>lang::get!("Refresh the item and check the remaining transfer quantity."));
            };
            return stock::record(&mut item,Movement{
                actor: actor.id, wh, tag:&tag, expires:None, delta:qty, source:"transfer", document:Some(transfer),
                line:None, note:form.note, cost:None
            },true).await;
        }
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
        if transfer {
            let Some(dest) = form.destination.filter(|d| *d != wh) else {
                invalid!(destination=>lang::get!("Select a different destination."));
            };
            stock::validate(&item,dest,tag,qty).await?;
            let method=super::policies::value("stock_transfer",None).await?;
            if form.method.as_ref().is_some_and(|seen| seen!=&method){
                invalid!(quantity=>lang::get!("Refresh the item and check the remaining transfer quantity."));
            }
            if method=="staged"{
                let key=form.request_key.as_deref().unwrap_or_default();
                if key.len()!=36 || !key.chars().enumerate().all(|(i,c)| if matches!(i,8|13|18|23) {c=='-'}else{c.is_ascii_hexdigit()})
                    || db::query!("INSERT INTO stock_transfers(id,request_key,item_id,tag,origin,destination,quantity)
                        VALUES({document}, {key}::text::uuid,{id},{tag},{wh},{dest},{qty}) ON CONFLICT DO NOTHING RETURNING id")
                        .scalar::<u64>().await?.is_none(){
                    invalid!(quantity=>lang::get!("Refresh the item and check the remaining transfer quantity."));
                }
                return stock::record(&mut item,movement(wh,delta),true).await;
            }
            stock::apply(&mut item, movement(wh, delta)).await?;
            stock::apply(&mut item, movement(dest, qty)).await?;
        }else{
            stock::apply(&mut item, movement(wh, delta)).await?;
        }
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/inventory/{}", item.id))
        .with("status", lang::get!("Stock movement recorded successfully.")))
}
