use laravel::db::{self,Transaction};

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()> {
    db::query!(tx,"ALTER TABLE entities ADD code varchar(50) UNIQUE, ADD tax_number varchar(50),
        ADD shipping_address varchar(255), ADD payment_days integer CHECK(payment_days BETWEEN 0 AND 3650),
        ADD credit_limit numeric(16,3) CHECK(credit_limit>=0), ADD attachment text").statement().await?;
    db::query!(tx,"ALTER TABLE sales_order_items ADD delivered bigint NOT NULL DEFAULT 0 CHECK(delivered BETWEEN 0 AND quantity)").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_order_items ADD delivered bigint NOT NULL DEFAULT 0 CHECK(delivered BETWEEN 0 AND quantity)").statement().await?;
    db::query!(tx,"UPDATE sales_order_items l SET delivered=quantity FROM sales_orders o WHERE l.sales_order_id=o.id AND o.status='fulfilled'").update().await?;
    db::query!(tx,"UPDATE purchase_order_items l SET delivered=quantity FROM purchase_orders o WHERE l.purchase_order_id=o.id AND o.status='received'").update().await?;
    db::query!(tx,"CREATE TABLE trade_documents(
        id bigserial PRIMARY KEY, sale_id bigint REFERENCES sales_order_items(id), purchase_id bigint REFERENCES purchase_order_items(id),
        CHECK(num_nonnulls(sale_id,purchase_id)=1), entity_id bigint NOT NULL REFERENCES entities(id),
        kind text NOT NULL CHECK(kind IN ('invoice','note','return')), original_id bigint REFERENCES trade_documents(id),
        movement_id bigint REFERENCES inventory_movements(id), quantity bigint NOT NULL CHECK(quantity>0),
        price numeric(16,3) NOT NULL, discount numeric(6,3) NOT NULL, rate numeric(6,3) NOT NULL,
        net numeric(26,3) NOT NULL,tax numeric(26,3) NOT NULL,reason varchar(250),
        issued date NOT NULL DEFAULT ((now() AT TIME ZONE 'Asia/Muscat')::date),due date NOT NULL,
        party text NOT NULL,company text NOT NULL,product text NOT NULL, actor_id bigint NOT NULL REFERENCES users(id),
        created_at timestamptz NOT NULL DEFAULT now())").statement().await?;
    db::query!(tx,"CREATE INDEX trade_sales ON trade_documents(sale_id)").statement().await?;
    db::query!(tx,"CREATE INDEX trade_purchases ON trade_documents(purchase_id)").statement().await?;
    db::query!(tx,"CREATE VIEW trade_lines AS
        SELECT 'sale' AS side,l.id,l.sales_order_id AS order_id,l.inventory_item_id,l.quantity,l.delivered,l.unit_price AS price,l.warehouse_id,l.tag FROM sales_order_items l
        UNION ALL SELECT 'purchase',l.id,l.purchase_order_id,l.inventory_item_id,l.quantity,l.delivered,l.unit_cost,l.warehouse_id,l.tag FROM purchase_order_items l").statement().await?;
    db::query!(tx,"CREATE TABLE order_proposals(
        id bigserial PRIMARY KEY, sale_id bigint REFERENCES sales_orders(id),purchase_id bigint REFERENCES purchase_orders(id),
        CHECK(num_nonnulls(sale_id,purchase_id)=1),kind text NOT NULL CHECK(kind IN ('quote','request','bid')),
        entity_id bigint NOT NULL REFERENCES entities(id),reference varchar(100) NOT NULL,
        lines jsonb NOT NULL,actor_id bigint NOT NULL REFERENCES users(id),created_at timestamptz NOT NULL DEFAULT now(),
        accepted_by bigint REFERENCES users(id), accepted_at timestamptz)").statement().await?;
    db::query!(tx,"CREATE TABLE sale_prices(list_name varchar(80) NOT NULL,item_id bigint REFERENCES inventory_items(id) ON DELETE CASCADE,price numeric(13,3) NOT NULL CHECK(price>0),PRIMARY KEY(list_name,item_id))").statement().await?;
    db::query!(tx,"ALTER TABLE sales_orders ADD was_approved boolean NOT NULL DEFAULT false").statement().await?;
    db::query!(tx,"ALTER TABLE purchase_orders ADD was_approved boolean NOT NULL DEFAULT false").statement().await?;
    db::query!(tx,"UPDATE sales_orders SET was_approved=true WHERE status<>'draft'").update().await?;
    db::query!(tx,"UPDATE purchase_orders SET was_approved=true WHERE status<>'draft'").update().await?;
    Ok(())
}
