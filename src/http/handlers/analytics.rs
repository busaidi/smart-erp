use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

#[laravel::query]
pub struct Filter {
    from: Option<Date>,
    to: Option<Date>,
    branch: Option<u64>,
    warehouse: Option<u64>,
    party: Option<u64>,
    page: Option<u32>,
    export: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    let Filter {
        from,
        to,
        branch,
        warehouse,
        party,
        page,
        export,
    } = filter;
    let today = super::posting::today().await?;
    let to = to.unwrap_or(today);
    let from = from.unwrap_or(to);
    laravel::abort_if(
        from > to || to > today || !matches!(export.as_deref(), None | Some("xlsx" | "print")),
        422,
    )?;
    let costs = user.permissions().await?.contains("reports.costs");
    let page = page.unwrap_or(1).max(1);
    let offset = if export.is_some() { 0 } else { i64::from(page - 1) * 50 };
    let size = if export.is_some() { 50001_i64 } else { 50 };
    let global = branch.is_none() && warehouse.is_none();
    let raw=db::transaction(async |_|{
    db::query!("SET LOCAL jit=off").statement().await?;
    db::query!("WITH locations AS (
      SELECT id FROM warehouses WHERE id=coalesce({warehouse},id) AND branch_id=coalesce({branch},branch_id)),
    periods AS (SELECT {from}::date start_day,{to}::date end_day,{from}::date-({to}::date-{from}::date+1) prior),
    moves AS MATERIALIZED (
      SELECT m.id,m.inventory_item_id item,m.line_id,m.source,(m.created_at AT TIME ZONE 'UTC' AT TIME ZONE 'Asia/Muscat')::date AS day,
      CASE WHEN m.kind='in' THEN m.quantity ELSE -m.quantity END qty
      FROM inventory_movements m JOIN locations w ON w.id=m.warehouse_id),
    sales AS MATERIALIZED (
      SELECT l.id,l.inventory_item_id item,coalesce((l.spec->>'net')::numeric/l.quantity,l.unit_price) unit_price,o.entity_id,o.order_number FROM sales_order_items l
      JOIN sales_orders o ON o.id=l.sales_order_id JOIN locations w ON w.id=l.warehouse_id
      WHERE o.entity_id=coalesce({party},o.entity_id)),
    ledger AS (
      SELECT j.entry_date AS day,j.id,p.purpose,l.credit-l.debit amount,s.item,s.entity_id
      FROM journal_entry_lines l JOIN journal_entries j ON j.id=l.journal_entry_id
      JOIN posting_accounts p ON p.account_id=l.account_id AND p.purpose IN ('sales','cost')
      LEFT JOIN journal_sources src ON src.journal_id=j.id
      LEFT JOIN trade_documents d ON src.source_kind='document' AND d.id=src.source_id
      LEFT JOIN inventory_movements m ON src.source_kind='movement' AND m.id=src.source_id AND m.source IN ('sale','sale_return')
      LEFT JOIN sales s ON s.id=coalesce(d.sale_id,m.line_id)
      WHERE j.status='posted' AND (({global} AND {party}::bigint IS NULL) OR s.id IS NOT NULL)),
    cash AS (
      SELECT v.reference,v.kind,x.day,x.sign*CASE WHEN v.kind='receipt' THEN v.amount ELSE -v.amount END amount
      FROM treasury_vouchers v CROSS JOIN LATERAL (VALUES(v.entry_date,1),(v.reversed_on,-1)) x(day,sign)
      WHERE {global} AND v.kind<>'transfer' AND ({party}::bigint IS NULL OR v.entity_id={party})),
    events AS (
      SELECT 'delivery' metric,s.order_number label,m.day,round(-m.qty*s.unit_price,3) amount
      FROM moves m JOIN sales s ON s.id=m.line_id WHERE m.source IN ('sale','sale_return')
      UNION ALL SELECT 'revenue','#'||id,day,amount FROM ledger WHERE purpose='sales'
      UNION ALL SELECT 'receipt',reference,day,amount FROM cash WHERE kind='receipt'
      UNION ALL SELECT 'cash',reference,day,amount FROM cash
      UNION ALL SELECT 'product',coalesce(i.name||' #'||i.id,'—'),l.day,l.amount FROM ledger l LEFT JOIN inventory_items i ON i.id=l.item WHERE {costs}
      UNION ALL SELECT 'customer',coalesce(e.name||' #'||e.id,'—'),l.day,l.amount FROM ledger l LEFT JOIN entities e ON e.id=l.entity_id WHERE {costs}),
    summary AS (
      SELECT metric,label,coalesce(sum(amount) FILTER(WHERE day>=start_day),0) amount,
      coalesce(sum(amount) FILTER(WHERE day<start_day),0) previous FROM events,periods WHERE day BETWEEN prior AND end_day GROUP BY 1,2),
    levels AS (
      SELECT item_id,sum(quantity) ending FROM stock_balances JOIN locations ON locations.id=warehouse_id GROUP BY 1),
    rotation AS (
      SELECT i.name||' #'||i.id label,
        b.ending-coalesce(sum(m.qty) FILTER(WHERE m.day>=start_day),0) opening,
        b.ending-coalesce(sum(m.qty) FILTER(WHERE m.day>end_day),0) closing,
        coalesce(-sum(m.qty) FILTER(WHERE m.day BETWEEN start_day AND end_day AND m.source IN ('sale','sale_return')),0) sold,
        count(m.id) FILTER(WHERE m.day BETWEEN start_day AND end_day) activity
      FROM levels b JOIN inventory_items i ON i.id=b.item_id CROSS JOIN periods LEFT JOIN moves m ON m.item=b.item_id
      WHERE {party}::bigint IS NULL GROUP BY i.id,b.ending),
    weights AS (
      SELECT b.id,b.sale,b.party,b.days_late,b.balance,l.warehouse_id,
        d.net+d.tax-coalesce((SELECT sum(n.net+n.tax) FROM trade_documents n WHERE n.original_id=d.id AND n.kind='note'),0) weight,d.id row_id
      FROM invoice_balances b JOIN trade_documents d ON d.header_id=b.id
      JOIN trade_lines l ON l.id=coalesce(d.sale_id,d.purchase_id) AND l.side=CASE WHEN b.sale THEN 'sale' ELSE 'purchase' END
      WHERE b.balance>0 AND b.entity_id=coalesce({party},b.entity_id)),
    shares AS (
      SELECT *,sum(weight) OVER(PARTITION BY id ORDER BY row_id) running,sum(weight) OVER(PARTITION BY id) basis FROM weights),
    results AS (
      SELECT * FROM summary
      UNION ALL SELECT 'turnover',label,round(2*sold/nullif(opening+closing,0),3),NULL FROM rotation WHERE opening+closing>0
      UNION ALL SELECT 'idle',label,closing,NULL FROM rotation WHERE activity=0 AND closing>0
      UNION ALL SELECT CASE WHEN b.sale THEN 'due' ELSE 'payable' END,b.party||' #'||b.id||' ('||greatest(b.days_late,0)||')',
        sum(round(balance*running/basis,3)-round(balance*(running-weight)/basis,3)),NULL
      FROM shares b JOIN locations w ON w.id=b.warehouse_id WHERE weight>0 GROUP BY b.id,b.sale,b.party,b.days_late),
    totals AS (SELECT metric,sum(amount)::text amount,sum(previous)::text previous FROM results WHERE metric<>'turnover' GROUP BY metric)
    SELECT json_build_object('count',(SELECT count(*) FROM results),'prior',prior,
      'totals',ARRAY(SELECT t FROM totals t ORDER BY metric),
      'rows',ARRAY(SELECT r FROM (SELECT metric,label,amount::text,previous::text FROM results ORDER BY metric,label LIMIT {size} OFFSET {offset}) r))::text FROM periods")
      .scalar::<String>().await?.ok_or_else(||laravel::abort(500))
    }).await?;
    let report: Value = serde_json::from_str(&raw).map_err(|_| laravel::abort(500))?;
    let filters = json!({"from":from,"to":to,"branch":branch,"warehouse":warehouse,"party":party});
    if let Some(format) = &export {
        laravel::abort_if(report["count"].as_u64().unwrap_or_default() > 50000, 413)?;
        AccessEvent::record(
            &format!("#{}", user.id),
            "report.export",
            "activity",
            json!({"format":format,"filters":filters,"rows":report["count"]}),
        )
        .await?;
    }
    let branches = db::query!("SELECT id,name FROM branches ORDER BY name")
        .select_as::<(u64, String)>()
        .await?;
    let warehouses = super::stock::warehouses().await?;
    let parties = db::query!("SELECT id,name FROM entities ORDER BY name")
        .select_as::<(u64, String)>()
        .await?;
    Ok(inertia::render(
        "Apps/Reports/Activity",
        props! {today,filters,report,branches,warehouses,parties,page,export},
    ))
}
