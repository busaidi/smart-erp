use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Entity, InventoryItem, PurchaseOrder, PurchaseOrderItem};

#[laravel::input(fills = PurchaseOrder)]
#[validate(authenticated)]
pub struct StoreOrder {
    #[fill(skip)]
    data: Option<String>,
    #[validate(required, exists(Entity::id), label = "supplier")]
    entity_id: u64,
    #[validate(
        required,
        max_length(50),
        unique(PurchaseOrder::order_number),
        label = "order number"
    )]
    order_number: String,
    #[validate(required, label = "order date")]
    order_date: Date,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[laravel::input(fills = PurchaseOrder)]
#[validate(authenticated)]
pub struct UpdateOrder {
    #[fill(skip)]
    data: Option<String>,
    #[validate(required, exists(Entity::id), label = "supplier")]
    entity_id: u64,
    #[validate(
        required,
        max_length(50),
        unique(PurchaseOrder::order_number, ignore = route("purchase_order")),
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
    order: PurchaseOrder,
    items_count: usize,
    total_quantity: i64,
    total: Decimal,
}

async fn supplier_entities() -> laravel::Result<Vec<Entity>> {
    let entities = Entity::query().order_by(Entity::name.asc()).get().await?;

    Ok(entities
        .into_iter()
        .filter(|entity| entity.kind != "customer")
        .collect())
}

async fn ensure_supplier(entity_id: u64) -> laravel::Result<()> {
    let entity = Entity::find_or_fail(entity_id).await?;

    if entity.kind == "customer" {
        invalid!(entity_id => lang::get!("The selected entity is not a supplier."));
    }

    Ok(())
}

pub async fn index() -> laravel::Result<Page> {
    let orders = PurchaseOrder::query()
        .with(PurchaseOrder::entity)
        .order_by(PurchaseOrder::order_date.desc())
        .order_by(PurchaseOrder::id.desc())
        .get()
        .await?;
    let items = PurchaseOrderItem::query().get().await?;
    let totals = super::order_lines::totals("purchase").await?;

    let mut stats: HashMap<u64, (usize, i64, Decimal)> = HashMap::new();
    for item in &items {
        let entry = stats.entry(item.purchase_order_id).or_insert((0, 0, Decimal::from(0)));
        entry.0 += 1;
        entry.1 += item.quantity;
        entry.2 += totals.get(&item.id).cloned().unwrap_or_else(|| item.total());
    }

    let orders: Vec<OrderSummary> = orders
        .into_iter()
        .map(|order| {
            let (items_count, total_quantity, total) = stats.remove(&order.id).unwrap_or((0, 0, Decimal::from(0)));

            OrderSummary {
                order,
                items_count,
                total_quantity,
                total,
            }
        })
        .collect();

    Ok(inertia::render("Apps/Purchases/Index", props! { orders }))
}

pub async fn create() -> laravel::Result<Page> {
    let editor = super::order_lines::editor("purchase", 0).await?;
    let suppliers = supplier_entities().await?;
    let last_order = PurchaseOrder::query()
        .order_by(PurchaseOrder::id.desc())
        .first()
        .await?;
    let suggested_number = format!("PO-{:04}", last_order.map(|order| order.id + 1).unwrap_or(1));

    let numbering = super::policies::value("purchase_numbers", None).await?;
    Ok(inertia::render(
        "Apps/Purchases/Form",
        props! { numbering,order => None::<PurchaseOrder>, suppliers, suggested_number,editor },
    ))
}

pub async fn store(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    Valid(mut form): Valid<StoreOrder>,
) -> laravel::Result<Redirect> {
    ensure_supplier(form.entity_id).await?;

    let order = laravel::db::transaction(async |_| {
        form.order_number =
            super::settings::order_number("PO", form.order_date, &form.order_number, None, form.data.as_deref())
                .await?;
        let data = form.data.take();
        let order = create!(PurchaseOrder { ..form }).await?;
        super::order_lines::save(
            super::order_lines::Order {
                side: "purchase",
                id: order.id,
                party: order.entity_id,
                date: order.order_date,
                actor: &actor,
                creating: true,
            },
            data,
        )
        .await?;
        super::controls::author("purchase", order.id, actor.id).await?;
        Ok(order)
    })
    .await?;

    Ok(Redirect::to(format!("/purchases/{}", order.id))
        .with("status", lang::get!("Purchase order created successfully.")))
}

pub async fn show(order: PurchaseOrder) -> laravel::Result<Page> {
    let order = PurchaseOrder::query()
        .filter(PurchaseOrder::id.eq(order.id))
        .with(PurchaseOrder::entity)
        .first_or_fail()
        .await?;
    let items = PurchaseOrderItem::query()
        .filter(PurchaseOrderItem::purchase_order_id.eq(order.id))
        .with(PurchaseOrderItem::inventory_item)
        .order_by(PurchaseOrderItem::id.asc())
        .get()
        .await?;
    let inventory = InventoryItem::query().order_by(InventoryItem::name.asc()).get().await?;
    let id = order.id;
    let total=laravel::db::query!("SELECT coalesce(sum(coalesce((spec->>'total')::numeric,quantity*unit_cost)),0) FROM purchase_order_items WHERE purchase_order_id={id}").scalar::<Decimal>().await?.unwrap_or_default();
    let warehouses = super::stock::warehouses().await?;
    let expense_split = super::policies::value("expense_split", None).await?;
    let expense_revision = super::order_lines::revision("purchase", id).await?;
    let billing = super::billing::summary("purchase", order.id, order.entity_id, false).await?;

    Ok(inertia::render(
        "Apps/Purchases/Show",
        props! { order, items, inventory, total,warehouses,expense_revision,expense_split,billing },
    ))
}

fn ensure_draft(order: &PurchaseOrder) -> laravel::Result<()> {
    if order.status != "draft" {
        invalid!(status => lang::get!("Only draft purchase orders can be edited."));
    }

    Ok(())
}

pub async fn edit(order: PurchaseOrder) -> laravel::Result<Page> {
    ensure_draft(&order)?;

    let suppliers = supplier_entities().await?;

    let editor = super::order_lines::editor("purchase", order.id).await?;
    let numbering = super::policies::value("purchase_numbers", None).await?;
    Ok(inertia::render(
        "Apps/Purchases/Form",
        props! { numbering,order, suppliers,editor },
    ))
}

pub(super) async fn lock_order(id: u64) -> laravel::Result<PurchaseOrder> {
    PurchaseOrder::query()
        .filter(PurchaseOrder::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await
}

pub async fn update(
    laravel::auth::Authenticated(actor): laravel::auth::Authenticated<crate::models::User>,
    order: PurchaseOrder,
    Valid(mut form): Valid<UpdateOrder>,
) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let mut order = lock_order(order.id).await?;
        ensure_draft(&order)?;
        form.order_number = super::settings::order_number(
            "PO",
            form.order_date,
            &form.order_number,
            Some(&order.order_number),
            None,
        )
        .await?;
        ensure_supplier(form.entity_id).await?;

        super::order_lines::save(
            super::order_lines::Order {
                side: "purchase",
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
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/purchases/{}", order.id))
        .with("status", lang::get!("Purchase order updated successfully.")))
}

pub async fn destroy(order: PurchaseOrder) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let order = lock_order(order.id).await?;
        let id = order.id;
        if order.was_approved
            || !matches!(order.status.as_str(), "draft" | "cancelled")
            || laravel::db::query!("SELECT id FROM order_proposals WHERE purchase_id={id} LIMIT 1")
                .scalar::<u64>()
                .await?
                .is_some()
        {
            invalid!(order => lang::get!("Only draft or cancelled purchase orders can be deleted."));
        }

        order.delete().await?;
        Ok(())
    })
    .await?;

    Ok(Redirect::to("/purchases").with("status", lang::get!("Purchase order deleted successfully.")))
}
