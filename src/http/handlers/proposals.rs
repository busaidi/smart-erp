use crate::models::{AccessEvent, InventoryItem, PurchaseOrder, SalesOrder, User};
use laravel::auth::Authenticated;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::{Value, json};

#[laravel::input]
#[validate(authenticated)]
pub struct Proposal {
    #[validate(required, max_length(100))]
    reference: String,
    #[validate(required,one_of(["quote","request","bid"]))]
    kind: String,
    supplier: Option<u64>,
    #[validate(max_items(500))]
    #[serde(default)]
    prices: Vec<Offer>,
}
#[laravel::input]
pub struct Offer {
    #[validate(required)]
    line_id: u64,
    #[validate(required, decimal(0, 3), min_value(0.001), max_value(9999999999.999))]
    price: Decimal,
}
pub mod sales {
    use super::*;
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        order: SalesOrder,
        Valid(form): Valid<Proposal>,
    ) -> laravel::Result<Redirect> {
        save("sale", order.id, actor.id, form).await
    }
}
pub mod purchases {
    use super::*;
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        order: PurchaseOrder,
        Valid(form): Valid<Proposal>,
    ) -> laravel::Result<Redirect> {
        save("purchase", order.id, actor.id, form).await
    }
}
async fn snapshot(side: &str, id: u64) -> laravel::Result<Value> {
    let raw=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id',l.id,'item',l.inventory_item_id,'name',coalesce(d.spec->>'description',i.name),'quantity',l.quantity,'price',l.price::text,'warehouse',l.warehouse_id,'tag',l.tag)||CASE WHEN d.spec IS NULL THEN jsonb_build_object() ELSE jsonb_build_object('spec',d.spec) END ORDER BY l.id),'[]'::jsonb)::text FROM trade_lines l JOIN line_details d USING(side,id) JOIN inventory_items i ON i.id=l.inventory_item_id WHERE l.side={side} AND order_id={id}").scalar::<String>().await?.unwrap_or_default();
    Ok(serde_json::from_str(&raw)?)
}

async fn save(side: &str, id: u64, actor: u64, form: Proposal) -> laravel::Result<Redirect> {
    let sale = side == "sale";
    let module = if sale { "sales" } else { "purchases" };
    db::transaction(async |_|{
        let (state,mut entity)=if sale{
            let order=super::sales_orders::lock_order(id).await?;
            (order.status,order.entity_id)
        }else{
            let order=super::purchase_orders::lock_order(id).await?;
            (order.status,order.entity_id)
        };
        let Proposal{kind,reference,supplier,prices}=form;
        let mut lines=snapshot(side,id).await?;
        if state!="draft" || sale!=(kind=="quote") || lines==json!([]){
            invalid!(status=>lang::get!("Check the proposal and current order lines."));
        }
        if kind=="bid"{
            let Some(vendor)=db::query!("SELECT id FROM entities WHERE id={supplier} AND kind IN ('supplier','both')").scalar::<u64>().await? else{invalid!(status=>lang::get!("Check the proposal and current order lines."));};
            entity=vendor;
            let rows=lines.as_array_mut().ok_or_else(||laravel::abort(400))?;
            if prices.len()!=rows.len(){invalid!(status=>lang::get!("Check the proposal and current order lines."));}
            for row in rows{
                let Some(offer)=prices.iter().find(|p|row["id"]==p.line_id) else{invalid!(status=>lang::get!("Check the proposal and current order lines."));};
                row["offer"]=json!(offer.price.to_string());
            }
        }
        let sid=sale.then_some(id);
        let pid=(!sale).then_some(id);
        let data=lines.to_string();
        db::query!("INSERT INTO order_proposals(sale_id,purchase_id,kind,entity_id,reference,lines,actor_id) VALUES({sid},{pid},{kind},{entity},{reference},{data}::text::jsonb,{actor})").insert().await?;
        AccessEvent::record(&format!("#{actor}"),"proposal.created",&format!("{module}:{id}"),json!({"kind":kind,"reference":reference})).await
    }).await?;
    Ok(Redirect::to(format!("/{module}/{id}")))
}

pub async fn accept(side: &str, id: u64, entity: u64, proposal: Option<u64>, actor: u64) -> laravel::Result<u64> {
    let sale = side == "sale";
    let sid = sale.then_some(id);
    let pid = (!sale).then_some(id);
    let Some(proposal) = proposal else {
        if db::query!("SELECT id FROM order_proposals WHERE sale_id={sid} OR purchase_id={pid} LIMIT 1")
            .scalar::<u64>()
            .await?
            .is_some()
        {
            invalid!(status=>lang::get!("Check the proposal and current order lines."));
        }
        return Ok(entity);
    };
    let raw = snapshot(side, id).await?.to_string();
    let vendor=db::query!("UPDATE order_proposals p SET accepted_at=now(),accepted_by={actor}
        WHERE p.id={proposal} AND (p.sale_id={sid} OR p.purchase_id={pid}) AND p.accepted_at IS NULL
        AND ((kind='quote' AND entity_id={entity}) OR (kind='bid' AND EXISTS(SELECT 1 FROM entities e WHERE e.id=p.entity_id AND e.kind IN ('supplier','both'))))
        AND (SELECT jsonb_agg(x-'offer' ORDER BY (x->>'id')::bigint) FROM jsonb_array_elements(p.lines) x)={raw}::text::jsonb RETURNING entity_id").scalar::<u64>().await?;
    let Some(vendor) = vendor else {
        invalid!(status=>lang::get!("Check the proposal and current order lines."));
    };
    if !sale {
        db::query!("UPDATE purchase_order_items l SET unit_cost=(x->>'offer')::numeric FROM order_proposals p, jsonb_array_elements(p.lines) x
            WHERE p.id={proposal} AND l.purchase_order_id={id} AND l.id=(x->>'id')::bigint").update().await?;
    }
    Ok(vendor)
}

pub async fn list(side: &str, id: u64) -> laravel::Result<Value> {
    let sale = side == "sale";
    let sid = sale.then_some(id);
    let pid = (!sale).then_some(id);
    let raw=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id',p.id,'kind',p.kind,'party',e.name,'reference',p.reference,'lines',p.lines,'accepted',p.accepted_at IS NOT NULL) ORDER BY p.id),'[]'::jsonb)::text FROM order_proposals p JOIN entities e ON p.entity_id=e.id WHERE p.sale_id={sid} OR p.purchase_id={pid}").scalar::<String>().await?.unwrap_or_default();
    let proposals: Value = serde_json::from_str(&raw)?;
    let vendors = if !sale {
        db::query!("SELECT id,name FROM entities WHERE kind IN ('supplier','both') ORDER BY name")
            .select_as::<(u64, String)>()
            .await?
    } else {
        vec![]
    };
    let prices = if sale {
        db::query!("SELECT list_name,item_id,price FROM sale_prices ORDER BY list_name")
            .select_as::<(String, u64, Decimal)>()
            .await?
    } else {
        vec![]
    };
    Ok(json!({"proposals":proposals,"vendors":vendors,"prices":prices}))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Price {
    #[validate(required, max_length(80))]
    list_name: String,
    #[validate(required, exists(InventoryItem::id))]
    item_id: u64,
    #[validate(required, decimal(0, 3), min_value(0.001), max_value(9999999999.999))]
    price: Decimal,
}
pub mod prices {
    use super::*;
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        order: SalesOrder,
        Valid(form): Valid<Price>,
    ) -> laravel::Result<Redirect> {
        let Price {
            list_name,
            item_id,
            price,
        } = form;
        db::transaction(async |_|{
            db::query!("LOCK TABLE sales_policies IN SHARE MODE").statement().await?;
            if !actor.is_admin() && db::query!("SELECT id FROM sales_policies WHERE list_name={list_name} AND (item IS NULL OR item={item_id}) LIMIT 1").scalar::<u64>().await?.is_some(){
                invalid!(price=>lang::get!("Only an administrator can change a mandatory price."));
            }
            db::query!("INSERT INTO sale_prices(list_name,item_id,price) VALUES({list_name},{item_id},{price}) ON CONFLICT(list_name,item_id) DO UPDATE SET price=excluded.price").insert().await?;
            AccessEvent::record(&format!("#{}",actor.id),"sale.price",&format!("inventory:{item_id}"),json!({"list":list_name,"price":price})).await
        }).await?;
        Ok(Redirect::to(format!("/sales/{}", order.id)))
    }
}
