use app::models::{Entity, InventoryItem, User};
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*};

#[laravel::test]
async fn ten_thousand_lines_use_paginated_results(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let member = User::factory().with_role("sales").create().await?;
    let customer = create!(Entity {
        name: "Client",
        kind: "customer"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Test",
        unit: "pc",
        quantity: 100,
        unit_cost: Decimal::from(1)
    })
    .await?
    .id;
    db::query!("WITH orders AS (INSERT INTO sales_orders(entity_id,order_number,status,order_date,created_at,updated_at)
        SELECT {customer},'SO-'||n,'fulfilled',current_date,now(),now() FROM generate_series(1,100) n RETURNING id),
        lines AS (INSERT INTO sales_order_items(sales_order_id,inventory_item_id,quantity,delivered,unit_price,created_at,updated_at)
        SELECT id,{item},1,1,2,now(),now() FROM orders CROSS JOIN generate_series(1,100) RETURNING id)
        INSERT INTO inventory_movements(inventory_item_id,kind,quantity,source,line_id,created_at,updated_at)
        SELECT {item},'out',1,'sale',id,now(),now() FROM lines").statement().await?;
    // Simulate the statistics available after PostgreSQL processes a bulk import.
    db::query!("ANALYZE inventory_movements,sales_order_items,sales_orders")
        .statement()
        .await?;
    let start = std::time::Instant::now();
    app.get("/reports")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("totals.sales_revenue", "20000.000");
    app.get("/reports/activity?warehouse=1&branch=1")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("report.rows", 50)
        .equals("report.totals.0.amount", "20000.000");
    eprintln!("10k overview and activity: {:?}", start.elapsed());
    app.get(format!("/reports/activity?export=xlsx&party={customer}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("report.rows", 100)
        .equals("report.totals.0.amount", "20000.000");
    app.get("/reports/activity?export=xlsx")
        .acting_as(&member)
        .await
        .assert_status(403);
    app.get("/reports/activity?branch=99999")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("report.rows", 0);
    Ok(())
}
