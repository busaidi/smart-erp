use super::sales_policy::{self, Stage};
use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem};

#[laravel::input(fills = SalesOrder)]
#[validate(authenticated)]
pub struct StoreOrder {
    #[fill(skip)]
    data: Option<String>,
    #[validate(required, exists(Entity::id), label = "customer")]
    entity_id: u64,
    #[validate(required, max_length(50), unique(SalesOrder::order_number), label = "order number")]
    order_number: String,
    #[validate(required, label = "order date")]
    order_date: Date,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[laravel::input(fills = SalesOrder)]
#[validate(authenticated)]
pub struct UpdateOrder {
    #[fill(skip)]
    data: Option<String>,
    #[validate(required, exists(Entity::id), label = "customer")]
    entity_id: u64,
    #[validate(
        required,
        max_length(50),
        unique(SalesOrder::order_number, ignore = route("sales_order")),
        label = "order number"
    )]
    order_number: String,
    #[validate(required, label = "order date")]
    order_date: Date,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[derive(Serialize)]
struct OrderSummary {
    #[serde(flatten)]
    order: SalesOrder,
    can_delete: bool,
    items_count: usize,
    total_quantity: i64,
    total: Decimal,
}

fn deletable(order: &SalesOrder, has_quote: bool) -> bool {
    !order.was_approved && matches!(order.status.as_str(), "draft" | "cancelled") && !has_quote
}

async fn customer_entities() -> laravel::Result<Vec<Entity>> {
    let entities = Entity::query().order_by(Entity::name.asc()).get().await?;

    Ok(entities
        .into_iter()
        .filter(|entity| entity.kind != "supplier")
        .collect())
}

async fn ensure_customer(entity_id: u64) -> laravel::Result<()> {
    let entity = Entity::find_or_fail(entity_id).await?;

    if entity.kind == "supplier" {
        invalid!(entity_id => lang::get!("The selected entity is not a customer."));
    }

    Ok(())
}

pub async fn index() -> laravel::Result<Page> {
    let orders = SalesOrder::query()
        .with(SalesOrder::entity)
        .order_by(SalesOrder::order_date.desc())
        .order_by(SalesOrder::id.desc())
        .get()
        .await?;
    let items = SalesOrderItem::query().get().await?;
    let totals = super::order_lines::totals("sale").await?;

    let mut stats: HashMap<u64, (usize, i64, Decimal)> = HashMap::new();
    for item in &items {
        let entry = stats.entry(item.sales_order_id).or_insert((0, 0, Decimal::from(0)));
        entry.0 += 1;
        entry.1 += item.quantity;
        entry.2 += totals.get(&item.id).cloned().unwrap_or_else(|| item.total());
    }

    let quoted: std::collections::HashSet<u64> =
        laravel::db::query!("SELECT DISTINCT sale_id FROM order_proposals WHERE sale_id IS NOT NULL")
            .select_as::<u64>()
            .await?
            .into_iter()
            .collect();
    let orders: Vec<OrderSummary> = orders
        .into_iter()
        .map(|order| {
            let (items_count, total_quantity, total) = stats.remove(&order.id).unwrap_or((0, 0, Decimal::from(0)));

            OrderSummary {
                can_delete: deletable(&order, quoted.contains(&order.id)),
                order,
                items_count,
                total_quantity,
                total,
            }
        })
        .collect();

    Ok(inertia::render("Apps/Sales/Index", props! { orders }))
}

pub async fn create() -> laravel::Result<Page> {
    let pricing = sales_policy::choices().await?;
    let editor = super::order_lines::editor("sale", 0).await?;
    let customers = customer_entities().await?;
    let last_order = SalesOrder::query().order_by(SalesOrder::id.desc()).first().await?;
    let suggested_number = format!("SO-{:04}", last_order.map(|order| order.id + 1).unwrap_or(1));

    let numbering = super::policies::value("sale_numbers", None).await?;
    Ok(inertia::render(
        "Apps/Sales/Form",
        props! { numbering,order => None::<SalesOrder>, customers, suggested_number,editor,pricing },
    ))
}

pub async fn store(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    Valid(mut form): Valid<StoreOrder>,
) -> laravel::Result<Redirect> {
    ensure_customer(form.entity_id).await?;

    let order = laravel::db::transaction(async |_| {
        form.order_number =
            super::settings::order_number("SO", form.order_date, &form.order_number, None, form.data.as_deref())
                .await?;
        let data = form.data.take();
        let order = create!(SalesOrder { ..form }).await?;
        super::order_lines::save(
            super::order_lines::Order {
                side: "sale",
                id: order.id,
                party: order.entity_id,
                date: order.order_date,
                actor: &actor,
                creating: true,
            },
            data,
        )
        .await?;
        sales_policy::check(order.id, actor.id, Stage::Editor).await?;
        super::controls::author("sale", order.id, actor.id).await?;
        Ok(order)
    })
    .await?;

    Ok(Redirect::to(format!("/sales/{}", order.id)).with("status", lang::get!("Sales order created successfully.")))
}

pub async fn show(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    order: SalesOrder,
) -> laravel::Result<Page> {
    let order = SalesOrder::query()
        .filter(SalesOrder::id.eq(order.id))
        .with(SalesOrder::entity)
        .first_or_fail()
        .await?;
    let items = SalesOrderItem::query()
        .filter(SalesOrderItem::sales_order_id.eq(order.id))
        .with(SalesOrderItem::inventory_item)
        .order_by(SalesOrderItem::id.asc())
        .get()
        .await?;
    let inventory = InventoryItem::query().order_by(InventoryItem::name.asc()).get().await?;
    let id = order.id;
    let total=laravel::db::query!("SELECT coalesce(sum(coalesce((spec->>'total')::numeric,quantity*unit_price)),0) FROM sales_order_items WHERE sales_order_id={id}").scalar::<Decimal>().await?.unwrap_or_default();
    let warehouses = super::stock::warehouses().await?;
    let pricing = if order.status == "draft" {
        Some(sales_policy::choices().await?)
    } else {
        None
    };
    let billing = super::billing::summary(
        "sale",
        order.id,
        order.entity_id,
        actor.permissions().await?.contains("accounting.approve"),
    )
    .await?;
    let can_delete = deletable(
        &order,
        billing["offers"]["proposals"]
            .as_array()
            .is_none_or(|quotes| !quotes.is_empty()),
    );
    let can_cancel = matches!(order.status.as_str(), "draft" | "confirmed")
        && items.iter().all(|line| line.delivered == 0)
        && billing["documents"].as_array().is_some_and(Vec::is_empty);
    let choice = |item: &InventoryItem| serde_json::json!({"id":item.id,"name":item.name,"sku":item.sku,"tracking":item.tracking});
    let inventory: Vec<_> = inventory.iter().map(choice).collect();
    let items: Vec<_> = items
        .iter()
        .map(|line| {
            serde_json::json!({
                "id":line.id, "sales_order_id":line.sales_order_id, "inventory_item_id":line.inventory_item_id,
                "quantity":line.quantity,"delivered":line.delivered, "unit_price":line.unit_price, "inventory_item":choice(&line.inventory_item),"tag":line.tag,"warehouse_id":line.warehouse_id,
            })
        })
        .collect();

    Ok(inertia::render(
        "Apps/Sales/Show",
        props! { order, items, inventory, total,warehouses,billing,pricing,can_delete,can_cancel },
    ))
}

fn ensure_draft(order: &SalesOrder) -> laravel::Result<()> {
    if order.status != "draft" {
        invalid!(status => lang::get!("Only draft sales orders can be edited."));
    }

    Ok(())
}

pub async fn edit(order: SalesOrder) -> laravel::Result<Page> {
    ensure_draft(&order)?;

    let customers = customer_entities().await?;

    let pricing = sales_policy::choices().await?;
    let editor = super::order_lines::editor("sale", order.id).await?;
    let numbering = super::policies::value("sale_numbers", None).await?;
    Ok(inertia::render(
        "Apps/Sales/Form",
        props! { numbering,order, customers,editor,pricing },
    ))
}

pub(super) async fn lock_order(id: u64) -> laravel::Result<SalesOrder> {
    SalesOrder::query()
        .filter(SalesOrder::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await
}

pub async fn update(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    order: SalesOrder,
    Valid(mut form): Valid<UpdateOrder>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let mut order = lock_order(order.id).await?;
        ensure_draft(&order)?;
        form.order_number = super::settings::order_number(
            "SO",
            form.order_date,
            &form.order_number,
            Some(&order.order_number),
            None,
        )
        .await?;
        ensure_customer(form.entity_id).await?;

        super::order_lines::save(
            super::order_lines::Order {
                side: "sale",
                id: order.id,
                party: form.entity_id,
                date: form.order_date,
                actor: &actor,
                creating: false,
            },
            form.data.take(),
        )
        .await?;
        update!(order { ..form }).await?;
        sales_policy::check(order.id, actor.id, Stage::Editor).await?;
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/sales/{}", order.id)).with("status", lang::get!("Sales order updated successfully.")))
}

pub async fn destroy(order: SalesOrder) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let order = lock_order(order.id).await?;
        let id = order.id;
        let has_quote = laravel::db::query!("SELECT id FROM order_proposals WHERE sale_id={id} LIMIT 1")
            .scalar::<u64>()
            .await?
            .is_some();
        if !deletable(&order, has_quote) {
            invalid!(order => lang::get!("Only draft or cancelled sales orders can be deleted."));
        }

        order.delete().await?;
        Ok(())
    })
    .await?;

    Ok(Redirect::to("/sales").with("status", lang::get!("Sales order deleted successfully.")))
}
