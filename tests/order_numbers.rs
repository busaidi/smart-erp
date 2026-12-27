use app::models::{Entity, InventoryItem, User};
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*};

#[laravel::test]
async fn branch_numbers_skip_manual_entries_and_restart_by_type_branch_and_year(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let party = create!(Entity {
        name: "Business",
        kind: "both"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Part",
        unit: "pc",
        quantity: 0,
        unit_cost: Decimal::default()
    })
    .await?
    .id;
    db::query!("INSERT INTO branches(id,name) VALUES (110,'Second')")
        .insert()
        .await?;
    db::query!("INSERT INTO warehouses(id,branch_id,name) VALUES(2,110,'Remote'),(3,1,'Nearby')")
        .insert()
        .await?;
    let url = "/admin/settings/policies";
    for (path, prefix, table, key) in [
        ("/sales", "SO", "sales_orders", "sale_numbers"),
        ("/purchases", "PO", "purchase_orders", "purchase_numbers"),
    ] {
        let reserved = format!("{prefix}-B1-2026-0001");
        app.post(path)
            .acting_as(&admin)
            .json(json!({"entity_id":party,"order_number":reserved,"order_date":"2026-01-01"}))
            .await
            .assert_valid(&["order_number"]);
        app.post(url)
            .acting_as(&admin)
            .json(json!({"key":key,"value":"branch_year","reason":"Branch series"}))
            .await
            .assert_redirect_to(url);
        let body = |number: &str, request: &str, year: i32, warehouses: &[u64]| {
            let rows = warehouses
                .iter()
                .map(|warehouse| {
                    json!({
                      "item":item,"warehouse":warehouse,"price":"4","qty":"1","tag":"","expenses":"0",
                      "spec":{"description":"Part","discount":"0","fixed":false,"taxes":[],"reason":""}
                    })
                })
                .collect::<Vec<_>>();
            json!({"entity_id":party,"order_number":number,"order_date":format!("{year}-02-12"),
                "data":json!({"revision":"","key":format!("{prefix}-{request}"),"rebate":"0","rows":rows}).to_string()})
        };
        for bad in [
            body("custom", "manual", 2026, &[1]),
            body("AUTO", "empty", 2026, &[]),
            body("AUTO", "mixed", 2026, &[1, 2]),
            body("AUTO", "invalid", 2026, &[u64::MAX]),
        ] {
            app.post(path)
                .acting_as(&admin)
                .json(bad)
                .await
                .assert_invalid(&["order_number"]);
        }
        for (suffix, year, warehouses) in [
            ("B1-2026-0002", 2026, &[1, 3][..]),
            ("B110-2026-0001", 2026, &[2][..]),
            ("B1-2027-0001", 2027, &[1][..]),
            ("B1-2026-0003", 2026, &[3][..]),
        ] {
            app.post(path)
                .acting_as(&admin)
                .json(body("AUTO", suffix, year, warehouses))
                .await
                .assert_valid(&["order_number", "data"]);
            app.assert_database_has(table, json!({"order_number":format!("{prefix}-{suffix}")}))
                .await;
        }
        app.assert_database_has(table, json!({"order_number":reserved})).await;
    }
    Ok(())
}
