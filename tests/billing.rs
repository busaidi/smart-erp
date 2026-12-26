use app::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn proposals_keep_original_lines_and_apply_selected_bid(app: Application) -> laravel::Result<()> {
    use app::models::{PurchaseOrder, PurchaseOrderItem};
    let user = User::factory().with_role("admin").create().await?;
    let a = create!(Entity {
        name: "A",
        kind: "both"
    })
    .await?;
    let b = create!(Entity {
        name: "B",
        kind: "supplier"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Parts",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(3)
    })
    .await?;
    let date = "2026-12-26".parse::<laravel::time::civil::Date>().unwrap();
    let so = create!(SalesOrder {
        entity_id: a.id,
        order_number: "Q",
        order_date: date
    })
    .await?;
    let line = create!(SalesOrderItem {
        sales_order_id: so.id,
        inventory_item_id: item.id,
        quantity: 4,
        unit_price: Decimal::from(10)
    })
    .await?;
    let sid = so.id;
    let page = format!("/sales/{sid}");
    app.post(format!("{page}/prices"))
        .acting_as(&user)
        .form([
            ("item_id", item.id.to_string().as_str()),
            ("list_name", "Retail"),
            ("price", "10"),
        ])
        .await
        .assert_redirect_to(&page);
    app.post(format!("{page}/proposals"))
        .acting_as(&user)
        .form([("kind", "quote"), ("reference", "Quote A")])
        .await
        .assert_redirect_to(&page);
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("can_delete", false)
        .equals("can_cancel", true);
    app.get("/sales")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("orders.0.can_delete", false);
    let quote = db::query!("SELECT id FROM order_proposals WHERE sale_id={sid}")
        .scalar::<u64>()
        .await?
        .unwrap()
        .to_string();
    let original = line.id;
    db::query!("UPDATE sales_order_items SET quantity=3 WHERE id={original}")
        .update()
        .await?;
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([("status", "confirmed"), ("proposal_id", quote.as_str())])
        .await
        .assert_invalid(&["status"]);
    db::query!("UPDATE sales_order_items SET quantity=4 WHERE id={original}")
        .update()
        .await?;
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([("status", "confirmed"), ("proposal_id", quote.as_str())])
        .await
        .assert_redirect_to(&page);
    app.assert_database_has("sales_order_items", json!({"id":line.id,"sales_order_id":sid}))
        .await;
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([("status", "cancelled")])
        .await
        .assert_redirect_to(&page);
    app.delete(&page).acting_as(&user).await.assert_invalid(&["order"]);
    let po = create!(PurchaseOrder {
        entity_id: a.id,
        order_number: "R",
        order_date: date
    })
    .await?;
    let pid = po.id;
    let line = create!(PurchaseOrderItem {
        purchase_order_id: pid,
        inventory_item_id: item.id,
        quantity: 8,
        unit_cost: Decimal::from(7)
    })
    .await?;
    let page = format!("/purchases/{pid}");
    app.post(format!("{page}/proposals"))
        .acting_as(&user)
        .form([("kind", "request"), ("reference", "Request A")])
        .await
        .assert_redirect_to(&page);
    app.post(format!("{page}/proposals"))
        .acting_as(&user)
        .json(json!({"kind":"bid","reference":"Bid B","supplier":b.id,"prices":[{"line_id":line.id,"price":"5.500"}]}))
        .await
        .assert_redirect_to(&page);
    let bid = db::query!("SELECT id FROM order_proposals WHERE purchase_id={pid} AND kind='bid'")
        .scalar::<u64>()
        .await?
        .unwrap()
        .to_string();
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([("status", "ordered"), ("proposal_id", bid.as_str())])
        .await
        .assert_redirect_to(&page);
    app.assert_database_has("purchase_orders", json!({"id":pid,"entity_id":b.id,"status":"ordered"}))
        .await;
    app.assert_database_has("purchase_order_items", json!({"id":line.id,"unit_cost":"5.500"}))
        .await;
    Ok(())
}

#[laravel::test]
async fn supplier_price_differences_require_a_reason_and_receipts_are_partial(app: Application) -> laravel::Result<()> {
    use app::models::{PurchaseOrder, PurchaseOrderItem};
    let user = User::factory().with_role("admin").create().await?;
    let supplier = create!(Entity {
        name: "Supplier",
        kind: "supplier"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Parts",
        unit: "pc",
        quantity: 0,
        unit_cost: Decimal::from(0)
    })
    .await?;
    let order = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PART",
        status: "ordered",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    let line = create!(PurchaseOrderItem {
        purchase_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 10,
        unit_cost: Decimal::from(7)
    })
    .await?;
    let page = format!("/purchases/{}", order.id);
    let docs = format!("{page}/documents");
    let key = line.id.to_string();
    let mut invoice = vec![
        ("kind", "invoice"),
        ("quantity", "10"),
        ("line_id", key.as_str()),
        ("expected", "0"),
        ("price", "7.5"),
    ];
    app.post(&docs)
        .acting_as(&user)
        .form(invoice.clone())
        .await
        .assert_invalid(&["reason"]);
    invoice.push(("reason", "New supplier rate"));
    app.post(&docs)
        .acting_as(&user)
        .form(invoice)
        .await
        .assert_redirect_to(&page);
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([
            ("status", "received"),
            ("line_id", key.as_str()),
            ("quantity", "6"),
            ("expected", "0"),
        ])
        .await
        .assert_redirect_to(&page);
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("items.0.delivered", 6)
        .equals("billing.documents.0.quantity", 10);
    app.post(format!("{page}/status"))
        .acting_as(&user)
        .form([("status", "received")])
        .await
        .assert_redirect_to(&page);
    app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":10}))
        .await;
    app.assert_database_has(
        "trade_documents",
        json!({"purchase_id":line.id,"net":"75.000","tax":"0.000"}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn advance_invoice_split_delivery_and_separate_returns(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    app.put("/admin/settings")
        .acting_as(&user)
        .form([("name", "Store"), ("tax_rate", "5")])
        .await
        .assert_redirect_to("/admin/settings");
    app.post("/entities")
        .acting_as(&user)
        .form([
            ("name", "Buyer"),
            ("kind", "customer"),
            ("code", "B1"),
            ("payment_days", "30"),
            ("credit_limit", "20"),
        ])
        .await
        .assert_redirect_to("/entities");
    let buyer = Entity::query().filter(Entity::name.eq("Buyer")).first_or_fail().await?;
    let item = create!(InventoryItem {
        name: "Stock",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(3)
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: buyer.id,
        order_number: "ADV",
        status: "draft",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    let line = create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 10,
        unit_price: Decimal::from(10)
    })
    .await?;
    let page = format!("/sales/{}", order.id);
    let status = format!("{page}/status");
    let docs = format!("{page}/documents");
    let lid = line.id;
    let key = lid.to_string();
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("billing.warning", true);
    app.post(&status)
        .acting_as(&user)
        .form([("status", "confirmed")])
        .await
        .assert_redirect_to(&page);
    for (q, expected) in [("6", "0"), ("4", "6")] {
        let invoice = [
            ("line_id", key.as_str()),
            ("kind", "invoice"),
            ("quantity", q),
            ("expected", expected),
            ("discount", "10"),
        ];
        app.post(&docs)
            .acting_as(&user)
            .form(invoice)
            .await
            .assert_redirect_to(&page);
        app.post(&docs)
            .acting_as(&user)
            .form(invoice)
            .await
            .assert_invalid(&["quantity"]);
        app.post(&status)
            .acting_as(&user)
            .form([("status", "cancelled")])
            .await
            .assert_invalid(&["status"]);
        let delivery = [
            ("status", "fulfilled"),
            ("line_id", key.as_str()),
            ("quantity", q),
            ("expected", expected),
        ];
        app.post(&status)
            .acting_as(&user)
            .form(delivery)
            .await
            .assert_redirect_to(&page);
        app.post(&status)
            .acting_as(&user)
            .form(delivery)
            .await
            .assert_invalid(&["status"]);
        if q == "6" {
            app.get(&page)
                .acting_as(&user)
                .await
                .assert_inertia()
                .equals("can_cancel", false)
                .equals("can_delete", false);
            app.get(format!("/inventory/{}", item.id))
                .acting_as(&user)
                .await
                .assert_inertia()
                .equals("balances.0.reserved", 4);
        }
    }
    app.assert_database_has("trade_documents", json!({"sale_id":lid,"net":"54.000","tax":"2.700"}))
        .await;
    let invoice = db::query!("SELECT id FROM trade_documents WHERE sale_id={lid} AND quantity=6")
        .scalar::<u64>()
        .await?
        .unwrap();
    let movement =
        db::query!("SELECT id FROM inventory_movements WHERE source='sale' AND line_id={lid} AND quantity=6")
            .scalar::<u64>()
            .await?
            .unwrap();
    for (kind, original, balance) in [("note", invoice, 0), ("return", movement, 2)] {
        let source = original.to_string();
        let request = [
            ("kind", kind),
            ("line_id", key.as_str()),
            ("original_id", source.as_str()),
            ("quantity", "2"),
            ("expected", "0"),
            ("reason", "Damaged"),
        ];
        app.post(&docs)
            .acting_as(&user)
            .form(request)
            .await
            .assert_redirect_to(&page);
        let mut excess = request;
        excess[3] = ("quantity", "5");
        excess[4] = ("expected", "2");
        app.post(&docs)
            .acting_as(&user)
            .form(excess)
            .await
            .assert_invalid(&["quantity"]);
        app.post(&docs)
            .acting_as(&user)
            .form(request)
            .await
            .assert_invalid(&["quantity"]);
        app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":balance}))
            .await;
    }
    app.assert_database_has(
        "trade_documents",
        json!({"original_id":invoice,"net":"18.000","tax":"0.900"}),
    )
    .await;
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("items.0.delivered", 10);
    Ok(())
}
