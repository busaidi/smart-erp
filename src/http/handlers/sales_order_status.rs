use super::sales_policy::{self, Stage};
use std::collections::BTreeMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::stock::{self, Movement};
use crate::models::{AccessEvent, SalesOrder, SalesOrderItem, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateStatus {
    #[validate(required, one_of(["confirmed", "fulfilled", "cancelled"]), label = "status")]
    status: String,
    line_id: Option<u64>,
    proposal_id: Option<u64>,
    quantity: Option<i64>,
    expected: Option<i64>,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    order: SalesOrder,
    Valid(form): Valid<UpdateStatus>,
) -> laravel::Result<Redirect> {
    let order_id = order.id;

    let message = db::transaction(async |_| {
        let mut order = super::sales_orders::lock_order(order_id).await?;
        let before = order.status.clone();

        let message = match (order.status.as_str(), form.status.as_str()) {
            ("draft", "confirmed") => {
                super::order_lines::check_approval("sale",order.id,order.order_date).await?;
                sales_policy::check(order.id,actor.id,Stage::Confirm(form.proposal_id)).await?;
                super::proposals::accept("sale",order.id,order.entity_id,form.proposal_id,actor.id).await?;
                let lines = SalesOrderItem::query()
                    .filter(SalesOrderItem::sales_order_id.eq(order.id))
                    .get()
                    .await?;
                if lines.is_empty() {
                    invalid!(status => lang::get!("Add at least one line item before approving this order."));
                }
                let mut needed = BTreeMap::new();
                for line in &lines {
                    *needed
                        .entry((
                            line.inventory_item_id,
                            line.warehouse_id,
                            line.tag.as_deref().unwrap_or(""),
                        ))
                        .or_insert(0_i64) += line.quantity;
                }
                for ((id, wh, tag), quantity) in needed {
                    super::inventory_movements::lock_item(id).await?;
                    if stock::available(id, wh, tag, 0, false).await? < quantity {
                        invalid!(status=>lang::get!("Not enough stock to fulfill this order."));
                    }
                }
                super::controls::check("sale",order.id,actor.id).await?;
                update!(order { status: "confirmed",was_approved:true }).await?;
                lang::get!("Sales order confirmed successfully.")
            }
            ("confirmed", "fulfilled") => {
                let items = SalesOrderItem::query()
                    .filter(SalesOrderItem::sales_order_id.eq(order.id))
                    .order_by(SalesOrderItem::inventory_item_id.asc())
                    .get()
                    .await?;

                if items.is_empty() {
                    invalid!(status => lang::get!("Add at least one line item before fulfilling this order."));
                }

                let mut complete=true;
                let mut moved=false;
                for mut line in items {
                    let qty=super::billing::portion(line.id,line.quantity,line.delivered,form.line_id,form.quantity,form.expected)?;
                    complete &= line.delivered+qty==line.quantity;
                    if qty==0 {continue;}
                    moved=true;
                    let mut item = super::inventory_movements::lock_item(line.inventory_item_id).await?;
                    stock::apply(
                        &mut item,
                        Movement {
                            actor: actor.id,
                            wh: line.warehouse_id,
                            tag: line.tag.as_deref().unwrap_or(""),
                            expires: None,
                            delta: -qty,
                            source: "sale",
                            document: Some(order.id),
                            line: Some(line.id),
                            note: Some(format!("Sales order {}", order.order_number)),
                            cost: None,
                        },
                    )
                    .await?;
                    update!(line{delivered+=qty}).await?;
                }
                if !moved {invalid!(status=>lang::get!("Check the remaining quantity."));}
                if complete {
                    update!(order { status: "fulfilled" }).await?;
                    lang::get!("Sales order fulfilled successfully.")
                }else{lang::get!("Partial delivery recorded.")}
            }
            ("draft" | "confirmed", "cancelled") => {
                super::billing::check_cancel("sale",order.id).await?;
                update!(order { status: "cancelled" }).await?;
                lang::get!("Sales order cancelled successfully.")
            }
            _ => invalid!(status => lang::get!("This status change is not allowed for the current order state.")),
        };

        AccessEvent::record(
            &format!("#{}", actor.id),
            "sales.status",
            &format!("sales:{order_id}"),
            serde_json::json!({"number":order.order_number,"before":before,"after":order.status,"line":form.line_id,"quantity":form.quantity}),
        )
        .await?;
        Ok(message)
    })
    .await?;

    Ok(Redirect::to(format!("/sales/{order_id}")).with("status", message))
}
