use super::controls::Review;
use super::stock::{self, Movement};
use laravel::numeric::Decimal;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{AccessEvent, PurchaseOrder, PurchaseOrderItem, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateStatus {
    #[validate(required, one_of(["review","withdraw","ordered", "received", "cancelled"]), label = "status")]
    status: String,
    line_id: Option<u64>,
    proposal_id: Option<u64>,
    #[validate(one_of(["keep","reset"]))]
    tax_choice: Option<String>,
    #[validate(max_length(250))]
    tax_reason: Option<String>,
    quantity: Option<i64>,
    expected: Option<i64>,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    order: PurchaseOrder,
    Valid(form): Valid<UpdateStatus>,
) -> laravel::Result<Redirect> {
    let order_id = order.id;

    let message = db::transaction(async |_| {
        let mut order = super::purchase_orders::lock_order(order_id).await?;
        let before = order.status.clone();

        let message = match (order.status.as_str(), form.status.as_str()) {
            ("draft", "review" | "withdraw") => {
                let review=Review::capture("purchase",order.id,form.proposal_id,form.tax_choice.as_deref(),form.tax_reason.as_deref()).await?;
                Review::record("purchase",order.id,actor.id,review,form.status=="withdraw").await?;
                return Ok(lang::get!("Order review updated."));
            }
            ("draft", "ordered") => {
                let review=Review::capture("purchase",order.id,form.proposal_id,form.tax_choice.as_deref(),form.tax_reason.as_deref()).await?;
                super::order_lines::check_approval("purchase",order.id,order.order_date).await?;
                let bids=super::proposals::matching_bids(order.id).await?;
                let entity_id=super::proposals::accept("purchase",order.id,order.entity_id,form.proposal_id,actor.id).await?;
                if form.proposal_id.is_some(){
                    let mut data=super::order_lines::editor("purchase",order.id).await?;
                    if let Some(rows)=data["rows"].as_array_mut()&&rows.iter().any(|r|!r["spec"].is_null()){
                        for row in rows{
                            if entity_id!=order.entity_id{
                                let (code,description,taxes)=super::order_lines::defaults("purchase",row["item"].as_u64().ok_or_else(||laravel::abort(422))?,entity_id).await?;
                                row["spec"]["code"]=serde_json::json!(code);
                                row["spec"]["description"]=serde_json::json!(description);
                                let manual=row["spec"]["manual"]==true;
                                if manual {
                                    let Some(reason)=form.tax_reason.as_deref().map(str::trim).filter(|v|!v.is_empty()) else{
                                        invalid!(status=>lang::get!("Review the manual tax selection before accepting a different supplier."));
                                    };
                                    if form.tax_choice.is_none() {
                                        invalid!(status=>lang::get!("Review the manual tax selection before accepting a different supplier."));
                                    }
                                    row["spec"]["reason"]=serde_json::json!(reason);
                                }
                                if !manual || form.tax_choice.as_deref()==Some("reset"){
                                    row["spec"]["taxes"]=serde_json::json!(taxes);
                                }
                            }
                            row["spec"]["pack"]=serde_json::json!(false);
                        }
                        data["key"]=serde_json::json!("bid");
                        super::order_lines::save(super::order_lines::Order{side:"purchase",id:order.id,party:entity_id,date:order.order_date,actor:&actor,creating:false},Some(data.to_string())).await?;
                    }
                }
                update!(order{entity_id}).await?;
                if !PurchaseOrderItem::query()
                    .filter(PurchaseOrderItem::purchase_order_id.eq(order.id))
                    .exists()
                    .await?
                {
                    invalid!(status => lang::get!("Add at least one line item before approving this order."));
                }
                super::proposals::check_minimum(order.id,entity_id,bids).await?;
                super::controls::check("purchase",order.id,actor.id).await?;
                Review::enforce("purchase",order.id,actor.id,review).await?;
                super::policies::freeze(false,order.id,order.entity_id).await?;
                super::billing::terms::verify_cycle(false,order.id).await?;
                update!(order { status: "ordered",was_approved:true }).await?;
                lang::get!("Purchase order marked as ordered successfully.")
            }
            ("ordered", "received") => {
                let items = PurchaseOrderItem::query()
                    .filter(PurchaseOrderItem::purchase_order_id.eq(order.id))
                    .order_by(PurchaseOrderItem::inventory_item_id.asc())
                    .order_by(PurchaseOrderItem::id.asc())
                    .get()
                    .await?;

                if items.is_empty() {
                    invalid!(status => lang::get!("Add at least one line item before receiving this order."));
                }

                let terms=super::billing::terms::Terms::load("purchase", order.id).await?;
                terms.check_execution(form.line_id, form.quantity)?;
                let mut complete=true;
                let mut movements=vec![];
                for mut line in items {
                    let qty=super::billing::portion(line.id,line.quantity,line.delivered,form.line_id,form.quantity,form.expected)?;
                    complete &= line.delivered+qty==line.quantity;
                    if qty==0 {continue;}
                    let mut item = super::inventory_movements::lock_item(line.inventory_item_id).await?;
                    let lid=line.id;
                    let cost=db::query!("SELECT coalesce((spec->>'net')::numeric/quantity,unit_cost)+freight_part(expenses,delivered,{qty}::bigint,quantity)/{qty}::bigint FROM purchase_order_items WHERE id={lid}").scalar::<Decimal>().await?.ok_or_else(||laravel::abort(404))?;
                    let movement=stock::apply(
                        &mut item,
                        Movement {
                            actor: actor.id,
                            wh: line.warehouse_id,
                            tag: line.tag.as_deref().unwrap_or(""),
                            expires: line.expires,
                            delta: qty,
                            source: "purchase",
                            document: Some(order.id),
                            line: Some(line.id),
                            note: Some(format!("Purchase order {}", order.order_number)),
                            cost: Some(cost),
                        },
                    )
                    .await?;
                    movements.push(movement);
                    update!(line{delivered+=qty}).await?;
                }
                terms.record_execution(&movements).await?;
                if complete {
                    update!(order { status: "received" }).await?;
                    lang::get!("Purchase order received successfully.")
                }else{lang::get!("Partial receipt recorded.")}
            }
            ("draft" | "ordered", "cancelled") => {
                super::billing::check_cancel("purchase",order.id).await?;
                update!(order { status: "cancelled" }).await?;
                lang::get!("Purchase order cancelled successfully.")
            }
            _ => invalid!(status => lang::get!("This status change is not allowed for the current order state.")),
        };

        AccessEvent::record(
            &format!("#{}", actor.id),
            "purchases.status",
            &format!("purchases:{order_id}"),
            serde_json::json!({"number":order.order_number,"before":before,"after":order.status,"line":form.line_id,"quantity":form.quantity}),
        )
        .await?;
        Ok(message)
    })
    .await?;

    Ok(Redirect::to(format!("/purchases/{order_id}")).with("status", message))
}
