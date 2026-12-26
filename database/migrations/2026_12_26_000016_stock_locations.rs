use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx,"CREATE SEQUENCE stock_document_seq").statement().await?;
    db::query!(tx,"CREATE TABLE warehouses (id bigserial PRIMARY KEY,name varchar(100) NOT NULL UNIQUE,branch_id bigint NOT NULL REFERENCES branches(id))").statement().await?;
    db::query!(tx,"INSERT INTO warehouses(name,branch_id) VALUES ('المستودع الرئيسي',1)").insert().await?;
    db::query!(tx,"ALTER TABLE inventory_items ADD COLUMN tracking varchar(10) NOT NULL DEFAULT 'plain' CHECK(tracking IN ('plain','batch','serial')),
        ADD COLUMN barcode varchar(80) UNIQUE, ADD COLUMN category varchar(100), ADD COLUMN pack_unit varchar(50),
        ADD COLUMN pack_size bigint NOT NULL DEFAULT 1 CHECK(pack_size BETWEEN 1 AND 1000000),
        ADD CONSTRAINT nonnegative_quantity CHECK(quantity>=0)").statement().await?;
    db::query!(tx,"CREATE TABLE stock_balances (item_id bigint REFERENCES inventory_items(id) ON DELETE CASCADE,
        warehouse_id bigint REFERENCES warehouses(id), tag varchar(100) NOT NULL DEFAULT '', expires date,
        quantity bigint NOT NULL CHECK(quantity>=0),PRIMARY KEY(item_id,warehouse_id,tag))").statement().await?;
    db::query!(tx,"INSERT INTO stock_balances(item_id,warehouse_id,quantity) SELECT id,1,quantity FROM inventory_items").insert().await?;
    db::query!(tx,"CREATE FUNCTION initial_stock() RETURNS trigger AS $$
        BEGIN INSERT INTO stock_balances(item_id,warehouse_id,quantity) VALUES(NEW.id,1,NEW.quantity); RETURN NEW; END;
        $$ LANGUAGE plpgsql").statement().await?;
    db::query!(tx,"CREATE TRIGGER inventory_initial_stock AFTER INSERT ON inventory_items FOR EACH ROW EXECUTE FUNCTION initial_stock()").statement().await?;
    db::query!(tx,"ALTER TABLE inventory_movements ADD COLUMN warehouse_id bigint NOT NULL DEFAULT 1 REFERENCES warehouses(id),
        ADD COLUMN tag varchar(100), ADD COLUMN expires date, ADD COLUMN actor_id bigint REFERENCES users(id),
        ADD COLUMN unit_cost numeric(16,6), ADD COLUMN source varchar(24), ADD COLUMN document_id bigint,
        ADD COLUMN line_id bigint").statement().await?;
    db::query!(tx,"ALTER TABLE sales_order_items ADD COLUMN warehouse_id bigint NOT NULL DEFAULT 1 REFERENCES warehouses(id), ADD COLUMN tag varchar(100)").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_order_items ADD COLUMN warehouse_id bigint NOT NULL DEFAULT 1 REFERENCES warehouses(id), ADD COLUMN tag varchar(100), ADD COLUMN expires date, ADD COLUMN expenses numeric(13,3) NOT NULL DEFAULT 0 CHECK(expenses>=0)").statement().await?;
    db::query!(tx,"CREATE INDEX reservation_lookup ON sales_order_items(inventory_item_id,warehouse_id,tag,sales_order_id)").statement().await?;
    db::query!(tx,"CREATE TABLE stock_counts (id bigserial PRIMARY KEY,item_id bigint NOT NULL REFERENCES inventory_items(id),
        warehouse_id bigint NOT NULL REFERENCES warehouses(id),tag varchar(100) NOT NULL DEFAULT '',expected bigint NOT NULL,
        counted bigint NOT NULL CHECK(counted>=0),reason varchar(250) NOT NULL,actor_id bigint NOT NULL REFERENCES users(id),
        approved_by bigint REFERENCES users(id),created_at timestamptz NOT NULL DEFAULT NOW())").statement().await?;
    Ok(())
}
