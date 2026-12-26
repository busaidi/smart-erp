use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE pos_shifts (
        id bigserial PRIMARY KEY, register varchar(80) NOT NULL, cashier_id bigint NOT NULL REFERENCES users,
        opened_at timestamptz NOT NULL DEFAULT now(), opening numeric(15,3) NOT NULL CHECK(opening>=0),
        counted numeric(15,3) CHECK(counted>=0), closed_at timestamptz,
        CHECK ((closed_at IS NULL) = (counted IS NULL)))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE UNIQUE INDEX open_register ON pos_shifts(lower(register)) WHERE closed_at IS NULL"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE pos_receipts (
        id bigserial PRIMARY KEY, shift_id bigint NOT NULL REFERENCES pos_shifts,
        reference varchar(80) NOT NULL, amount numeric(15,3) NOT NULL CHECK(amount>0),
        created_at timestamptz NOT NULL DEFAULT now(), UNIQUE(shift_id,reference))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE opportunities (
        id bigserial PRIMARY KEY, customer varchar(120) NOT NULL, contact varchar(120) NOT NULL,
        owner_name varchar(120) NOT NULL, expected numeric(15,3) NOT NULL CHECK(expected>=0),
        stage text NOT NULL DEFAULT 'lead' CHECK(stage IN ('lead','qualified','won','lost')))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE fixed_assets (
        id bigserial PRIMARY KEY, code varchar(40) NOT NULL UNIQUE, name varchar(120) NOT NULL,
        acquired date NOT NULL, cost numeric(15,3) NOT NULL CHECK(cost>0),
        months int NOT NULL CHECK(months BETWEEN 1 AND 1200),
        state text NOT NULL DEFAULT 'active' CHECK(state IN ('active','maintenance','retired')))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE projects (
        id bigserial PRIMARY KEY, name varchar(120) NOT NULL, cost_center varchar(80) NOT NULL,
        budget numeric(15,3) NOT NULL CHECK(budget>=0))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE project_tasks (
        id bigserial PRIMARY KEY, project_id bigint NOT NULL REFERENCES projects,
        title varchar(120) NOT NULL, estimate numeric(15,3) NOT NULL CHECK(estimate>=0),
        done boolean NOT NULL DEFAULT false, UNIQUE(project_id,title))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE production_orders (
        id bigserial PRIMARY KEY, product varchar(120) NOT NULL, planned integer NOT NULL CHECK(planned>0),
        finished integer CHECK(finished>=0), waste integer CHECK(waste>=0),
        CHECK ((finished IS NULL) = (waste IS NULL)), CHECK(finished+waste=planned))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE production_materials (
        id bigserial PRIMARY KEY, order_id bigint NOT NULL REFERENCES production_orders,
        material varchar(120) NOT NULL, per_unit numeric(15,3) NOT NULL CHECK(per_unit>0),
        UNIQUE(order_id,material))"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE TABLE exchange_rates (
        id bigserial PRIMARY KEY, currency varchar(3) NOT NULL CHECK(currency ~ '^[A-Z][A-Z][A-Z]$' AND currency<>'OMR'),
        effective date NOT NULL, rate numeric(18,8) NOT NULL CHECK(rate>0),
        UNIQUE(currency,effective))").statement().await?;
    Ok(())
}
