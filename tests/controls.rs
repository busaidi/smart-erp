use app::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn scope_and_equal_approval_threshold_are_enforced(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let staff = User::factory().with_role("sales").create().await?;
    app.post("/admin/controls")
        .acting_as(&admin)
        .form([("kind", "journal"), ("threshold", "0"), ("reason", "Review")])
        .await
        .assert_invalid(&["threshold"]);
    let buyer = create!(Entity {
        name: "Client",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Stock",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(3)
    })
    .await?;
    app.post("/admin/controls")
        .acting_as(&admin)
        .form([("kind", "sale"), ("threshold", "20"), ("reason", "Review")])
        .await
        .assert_redirect_to("/work");
    app.post("/sales")
        .acting_as(&staff)
        .json(json!({"entity_id":buyer.id,"order_number":"CHECK","order_date":"2026-12-26"}))
        .await
        .assert_valid(&["order_number"]);
    let order = SalesOrder::query()
        .filter(SalesOrder::order_number.eq("CHECK"))
        .first_or_fail()
        .await?;
    create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 2,
        unit_price: Decimal::from(10)
    })
    .await?;
    let url = format!("/sales/{}", order.id);
    app.post(format!("{url}/status"))
        .acting_as(&staff)
        .form([("status", "confirmed")])
        .await
        .assert_invalid(&["status"]);
    app.post(format!("{url}/status"))
        .acting_as(&admin)
        .form([("status", "confirmed")])
        .await
        .assert_redirect_to(&url);
    let wh = db::query!("INSERT INTO warehouses(name,branch_id) VALUES('Other',1) RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    for (warehouse, n) in [(1, 1), (wh, 0)] {
        app.post("/admin/controls")
            .acting_as(&admin)
            .json(json!({"kind":"scope","user_id":staff.id,"warehouses":[warehouse],"reason":"Assignment"}))
            .await
            .assert_redirect_to("/work");
        app.get("/work")
            .acting_as(&staff)
            .await
            .assert_inertia()
            .has_count("orders", n)
            .equals("scoped", true);
    }
    create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        warehouse_id: wh,
        quantity: 1,
        unit_price: Decimal::from(4)
    })
    .await?;
    app.get("/work")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .has_count("orders", 0);
    app.get("/work")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("orders", 1);
    app.get(&url).acting_as(&staff).await.assert_status(403);
    app.get("/reports").acting_as(&staff).await.assert_status(403);
    app.get("/dashboard")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .missing("stats.sales_orders");
    Ok(())
}
