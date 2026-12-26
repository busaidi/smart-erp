use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (SELECT id,code,name,acquired,cost::text,months,state,
         round(cost/months,3)::text AS monthly FROM fixed_assets ORDER BY id DESC) x"
    )
    .select_as::<String>()
    .await?;
    page("assets", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Asset {
    #[validate(required, max_length(40))]
    code: String,
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required)]
    acquired: Date,
    #[validate(required, decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
    cost: Decimal,
    #[validate(required, min_value(1), max_value(1200))]
    months: i32,
}

pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Asset>) -> laravel::Result<Redirect> {
    let Asset {
        code,
        name,
        acquired,
        cost,
        months,
    } = form;
    let code = code.trim().to_uppercase();
    if code.chars().count() > 40 {
        invalid!(code=>lang::get!("Check the submitted details."));
    }
    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO fixed_assets(code,name,acquired,cost,months)
             VALUES({code},{name},{acquired},{cost},{months}) ON CONFLICT DO NOTHING RETURNING id"
        )
        .scalar::<u64>()
        .await?;
        audit(actor.id, "assets", "created", id).await
    })
    .await?;
    saved("/assets")
}

#[laravel::input]
#[validate(authenticated)]
pub struct State {
    #[validate(required)]
    id: u64,
    #[validate(required,one_of(["maintenance","active","retired"]))]
    state: String,
}

pub async fn update(Authenticated(actor): Authenticated<User>, Valid(form): Valid<State>) -> laravel::Result<Redirect> {
    let State { id, state } = form;
    db::transaction(async |_| {
        let changed = db::query!(
            "UPDATE fixed_assets SET state={state} WHERE id={id} AND state<>'retired' AND state<>{state} RETURNING id"
        )
        .scalar::<u64>()
        .await?;
        audit(actor.id, "assets", &state, changed).await
    })
    .await?;
    saved("/assets")
}
