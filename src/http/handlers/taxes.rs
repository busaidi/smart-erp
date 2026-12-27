pub(super) mod distributions;
use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const URL: &str = "/accounting/taxes";

#[derive(Deserialize, Serialize, Clone)]
pub struct Tax {
    #[serde(default)]
    pub id: u64,
    pub code: String,
    pub ar: String,
    pub en: String,
    pub label: String,
    pub side: String,
    pub category: String,
    pub scope: String,
    pub method: String,
    pub amount: Decimal,
    pub included: bool,
    pub compound: bool,
    pub position: i32,
    pub recover: Decimal,
    pub bucket: String,
    pub box_id: String,
    pub refund_box: String,
    pub starts: Date,
    pub ends: Option<Date>,
    pub active: bool,
    pub preferred: bool,
    pub children: Vec<u64>,
}

pub fn decode<T: serde::de::DeserializeOwned>(raw: &str) -> laravel::Result<T> {
    match serde_json::from_str(raw) {
        Ok(v) => Ok(v),
        Err(_) => invalid!(data=>lang::get!("Check the submitted details.")),
    }
}

pub async fn catalog() -> laravel::Result<Vec<Tax>> {
    let raw=db::query!("SELECT coalesce(jsonb_agg(to_jsonb(t)||jsonb_build_object('box_id',t.box,'amount',t.amount::text,'recover',t.recover::text) ORDER BY position,id),'[]'::jsonb)::text FROM tax_codes t").scalar::<String>().await?.unwrap_or_default();
    Ok(serde_json::from_str(&raw)?)
}

pub async fn mode() -> laravel::Result<(bool, Option<Decimal>)> {
    db::query!("SELECT detailed_vat,tax_rate FROM company_settings WHERE id=1 FOR SHARE")
        .select_as::<(bool, Option<Decimal>)>()
        .await?
        .pop()
        .ok_or_else(|| laravel::abort(500))
}

const SUPPORTED: &[&str] = &["standard", "zero", "exempt", "outside", "extra"];

#[derive(Serialize)]
pub struct IssueRules {
    stage: String,
    allowed: Vec<String>,
    pub selection: String,
    pub require_approval: bool,
}

impl IssueRules {
    pub fn check_batch(&self, count: usize) -> laravel::Result<()> {
        if self.stage == "drafts" || (self.stage == "single" && count > 1) {
            invalid!(data=>lang::get!("The current rollout stage does not allow this invoice."));
        }
        Ok(())
    }

    pub async fn check(&self, parts: &[&Tax], enabled: bool, changed: bool, day: Date) -> laravel::Result<Vec<u64>> {
        if !enabled {
            if self.require_approval {
                invalid!(data=>lang::get!("Finance approval is required for each tax code on the tax date."));
            }
            return Ok(vec![]);
        }
        if changed && self.selection == "automatic" {
            invalid!(data=>lang::get!("Automatic tax selection is locked."));
        }
        if !parts.iter().any(|t| t.category != "extra")
            || parts
                .iter()
                .any(|t| !SUPPORTED.contains(&t.category.as_str()) || !self.allowed.contains(&t.category))
        {
            invalid!(data=>lang::get!("Select a supported VAT classification for every line."));
        }
        if self.require_approval {
            let ids = json!(parts.iter().map(|t| t.id).collect::<Vec<_>>()).to_string();
            let records=db::query!("SELECT id FROM vat_approvals WHERE tax_id IN (SELECT value::bigint FROM jsonb_array_elements_text({ids}::text::jsonb))
                AND revoked_at IS NULL AND starts<={day} AND (ends IS NULL OR ends>={day}) ORDER BY id")
                .select_as::<u64>().await?;
            if records.len() != parts.len() {
                invalid!(data=>lang::get!("Finance approval is required for each tax code on the tax date."));
            }
            return Ok(records);
        }
        Ok(vec![])
    }
}

pub(super) fn selection_key(sale: bool) -> &'static str {
    if sale {
        "sale_tax_selection"
    } else {
        "purchase_tax_selection"
    }
}

pub(super) async fn selection_settings(sale: bool) -> laravel::Result<Value> {
    let key = selection_key(sale);
    let company = super::policies::value(key, None).await?;
    let overrides = db::query!(
        "SELECT party,value FROM (
        SELECT DISTINCT ON (party) party,value FROM operating_policies WHERE key={key} AND party IS NOT NULL
        AND effective_on<=(now() AT TIME ZONE 'Asia/Muscat')::date ORDER BY party,effective_on DESC,id DESC
    ) p WHERE value IS NOT NULL ORDER BY party"
    )
    .select_as::<(u64, String)>()
    .await?;
    Ok(json!({"company":company,"overrides":overrides}))
}

pub async fn issue_rules(sale: bool, order: u64) -> laravel::Result<IssueRules> {
    let (stage,require_approval,types) = db::query!("SELECT invoice_stage,require_vat_approval, (CASE WHEN {sale} THEN sale_vat_types ELSE purchase_vat_types END)::text FROM company_settings WHERE id=1 FOR SHARE")
        .select_as::<(String,bool,String)>().await?.pop().ok_or_else(||laravel::abort(500))?;
    Ok(IssueRules {
        require_approval,
        stage,
        allowed: serde_json::from_str(&types)?,
        selection: super::policies::for_order(sale, order, selection_key(sale)).await?,
    })
}

#[derive(Deserialize, Serialize)]
struct Rollout {
    require_approval: bool,
    stage: String,
    sale: Vec<String>,
    purchase: Vec<String>,
}

impl Rollout {
    fn valid(&self) -> bool {
        matches!(self.stage.as_str(), "drafts" | "single" | "grouped")
            && [&self.sale, &self.purchase].iter().all(|list| {
                list.len() <= SUPPORTED.len()
                    && list.iter().all(|category| SUPPORTED.contains(&category.as_str()))
                    && list.iter().collect::<std::collections::BTreeSet<_>>().len() == list.len()
            })
    }
}

async fn rollout() -> laravel::Result<Rollout> {
    let raw=db::query!("SELECT jsonb_build_object('stage',invoice_stage,'require_approval',require_vat_approval,'sale',sale_vat_types,'purchase',purchase_vat_types)::text FROM company_settings WHERE id=1").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
    Ok(serde_json::from_str(&raw)?)
}

pub async fn mappings() -> laravel::Result<Vec<(u64, u64, u64, String)>> {
    db::query!("WITH history AS MATERIALIZED (SELECT id,details::jsonb info FROM access_events WHERE action='tax.settings' AND target='map')
        SELECT party,source,replacement,coalesce((SELECT info->>'reason' FROM history WHERE info->>'party'=party::text AND info->>'id'=source::text AND info->>'replacement'=replacement::text ORDER BY id DESC LIMIT 1),'')
        FROM tax_maps ORDER BY party,source")
        .select_as::<(u64, u64, u64,String)>()
        .await
}

pub async fn index() -> laravel::Result<Page> {
    let taxes = catalog().await?;
    let (enabled, legacy) = mode().await?;
    let today = super::posting::today().await?;
    let parties = db::query!("SELECT id,name FROM entities ORDER BY name")
        .select_as::<(u64, String)>()
        .await?;
    let maps = mappings().await?;
    let accounts = db::query!(
        "SELECT id,code,name,kind FROM accounts WHERE NOT is_group AND kind IN ('asset','liability') ORDER BY code,id"
    )
    .select_as::<(u64, String, String, String)>()
    .await?;
    let distributions =
        db::query!("SELECT tax_id,account_id,share::text FROM vat_distributions ORDER BY tax_id,account_id")
            .select_as::<(u64, u64, String)>()
            .await?;
    let rollout = rollout().await?;
    let templates = super::vat::templates().await?;
    let approvals:Value=serde_json::from_str(&db::query!("SELECT coalesce(jsonb_agg(to_jsonb(v) ORDER BY v.starts DESC,id DESC),jsonb_build_array())::text FROM vat_approvals v WHERE revoked_at IS NULL").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?)?;
    let missing=db::query!("SELECT i.id,i.name,coalesce(jsonb_array_length(p.sales),0)=0,coalesce(jsonb_array_length(p.purchases),0)=0
        FROM inventory_items i LEFT JOIN material_profiles p ON i.id=p.item WHERE coalesce(jsonb_array_length(p.sales),0)=0 OR coalesce(jsonb_array_length(p.purchases),0)=0 ORDER BY i.name").select_as::<(u64,String,bool,bool)>().await?;
    Ok(inertia::render(
        "Taxes",
        props! {taxes,enabled,legacy,today,parties,maps,missing,rollout,templates,accounts,distributions,approvals},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Payload {
    #[validate(required, max_length(10000))]
    data: String,
}

impl Tax {
    pub fn live(&self, day: Date) -> bool {
        self.active && self.starts <= day && self.ends.is_none_or(|d| day <= d)
    }
    fn valid(&self, all: &[Tax]) -> bool {
        let t = self;
        let zero = Decimal::default();
        let group = t.category == "group";
        let extra = t.category == "extra";
        let pct = Decimal::from(100);
        [&t.ar, &t.en, &t.label, &t.bucket, &t.box_id, &t.refund_box, &t.code]
            .iter()
            .all(|v| !v.trim().is_empty() && v.chars().count() <= 100)
            && t.code.len() <= 40
            && t.code.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
            && t.bucket.chars().count() <= 60
            && t.box_id.len() <= 30
            && t.refund_box.len() <= 30
            && matches!(t.side.as_str(), "sale" | "purchase" | "internal")
            && matches!(t.scope.as_str(), "goods" | "services" | "both")
            && matches!(
                t.category.as_str(),
                "standard" | "zero" | "exempt" | "outside" | "extra" | "reverse" | "import" | "group"
            )
            && (!matches!(t.category.as_str(), "reverse" | "import")
                || (t.side == "purchase" && !t.included && !t.compound))
            && t.ends.is_none_or(|d| d >= t.starts)
            && t.amount >= zero
            && t.amount.round(3) == t.amount
            && t.amount <= Decimal::from(999999999)
            && t.recover >= zero
            && t.recover <= pct
            && t.recover.round(3) == t.recover
            && (t.amount == zero) == matches!(t.category.as_str(), "zero" | "exempt" | "outside" | "group")
            && (group
                && t.method == "group"
                && t.side != "internal"
                && !t.children.is_empty()
                && t.children.len() <= 12
                && t.children.iter().collect::<std::collections::BTreeSet<_>>().len() == t.children.len()
                && all
                    .iter()
                    .filter(|x| t.children.contains(&x.id) && x.category != "extra")
                    .count()
                    <= 1
                && t.children.iter().all(|id| {
                    all.iter().any(|c| {
                        c.id == *id && c.active && c.category != "group" && (c.side == t.side || c.side == "internal")
                    })
                })
                || !group
                    && t.children.is_empty()
                    && (t.method == "percent" && t.amount <= pct || extra && t.method == "fixed"))
    }
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Payload>,
) -> laravel::Result<Redirect> {
    let mut t: Tax = decode(&form.data)?;
    t.code = t.code.trim().to_uppercase();
    db::transaction(async |_|{
        db::query!("LOCK TABLE tax_codes IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        let all=catalog().await?;
        if !t.valid(&all)||all.iter().any(|v|v.code==t.code&&(v.starts==t.starts||v.active&&v.ends.is_none_or(|d|d>=t.starts)&&t.ends.is_none_or(|d|d>=v.starts))){
            invalid!(data=>lang::get!("Check tax values, group members and overlapping dates."));
        }
        let raw=serde_json::to_string(&t)?;
        let id=db::query!("INSERT INTO tax_codes(code,ar,en,label,side,category,scope,method,amount,included,compound,position,recover,bucket,box,refund_box,starts,ends,preferred,children)
          SELECT code,ar,en,label,side,category,scope,method,amount,included,compound,position,recover,bucket,box_id,refund_box,starts,ends,preferred,children
          FROM jsonb_to_record({raw}::text::jsonb) x(code text,ar text,en text,label text,side text,category text,scope text,method text,amount numeric,included boolean,compound boolean,position int,recover numeric,bucket text,box_id text,refund_box text,starts date,ends date,preferred boolean,children jsonb) RETURNING id").scalar::<u64>().await?.unwrap();
        AccessEvent::record(&format!("#{}",actor.id),"tax.created",&format!("tax:{id}"),json!(t)).await
    }).await?;
    Ok(Redirect::to(URL))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required,one_of(["enable","disable","archive","map","remove","end","rollout","template","distribution","approve","revoke"]))]
    action: String,
    #[validate(max_length(10000))]
    settings: Option<String>,
    id: Option<u64>,
    party: Option<u64>,
    replacement: Option<u64>,
    ends: Option<Date>,
    #[validate(required, max_length(250))]
    reason: String,
}
pub async fn options(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    let Change {
        action,
        settings,
        id,
        party,
        replacement,
        reason,
        ends,
    } = form;
    db::transaction(async |_|{
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE").scalar::<u64>().await?;
        if reason.trim().is_empty(){invalid!(data=>lang::get!("Check tax settings and the reason for the change."));}
        if matches!(action.as_str(),"enable"|"disable"|"approve"|"revoke"|"distribution"|"template"|"rollout") {
            laravel::abort_unless(actor.permissions().await?.contains("accounting.close_vat"),403)?;
        }
        if action=="approve" {
            return record_approval(id,settings.as_deref().unwrap_or(""),&reason,actor.id).await;
        }
        if action=="distribution" {
            return distributions::save(id,settings.as_deref().unwrap_or(""),&reason,actor.id).await;
        }
        if action=="template" {
            return super::vat::save_template(actor.id, settings.as_deref().unwrap_or(""), &reason).await;
        }
        if action=="rollout" {
            let next:Rollout=decode(settings.as_deref().unwrap_or(""))?;
            if !next.valid(){invalid!(data=>lang::get!("Check tax settings and the reason for the change."));}
            if next.stage=="single" && db::query!("SELECT EXISTS (
                SELECT 1 FROM (
                    SELECT DISTINCT ON (key,party,greatest(effective_on,(now() AT TIME ZONE 'Asia/Muscat')::date)) value
                    FROM operating_policies WHERE key IN ('sale_invoice_parts','purchase_invoice_parts')
                    ORDER BY key,party,greatest(effective_on,(now() AT TIME ZONE 'Asia/Muscat')::date),effective_on DESC,id DESC
                ) rules WHERE value IN ('order','delivery')
                UNION ALL SELECT 1 FROM order_policies p JOIN trade_lines l ON p.sale=(l.side='sale') AND p.order_id=l.order_id
                WHERE p.terms->(CASE WHEN p.sale THEN 'sale_invoice_parts' ELSE 'purchase_invoice_parts' END)->>'value' IN ('order','delivery')
                    AND EXISTS(SELECT 1 FROM sales_orders s WHERE p.sale AND s.id=p.order_id AND s.status IN ('confirmed','fulfilled')
                        UNION ALL SELECT 1 FROM purchase_orders o WHERE NOT p.sale AND o.id=p.order_id AND o.status IN ('ordered','received'))
                    AND l.quantity>coalesce((SELECT sum(d.quantity) FROM trade_documents d WHERE d.kind='invoice' AND
                        ((p.sale AND d.sale_id=l.id) OR (NOT p.sale AND d.purchase_id=l.id))),0)
                GROUP BY p.sale,p.order_id HAVING count(*)>1)").scalar::<bool>().await?==Some(true) {
                invalid!(data=>lang::get!("Complete the entire order in one operation."));
            }
            let previous=rollout().await?;
            let stage=&next.stage;
            let required=next.require_approval;
            let sale=json!(next.sale).to_string();
            let purchase=json!(next.purchase).to_string();
            db::query!("UPDATE company_settings SET invoice_stage={stage},require_vat_approval={required},sale_vat_types={sale}::text::jsonb,purchase_vat_types={purchase}::text::jsonb WHERE id=1").update().await?;
            return AccessEvent::record(&format!("#{}",actor.id),"tax.settings","rollout",json!({"before":previous,"after":next,"reason":reason})).await;
        }
        let changed=match action.as_str(){
            "enable"|"disable"=>{
                let on=action=="enable";
                db::query!("UPDATE company_settings SET detailed_vat={on} WHERE id=1 AND detailed_vat<>{on} AND tax_rate IS NULL AND (NOT {on} OR EXISTS(SELECT 1 FROM tax_codes WHERE active AND side<>'internal')) RETURNING id").scalar::<u64>().await?
            }
            "revoke"=>db::query!("UPDATE vat_approvals SET revoked_at=now() WHERE id={id} AND revoked_at IS NULL RETURNING id").scalar::<u64>().await?,
            "archive"=>db::query!("UPDATE tax_codes SET active=false WHERE id={id} AND active RETURNING id").scalar::<u64>().await?,
            "end"=>db::query!("UPDATE tax_codes SET ends={ends} WHERE id={id} AND {ends}::date>=starts AND active AND ends IS NULL RETURNING id").scalar::<u64>().await?,
            "map"=>db::query!("INSERT INTO tax_maps SELECT e.id,a.id,b.id FROM entities e,tax_codes a,tax_codes b WHERE e.id={party} AND a.id={id} AND b.id={replacement} AND a.id<>b.id AND a.side=b.side AND a.side<>'internal' AND a.active AND b.active ON CONFLICT(party,source) DO UPDATE SET replacement=excluded.replacement RETURNING source").scalar::<u64>().await?,
            _=>db::query!("DELETE FROM tax_maps WHERE party={party} AND source={id} RETURNING source").scalar::<u64>().await?,
        };
        if changed.is_none(){invalid!(data=>lang::get!("Check tax settings and the reason for the change."));}
        AccessEvent::record(&format!("#{}",actor.id),"tax.settings",&action,json!({ "id":id,"party":party,"replacement":replacement,"ends":ends,"reason":reason})).await
    }).await?;
    Ok(Redirect::to(URL))
}

#[derive(Deserialize, Serialize)]
struct Vendor {
    vendor: u64,
    code: String,
    description: String,
}
#[derive(Deserialize, Serialize)]
struct Profile {
    sale: String,
    purchase: String,
    code: String,
    pack_barcode: String,
    sales: Vec<u64>,
    purchases: Vec<u64>,
    vendors: Vec<Vendor>,
}

pub async fn material(item: Option<u64>) -> laravel::Result<Value> {
    let today = super::posting::today().await?;
    let taxes = catalog().await?;
    let vendors = db::query!("SELECT id,name FROM entities WHERE kind IN ('supplier','both') ORDER BY name")
        .select_as::<(u64, String)>()
        .await?;
    let raw=db::query!("SELECT (to_jsonb(p)||jsonb_build_object('vendors',ARRAY(SELECT v FROM vendor_items v WHERE v.item=p.item ORDER BY vendor)))::text FROM material_profiles p WHERE item={item}").scalar::<String>().await?;
    let profile = raw.map(|s| serde_json::from_str::<Value>(&s)).transpose()?;
    Ok(json!({"taxes":taxes,"vendors":vendors,"profile":profile,"today":today}))
}

pub async fn save_material(item: u64, raw: Option<String>) -> laravel::Result<()> {
    let Some(raw) = raw else { return Ok(()) };
    let p: Profile = decode(&raw)?;
    let all = catalog().await?;
    for (side, ids) in [("sale", &p.sales), ("purchase", &p.purchases)] {
        super::order_lines::components(&all, ids, side, super::posting::today().await?)?;
        if ids.len() > 12
            || ids.iter().any(|id| {
                !all.iter()
                    .any(|v| v.active && v.side == side && v.scope != "services" && v.id == *id)
            })
        {
            invalid!(profile=>lang::get!("Check the selected taxes."));
        }
    }
    let Profile {
        sale,
        purchase,
        code,
        pack_barcode,
        sales,
        purchases,
        vendors,
    } = p;
    let sales = json!(sales).to_string();
    let purchases = json!(purchases).to_string();
    if code.len() > 80 || pack_barcode.len() > 80 || sale.len() > 4000 || purchase.len() > 4000 || vendors.len() > 100 {
        invalid!(profile=>lang::get!("Check the submitted details."));
    }
    db::query!("LOCK TABLE material_profiles IN SHARE ROW EXCLUSIVE MODE")
        .statement()
        .await?;
    if db::query!("SELECT EXISTS(SELECT 1 FROM material_profiles WHERE item<>{item} AND pack_barcode=nullif({pack_barcode},'')) OR EXISTS(SELECT 1 FROM inventory_items WHERE barcode=nullif({pack_barcode},'')) OR EXISTS(SELECT 1 FROM inventory_items i JOIN material_profiles p ON p.pack_barcode=i.barcode WHERE i.id={item} AND p.item<>{item})").scalar::<bool>().await?==Some(true){
        invalid!(profile=>lang::get!("Barcode already used."));
    }
    db::query!("INSERT INTO material_profiles VALUES({item},{sale},{purchase},{code},nullif({pack_barcode},''),{sales}::text::jsonb,{purchases}::text::jsonb)
      ON CONFLICT(item) DO UPDATE SET sale=excluded.sale,purchase=excluded.purchase,code=excluded.code,pack_barcode=excluded.pack_barcode,sales=excluded.sales,purchases=excluded.purchases").insert().await?;
    db::query!("DELETE FROM vendor_items WHERE item={item}")
        .delete()
        .await?;
    for v in vendors {
        let vendor = v.vendor;
        let code = v.code.trim().to_owned();
        let description = v.description;
        if code.is_empty()||code.len()>80||description.len()>4000||db::query!("INSERT INTO vendor_items SELECT {item},id,{code},{description} FROM entities WHERE id={vendor} AND kind IN ('supplier','both') AND NOT EXISTS(SELECT 1 FROM vendor_items WHERE vendor={vendor} AND lower(code)=lower({code})) ON CONFLICT DO NOTHING RETURNING item").scalar::<u64>().await?.is_none(){
            invalid!(profile=>lang::get!("Use one unique item code per supplier."));
        }
    }
    Ok(())
}
#[derive(Deserialize)]
struct Approval {
    starts: Date,
    ends: Option<Date>,
    reference: String,
}

async fn record_approval(id: Option<u64>, raw: &str, reason: &str, actor: u64) -> laravel::Result<()> {
    let Approval {
        starts,
        ends,
        reference,
    } = decode(raw)?;
    let reference = reference.trim();
    if reference.is_empty() || reference.chars().count() > 150 || ends.is_some_and(|e| e < starts) {
        invalid!(data=>lang::get!("Check tax settings and the reason for the change."));
    }
    let Some(record) = db::query!(
        "INSERT INTO vat_approvals(tax_id,starts,ends,reference,scope,approved_by)
        SELECT id,{starts},{ends},{reference},{reason},{actor} FROM tax_codes t WHERE id={id} AND active
        AND starts<={starts} AND (ends IS NULL OR ends>={starts})
        AND category IN ('standard','zero','exempt','outside','extra')
        AND NOT EXISTS(SELECT 1 FROM vat_approvals a WHERE a.tax_id=t.id AND a.revoked_at IS NULL
            AND (a.ends IS NULL OR a.ends>={starts}) AND ({ends}::date IS NULL OR a.starts<={ends}))
        RETURNING id"
    )
    .scalar::<u64>()
    .await?
    else {
        invalid!(data=>lang::get!("Check tax values, group members and overlapping dates."));
    };
    AccessEvent::record(
        &format!("#{actor}"),
        "vat.approved",
        &format!("approval:{record}"),
        json!({"id":id,"starts":starts,"ends":ends,"reference":reference,"scope":reason}),
    )
    .await
}
