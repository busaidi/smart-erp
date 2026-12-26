use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (SELECT o.id,o.product,o.planned,o.finished,o.waste,
         COALESCE(json_agg(json_build_object('material',m.material,'per_unit',m.per_unit::text,
         'total',(m.per_unit*o.planned)::text) ORDER BY m.id) FILTER(WHERE m.id IS NOT NULL),'[]') AS materials
         FROM production_orders o LEFT JOIN production_materials m ON m.order_id=o.id GROUP BY o.id ORDER BY o.id DESC) x"
    ).select_as::<String>().await?;
    page("manufacturing", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Order {
    #[validate(required, max_length(120))]
    product: String,
    #[validate(required, min_value(1), max_value(1000000000))]
    planned: i32,
}
pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Order>) -> laravel::Result<Redirect> {
    let Order { product, planned } = form;
    db::transaction(async |_| {
        let id = db::query!("INSERT INTO production_orders(product,planned) VALUES({product},{planned}) RETURNING id")
            .scalar::<u64>()
            .await?;
        audit(actor.id, "manufacturing", "created", id).await
    })
    .await?;
    saved("/manufacturing")
}

#[laravel::input]
#[validate(authenticated)]
pub struct Production {
    #[validate(required)]
    id: u64,
    #[validate(max_length(120))]
    material: Option<String>,
    #[validate(decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
    per_unit: Option<Decimal>,
    #[validate(min_value(0), max_value(1000000000))]
    finished: Option<i32>,
}
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Production>,
) -> laravel::Result<Redirect> {
    let Production {
        id,
        material,
        per_unit,
        finished,
    } = form;
    db::transaction(async |_| {
        if db::query!(
            "SELECT id FROM production_orders WHERE id={id} AND finished IS NULL FOR UPDATE"
        ).scalar::<u64>().await?.is_none() {
            invalid!(status=>lang::get!("Production order is not open."));
        }
        let (action, changed) = match (material, per_unit, finished) {
            (Some(material), Some(per_unit), None) if !material.trim().is_empty() => {
                ("material_added", db::query!(
                    "INSERT INTO production_materials(order_id,material,per_unit)
                     VALUES({id},{material},{per_unit}) ON CONFLICT DO NOTHING RETURNING order_id"
                ).scalar::<u64>().await?)
            }
            (None, None, Some(output)) => ("completed", db::query!(
                "UPDATE production_orders SET finished={output},waste=planned-{output}
                 WHERE id={id} AND planned>={output} AND EXISTS(SELECT 1 FROM production_materials WHERE order_id={id}) RETURNING id"
            ).scalar::<u64>().await?),
            _ => invalid!(status=>lang::get!("Check the submitted details.")),
        };
        audit(actor.id, "manufacturing", action, changed).await
    })
    .await?;
    saved("/manufacturing")
}
