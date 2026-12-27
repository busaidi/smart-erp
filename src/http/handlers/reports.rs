use crate::models::User;
use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::Value;

#[laravel::query]
pub struct Overview {
    page: Option<u32>,
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(filter): Query<Overview>) -> laravel::Result<Page> {
    let grants = user.permissions().await?;
    let available = super::policies::value("reorder_basis", None).await? == "available";
    let costs = grants.contains("reports.costs");
    let salaries = grants.contains("reports.payroll");
    let page = filter.page.unwrap_or(1).max(1);
    let offset = i64::from(page - 1) * 200;
    // One snapshot for all cards and ranked tables. Only the visible rows leave PostgreSQL.
    let text=db::query!("WITH orders AS (
      SELECT 'sale' side,id,entity_id,status FROM sales_orders UNION ALL
      SELECT 'purchase',id,entity_id,status FROM purchase_orders),
    amounts AS (
      SELECT o.side,o.id,o.entity_id,o.status,coalesce(sum(coalesce((d.spec->>'total')::numeric,l.price*l.quantity)),0) amount
      FROM orders o LEFT JOIN trade_lines l ON l.side=o.side AND l.order_id=o.id LEFT JOIN line_details d ON d.side=l.side AND d.id=l.id GROUP BY 1,2,3,4),
    states AS (
      SELECT s.side,s.status,s.pos,count(a.id) orders,coalesce(sum(a.amount),0)::text total
      FROM (VALUES ('sale','draft',1),('sale','confirmed',2),('sale','fulfilled',3),('sale','cancelled',4),
      ('purchase','draft',1),('purchase','ordered',2),('purchase','received',3),('purchase','cancelled',4)) s(side,status,pos)
      LEFT JOIN amounts a USING(side,status) GROUP BY 1,2,3),
    parties AS (
      SELECT a.side,e.id entity_id,e.name entity_name,count(*) orders,sum(amount)::text total,
      row_number() OVER(PARTITION BY a.side ORDER BY sum(amount) DESC,e.name COLLATE \"C\",e.id) pos
      FROM amounts a JOIN entities e ON a.entity_id=e.id WHERE a.status<>'cancelled' GROUP BY a.side,e.id),
    stock AS (
      SELECT id,name,sku,unit,quantity,reorder_level,unit_cost::text, (quantity*unit_cost)::text value,
      CASE WHEN alert_qty<=0 THEN 'out' WHEN alert_qty<=reorder_level THEN 'low' ELSE 'in' END stock_status FROM
      (SELECT i.*,CASE WHEN {available} THEN coalesce(b.available,0) ELSE i.quantity END alert_qty FROM inventory_items i
        LEFT JOIN (SELECT item_id,sum(available) available FROM stock_by_location GROUP BY item_id) b ON b.item_id=i.id) q),
    posted AS (
      SELECT l.account_id,sum(l.debit) debit,sum(l.credit) credit FROM journal_entry_lines l JOIN journal_entries j ON j.id=l.journal_entry_id WHERE j.status='posted' GROUP BY 1),
    balances AS (
      SELECT a.id,a.code,a.name,a.name_en,a.kind,coalesce(p.debit-p.credit,0)::text balance FROM accounts a LEFT JOIN posted p ON p.account_id=a.id WHERE NOT a.is_group),
    departments AS (
      SELECT department,count(*) employees,sum(salary)::text total_salary FROM employees WHERE {salaries} GROUP BY department),
    summary AS (
      SELECT coalesce(sum(amount) FILTER(WHERE status='fulfilled'),0)::text sales_revenue,count(*) FILTER(WHERE status='fulfilled') fulfilled_sales,
      coalesce(sum(amount) FILTER(WHERE side='sale' AND status IN ('draft','confirmed')),0)::text open_sales,
      count(*) FILTER(WHERE side='sale' AND status IN ('draft','confirmed')) open_sales_orders,
      coalesce(sum(amount) FILTER(WHERE status='received'),0)::text purchases_total,count(*) FILTER(WHERE status='received') received_purchases,
      coalesce(sum(amount) FILTER(WHERE side='purchase' AND status IN ('draft','ordered')),0)::text open_purchases,
      count(*) FILTER(WHERE side='purchase' AND status IN ('draft','ordered')) open_purchase_orders FROM amounts),
    totals AS (
      SELECT summary.*,(SELECT count(*) FROM stock) inventory_items,(SELECT coalesce(sum(quantity),0) FROM stock) inventory_quantity,
      CASE WHEN {costs} THEN (SELECT coalesce(sum(value::numeric),0)::text FROM stock) END inventory_value,
      (SELECT count(*) FROM stock WHERE stock_status='low') low_stock,(SELECT count(*) FROM stock WHERE stock_status='out') out_of_stock,
      (SELECT count(*) FROM balances) accounts,(SELECT count(*) FROM journal_entries WHERE status='posted') entries,
      (SELECT coalesce(sum(debit),0)::text FROM posted) total_debit,(SELECT coalesce(sum(credit),0)::text FROM posted) total_credit,
      (SELECT coalesce(sum(debit-credit),0)::text FROM posted) net_balance,
      (SELECT coalesce(sum(employees),0) FROM departments) employees,(SELECT count(*) FROM departments) departments,
      CASE WHEN {salaries} THEN (SELECT coalesce(sum(total_salary::numeric),0)::text FROM departments) END payroll FROM summary)
    SELECT json_build_object('totals',json_strip_nulls(row_to_json(t)),
      'sales',ARRAY(SELECT s FROM states s WHERE side='sale' ORDER BY pos),
      'purchases',ARRAY(SELECT s FROM states s WHERE side='purchase' ORDER BY pos),
      'customers',ARRAY(SELECT p FROM parties p WHERE side='sale' ORDER BY pos LIMIT 200 OFFSET {offset}),
      'suppliers',ARRAY(SELECT p FROM parties p WHERE side='purchase' ORDER BY pos LIMIT 200 OFFSET {offset}),
      'inventory',ARRAY(SELECT s FROM stock s WHERE {costs} ORDER BY value::numeric DESC,name,id LIMIT 200 OFFSET {offset}),
      'low',ARRAY(SELECT s FROM stock s WHERE {costs} AND stock_status<>'in' ORDER BY stock_status DESC,name,id LIMIT 200 OFFSET {offset}),
      'ledger',ARRAY(SELECT b FROM balances b ORDER BY code LIMIT 200 OFFSET {offset}),
      'pay',ARRAY(SELECT d FROM departments d ORDER BY total_salary::numeric DESC,department LIMIT 200 OFFSET {offset}),
      'more',greatest(t.accounts,t.departments,CASE WHEN {costs} THEN t.inventory_items ELSE 0 END,(SELECT max(pos) FROM parties))>{offset}+200)::text FROM totals t")
      .scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
    let mut data: Value = serde_json::from_str(&text).map_err(|_| laravel::abort(500))?;
    Ok(inertia::render(
        "Apps/Reports/Index",
        props! {
            page,more=>data["more"].take(),totals=>data["totals"].take(),sales_by_status=>data["sales"].take(),purchases_by_status=>data["purchases"].take(),
            if costs { inventory_valuation=>data["inventory"].take(),low_stock=>data["low"].take(), }
            account_balances=>data["ledger"].take(),
            if salaries { payroll_by_department=>data["pay"].take(), }
            sales_by_customer=>data["customers"].take(),purchases_by_supplier=>data["suppliers"].take()
        },
    ))
}
