use app::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use totp_rs::{Builder, Secret};

#[laravel::test]
async fn authentication_requires_a_fresh_code_after_enrollment(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    let secret = Secret::generate();
    let raw = secret.to_base32();
    let code = Builder::new()
        .with_secret(secret)
        .build()
        .unwrap()
        .generate_current()
        .to_string();
    app.post("/security")
        .acting_as(&user)
        .with_session(json!({(format!("setup_{}",user.id)):raw}))
        .form([
            ("password", "password"),
            ("action", "confirm"),
            ("token", code.as_str()),
        ])
        .await
        .assert_redirect_to("/security");
    let id = user.id;
    app.get("/security")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("enabled", true)
        .equals("secret", serde_json::Value::Null);
    assert_eq!(
        db::query!("SELECT count(*) FROM recovery_tokens WHERE user_id={id}")
            .scalar::<i64>()
            .await?,
        Some(8)
    );
    let login = [
        ("email", user.email.as_str()),
        ("password", "password"),
        ("token", code.as_str()),
    ];
    app.post("/login")
        .form(login)
        .await
        .assert_invalid(&["token"])
        .assert_guest();
    db::query!("UPDATE authenticators SET last_step=0 WHERE user_id={id}")
        .update()
        .await?;
    app.post("/login").form(login).await.assert_authenticated_as(&user);
    app.post("/login")
        .form(login)
        .await
        .assert_invalid(&["token"])
        .assert_guest();
    db::query!("INSERT INTO recovery_tokens VALUES({id},encode(sha256('sample-recovery'::bytea),'hex'))")
        .insert()
        .await?;
    let recovery = [
        ("email", user.email.as_str()),
        ("password", "password"),
        ("token", "sample-recovery"),
    ];
    app.post("/login").form(recovery).await.assert_authenticated_as(&user);
    app.post("/login")
        .form(recovery)
        .await
        .assert_invalid(&["token"])
        .assert_guest();
    assert_eq!(
        db::query!(
            "SELECT count(*) FROM access_events WHERE details LIKE '%sample-recovery%' OR details LIKE '%'||{raw}||'%'"
        )
        .scalar::<i64>()
        .await?,
        Some(0)
    );
    Ok(())
}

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
