use super::{
    stock,
    taxes::{self, Tax},
};
use crate::models::{AccessEvent, InventoryItem, User};
use laravel::{db, lang, numeric::Decimal as D, time::civil::Date, validation::invalid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize, Serialize, Clone, Default)]
pub struct Spec {
    pub description: String,
    #[serde(default)]
    pub code: String,
    pub taxes: Vec<u64>,
    pub discount: D,
    pub fixed: bool,
    #[serde(default)]
    pub share: D,
    pub reason: String,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub pack: bool,
}
#[derive(Deserialize)]
struct Edit {
    id: Option<u64>,
    item: u64,
    warehouse: u64,
    qty: D,
    price: D,
    tag: String,
    expires: Option<Date>,
    expenses: D,
    spec: Spec,
}
#[derive(Serialize, Deserialize)]
struct Installment {
    due: Date,
    percent: D,
}

#[derive(Deserialize)]
struct Draft {
    revision: String,
    key: String,
    terms: Option<i32>,
    agreed_due: Option<Date>,
    #[serde(default)]
    installments: Vec<Installment>,
    rebate: D,
    rows: Vec<Edit>,
}

// The issuing branch is taken from the submitted warehouses at creation time.
pub(super) async fn numbering_branch(data: Option<&str>) -> laravel::Result<u64> {
    if let Some(raw) = data {
        let draft = taxes::decode::<Draft>(raw)?;
        let warehouses = draft.rows.iter().map(|r| r.warehouse).collect::<BTreeSet<_>>();
        if warehouses.last().is_some_and(|&id| i64::try_from(id).is_ok()) && draft.rows.len() <= 500 {
            let ids = json!(warehouses).to_string();
            let branches = db::query!(
                "SELECT branch_id FROM warehouses WHERE id IN (
                    SELECT value::bigint FROM jsonb_array_elements_text({ids}::text::jsonb)
                ) ORDER BY id FOR SHARE"
            )
            .select_as::<u64>()
            .await?;
            if let Some(&first) = branches.first()
                && branches.len() == warehouses.len()
                && branches.iter().all(|b| *b == first)
            {
                return Ok(first);
            }
        }
    }
    invalid!(order_number=>lang::get!("A branch-numbered order must use a single branch."));
}

pub async fn revision(side: &str, id: u64) -> laravel::Result<String> {
    Ok(db::query!("SELECT concat((SELECT xmin::text FROM sales_orders WHERE {side}='sale' AND id={id}),
       (SELECT xmin::text FROM purchase_orders WHERE {side}='purchase' AND id={id}),':',
       (SELECT string_agg(id::text||'-'||xmin::text,',' ORDER BY id) FROM sales_order_items WHERE {side}='sale' AND sales_order_id={id}),
       (SELECT string_agg(id::text||'-'||xmin::text,',' ORDER BY id) FROM purchase_order_items WHERE {side}='purchase' AND purchase_order_id={id}))")
       .scalar::<String>().await?.unwrap_or_default())
}

pub async fn editor(side: &str, id: u64) -> laravel::Result<Value> {
    let sale = side == "sale";
    let revision = revision(side, id).await?;
    let items=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id',i.id,'name',i.name,'unit',i.unit,'sku',i.sku,'barcode',i.barcode,
        'pack',i.pack_unit,'factor',i.pack_size,'pack_barcode',p.pack_barcode,'tracking',i.tracking,
        'description',CASE WHEN {sale} THEN p.sale ELSE p.purchase END,'code',CASE WHEN NOT {sale} THEN p.code END,
        'taxes',coalesce(CASE WHEN {sale} THEN p.sales ELSE p.purchases END,'[]'::jsonb),
        'vendors',CASE WHEN NOT {sale} THEN ARRAY(SELECT v FROM vendor_items v WHERE v.item=i.id) END) ORDER BY i.name),'[]'::jsonb)::text
        FROM inventory_items i LEFT JOIN material_profiles p ON i.id=p.item").scalar::<String>().await?.unwrap_or_default();
    let suggestion = super::policies::value("lot_suggestion", None).await?;
    let balances = if sale {
        db::query!("SELECT b.item_id,b.warehouse_id,b.tag,b.available FROM stock_availability b
        WHERE b.available>0 ORDER BY b.item_id,b.warehouse_id,
        CASE WHEN {suggestion}='expiry' THEN b.expires END NULLS LAST,
        CASE WHEN {suggestion}='oldest' THEN (SELECT m.id FROM inventory_movements m WHERE m.inventory_item_id=b.item_id
          AND m.warehouse_id=b.warehouse_id AND m.tag=b.tag AND m.kind='in' ORDER BY m.id LIMIT 1) END NULLS LAST,b.tag")
        .select_as::<(u64,u64,String,i64)>().await?
    } else {
        vec![]
    };
    let rows=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id',l.id,'item',l.inventory_item_id,'warehouse',l.warehouse_id,'qty',l.quantity::text,'price',l.price::text,
      'tag',coalesce(l.tag,''),'expires',d.expires,'expenses',d.expenses::text,'spec',d.spec) ORDER BY l.id),'[]'::jsonb)::text FROM trade_lines l JOIN line_details d USING(side,id) WHERE l.side={side} AND l.order_id={id}").scalar::<String>().await?.unwrap_or_default();
    let (terms,rebate,agreed_due,plan)=db::query!("SELECT terms,rebate,agreed_due,installments::text FROM sales_orders WHERE {sale} AND id={id} UNION ALL SELECT terms,rebate,agreed_due,installments::text FROM purchase_orders WHERE NOT {sale} AND id={id}").select_as::<(Option<i32>,D,Option<Date>,String)>().await?.pop().unwrap_or_default();
    let installments = if plan.is_empty() {
        json!([])
    } else {
        serde_json::from_str::<Value>(&plan)?
    };
    let (enabled, legacy) = taxes::mode().await?;
    let issue = taxes::issue_rules(sale, id).await?;
    let selection = taxes::selection_settings(sale).await?;
    let taxes = taxes::catalog()
        .await?
        .into_iter()
        .filter(|v| v.side == side || v.side == "internal")
        .collect::<Vec<_>>();
    let maps = taxes::mappings()
        .await?
        .into_iter()
        .filter(|(_, source, _, _)| taxes.iter().any(|v| v.id == *source))
        .collect::<Vec<_>>();
    Ok(
        json!({"issue":issue,"selection":selection,"revision":revision,"terms":terms,"agreed_due":agreed_due,"installments":installments,"rebate":rebate.to_string(),"items":serde_json::from_str::<Value>(&items)?,"rows":serde_json::from_str::<Value>(&rows)?,
      "suggestion":suggestion,"balances":balances,"warehouses":stock::warehouses().await?,"maps":maps,"enabled":enabled,"legacy":legacy,"taxes":taxes,"today":super::posting::today().await?}),
    )
}

fn money(d: &D) -> bool {
    *d >= D::default() && *d <= D::from(9999999999_i64) && d.round(3) == *d
}

pub fn components<'a>(all: &'a [Tax], ids: &[u64], side: &str, day: Date) -> laravel::Result<Vec<&'a Tax>> {
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for id in ids {
        let Some(t) = all
            .iter()
            .find(|v| v.id == *id && v.side == side && v.scope != "services" && v.live(day))
        else {
            invalid!(data=>lang::get!("Check the selected taxes."));
        };
        for child in if t.method == "group" {
            t.children.as_slice()
        } else {
            std::slice::from_ref(id)
        } {
            let Some(v) = all.iter().find(|x| {
                x.id == *child
                    && x.live(day)
                    && x.scope != "services"
                    && (x.side == side || x.side == "internal")
                    && x.method != "group"
            }) else {
                invalid!(data=>lang::get!("Check the selected taxes."));
            };
            if !seen.insert(v.id) {
                invalid!(data=>lang::get!("Check the selected taxes."));
            }
            out.push(v);
        }
    }
    if out.len() > 12 || out.iter().filter(|x| x.category != "extra").count() > 1 {
        invalid!(data=>lang::get!("Check the selected taxes."));
    }
    out.sort_by_key(|v| (v.position, v.id));
    Ok(out)
}

pub async fn defaults(side: &str, item: u64, party: u64) -> laravel::Result<(String, String, Vec<u64>)> {
    let (code, description, taxes, _) = item_defaults(side, item, party).await?;
    Ok((code, description, taxes))
}

async fn item_defaults(side: &str, item: u64, party: u64) -> laravel::Result<(String, String, Vec<u64>, Vec<u64>)> {
    let sale = side == "sale";
    let (code,description,ids,original)=db::query!("SELECT coalesce(CASE WHEN NOT {sale} THEN coalesce(v.code,nullif(p.code,'')) END,i.sku,''),
        coalesce(nullif(CASE WHEN {sale} THEN p.sale ELSE coalesce(nullif(v.description,''),p.purchase) END,''),i.name),
        (SELECT coalesce(jsonb_agg(coalesce(m.replacement,k::bigint) ORDER BY n),'[]'::jsonb)::text FROM jsonb_array_elements_text(CASE WHEN {sale} THEN p.sales ELSE p.purchases END) WITH ORDINALITY a(k,n) LEFT JOIN tax_maps m ON m.source=k::bigint AND m.party={party}),
        coalesce(CASE WHEN {sale} THEN p.sales ELSE p.purchases END,'[]'::jsonb)::text
        FROM inventory_items i LEFT JOIN material_profiles p ON p.item=i.id LEFT JOIN vendor_items v ON v.item=i.id AND v.vendor={party} WHERE i.id={item}")
        .select_as::<(String,String,String,String)>().await?.pop().ok_or_else(||laravel::abort(422))?;
    Ok((
        code,
        description,
        serde_json::from_str(&ids)?,
        serde_json::from_str(&original)?,
    ))
}

pub struct Order<'a> {
    pub side: &'a str,
    pub id: u64,
    pub party: u64,
    pub date: Date,
    pub actor: &'a User,
    pub creating: bool,
}
pub async fn legacy(side: &str, id: u64) -> laravel::Result<()> {
    if taxes::mode().await?.0||db::query!("SELECT EXISTS(SELECT 1 FROM trade_lines l JOIN line_details d USING(side,id) WHERE l.side={side} AND l.order_id={id} AND d.spec IS NOT NULL)").scalar::<bool>().await?==Some(true){
        invalid!(data=>lang::get!("Use the order editor to change lines."));
    }
    Ok(())
}
pub async fn save(order: Order<'_>, data: Option<String>) -> laravel::Result<()> {
    let Some(raw) = data else {
        return legacy(order.side, order.id).await;
    };
    let Order {
        side,
        id,
        party,
        date,
        actor,
        creating,
    } = order;
    let sale = side == "sale";
    let Draft {
        revision: expected,
        key,
        terms,
        agreed_due,
        installments,
        rebate,
        mut rows,
    } = taxes::decode(&raw)?;
    if !installments.is_empty()
        && (terms.is_some()
            || agreed_due.is_some()
            || !(2..=120).contains(&installments.len())
            || installments.iter().any(|r| {
                r.due < date || r.percent <= D::default() || r.percent > D::from(100) || r.percent.round(3) != r.percent
            })
            || installments.windows(2).any(|r| r[0].due >= r[1].due)
            || installments.iter().map(|r| r.percent.clone()).sum::<D>() != D::from(100))
    {
        invalid!(data=>lang::get!("Use increasing installment dates from the order date and positive percentages totaling 100%."));
    }
    let plan = serde_json::to_string(&installments)?;
    if rows.len() > 500
        || !money(&rebate)
        || agreed_due.is_some_and(|d| d < date || terms.is_some())
        || terms.is_some_and(|d| !(0..=3650).contains(&d))
        || key.is_empty()
        || key.len() > 80
    {
        invalid!(data=>lang::get!("Check the submitted details."));
    }
    if !creating && revision(side, id).await? != expected {
        invalid!(data=>lang::get!("Order changed. Reload before saving."));
    }
    if creating {
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE")
            .scalar::<u64>()
            .await?;
        if db::query!("SELECT EXISTS(SELECT 1 FROM sales_orders WHERE request_key={key} UNION ALL SELECT 1 FROM purchase_orders WHERE request_key={key})").scalar::<bool>().await?==Some(true){invalid!(data=>lang::get!("Order changed. Reload before saving."));}
    }
    let key = creating.then_some(key);
    if sale {
        db::query!("UPDATE sales_orders SET request_key=coalesce({key},request_key),terms={terms},agreed_due={agreed_due},installments={plan}::text::jsonb,rebate={rebate} WHERE id={id}").update().await?;
    } else {
        db::query!("UPDATE purchase_orders SET request_key=coalesce({key},request_key),terms={terms},agreed_due={agreed_due},installments={plan}::text::jsonb,rebate={rebate} WHERE id={id}").update().await?;
    }
    let can = actor.permissions().await?.contains(if sale {
        "sales.tax_override"
    } else {
        "purchases.tax_override"
    });
    let (enabled, legacy) = taxes::mode().await?;
    let selection = super::policies::value(taxes::selection_key(sale), Some(party)).await?;
    let all = taxes::catalog().await?;
    let mut old =
        db::query!("SELECT d.id,coalesce(d.spec||jsonb_build_object('prior_context',
                jsonb_build_object('item',l.inventory_item_id,'party',o.entity_id,'date',o.order_date)),'null'::jsonb)::text
            FROM line_details d JOIN trade_lines l USING(side,id)
            CROSS JOIN (SELECT entity_id,order_date FROM sales_orders WHERE {sale} AND id={id}
                UNION ALL SELECT entity_id,order_date FROM purchase_orders WHERE NOT {sale} AND id={id}) o
            WHERE d.side={side} AND d.parent={id}")
            .select_as::<(u64, String)>()
            .await?
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>();
    let mut total = D::default();
    let mut values = vec![];
    for r in &mut rows {
        let item = InventoryItem::find_or_fail(r.item).await?;
        let previous = r.id.and_then(|k| old.remove(&k));
        if r.id.is_some() && previous.is_none()
            || !money(&r.price)
            || r.price == D::default()
            || !money(&r.expenses)
            || !money(&r.spec.discount)
            || r.spec.taxes.len() > 12
            || r.spec.reason.len() > 1000
            || r.spec.description.len() > 4000
            || r.tag.len() > 100
            || r.qty.round(6) != r.qty
            || r.spec.pack && item.pack_unit.is_none()
        {
            invalid!(data=>lang::get!("Check the submitted details."));
        }
        let qty = stock::base_units(&item, &r.qty, r.spec.pack)?;
        r.qty = D::from(qty);
        r.tag = r.tag.trim().to_owned();
        stock::validate(&item, r.warehouse, &r.tag, qty).await?;
        if !sale && item.tracking == "batch" && r.expires.is_none() {
            invalid!(data=>lang::get!("Check the batch expiry date."));
        }
        let (code, description, ids, original) = item_defaults(side, r.item, party).await?;
        r.spec.code = code;
        if r.spec.description.trim().is_empty() {
            r.spec.description = description;
        }
        if enabled && selection == "automatic" && r.spec.taxes != ids {
            invalid!(data=>lang::get!("Automatic tax selection is locked."));
        }
        r.spec.manual = r.spec.taxes != ids || enabled && selection == "manual";
        if r.spec.manual && (!can || r.spec.reason.trim().is_empty()) {
            invalid!(data=>lang::get!("Tax changes require permission and a reason."));
        }
        if enabled || r.spec.manual {
            let parts = components(&all, &r.spec.taxes, side, date)?;
            if enabled && selection == "manual" && !parts.iter().any(|t| t.category != "extra") {
                invalid!(data=>lang::get!("Select a VAT classification manually and give the reason."));
            }
        }
        let gross = &r.qty * &r.price;
        if !r.spec.fixed && r.spec.discount > D::from(100) || r.spec.fixed && r.spec.discount > gross {
            invalid!(data=>lang::get!("Check the discount."));
        }
        let value = r.spec.subtotal(&gross);
        total += &value;
        let previous = previous.map(|s| serde_json::from_str::<Value>(&s)).transpose()?;
        values.push((value, ids, original, previous));
    }
    if rebate > total {
        invalid!(data=>lang::get!("Check the discount."));
    }
    let mut running = D::default();
    let mut used = D::default();
    for (mut r, (value, defaults, original, previous)) in rows.into_iter().zip(values) {
        running += &value;
        let allocated = if total == D::default() {
            D::default()
        } else {
            (&running * &rebate / &total).round(3)
        };
        r.spec.share = &allocated - &used;
        used = allocated;
        let lid = r.id;
        let item = r.item;
        let qty = r.qty.to_string().parse::<i64>().map_err(|_| laravel::abort(422))?;
        let parts = if enabled {
            components(&all, &r.spec.taxes, side, date)?
        } else {
            vec![]
        };
        let (net, mut charges) = calculate(&(value - &r.spec.share), qty, &parts)?;
        record_selection(&mut charges, &all, &r.spec.taxes, |selected| {
            if enabled && selection == "manual" {
                return "manual";
            }
            match defaults.iter().position(|id| *id == selected) {
                Some(index) if original.get(index) != Some(&selected) => "party",
                Some(_) => "item",
                None => "manual",
            }
        });
        let tax: D = if enabled {
            charges
                .iter()
                .filter(|v| v.category != "reverse")
                .map(|v| v.tax.clone())
                .sum()
        } else {
            (&net * legacy.clone().unwrap_or_default() / D::from(100)).round(3)
        };
        let mut snapshot = json!(r.spec);
        snapshot["net"] = json!(net.to_string());
        snapshot["tax"] = json!(tax.to_string());
        snapshot["total"] = json!((&net + &tax).to_string());
        snapshot["charges"] = json!(charges);
        snapshot["detailed"] = json!(enabled);
        snapshot["tax_selection"] = json!(selection);
        snapshot["legacy"] = json!(legacy);
        let spec = snapshot.to_string();
        let price = r.price;
        let wh = r.warehouse;
        let tag = (!r.tag.is_empty()).then_some(r.tag);
        let exp = r.expires;
        let expenses = r.expenses;
        let saved=match (sale,lid){
            (true,None)=>db::query!("INSERT INTO sales_order_items(sales_order_id,inventory_item_id,quantity,unit_price,warehouse_id,tag,spec,created_at,updated_at) VALUES({id},{item},{qty},{price},{wh},{tag},{spec}::text::jsonb,now(),now()) RETURNING id").scalar::<u64>().await?,
            (false,None)=>db::query!("INSERT INTO purchase_order_items(purchase_order_id,inventory_item_id,quantity,unit_cost,warehouse_id,tag,expires,expenses,spec,created_at,updated_at) VALUES({id},{item},{qty},{price},{wh},{tag},{exp},{expenses},{spec}::text::jsonb,now(),now()) RETURNING id").scalar::<u64>().await?,
            (true,Some(k))=>db::query!("UPDATE sales_order_items SET inventory_item_id={item},quantity={qty},unit_price={price},warehouse_id={wh},tag={tag},spec={spec}::text::jsonb,updated_at=now() WHERE id={k} AND sales_order_id={id} RETURNING id").scalar::<u64>().await?,
            (false,Some(k))=>db::query!("UPDATE purchase_order_items SET inventory_item_id={item},quantity={qty},unit_cost={price},warehouse_id={wh},tag={tag},expires={exp},expenses={expenses},spec={spec}::text::jsonb,updated_at=now() WHERE id={k} AND purchase_order_id={id} RETURNING id").scalar::<u64>().await?,
        };
        let before = previous
            .as_ref()
            .and_then(|v| v.get("taxes"))
            .cloned()
            .unwrap_or_else(|| json!(defaults));
        let was_manual = previous.as_ref().is_some_and(|v| v["manual"] == true);
        let context = json!({"item":item,"party":party,"date":date});
        let prior_context = previous.as_ref().and_then(|v| v.get("prior_context"));
        let changed_context = prior_context.is_some_and(|v| v != &context);
        if was_manual && (changed_context || before != json!(r.spec.taxes)) && r.spec.reason.trim().is_empty() {
            invalid!(data=>lang::get!("Tax changes require permission and a reason."));
        }
        if (r.spec.manual || was_manual)
            && (changed_context
                || before != json!(r.spec.taxes)
                || previous
                    .as_ref()
                    .is_none_or(|v| v["reason"] != r.spec.reason || v["manual"] != r.spec.manual))
        {
            AccessEvent::record(&format!("#{}",actor.id),"tax.override",&format!("{side}:{id}"),json!({"line":saved,"before_context":prior_context,"context":context,"from":before,"taxes":r.spec.taxes,"defaults":defaults,"reason":r.spec.reason,"previous_reason":previous.as_ref().and_then(|v|v.get("reason")),"manual":r.spec.manual})).await?;
        }
    }
    for k in old.into_keys() {
        if sale {
            db::query!("DELETE FROM sales_order_items WHERE id={k} AND sales_order_id={id}")
                .delete()
                .await?;
        } else {
            db::query!("DELETE FROM purchase_order_items WHERE id={k} AND purchase_order_id={id}")
                .delete()
                .await?;
        }
    }
    Ok(())
}

pub async fn totals(side: &str) -> laravel::Result<std::collections::HashMap<u64, D>> {
    Ok(db::query!(
        "SELECT id,(spec->>'total')::numeric FROM line_details WHERE side={side} AND spec->>'total' IS NOT NULL"
    )
    .select_as::<(u64, D)>()
    .await?
    .into_iter()
    .collect())
}

pub async fn check_approval(side: &str, id: u64, day: Date) -> laravel::Result<()> {
    let (enabled, flat) = taxes::mode().await?;
    let sale = side == "sale";
    db::query!("LOCK TABLE operating_policies IN SHARE MODE")
        .statement()
        .await?;
    let party=db::query!("SELECT entity_id FROM sales_orders WHERE {sale} AND id={id} UNION ALL SELECT entity_id FROM purchase_orders WHERE NOT {sale} AND id={id}").scalar::<u64>().await?;
    let selection = super::policies::value(taxes::selection_key(sale), party).await?;
    let rows = db::query!(
        "SELECT coalesce(d.spec,jsonb_build_object())::text,l.inventory_item_id FROM line_details d JOIN trade_lines l USING(side,id) WHERE d.side={side} AND d.parent={id}"
    )
    .select_as::<(String,u64)>()
    .await?;
    let all = taxes::catalog().await?;
    for (raw, item) in rows {
        let value: Value = serde_json::from_str(&raw)?;
        if (value["detailed"].as_bool().unwrap_or(false) != enabled)
            || (value.get("legacy").is_some() && value["legacy"] != json!(flat))
        {
            invalid!(status=>lang::get!("Use the order editor to change lines."));
        }
        if enabled {
            let spec: Spec = taxes::decode(&raw)?;
            if value["tax_selection"].as_str().unwrap_or("flexible") != selection
                || selection == "automatic"
                    && defaults(side, item, party.ok_or_else(|| laravel::abort(404))?).await?.2 != spec.taxes
            {
                invalid!(status=>lang::get!("Use the order editor to change lines."));
            }
            components(&all, &spec.taxes, side, day)?;
        }
    }
    Ok(())
}

impl Spec {
    pub fn subtotal(&self, gross: &D) -> D {
        if self.fixed {
            gross - &self.discount
        } else {
            (gross * (D::from(100) - &self.discount) / D::from(100)).round(3)
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Charge {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<Selection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<Date>,
    pub code: String,
    pub label: String,
    pub bucket: String,
    pub category: String,
    pub box_id: String,
    pub refund_box: String,
    pub amount: D,
    pub method: String,
    pub included: bool,
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub compound: bool,
    #[serde(default)]
    pub recover: D,
    pub base: D,
    pub tax: D,
    pub deductible: D,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Selection {
    pub id: u64,
    pub code: String,
    pub source: String,
}

// Resolve group membership while the dated catalog is still available. Notes
// carry this snapshot forward, including after a code has been archived.
pub fn record_selection(charges: &mut [Charge], catalog: &[Tax], ids: &[u64], source: impl Fn(u64) -> &'static str) {
    for choice in catalog.iter().filter(|x| ids.contains(&x.id)) {
        for charge in charges
            .iter_mut()
            .filter(|c| c.id == choice.id || (choice.method == "group" && choice.children.contains(&c.id)))
        {
            charge.selection = Some(Selection {
                id: choice.id,
                code: choice.code.clone(),
                source: source(choice.id).to_owned(),
            });
        }
    }
}

pub fn fraction(amount: &D, used: i64, qty: i64, total: i64) -> D {
    (amount * D::from(used + qty) / D::from(total)).round(3) - (amount * D::from(used) / D::from(total)).round(3)
}

impl Charge {
    pub fn portion(&mut self, used: i64, qty: i64, total: i64) {
        self.base = fraction(&self.base, used, qty, total);
        // Apportion the recoverable amount against rounded tax so it cannot exceed this instalment.
        if self.tax > D::default() {
            let recovery = |units| (&self.deductible * fraction(&self.tax, 0, units, total) / &self.tax).round(3);
            self.deductible = recovery(used + qty) - recovery(used);
        }
        self.tax = fraction(&self.tax, used, qty, total);
    }
}

// Express each tax as a * net + b to remove included fixed and cascading taxes together.
pub fn calculate(value: &D, quantity: i64, parts: &[&Tax]) -> laravel::Result<(D, Vec<Charge>)> {
    let mut a = D::from(1);
    let mut b = D::default();
    let mut scale = a.clone();
    let mut offset = b.clone();
    let mut factors = vec![];
    for x in parts {
        let (m, c) = if x.method == "fixed" {
            (D::default(), D::from(quantity) * &x.amount)
        } else {
            (&a * &x.amount / D::from(100), &b * &x.amount / D::from(100))
        };
        factors.push((a.clone(), b.clone(), m.clone(), c.clone()));
        if x.compound {
            a += &m;
            b += &c;
        }
        if x.included {
            scale += m;
            offset += c;
        }
    }
    if *value < offset {
        invalid!(data=>lang::get!("Check the discount."));
    }
    let base = (value - offset) / scale;
    let mut net = value.clone();
    let mut charges = vec![];
    for (x, (a, b, m, c)) in parts.iter().zip(factors) {
        let tax = (&base * m + c).round(3);
        if x.included {
            net -= &tax;
        }
        charges.push(Charge {
            id: x.id,
            selection: None,
            starts: Some(x.starts),
            ends: x.ends,
            code: x.code.clone(),
            label: x.label.clone(),
            bucket: x.bucket.clone(),
            category: x.category.clone(),
            box_id: x.box_id.clone(),
            refund_box: x.refund_box.clone(),
            amount: x.amount.clone(),
            method: x.method.clone(),
            included: x.included,
            position: x.position,
            compound: x.compound,
            recover: x.recover.clone(),
            base: (&base * a + b).round(3),
            deductible: (&tax * &x.recover / D::from(100)).round(3),
            tax,
        });
    }
    if net < D::default() {
        invalid!(data=>lang::get!("Check the discount."));
    }
    Ok((net, charges))
}
