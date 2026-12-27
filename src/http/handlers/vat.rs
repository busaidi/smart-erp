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

#[derive(serde::Deserialize)]
struct Template {
    starts: Date,
    reference: String,
    boxes: Vec<String>,
}

pub(super) async fn templates() -> laravel::Result<Vec<Value>> {
    let rows = db::query!("SELECT to_jsonb(t)::text FROM vat_templates t ORDER BY starts DESC")
        .select_as::<String>()
        .await?;
    rows.into_iter().map(|s| Ok(serde_json::from_str(&s)?)).collect()
}

pub(super) async fn save_template(who: u64, raw: &str, reason: &str) -> laravel::Result<()> {
    let Template {
        starts,
        reference,
        boxes,
    } = super::taxes::decode(raw)?;
    let reference = reference.trim();
    if reference.is_empty()
        || reference.chars().count() > 150
        || boxes.is_empty()
        || boxes.len() > 200
        || boxes.iter().collect::<std::collections::BTreeSet<_>>().len() != boxes.len()
        || boxes
            .iter()
            .any(|b| b.is_empty() || b.trim() != b || b == "?" || b.len() > 30 || b.contains(char::is_control))
    {
        invalid!(data=>lang::get!("Check the VAT return template, effective date and box identifiers."));
    }
    db::query!("LOCK TABLE vat_periods IN SHARE ROW EXCLUSIVE MODE")
        .statement()
        .await?;
    let encoded = json!(boxes).to_string();
    let Some(id) = db::query!(
        "INSERT INTO vat_templates(starts,reference,boxes,recorded_by)
        SELECT {starts},{reference},{encoded}::text::jsonb,{who}
        WHERE NOT EXISTS(SELECT 1 FROM vat_periods WHERE state IN ('closed','review') AND ends>={starts})
        ON CONFLICT DO NOTHING RETURNING id"
    )
    .scalar::<u64>()
    .await?
    else {
        invalid!(data=>lang::get!("Check the VAT return template, effective date and box identifiers."));
    };
    AccessEvent::record(
        &format!("#{who}"),
        "vat.template",
        &format!("template:{id}"),
        json!({"starts":starts,"reference":reference,"boxes":boxes,"reason":reason}),
    )
    .await
}

fn validate_review(data: &Value) -> laravel::Result<()> {
    if data["unclassified"] != 0 {
        invalid!(reason=>lang::get!("Classify all documents before review."));
    }
    if data["crosses_template"] == true || data["unmapped"].as_array().is_some_and(|boxes| !boxes.is_empty()) {
        invalid!(reason=>lang::get!("Select one return template period and map every return box before review."));
    }
    Ok(())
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
    accounts AS (SELECT p.account_id,p.purpose,sum(CASE WHEN p.purpose='input_tax' THEN l.debit-l.credit ELSE l.credit-l.debit END) amount
       FROM vat_ledger_accounts p JOIN journal_entry_lines l ON l.account_id=p.account_id JOIN journal_entries j ON j.id=l.journal_entry_id
       WHERE j.status='posted' AND j.entry_date BETWEEN {from} AND {to} AND p.purpose IN ('input_tax','output_tax')
       AND NOT EXISTS(SELECT 1 FROM vat_settlement_entries s WHERE s.journal_id=j.id) GROUP BY p.account_id,p.purpose),
    ledger AS (SELECT purpose,sum(amount) amount FROM accounts GROUP BY purpose),
    totals AS (SELECT coalesce(sum(output),0) output,coalesce(sum(input),0) input,coalesce(sum(blocked),0) blocked FROM amounts)
    SELECT jsonb_build_object('output',output::text,'input',input::text,'blocked',blocked::text,'balance',(output-input)::text,
       'unclassified',(SELECT count(DISTINCT coalesce(header_id,id)) FROM parts WHERE classification IS DISTINCT FROM 'detailed' OR box='?'),
       'posting',(SELECT coalesce(posting_from<={to},false) FROM company_settings WHERE id=1),
       'linked',(SELECT count(DISTINCT purpose)=2 FROM vat_ledger_accounts),
       'clearing',ARRAY(SELECT a FROM (SELECT account_id,(CASE WHEN purpose='input_tax' THEN -amount ELSE amount END)::text net FROM accounts WHERE amount<>0 ORDER BY account_id) a),
       'ledger_input',coalesce((SELECT amount FROM ledger WHERE purpose='input_tax'),0)::text,
       'ledger_output',coalesce((SELECT amount FROM ledger WHERE purpose='output_tax'),0)::text,
       'rows',ARRAY(SELECT r FROM (SELECT id,invoice,side,order_id,kind,party,product,tax_date,box,code,category,base::text,output::text,input::text,blocked::text FROM amounts ORDER BY tax_date,id,code) r),
       'boxes',ARRAY(SELECT b FROM (SELECT box,sum(base)::text base,sum(output)::text output,sum(input)::text input,sum(blocked)::text blocked FROM amounts GROUP BY box ORDER BY box) b))::text FROM totals").scalar::<String>().await?.ok_or_else(||laravel::abort(500))?;
    let mut data: Value = serde_json::from_str(&raw)?;
    if data["clearing"].as_array().is_some_and(Vec::is_empty)
        && let Some(fields) = data.as_object_mut()
    {
        fields.remove("clearing");
    }
    // Freeze the exact template alongside the period totals. Keep previous internal snapshots readable.
    let active =
        db::query!("SELECT to_jsonb(t)::text FROM vat_templates t WHERE starts<={to} ORDER BY starts DESC LIMIT 1")
            .scalar::<String>()
            .await?;
    if let Some(template) = active {
        let model: Template = serde_json::from_str(&template)?;
        let mut by_box = std::collections::BTreeMap::new();
        if let Some(boxes) = data["boxes"].as_array() {
            for row in boxes {
                if let Some(name) = row["box"].as_str() {
                    by_box.insert(name.to_owned(), row.clone());
                }
            }
        }
        let mut ordered: Vec<Value> = model
            .boxes
            .iter()
            .map(|name| {
                by_box
                    .remove(name)
                    .unwrap_or_else(|| json!({"box":name,"base":"0","input":"0","output":"0","blocked":"0"}))
            })
            .collect();
        data["unmapped"] = json!(by_box.keys().collect::<Vec<_>>());
        ordered.extend(by_box.into_values());
        data["boxes"] = json!(ordered);
        data["crosses_template"] = json!(model.starts > from);
        data["template"] = serde_json::from_str(&template)?;
    }
    Ok(data)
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
    let settlements =
        db::query!("SELECT period_id,journal_id,reversal FROM vat_settlement_entries ORDER BY period_id DESC,reversal")
            .select_as::<(u64, u64, bool)>()
            .await?;
    let eligible=db::query!("SELECT id FROM vat_periods WHERE state='closed' AND snapshot->>'posting'='true' AND ((snapshot->>'input')::numeric<>0 OR (snapshot->>'output')::numeric<>0)").select_as::<u64>().await?;
    Ok(inertia::render(
        "Vat",
        props! {data,from,to,today,periods,version,settlements,eligible},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required,one_of(["review","close","reopen","return","settle","reverse_settlement"]))]
    action: String,
    id: Option<u64>,
    journal: Option<u64>,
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
    let action = change.action.as_str();
    let id = change.id;
    let from = change.from;
    let to = change.to;
    let reason = change.reason.as_str();
    let who = actor.id;
    let prepare = action == "review";
    laravel::abort_unless(
        actor.permissions().await?.contains(match action {
            "review" => "accounting.prepare_vat",
            "close" | "settle" => "accounting.close_vat",
            "reopen" | "reverse_settlement" => "accounting.reopen_vat",
            _ => "accounting.review_vat",
        }),
        403,
    )?;
    db::transaction(async |_|{
        if from>to||to>super::posting::today().await?||reason.trim().is_empty(){invalid!(reason=>lang::get!("Check the submitted details."));}
        db::query!("SELECT id FROM company_settings WHERE id=1 FOR SHARE").scalar::<u64>().await?;
        db::query!("LOCK TABLE vat_periods IN SHARE ROW EXCLUSIVE MODE").statement().await?;
        if matches!(action,"settle"|"reverse_settlement"){return link_settlement(&change,who).await;}
        if action=="reopen" && db::query!("SELECT count(*) FROM vat_settlement_entries WHERE period_id={id}").scalar::<u64>().await?==Some(1){
            invalid!(reason=>lang::get!("Link the reversing settlement journal before reopening."));
        }
        let affected=if prepare{
            let data=report(from,to).await?;
            validate_review(&data)?;
            let raw=data.to_string();
            db::query!("INSERT INTO vat_periods(starts,ends,state,snapshot,prepared,reason) SELECT {from},{to},'review',{raw}::text::jsonb,{who},{reason}
                WHERE NOT EXISTS(SELECT 1 FROM vat_periods WHERE state IN ('closed','review') AND starts<={to} AND ends>={from}) RETURNING id").scalar::<u64>().await?
        }else{
            let state=match action{"close"=>"closed","return"=>"returned",_=>"reopened"};
            let before=if action=="reopen"{"closed"}else{"review"};
            let raw=if action=="close"{
                let data=report(from,to).await?;
                validate_review(&data)?;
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

// A closed VAT period may be cleared by a manual, already posted journal.
// Never issue a second payment or a second journal from this screen.
async fn link_settlement(change: &Change, who: u64) -> laravel::Result<()> {
    use laravel::numeric::Decimal;
    use std::collections::BTreeMap;
    let reverse = change.action == "reverse_settlement";
    let Some(period) = change.id else {
        invalid!(reason=>lang::get!("Check the submitted details."));
    };
    let Some(journal) = change.journal else {
        invalid!(journal=>lang::get!("Check the submitted details."));
    };
    let from = change.from;
    let to = change.to;
    let Some((input,output))=db::query!("SELECT (snapshot->>'input')::numeric,(snapshot->>'output')::numeric FROM vat_periods
            WHERE id={period} AND starts={from} AND ends={to} AND state='closed' AND prepared<>{who} AND snapshot->>'posting'='true'")
        .select_as::<(Decimal,Decimal)>().await?.pop() else {
        invalid!(reason=>lang::get!("Check overlap, review state and independent reviewer."));
    };
    let today = super::posting::today().await?;
    let Some(day)=db::query!("SELECT entry_date FROM journal_entries j
        WHERE j.id={journal} AND j.status='posted' AND j.entry_date BETWEEN {to} AND {today}
        AND NOT EXISTS(SELECT 1 FROM journal_sources s WHERE s.journal_id=j.id)
        AND NOT EXISTS(SELECT 1 FROM vat_periods p WHERE p.id<>{period} AND p.state IN ('review','closed') AND j.entry_date BETWEEN p.starts AND p.ends)
        FOR SHARE").scalar::<Date>().await? else{
        invalid!(journal=>lang::get!("Choose a matching posted VAT settlement journal."));
    };
    let mut expected = BTreeMap::new();
    if reverse {
        let rows=db::query!("SELECT account_id,credit-debit FROM vat_settlement_entries s JOIN journal_entries j ON j.id=s.journal_id
            JOIN journal_entry_lines l ON l.journal_entry_id=s.journal_id WHERE s.period_id={period} AND NOT s.reversal AND j.entry_date<={day}")
            .select_as::<(u64,Decimal)>().await?;
        expected.extend(rows);
    } else {
        let Some(account) =
            db::query!("SELECT account_id FROM posting_accounts WHERE purpose='vat_settlement' FOR SHARE")
                .scalar::<u64>()
                .await?
        else {
            invalid!(journal=>lang::get!("Check the default posting accounts."));
        };
        let clear=db::query!("SELECT (a->>'account_id')::bigint,(a->>'net')::numeric FROM vat_periods p CROSS JOIN LATERAL jsonb_array_elements(p.snapshot->'clearing') a WHERE p.id={period}")
            .select_as::<(u64,Decimal)>().await?;
        if clear.is_empty() || clear.iter().any(|(id, _)| *id == account) {
            invalid!(journal=>lang::get!("Check the default posting accounts."));
        }
        expected.extend(clear);
        expected.insert(account, &input - &output);
    }
    expected.retain(|_, amount| *amount != Decimal::default());
    let actual = db::query!("SELECT account_id,debit-credit FROM journal_entry_lines WHERE journal_entry_id={journal}")
        .select_as::<(u64, Decimal)>()
        .await?;
    if expected.is_empty()
        || actual.len() != expected.len()
        || actual.into_iter().collect::<BTreeMap<_, _>>() != expected
    {
        invalid!(journal=>lang::get!("Choose a matching posted VAT settlement journal."));
    }
    if db::query!("INSERT INTO vat_settlement_entries(period_id,journal_id,reversal,linked_by) VALUES({period},{journal},{reverse},{who}) ON CONFLICT DO NOTHING RETURNING journal_id")
        .scalar::<u64>().await?.is_none() {
        invalid!(journal=>lang::get!("Choose a matching posted VAT settlement journal."));
    }
    AccessEvent::record(
        &format!("#{who}"),
        "vat.settlement",
        &format!("VAT:{period}"),
        json!({"journal":journal,"reversal":reverse,"reason":change.reason}),
    )
    .await
}
