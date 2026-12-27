use app::models::{Entity, InventoryItem, PurchaseOrder, PurchaseOrderItem, SalesOrder, SalesOrderItem, User};
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*, time::civil::Date};

async fn set(app: &Application, admin: &User, key: &str, value: &str) {
    app.post("/admin/settings/policies")
        .acting_as(admin)
        .json(json!({"key":key,"value":value,"reason":"Trade workflow test"}))
        .await
        .assert_redirect_to("/admin/settings/policies");
}

async fn draft(sale: bool, number: &str) -> laravel::Result<(String, u64, u64)> {
    let party = create!(Entity {
        name: number,
        kind: "both"
    })
    .await?;
    let item = create!(InventoryItem {
        name: number,
        unit: "pc",
        quantity: 20,
        unit_cost: Decimal::from(1)
    })
    .await?;
    let date = "2026-01-01".parse::<Date>().unwrap();
    if sale {
        let order = create!(SalesOrder {
            entity_id: party.id,
            order_date: date,
            order_number: number,
            status: "draft"
        })
        .await?;
        let line = create!(SalesOrderItem {
            sales_order_id: order.id,
            inventory_item_id: item.id,
            quantity: 10,
            unit_price: Decimal::from(100)
        })
        .await?;
        Ok((format!("/sales/{}", order.id), line.id, party.id))
    } else {
        let order = create!(PurchaseOrder {
            entity_id: party.id,
            order_date: date,
            order_number: number,
            status: "draft"
        })
        .await?;
        let line = create!(PurchaseOrderItem {
            purchase_order_id: order.id,
            inventory_item_id: item.id,
            quantity: 10,
            unit_cost: Decimal::from(100)
        })
        .await?;
        Ok((format!("/purchases/{}", order.id), line.id, party.id))
    }
}

#[laravel::test]
async fn invoices_follow_execution_and_net_returns_even_after_policy_changes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (sale, key, approve, execute) in [
        (true, "sale_billing", "confirmed", "fulfilled"),
        (false, "purchase_billing", "ordered", "received"),
    ] {
        set(&app, &admin, key, "after_execution").await;
        let (url, id, _) = draft(sale, key).await?;
        let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
        post("status")
            .json(json!({"status":approve}))
            .await
            .assert_redirect_to(&url);
        set(&app, &admin, key, "either").await;
        let bill = |quantity, expected| json!({"kind":"invoice","line_id":id,"quantity":quantity,"expected":expected});
        post("documents").json(bill(1, 0)).await.assert_status(422);
        post("status")
            .json(json!({"status":execute,"line_id":id,"quantity":6,"expected":0}))
            .await
            .assert_redirect_to(&url);
        post("documents").json(bill(4, 0)).await.assert_redirect_to(&url);
        app.get(&url)
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals(format!("billing.terms.lines.{id}.invoice").as_str(), 2);
        post("documents").json(bill(3, 4)).await.assert_status(422);
        let side = if sale { "sale" } else { "purchase" };
        let movement = db::query!("SELECT id FROM inventory_movements WHERE source={side} AND line_id={id}")
            .scalar::<u64>()
            .await?
            .unwrap();
        post("documents").json(json!({"kind":"return","line_id":id,"quantity":1,"original_id":movement,"reason":"Damage","expected":0})).await.assert_redirect_to(&url);
        post("documents").json(bill(2, 4)).await.assert_status(422);
        post("documents").json(bill(1, 4)).await.assert_redirect_to(&url);
    }
    Ok(())
}

#[laravel::test]
async fn advance_invoice_and_credit_notes_cap_execution_on_both_sides(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (sale, key, approve, execute) in [
        (true, "sale_billing", "confirmed", "fulfilled"),
        (false, "purchase_billing", "ordered", "received"),
    ] {
        set(&app, &admin, key, "before_execution").await;
        let (url, id, _) = draft(sale, key).await?;
        let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
        post("status")
            .json(json!({"status":approve}))
            .await
            .assert_redirect_to(&url);
        post("status").json(json!({"status":execute})).await.assert_status(422);
        post("documents")
            .json(json!({"kind":"invoice","line_id":id,"quantity":4,"expected":0}))
            .await
            .assert_redirect_to(&url);
        let invoice=db::query!("SELECT id FROM trade_documents WHERE kind='invoice' AND (({sale} AND sale_id={id}) OR (NOT {sale} AND purchase_id={id}))").scalar::<u64>().await?.unwrap();
        post("documents").json(json!({"kind":"note","line_id":id,"original_id":invoice,"quantity":1,"expected":0,"reason":"Correction"})).await.assert_redirect_to(&url);
        let move_stock = |quantity| json!({"status":execute,"line_id":id,"quantity":quantity,"expected":0});
        post("status").json(move_stock(4)).await.assert_status(422);
        post("status").json(move_stock(3)).await.assert_redirect_to(&url);
        post("status").json(move_stock(3)).await.assert_status(422);
    }
    Ok(())
}

#[laravel::test]
async fn fixed_lines_and_full_order_invoicing_are_atomic(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "delivery_parts", "line").await;
    set(&app, &admin, "sale_invoice_parts", "order").await;
    set(&app, &admin, "sale_due", "month_end").await;
    let (url, id, _) = draft(true, "GROUP").await?;
    let line = SalesOrderItem::find_or_fail(id).await?;
    let item = create!(InventoryItem {
        name: "Other",
        unit: "pc",
        quantity: 20,
        unit_cost: Decimal::from(1)
    })
    .await?;
    let second = create!(SalesOrderItem {
        sales_order_id: line.sales_order_id,
        inventory_item_id: item.id,
        quantity: 2,
        unit_price: Decimal::from(1)
    })
    .await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&url);
    let deliver = |quantity| json!({"status":"fulfilled","line_id":id,"quantity":quantity,"expected":0});
    post("status").json(deliver(6)).await.assert_status(422);
    app.assert_database_empty("inventory_movements").await;
    post("status").json(deliver(10)).await.assert_redirect_to(&url);
    let mut invoice = json!({"kind":"invoice","line_id":id,"quantity":10,"expected":0});
    post("documents").json(invoice.clone()).await.assert_status(422);
    let batch = |quantity| {
        json!({"date":"2026-01-01","rows":[{"line":id,"qty":10,"expected":0},{"line":second.id,"qty":quantity,"expected":0}]}).to_string()
    };
    invoice["batch"] = json!(batch(1));
    post("documents").json(invoice.clone()).await.assert_status(422);
    app.assert_database_empty("trade_documents").await;
    invoice["batch"] = json!(batch(2));
    post("documents").json(invoice).await.assert_redirect_to(&url);
    assert_eq!(db::query!("SELECT count(*) FROM trade_documents WHERE due=(date_trunc('month',issued::timestamp)+interval '1 month - 1 day')::date").scalar::<i64>().await?,Some(2));
    Ok(())
}

#[laravel::test]
async fn purchase_bid_minimum_and_price_tolerance_survive_approval(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "minimum_quotes", "2").await;
    set(&app, &admin, "supplier_variance", "percent").await;
    set(&app, &admin, "supplier_tolerance", "2").await;
    let (url, id, vendor) = draft(false, "BIDS").await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    let bid = |supplier, reference: &str| json!({"kind":"bid","reference":reference,"supplier":supplier,"prices":[{"line_id":id,"price":"100"}]});
    for name in ["A", "B"] {
        post("proposals").json(bid(vendor, name)).await.assert_redirect_to(&url);
    }
    let proposal = db::query!("SELECT id FROM order_proposals WHERE reference='A'")
        .scalar::<u64>()
        .await?
        .unwrap();
    let approve = json!({"status":"ordered","proposal_id":proposal});
    post("status").json(approve.clone()).await.assert_status(422);
    let other = create!(Entity {
        name: "Other supplier",
        kind: "supplier"
    })
    .await?;
    post("proposals")
        .json(bid(other.id, "C"))
        .await
        .assert_redirect_to(&url);
    post("status").json(approve).await.assert_redirect_to(&url);
    let invoice = |price: &str| json!({"kind":"invoice","line_id":id,"price":price,"quantity":10,"expected":0,"reason":"Price review"});
    post("documents").json(invoice("102.001")).await.assert_status(422);
    post("documents").json(invoice("97.999")).await.assert_status(422);
    post("documents").json(invoice("102")).await.assert_redirect_to(&url);
    Ok(())
}

#[laravel::test]
async fn two_stage_review_revalidates_permissions_terms_and_content_at_the_threshold(
    app: Application,
) -> laravel::Result<()> {
    let author = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    let manager = User::factory().with_role("admin").create().await?;
    for (sale, kind, key, approve) in [
        (true, "sale", "sale_review", "confirmed"),
        (false, "purchase", "purchase_review", "ordered"),
    ] {
        set(&app, &author, key, "dual").await;
        app.post("/admin/controls")
            .acting_as(&author)
            .json(json!({"kind":kind,"threshold":"1000","reason":"Sign off"}))
            .await
            .assert_redirect_to("/work");
        let (url, line, _) = draft(sale, key).await?;
        let order = db::query!("SELECT order_id FROM trade_lines WHERE side={kind} AND id={line}")
            .scalar::<u64>()
            .await?
            .unwrap();
        let who = author.id;
        db::query!("INSERT INTO document_authors VALUES({kind},{order},{who})")
            .insert()
            .await?;
        let post = |user: &User, action: &str| {
            app.post(format!("{url}/status"))
                .acting_as(user)
                .json(json!({"status":action}))
        };
        post(&author, "review").await.assert_status(422);
        post(&manager, approve).await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        post(&reviewer, approve).await.assert_status(422);
        post(&author, approve).await.assert_status(422);
        post(&manager, "withdraw").await.assert_redirect_to(&url);
        post(&manager, approve).await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        set(&app, &author, "approval_basis", "gross").await;
        post(&manager, approve).await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        if sale {
            db::query!("UPDATE sales_order_items SET unit_price=101 WHERE id={line}")
                .update()
                .await?;
        } else {
            db::query!("UPDATE purchase_order_items SET unit_cost=101 WHERE id={line}")
                .update()
                .await?;
        }
        post(&manager, approve).await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        app.get(&url)
            .acting_as(&manager)
            .await
            .assert_inertia()
            .equals("billing.reviewer.0", &reviewer.name);
        if sale {
            db::query!("UPDATE warehouses SET hold_minutes=21 WHERE id=(SELECT warehouse_id FROM sales_order_items WHERE id={line})").update().await?;
        } else {
            db::query!("UPDATE purchase_order_items SET expenses=1 WHERE id={line}")
                .update()
                .await?;
        }
        post(&manager, approve).await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        let actor = reviewer.id;
        db::query!("UPDATE users SET disabled=true WHERE id={actor}")
            .update()
            .await?;
        post(&manager, approve).await.assert_status(422);
        db::query!("UPDATE users SET disabled=false WHERE id={actor}")
            .update()
            .await?;
        post(&reviewer, "review").await.assert_redirect_to(&url);
        post(&manager, approve).await.assert_redirect_to(&url);
    }
    Ok(())
}

#[laravel::test]
async fn aging_reconstructs_allocations_by_recording_date_for_screen_and_export(
    app: Application,
) -> laravel::Result<()> {
    use app::models::Account;
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "age_step_days", "30").await;
    set(&app, &admin, "report_compare", "annual").await;
    let (page, line, party) = draft(true, "AGING").await?;
    app.post(format!("{page}/status"))
        .acting_as(&admin)
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&page);
    app.post(format!("{page}/documents"))
        .acting_as(&admin)
        .json(json!({"kind":"invoice","line_id":line,"quantity":10,"expected":0}))
        .await
        .assert_redirect_to(&page);
    let invoice =
        db::query!("UPDATE trade_documents SET issued='2026-01-01',due='2026-01-01' WHERE sale_id={line} RETURNING id")
            .scalar::<u64>()
            .await?
            .unwrap();
    let account = create!(Account {
        code: "cash",
        name: "Cash",
        kind: "asset"
    })
    .await?
    .id;
    db::query!("INSERT INTO posting_accounts VALUES('cash',{account})")
        .insert()
        .await?;
    let actor = admin.id;
    let voucher = db::query!(
        "INSERT INTO treasury_vouchers(reference,kind,entity_id,fund,amount,entry_date,description,actor_id)
        VALUES('ADV','receipt',{party},'cash',1000,'2026-01-05','Advance',{actor}) RETURNING id"
    )
    .scalar::<u64>()
    .await?
    .unwrap();
    db::query!("INSERT INTO voucher_allocations VALUES({voucher},{invoice},700)")
        .insert()
        .await?;
    db::query!("UPDATE voucher_allocations SET amount=1000 WHERE voucher_id={voucher}")
        .update()
        .await?;
    let url = format!("/reports/activity?party={party}&from=2026-02-02&to=2026-02-02");
    for mode in ["", "&export=xlsx", "&export=print"] {
        app.get(format!("{url}&as_of=2026-02-02{mode}"))
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals("report.prior", "2025-02-02")
            .equals("report.prior_end", "2025-02-02")
            .equals("report.rows.0.metric", "due")
            .equals("report.rows.0.amount", "1000.000")
            .equals("report.rows.0.label", format!("AGING #{invoice} (31–60)"));
    }
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("report.rows", 0);
    Ok(())
}

#[laravel::test]
async fn full_receipt_and_invoice_dependency_prevent_partial_stock_effects(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "purchase_billing", "before_execution").await;
    set(&app, &admin, "receipt_parts", "order").await;
    let (url, line, _) = draft(false, "PARTS").await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    db::query!("UPDATE company_settings SET invoice_stage='drafts'")
        .update()
        .await?;
    post("status")
        .json(json!({"status":"ordered"}))
        .await
        .assert_status(422);
    db::query!("UPDATE company_settings SET invoice_stage='grouped'")
        .update()
        .await?;
    post("status")
        .json(json!({"status":"ordered"}))
        .await
        .assert_redirect_to(&url);
    let invoice = |quantity, expected| json!({"kind":"invoice","line_id":line,"quantity":quantity,"expected":expected});
    post("documents").json(invoice(6, 0)).await.assert_redirect_to(&url);
    post("status")
        .json(json!({"status":"received","line_id":line,"quantity":6,"expected":0}))
        .await
        .assert_status(422);
    post("status")
        .json(json!({"status":"received"}))
        .await
        .assert_status(422);
    app.assert_database_empty("inventory_movements").await;
    post("documents").json(invoice(4, 6)).await.assert_redirect_to(&url);
    post("status")
        .json(json!({"status":"received"}))
        .await
        .assert_redirect_to(&url);
    app.assert_database_has("purchase_order_items", json!({"id":line,"delivered":10}))
        .await;
    Ok(())
}

#[laravel::test]
async fn transferred_stock_is_idle_only_under_the_sales_rule(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let item = create!(InventoryItem {
        name: "Unsold",
        unit: "pc",
        quantity: 10,
        unit_cost: Decimal::from(1)
    })
    .await?;
    let dest = db::query!(
        "INSERT INTO warehouses(name,branch_id) SELECT 'Unsold depot',branch_id FROM warehouses LIMIT 1 RETURNING id"
    )
    .scalar::<u64>()
    .await?
    .unwrap();
    let url = format!("/inventory/{}", item.id);
    app.post(format!("{url}/movements"))
        .acting_as(&admin)
        .json(json!({"kind":"transfer","quantity":3,"destination":dest}))
        .await
        .assert_redirect_to(&url);
    app.get("/reports/activity")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("report.totals", 0);
    set(&app, &admin, "idle_basis", "sale").await;
    app.get("/reports/activity")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("report.totals.0.metric", "idle")
        .equals("report.totals.0.amount", "10");
    Ok(())
}

#[laravel::test]
async fn purchase_threshold_uses_selected_supplier_and_final_amount(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let vendor = create!(Entity {
        name: "Selected vendor",
        kind: "supplier"
    })
    .await?;
    for (key, value) in [("minimum_quotes", "2"), ("quote_threshold", "1100")] {
        app.post("/admin/settings/policies")
            .acting_as(&admin)
            .json(json!({"party":vendor.id,"key":key,"value":value,"reason":"Vendor policy"}))
            .await
            .assert_redirect_to("/admin/settings/policies");
    }
    for (ref_no, price, code) in [("Below", "109.999", 302), ("Equal", "110", 422)] {
        let (url, id, _) = draft(false, ref_no).await?;
        app.post(format!("{url}/proposals"))
            .acting_as(&admin)
            .json(json!({"kind":"bid","reference":ref_no,"supplier":vendor.id,"prices":[{"line_id":id,"price":price}]}))
            .await
            .assert_redirect_to(&url);
        let proposal = db::query!("SELECT id FROM order_proposals WHERE reference={ref_no}")
            .scalar::<u64>()
            .await?
            .unwrap();
        app.post(format!("{url}/status"))
            .acting_as(&admin)
            .json(json!({"status":"ordered","proposal_id":proposal}))
            .await
            .assert_status(code);
        if code == 422 {
            app.assert_database_has("order_proposals", json!({"id":proposal,"accepted_at":null}))
                .await;
            assert_eq!(PurchaseOrderItem::find_or_fail(id).await?.unit_cost, Decimal::from(100));
        }
    }
    Ok(())
}

#[laravel::test]
async fn receipt_and_price_policies_apply_together_after_partial_return(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "purchase_billing", "after_execution").await;
    set(&app, &admin, "supplier_tolerance", "2").await;
    for (mode, allowed) in [
        ("exact", "100"),
        ("amount", "98"),
        ("percent", "102"),
        ("reason", "103"),
    ] {
        set(&app, &admin, "supplier_variance", mode).await;
        let (url, id, _) = draft(false, mode).await?;
        let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
        post("status")
            .json(json!({"status":"ordered"}))
            .await
            .assert_redirect_to(&url);
        post("status")
            .json(json!({"status":"received","line_id":id,"quantity":4,"expected":0}))
            .await
            .assert_redirect_to(&url);
        let mv = db::query!("SELECT id FROM inventory_movements WHERE source='purchase' AND line_id={id}")
            .scalar::<u64>()
            .await?
            .unwrap();
        post("documents")
            .json(json!({"kind":"return","line_id":id,"quantity":1,"original_id":mv,"reason":"Damage","expected":0}))
            .await
            .assert_redirect_to(&url);
        let invoice = |qty, price: &str, reason: &str| json!({"kind":"invoice","line_id":id,"quantity":qty,"expected":0,"price":price,"reason":reason});
        post("documents")
            .json(invoice(4, allowed, "Approved"))
            .await
            .assert_status(422);
        post("documents").json(invoice(3, "101", "")).await.assert_status(422);
        if mode != "reason" {
            post("documents")
                .json(invoice(3, "102.001", "Approved"))
                .await
                .assert_status(422);
        }
        post("documents")
            .json(invoice(3, allowed, "Approved"))
            .await
            .assert_redirect_to(&url);
    }
    Ok(())
}

#[laravel::test]
async fn zero_days_on_supplier_order_override_inherited_terms(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (number, days, expected_days) in [("ZERO", Some(0i32), 0), ("INHERIT", None, 15)] {
        let (url, id, party) = draft(false, number).await?;
        db::query!("UPDATE entities SET payment_days=15 WHERE id={party}")
            .update()
            .await?;
        db::query!("UPDATE purchase_orders SET terms={days} WHERE entity_id={party}")
            .update()
            .await?;
        let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
        post("status")
            .json(json!({"status":"ordered"}))
            .await
            .assert_redirect_to(&url);
        post("documents")
            .json(json!({"kind":"invoice","line_id":id,"quantity":1,"expected":0}))
            .await
            .assert_redirect_to(&url);
        assert_eq!(
            db::query!("SELECT due-issued FROM trade_documents WHERE purchase_id={id}")
                .scalar::<i32>()
                .await?,
            Some(expected_days)
        );
    }
    Ok(())
}

#[laravel::test]
async fn supplier_tax_review_rechecks_snapshot_and_override_authority(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "purchase_tax_review", "review").await;
    let (url, id, _) = draft(false, "TAX-VAR").await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"ordered"}))
        .await
        .assert_redirect_to(&url);
    let tax = json!({"code":"P","side":"purchase","ar":"قيمة مضافة","en":"Value added","label":"P","category":"standard","scope":"goods","method":"percent",
        "amount":"5","included":false,"compound":false,"position":10,"recover":"100","bucket":"VAT","box_id":"1a","refund_box":"1a","starts":"2024-01-01",
        "ends":null,"active":true,"preferred":false,"children":[]});
    app.post("/accounting/taxes")
        .acting_as(&admin)
        .json(json!({"data":tax.to_string()}))
        .await
        .assert_redirect();
    app.post("/accounting/taxes/options")
        .acting_as(&admin)
        .json(json!({"action":"enable","reason":"test"}))
        .await
        .assert_redirect();
    let tax_id = db::query!("SELECT id FROM tax_codes WHERE code='P'")
        .scalar::<u64>()
        .await?
        .unwrap();
    let batch=json!({"date":"2026-01-01","reference":"TV-1","rows":[{"line":id,"qty":2,"expected":0,"taxes":[tax_id],"reason":"Supplier VAT"}]}).to_string();
    post("documents")
        .json(json!({"kind":"invoice","line_id":id,"quantity":2,"expected":0,"batch":batch}))
        .await
        .assert_redirect_to(&url);
    app.assert_database_empty("trade_documents").await;
    let review = db::query!("SELECT id FROM supplier_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let decide = || {
        app.post(format!("{url}/invoice-reviews"))
            .acting_as(&reviewer)
            .json(json!({"review_id":review,"action":"approve"}))
    };
    let submitter = admin.id;
    db::query!("UPDATE users SET disabled=true WHERE id={submitter}")
        .update()
        .await?;
    decide().await.assert_status(422);
    db::query!("UPDATE users SET disabled=false WHERE id={submitter}")
        .update()
        .await?;
    db::query!("UPDATE tax_codes SET amount=6 WHERE id={tax_id}")
        .update()
        .await?;
    decide().await.assert_status(422);
    app.assert_database_empty("trade_documents").await;
    db::query!("UPDATE tax_codes SET amount=5 WHERE id={tax_id}")
        .update()
        .await?;
    decide().await.assert_redirect_to(&url);
    app.assert_database_has("trade_documents", json!({"supplier_ref":"TV-1","tax":"10.000"}))
        .await;
    Ok(())
}

#[laravel::test]
async fn supplier_review_rechecks_receipt_before_issuing_exactly_once(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "supplier_variance", "review").await;
    set(&app, &admin, "purchase_billing", "after_execution").await;
    let (url, id, _) = draft(false, "VAR").await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"ordered"}))
        .await
        .assert_redirect_to(&url);
    post("status")
        .json(json!({"status":"received","line_id":id,"quantity":4,"expected":0}))
        .await
        .assert_redirect_to(&url);
    let mut invoice =
        json!({"kind":"invoice","line_id":id,"quantity":4,"expected":0,"price":"101","reason":"Agreed change"});
    post("documents").json(invoice.clone()).await.assert_status(422);
    let batch = |qty| {
        json!({"date":"2026-01-01","reference":"VR-1","rows":[{"line":id,"qty":qty,"expected":0,"price":"101","reason":"Agreed change"}]}).to_string()
    };
    invoice["batch"] = json!(batch(4));
    post("documents").json(invoice.clone()).await.assert_redirect_to(&url);
    post("documents").json(invoice.clone()).await.assert_status(422);
    app.assert_database_empty("trade_documents").await;
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("billing.reviews.0.reference", "VR-1");
    let first = db::query!("SELECT id FROM supplier_reviews")
        .scalar::<u64>()
        .await?
        .unwrap();
    let vote = |id, action: &str| json!({"review_id":id,"action":action});
    let decide = || app.post(format!("{url}/invoice-reviews")).acting_as(&reviewer);
    post("invoice-reviews")
        .json(vote(first, "approve"))
        .await
        .assert_status(422);
    let mv = db::query!("SELECT id FROM inventory_movements WHERE source='purchase' AND line_id={id}")
        .scalar::<u64>()
        .await?
        .unwrap();
    post("documents")
        .json(json!({"kind":"return","line_id":id,"quantity":1,"original_id":mv,"reason":"Damage","expected":0}))
        .await
        .assert_redirect_to(&url);
    decide().json(vote(first, "approve")).await.assert_status(422);
    decide().json(vote(first, "reject")).await.assert_redirect_to(&url);
    invoice["batch"] = json!(batch(3));
    post("documents").json(invoice).await.assert_redirect_to(&url);
    let second = db::query!("SELECT id FROM supplier_reviews WHERE state='pending'")
        .scalar::<u64>()
        .await?
        .unwrap();
    decide().json(vote(second, "approve")).await.assert_redirect_to(&url);
    decide().json(vote(second, "approve")).await.assert_status(422);
    app.assert_database_has(
        "trade_documents",
        json!({"supplier_ref":"VR-1","quantity":3,"price":"101.000","actor_id":reviewer.id}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn documented_due_dates_override_company_terms_for_partial_invoices(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    set(&app, &admin, "sale_due", "month_end").await;
    let (_, original, party) = draft(true, "DATES").await?;
    let item = SalesOrderItem::find_or_fail(original).await?.inventory_item_id;
    let line = json!({"item":item,"qty":"10","warehouse":1,"price":"5","tag":"","expires":null,"expenses":"0","spec":{"description":"Product","discount":"0","fixed":false,"taxes":[],"reason":""}});
    let sale = |date: &str, terms: Option<i32>| json!({"order_number":"AUTO","entity_id":party,"order_date":"2026-01-01","data":json!({"revision":"","key":"agree","terms":terms,"agreed_due":date,"rebate":"0","rows":[line]}).to_string()});
    let create = || app.post("/sales").acting_as(&admin);
    create().json(sale("2025-12-31", None)).await.assert_status(422);
    create().json(sale("2028-02-29", Some(0))).await.assert_status(422);
    create().json(sale("2028-02-29", None)).await.assert_redirect();
    let (order, id) = db::query!("SELECT sales_order_id,id FROM sales_order_items WHERE id<>{original}")
        .select_as::<(u64, u64)>()
        .await?
        .pop()
        .unwrap();
    let url = format!("/sales/{order}");
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&url);
    for expected in [0, 5] {
        post("documents")
            .json(json!({"kind":"invoice","line_id":id,"quantity":5,"expected":expected}))
            .await
            .assert_redirect_to(&url);
    }
    assert_eq!(
        db::query!("SELECT count(*) FROM trade_documents WHERE due='2028-02-29'")
            .scalar::<i64>()
            .await?,
        Some(2)
    );
    Ok(())
}

#[laravel::test]
async fn each_execution_has_one_invoice_for_all_unreturned_lines(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let today = app::http::handlers::posting::today().await?;
    for (sale, side, approve, execute) in [
        (true, "sale", "confirmed", "fulfilled"),
        (false, "purchase", "ordered", "received"),
    ] {
        let parts = format!("{side}_invoice_parts");
        let timing = format!("{side}_billing");
        set(&app, &admin, &parts, "delivery").await;
        set(&app, &admin, &timing, "before_execution").await;
        let (url, line, _) = draft(sale, &parts).await?;
        let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
        let second = if sale {
            let original = SalesOrderItem::find_or_fail(line).await?;
            create!(SalesOrderItem {
                sales_order_id: original.sales_order_id,
                inventory_item_id: original.inventory_item_id,
                quantity: 3,
                unit_price: Decimal::from(100)
            })
            .await?
            .id
        } else {
            let original = PurchaseOrderItem::find_or_fail(line).await?;
            create!(PurchaseOrderItem {
                purchase_order_id: original.purchase_order_id,
                inventory_item_id: original.inventory_item_id,
                quantity: 3,
                unit_cost: Decimal::from(100)
            })
            .await?
            .id
        };
        post("status").json(json!({"status":approve})).await.assert_status(422);
        set(&app, &admin, &timing, "either").await;
        post("status")
            .json(json!({"status":approve}))
            .await
            .assert_redirect_to(&url);
        set(&app, &admin, &parts, "partial").await;
        let legacy = json!({"kind":"invoice","line_id":line,"quantity":1,"expected":0});
        post("documents").json(legacy.clone()).await.assert_status(422);
        post("status")
            .json(json!({"status":execute,"line_id":line,"quantity":4,"expected":0}))
            .await
            .assert_redirect_to(&url);
        post("status")
            .json(json!({"status":execute}))
            .await
            .assert_redirect_to(&url);
        let ids = db::query!(
            "SELECT delivery_id FROM inventory_movements WHERE source={side} AND line_id={line} ORDER BY id"
        )
        .select_as::<u64>()
        .await?;
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        post("documents").json(legacy).await.assert_status(422);
        let batch = |id: u64, rows: serde_json::Value, reference: &str| json!({"kind":"invoice","line_id":line,"quantity":1,"expected":0,"batch":json!({"delivery_id":id,"date":today,"reference":reference,"rows":rows}).to_string()});
        let first = json!([{"line":line,"qty":4,"expected":0}]);
        post("documents")
            .json(batch(ids[1], first.clone(), "A"))
            .await
            .assert_status(422);
        post("documents").json(json!({"kind":"return","original_id":ids[0],"line_id":line,"quantity":1,"expected":0,"reason":"Damage"})).await.assert_redirect_to(&url);
        post("documents")
            .json(batch(ids[0], first, "A"))
            .await
            .assert_status(422);
        let net = json!([{"line":line,"qty":3,"expected":0}]);
        post("documents")
            .json(batch(ids[0], net, "A"))
            .await
            .assert_redirect_to(&url);
        let remainder = json!({"line":line,"qty":6,"expected":3});
        post("documents")
            .json(batch(ids[1], json!([remainder]), "B"))
            .await
            .assert_status(422);
        let all = json!([remainder,{"line":second,"qty":3,"expected":0}]);
        post("documents")
            .json(batch(ids[0], all.clone(), "B"))
            .await
            .assert_status(422);
        post("documents")
            .json(batch(ids[1], all, "B"))
            .await
            .assert_redirect_to(&url);
        let group = ids[1];
        let grouped=db::query!("SELECT count(*) FROM trade_documents h JOIN trade_documents d ON d.header_id=h.id WHERE h.delivery_id={group}").scalar::<u64>().await?;
        assert_eq!(grouped, Some(2));
    }
    Ok(())
}

#[laravel::test]
async fn branch_review_is_local_and_cannot_weaken_company_rules(app: Application) -> laravel::Result<()> {
    let author = User::factory().with_role("admin").create().await?;
    let manager = User::factory().with_role("admin").create().await?;
    let branch = db::query!("INSERT INTO branches(name) VALUES('Second') RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    let warehouse = db::query!("INSERT INTO warehouses(branch_id,name) VALUES({branch},'Second WH') RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    let policy = |amount: &str| {
        app.post("/admin/controls")
            .acting_as(&author)
            .json(json!({"kind":"purchase","branch_id":branch,"threshold":amount,"reason":"Regional review"}))
    };
    policy("1000").await.assert_status(422);
    let reviewer = User::factory().with_role("admin").create().await?;
    policy("1000").await.assert_redirect_to("/work");
    let (first, _, _) = draft(false, "LOCAL").await?;
    app.get(&first)
        .acting_as(&author)
        .await
        .assert_inertia()
        .equals("billing.dual", false);
    app.post(format!("{first}/status"))
        .acting_as(&author)
        .json(json!({"status":"ordered"}))
        .await
        .assert_redirect_to(&first);
    for global in [false, true] {
        if global {
            policy("9999").await.assert_redirect_to("/work");
            set(&app, &author, "purchase_review", "dual").await;
        }
        let (url, line, _) = draft(false, if global { "GLOBAL" } else { "MIXED" }).await?;
        let order = PurchaseOrderItem::find_or_fail(line).await?.purchase_order_id;
        let who = author.id;
        db::query!("INSERT INTO document_authors VALUES('purchase',{order},{who})")
            .insert()
            .await?;
        let item = create!(InventoryItem {
            name: if global { "Extra" } else { "Second" },
            unit: "pc",
            unit_cost: Decimal::from(5)
        })
        .await?;
        create!(PurchaseOrderItem {
            purchase_order_id: order,
            inventory_item_id: item.id,
            quantity: 1,
            unit_cost: Decimal::from(5),
            warehouse_id: warehouse
        })
        .await?;
        app.get(&url)
            .acting_as(&reviewer)
            .await
            .assert_inertia()
            .equals("billing.dual", true);
        let post = |user: &User, status: &str| {
            app.post(format!("{url}/status"))
                .acting_as(user)
                .json(json!({"status":status}))
        };
        post(&manager, "ordered").await.assert_status(422);
        post(&reviewer, "review").await.assert_redirect_to(&url);
        if !global {
            policy("1005").await.assert_redirect_to("/work");
            post(&manager, "ordered").await.assert_status(422);
            post(&reviewer, "review").await.assert_redirect_to(&url);
        }
        post(&manager, "ordered").await.assert_redirect_to(&url);
    }
    Ok(())
}

#[laravel::test]
async fn installments_round_once_and_match_statement_and_historical_aging(app: Application) -> laravel::Result<()> {
    use app::models::Account;
    let admin = User::factory().with_role("admin").create().await?;
    let (_, original, party) = draft(true, "PLAN").await?;
    let item = SalesOrderItem::find_or_fail(original).await?.inventory_item_id;
    let line = json!({"item":item,"qty":"10","warehouse":1,"price":"10.001","tag":"","expires":null,"expenses":"0","spec":{"description":"Product","discount":"0","fixed":false,"taxes":[],"reason":""}});
    let create = |date: &str, percent: &str| {
        app.post("/sales").acting_as(&admin).json(json!({"order_number":"AUTO","entity_id":party,"order_date":"2026-01-01","data":json!({"revision":"","key":"plan","installments":[
        {"due":"2026-01-15","percent":"33.333"},{"due":date,"percent":"33.333"},{"due":"2026-04-30","percent":percent}
    ],"rebate":"0","rows":[line]}).to_string()}))
    };
    create("2026-01-15", "33.334").await.assert_status(422);
    create("2026-02-28", "33.333").await.assert_status(422);
    create("2026-02-28", "33.334").await.assert_redirect();
    let (order, id) = db::query!("SELECT sales_order_id,id FROM sales_order_items WHERE id<>{original}")
        .select_as::<(u64, u64)>()
        .await?
        .pop()
        .unwrap();
    let url = format!("/sales/{order}");
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&url);
    post("documents")
        .json(json!({"kind":"invoice","line_id":id,"quantity":5,"expected":0}))
        .await
        .assert_redirect_to(&url);
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("billing.documents.0.installments.2.amount", "16.669")
        .equals("billing.documents.0.installments.2.due", "2026-04-30");
    let invoice = db::query!("UPDATE trade_documents SET issued='2026-01-01' WHERE sale_id={id} RETURNING id")
        .scalar::<u64>()
        .await?
        .unwrap();
    let account = create!(Account {
        code: "cash",
        name: "Cash",
        kind: "asset"
    })
    .await?
    .id;
    db::query!("INSERT INTO posting_accounts VALUES('cash',{account})")
        .insert()
        .await?;
    let actor = admin.id;
    let voucher = db::query!(
        "INSERT INTO treasury_vouchers(reference,kind,entity_id,fund,amount,entry_date,description,actor_id)
        VALUES('P1','receipt',{party},'cash',20,'2026-02-01','Payment',{actor}) RETURNING id"
    )
    .scalar::<u64>()
    .await?
    .unwrap();
    db::query!("INSERT INTO voucher_allocations VALUES({voucher},{invoice},20)")
        .insert()
        .await?;
    db::query!("UPDATE allocation_history SET recorded_on='2026-03-01' WHERE voucher_id={voucher}")
        .update()
        .await?;
    app.get("/accounting/treasury")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invoices", 1)
        .has_count("allocations", 1)
        .has_count("installments", 3)
        .equals("invoices.0.3", "2026-02-28")
        .equals("invoices.0.5", "30.005")
        .equals("balances.0.2", "30.005")
        .equals("installments.1.3", "13.336");
    let aging = |date: &str| {
        app.get(format!(
            "/reports/activity?party={party}&from=2026-03-02&to=2026-03-02&as_of={date}"
        ))
        .acting_as(&admin)
    };
    aging("2026-02-28")
        .await
        .assert_inertia()
        .has_count("report.rows", 3)
        .equals("report.totals.0.amount", "50.005");
    aging("2026-03-02")
        .await
        .assert_inertia()
        .has_count("report.rows", 2)
        .equals("report.totals.0.amount", "30.005")
        .equals("report.rows.0.amount", "13.336")
        .equals("report.rows.1.amount", "16.669");
    db::query!("UPDATE treasury_vouchers SET reversed_by={actor},reversed_on='2026-03-03' WHERE id={voucher}")
        .update()
        .await?;
    aging("2026-03-02")
        .await
        .assert_inertia()
        .equals("report.totals.0.amount", "30.005");
    aging("2026-03-03")
        .await
        .assert_inertia()
        .equals("report.totals.0.amount", "50.005");
    Ok(())
}

#[laravel::test]
async fn grouped_purchase_installments_absorb_notes_only_from_their_issue_date(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let (url, first, party) = draft(false, "PLAN-BILL").await?;
    let order = PurchaseOrderItem::find_or_fail(first).await?.purchase_order_id;
    let item = create!(InventoryItem {
        name: "Other",
        unit: "pc",
        unit_cost: Decimal::from(5)
    })
    .await?;
    let second = create!(PurchaseOrderItem {
        purchase_order_id: order,
        inventory_item_id: item.id,
        quantity: 2,
        unit_cost: Decimal::from(5)
    })
    .await?
    .id;
    let plan = json!([{"due":"2026-01-31","percent":"50"},{"due":"2026-02-28","percent":"50"}]).to_string();
    db::query!("UPDATE purchase_orders SET installments={plan}::text::jsonb WHERE id={order}")
        .update()
        .await?;
    let post = |suffix: &str| app.post(format!("{url}/{suffix}")).acting_as(&admin);
    post("status")
        .json(json!({"status":"ordered"}))
        .await
        .assert_redirect_to(&url);
    let batch=json!({"date":"2026-01-01","reference":"GROUPED","rows":[{"line":first,"qty":1,"expected":0},{"line":second,"qty":2,"expected":0}]}).to_string();
    post("documents")
        .json(json!({"kind":"invoice","line_id":first,"quantity":1,"expected":0,"batch":batch}))
        .await
        .assert_redirect_to(&url);
    db::query!("UPDATE trade_documents SET issued='2026-01-01' WHERE entity_id={party}")
        .update()
        .await?;
    let original = db::query!("SELECT id FROM trade_documents WHERE purchase_id={first}")
        .scalar::<u64>()
        .await?
        .unwrap();
    post("documents")
        .json(json!({"kind":"note","line_id":first,"quantity":1,"expected":0,"original_id":original,"reason":"Credit"}))
        .await
        .assert_redirect_to(&url);
    db::query!("UPDATE trade_documents SET issued='2026-02-10' WHERE original_id={original}")
        .update()
        .await?;
    let aging = |date: &str| {
        app.get(format!(
            "/reports/activity?party={party}&from=2026-03-02&to=2026-03-02&as_of={date}"
        ))
        .acting_as(&admin)
    };
    aging("2026-02-09")
        .await
        .assert_inertia()
        .has_count("report.rows", 2)
        .equals("report.rows.0.amount", "55.000")
        .equals("report.totals.0.amount", "110.000");
    aging("2026-02-10")
        .await
        .assert_inertia()
        .has_count("report.rows", 1)
        .equals("report.rows.0.metric", "payable")
        .equals("report.totals.0.amount", "10.000");
    app.get("/accounting/treasury")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invoices", 1)
        .equals("invoices.0.3", "2026-02-28")
        .equals("invoices.0.5", "10.000");
    Ok(())
}
