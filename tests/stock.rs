use app::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn expired_batches_are_unavailable_and_failed_transfers_roll_back(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let item = create!(InventoryItem {
        name: "Batch",
        tracking: "batch",
        unit: "pc",
        quantity: 0,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let page = format!("/inventory/{}", item.id);
    let url = format!("{page}/movements");
    app.post(&url)
        .acting_as(&admin)
        .form([
            ("kind", "in"),
            ("quantity", "3"),
            ("tag", "old"),
            ("expires", "2000-01-01"),
        ])
        .await
        .assert_redirect_to(&page);
    app.post(&url)
        .acting_as(&admin)
        .form([
            ("kind", "transfer"),
            ("quantity", "2"),
            ("tag", "old"),
            ("destination", "999"),
        ])
        .await
        .assert_invalid(&["warehouse_id"]);
    app.assert_database_has("stock_balances", json!({"item_id":item.id,"tag":"old","quantity":3}))
        .await;
    app.assert_database_missing(
        "inventory_movements",
        json!({"inventory_item_id":item.id,"source":"transfer"}),
    )
    .await;
    let entity = create!(Entity {
        name: "Customer",
        kind: "customer"
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: entity.id,
        order_number: "EXP",
        status: "draft",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 1,
        tag: Some("old".to_owned()),
        unit_price: Decimal::from(5)
    })
    .await?;
    app.post(format!("/sales/{}/status", order.id))
        .acting_as(&admin)
        .form([("status", "confirmed")])
        .await
        .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn weighted_average_includes_allocated_freight(app: Application) -> laravel::Result<()> {
    use app::models::{PurchaseOrder, PurchaseOrderItem};
    let admin = User::factory().with_role("admin").create().await?;
    let supplier = create!(Entity {
        name: "Supplier",
        kind: "supplier"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Goods",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(5)
    })
    .await?;
    for (number, expenses, expected) in [("A", 0, "6.000"), ("B", 2, "6.400")] {
        let order = create!(PurchaseOrder {
            entity_id: supplier.id,
            order_number: number,
            status: "ordered",
            order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
        })
        .await?;
        create!(PurchaseOrderItem {
            purchase_order_id: order.id,
            inventory_item_id: item.id,
            quantity: 10,
            unit_cost: Decimal::from(7),
            expenses: Decimal::from(expenses)
        })
        .await?;
        app.post(format!("/purchases/{}/status", order.id))
            .acting_as(&admin)
            .form([("status", "received")])
            .await
            .assert_redirect_to(format!("/purchases/{}", order.id));
        app.assert_database_has("inventory_items", json!({"id":item.id,"unit_cost":expected}))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn tracked_balances_move_once_and_counts_require_approval(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let staff = User::factory().with_role("inventory").create().await?;
    app.post("/warehouses")
        .acting_as(&admin)
        .form([("name", "B"), ("branch_id", "1")])
        .await
        .assert_redirect_to("/inventory");
    let warehouse = laravel::db::query!("SELECT id FROM warehouses WHERE name='B'")
        .scalar::<u64>()
        .await?
        .unwrap();
    let destination = warehouse.to_string();
    for mode in ["serial", "batch"] {
        app.post("/inventory")
            .acting_as(&admin)
            .form([
                ("name", mode),
                ("unit", "piece"),
                ("tracking", mode),
                ("quantity", "0"),
                ("unit_cost", "1.125"),
                ("reorder_level", "1"),
            ])
            .await
            .assert_redirect_to("/inventory");
        let item = InventoryItem::query()
            .filter(InventoryItem::name.eq(mode))
            .first_or_fail()
            .await?;
        let page = format!("/inventory/{}", item.id);
        let url = format!("{page}/movements");
        let inbound = [
            ("kind", "in"),
            ("quantity", "1"),
            ("tag", "X"),
            ("expires", "2035-01-01"),
        ];
        app.post(&url)
            .acting_as(&staff)
            .form(inbound)
            .await
            .assert_redirect_to(&page);
        if mode == "serial" {
            app.post(&url)
                .acting_as(&staff)
                .form(inbound)
                .await
                .assert_invalid(&["tag"]);
        } else {
            app.post(&url)
                .acting_as(&staff)
                .form([
                    ("kind", "in"),
                    ("quantity", "1"),
                    ("tag", "X"),
                    ("expires", "2036-01-01"),
                ])
                .await
                .assert_invalid(&["expires"]);
        }
        app.post(&url)
            .acting_as(&staff)
            .form([
                ("kind", "transfer"),
                ("quantity", "1"),
                ("tag", "X"),
                ("destination", destination.as_str()),
            ])
            .await
            .assert_redirect_to(&page);
        app.assert_database_has(
            "stock_balances",
            json!({"item_id":item.id,"tag":"X","warehouse_id":warehouse,"quantity":1}),
        )
        .await;
        app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":1}))
            .await;
        app.post(&url)
            .acting_as(&staff)
            .form([
                ("kind", "out"),
                ("quantity", "1"),
                ("warehouse_id", destination.as_str()),
                ("tag", "X"),
            ])
            .await
            .assert_redirect_to(&page);
        app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":0}))
            .await;
    }
    let item = create!(InventoryItem {
        name: "Grams",
        unit: "g",
        quantity: 0,
        unit_cost: Decimal::from(1),
        pack_unit: Some("kg".to_owned()),
        pack_size: 1000
    })
    .await?;
    let page = format!("/inventory/{}", item.id);
    app.post(format!("{page}/movements"))
        .acting_as(&staff)
        .form([("kind", "in"), ("quantity", "0.125"), ("pack", "1")])
        .await
        .assert_redirect_to(&page);
    app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":125}))
        .await;
    app.post(format!("{page}/counts"))
        .acting_as(&staff)
        .form([("warehouse_id", "1"), ("counted", "120"), ("reason", "Damage")])
        .await
        .assert_redirect_to(&page);
    let approve = format!("{page}/counts/approve");
    let id = item.id;
    let count = laravel::db::query!("SELECT id FROM stock_counts WHERE item_id={id}")
        .scalar::<u64>()
        .await?
        .unwrap()
        .to_string();
    app.post(&approve)
        .acting_as(&staff)
        .form([("count_id", count.as_str())])
        .await
        .assert_status(403);
    app.post(&approve)
        .acting_as(&admin)
        .form([("count_id", count.as_str())])
        .await
        .assert_redirect_to(&page);
    app.post(&approve)
        .acting_as(&admin)
        .form([("count_id", count.as_str())])
        .await
        .assert_status(404);
    app.get(&page)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("balances.0.quantity", 120)
        .equals("item.quantity", 120);
    Ok(())
}

#[laravel::test]
async fn reservations_block_other_orders_and_manual_withdrawals(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let entity = create!(Entity {
        name: "Customer",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Stock",
        unit: "box",
        quantity: 10,
        unit_cost: Decimal::from(5)
    })
    .await?;
    let mut urls = vec![];
    for (number, qty) in [("A", 7), ("B", 6)] {
        let order = create!(SalesOrder {
            entity_id: entity.id,
            order_number: number,
            status: "draft",
            order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
        })
        .await?;
        create!(SalesOrderItem {
            sales_order_id: order.id,
            inventory_item_id: item.id,
            quantity: qty,
            unit_price: Decimal::from(8)
        })
        .await?;
        urls.push(format!("/sales/{}/status", order.id));
    }
    let (first, second) = tokio::join!(
        async {
            app.post(&urls[0])
                .acting_as(&admin)
                .form([("status", "confirmed")])
                .await
        },
        async {
            app.post(&urls[1])
                .acting_as(&admin)
                .form([("status", "confirmed")])
                .await
        }
    );
    let winner = SalesOrder::query()
        .filter(SalesOrder::status.eq("confirmed"))
        .first_or_fail()
        .await?;
    if winner.order_number == "B" {
        second.assert_valid(&["status"]);
        first.assert_invalid(&["status"]);
        app.post(&urls[1])
            .acting_as(&admin)
            .form([("status", "cancelled")])
            .await
            .assert_valid(&["status"]);
        app.post(&urls[0])
            .acting_as(&admin)
            .form([("status", "confirmed")])
            .await
            .assert_valid(&["status"]);
        app.get(format!("/inventory/{}", item.id))
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals("balances.0.reserved", 7);
        return Ok(());
    }
    first.assert_valid(&["status"]);
    second.assert_invalid(&["status"]);
    app.post(format!("/inventory/{}/movements", item.id))
        .acting_as(&admin)
        .form([("kind", "out"), ("quantity", "4")])
        .await
        .assert_invalid(&["quantity"]);
    app.get(format!("/inventory/{}", item.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 7);
    app.post(&urls[0])
        .acting_as(&admin)
        .form([("status", "cancelled")])
        .await
        .assert_valid(&["status"]);
    app.post(&urls[1])
        .acting_as(&admin)
        .form([("status", "confirmed")])
        .await
        .assert_valid(&["status"]);
    app.get(format!("/inventory/{}", item.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 6);
    Ok(())
}

#[laravel::test]
async fn staged_transfers_preserve_ownership_and_prevent_replay(app: Application) -> laravel::Result<()> {
    use laravel::db;
    let admin = User::factory().with_role("admin").create().await?;
    let item = create!(InventoryItem {
        name: "Custody",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let id = item.id;
    let page = format!("/inventory/{id}");
    let url = format!("{page}/movements");
    let destination = db::query!("INSERT INTO warehouses(name,branch_id) VALUES('Remote',1) RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post("/admin/settings/policies")
        .acting_as(&admin)
        .form([
            ("key", "stock_transfer"),
            ("value", "staged"),
            ("reason", "Review custody"),
        ])
        .await
        .assert_redirect_to("/admin/settings/policies");
    let dispatch = json!({"kind":"transfer","quantity":6,"destination":destination,"request_key":"10203040-aaaa-1111-bbbb-100000000000"});
    app.post(&url)
        .acting_as(&admin)
        .json(dispatch.clone())
        .await
        .assert_redirect_to(&page);
    app.post(&url).acting_as(&admin).json(dispatch).await.assert_status(422);
    let transfer = db::query!("SELECT id FROM stock_transfers WHERE item_id={id}")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(&url)
        .acting_as(&admin)
        .form([("kind", "out"), ("quantity", "5")])
        .await
        .assert_invalid(&["quantity"]);
    app.get(&page)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("item.quantity", 10)
        .equals("balances.0.quantity", 4);
    for (expected, qty, valid) in [(0, 3, true), (0, 3, false), (3, 4, false), (3, 3, true)] {
        let response = app
            .post(&url)
            .acting_as(&admin)
            .json(json!({"kind":"receive_transfer","transfer_id":transfer,"expected":expected,"quantity":qty}))
            .await;
        if valid {
            response.assert_redirect_to(&page);
        } else {
            response.assert_status(422);
        }
    }
    app.get(&page)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("item.quantity", 10)
        .equals("balances.1.quantity", 6)
        .equals("transfers", json!([]));
    app.post(format!("{page}/reorder"))
        .acting_as(&admin)
        .json(json!({"warehouse_id":destination,"threshold":0}))
        .await
        .assert_redirect_to(&page);
    app.assert_database_has(
        "stock_thresholds",
        json!({"item_id":id,"warehouse_id":destination,"threshold":0}),
    )
    .await;
    app.post(format!("{page}/reorder"))
        .acting_as(&admin)
        .json(json!({"warehouse_id":destination}))
        .await
        .assert_redirect_to(&page);
    app.assert_database_missing("stock_thresholds", json!({"item_id":id,"warehouse_id":destination}))
        .await;
    Ok(())
}

#[laravel::test]
async fn deferred_shortage_waits_for_supply_without_negative_issues(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let entity = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "On demand",
        unit: "pc",
        quantity: 5,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: entity.id,
        order_number: "BACK",
        status: "draft",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 7,
        unit_price: Decimal::from(10)
    })
    .await?;
    let url = format!("/sales/{}/status", order.id);
    app.post("/warehouses/policy")
        .acting_as(&admin)
        .form([
            ("warehouse_id", "1"),
            ("reservation", "deferred"),
            ("reason", "Backorder"),
        ])
        .await
        .assert_redirect_to("/inventory");
    app.post(&url)
        .acting_as(&admin)
        .form([("status", "confirmed")])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id));
    app.post("/warehouses/policy")
        .acting_as(&admin)
        .form([
            ("warehouse_id", "1"),
            ("reservation", "confirmation"),
            ("reason", "Revert"),
        ])
        .await
        .assert_redirect_to("/inventory");
    let stock = format!("/inventory/{}", item.id);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 0)
        .equals("balances.0.available", 5);
    app.post(&url)
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_invalid(&["status"]);
    app.post(format!("{stock}/movements"))
        .acting_as(&admin)
        .form([("kind", "in"), ("quantity", "2")])
        .await
        .assert_redirect_to(&stock);
    app.post(&url)
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id));
    app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":0}))
        .await;
    Ok(())
}

#[laravel::test]
async fn expense_allocation_is_exact_and_preserved_on_partial_receipt(app: Application) -> laravel::Result<()> {
    use app::http::handlers::order_lines;
    use app::models::{PurchaseOrder, PurchaseOrderItem};
    use laravel::db;
    let admin = User::factory().with_role("admin").create().await?;
    let supplier = create!(Entity {
        name: "Supplier",
        kind: "supplier"
    })
    .await?;
    let order = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "FREIGHT",
        status: "draft",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    let id = order.id;
    let order_url = format!("/purchases/{id}");
    let endpoint = format!("{order_url}/expenses");
    for name in ["First", "Second", "Third"] {
        let item = create!(InventoryItem {
            name,
            unit: "pc",
            quantity: 0,
            unit_cost: Decimal::from(2)
        })
        .await?;
        create!(PurchaseOrderItem {
            purchase_order_id: id,
            inventory_item_id: item.id,
            quantity: 3,
            unit_cost: Decimal::from(5)
        })
        .await?;
    }
    for basis in ["weight", "value", "quantity"] {
        app.post("/admin/settings/policies")
            .acting_as(&admin)
            .form([("key", "expense_split"), ("value", basis), ("reason", "Freight basis")])
            .await
            .assert_redirect_to("/admin/settings/policies");
        let revision = order_lines::revision("purchase", id).await?;
        let request = json!({"revision":revision,"basis":basis,"total":"1.000"});
        if basis == "weight" {
            app.post(&endpoint)
                .acting_as(&admin)
                .json(request.clone())
                .await
                .assert_status(422);
            app.post(&endpoint)
                .acting_as(&admin)
                .json(json!({"revision":revision,"basis":basis,"total":"1.000","weights":["1","2","1"]}))
                .await
                .assert_redirect_to(&order_url);
            app.assert_database_has(
                "purchase_order_items",
                json!({"purchase_order_id":id,"expenses":"0.500"}),
            )
            .await;
        } else {
            app.post(&endpoint)
                .acting_as(&admin)
                .json(request)
                .await
                .assert_redirect_to(&order_url);
        }
    }
    let rows =
        db::query!("SELECT id,expenses::text FROM purchase_order_items WHERE purchase_order_id={id} ORDER BY id")
            .select_as::<(u64, String)>()
            .await?;
    assert_eq!(
        rows.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(),
        ["0.333", "0.334", "0.333"]
    );
    let status = format!("{order_url}/status");
    app.post(&status)
        .acting_as(&admin)
        .form([("status", "ordered")])
        .await
        .assert_redirect_to(&order_url);
    let lid = rows[1].0;
    for expected in 0..3 {
        app.post(&status)
            .acting_as(&admin)
            .json(json!({"status":"received","line_id":lid,"quantity":1,"expected":expected}))
            .await
            .assert_redirect_to(&order_url);
    }
    let freight =
        db::query!("SELECT sum(freight)::text FROM inventory_movements WHERE source='purchase' AND line_id={lid}")
            .scalar::<String>()
            .await?;
    assert_eq!(freight.as_deref(), Some("0.334"));
    app.post(&status)
        .acting_as(&admin)
        .form([("status", "received")])
        .await
        .assert_redirect_to(&order_url);
    assert_eq!(
        db::query!("SELECT sum(freight)::text FROM inventory_movements WHERE source='purchase' AND document_id={id}")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("1.000")
    );
    Ok(())
}

#[laravel::test]
async fn timed_hold_releases_only_remaining_units_after_partial_dispatch(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let entity = create!(Entity {
        name: "Customer",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Held",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: entity.id,
        order_number: "HOLD",
        status: "draft",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    let line = create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 7,
        unit_price: Decimal::from(10)
    })
    .await?;
    let url = format!("/sales/{}/status", order.id);
    app.post("/warehouses/policy")
        .acting_as(&admin)
        .form([
            ("warehouse_id", "1"),
            ("reservation", "confirmation"),
            ("hold_minutes", "30"),
            ("reason", "Hold"),
        ])
        .await
        .assert_redirect_to("/inventory");
    app.post(&url)
        .acting_as(&admin)
        .form([("status", "confirmed")])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id));
    let stock = format!("/inventory/{}", item.id);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 7)
        .equals("balances.0.available", 3);
    let lid = line.id;
    app.post(&url)
        .acting_as(&admin)
        .json(json!({"status":"fulfilled","quantity":2,"line_id":lid,"expected":0}))
        .await
        .assert_redirect_to(format!("/sales/{}", order.id));
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 5)
        .equals("balances.0.available", 3);
    assert_eq!(laravel::db::query!("UPDATE sales_order_items SET reserved_until=now()-interval '1 second' WHERE id={lid} AND reserved_until>now()").update().await?,1);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("balances.0.reserved", 0)
        .equals("balances.0.available", 8);
    app.post(format!("{stock}/movements"))
        .acting_as(&admin)
        .form([("kind", "out"), ("quantity", "6")])
        .await
        .assert_redirect_to(&stock);
    app.post(&url)
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn location_count_review_threshold_and_intervening_movement_require_recount(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let other = User::factory().with_role("admin").create().await?;
    let item = create!(InventoryItem {
        name: "Adjustment",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let stock = format!("/inventory/{}", item.id);
    let id = item.id;
    app.post("/warehouses/policy")
        .acting_as(&admin)
        .form([
            ("warehouse_id", "1"),
            ("reservation", "confirmation"),
            ("count_review", "4"),
            ("reason", "Audit"),
        ])
        .await
        .assert_redirect_to("/inventory");
    app.post(format!("{stock}/counts"))
        .acting_as(&admin)
        .form([("warehouse_id", "1"), ("counted", "8"), ("reason", "Damage")])
        .await
        .assert_redirect_to(&stock);
    let count_id = laravel::db::query!("SELECT id FROM stock_counts WHERE item_id={id}")
        .scalar::<u64>()
        .await?
        .unwrap()
        .to_string();
    let approve = format!("{stock}/counts/approve");
    app.post(&approve)
        .acting_as(&admin)
        .form([("count_id", count_id.as_str())])
        .await
        .assert_invalid(&["status"]);
    for kind in ["in", "out"] {
        app.post(format!("{stock}/movements"))
            .acting_as(&admin)
            .form([("kind", kind), ("quantity", "2")])
            .await
            .assert_redirect_to(&stock);
    }
    app.post(&approve)
        .acting_as(&other)
        .form([("count_id", count_id.as_str())])
        .await
        .assert_invalid(&["count_id"]);
    app.post(format!("{stock}/counts"))
        .acting_as(&admin)
        .form([("warehouse_id", "1"), ("counted", "10"), ("reason", "Recount")])
        .await
        .assert_redirect_to(&stock);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("counts", json!([]));
    app.assert_database_has("inventory_items", json!({"id":id,"quantity":10}))
        .await;
    Ok(())
}

#[laravel::test]
async fn lot_suggestions_exclude_expired_and_reserved_lots_and_respect_location_alerts(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let customer = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "Tracked",
        unit: "pc",
        tracking: "batch",
        quantity: 0,
        unit_cost: Decimal::from(2)
    })
    .await?;
    let stock = format!("/inventory/{}", item.id);
    for (tag, expiry) in [
        ("oldest", "2099-05-01"),
        ("expired", "2000-01-01"),
        ("reserved", "2099-01-01"),
        ("earliest", "2099-02-01"),
    ] {
        app.post(format!("{stock}/movements"))
            .acting_as(&admin)
            .form([("kind", "in"), ("quantity", "2"), ("tag", tag), ("expires", expiry)])
            .await
            .assert_redirect_to(&stock);
    }
    let order = create!(SalesOrder {
        entity_id: customer.id,
        order_number: "RESERVED",
        status: "confirmed",
        order_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 2,
        unit_price: Decimal::from(5),
        tag: Some("reserved".to_string())
    })
    .await?;
    for (value, first, second) in [("expiry", "earliest", "oldest"), ("oldest", "oldest", "earliest")] {
        app.post("/admin/settings/policies")
            .acting_as(&admin)
            .form([("key", "lot_suggestion"), ("value", value), ("reason", "Batch order")])
            .await
            .assert_redirect_to("/admin/settings/policies");
        app.get("/sales/create")
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals(
                "editor.balances",
                json!([[item.id, 1, first, 2], [item.id, 1, second, 2]]),
            );
    }
    app.post("/admin/settings/policies")
        .acting_as(&admin)
        .form([
            ("key", "reorder_basis"),
            ("value", "available"),
            ("reason", "Alert basis"),
        ])
        .await
        .assert_redirect_to("/admin/settings/policies");
    app.post(format!("{stock}/reorder"))
        .acting_as(&admin)
        .form([("warehouse_id", "1"), ("threshold", "5")])
        .await
        .assert_redirect_to(&stock);
    app.get("/work")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("stock.0.3", 4)
        .equals("stock.0.4", 5);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("locations.0.2", 8)
        .equals("locations.0.3", 4);
    let wh = laravel::db::query!("INSERT INTO warehouses(name,branch_id) VALUES('South',1) RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(format!("{stock}/movements"))
        .acting_as(&admin)
        .json(json!({"kind":"in","quantity":7,"warehouse_id":wh,"tag":"south","expires":"2099-01-01"}))
        .await
        .assert_redirect_to(&stock);
    app.get(&stock)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("item.quantity", 15)
        .equals("locations.0.3", 4)
        .equals("locations.1.3", 7);
    app.get("/inventory")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("available.0.1", 11);
    Ok(())
}
