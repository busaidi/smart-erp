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
