use app::models::{Entity, InventoryItem, SalesOrder, SalesOrderItem, User};
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*};

const URL: &str = "/admin/settings/policies";
#[laravel::test]
async fn policy_inheritance_authorization_and_scheduling(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let staff = User::factory().with_role("sales").create().await?;
    let buyer = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?;
    let id = buyer.id;
    let company = json!({"key":"sale_billing","value":"before_execution","expected":0,"reason":"test"});
    app.post(URL)
        .acting_as(&staff)
        .json(company.clone())
        .await
        .assert_forbidden();
    app.post(URL)
        .acting_as(&admin)
        .json(company.clone())
        .await
        .assert_redirect_to(URL);
    app.post(URL)
        .acting_as(&admin)
        .json(company)
        .await
        .assert_invalid(&["value"]);
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"sale_billing","value":"bad","party":id,"reason":"test"}))
        .await
        .assert_invalid(&["value"]);
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"purchase_billing","value":"either","party":id,"reason":"test"}))
        .await
        .assert_invalid(&["party"]);
    for (v, expected) in [(Some("either"), "either"), (None, "before_execution")] {
        app.post(URL)
            .acting_as(&admin)
            .json(json!({"key":"sale_billing","value":v,"party":id,"reason":"test"}))
            .await
            .assert_redirect_to(URL);
        assert_eq!(
            app::http::handlers::policies::value("sale_billing", Some(id)).await?,
            expected
        );
    }
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"sale_billing","value":"after_execution","effective_on":"2099-01-01","reason":"test"}))
        .await
        .assert_redirect_to(URL);
    assert_eq!(
        app::http::handlers::policies::value("sale_billing", Some(id)).await?,
        "before_execution"
    );
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Policies");
    Ok(())
}

#[laravel::test]
async fn credit_limit_includes_commitments_and_reviews_only_the_current_order(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let staff = User::factory().with_role("sales").create().await?;
    let buyer = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?;
    let party = buyer.id;
    db::query!("UPDATE entities SET credit_limit=20 WHERE id={party}")
        .update()
        .await?;
    let item = create!(InventoryItem {
        name: "Item",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(3)
    })
    .await?;
    for (key, value) in [("credit_mode", "block"), ("sale_billing", "after_execution")] {
        app.post(URL)
            .acting_as(&admin)
            .json(json!({"key":key,"value":value,"reason":"test"}))
            .await
            .assert_redirect_to(URL);
    }
    for (number, qty) in [("FIRST", 2), ("SECOND", 1)] {
        app.post("/sales")
            .acting_as(&staff)
            .json(json!({"entity_id":party,"order_number":number,"order_date":"2026-12-26"}))
            .await
            .assert_valid(&["order_number"]);
        let order = SalesOrder::query()
            .filter(SalesOrder::order_number.eq(number))
            .first_or_fail()
            .await?;
        let id = order.id;
        create!(SalesOrderItem {
            sales_order_id: id,
            inventory_item_id: item.id,
            quantity: qty,
            unit_price: Decimal::from(10)
        })
        .await?;
        let url = format!("/sales/{id}/status");
        let confirm = [("status", "confirmed"), ("credit_reason", "Agreed limit")];
        if qty == 1 {
            app.get(format!("/sales/{id}"))
                .acting_as(&admin)
                .await
                .assert_inertia()
                .equals("billing.credit_excess", "10.000");
            app.post(&url)
                .acting_as(&admin)
                .form(confirm)
                .await
                .assert_invalid(&["status"]);
            for (key, value) in [("credit_mode", "review"), ("credit_exception", "10")] {
                app.post(URL)
                    .acting_as(&admin)
                    .json(json!({"key":key,"value":value,"reason":"test"}))
                    .await
                    .assert_redirect_to(URL);
            }
            app.post(&url)
                .acting_as(&staff)
                .form(confirm)
                .await
                .assert_invalid(&["status"]);
            app.post(&url)
                .acting_as(&admin)
                .form([("status", "confirmed")])
                .await
                .assert_invalid(&["status"]);
        }
        app.post(&url)
            .acting_as(&admin)
            .form(confirm)
            .await
            .assert_redirect_to(format!("/sales/{id}"));
        if qty == 2 {
            app.post(URL)
                .acting_as(&admin)
                .json(json!({"key":"sale_billing","value":"either","reason":"test"}))
                .await
                .assert_redirect_to(URL);
            assert_eq!(
                app::http::handlers::policies::for_order(true, id, "sale_billing").await?,
                "after_execution"
            );
            app.post(&url)
                .acting_as(&admin)
                .form([("status", "fulfilled")])
                .await
                .assert_redirect_to(format!("/sales/{id}"));
            app.post(URL)
                .acting_as(&admin)
                .json(json!({"key":"sale_invoice_numbers","value":"branch_year","reason":"test"}))
                .await
                .assert_redirect_to(URL);
            let line_id = db::query!("SELECT id FROM sales_order_items WHERE sales_order_id={id}")
                .scalar::<u64>()
                .await?
                .unwrap();
            let docs = format!("/sales/{id}/documents");
            let request = json!({"kind":"invoice","line_id":line_id,"quantity":1,"expected":0});
            app.post(&docs)
                .acting_as(&admin)
                .json(request.clone())
                .await
                .assert_redirect_to(format!("/sales/{id}"));
            app.post(&docs).acting_as(&admin).json(request).await.assert_status(422);
            let year = app::http::handlers::posting::today().await?.year();
            let number = format!("SI-B1-{year}-000001");
            app.get(format!("/sales/{id}"))
                .acting_as(&admin)
                .await
                .assert_inertia()
                .equals("billing.documents.0.invoice_number", number.as_str());
            assert_eq!(
                app::http::handlers::policies::exposure(id, party).await?,
                Decimal::from(0)
            );
            for (value, expected) in [("receivables", -10), ("commitments", 0)] {
                app.post(URL)
                    .acting_as(&admin)
                    .json(json!({"key":"credit_basis","value":value,"reason":"test"}))
                    .await
                    .assert_redirect_to(URL);
                assert_eq!(
                    app::http::handlers::policies::exposure(id, party).await?,
                    Decimal::from(expected)
                );
                if value == "receivables" {
                    db::query!("UPDATE entities SET credit_limit=10 WHERE id={party}")
                        .update()
                        .await?;
                    app.post(&docs)
                        .acting_as(&admin)
                        .json(json!({"kind":"invoice","line_id":line_id,"quantity":1,"expected":1}))
                        .await
                        .assert_status(422);
                    assert_eq!(
                        db::query!("SELECT count(*) FROM trade_documents WHERE sale_id={line_id}")
                            .scalar::<u64>()
                            .await?,
                        Some(1)
                    );
                    db::query!("UPDATE entities SET credit_limit=20 WHERE id={party}")
                        .update()
                        .await?;
                }
            }
        }
    }
    Ok(())
}

#[laravel::test]
async fn explicit_months_and_april_year_end(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (key, value) in [("period_mode", "explicit"), ("fiscal_start", "4")] {
        app.post(URL)
            .acting_as(&admin)
            .json(json!({"key":key,"value":value,"reason":"test"}))
            .await
            .assert_redirect_to(URL);
    }
    let open = app::http::handlers::settings::ensure_open;
    assert!(open("2027-03-31".parse().unwrap()).await.is_err());
    for (year, month, action) in [(2027, 3, "reopen"), (2027, 4, "reopen"), (2026, 0, "close")] {
        app.post("/admin/settings/periods")
            .acting_as(&admin)
            .json(json!({"year":year,"month":month,"action":action,"reason":"review"}))
            .await
            .assert_redirect_to("/admin/settings");
    }
    assert!(open("2027-03-31".parse().unwrap()).await.is_err());
    open("2027-04-01".parse().unwrap()).await?;
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"fiscal_start","value":"1","reason":"test"}))
        .await
        .assert_invalid(&["value"]);
    Ok(())
}

#[laravel::test]
async fn annual_numbers_cannot_be_overridden(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let buyer = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?;
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"sale_numbers","value":"annual","reason":"test"}))
        .await
        .assert_redirect_to(URL);
    app.post("/sales")
        .acting_as(&admin)
        .json(json!({"entity_id":buyer.id,"order_number":"custom","order_date":"2026-01-01"}))
        .await
        .assert_invalid(&["order_number"]);
    for (day, number) in [
        ("2026-01-01", "SO-2026-0001"),
        ("2026-01-02", "SO-2026-0002"),
        ("2027-01-01", "SO-2027-0001"),
    ] {
        app.post("/sales")
            .acting_as(&admin)
            .json(json!({"entity_id":buyer.id,"order_number":"AUTO","order_date":day}))
            .await
            .assert_valid(&["order_number"]);
        app.assert_database_has("sales_orders", json!({"order_number":number}))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn opening_requires_current_balances_and_a_second_administrator(app: Application) -> laravel::Result<()> {
    use app::models::Account;
    let admin = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    let url = "/admin/settings/opening";
    let mut inventory = 0;
    let mut other = 0;
    let purposes = &[
        ("receivable", "asset"),
        ("payable", "liability"),
        ("inventory", "asset"),
        ("sales", "revenue"),
        ("cost", "expense"),
        ("cash", "asset"),
        ("bank", "asset"),
        ("input_tax", "asset"),
        ("output_tax", "liability"),
        ("vat_settlement", "liability"),
        ("received_unbilled", "liability"),
        ("deferred", "liability"),
        ("unbilled", "asset"),
        ("variance", "expense"),
        ("expense", "expense"),
        ("freight", "liability"),
        ("adjustment", "expense"),
        ("wages", "expense"),
        ("wages_due", "liability"),
        ("staff_advances", "asset"),
        ("withholding", "liability"),
    ];
    for &(code, kind) in purposes {
        let account = create!(Account {
            code: code,
            name: code,
            kind: kind
        })
        .await?;
        let id = account.id;
        if code == "inventory" {
            inventory = id;
        }
        if code == "cash" {
            other = id;
        }
        db::query!("INSERT INTO posting_accounts VALUES({code},{id})")
            .insert()
            .await?;
    }
    create!(InventoryItem {
        name: "Stock",
        unit: "pc",
        quantity: 2,
        unit_cost: Decimal::from(3)
    })
    .await?;
    let date = app::http::handlers::posting::today().await?;
    let mut prepare = json!({"action":"prepare","backup_owner":"test owner","evidence":"test reference"});
    db::query!(
        "INSERT INTO payroll_runs(period,state,accrued_on) VALUES(date_trunc('month',{date}::date),'approved',{date})"
    )
    .insert()
    .await?;
    app.post(url)
        .acting_as(&admin)
        .json(prepare.clone())
        .await
        .assert_invalid(&["historical_payroll"]);
    prepare["historical_payroll"] = json!(1);
    app.post(url)
        .acting_as(&admin)
        .json(prepare.clone())
        .await
        .assert_invalid(&["journal"]);
    app.post("/accounting/entries").acting_as(&admin).json(json!({"entry_date":date,"description":"opening","lines":[{"account_id":inventory,"debit":"6"},{"account_id":other,"credit":"6"}]})).await.assert_valid(&["lines"]);
    let id = db::query!("SELECT id FROM journal_entries WHERE status='draft'")
        .scalar::<u64>()
        .await?
        .unwrap();
    prepare["journal"] = json!(id);
    app.post(url)
        .acting_as(&admin)
        .json(prepare.clone())
        .await
        .assert_redirect_to("/admin/settings");
    let review = db::query!("SELECT max(id) FROM opening_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let entry_url = format!("/accounting/entries/{id}");
    let accountant = User::factory().with_role("accounting").create().await?;
    app.get(&entry_url)
        .acting_as(&accountant)
        .await
        .assert_inertia()
        .equals("opening_pending", true);
    for user in [&admin, &reviewer, &accountant] {
        app.post(format!("{entry_url}/post"))
            .acting_as(user)
            .json(json!({"revision":1}))
            .await
            .assert_invalid(&["status"]);
    }
    app.assert_database_has("journal_entries", json!({"id":id,"status":"draft"}))
        .await;
    db::query!("UPDATE opening_reviews SET cutover={date}::date-1 WHERE id={review}")
        .update()
        .await?;
    app.get(&entry_url)
        .acting_as(&accountant)
        .await
        .assert_inertia()
        .equals("opening_pending", false);
    app.post(url)
        .acting_as(&admin)
        .json(prepare.clone())
        .await
        .assert_redirect_to("/admin/settings");
    let review = db::query!("SELECT max(id) FROM opening_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let approval = json!({"action":"approve","review":review,"historical_payroll":1,"evidence":"test only"});
    app.post(url)
        .acting_as(&admin)
        .json(approval.clone())
        .await
        .assert_invalid(&["review"]);
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"document_posting","value":"draft","reason":"revision"}))
        .await
        .assert_redirect_to(URL);
    app.post(url)
        .acting_as(&reviewer)
        .json(approval.clone())
        .await
        .assert_invalid(&["review"]);
    app.post(url)
        .acting_as(&admin)
        .json(prepare.clone())
        .await
        .assert_redirect_to("/admin/settings");
    let review = db::query!("SELECT max(id) FROM opening_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let approval = json!({"action":"approve","review":review,"historical_payroll":1,"evidence":"test only"});
    db::query!("UPDATE journal_entries SET revision=revision+1 WHERE id={id}")
        .update()
        .await?;
    app.post(url)
        .acting_as(&reviewer)
        .json(approval.clone())
        .await
        .assert_invalid(&["review"]);
    app.post(url)
        .acting_as(&admin)
        .json(prepare)
        .await
        .assert_redirect_to("/admin/settings");
    let review = db::query!("SELECT max(id) FROM opening_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let approval = json!({"action":"approve","review":review,"historical_payroll":1,"evidence":"test only"});
    app.post(url)
        .acting_as(&reviewer)
        .json(approval.clone())
        .await
        .assert_redirect_to("/admin/settings");
    app.post(url)
        .acting_as(&reviewer)
        .json(approval)
        .await
        .assert_invalid(&["evidence"]);
    app.assert_database_has("journal_entries", json!({"id":id,"status":"posted"}))
        .await;
    assert!(app::http::handlers::posting::enabled(date).await?);
    assert!(
        app::http::handlers::settings::ensure_open("2020-01-01".parse().unwrap())
            .await
            .is_err()
    );
    let replacement = create!(Account {
        code: "REPLACE",
        name: "Replacement",
        kind: "asset"
    })
    .await?;
    app.post("/admin/settings/accounts")
        .acting_as(&reviewer)
        .json(json!({"purpose":"inventory","account_id":replacement.id}))
        .await
        .assert_invalid(&["account_id"]);
    app.post("/accounting/treasury/corrections")
        .acting_as(&admin)
        .json(json!({"action":"journal","id":id,"reason":"QA"}))
        .await
        .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn scheduled_close_skips_manual_reopening(app: Application) -> laravel::Result<()> {
    use app::http::handlers::settings::{ensure_open, scheduled_close};
    let admin = User::factory().with_role("admin").create().await?;
    let first = "2027-01-01".parse().unwrap();
    let last = "2026-12-31".parse().unwrap();
    scheduled_close(first).await?;
    ensure_open(last).await?;
    app.post(URL)
        .acting_as(&admin)
        .json(json!({"key":"month_close","value":"scheduled","reason":"test"}))
        .await
        .assert_redirect_to(URL);
    scheduled_close("2027-01-02".parse().unwrap()).await?;
    ensure_open(last).await?;
    scheduled_close(first).await?;
    scheduled_close(first).await?;
    assert!(ensure_open(last).await.is_err());
    ensure_open(first).await?;
    app.post("/admin/settings/periods")
        .acting_as(&admin)
        .json(json!({"year":2026,"month":12,"action":"reopen","reason":"review"}))
        .await
        .assert_redirect_to("/admin/settings");
    scheduled_close(first).await?;
    ensure_open(last).await?;
    Ok(())
}
