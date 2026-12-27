use app::models::{Account, Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

const URL: &str = "/accounting/treasury";

#[laravel::test]
async fn bank_transfers_match_both_accounts_independently(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    activate().await?;
    let mut other = String::new();
    for kind in ["cash", "bank"] {
        let account = create!(Account {
            code: format!("other-{kind}"),
            name: kind,
            kind: "asset"
        })
        .await?;
        app.post("/admin/settings/accounts")
            .acting_as(&admin)
            .json(json!({"purpose":format!("additional_{kind}"),"account_id":account.id}))
            .await
            .assert_redirect_to("/admin/settings");
        other = format!("{kind}:{}", account.id);
    }
    let date = db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date::text")
        .scalar::<String>()
        .await?
        .unwrap();
    app.post(URL).acting_as(&admin).json(json!({"reference":"T1","kind":"transfer","fund":"bank","destination":other,"description":"Transfer","amount":"50","entry_date":date})).await.assert_redirect_to(URL);
    assert_eq!(balance("bank").await?, -50);
    assert_eq!(balance(&other).await?, 50);
    let id = db::query!("SELECT id FROM treasury_vouchers WHERE reference='T1'")
        .scalar::<u64>()
        .await?
        .unwrap();
    for (fund, amount) in [("bank", "-50"), (other.as_str(), "50")] {
        let request = json!({"action":"match","fund":fund,"amount":amount,"id":id,"reason":"REF1"});
        app.post(format!("{URL}/corrections"))
            .acting_as(&admin)
            .json(request.clone())
            .await
            .assert_redirect_to(URL);
        app.post(format!("{URL}/corrections"))
            .acting_as(&admin)
            .json(request)
            .await
            .assert_status(422);
    }
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("matches", 2)
        .has_count("funds", 4);
    Ok(())
}

#[laravel::test]
async fn supplier_partial_receipt_advance_allocation_and_return(app: Application) -> laravel::Result<()> {
    use app::models::{PurchaseOrder, PurchaseOrderItem};
    let admin = User::factory().with_role("admin").create().await?;
    let vendor = create!(Entity {
        name: "Vendor",
        kind: "supplier"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "B",
        unit: "pc",
        quantity: 0,
        unit_cost: Decimal::from(0)
    })
    .await?;
    let order = create!(PurchaseOrder {
        entity_id: vendor.id,
        order_date: "2026-01-01".parse::<laravel::time::civil::Date>().unwrap(),
        order_number: "PO",
        status: "ordered"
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
    let lid = line.id;
    let today = db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date::text")
        .scalar::<String>()
        .await?
        .unwrap();
    let request = json!({"reference":"P1","kind":"payment","entity_id":vendor.id,"fund":"bank","amount":"20","description":"Advance","entry_date":today});
    app.post(URL)
        .acting_as(&admin)
        .json(request.clone())
        .await
        .assert_status(422);
    app.assert_database_empty("treasury_vouchers").await;
    activate().await?;
    app.post(URL)
        .acting_as(&admin)
        .json(request)
        .await
        .assert_redirect_to(URL);
    let voucher = db::query!("SELECT id FROM treasury_vouchers WHERE reference='P1'")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(format!("{page}/status"))
        .acting_as(&admin)
        .json(json!({"status":"received","line_id":lid,"quantity":6,"expected":0}))
        .await
        .assert_redirect_to(&page);
    assert_eq!(balance("received_unbilled").await?, -42);
    let docs = format!("{page}/documents");
    app.post(&docs)
        .acting_as(&admin)
        .json(json!({"kind":"invoice","line_id":lid,"quantity":6,"expected":0}))
        .await
        .assert_redirect_to(&page);
    let invoice = db::query!("SELECT id FROM trade_documents WHERE purchase_id={lid}")
        .scalar::<u64>()
        .await?
        .unwrap();
    let movement = db::query!("SELECT id FROM inventory_movements WHERE line_id={lid} AND source='purchase'")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(format!("{URL}/allocations"))
        .acting_as(&admin)
        .json(json!({"voucher_id":voucher,"invoice_id":invoice,"amount":"20","expected":"20"}))
        .await
        .assert_redirect_to(URL);
    app.post(format!("{URL}/corrections"))
        .acting_as(&admin)
        .json(json!({"action":"match","id":voucher,"reason":"Bank-1","amount":"-20"}))
        .await
        .assert_redirect_to(URL);
    for (kind, key) in [("return", movement), ("note", invoice)] {
        app.post(&docs)
            .acting_as(&admin)
            .json(json!({"kind":kind,"line_id":lid,"quantity":2,"original_id":key,"reason":"Damaged","expected":0}))
            .await
            .assert_redirect_to(&page);
    }
    assert_eq!(balance("payable").await?, -8);
    assert_eq!(balance("bank").await?, -20);
    assert_eq!(balance("inventory").await?, 28);
    assert_eq!(balance("received_unbilled").await?, 0);
    let buyer = create!(Entity {
        name: "Retail",
        kind: "customer"
    })
    .await?;
    let sale = create!(SalesOrder {
        entity_id: buyer.id,
        order_date: today.parse::<laravel::time::civil::Date>().unwrap(),
        order_number: "SO-CLOSE",
        status: "draft"
    })
    .await?;
    let sold = create!(SalesOrderItem {
        sales_order_id: sale.id,
        inventory_item_id: item.id,
        quantity: 2,
        unit_price: Decimal::from(10)
    })
    .await?;
    let sales = format!("/sales/{}", sale.id);
    for status in ["confirmed", "fulfilled"] {
        app.post(format!("{sales}/status"))
            .acting_as(&admin)
            .form([("status", status)])
            .await
            .assert_redirect_to(&sales);
    }
    app.post(format!("{sales}/documents"))
        .acting_as(&admin)
        .json(json!({"kind":"invoice","line_id":sold.id,"quantity":2,"expected":0}))
        .await
        .assert_redirect_to(&sales);
    assert_eq!(balance("inventory").await?, 14);
    assert_eq!(balance("sales").await?, -20);
    assert_eq!(balance("cost").await?, 14);
    assert_eq!(
        db::query!("SELECT count(*) FROM ledger_checks WHERE expected<>actual")
            .scalar::<i64>()
            .await?,
        Some(0)
    );
    let date = today.parse::<laravel::time::civil::Date>().unwrap();
    let close = json!({"year":date.year(),"month":date.month(),"action":"close","reason":"Reconciled"});
    app.post("/admin/settings/periods")
        .acting_as(&admin)
        .json(close)
        .await
        .assert_redirect_to("/admin/settings");
    app.post(URL).acting_as(&admin).json(json!({"reference":"late","kind":"receipt","entity_id":buyer.id,"fund":"bank","amount":"20","description":"Closed","entry_date":today})).await.assert_status(422);
    app.assert_database_count("treasury_vouchers", 1).await;
    Ok(())
}

#[laravel::test]
async fn missing_accounts_rollback_delivery_and_unbilled_revenue_clears(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let entity = create!(Entity {
        name: "Client",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "C",
        unit: "pc",
        quantity: 2,
        unit_cost: Decimal::from(3)
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: entity.id,
        order_date: "2026-01-01".parse::<laravel::time::civil::Date>().unwrap(),
        order_number: "SO-U",
        status: "confirmed"
    })
    .await?;
    let line = create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 2,
        unit_price: Decimal::from(10)
    })
    .await?;
    let page = format!("/sales/{}", order.id);
    db::query!("UPDATE company_settings SET posting_from='2000-01-01'")
        .update()
        .await?;
    app.post(format!("{page}/status"))
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_invalid(&["status"]);
    app.assert_database_empty("inventory_movements").await;
    app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":2}))
        .await;
    activate().await?;
    app.post(format!("{page}/status"))
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_to(&page);
    assert_eq!(balance("unbilled").await?, 20);
    app.post(format!("{page}/documents"))
        .acting_as(&admin)
        .json(json!({"kind":"invoice","line_id":line.id,"quantity":2,"expected":0}))
        .await
        .assert_redirect_to(&page);
    assert_eq!(balance("unbilled").await?, 0);
    assert_eq!(balance("sales").await?, -20);
    Ok(())
}
async fn activate() -> laravel::Result<()> {
    for (purpose, kind) in [
        ("sales", "revenue"),
        ("cost", "expense"),
        ("inventory", "asset"),
        ("cash", "asset"),
        ("bank", "asset"),
        ("receivable", "asset"),
        ("payable", "liability"),
        ("deferred", "liability"),
        ("unbilled", "asset"),
        ("received_unbilled", "liability"),
        ("variance", "expense"),
    ] {
        let account = create!(Account {
            code: purpose,
            name: purpose,
            kind
        })
        .await?;
        let id = account.id;
        db::query!("INSERT INTO posting_accounts VALUES({purpose},{id})")
            .insert()
            .await?;
    }
    db::query!("UPDATE company_settings SET posting_from='2000-01-01'")
        .update()
        .await?;
    Ok(())
}
async fn balance(purpose: &str) -> laravel::Result<i64> {
    Ok(db::query!("SELECT coalesce(sum(l.debit-l.credit),0)::bigint FROM journal_entry_lines l JOIN posting_accounts p ON l.account_id=p.account_id JOIN journal_entries j ON j.id=l.journal_entry_id WHERE j.status='posted' AND p.purpose={purpose}").scalar::<i64>().await?.unwrap())
}

#[laravel::test]
async fn advance_billing_delivery_collection_and_reversal(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let buyer = create!(Entity {
        name: "A",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "A",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(60)
    })
    .await?;
    let order = create!(SalesOrder {
        entity_id: buyer.id,
        order_date: "2026-01-01".parse::<laravel::time::civil::Date>().unwrap(),
        order_number: "SO",
        status: "confirmed"
    })
    .await?;
    let line = create!(SalesOrderItem {
        sales_order_id: order.id,
        inventory_item_id: item.id,
        quantity: 10,
        unit_price: Decimal::from(100)
    })
    .await?;
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("enabled", false);
    activate().await?;
    let page = format!("/sales/{}", order.id);
    let lid = line.id;
    let mut ids = vec![];
    for before in [0, 5] {
        app.post(format!("{page}/documents"))
            .acting_as(&admin)
            .json(json!({"kind":"invoice","line_id":lid,"quantity":5,"expected":before}))
            .await
            .assert_redirect_to(&page);
        ids.push(
            db::query!("SELECT max(id) FROM trade_documents WHERE sale_id={lid}")
                .scalar::<u64>()
                .await?
                .unwrap(),
        );
    }
    // Model a previous-month advance without exposing a backdating control.
    let previous = db::query!("SELECT (date_trunc('month',now() AT TIME ZONE 'Asia/Muscat')::date - 1)")
        .scalar::<laravel::time::civil::Date>()
        .await?
        .unwrap();
    db::query!("UPDATE trade_documents SET issued={previous},due={previous},tax_date={previous} WHERE sale_id={lid}")
        .update()
        .await?;
    db::query!("UPDATE journal_entries j SET entry_date={previous} FROM journal_sources s JOIN trade_documents d ON s.source_kind='document' AND s.source_id=d.id WHERE d.sale_id={lid} AND j.id=s.journal_id").update().await?;
    assert_eq!(balance("deferred").await?, -1000);
    let first = ids[0];
    let journal =
        db::query!("SELECT journal_id FROM journal_sources WHERE source_kind='document' AND source_id={first}")
            .scalar::<u64>()
            .await?
            .unwrap();
    app.get(format!("/accounting/entries/{journal}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("source", format!("{page}#doc-{first}"));
    assert_eq!(balance("sales").await?, 0);
    app.post(format!("{page}/status"))
        .acting_as(&admin)
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_to(&page);
    assert_eq!(balance("deferred").await?, 0);
    assert_eq!(balance("sales").await?, -1000);
    assert_eq!(balance("cost").await?, 600);
    assert_eq!(balance("inventory").await?, -600);
    let today = db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date::text")
        .scalar::<String>()
        .await?
        .unwrap();
    let request = json!({"reference":"R1","kind":"receipt","entity_id":buyer.id,"fund":"cash","amount":"400","description":"Collection","entry_date":today,
        "allocations":[{"invoice_id":ids[0],"amount":"300"},{"invoice_id":ids[1],"amount":"100"}]});
    app.post(URL)
        .acting_as(&admin)
        .json(request.clone())
        .await
        .assert_redirect_to(URL);
    app.post(URL).acting_as(&admin).json(request).await.assert_status(422);
    assert_eq!(balance("receivable").await?, 600);
    assert_eq!(balance("cash").await?, 400);
    for url in [
        "/reports/activity",
        "/reports/activity?export=xlsx",
        "/reports/activity?export=print",
    ] {
        app.get(url)
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals("report.totals.0.metric", "cash")
            .equals("report.totals.0.amount", "400.000")
            .equals("report.totals.1.metric", "customer")
            .equals("report.totals.1.amount", "400.000")
            .equals("report.totals.2.metric", "delivery")
            .equals("report.totals.2.amount", "1000.000")
            .equals("report.totals.4.metric", "product")
            .equals("report.totals.4.amount", "400.000")
            .equals("report.totals.5.metric", "receipt")
            .equals("report.totals.5.amount", "400.000")
            .equals("report.totals.6.metric", "revenue")
            .equals("report.totals.6.amount", "1000.000");
    }
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("balances.0.2", "600.000");
    let id = db::query!("SELECT id FROM treasury_vouchers WHERE reference='R1'")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(format!("{URL}/corrections"))
        .acting_as(&admin)
        .json(json!({"action":"reverse","id":id,"reason":"Cancelled"}))
        .await
        .assert_redirect_to(URL);
    assert_eq!(balance("receivable").await?, 1000);
    assert_eq!(balance("cash").await?, 0);
    let movement = db::query!("SELECT id FROM inventory_movements WHERE source='sale' AND line_id={lid}")
        .scalar::<u64>()
        .await?
        .unwrap();
    for (kind, original) in [("return", movement), ("note", first)] {
        app.post(format!("{page}/documents")).acting_as(&admin)
            .json(json!({"kind":kind,"original_id":original,"line_id":lid,"quantity":2,"expected":0,"reason":"Partial return"}))
            .await.assert_redirect_to(&page);
        assert_eq!(balance("deferred").await?, if kind == "return" { -200 } else { 0 });
        assert_eq!(balance("sales").await?, -800);
        assert_eq!(balance("cost").await?, 480);
        assert_eq!(balance("unbilled").await?, 0);
    }
    assert_eq!(balance("receivable").await?, 800);
    assert_eq!(db::query!("SELECT sum(l.credit-l.debit)::bigint FROM journal_entry_lines l JOIN journal_entries j ON j.id=l.journal_entry_id JOIN posting_accounts a ON a.account_id=l.account_id WHERE a.purpose='deferred' AND j.entry_date={previous}").scalar::<i64>().await?,Some(1000));
    Ok(())
}

#[laravel::test]
async fn source_journal_waits_for_independent_review_and_locks_payment(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    activate().await?;
    for key in ["document_posting", "bank_review"] {
        app.post("/admin/settings/policies")
            .acting_as(&admin)
            .json(json!({"key":key,"value":"independent","reason":"separate duties"}))
            .await
            .assert_redirect_to("/admin/settings/policies");
    }
    let date = app::http::handlers::posting::today().await?;
    let mut entry = app::http::handlers::posting::Entry::default();
    entry.pair("receivable", "sales", Decimal::from(10));
    entry.post("document", 123, admin.id, date).await?;
    assert_eq!(balance("sales").await?, 0);
    let journal = db::query!("SELECT journal_id FROM journal_sources WHERE source_kind='document' AND source_id=123")
        .scalar::<u64>()
        .await?
        .unwrap();
    let url = format!("/accounting/entries/{journal}");
    let transfer = json!({"reference":"Waiting","kind":"transfer","fund":"bank","destination":"cash","description":"test","amount":"10","entry_date":date});
    app.post(URL)
        .acting_as(&admin)
        .json(transfer.clone())
        .await
        .assert_invalid(&["status"]);
    app.delete(&url).acting_as(&admin).await.assert_invalid(&["status"]);
    app.post(format!("{url}/post"))
        .acting_as(&admin)
        .json(json!({"revision":1}))
        .await
        .assert_invalid(&["status"]);
    app.post(format!("{url}/post"))
        .acting_as(&reviewer)
        .json(json!({"revision":1}))
        .await
        .assert_redirect_to(&url);
    app.post(format!("{url}/post"))
        .acting_as(&reviewer)
        .json(json!({"revision":1}))
        .await
        .assert_invalid(&["status"]);
    assert_eq!(balance("sales").await?, -10);
    app.post(URL)
        .acting_as(&admin)
        .json(transfer)
        .await
        .assert_redirect_to(URL);
    let id = db::query!("SELECT id FROM treasury_vouchers WHERE reference='Waiting'")
        .scalar::<u64>()
        .await?
        .unwrap();
    let request = json!({"action":"match","amount":"-10","id":id,"reason":"bank statement"});
    app.post(format!("{URL}/corrections"))
        .acting_as(&admin)
        .json(request.clone())
        .await
        .assert_invalid(&["status"]);
    app.post(format!("{URL}/corrections"))
        .acting_as(&reviewer)
        .json(request)
        .await
        .assert_redirect_to(URL);
    Ok(())
}
