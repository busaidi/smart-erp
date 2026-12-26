use crate::models::{AccessEvent, Role, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::json;

pub async fn author(kind: &str, id: u64, actor: u64) -> laravel::Result<()> {
    db::query!("INSERT INTO document_authors VALUES({kind},{id},{actor})")
        .insert()
        .await?;
    AccessEvent::record(
        &format!("#{actor}"),
        "document.created",
        &format!("{kind}:{id}"),
        json!({}),
    )
    .await
}

pub async fn check(kind: &str, id: u64, actor: u64) -> laravel::Result<()> {
    let Some(limit) = db::query!("SELECT threshold FROM approval_limits WHERE kind={kind} FOR SHARE")
        .scalar::<Decimal>()
        .await?
    else {
        return Ok(());
    };
    let creator = if kind == "count" {
        db::query!("SELECT actor_id FROM stock_counts WHERE id={id}")
            .scalar::<u64>()
            .await?
    } else {
        db::query!("SELECT actor_id FROM document_authors WHERE kind={kind} AND document_id={id}")
            .scalar::<u64>()
            .await?
    };
    if creator.is_some_and(|id| id != actor) {
        return Ok(());
    }
    let amount=match kind{
        "count"=>db::query!("SELECT abs(c.counted-c.expected)*i.unit_cost FROM stock_counts c JOIN inventory_items i ON i.id=c.item_id WHERE c.id={id}").scalar::<Decimal>().await?,
        "journal"=>db::query!("SELECT sum(debit) FROM journal_entry_lines WHERE journal_entry_id={id}").scalar::<Decimal>().await?,
        _=>db::query!("SELECT sum(greatest(price*quantity,(spec->>'total')::numeric)) FROM trade_lines JOIN line_details USING(side,id) WHERE side={kind} AND order_id={id}").scalar::<Decimal>().await?,
    };
    if amount.unwrap_or_default() >= limit {
        invalid!(status=>lang::get!("A different approver is required."));
    }
    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Control {
    #[validate(required,one_of(["scope","sale","purchase","journal","count"]))]
    kind: String,
    user_id: Option<u64>,
    #[serde(default)]
    warehouses: Vec<u64>,
    #[validate(decimal(0, 3), min_value(0), max_value(999999999999.999))]
    threshold: Option<Decimal>,
    #[validate(required, max_length(200))]
    reason: String,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Control>,
) -> laravel::Result<Redirect> {
    let Control {
        kind,
        user_id,
        warehouses,
        threshold,
        reason,
    } = form;
    db::transaction(async |_|{
        Role::lock_access(Some(actor.id)).await?;
        if kind=="scope"{
            let Some(id)=user_id else{return Err(laravel::abort(400));};
            let user=User::find_or_fail(id).await?;
            if user.role=="admin"{return Err(laravel::abort(403));}
            db::query!("DELETE FROM warehouse_access WHERE user_id={id}").delete().await?;
            for wh in &warehouses{
                if db::query!("INSERT INTO warehouse_access SELECT {id},id FROM warehouses WHERE id={wh} ON CONFLICT DO NOTHING RETURNING warehouse_id").scalar::<u64>().await?.is_none(){
                    invalid!(warehouses=>lang::get!("Select a valid warehouse."));
                }
            }
        }else if let Some(value)=&threshold{
            let permission=match kind.as_str(){
                "sale"=>"sales.approve",
                "purchase"=>"purchases.approve",
                "journal"=>"accounting.approve",
                _=>"inventory.approve",
            };
            ensure_approvers(permission).await?;
            db::query!("INSERT INTO approval_limits VALUES({kind},{value}) ON CONFLICT(kind) DO UPDATE SET threshold=excluded.threshold").insert().await?;
        }else{
            db::query!("DELETE FROM approval_limits WHERE kind={kind}").delete().await?;
        }
        AccessEvent::record(&format!("#{}",actor.id),"controls.updated",&kind,json!({"user":user_id,"warehouses":warehouses,"threshold":threshold,"reason":reason})).await
    }).await?;
    Ok(Redirect::to("/work"))
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_if(user.disabled, 403)?;
    let id = user.id;
    let scoped = user.scoped().await?;
    let grants = user.role_permissions().await?;
    let sales = grants.contains("sales.view");
    let purchases = grants.contains("purchases.view");
    let inventory = grants.contains("inventory.view");
    let orders = db::query!(
        "WITH orders AS (
        SELECT 'sale' side,id,order_number,status FROM sales_orders WHERE {sales}
        UNION ALL SELECT 'purchase',id,order_number,status FROM purchase_orders WHERE {purchases})
        SELECT o.side,o.id,o.order_number,o.status,sum(l.quantity-l.delivered)::bigint
        FROM orders o JOIN trade_lines l ON l.side=o.side AND l.order_id=o.id
        WHERE o.status IN ('draft','ordered','confirmed','cancelled')
        GROUP BY o.side,o.id,o.order_number,o.status
        HAVING NOT {scoped} OR bool_and(l.warehouse_id IN(SELECT warehouse_id FROM warehouse_access WHERE user_id={id}))
        ORDER BY o.id DESC"
    )
    .select_as::<(String, u64, String, String, i64)>()
    .await?;
    let stock=db::query!("SELECT i.name,w.name,b.tag,b.quantity,i.reorder_level FROM stock_balances b JOIN inventory_items i ON i.id=b.item_id JOIN warehouses w ON w.id=b.warehouse_id
        WHERE {inventory} AND (NOT {scoped} OR w.id IN(SELECT warehouse_id FROM warehouse_access WHERE user_id={id}))
        AND (i.tracking='plain' OR b.tag<>'') ORDER BY i.name,w.name").select_as::<(String,String,String,i64,i64)>().await?;
    let counts=db::query!("SELECT c.id,i.name,w.name,c.expected,c.counted FROM stock_counts c JOIN inventory_items i ON i.id=c.item_id JOIN warehouses w ON w.id=c.warehouse_id
        WHERE {inventory} AND c.approved_by IS NULL AND (NOT {scoped} OR w.id IN(SELECT warehouse_id FROM warehouse_access WHERE user_id={id}))").select_as::<(u64,String,String,i64,i64)>().await?;
    let finance = !scoped && grants.contains("accounting.view");
    let due=db::query!("SELECT id,party,balance,days_late FROM invoice_balances WHERE {finance} AND days_late>=0 AND balance>0 ORDER BY days_late DESC").select_as::<(u64,String,Decimal,i32)>().await?;
    let journals =
        db::query!("SELECT id,description FROM journal_entries WHERE {finance} AND status='draft' ORDER BY id DESC")
            .select_as::<(u64, String)>()
            .await?;
    let admin = if user.is_admin() {
        let members = db::query!("SELECT id,name FROM users WHERE role<>'admin' ORDER BY name")
            .select_as::<(u64, String)>()
            .await?;
        let assignments = db::query!("SELECT user_id,warehouse_id FROM warehouse_access")
            .select_as::<(u64, u64)>()
            .await?;
        let limits = db::query!("SELECT kind,threshold FROM approval_limits")
            .select_as::<(String, Decimal)>()
            .await?;
        let customers = db::query!("SELECT id,name FROM entities WHERE kind IN ('customer','both') ORDER BY name")
            .select_as::<(u64, String)>()
            .await?;
        let products = db::query!("SELECT id,name FROM inventory_items ORDER BY name")
            .select_as::<(u64, String)>()
            .await?;
        let pricing = super::sales_policy::choices().await?;
        Some(
            json!({"customers":customers,"products":products,"pricing":pricing,"members":members,"assignments":assignments,"limits":limits,"warehouses":super::stock::warehouses().await?}),
        )
    } else {
        None
    };
    Ok(inertia::render(
        "Work",
        props! {admin,scoped,orders,stock,counts,due,journals},
    ))
}

pub(super) async fn ensure_approvers(permission: &str) -> laravel::Result<()> {
    let approvers = db::query!(
        "SELECT count(*) FROM users u WHERE NOT u.disabled AND u.role<>'pending' AND
                (u.role='admin' OR (NOT EXISTS(SELECT 1 FROM warehouse_access a WHERE a.user_id=u.id)
                AND EXISTS(SELECT 1 FROM roles r WHERE (r.code=u.role OR r.id IN
                (SELECT role_id FROM additional_roles WHERE user_id=u.id))
                AND {permission}=ANY(string_to_array(r.permissions,',')))))"
    )
    .scalar::<i64>()
    .await?;
    if approvers.unwrap_or_default() < 2 {
        invalid!(threshold=>lang::get!("Assign two active approvers before setting a limit."));
    }
    Ok(())
}
