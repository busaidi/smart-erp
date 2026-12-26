use crate::models::{AccessEvent, User};
use laravel::{auth::Authenticated, db, lang, numeric::Decimal, prelude::*, validation::invalid};
use serde_json::{Value, json};

#[laravel::input]
#[validate(authenticated)]
pub struct Policy {
    customer: Option<u64>,
    item: Option<u64>,
    #[validate(max_length(80))]
    list_name: Option<String>,
    #[validate(decimal(0, 3), min_value(0), max_value(100))]
    discount_limit: Option<Decimal>,
    #[validate(one_of(["yes","no"]))]
    quote: Option<String>,
    #[validate(required,one_of(["save","remove"]))]
    action: String,
    #[validate(required, max_length(200))]
    reason: String,
}

async fn rules() -> laravel::Result<Value> {
    let raw=db::query!("SELECT coalesce(jsonb_agg(to_jsonb(p) ORDER BY (customer IS NOT NULL) DESC,(item IS NOT NULL) DESC,id),'[]')::text FROM sales_policies p").scalar::<String>().await?.unwrap_or_default();
    Ok(serde_json::from_str(&raw)?)
}

pub(super) async fn choices() -> laravel::Result<Value> {
    let prices = db::query!("SELECT list_name,item_id,price FROM sale_prices ORDER BY list_name")
        .select_as::<(String, u64, Decimal)>()
        .await?;
    Ok(json!({"rules":rules().await?,"prices":prices}))
}

pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Policy>) -> laravel::Result<Redirect> {
    let Policy {
        customer,
        item,
        list_name,
        discount_limit,
        quote,
        action,
        reason,
    } = form;
    let list_name = list_name.filter(|s| !s.is_empty());
    let required = quote.map(|s| s == "yes");
    db::transaction(async |_|{
        crate::models::Role::lock_access(Some(actor.id)).await?;
        db::query!("LOCK TABLE sales_policies IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        let old=db::query!("DELETE FROM sales_policies p WHERE customer IS NOT DISTINCT FROM {customer} AND item IS NOT DISTINCT FROM {item} RETURNING to_jsonb(p)::text").scalar::<String>().await?;
        let before=old.map(|s|serde_json::from_str::<Value>(&s)).transpose()?;
        if action=="save" {
            if item.is_some() && required.is_some()
                || customer.is_some() && db::query!("SELECT id FROM entities WHERE id={customer} AND kind IN ('customer','both')").scalar::<u64>().await?.is_none()
                || item.is_some() && db::query!("SELECT id FROM inventory_items WHERE id={item}").scalar::<u64>().await?.is_none()
                || list_name.is_some() && db::query!("SELECT item_id FROM sale_prices WHERE list_name={list_name} AND ({item}::bigint IS NULL OR item_id={item}) LIMIT 1").scalar::<u64>().await?.is_none(){
                invalid!(customer=>lang::get!("Check the customer, item and price list."));
            }
            if discount_limit.is_some(){super::controls::ensure_approvers("sales.approve").await?;}
            db::query!("INSERT INTO sales_policies(customer,item,list_name,discount_limit,quote_required) VALUES({customer},{item},{list_name},{discount_limit},{required})").insert().await?;
        }
        let after=(action=="save").then(||json!({"customer":customer,"item":item,"list_name":list_name,"discount_limit":discount_limit,"quote_required":required}));
        AccessEvent::record(&format!("#{}",actor.id),"sales.policy","sales",json!({"before":before,"after":after,"reason":reason})).await
    }).await?;
    Ok(Redirect::to("/work"))
}

pub(super) enum Stage {
    Legacy,
    Editor,
    Confirm(Option<u64>),
}

pub(super) async fn check(id: u64, actor: u64, stage: Stage) -> laravel::Result<()> {
    // Serialize policy changes and price updates with the final read of the draft.
    db::query!("LOCK TABLE sales_policies, sale_prices IN SHARE MODE")
        .statement()
        .await?;
    let raw = db::query!(
        "WITH lines AS (
        SELECT l.id,l.inventory_item_id,l.unit_price,l.quantity*l.unit_price gross,l.spec,
            p.id policy,p.customer,p.item,p.list_name,p.discount_limit,s.price expected
        FROM sales_order_items l JOIN sales_orders o ON o.id=l.sales_order_id
        LEFT JOIN LATERAL (
            SELECT * FROM sales_policies WHERE (customer IS NULL OR customer=o.entity_id)
            AND (item IS NULL OR item=l.inventory_item_id)
            ORDER BY (customer IS NOT NULL) DESC,(item IS NOT NULL) DESC LIMIT 1
        ) p ON true
        LEFT JOIN sale_prices s ON s.item_id=l.inventory_item_id AND s.list_name=p.list_name
        WHERE o.id={id}
    ), amounts AS (
        SELECT *,coalesce((spec->>'share')::numeric,0)+
            CASE WHEN (spec->>'fixed')::boolean THEN (spec->>'discount')::numeric
            ELSE gross-round(gross*(100-coalesce((spec->>'discount')::numeric,0))/100,3) END discount
        FROM lines
    )
    SELECT jsonb_build_object('quote',(
        SELECT to_jsonb(q) FROM sales_policies q WHERE item IS NULL AND quote_required IS NOT NULL
        AND (customer IS NULL OR customer=o.entity_id) ORDER BY (customer IS NOT NULL) DESC LIMIT 1),
        'lines',(SELECT jsonb_agg((to_jsonb(a)-'spec') || jsonb_build_object(
            'mismatch',list_name IS NOT NULL AND expected IS DISTINCT FROM unit_price,
            'exceeded',discount*100>gross*discount_limit) ORDER BY id) FROM amounts a WHERE policy IS NOT NULL),
        'self',coalesce(o.pricing_editor={actor},false) OR NOT EXISTS(
            SELECT 1 FROM document_authors WHERE kind='sale' AND document_id=o.id AND actor_id<>{actor})
        )::text FROM sales_orders o WHERE o.id={id}"
    )
    .scalar::<String>()
    .await?
    .ok_or_else(|| laravel::abort(404))?;
    let decision: Value = serde_json::from_str(&raw)?;
    let lines = decision["lines"].as_array().map(Vec::as_slice).unwrap_or_default();
    if lines.iter().any(|l| l["mismatch"] == true) {
        let msg = lang::get!("Use the mandatory list price for every item.");
        if matches!(stage, Stage::Confirm(_)) {
            invalid!(status=>msg);
        }
        if matches!(stage, Stage::Legacy) {
            invalid!(unit_price=>msg);
        }
        invalid!(data=>msg);
    }
    if let Stage::Confirm(proposal) = stage {
        if proposal.is_none() && decision["quote"]["quote_required"] == true {
            invalid!(status=>lang::get!("A matching customer quote is required."));
        }
        if decision["self"] == true && lines.iter().any(|l| l["exceeded"] == true) {
            invalid!(status=>lang::get!("The combined discount requires a different approver."));
        }
        db::query!("UPDATE sales_orders SET pricing_snapshot={raw}::text::jsonb WHERE id={id}")
            .update()
            .await?;
    } else {
        db::query!("UPDATE sales_orders SET pricing_editor={actor} WHERE id={id}")
            .update()
            .await?;
    }
    Ok(())
}
