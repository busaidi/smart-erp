use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One database per company. A null value is an explicit return to inheritance.
    db::query!(
        tx,
        "CREATE TABLE operating_policies (
        id bigserial PRIMARY KEY, key text NOT NULL, party bigint REFERENCES entities(id),
        value text, effective_on date NOT NULL DEFAULT (now() AT TIME ZONE 'Asia/Muscat')::date,
        actor bigint NOT NULL REFERENCES users(id), reason text NOT NULL CHECK(length(trim(reason))>0),
        recorded_at timestamptz NOT NULL DEFAULT now())"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE INDEX policy_history ON operating_policies(key,party,effective_on DESC,id DESC)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE order_policies (
        sale boolean NOT NULL, order_id bigint NOT NULL, terms jsonb NOT NULL, PRIMARY KEY(sale,order_id))"
    )
    .statement()
    .await?;
    Ok(())
}
