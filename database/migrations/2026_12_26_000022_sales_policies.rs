use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE sales_policies(
        id bigserial PRIMARY KEY,
        customer bigint REFERENCES entities(id),
        item bigint REFERENCES inventory_items(id),
        list_name varchar(80),
        discount_limit numeric(6,3) CHECK(discount_limit BETWEEN 0 AND 100),
        quote_required boolean,
        CHECK(item IS NULL OR quote_required IS NULL),
        UNIQUE NULLS NOT DISTINCT(customer,item))"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE sales_orders ADD pricing_editor bigint, ADD pricing_snapshot jsonb"
    )
    .statement()
    .await?;
    Ok(())
}
