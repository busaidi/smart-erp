use super::decode;
use crate::models::AccessEvent;
use laravel::{db, lang, numeric::Decimal, validation::invalid};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, Serialize)]
struct Part {
    account: u64,
    share: Decimal,
}

pub(super) async fn save(tax: Option<u64>, raw: &str, reason: &str, actor: u64) -> laravel::Result<()> {
    let parts: Vec<Part> = decode(raw)?;
    let Some((tax,sale))=db::query!("SELECT id,side='sale' FROM tax_codes WHERE id={tax} AND active AND side IN ('sale','purchase') AND category IN ('standard','extra') FOR SHARE")
        .select_as::<(u64,bool)>().await?.pop() else{
        invalid!(data=>lang::get!("Check the selected taxes."));
    };
    let total = parts.iter().map(|x| x.share.clone()).sum::<Decimal>();
    if parts.len() > 20
        || (!parts.is_empty() && total != Decimal::from(100))
        || parts
            .iter()
            .any(|x| x.share <= Decimal::default() || x.share.round(3) != x.share)
        || parts
            .iter()
            .map(|x| x.account)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != parts.len()
    {
        invalid!(data=>lang::get!("Use distinct VAT accounts and positive shares totaling 100%."));
    }
    let before = db::query!("SELECT account_id,share FROM vat_distributions WHERE tax_id={tax} ORDER BY account_id")
        .select_as::<(u64, Decimal)>()
        .await?;
    db::query!("DELETE FROM vat_distributions WHERE tax_id={tax}")
        .delete()
        .await?;
    for part in &parts {
        let account = part.account;
        let share = &part.share;
        let purpose = if sale { "output_tax" } else { "input_tax" };
        let kind = if sale { "liability" } else { "asset" };
        // Reserve unmapped accounts for VAT. Never absorb an unrelated ledger balance.
        if db::query!(
            "SELECT id FROM accounts a WHERE a.id={account} AND NOT a.is_group AND a.kind={kind}
            AND NOT EXISTS(SELECT 1 FROM posting_accounts WHERE account_id=a.id AND purpose<>{purpose})
            AND (EXISTS(SELECT 1 FROM vat_ledger_accounts WHERE account_id=a.id AND purpose={purpose})
              OR NOT EXISTS(SELECT 1 FROM journal_entry_lines WHERE account_id=a.id)) FOR SHARE"
        )
        .scalar::<u64>()
        .await?
        .is_none()
        {
            invalid!(data=>lang::get!("Choose a posting account of the required type."));
        }
        db::query!("INSERT INTO vat_distributions(tax_id,account_id,share) VALUES({tax},{account},{share})")
            .insert()
            .await?;
    }
    AccessEvent::record(
        &format!("#{actor}"),
        "vat.distribution",
        &format!("tax:{tax}"),
        json!({"before":before,"after":parts,"reason":reason}),
    )
    .await
}

// Credits consume the original invoice's allocations, even after a configuration change.
// Weight each remaining account by its unreversed balance. The last gets the residual.
pub(crate) async fn allocate(id: u64, sale: bool) -> laravel::Result<Vec<(u64, Decimal)>> {
    let parts=db::query!("SELECT d.original_id,(c->>'id')::bigint,(CASE WHEN {sale} THEN c->>'tax' ELSE c->>'deductible' END)::numeric
        FROM trade_documents d CROSS JOIN LATERAL jsonb_array_elements(d.breakdown) c WHERE d.id={id} AND c->>'category' IN ('standard','extra')")
        .select_as::<(Option<u64>,u64,Decimal)>().await?;
    let mut result = vec![];
    for (original, tax, mut amount) in parts {
        if amount == Decimal::default() {
            continue;
        }
        let weights = if let Some(invoice) = original {
            db::query!(
                "SELECT a.account_id,a.amount-coalesce((
                SELECT sum(b.amount) FROM vat_allocations b JOIN trade_documents n ON n.id=b.document_id
                WHERE n.original_id={invoice} AND b.tax_id={tax} AND b.account_id=a.account_id),0) available
                FROM vat_allocations a WHERE a.document_id={invoice} AND a.tax_id={tax} ORDER BY a.account_id"
            )
            .select_as::<(u64, Decimal)>()
            .await?
        } else {
            db::query!("SELECT account_id,share FROM vat_distributions WHERE tax_id={tax} ORDER BY account_id")
                .select_as::<(u64, Decimal)>()
                .await?
        };
        if weights.is_empty() {
            continue;
        }
        let mut remaining = weights.iter().map(|(_, weight)| weight.clone()).sum::<Decimal>();
        if (original.is_none() && remaining != Decimal::from(100))
            || (original.is_some() && remaining < amount)
            || weights.iter().any(|(_, w)| *w < Decimal::default())
        {
            invalid!(data=>lang::get!("Use distinct VAT accounts and positive shares totaling 100%."));
        }
        for (account, weight) in weights {
            if weight == Decimal::default() {
                continue;
            }
            let allocated = (&amount * &weight / &remaining).round(3);
            amount -= &allocated;
            remaining -= weight;
            if allocated == Decimal::default() {
                continue;
            }
            db::query!("INSERT INTO vat_allocations(document_id,tax_id,account_id,amount,sale) VALUES({id},{tax},{account},{allocated},{sale})").insert().await?;
            result.push((account, if original.is_some() { -allocated } else { allocated }));
        }
    }
    Ok(result)
}
