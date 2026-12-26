use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (SELECT id,currency,effective,rate::text
         FROM exchange_rates ORDER BY effective DESC,id DESC) x"
    )
    .select_as::<String>()
    .await?;
    page("currencies", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Rate {
    #[validate(required, max_length(3))]
    currency: String,
    #[validate(required)]
    effective: Date,
    #[validate(required, decimal(0, 8), min_value(0.00000001), max_value(999999999))]
    rate: Decimal,
}

pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Rate>) -> laravel::Result<Redirect> {
    let Rate {
        currency,
        effective,
        rate,
    } = form;
    let currency = currency.to_ascii_uppercase();
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) || currency == "OMR" {
        invalid!(currency=>lang::get!("Enter a three-letter foreign currency code."));
    }
    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO exchange_rates(currency,effective,rate) VALUES({currency},{effective},{rate})
             ON CONFLICT DO NOTHING RETURNING id"
        )
        .scalar::<u64>()
        .await?;
        audit(actor.id, "currencies", "created", id).await
    })
    .await?;
    saved("/currencies")
}
