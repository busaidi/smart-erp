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
    #[validate(required, one_of(["ordered", "received", "cancelled"]), label = "status")]
    status: String,
    line_id: Option<u64>,
    proposal_id: Option<u64>,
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
            ("draft", "ordered") => {
                super::order_lines::check_approval("purchase",order.id,order.order_date).await?;
                let entity_id=super::proposals::accept("purchase",order.id,order.entity_id,form.proposal_id,actor.id).await?;
                if form.proposal_id.is_some(){
                    let mut data=super::order_lines::editor("purchase",order.id).await?;
                    if let Some(rows)=data["rows"].as_array_mut()&&rows.iter().any(|r|!r["spec"].is_null()){
                        for row in rows{
                            if entity_id!=order.entity_id{
                                let (code,description,taxes)=super::order_lines::defaults("purchase",row["item"].as_u64().ok_or_else(||laravel::abort(422))?,entity_id).await?;
                                row["spec"]["code"]=serde_json::json!(code);
                                row["spec"]["description"]=serde_json::json!(description);
                                row["spec"]["taxes"]=serde_json::json!(taxes);
                                row["spec"]["reason"]=serde_json::json!("");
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
                super::controls::check("purchase",order.id,actor.id).await?;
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

                let mut complete=true;
                let mut moved=false;
                for mut line in items {
                    let qty=super::billing::portion(line.id,line.quantity,line.delivered,form.line_id,form.quantity,form.expected)?;
                    complete &= line.delivered+qty==line.quantity;
                    if qty==0 {continue;}
                    moved=true;
                    let mut item = super::inventory_movements::lock_item(line.inventory_item_id).await?;
                    let lid=line.id;
                    let cost=db::query!("SELECT (coalesce((spec->>'net')::numeric,unit_cost*quantity)+expenses)/quantity FROM purchase_order_items WHERE id={lid}").scalar::<Decimal>().await?.ok_or_else(||laravel::abort(404))?;
                    stock::apply(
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
                    update!(line{delivered+=qty}).await?;
                }
                if !moved {invalid!(status=>lang::get!("Check the remaining quantity."));}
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
