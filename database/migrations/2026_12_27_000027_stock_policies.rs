use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE warehouses ADD reservation text NOT NULL DEFAULT 'confirmation'
        CHECK(reservation IN ('confirmation','dispatch','deferred')),
        ADD hold_minutes integer CHECK(hold_minutes BETWEEN 1 AND 525600),
        ADD count_review numeric(15,3) CHECK(count_review>=0)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE sales_order_items ADD reservation text NOT NULL DEFAULT 'confirmation'
        CHECK(reservation IN ('confirmation','dispatch','deferred')),ADD reserved_until timestamptz"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE stock_counts ADD last_movement bigint,ADD replaced boolean NOT NULL DEFAULT false"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE TABLE stock_transfers(
        id bigint PRIMARY KEY, request_key uuid NOT NULL UNIQUE,
        item_id bigint NOT NULL REFERENCES inventory_items(id), tag text NOT NULL,
        origin bigint NOT NULL REFERENCES warehouses(id), destination bigint NOT NULL REFERENCES warehouses(id),
        quantity bigint NOT NULL CHECK(quantity>0), received bigint NOT NULL DEFAULT 0 CHECK(received BETWEEN 0 AND quantity),
        CHECK(origin<>destination))").statement().await?;
    db::query!(
        tx,
        "CREATE INDEX open_stock_transfers ON stock_transfers(item_id,tag) WHERE received<quantity"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE TABLE stock_thresholds(item_id bigint REFERENCES inventory_items(id) ON DELETE CASCADE,
        warehouse_id bigint REFERENCES warehouses(id),threshold integer NOT NULL CHECK(threshold>=0),
        PRIMARY KEY(item_id,warehouse_id))"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE VIEW stock_availability AS
        SELECT b.*,coalesce(r.reserved,0)::bigint reserved,
        CASE WHEN b.expires < (now() AT TIME ZONE 'Asia/Muscat')::date THEN 0 ELSE b.quantity-coalesce(r.reserved,0)::bigint END available
        FROM stock_balances b LEFT JOIN (
        SELECT inventory_item_id item_id,warehouse_id,coalesce(tag,'') tag,sum(quantity-delivered) reserved
        FROM sales_order_items l JOIN sales_orders o ON o.id=l.sales_order_id
        WHERE o.status='confirmed' AND l.reservation='confirmation' AND (l.reserved_until IS NULL OR l.reserved_until>statement_timestamp()) GROUP BY 1,2,3) r USING(item_id,warehouse_id,tag)").statement().await?;
    db::query!(
        tx,
        "CREATE VIEW stock_by_location AS
        SELECT coalesce(b.item_id,t.item_id) item_id, coalesce(b.warehouse_id,t.warehouse_id) warehouse_id,
        coalesce(b.physical,0)::bigint physical,coalesce(b.available,0)::bigint available,t.threshold
        FROM (SELECT item_id,warehouse_id,sum(quantity) physical,sum(available) available
        FROM stock_availability GROUP BY 1,2) b FULL JOIN stock_thresholds t USING(item_id,warehouse_id)"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE INDEX lot_receipts ON inventory_movements(inventory_item_id,warehouse_id,tag,id) WHERE kind='in'"
    )
    .statement()
    .await?;
    db::query!(tx, "ALTER TABLE inventory_movements ADD freight numeric(13,3)")
        .statement()
        .await?;
    db::query!(
        tx,
        "CREATE FUNCTION freight_part(total numeric,start_qty numeric,part_qty numeric,units numeric)
        RETURNS numeric LANGUAGE SQL IMMUTABLE STRICT AS $$
        SELECT round(total*(start_qty+part_qty)/units,3)-round(total*start_qty/units,3)
        $$"
    )
    .statement()
    .await?;
    Ok(())
}
