use super::stock::{self, Movement};
use super::{
    order_lines::{self, Charge, Spec},
    taxes,
};
use crate::models::{AccessEvent, PurchaseOrder, SalesOrder, User};
use laravel::auth::Authenticated;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::{Value, json};

pub fn portion(
    id: u64,
    total: i64,
    done: i64,
    line: Option<u64>,
    qty: Option<i64>,
    expected: Option<i64>,
) -> laravel::Result<i64> {
    match (line, qty, expected) {
        (None, None, None) => Ok(total - done),
        (Some(target), _, _) if target != id => Ok(0),
        (Some(_), Some(q), Some(before)) if before == done && q > 0 && q <= total - done => Ok(q),
        _ => invalid!(status=>lang::get!("Check the remaining quantity.")),
    }
}

pub async fn check_cancel(side: &str, id: u64) -> laravel::Result<()> {
    if db::query!(
        "SELECT EXISTS(SELECT 1 FROM trade_lines l WHERE side={side} AND order_id={id}
        AND (delivered>0 OR EXISTS(SELECT 1 FROM trade_documents d WHERE
        (l.side='sale' AND d.sale_id=l.id) OR (l.side='purchase' AND d.purchase_id=l.id))))"
    )
    .scalar::<bool>()
    .await?
        == Some(true)
    {
        invalid!(status=>lang::get!("Reverse the linked transactions instead of cancelling the order."));
    }
    Ok(())
}

pub async fn summary(side: &str, id: u64, entity: u64) -> laravel::Result<Value> {
    let docs = db::query!(
        "SELECT coalesce(jsonb_agg(to_jsonb(d) ORDER BY d.id),'[]'::jsonb)::text FROM trade_documents d
        JOIN trade_lines l ON (l.side='sale' AND d.sale_id=l.id) OR (l.side='purchase' AND d.purchase_id=l.id)
        WHERE l.side={side} AND l.order_id={id}"
    )
    .scalar::<String>()
    .await?
    .unwrap_or_default();
    let documents: Value = serde_json::from_str(&docs)?;
    let movements = db::query!(
        "SELECT id,line_id,quantity FROM inventory_movements WHERE source={side} AND document_id={id} ORDER BY id"
    )
    .select_as::<(u64, u64, i64)>()
    .await?;
    let warning = if side == "sale" {
        db::query!(
            "SELECT COALESCE(e.credit_limit < (
          SELECT coalesce(sum((l.quantity-coalesce(d.billed,0))*coalesce((l.spec->>'total')::numeric/l.quantity,l.unit_price)+coalesce(d.balance,0)),0)
          FROM sales_orders o JOIN sales_order_items l ON l.sales_order_id=o.id
          LEFT JOIN LATERAL (SELECT sum(quantity) FILTER(WHERE kind='invoice') billed,
            sum(CASE WHEN kind='invoice' THEN net+tax ELSE -net-tax END) balance
            FROM trade_documents WHERE sale_id=l.id AND kind<>'return') d ON true
          WHERE o.entity_id=e.id AND (o.status IN ('confirmed','fulfilled') OR (o.id={id} AND o.status='draft'))
        )-coalesce((SELECT sum(amount) FROM treasury_vouchers v WHERE v.entity_id=e.id AND kind='receipt' AND reversed_by IS NULL),0),false) FROM entities e WHERE e.id={entity}"
        )
        .scalar::<bool>()
        .await?
        .unwrap_or(false)
    } else {
        false
    };
    let rate = db::query!("SELECT coalesce(tax_rate,0) FROM company_settings WHERE id=1")
        .scalar::<Decimal>()
        .await?;
    let offers = super::proposals::list(side, id).await?;
    let editor = order_lines::editor(side, id).await?;
    Ok(
        json!({ "documents":documents,"movements":movements,"warning":warning,"rate":rate,"offers":offers,"editor":editor }),
    )
}

#[laravel::input]
#[validate(authenticated)]
pub struct Document {
    batch: Option<String>,
    #[validate(required,one_of(["invoice","note","return"]))]
    kind: String,
    #[validate(required)]
    line_id: u64,
    #[validate(required, min_value(1), max_value(2147483647))]
    quantity: i64,
    #[validate(required, min_value(0))]
    expected: i64,
    original_id: Option<u64>,
    #[validate(max_length(250))]
    reason: Option<String>,
    #[validate(min_value(0), max_value(100), decimal(0, 3))]
    discount: Option<Decimal>,
    #[validate(min_value(0), max_value(9999999999.999), decimal(0, 3))]
    price: Option<Decimal>,
}

pub mod sales {
    use super::*;
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        order: SalesOrder,
        Valid(form): Valid<Document>,
    ) -> laravel::Result<Redirect> {
        save("sale", order.id, actor, form).await
    }
}
pub mod purchases {
    use super::*;
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        order: PurchaseOrder,
        Valid(form): Valid<Document>,
    ) -> laravel::Result<Redirect> {
        save("purchase", order.id, actor, form).await
    }
}

#[derive(db::FromRow)]
struct Line {
    inventory_item_id: u64,
    warehouse_id: u64,
    tag: Option<String>,
    quantity: i64,
    price: Decimal,
}

#[derive(db::FromRow)]
struct Amounts {
    price: Decimal,
    discount: Decimal,
    rate: Decimal,
    net: Decimal,
    tax: Decimal,
}

#[derive(serde::Deserialize)]
struct Batch {
    reference: Option<String>,
    date: laravel::time::civil::Date,
    rows: Vec<Selection>,
}
#[derive(serde::Deserialize)]
struct Selection {
    line: u64,
    qty: i64,
    expected: i64,
    taxes: Option<Vec<u64>>,
    price: Option<Decimal>,
    reason: Option<String>,
}

async fn save(side: &str, order: u64, user: User, form: Document) -> laravel::Result<Redirect> {
    let actor = user.id;
    let sale = side == "sale";
    let module = if sale { "sales" } else { "purchases" };
    db::transaction(async |_|{
        let entity=if sale{
            let locked=super::sales_orders::lock_order(order).await?;
            if !matches!(locked.status.as_str(),"confirmed"|"fulfilled"){invalid!(status=>lang::get!("Approve the order first."));}
            locked.entity_id
        }else{
            let locked=super::purchase_orders::lock_order(order).await?;
            if !matches!(locked.status.as_str(),"ordered"|"received"){invalid!(status=>lang::get!("Approve the order first."));}
            locked.entity_id
        };
        let today=super::posting::today().await?;
        let mut day=today;
        let mut reference=None;
        let mut rows=vec![];
        if let Some(raw)=&form.batch{
            let batch:Batch=taxes::decode(raw)?;
            if form.kind!="invoice"||batch.rows.is_empty()||batch.rows.len()>500||batch.date>today{invalid!(data=>lang::get!("Check the submitted details."));}
            day=batch.date;
            reference=batch.reference.map(|s|s.trim().to_owned()).filter(|s|!s.is_empty());
            if !sale&&reference.as_ref().is_none_or(|s|s.len()>100){invalid!(data=>lang::get!("Enter a unique supplier invoice reference."));}
            let mut seen=std::collections::BTreeSet::new();
            for r in batch.rows{
                if !seen.insert(r.line)||r.qty<=0||r.expected<0||r.qty>i64::from(i32::MAX)||r.reason.as_ref().is_some_and(|s|s.chars().count()>250)||r.price.as_ref().is_some_and(|p|*p<=Decimal::default()||p.round(3)!=*p||*p>Decimal::from(9999999999_i64)){
                    invalid!(data=>lang::get!("Check the submitted details."));
                }
                rows.push((Document{line_id:r.line,quantity:r.qty,expected:r.expected,kind:"invoice".into(),original_id:None,discount:None,price:r.price,reason:r.reason,batch:None},r.taxes));
            }
        }else{rows.push((form,None));}
        let (enabled,flat)=taxes::mode().await?;
        if rows[0].0.kind!="return"{
            db::query!("LOCK TABLE vat_periods IN ROW EXCLUSIVE MODE").statement().await?;
            if db::query!("SELECT EXISTS(SELECT 1 FROM vat_periods WHERE state IN ('review','closed') AND {day} BETWEEN starts AND ends)").scalar::<bool>().await?==Some(true){invalid!(data=>lang::get!("This VAT period is locked."));}
        }
        if rows[0].0.kind=="invoice"{
            db::query!("SELECT id FROM entities WHERE id={entity} FOR NO KEY UPDATE").scalar::<u64>().await?;
        }
        if !sale&&rows[0].0.kind=="invoice"&&((enabled&&reference.is_none())||db::query!("SELECT id FROM trade_documents WHERE entity_id={entity} AND lower(supplier_ref)=lower({reference}) AND purchase_id IS NOT NULL LIMIT 1").scalar::<u64>().await?.is_some()){
            invalid!(data=>lang::get!("Enter a unique supplier invoice reference."));
        }
        let taxes=taxes::catalog().await?;
        let can=user.permissions().await?.contains(if sale{"sales.tax_override"}else{"purchases.tax_override"});
        let mut header:Option<u64>=None;
        for (form,chosen) in rows{
        let lid=form.line_id;
        let line=db::query!("SELECT inventory_item_id,warehouse_id,tag,quantity,price FROM trade_lines WHERE side={side} AND order_id={order} AND id={lid}")
            .select_as::<Line>().await?.pop().ok_or_else(||laravel::abort(404))?;
        let sid=sale.then_some(lid);
        let pid=(!sale).then_some(lid);
        let kind=form.kind.as_str();
        let qty=form.quantity;
        let expected=form.expected;
        let original=form.original_id;
        let reason=form.reason.as_deref().map(str::trim).filter(|r|!r.is_empty());
        let item_id=line.inventory_item_id;
        let mut movement=None;
        let mut invoice=None;
        if (kind!="invoice" || form.price.as_ref().is_some_and(|p|p!=&line.price)) && reason.is_none(){
            invalid!(reason=>lang::get!("Document the reason for the difference or reversal."));
        }
        let mut details=vec![];
        let mut label=None;
        let mut class=if enabled{"detailed"}else if flat.is_some(){"flat"}else{"disabled"}.to_owned();
        let amounts=match kind{
            "invoice"=>{
                let billed=db::query!("SELECT coalesce(sum(quantity),0)::bigint FROM trade_documents WHERE kind='invoice' AND (sale_id={sid} OR purchase_id={pid})").scalar::<i64>().await?.unwrap_or_default();
                if billed!=form.expected || qty>line.quantity-billed || (sale && form.price.is_some()){
                    invalid!(quantity=>lang::get!("Check the remaining quantity."));
                }
                let price=form.price.unwrap_or(line.price);
                let raw=db::query!("SELECT spec::text FROM line_details WHERE side={side} AND id={lid} AND spec IS NOT NULL").scalar::<String>().await?;
                let from_order=raw.is_some();
                let mut spec=if let Some(raw)=raw{
                    let saved:Value=serde_json::from_str(&raw)?;
                    if saved["detailed"]==true&&!enabled{
                        invalid!(data=>lang::get!("Line taxes are disabled for this approved order."));
                    }
                    if form.discount.is_some_and(|d|d!=Decimal::default()){invalid!(data=>lang::get!("Check the discount."));}
                    taxes::decode::<Spec>(&raw)?
                }else{
                    let (code,description,taxes)=order_lines::defaults(side,item_id,entity).await?;
                    Spec{code,description,taxes,discount:form.discount.unwrap_or_default(),..Default::default()}
                };
                label=Some(format!("{} · {}",spec.code,spec.description).trim_start_matches(" · ").to_owned());
                let order_taxes=spec.taxes.clone();
                if let Some(ids)=chosen&&ids!=spec.taxes{
                    if !enabled||!can||reason.is_none(){invalid!(data=>lang::get!("Tax changes require permission and a reason."));}
                    AccessEvent::record(&format!("#{actor}"),"tax.invoice_override",&format!("{module}:{order}"),json!({"line":lid,"from":spec.taxes,"to":ids,"reason":reason})).await?;
                    spec.taxes=ids;
                }
                let parts=if enabled{order_lines::components(&taxes,&spec.taxes,side,day)?}else{vec![]};
                if enabled&&(!parts.iter().any(|v|v.category!="extra")||parts.iter().any(|v|v.category=="import")){
                    invalid!(data=>lang::get!("Select a supported VAT classification for every line."));
                }
                let gross=&price*Decimal::from(line.quantity);
                if gross==Decimal::default(){invalid!(data=>lang::get!("Check the discount."));}
                let value=spec.subtotal(&gross)-spec.share;
                if value<Decimal::default()||value>gross{invalid!(data=>lang::get!("Check the discount."));}
                let discount=((&gross-&value)*Decimal::from(100)/&gross).round(3);
                let (full,mut charges)=order_lines::calculate(&value,line.quantity,&parts)?;
                order_lines::record_selection(&mut charges,&taxes,&spec.taxes,|selected|{
                    if !order_taxes.contains(&selected) {"invoice"} else if from_order {"order"} else {"default"}
                });
                let net=order_lines::fraction(&full,billed,qty,line.quantity);
                let rate=if enabled{Decimal::default()}else{flat.clone().unwrap_or_default()};
                let mut tax=order_lines::fraction(&(&full*&rate/Decimal::from(100)).round(3),billed,qty,line.quantity);
                for c in &mut charges{
                    c.portion(billed,qty,line.quantity);
                    if c.category!="reverse"{tax+=&c.tax;}
                }
                details=charges;
                Amounts{price,discount,rate,net,tax}
            }
            "note"=>{
                invoice=original;
                db::query!("SELECT id FROM trade_documents WHERE id=(SELECT coalesce(header_id,id) FROM trade_documents WHERE id={original} AND (sale_id={sid} OR purchase_id={pid})) FOR UPDATE").scalar::<u64>().await?;
                let Some((count,raw,classification,product))=db::query!("SELECT quantity,coalesce(breakdown,'[]'::jsonb)::text,classification,product FROM trade_documents WHERE id={original} AND kind='invoice'").select_as::<(i64,String,String,String)>().await?.pop() else{invalid!(quantity=>lang::get!("Check the remaining quantity."));};
                if expected>count||qty>count-expected{invalid!(quantity=>lang::get!("Check the remaining quantity."));}
                details=serde_json::from_str::<Vec<Charge>>(&raw)?;
                for c in &mut details{c.portion(expected,qty,count);}
                class=classification;
                label=Some(product);
                let row=db::query!("WITH v AS (SELECT d.*,coalesce((SELECT sum(r.quantity) FROM trade_documents r WHERE r.original_id=d.id),0) used FROM trade_documents d
                    WHERE d.id={original} AND d.kind='invoice' AND (d.sale_id={sid} OR d.purchase_id={pid}))
                    SELECT price,discount,rate,round(net*(used+{qty})/quantity,3)-round(net*used/quantity,3) net,
                    round(tax*(used+{qty})/quantity,3)-round(tax*used/quantity,3) tax FROM v WHERE used={expected} AND used+{qty}<=quantity").select_as::<Amounts>().await?.pop();
                let Some(mut amounts)=row else{invalid!(quantity=>lang::get!("Check the remaining quantity."));};
                if !details.is_empty(){amounts.tax=details.iter().filter(|c|c.category!="reverse").map(|c|c.tax.clone()).sum();}
                amounts
            }
            _=>{
                movement=original;
                let cost=db::query!("SELECT unit_cost FROM inventory_movements m WHERE id={original} AND source={side} AND document_id={order} AND line_id={lid}
                    AND unit_cost IS NOT NULL AND quantity::numeric>={expected}::numeric+{qty} AND {expected}=(SELECT coalesce(sum(quantity),0) FROM trade_documents WHERE movement_id=m.id)").scalar::<Decimal>().await?;
                let Some(cost)=cost else{invalid!(quantity=>lang::get!("Check the remaining quantity."));};
                Amounts{price:cost,discount:Decimal::default(),rate:Decimal::default(),net:Decimal::default(),tax:Decimal::default()}
            }
        };
        let Amounts{price,discount,rate,net,tax}=amounts;
        let public_price=if kind=="return"{Decimal::default()}else{price.clone()};
        let raw=json!(details).to_string();
        let supplier_ref=if !sale&&header.is_none(){reference.as_deref()}else{None};
        let doc=db::query!("INSERT INTO trade_documents(sale_id,purchase_id,entity_id,kind,original_id,movement_id,quantity,price,discount,rate,net,tax,reason,due,party,company,product,actor_id,breakdown,classification,tax_date,header_id,supplier_ref)
            SELECT {sid},{pid},{entity},{kind},{invoice},{movement},{qty},{public_price},{discount},{rate},{net},{tax},{reason},
            (now() AT TIME ZONE 'Asia/Muscat')::date+CASE WHEN {kind}='invoice' THEN coalesce((SELECT terms FROM sales_orders WHERE {sale} AND id={order} UNION ALL SELECT terms FROM purchase_orders WHERE NOT {sale} AND id={order}),e.payment_days,0) ELSE 0 END,
            concat_ws(' · ',e.name,e.code,e.tax_number,e.address),concat_ws(' · ',c.name,c.tax_number),coalesce({label},concat_ws(' · ',i.name,i.sku,i.unit)),{actor},{raw}::text::jsonb,{class},{day},{header},{supplier_ref}
            FROM entities e,company_settings c,inventory_items i WHERE e.id={entity} AND c.id=1 AND i.id={item_id} RETURNING id").scalar::<u64>().await?.ok_or_else(||laravel::abort(404))?;
        if kind=="invoice"&&header.is_none(){
            header=Some(doc);
            db::query!("UPDATE trade_documents SET header_id=id WHERE id={doc}").update().await?;
        }
        if kind=="return"{
            let mut item=super::inventory_movements::lock_item(item_id).await?;
            stock::apply(&mut item,Movement{actor,wh:line.warehouse_id,tag:line.tag.as_deref().unwrap_or(""),expires:None,
                delta:if sale{qty}else{-qty},source:if sale{"sale_return"}else{"purchase_return"},document:Some(doc),line:Some(lid),
                note:form.reason.clone(),cost:Some(price)}).await?;
        }else{
            super::posting::invoice(doc,actor).await?;
        }
        AccessEvent::record(&format!("#{actor}"),"trade.created",&format!("{module}:{order}"),json!({"document":doc,"kind":kind,"quantity":qty,"line":lid,"original":original,"header":header})).await?;
        }
        Ok(())
    }).await?;
    Ok(Redirect::to(format!("/{module}/{order}")))
}
