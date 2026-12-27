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
    available: i64,
}

pub async fn balances(id: u64) -> laravel::Result<Vec<Balance>> {
    db::query!(
        "SELECT b.warehouse_id,b.tag,b.expires,COALESCE(b.expires < (NOW() AT TIME ZONE 'Asia/Muscat')::date,false) AS expired,b.quantity,
        b.reserved,b.available FROM stock_availability b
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
        JOIN sales_orders o ON o.id=l.sales_order_id WHERE o.status='confirmed' AND l.reservation='confirmation' AND (l.reserved_until IS NULL OR l.reserved_until>statement_timestamp()) AND o.id<>{except}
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
pub async fn apply(item: &mut InventoryItem, m: Movement<'_>) -> laravel::Result<u64> {
    save_movement(item, m, false).await
}

// A staged transfer moves quantities between locations and custody, never out of company stock.
pub(super) async fn record(item: &mut InventoryItem, m: Movement<'_>, in_transit: bool) -> laravel::Result<()> {
    save_movement(item, m, in_transit).await.map(|_| ())
}

async fn save_movement(item: &mut InventoryItem, m: Movement<'_>, in_transit: bool) -> laravel::Result<u64> {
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
        && db::query!("SELECT EXISTS(SELECT 1 FROM stock_balances WHERE item_id={id} AND tag={tag} AND quantity>0 UNION ALL SELECT 1 FROM stock_transfers WHERE item_id={id} AND tag={tag} AND received<quantity)")
            .scalar::<bool>()
            .await?
            == Some(true)
    {
        invalid!(tag=>lang::get!("This serial number is already in stock."));
    }
    let next = item
        .quantity
        .checked_add(if in_transit { 0 } else { delta })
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
    // Store exact freight independently of the six-decimal per-unit movement cost.
    let movement_id = movement.id;
    if movement.source.as_deref() == Some("purchase") {
        db::query!(
            "UPDATE inventory_movements m SET freight=freight_part(l.expenses,l.delivered,m.quantity,l.quantity)
            FROM purchase_order_items l WHERE m.id={movement_id} AND l.id=m.line_id"
        )
        .update()
        .await?;
    } else if movement.source.as_deref() == Some("purchase_return") {
        db::query!(
            "UPDATE inventory_movements m SET freight=-freight_part(original.freight,
            (SELECT coalesce(sum(p.quantity),0) FROM trade_documents p WHERE p.movement_id=original.id AND p.id<d.id),
            d.quantity,original.quantity)
            FROM trade_documents d JOIN inventory_movements original ON d.movement_id=original.id
            WHERE m.id={movement_id} AND d.id=m.document_id"
        )
        .update()
        .await?;
    }
    super::posting::movement(&movement, actor).await?;
    Ok(movement_id)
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
    db::transaction(async |_| {
        let item = super::inventory_movements::lock_item(id).await?;
        validate(&item, wh, &tag, 1).await?;
        let expected =
            db::query!("SELECT quantity FROM stock_balances WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
        if counted == expected {
            // A later movement invalidates a count even if the original balance was restored.
            let stale=db::query!("UPDATE stock_counts c SET replaced=true WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}
                AND approved_by IS NULL AND NOT replaced AND (expected<>{expected} OR EXISTS(
                    SELECT 1 FROM inventory_movements m WHERE m.inventory_item_id=c.item_id AND m.warehouse_id=c.warehouse_id
                    AND coalesce(m.tag,'')=c.tag AND m.id>c.last_movement)) RETURNING id")
                .select_as::<u64>().await?;
            if stale.is_empty(){invalid!(counted=>lang::get!("Check the counted quantity."));}
            return AccessEvent::record(&format!("#{who}"),"inventory.recount",&format!("inventory:{id}"),
                json!({"replaced":stale,"counted":counted,"reason":reason})).await;
        }
        if item.tracking == "serial" && counted > 1 {
            invalid!(counted=>lang::get!("Check the counted quantity."));
        }
        db::query!(
            "UPDATE stock_counts SET replaced=true WHERE item_id={id} AND warehouse_id={wh}
            AND tag={tag} AND approved_by IS NULL AND NOT replaced"
        )
        .update()
        .await?;
        db::query!(
            "INSERT INTO stock_counts(item_id,warehouse_id,tag,expected,counted,reason,actor_id,last_movement)
            SELECT {id},{wh},{tag},{expected},{counted},{reason},{who},coalesce(max(id),0)
            FROM inventory_movements WHERE inventory_item_id={id} AND warehouse_id={wh} AND coalesce(tag,'')={tag}"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;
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
        let row=db::query!("SELECT warehouse_id,tag,expected,counted,reason FROM stock_counts WHERE id={cid} AND item_id={id} AND approved_by IS NULL AND NOT replaced FOR UPDATE").select_as::<(u64,String,i64,i64,String)>().await?.pop();
        let Some((wh,tag,expected,counted,reason))=row else{return Err(laravel::abort(404));};
        let current=db::query!("SELECT quantity FROM stock_balances WHERE item_id={id} AND warehouse_id={wh} AND tag={tag}").scalar::<i64>().await?.unwrap_or(0);
        if expected!=current || db::query!("SELECT EXISTS(SELECT 1 FROM inventory_movements m
            JOIN stock_counts c ON c.id={cid} AND m.inventory_item_id=c.item_id AND m.warehouse_id=c.warehouse_id AND coalesce(m.tag,'')=c.tag
            WHERE m.id>c.last_movement)").scalar::<bool>().await?==Some(true){invalid!(count_id=>lang::get!("Stock changed. Count again."));}
        super::controls::check("count",cid,who).await?;
        if db::query!("SELECT EXISTS(SELECT 1 FROM warehouses w JOIN stock_counts c ON w.id=c.warehouse_id
            JOIN inventory_items i ON i.id=c.item_id WHERE c.id={cid} AND c.actor_id={who}
            AND abs(c.counted-c.expected)*i.unit_cost>=w.count_review)").scalar::<bool>().await?==Some(true){
            invalid!(status=>lang::get!("A different approver is required."));
        }
        apply(&mut item,Movement{actor:who,wh,tag:&tag,expires:None,delta:counted-expected,source:"count",document:Some(cid),line:None,note:Some(reason),cost:None}).await?;
        db::query!("UPDATE stock_counts SET approved_by={who} WHERE id={cid}").update().await?;
        Ok(())
    }).await?;
    Ok(Redirect::to(format!("/inventory/{id}")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct WarehousePolicy {
    #[validate(required)]
    warehouse_id: u64,
    #[validate(required, one_of(["confirmation","dispatch","deferred"]))]
    reservation: String,
    #[validate(decimal(0, 3), min_value(0), max_value(999999999999.999))]
    count_review: Option<Decimal>,
    #[validate(min_value(1), max_value(525600))]
    hold_minutes: Option<i32>,
    #[validate(required, max_length(250))]
    reason: String,
}

pub async fn warehouse_policy(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<WarehousePolicy>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(actor.is_admin(), 403)?;
    let WarehousePolicy {
        warehouse_id: id,
        reservation,
        count_review,
        hold_minutes,
        reason,
    } = form;
    db::transaction(async |_| {
        crate::models::Role::lock_access(Some(actor.id)).await?;
        let hold_minutes=if reservation=="dispatch" {None}else{hold_minutes};
        if count_review.is_some() {
            super::controls::ensure_approvers("inventory.approve").await?;
        }
        let before = db::query!("SELECT reservation,count_review,hold_minutes FROM warehouses WHERE id={id} FOR UPDATE")
            .select_as::<(String, Option<Decimal>,Option<i32>)>()
            .await?
            .pop()
            .ok_or_else(|| laravel::abort(404))?;
        db::query!("UPDATE warehouses SET reservation={reservation},count_review={count_review},hold_minutes={hold_minutes} WHERE id={id}")
            .update()
            .await?;
        AccessEvent::record(
            &format!("#{}", actor.id),
            "warehouse.policy",
            &format!("warehouse:{id}"),
            json!({"previous":before,"reservation":reservation,"count_review":count_review,"hold_minutes":hold_minutes,"reason":reason}),
        )
        .await
    })
    .await?;
    Ok(Redirect::to("/inventory").with("status", lang::get!("Warehouse policy saved.")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Threshold {
    #[validate(required)]
    warehouse_id: u64,
    #[validate(min_value(0), max_value(2147483647))]
    threshold: Option<i64>,
}

pub async fn reorder(
    Authenticated(actor): Authenticated<User>,
    item: InventoryItem,
    Valid(form): Valid<Threshold>,
) -> laravel::Result<Redirect> {
    let Threshold {
        warehouse_id: wh,
        threshold,
    } = form;
    let id = item.id;
    db::transaction(async |_| {
        super::inventory_movements::lock_item(id).await?;
        if db::query!("SELECT id FROM warehouses WHERE id={wh}")
            .scalar::<u64>()
            .await?
            .is_none()
        {
            invalid!(warehouse_id=>lang::get!("Select a valid warehouse."));
        }
        if let Some(n) = threshold {
            db::query!(
                "INSERT INTO stock_thresholds(item_id,warehouse_id,threshold) VALUES({id},{wh},{n})
                ON CONFLICT(item_id,warehouse_id) DO UPDATE SET threshold=excluded.threshold"
            )
            .insert()
            .await?;
        } else {
            db::query!("DELETE FROM stock_thresholds WHERE item_id={id} AND warehouse_id={wh}")
                .delete()
                .await?;
        }
        AccessEvent::record(
            &format!("#{}", actor.id),
            "inventory.reorder",
            &format!("inventory:{id}"),
            json!({"warehouse":wh,"threshold":threshold}),
        )
        .await
    })
    .await?;
    Ok(Redirect::to(format!("/inventory/{id}")).with("status", lang::get!("Reorder threshold saved.")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Expenses {
    #[validate(required,one_of(["quantity","weight","value"]))]
    basis: String,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999))]
    total: Decimal,
    #[validate(required)]
    revision: String,
    #[serde(default)]
    weights: Vec<Decimal>,
}

pub async fn expenses(
    Authenticated(actor): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Expenses>,
) -> laravel::Result<Redirect> {
    let Expenses {
        basis,
        total,
        revision,
        weights,
    } = form;
    db::transaction(async |_|{
        let order=super::purchase_orders::lock_order(id).await?;
        if order.status!="draft" || super::order_lines::revision("purchase",id).await?!=revision
          || super::policies::value("expense_split",None).await?!=basis {
            invalid!(revision=>lang::get!("The purchase order or allocation policy changed. Refresh before allocating expenses."));
        }
        let lines=db::query!("SELECT id, quantity::numeric, coalesce((spec->>'net')::numeric,quantity*unit_cost), expenses
            FROM purchase_order_items WHERE purchase_order_id={id} ORDER BY id FOR UPDATE")
            .select_as::<(u64,Decimal,Decimal,Decimal)>().await?;
        let valid_weight = |w:&Decimal| *w>Decimal::default() && *w<=Decimal::from(999999999_i64) && w.round(6)==*w;
        if lines.is_empty() || (basis=="weight" && (weights.len()!=lines.len() || !weights.iter().all(valid_weight))){
            invalid!(total=>lang::get!("Check the expense total and enter a positive weight for every line."));
        }
        let parts:Vec<_>=lines.iter().enumerate().map(|(index,(_,quantity,net,_))|
            match basis.as_str(){"quantity"=>quantity,"value"=>net,_=>&weights[index]}).collect();
        let denominator:Decimal=parts.iter().map(|n|(*n).clone()).sum();
        if denominator<=Decimal::default(){
            invalid!(total=>lang::get!("Check the expense total and enter a positive weight for every line."));
        }
        let mut running=Decimal::default();
        let mut used=Decimal::default();
        let mut audit=Vec::new();
        for ((line,_,_,prior),part) in lines.iter().zip(parts) {
            running+=part;
            let allocated=(&total*&running/&denominator).round(3);
            let share=&allocated-&used;
            used=allocated;
            db::query!("UPDATE purchase_order_items SET expenses={share},updated_at=now() WHERE id={line}").update().await?;
            audit.push(json!({"line":line,"before":prior,"after":share,"basis":part}));
        }
        AccessEvent::record(&format!("#{}",actor.id),"purchase.expenses",&format!("purchases:{id}"),
            json!({"total":total,"method":basis,"lines":audit})).await
    }).await?;
    Ok(Redirect::to(format!("/purchases/{id}")).with("status", lang::get!("Additional expenses allocated.")))
}
