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
    let missing=db::query!("SELECT i.id,i.name,coalesce(jsonb_array_length(p.sales),0)=0,coalesce(jsonb_array_length(p.purchases),0)=0
        FROM inventory_items i LEFT JOIN material_profiles p ON i.id=p.item WHERE coalesce(jsonb_array_length(p.sales),0)=0 OR coalesce(jsonb_array_length(p.purchases),0)=0 ORDER BY i.name").select_as::<(u64,String,bool,bool)>().await?;
    Ok(inertia::render(
        "Taxes",
        props! {taxes,enabled,legacy,today,parties,maps,missing},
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
    #[validate(required,one_of(["enable","disable","archive","map","remove","end"]))]
    action: String,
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
        id,
        party,
        replacement,
        reason,
        ends,
    } = form;
    db::transaction(async |_|{
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR UPDATE").scalar::<u64>().await?;
        let changed=match action.as_str(){
            "enable"|"disable"=>{
                let on=action=="enable";
                db::query!("UPDATE company_settings SET detailed_vat={on} WHERE id=1 AND detailed_vat<>{on} AND tax_rate IS NULL AND (NOT {on} OR EXISTS(SELECT 1 FROM tax_codes WHERE active AND side<>'internal')) RETURNING id").scalar::<u64>().await?
            }
            "archive"=>db::query!("UPDATE tax_codes SET active=false WHERE id={id} AND active RETURNING id").scalar::<u64>().await?,
            "end"=>db::query!("UPDATE tax_codes SET ends={ends} WHERE id={id} AND {ends}::date>=starts AND active AND ends IS NULL RETURNING id").scalar::<u64>().await?,
            "map"=>db::query!("INSERT INTO tax_maps SELECT e.id,a.id,b.id FROM entities e,tax_codes a,tax_codes b WHERE e.id={party} AND a.id={id} AND b.id={replacement} AND a.id<>b.id AND a.side=b.side AND a.side<>'internal' AND a.active AND b.active ON CONFLICT(party,source) DO UPDATE SET replacement=excluded.replacement RETURNING source").scalar::<u64>().await?,
            _=>db::query!("DELETE FROM tax_maps WHERE party={party} AND source={id} RETURNING source").scalar::<u64>().await?,
        };
        if changed.is_none()||reason.trim().is_empty(){invalid!(data=>lang::get!("Check tax settings and the reason for the change."));}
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
