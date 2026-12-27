use super::controls::Review;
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
    #[validate(required, one_of(["review","withdraw","confirmed", "fulfilled", "cancelled"]), label = "status")]
    status: String,
    line_id: Option<u64>,
    proposal_id: Option<u64>,
    #[validate(max_length(200))]
    credit_reason: Option<String>,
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
            ("draft", "review" | "withdraw") => {
                let review=Review::capture("sale",order.id,form.proposal_id,None,None).await?;
                Review::record("sale",order.id,actor.id,review,form.status=="withdraw").await?;
                return Ok(lang::get!("Order review updated."));
            }
            ("draft", "confirmed") => {
                let review=Review::capture("sale",order.id,form.proposal_id,None,None).await?;
                super::order_lines::check_approval("sale",order.id,order.order_date).await?;
                super::policies::check_credit(order.id, order.entity_id, actor.id, form.credit_reason.as_deref()).await?;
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
                    let item=super::inventory_movements::lock_item(id).await?;
                    let (reservation,minutes)=db::query!("SELECT reservation,hold_minutes FROM warehouses WHERE id={wh} FOR SHARE")
                        .select_as::<(String,Option<i32>)>().await?.pop().ok_or_else(||laravel::abort(404))?;
                    let short=stock::available(id, wh, tag, 0, false).await? < quantity;
                    if short && (reservation=="confirmation" || item.tracking!="plain") {
                        invalid!(status=>lang::get!("Not enough stock to fulfill this order."));
                    }
                    let mode = if reservation=="deferred" && !short {"confirmation"}else{reservation.as_str()};
                    db::query!("UPDATE sales_order_items SET reservation={mode},
                        reserved_until=CASE WHEN {mode}='confirmation' THEN statement_timestamp()+make_interval(mins=>{minutes}::integer) END
                        WHERE sales_order_id={order_id}
                        AND inventory_item_id={id} AND warehouse_id={wh} AND coalesce(tag,'')={tag}").update().await?;
                }
                super::controls::check("sale",order.id,actor.id).await?;
                Review::enforce("sale",order.id,actor.id,review).await?;
                super::policies::freeze(true,order.id,order.entity_id).await?;
                super::billing::terms::verify_cycle(true,order.id).await?;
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

                let terms=super::billing::terms::Terms::load("sale", order.id).await?;
                terms.check_execution(form.line_id, form.quantity)?;
                let mut complete=true;
                let mut movements=vec![];
                for mut line in items {
                    let qty=super::billing::portion(line.id,line.quantity,line.delivered,form.line_id,form.quantity,form.expected)?;
                    complete &= line.delivered+qty==line.quantity;
                    if qty==0 {continue;}
                    let mut item = super::inventory_movements::lock_item(line.inventory_item_id).await?;
                    let movement=stock::apply(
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
                    movements.push(movement);
                    update!(line{delivered+=qty}).await?;
                }
                terms.record_execution(&movements).await?;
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
