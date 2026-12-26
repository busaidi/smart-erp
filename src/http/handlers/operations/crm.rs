use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (SELECT id,customer,contact,owner_name,expected::text,stage FROM opportunities ORDER BY id DESC) x"
    ).select_as::<String>().await?;
    page("crm", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Opportunity {
    #[validate(required, max_length(120))]
    customer: String,
    #[validate(required, max_length(120))]
    contact: String,
    #[validate(required, max_length(120))]
    owner_name: String,
    #[validate(required, decimal(0, 3), min_value(0), max_value(999999999999.999))]
    expected: Decimal,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<Opportunity>,
) -> laravel::Result<Redirect> {
    let Opportunity {
        customer,
        contact,
        owner_name,
        expected,
    } = form;
    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO opportunities(customer,contact,owner_name,expected)
             VALUES({customer},{contact},{owner_name},{expected}) RETURNING id"
        )
        .scalar::<u64>()
        .await?;
        audit(actor.id, "crm", "created", id).await
    })
    .await?;
    saved("/crm")
}

#[laravel::input]
#[validate(authenticated)]
pub struct Stage {
    #[validate(required)]
    id: u64,
    #[validate(required,one_of(["qualified","won","lost"]))]
    stage: String,
}

pub async fn update(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Stage>) -> laravel::Result<Redirect> {
    let Stage { id, stage } = form;
    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE opportunities SET stage={stage} WHERE id={id} AND
             ((stage='lead' AND {stage} IN ('qualified','lost')) OR (stage='qualified' AND {stage} IN ('won','lost'))) RETURNING id"
        ).scalar::<u64>().await?;
        audit(actor.id, "crm", &stage, changed).await
    })
    .await?;
    saved("/crm")
}
