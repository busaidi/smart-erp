use super::super::policies;
use laravel::numeric::Decimal;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Terms {
    timing: String,
    execution: String,
    invoice: String,
    deliveries: BTreeMap<u64, BTreeMap<u64, i64>>,
    pub month_end: bool,
    pub(super) variance: String,
    pub(super) tax_review: bool,
    tolerance: Decimal,
    lines: BTreeMap<u64, Limits>,
    can_finish: bool,
}

#[derive(Serialize)]
struct Limits {
    invoice: i64,
    execution: i64,
    #[serde(skip)]
    unbilled: i64,
    #[serde(skip)]
    pending: i64,
}

#[derive(db::FromRow)]
struct Progress {
    id: u64,
    quantity: i64,
    delivered: i64,
    billed: i64,
    credited: i64,
    returned: i64,
}

// The original order remains the hard ceiling. A correction reduces cover for the
// opposite step, without reopening a completed delivery or an issued invoice.
fn available(remaining: i64, cover: i64, mode: &str) -> i64 {
    let permitted = remaining.min(cover.max(0));
    if !matches!(mode, "partial" | "delivery") && permitted < remaining {
        0
    } else {
        permitted
    }
}

impl Terms {
    pub async fn load(side: &str, order: u64) -> laravel::Result<Self> {
        let sale = side == "sale";
        let read = |key: &'static str| policies::for_order(sale, order, key);
        let timing = read(if sale { "sale_billing" } else { "purchase_billing" }).await?;
        let execution = read(if sale { "delivery_parts" } else { "receipt_parts" }).await?;
        let invoice = read(if sale {
            "sale_invoice_parts"
        } else {
            "purchase_invoice_parts"
        })
        .await?;
        let mut deliveries = BTreeMap::new();
        let timing = if invoice == "delivery" {
            let rows=db::query!("SELECT m.delivery_id,m.line_id,m.quantity-coalesce((SELECT sum(d.quantity) FROM trade_documents d WHERE d.movement_id=m.id),0)::bigint
                FROM inventory_movements m WHERE m.source={side} AND m.document_id={order} AND m.delivery_id IS NOT NULL
                AND NOT EXISTS(SELECT 1 FROM trade_documents d WHERE d.delivery_id=m.delivery_id)")
                .select_as::<(u64,u64,i64)>().await?;
            for (delivery, line, quantity) in rows {
                if quantity > 0 {
                    deliveries
                        .entry(delivery)
                        .or_insert_with(BTreeMap::new)
                        .insert(line, quantity);
                }
            }
            "after_execution".to_owned()
        } else {
            timing
        };
        let month_end = read(if sale { "sale_due" } else { "purchase_due" }).await? == "month_end";
        let (variance, tolerance) = if sale {
            (String::new(), Decimal::default())
        } else {
            let mode = read("supplier_variance").await?;
            let tolerance = read("supplier_tolerance")
                .await?
                .parse::<Decimal>()
                .map_err(|_| laravel::abort(500))?;
            (mode, tolerance)
        };
        let progress = db::query!(
            "SELECT l.id,l.quantity,l.delivered,
            coalesce(sum(d.quantity) FILTER (WHERE d.kind='invoice'),0)::bigint billed,
            coalesce(sum(d.quantity) FILTER (WHERE d.kind='note'),0)::bigint credited,
            coalesce(sum(d.quantity) FILTER (WHERE d.kind='return'),0)::bigint returned
            FROM trade_lines l LEFT JOIN trade_documents d ON
            (l.side='sale' AND d.sale_id=l.id) OR (l.side='purchase' AND d.purchase_id=l.id)
            WHERE l.side={side} AND l.order_id={order} GROUP BY l.id,l.quantity,l.delivered"
        )
        .select_as::<Progress>()
        .await?;
        let mut lines = BTreeMap::new();
        for line in progress {
            let pending = line.quantity - line.delivered;
            let unbilled = line.quantity - line.billed;
            let gap = (line.delivered - line.returned) - (line.billed - line.credited);
            let billable = if timing == "after_execution" { gap } else { unbilled };
            let movable = if timing == "before_execution" { -gap } else { pending };
            lines.insert(
                line.id,
                Limits {
                    invoice: available(unbilled, billable, &invoice),
                    execution: available(pending, movable, &execution),
                    unbilled,
                    pending,
                },
            );
        }
        let can_finish = lines.values().all(|l| l.execution == l.pending);
        if execution == "order" && !can_finish {
            for l in lines.values_mut() {
                l.execution = 0;
            }
        }
        if invoice == "order" && lines.values().any(|l| l.invoice != l.unbilled) {
            for l in lines.values_mut() {
                l.invoice = 0;
            }
        }
        Ok(Self {
            timing,
            execution,
            invoice,
            month_end,
            deliveries,
            tax_review: !sale && read("purchase_tax_review").await? == "review",
            variance,
            tolerance,
            lines,
            can_finish,
        })
    }

    pub async fn record_execution(&self, movements: &[u64]) -> laravel::Result<()> {
        let Some(&delivery) = movements.first() else {
            invalid!(status=>lang::get!("Check the remaining quantity."));
        };
        if self.invoice == "delivery" {
            let ids = serde_json::to_string(movements)?;
            db::query!("UPDATE inventory_movements SET delivery_id={delivery} WHERE id IN (SELECT value::bigint FROM jsonb_array_elements_text({ids}::text::jsonb))").update().await?;
        }
        Ok(())
    }

    pub fn check_execution(&self, line: Option<u64>, quantity: Option<i64>) -> laravel::Result<()> {
        match line {
            None if self.can_finish => Ok(()),
            Some(id) => {
                let Some(limit) = self.lines.get(&id) else {
                    invalid!(status=>lang::get!("Check the remaining quantity."));
                };
                if self.execution == "order" && self.lines.iter().any(|(&key, l)| key != id && l.pending > 0) {
                    invalid!(status=>lang::get!("Complete the entire order in one operation."));
                }
                if self.execution != "partial" && quantity != Some(limit.pending) {
                    invalid!(status=>lang::get!("Complete the remaining line quantity in one operation."));
                }
                if quantity.is_some_and(|q| q <= limit.execution) {
                    return Ok(());
                }
                invalid!(status=>lang::get!("Invoice the required quantities before delivery or receipt."));
            }
            _ => invalid!(status=>lang::get!("Invoice the required quantities before delivery or receipt.")),
        }
    }

    pub fn check_invoice(
        &self,
        delivery: Option<u64>,
        rows: &[(super::Document, Option<Vec<u64>>)],
    ) -> laravel::Result<()> {
        if self.invoice == "delivery" {
            let valid = delivery
                .and_then(|id| self.deliveries.get(&id))
                .is_some_and(|expected| {
                    expected.len() == rows.len()
                        && rows
                            .iter()
                            .all(|(row, _)| expected.get(&row.line_id) == Some(&row.quantity))
                });
            if !valid {
                invalid!(quantity=>lang::get!("Invoice every remaining line of one unbilled delivery or receipt."));
            }
        } else if delivery.is_some() {
            invalid!(quantity=>lang::get!("Check the submitted details."));
        }
        if self.invoice == "order" && rows.len() != self.lines.values().filter(|l| l.unbilled > 0).count() {
            invalid!(quantity=>lang::get!("Complete the entire order in one operation."));
        }
        for (row, _) in rows {
            let Some(limit) = self.lines.get(&row.line_id) else {
                return Err(laravel::abort(404));
            };
            if !matches!(self.invoice.as_str(), "partial" | "delivery") && row.quantity != limit.unbilled {
                invalid!(quantity=>lang::get!("Complete the remaining line quantity in one operation."));
            }
            if row.quantity > limit.unbilled {
                invalid!(quantity=>lang::get!("Check the remaining quantity."));
            }
            if row.quantity > limit.invoice {
                invalid!(quantity=>lang::get!("Deliver or receive the required quantities before invoicing."));
            }
        }
        Ok(())
    }

    pub fn check_price(&self, order: &Decimal, given: &Decimal) -> laravel::Result<()> {
        let difference = if given > order { given - order } else { order - given };
        let allowed = match self.variance.as_str() {
            "reason" | "review" => true,
            "exact" => difference == Decimal::default(),
            "amount" => difference <= self.tolerance,
            "percent" => difference * Decimal::from(100) <= order * &self.tolerance,
            _ => false,
        };
        if !allowed {
            invalid!(price=>lang::get!("The supplier unit price exceeds the allowed variance."));
        }
        Ok(())
    }
}

// A first invoice must be possible if fulfilment depends on it. A full-order
// invoice additionally needs grouped issuance and a batch that fits the limit.
pub(crate) async fn verify_cycle(sale: bool, id: u64) -> laravel::Result<()> {
    let timing = policies::for_order(sale, id, if sale { "sale_billing" } else { "purchase_billing" }).await?;
    let invoice = policies::for_order(
        sale,
        id,
        if sale {
            "sale_invoice_parts"
        } else {
            "purchase_invoice_parts"
        },
    )
    .await?;
    if invoice == "delivery" && timing == "before_execution" {
        invalid!(status=>lang::get!("Invoicing by delivery requires fulfilment before invoicing."));
    }
    let entire = matches!(invoice.as_str(), "order" | "delivery");
    let side = if sale { "sale" } else { "purchase" };
    if entire || timing == "before_execution" {
        let count = if entire {
            db::query!("SELECT count(*) FROM trade_lines WHERE side={side} AND order_id={id}")
                .scalar::<i64>()
                .await?
                .unwrap_or_default() as usize
        } else {
            1
        };
        if count > 500 {
            invalid!(status=>lang::get!("Complete the entire order in one operation."));
        }
        super::taxes::issue_rules(sale, id).await?.check_batch(count)?;
    }
    Ok(())
}
