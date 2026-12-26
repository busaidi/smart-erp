use super::*;

pub async fn index() -> laravel::Result<Page> {
    let rows = db::query!(
        "SELECT row_to_json(x)::text FROM (
         SELECT s.id,s.register,s.cashier_id,u.name AS cashier,s.opening::text,s.counted::text,
         (s.opened_at AT TIME ZONE 'Asia/Muscat')::date AS opened,
         (s.opening+COALESCE(sum(r.amount),0))::text AS expected,
         (s.counted-s.opening-COALESCE(sum(r.amount),0))::text AS difference,
         COALESCE(json_agg(json_build_object('reference',r.reference,'amount',r.amount::text)
         ORDER BY r.id DESC) FILTER(WHERE r.id IS NOT NULL),'[]') AS receipts
         FROM pos_shifts s JOIN users u ON s.cashier_id=u.id LEFT JOIN pos_receipts r ON r.shift_id=s.id
         GROUP BY s.id,u.name ORDER BY s.closed_at IS NULL DESC,s.id DESC) x"
    )
    .select_as::<String>()
    .await?;
    page("pos", rows).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct Shift {
    #[validate(required, max_length(80))]
    register: String,
    #[validate(required, decimal(0, 3), min_value(0), max_value(999999999999.999))]
    opening: Decimal,
}

pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Shift>) -> laravel::Result<Redirect> {
    let Shift { register, opening } = form;
    let cashier = actor.id;
    db::transaction(async |_| {
        let id = db::query!(
            "INSERT INTO pos_shifts(register,opening,cashier_id) VALUES({register},{opening},{cashier}) ON CONFLICT DO NOTHING RETURNING id"
        ).scalar::<u64>().await?;
        audit(cashier, "pos", "opened", id).await
    })
    .await?;
    saved("/pos")
}

#[laravel::input]
#[validate(authenticated)]
pub struct Cash {
    #[validate(required)]
    id: u64,
    #[validate(required,one_of(["receipt","close"]))]
    action: String,
    #[validate(max_length(80))]
    reference: Option<String>,
    #[validate(required, decimal(0, 3), min_value(0), max_value(999999999999.999))]
    amount: Decimal,
}

pub async fn update(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Cash>) -> laravel::Result<Redirect> {
    let Cash {
        id,
        action,
        reference,
        amount,
    } = form;
    db::transaction(async |_| {
        let owner = db::query!(
            "SELECT cashier_id FROM pos_shifts WHERE id={id} AND closed_at IS NULL FOR UPDATE"
        ).scalar::<u64>().await?;
        let Some(owner) = owner else {
            invalid!(status=>lang::get!("Shift is not open."));
        };
        laravel::abort_unless(owner == actor.id || actor.is_admin(), 403)?;
        let changed = if action == "receipt" {
            let Some(reference) = reference.filter(|s| !s.trim().is_empty()) else {
                invalid!(reference=>lang::get!("Enter a receipt reference."));
            };
            if amount <= Decimal::from(0) {
                invalid!(amount=>lang::get!("Enter a positive amount."));
            }
            db::query!(
                "INSERT INTO pos_receipts(shift_id,reference,amount) VALUES({id},{reference},{amount}) ON CONFLICT DO NOTHING RETURNING shift_id"
            ).scalar::<u64>().await?
        } else {
            db::query!(
                "UPDATE pos_shifts SET closed_at=now(),counted={amount} WHERE id={id} RETURNING id"
            ).scalar::<u64>().await?
        };
        audit(actor.id, "pos", &action, changed).await
    })
    .await?;
    saved("/pos")
}
