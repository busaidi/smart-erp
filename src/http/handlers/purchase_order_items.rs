use laravel::lang;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{InventoryItem, PurchaseOrder, PurchaseOrderItem};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreItem {
    #[validate(required, exists(InventoryItem::id), label = "item")]
    inventory_item_id: u64,
    #[validate(required, min_value(1))]
    quantity: i64,
    warehouse_id: Option<u64>,
    #[validate(max_length(100))]
    tag: Option<String>,
    expires: Option<laravel::time::civil::Date>,
    #[validate(decimal(0, 3), min_value(0), max_value(9999999999.999))]
    expenses: Option<Decimal>,
    #[validate(
        required,
        decimal(0, 3),
        min_value(0.001),
        max_value(9999999999.999),
        label = "unit cost"
    )]
    unit_cost: Decimal,
}

fn ensure_draft(order: &PurchaseOrder) -> laravel::Result<()> {
    if order.status != "draft" {
        invalid!(status => lang::get!("Line items can only be changed while the order is a draft."));
    }

    Ok(())
}

pub async fn store(order: PurchaseOrder, Valid(form): Valid<StoreItem>) -> laravel::Result<Redirect> {
    laravel::db::transaction(async |_| {
        let order = super::purchase_orders::lock_order(order.id).await?;
        ensure_draft(&order)?;
        super::order_lines::legacy("purchase", order.id).await?;

        let inventory_item = InventoryItem::find_or_fail(form.inventory_item_id).await?;
        let warehouse_id = form.warehouse_id.unwrap_or(1);
        let tag = form
            .tag
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        super::stock::validate(
            &inventory_item,
            warehouse_id,
            tag.as_deref().unwrap_or(""),
            form.quantity,
        )
        .await?;
        if inventory_item.tracking == "batch" && form.expires.is_none() {
            invalid!(expires=>lang::get!("Check the batch expiry date."));
        }

        create!(PurchaseOrderItem {
            purchase_order: &order,
            inventory_item: &inventory_item,
            quantity: form.quantity,
            unit_cost: form.unit_cost,
            warehouse_id,
            tag,
            expires: form.expires,
            expenses: form.expenses.unwrap_or_default(),
        })
        .await?;
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/purchases/{}", order.id)).with("status", lang::get!("Line item added successfully.")))
}

pub async fn destroy(order: PurchaseOrder, item: PurchaseOrderItem) -> laravel::Result<Redirect> {
    if item.purchase_order_id != order.id {
        return Err(laravel::abort(404));
    }

    laravel::db::transaction(async |_| {
        let order = super::purchase_orders::lock_order(order.id).await?;
        ensure_draft(&order)?;
        super::order_lines::legacy("purchase", order.id).await?;
        item.delete().await?;
        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/purchases/{}", order.id)).with("status", lang::get!("Line item removed successfully.")))
}
