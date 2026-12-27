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
    as_of: Option<Date>,
    compare: Option<String>,
    idle: Option<String>,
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
        as_of,
        compare,
        idle,
        to,
        branch,
        warehouse,
        party,
        page,
        export,
    } = filter;
    let today = super::posting::today().await?;
    let as_of = as_of.unwrap_or(today);
    let compare = match compare {
        Some(choice) => choice,
        None => super::policies::value("report_compare", None).await?,
    };
    let idle = match idle {
        Some(choice) => choice,
        None => super::policies::value("idle_basis", None).await?,
    };
    let age_step = super::policies::value("age_step_days", None)
        .await?
        .parse::<i32>()
        .map_err(|_| laravel::abort(500))?;
    let annual = compare == "annual";
    let sales_only = idle == "sale";
    let to = to.unwrap_or(today);
    let from = from.unwrap_or(to);
    laravel::abort_if(
        from > to
            || to > today
            || as_of > today
            || !matches!(compare.as_str(), "previous" | "annual")
            || !matches!(idle.as_str(), "movement" | "sale")
            || !matches!(export.as_deref(), None | Some("xlsx" | "print")),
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
    periods AS (SELECT {from}::date start_day,{to}::date end_day,
      CASE WHEN {annual} THEN ({from}::date-interval '1 year')::date ELSE {from}::date-({to}::date-{from}::date+1) END prior,
      CASE WHEN {annual} THEN ({to}::date-interval '1 year')::date ELSE {from}::date-1 END prior_end),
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
      SELECT metric,label,coalesce(sum(amount) FILTER(WHERE day BETWEEN start_day AND end_day),0) amount,
      coalesce(sum(amount) FILTER(WHERE day BETWEEN prior AND prior_end),0) previous FROM events,periods WHERE day BETWEEN prior AND prior_end OR day BETWEEN start_day AND end_day GROUP BY 1,2),
    levels AS (
      SELECT item_id,sum(quantity) ending FROM stock_balances JOIN locations ON locations.id=warehouse_id GROUP BY 1),
    rotation AS (
      SELECT i.name||' #'||i.id label,
        b.ending-coalesce(sum(m.qty) FILTER(WHERE m.day>=start_day),0) opening,
        b.ending-coalesce(sum(m.qty) FILTER(WHERE m.day>end_day),0) closing,
        coalesce(-sum(m.qty) FILTER(WHERE m.day BETWEEN start_day AND end_day AND m.source IN ('sale','sale_return')),0) sold,
        count(m.id) FILTER(WHERE m.day BETWEEN start_day AND end_day AND (NOT {sales_only} OR m.source='sale')) activity
      FROM levels b JOIN inventory_items i ON i.id=b.item_id CROSS JOIN periods LEFT JOIN moves m ON m.item=b.item_id
      WHERE {party}::bigint IS NULL GROUP BY i.id,b.ending),
    outstanding AS (
      SELECT coalesce(d.header_id,d.id) id,d.sale_id IS NOT NULL sale,d.party,d.due,d.net+d.tax initial,l.warehouse_id,
        d.net+d.tax-coalesce((SELECT sum(n.net+n.tax) FROM trade_documents n
          WHERE n.original_id=d.id AND n.kind='note' AND n.issued<={as_of}),0) weight,d.id row_id
      FROM trade_documents d JOIN trade_lines l ON l.id=coalesce(d.sale_id,d.purchase_id)
        AND l.side=CASE WHEN d.sale_id IS NOT NULL THEN 'sale' ELSE 'purchase' END
      WHERE d.kind='invoice' AND d.issued<={as_of} AND d.entity_id=coalesce({party},d.entity_id)),
    applied AS (
      SELECT a.invoice_id,sum(a.delta) applied,bool_or(a.recorded_on IS NULL) undated
      FROM allocation_history a JOIN treasury_vouchers v ON v.id=a.voucher_id
      WHERE (a.recorded_on IS NULL OR a.recorded_on<={as_of}) AND v.entry_date<={as_of}
      AND (v.reversed_on IS NULL OR v.reversed_on>{as_of}) GROUP BY a.invoice_id),
    shares AS (
      SELECT o.*,sum(initial) OVER(PARTITION BY id) original_total,sum(weight) OVER(PARTITION BY id ORDER BY row_id) running,sum(weight) OVER(PARTITION BY id) basis,
        sum(weight) OVER(PARTITION BY id)-coalesce(a.applied,0) balance,a.undated FROM outstanding o LEFT JOIN applied a ON a.invoice_id=o.id),
    portions AS (
      SELECT s.id,s.sale,s.party,s.warehouse_id,s.weight,s.running,s.basis,
        {as_of}::date-coalesce(i.due,s.due) days_late,i.due installment,
        installment_open(s.original_total,s.balance,i.amount,i.cumulative) balance
      FROM shares s LEFT JOIN invoice_installments i ON i.invoice_id=s.id),
    results AS (
      SELECT * FROM summary
      UNION ALL SELECT 'turnover',label,round(2*sold/nullif(opening+closing,0),3),NULL FROM rotation WHERE opening+closing>0
      UNION ALL SELECT 'idle',label,closing,NULL FROM rotation WHERE activity=0 AND closing>0
      UNION ALL SELECT CASE WHEN b.sale THEN 'due' ELSE 'payable' END,b.party||' #'||b.id||coalesce(' · '||b.installment::text,'')||' ('||CASE WHEN {age_step}::int>0 AND b.days_late>0 THEN
        (1+(b.days_late-1)/nullif({age_step}::int,0)*{age_step}::int)::text||'–'||(1+(b.days_late-1)/nullif({age_step}::int,0))*{age_step}::int
        ELSE greatest(b.days_late,0)::text END||')',
        sum(round(balance*running/basis,3)-round(balance*(running-weight)/basis,3)),NULL
      FROM portions b JOIN locations w ON w.id=b.warehouse_id WHERE weight>0 AND balance>0 AND basis>0 GROUP BY b.id,b.sale,b.party,b.days_late,b.installment),
    totals AS (SELECT metric,sum(amount)::text amount,sum(previous)::text previous FROM results WHERE metric<>'turnover' GROUP BY metric)
    SELECT json_build_object('count',(SELECT count(*) FROM results),'prior',prior,'prior_end',prior_end,
      'estimated',({as_of}::date<{today}::date AND EXISTS(SELECT 1 FROM shares s JOIN locations w ON w.id=s.warehouse_id WHERE undated)),
      'totals',ARRAY(SELECT t FROM totals t ORDER BY metric),
      'rows',ARRAY(SELECT r FROM (SELECT metric,label,amount::text,previous::text FROM results ORDER BY metric,label LIMIT {size} OFFSET {offset}) r))::text FROM periods")
      .scalar::<String>().await?.ok_or_else(||laravel::abort(500))
    }).await?;
    let report: Value = serde_json::from_str(&raw).map_err(|_| laravel::abort(500))?;
    let filters = json!({"as_of":as_of,"compare":compare,"idle":idle,"from":from,"to":to,"branch":branch,"warehouse":warehouse,"party":party});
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
