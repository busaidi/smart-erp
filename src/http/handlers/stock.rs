use crate::models::{AccessEvent, InventoryItem, InventoryMovement, User};
use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::json;

pub async fn warehouses() -> laravel::Result<Vec<(u64, String)>> {
    db::query!(
        "SELECT w.id,b.name || ' / ' || w.name FROM warehouses w JOIN branches b ON b.id=w.branch_id ORDER BY w.id"
    )
    .select_as::<(u64, String)>()
    .await
}

#[derive(db::FromRow, serde::Serialize)]
pub struct Balance {
    warehouse_id: u64,
    tag: String,
    expires: Option<Date>,
    expired: bool,
    quantity: i64,
    reserved: i64,
}

pub async fn balances(id: u64) -> laravel::Result<Vec<Balance>> {
    db::query!(
        "SELECT b.warehouse_id,b.tag,b.expires,COALESCE(b.expires < (NOW() AT TIME ZONE 'Asia/Muscat')::date,false) AS expired,b.quantity,
        COALESCE((SELECT SUM(l.quantity-l.delivered) FROM sales_order_items l JOIN sales_orders o ON l.sales_order_id=o.id
        WHERE o.status='confirmed' AND l.inventory_item_id=b.item_id AND l.warehouse_id=b.warehouse_id
        AND COALESCE(l.tag,'')=b.tag),0)::bigint AS reserved FROM stock_balances b
        WHERE b.item_id={id} ORDER BY b.warehouse_id,b.expires,b.tag"
    )
    .select_as::<Balance>()
    .await
}

pub async fn validate(item: &InventoryItem, warehouse: u64, tag: &str, quantity: i64) -> laravel::Result<()> {
    if db::query!("SELECT id FROM warehouses WHERE id={warehouse}")
        .scalar::<i64>()
        .await?
        .is_none()
    {
        invalid!(warehouse_id=>lang::get!("Select a valid warehouse."));
    }
    if (item.tracking == "plain") != tag.is_empty() || (item.tracking == "serial" && quantity != 1) {
        invalid!(tag=>lang::get!("Check the tracking code and use one unit per serial number."));
    }
    Ok(())
}

pub fn base_units(item: &InventoryItem, qty: &Decimal, pack: bool) -> laravel::Result<i64> {
    let factor = if pack { item.pack_size } else { 1 };
    let value = (qty * Decimal::from(factor))
        .normalized()
        .to_string()
        .parse::<i64>()
        .ok();
    match value {
        Some(n) if n > 0 && n <= i64::from(i32::MAX) => Ok(n),
        _ => invalid!(quantity=>lang::get!("Quantity must convert to whole base units.")),
    }
}

pub async fn available(id: u64, wh: u64, tag: &str, except: u64, allow_expired: bool) -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT b.quantity-COALESCE((SELECT SUM(l.quantity-l.delivered) FROM sales_order_items l
        JOIN sales_orders o ON o.id=l.sales_order_id WHERE o.status='confirmed' AND o.id<>{except}
        AND l.inventory_item_id=b.item_id AND l.warehouse_id=b.warehouse_id AND COALESCE(l.tag,'')=b.tag),0)::bigint
        FROM stock_balances b WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}
        AND ({allow_expired} OR expires IS NULL OR expires >= (NOW() AT TIME ZONE 'Asia/Muscat')::date)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

pub struct Movement<'a> {
    pub actor: u64,
    pub wh: u64,
    pub tag: &'a str,
    pub expires: Option<Date>,
    pub delta: i64,
    pub source: &'static str,
    pub document: Option<u64>,
    pub line: Option<u64>,
    pub note: Option<String>,
    pub cost: Option<Decimal>,
}

// Call inside the document transaction after locking the inventory item.
pub async fn apply(item: &mut InventoryItem, m: Movement<'_>) -> laravel::Result<()> {
    let id = item.id;
    let Movement {
        actor,
        wh,
        tag,
        mut expires,
        delta,
        source,
        document,
        line,
        note,
        cost,
    } = m;
    validate(item, wh, tag, delta.abs()).await?;
    let receiving = delta > 0;
    if !receiving
        && available(
            id,
            wh,
            tag,
            if source == "sale" {
                document.unwrap_or_default()
            } else {
                0
            },
            source != "sale",
        )
        .await?
            < -delta
    {
        if source == "sale" {
            invalid!(status=>lang::get!("Not enough stock to fulfill this order."));
        }
        invalid!(quantity=>lang::get!("Not enough stock for this movement."));
    }
    if item.tracking == "batch" {
        let previous = db::query!("SELECT expires FROM stock_balances WHERE item_id={id} AND tag={tag} LIMIT 1")
            .scalar::<Date>()
            .await?;
        if previous.is_some() && expires.is_some() && previous != expires {
            invalid!(expires=>lang::get!("Check the batch expiry date."));
        }
        expires = previous.or(expires);
        if expires.is_none() {
            invalid!(expires=>lang::get!("Check the batch expiry date."));
        }
    } else {
        expires = None;
    }
    if item.tracking == "serial"
        && receiving
        && db::query!("SELECT EXISTS(SELECT 1 FROM stock_balances WHERE item_id={id} AND tag={tag} AND quantity>0)")
            .scalar::<bool>()
            .await?
            == Some(true)
    {
        invalid!(tag=>lang::get!("This serial number is already in stock."));
    }
    let next = item
        .quantity
        .checked_add(delta)
        .filter(|n| *n >= 0 && *n <= i64::from(i32::MAX));
    let Some(next) = next else {
        invalid!(quantity=>lang::get!("Invalid stock balance."));
    };
    if receiving {
        db::query!("INSERT INTO stock_balances(item_id,warehouse_id,tag,expires,quantity) VALUES({id},{wh},{tag},{expires},{delta})
        ON CONFLICT(item_id,warehouse_id,tag) DO UPDATE SET quantity=stock_balances.quantity+excluded.quantity").insert().await?;
    } else {
        db::query!(
            "UPDATE stock_balances SET quantity=quantity+{delta} WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}"
        )
        .update()
        .await?;
    }
    let unit_cost = cost.unwrap_or_else(|| item.unit_cost.clone());
    if unit_cost > Decimal::from(9_999_999_999_i64) + Decimal::from(999) / Decimal::from(1000) {
        invalid!(status=>lang::get!("Invalid stock balance."));
    }
    if receiving && matches!(source, "purchase" | "sale_return") {
        let average = ((&item.unit_cost * Decimal::from(item.quantity) + &unit_cost * Decimal::from(delta))
            / Decimal::from(next))
        .round(3);
        update!(item { unit_cost: average }).await?;
    }
    update!(item { quantity: next }).await?;
    let tag = (!tag.is_empty()).then(|| tag.to_owned());
    let source = Some(source.to_owned());
    let kind = if receiving { "in" } else { "out" };
    let movement = create!(InventoryMovement {
        inventory_item_id: id,
        kind,
        quantity: delta.abs(),
        note,
        warehouse_id: wh,
        tag,
        expires,
        actor_id: Some(actor),
        source,
        document_id: document,
        line_id: line,
        unit_cost: Some(unit_cost)
    })
    .await?;
    super::posting::movement(&movement, actor).await?;
    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Warehouse {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required)]
    branch_id: u64,
}

pub async fn create_warehouse(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Warehouse>,
) -> laravel::Result<Redirect> {
    let Warehouse { name, branch_id } = form;
    db::transaction(async |_|{
        let id=db::query!("INSERT INTO warehouses(name,branch_id) SELECT {name},id FROM branches WHERE id={branch_id} ON CONFLICT DO NOTHING RETURNING id").scalar::<i64>().await?;
        let Some(id)=id else{invalid!(name=>lang::get!("Select a valid branch and a unique warehouse name."));};
        AccessEvent::record(&format!("#{}",actor.id),"warehouse.created",&format!("warehouse:{id}"),json!({"name":name,"branch":branch_id})).await
    }).await?;
    Ok(Redirect::to("/inventory"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Count {
    #[validate(required)]
    warehouse_id: u64,
    #[validate(max_length(100))]
    tag: Option<String>,
    #[validate(required, min_value(0), max_value(2147483647))]
    counted: i64,
    #[validate(required, max_length(250))]
    reason: String,
}

pub async fn count(
    Authenticated(actor): Authenticated<User>,
    item: InventoryItem,
    Valid(form): Valid<Count>,
) -> laravel::Result<Redirect> {
    let id = item.id;
    let who = actor.id;
    let Count {
        warehouse_id: wh,
        tag,
        counted,
        reason,
    } = form;
    let tag = tag.unwrap_or_default();
    db::transaction(async |_|{
        let item=super::inventory_movements::lock_item(id).await?;
        validate(&item,wh,&tag,1).await?;
        let expected=db::query!("SELECT quantity FROM stock_balances WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}").scalar::<i64>().await?.unwrap_or(0);
        if counted==expected || (item.tracking=="serial" && counted>1){invalid!(counted=>lang::get!("Check the counted quantity."));}
        db::query!("INSERT INTO stock_counts(item_id,warehouse_id,tag,expected,counted,reason,actor_id) VALUES({id},{wh},{tag},{expected},{counted},{reason},{who})").insert().await?;
        Ok(())
    }).await?;
    Ok(Redirect::to(format!("/inventory/{id}")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Approval {
    #[validate(required)]
    count_id: u64,
}
pub async fn approve(
    Authenticated(actor): Authenticated<User>,
    item: InventoryItem,
    Valid(form): Valid<Approval>,
) -> laravel::Result<Redirect> {
    let id = item.id;
    let cid = form.count_id;
    let who = actor.id;
    db::transaction(async |_|{
        let mut item=super::inventory_movements::lock_item(id).await?;
        let row=db::query!("SELECT warehouse_id,tag,expected,counted,reason FROM stock_counts WHERE id={cid} AND item_id={id} AND approved_by IS NULL FOR UPDATE").select_as::<(u64,String,i64,i64,String)>().await?.pop();
        let Some((wh,tag,expected,counted,reason))=row else{return Err(laravel::abort(404));};
        let current=db::query!("SELECT quantity FROM stock_balances WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}").scalar::<i64>().await?.unwrap_or(0);
        if expected!=current{invalid!(count_id=>lang::get!("Stock changed. Count again."));}
        super::controls::check("count",cid,who).await?;
        apply(&mut item,Movement{actor:who,wh,tag:&tag,expires:None,delta:counted-expected,source:"count",document:Some(cid),line:None,note:Some(reason),cost:None}).await?;
        db::query!("UPDATE stock_counts SET approved_by={who} WHERE id={cid}").update().await?;
        Ok(())
    }).await?;
    Ok(Redirect::to(format!("/inventory/{id}")))
}
