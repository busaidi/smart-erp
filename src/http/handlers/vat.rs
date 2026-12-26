use crate::models::{AccessEvent, User};
use laravel::{
    auth::Authenticated,
    db,
    inertia::{self, Page, props},
    lang,
    prelude::*,
    time::civil::Date,
    validation::invalid,
};
use serde_json::{Value, json};

#[laravel::query]
pub struct Range {
    from: Option<Date>,
    to: Option<Date>,
    version: Option<u64>,
}

async fn report(from: Date, to: Date) -> laravel::Result<Value> {
    let raw=db::query!("WITH docs AS MATERIALIZED (
      SELECT d.*,l.order_id,l.side,CASE WHEN d.kind='note' THEN -1 ELSE 1 END sign
      FROM trade_documents d JOIN trade_lines l ON l.id=coalesce(d.sale_id,d.purchase_id)
        AND l.side=CASE WHEN d.sale_id IS NULL THEN 'purchase' ELSE 'sale' END
      WHERE d.kind<>'return' AND coalesce(d.tax_date,d.issued) BETWEEN {from} AND {to}),
    parts AS (SELECT d.*,c,coalesce((c->>'tax')::numeric,d.tax)*sign vat,
      coalesce((c->>'deductible')::numeric,0)*sign recover,
      coalesce(nullif(trim(CASE WHEN kind='invoice' THEN c->>'box_id' ELSE c->>'refund_box' END),''),'?') box
      FROM docs d LEFT JOIN LATERAL jsonb_array_elements(d.breakdown) c ON true),
    amounts AS (SELECT id,coalesce(header_id,id) invoice,side,order_id,kind,party,product,coalesce(tax_date,issued) tax_date,box,
       coalesce(c->>'code',classification) code,coalesce(c->>'category',classification) category,
       CASE WHEN row_number() OVER(PARTITION BY id,box ORDER BY (c->>'category'='extra'),c->>'code')=1 THEN sign*coalesce((c->>'base')::numeric,net) ELSE 0 END base,
       CASE WHEN side='sale' OR c->>'category'='reverse' THEN vat ELSE 0 END output,
       CASE WHEN side='purchase' THEN recover ELSE 0 END input,
       CASE WHEN side='purchase' AND c IS NOT NULL THEN vat-recover ELSE 0 END blocked
       FROM parts),
    ledger AS (SELECT p.purpose,sum(CASE WHEN p.purpose='input_tax' THEN l.debit-l.credit ELSE l.credit-l.debit END) amount
       FROM posting_accounts p JOIN journal_entry_lines l ON l.account_id=p.account_id JOIN journal_entries j ON j.id=l.journal_entry_id
       WHERE j.status='posted' AND j.entry_date BETWEEN {from} AND {to} AND p.purpose IN ('input_tax','output_tax') GROUP BY p.purpose),
    totals AS (SELECT coalesce(sum(output),0) output,coalesce(sum(input),0) input,coalesce(sum(blocked),0) blocked FROM amounts)
    SELECT jsonb_build_object('output',output::text,'input',input::text,'blocked',blocked::text,'balance',(output-input)::text,
       'unclassified',(SELECT count(DISTINCT coalesce(header_id,id)) FROM parts WHERE classification IS DISTINCT FROM 'detailed' OR box='?'),
       'posting',(SELECT coalesce(posting_from<={to},false) FROM company_settings WHERE id=1),
       'linked',(SELECT count(*)=2 FROM posting_accounts WHERE purpose IN ('input_tax','output_tax')),
       'ledger_input',coalesce((SELECT amount FROM ledger WHERE purpose='input_tax'),0)::text,
       'ledger_output',coalesce((SELECT amount FROM ledger WHERE purpose='output_tax'),0)::text,
       'rows',ARRAY(SELECT r FROM (SELECT id,invoice,side,order_id,kind,party,product,tax_date,box,code,category,base::text,output::text,input::text,blocked::text FROM amounts ORDER BY tax_date,id,code) r),
       'boxes',ARRAY(SELECT b FROM (SELECT box,sum(base)::text base,sum(output)::text output,sum(input)::text input,sum(blocked)::text blocked FROM amounts GROUP BY box ORDER BY box) b))::text FROM totals").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
    Ok(serde_json::from_str(&raw)?)
}

pub async fn index(Query(range): Query<Range>) -> laravel::Result<Page> {
    let today = super::posting::today().await?;
    let mut to = range.to.unwrap_or(today);
    let mut from = range.from.unwrap_or(to.first_of_month());
    let version = range.version;
    let data = if let Some(id) = version {
        let (start, end, raw) = db::query!("SELECT starts,ends,snapshot::text FROM vat_periods WHERE id={id}")
            .select_as::<(Date, Date, String)>()
            .await?
            .pop()
            .ok_or_else(|| laravel::abort(404))?;
        from = start;
        to = end;
        serde_json::from_str(&raw)?
    } else {
        laravel::abort_if(from > to || to > today, 422)?;
        report(from, to).await?
    };
    let periods = db::query!("SELECT id,starts,ends,state,prepared,reason FROM vat_periods ORDER BY id DESC")
        .select_as::<(u64, Date, Date, String, u64, String)>()
        .await?;
    Ok(inertia::render("Vat", props! {data,from,to,today,periods,version}))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required,one_of(["review","close","reopen","return"]))]
    action: String,
    id: Option<u64>,
    #[validate(required)]
    from: Date,
    #[validate(required)]
    to: Date,
    #[validate(required, max_length(250))]
    reason: String,
}
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(change): Valid<Change>,
) -> laravel::Result<Redirect> {
    let Change {
        action,
        id,
        from,
        to,
        reason,
    } = change;
    let who = actor.id;
    let prepare = action == "review";
    laravel::abort_unless(
        actor.permissions().await?.contains(match action.as_str() {
            "review" => "accounting.prepare_vat",
            "close" => "accounting.close_vat",
            "reopen" => "accounting.reopen_vat",
            _ => "accounting.review_vat",
        }),
        403,
    )?;
    db::transaction(async |_|{
        if from>to||to>super::posting::today().await?||reason.trim().is_empty(){invalid!(reason=>lang::get!("Check the submitted details."));}
        db::query!("LOCK TABLE vat_periods IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        let affected=if prepare{
            let data=report(from,to).await?;
            if data["unclassified"]!=0{invalid!(reason=>lang::get!("Classify all documents before review."));}
            let raw=data.to_string();
            db::query!("INSERT INTO vat_periods(starts,ends,state,snapshot,prepared,reason) SELECT {from},{to},'review',{raw}::text::jsonb,{who},{reason}
                WHERE NOT EXISTS(SELECT 1 FROM vat_periods WHERE state IN ('closed','review') AND starts<={to} AND ends>={from}) RETURNING id").scalar::<u64>().await?
        }else{
            let state=match action.as_str(){"close"=>"closed","return"=>"returned",_=>"reopened"};
            let before=if action=="reopen"{"closed"}else{"review"};
            let raw=if action=="close"{
                let data=report(from,to).await?;
                if data["unclassified"]!=0{invalid!(reason=>lang::get!("Classify all documents before review."));}
                let differs=|key:&str|data[key].as_str().and_then(|v|v.parse::<laravel::numeric::Decimal>().ok())!=data[format!("ledger_{key}")].as_str().and_then(|v|v.parse::<laravel::numeric::Decimal>().ok());
                if data["posting"]==true&&(data["linked"]!=true||differs("input")||differs("output")){
                    invalid!(reason=>lang::get!("Reconcile the VAT ledger first."));
                }
                Some(data.to_string())
            }else{None};
            db::query!("UPDATE vat_periods SET state={state},reviewed={who},reason={reason} WHERE id={id} AND starts={from} AND ends={to} AND state={before} AND prepared<>{who} AND ({raw}::text IS NULL OR snapshot={raw}::text::jsonb) RETURNING id").scalar::<u64>().await?
        };
        let Some(key)=affected else{invalid!(reason=>lang::get!("Check overlap, review state and independent reviewer."));};
        AccessEvent::record(&format!("#{who}"),"vat.period",&format!("VAT:{key}"),json!({"action":action,"from":from,"to":to,"reason":reason})).await
    }).await?;
    Ok(Redirect::to(format!("/accounting/vat?from={from}&to={to}")))
}
