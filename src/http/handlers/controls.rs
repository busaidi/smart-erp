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
    let basis = super::policies::value("approval_basis", None).await?;
    let amount=match kind{
        "count"=>db::query!("SELECT abs(c.counted-c.expected)*i.unit_cost FROM stock_counts c JOIN inventory_items i ON i.id=c.item_id WHERE c.id={id}").scalar::<Decimal>().await?,
        "journal"=>db::query!("SELECT sum(debit) FROM journal_entry_lines WHERE journal_entry_id={id}").scalar::<Decimal>().await?,
        _=>order_amount(kind,id,&basis).await?,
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
    branch_id: Option<u64>,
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
        branch_id,
        warehouses,
        threshold,
        reason,
    } = form;
    db::transaction(async |_|{
        Role::lock_access(Some(actor.id)).await?;
        if let Some(branch)=branch_id {
            if !matches!(kind.as_str(),"sale"|"purchase") || db::query!("SELECT id FROM branches WHERE id={branch} FOR SHARE").scalar::<u64>().await?.is_none(){
                invalid!(branch_id=>lang::get!("Check the submitted details."));
            }
            db::query!("DELETE FROM branch_reviews WHERE branch_id={branch} AND kind={kind}").delete().await?;
            if let Some(value)=&threshold{
                ensure_reviewers(if kind=="sale" {"sales.approve"} else {"purchases.approve"}).await?;
                db::query!("INSERT INTO branch_reviews(branch_id,kind,threshold) VALUES({branch},{kind},{value})").insert().await?;
            }
        }else if kind=="scope"{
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
        AccessEvent::record(&format!("#{}",actor.id),"controls.updated",&kind,json!({"branch":branch_id,"user":user_id,"warehouses":warehouses,"threshold":threshold,"reason":reason})).await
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
    let available = super::policies::value("reorder_basis", None).await? == "available";
    let stock=db::query!("SELECT i.name,w.name,''::text,CASE WHEN {available} THEN b.available ELSE b.physical END,
        coalesce(b.threshold,i.reorder_level)::bigint FROM stock_by_location b JOIN inventory_items i ON i.id=b.item_id JOIN warehouses w ON w.id=b.warehouse_id
        WHERE {inventory} AND (NOT {scoped} OR w.id IN(SELECT warehouse_id FROM warehouse_access WHERE user_id={id}))
        ORDER BY i.name,w.name").select_as::<(String,String,String,i64,i64)>().await?;
    let counts=db::query!("SELECT c.id,i.name,w.name,c.expected,c.counted FROM stock_counts c JOIN inventory_items i ON i.id=c.item_id JOIN warehouses w ON w.id=c.warehouse_id
        WHERE {inventory} AND c.approved_by IS NULL AND NOT c.replaced AND (NOT {scoped} OR w.id IN(SELECT warehouse_id FROM warehouse_access WHERE user_id={id}))").select_as::<(u64,String,String,i64,i64)>().await?;
    let finance = !scoped && grants.contains("accounting.view");
    let due=db::query!("SELECT id,party,sum(balance),(now() AT TIME ZONE 'Asia/Muscat')::date-min(due) days_late FROM installment_balances
        WHERE {finance} AND due<=(now() AT TIME ZONE 'Asia/Muscat')::date AND balance>0 GROUP BY id,party ORDER BY days_late DESC").select_as::<(u64,String,Decimal,i32)>().await?;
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
        let branches = db::query!("SELECT id,name FROM branches ORDER BY name")
            .select_as::<(u64, String)>()
            .await?;
        let branch_reviews = db::query!("SELECT branch_id,kind,threshold FROM branch_reviews ORDER BY branch_id,kind")
            .select_as::<(u64, String, Decimal)>()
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
            json!({"branches":branches,"branch_reviews":branch_reviews,"customers":customers,"products":products,"pricing":pricing,"members":members,"assignments":assignments,"limits":limits,"warehouses":super::stock::warehouses().await?}),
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
    count_approvers(permission, 2).await
}
pub(super) async fn ensure_reviewers(permission: &str) -> laravel::Result<()> {
    count_approvers(permission, 3).await
}
async fn count_approvers(permission: &str, minimum: i64) -> laravel::Result<()> {
    let approvers = db::query!(
        "SELECT count(*) FROM users u WHERE NOT u.disabled AND u.role<>'pending' AND
                (u.role='admin' OR (NOT EXISTS(SELECT 1 FROM warehouse_access a WHERE a.user_id=u.id)
                AND EXISTS(SELECT 1 FROM roles r WHERE (r.code=u.role OR r.id IN
                (SELECT role_id FROM additional_roles WHERE user_id=u.id))
                AND {permission}=ANY(string_to_array(r.permissions,',')))))"
    )
    .scalar::<i64>()
    .await?;
    if approvers.unwrap_or_default() < minimum {
        if minimum == 3 {
            invalid!(value=>lang::get!("Assign three active approvers before enabling two-step review."));
        }
        invalid!(threshold=>lang::get!("Assign two active approvers before setting a limit."));
    }
    Ok(())
}

pub(super) async fn order_amount(kind: &str, id: u64, basis: &str) -> laravel::Result<Option<Decimal>> {
    db::query!("SELECT sum(CASE {basis}::text WHEN 'gross' THEN price*quantity WHEN 'net' THEN coalesce((spec->>'net')::numeric,price*quantity) WHEN 'total' THEN coalesce((spec->>'total')::numeric,price*quantity) ELSE greatest(price*quantity,(spec->>'total')::numeric) END) FROM trade_lines JOIN line_details USING(side,id) WHERE side={kind} AND order_id={id}").scalar::<Decimal>().await
}

// A branch may add an earlier review, never relax the company rule. Every
// affected branch evaluates the same final order total, including mixed orders.
pub(super) async fn review_limit(kind: &str, id: u64) -> laravel::Result<Option<Decimal>> {
    let branch = db::query!(
        "SELECT r.threshold FROM branch_reviews r
        JOIN warehouses w ON w.branch_id=r.branch_id JOIN trade_lines l ON l.warehouse_id=w.id
        WHERE r.kind={kind} AND l.side={kind} AND l.order_id={id} ORDER BY r.threshold LIMIT 1"
    )
    .scalar::<Decimal>()
    .await?;
    let company = super::policies::value(
        if kind == "sale" {
            "sale_review"
        } else {
            "purchase_review"
        },
        None,
    )
    .await?
        == "dual";
    if !company {
        return Ok(branch);
    }
    let limit = db::query!("SELECT threshold FROM approval_limits WHERE kind={kind} FOR SHARE")
        .scalar::<Decimal>()
        .await?
        .unwrap_or_default();
    Ok(Some(match branch {
        Some(bound) => bound.min(limit),
        None => limit,
    }))
}

pub(super) struct Review {
    snapshot: String,
    creator: Option<u64>,
    proposal: Option<u64>,
    threshold: Option<Decimal>,
}

impl Review {
    // The supplier bid can change the price and the supplier. Compare the exact
    // draft before applying the bid, then enforce the limit on the resulting order.
    pub(super) async fn capture(
        kind: &str,
        id: u64,
        proposal: Option<u64>,
        tax_choice: Option<&str>,
        tax_reason: Option<&str>,
    ) -> laravel::Result<Option<Self>> {
        db::query!("SELECT id FROM roles WHERE code='admin' FOR SHARE")
            .scalar::<u64>()
            .await?;
        db::query!("LOCK TABLE operating_policies IN SHARE MODE")
            .statement()
            .await?;
        db::query!("SELECT id FROM warehouses WHERE id IN (SELECT warehouse_id FROM trade_lines WHERE side={kind} AND order_id={id})
            ORDER BY id FOR SHARE").select_as::<u64>().await?;
        let Some(limit) = review_limit(kind, id).await? else {
            return Ok(None);
        };
        let threshold = Some(limit);
        let sale = kind == "sale";
        let creator = db::query!("SELECT actor_id FROM document_authors WHERE kind={kind} AND document_id={id}")
            .scalar::<u64>()
            .await?;
        let raw=db::query!("SELECT jsonb_build_object(
            'header',CASE WHEN {sale} THEN (SELECT to_jsonb(o) FROM sales_orders o WHERE id={id})
                ELSE (SELECT to_jsonb(o) FROM purchase_orders o WHERE id={id}) END,
            'lines',CASE WHEN {sale} THEN
                (SELECT jsonb_agg(to_jsonb(l)||jsonb_build_object('branch',w.branch_id,'reservation_policy',w.reservation,
                    'hold_minutes',w.hold_minutes) ORDER BY l.id)
                 FROM sales_order_items l JOIN warehouses w ON w.id=l.warehouse_id WHERE l.sales_order_id={id})
                ELSE
                (SELECT jsonb_agg(to_jsonb(l)||jsonb_build_object('branch',w.branch_id) ORDER BY l.id)
                 FROM purchase_order_items l JOIN warehouses w ON w.id=l.warehouse_id WHERE l.purchase_order_id={id}) END,
            'proposal',(SELECT to_jsonb(p) FROM order_proposals p WHERE p.id={proposal}
                AND (({sale} AND sale_id={id} AND p.kind='quote') OR (NOT {sale} AND purchase_id={id} AND p.kind='bid'))),
            'policy_revisions',(SELECT jsonb_agg(id ORDER BY id) FROM operating_policies WHERE effective_on<=(now() AT TIME ZONE 'Asia/Muscat')::date),
            'branch_revisions',(SELECT jsonb_agg(r.id ORDER BY r.id) FROM branch_reviews r WHERE r.kind={kind}
                AND r.branch_id IN (SELECT w.branch_id FROM warehouses w JOIN trade_lines l ON l.warehouse_id=w.id WHERE l.side={kind} AND l.order_id={id})),
            'threshold',{threshold}::numeric,'tax_choice',{tax_choice}::text,'tax_reason',{tax_reason}::text)::text").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
        let data: serde_json::Value = serde_json::from_str(&raw)?;
        if proposal.is_some() && data["proposal"].is_null() || data["lines"].is_null() {
            invalid!(status=>lang::get!("Check the proposal and current order lines."));
        }
        Ok(Some(Self {
            snapshot: raw,
            creator,
            proposal,
            threshold,
        }))
    }

    pub(super) async fn record(
        kind: &str,
        id: u64,
        actor: u64,
        review: Option<Self>,
        withdraw: bool,
    ) -> laravel::Result<()> {
        let Some(review) = review else {
            return Err(laravel::abort(422));
        };
        if withdraw {
            if db::query!("DELETE FROM order_reviews WHERE kind={kind} AND document_id={id} RETURNING reviewer")
                .scalar::<u64>()
                .await?
                .is_none()
            {
                invalid!(status=>lang::get!("The order requires a fresh independent review."));
            }
        } else {
            if review.creator.is_none_or(|user| user == actor) {
                invalid!(status=>lang::get!("A different approver is required."));
            }
            let proposal = review.proposal;
            let snapshot = review.snapshot;
            db::query!(
                "INSERT INTO order_reviews(kind,document_id,reviewer,proposal,snapshot)
                VALUES({kind},{id},{actor},{proposal},{snapshot}::text::jsonb)
                ON CONFLICT(kind,document_id) DO UPDATE SET reviewer=excluded.reviewer,reviewed_at=now(),
                    proposal=excluded.proposal,snapshot=excluded.snapshot"
            )
            .insert()
            .await?;
        }
        AccessEvent::record(
            &format!("#{actor}"),
            if withdraw { "order.returned" } else { "order.reviewed" },
            &format!("{kind}:{id}"),
            json!({"proposal":review.proposal}),
        )
        .await
    }

    pub(super) async fn enforce(kind: &str, id: u64, actor: u64, review: Option<Self>) -> laravel::Result<()> {
        let Some(review) = review else {
            return Ok(());
        };
        let basis = super::policies::value("approval_basis", None).await?;
        if let Some(limit) = review.threshold
            && order_amount(kind, id, &basis).await?.unwrap_or_default() < limit
        {
            return Ok(());
        }
        let snapshot = review.snapshot;
        let Some(reviewer) = db::query!(
            "SELECT reviewer FROM order_reviews WHERE kind={kind} AND document_id={id}
            AND snapshot={snapshot}::text::jsonb AND reviewer<>{actor}"
        )
        .scalar::<u64>()
        .await?
        else {
            invalid!(status=>lang::get!("The order requires a fresh independent review."));
        };
        let permission = if kind == "sale" {
            "sales.approve"
        } else {
            "purchases.approve"
        };
        if review.creator.is_none_or(|user| user == actor || user == reviewer)
            || !User::find_or_fail(reviewer)
                .await?
                .permissions()
                .await?
                .contains(permission)
            || !User::find_or_fail(actor)
                .await?
                .permissions()
                .await?
                .contains(permission)
        {
            invalid!(status=>lang::get!("The order requires a fresh independent review."));
        }
        Ok(())
    }
}
