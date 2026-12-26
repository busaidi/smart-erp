use app::models::{Entity, InventoryItem, User};
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*};
use serde_json::Value;

const VAT: &str = "/accounting/vat";
const TAXES: &str = "/accounting/taxes";

#[test]
fn group_selection_survives_partial_billing_and_legacy_charges_still_load() -> laravel::Result<()> {
    use app::http::handlers::{
        order_lines::{Charge, calculate, components, record_selection},
        taxes::Tax,
    };
    let mut vat: Tax = serde_json::from_value(definition("VAT", "purchase"))?;
    vat.id = 1;
    let mut fee = vat.clone();
    fee.id = 2;
    fee.code = "FEE".into();
    fee.category = "extra".into();
    fee.position = 2;
    fee.side = "internal".into();
    fee.amount = Decimal::from(2);
    let mut group = vat.clone();
    group.id = 3;
    group.code = "COMBINED".into();
    group.method = "group".into();
    group.category = "group".into();
    group.children = vec![1, 2];
    group.amount = Decimal::default();
    let catalog = [vat, fee, group];
    let parts = components(&catalog, &[3], "purchase", catalog[0].starts)?;
    let (net, mut charges) = calculate(&Decimal::from(100), 4, &parts)?;
    record_selection(&mut charges, &catalog, &[3], |_| "party");
    assert_eq!(net, Decimal::from(100));
    assert_eq!(charges.iter().map(|c| c.id).collect::<Vec<_>>(), [2, 1]);
    for c in &mut charges {
        c.portion(0, 1, 4);
        assert_eq!(c.base, Decimal::from(25));
        let choice = c.selection.as_ref().unwrap();
        assert_eq!(
            (choice.id, choice.code.as_str(), choice.source.as_str()),
            (3, "COMBINED", "party")
        );
    }
    assert_eq!(
        charges.iter().map(|c| c.tax.clone()).sum::<Decimal>(),
        "1.750".parse::<Decimal>().unwrap()
    );
    let mut legacy = json!(charges[0]);
    for key in ["selection", "starts", "ends"] {
        legacy.as_object_mut().unwrap().remove(key);
    }
    let old: Charge = serde_json::from_value(legacy.clone())?;
    assert_eq!(json!(old), legacy);
    Ok(())
}

#[test]
fn inclusive_compound_recovery_and_rounding() -> laravel::Result<()> {
    use app::http::handlers::{
        order_lines::{calculate, fraction},
        taxes::Tax,
    };
    let mut vat: Tax = serde_json::from_value(definition("VAT", "purchase"))?;
    vat.included = true;
    vat.recover = Decimal::from(50);
    let (net, charges) = calculate(&Decimal::from(105), 1, &[&vat])?;
    assert_eq!(net, Decimal::from(100));
    assert_eq!(charges[0].tax, Decimal::from(5));
    assert_eq!(charges[0].deductible, "2.500".parse::<Decimal>().unwrap());
    vat.included = false;
    let mut fee = vat.clone();
    fee.method = "fixed".into();
    fee.category = "extra".into();
    fee.amount = Decimal::from(2);
    for (cascade, expected) in [(true, "107.100"), (false, "107.000")] {
        fee.compound = cascade;
        let (net, charges) = calculate(&Decimal::from(100), 1, &[&fee, &vat])?;
        let total = net + charges.into_iter().map(|c| c.tax).sum::<Decimal>();
        assert_eq!(total, expected.parse::<Decimal>().unwrap());
        assert_eq!((0..3).map(|i| fraction(&total, i, 1, 3)).sum::<Decimal>(), total);
    }
    Ok(())
}

fn definition(code: &str, side: &str) -> Value {
    json!({"code":code,"side":side,"ar":"قيمة مضافة","en":"Value added","label":code,"category":"standard","scope":"goods","method":"percent",
        "amount":"5","included":false,"compound":false,"position":10,"recover":"100","bucket":"VAT","box_id":"1a","refund_box":"1a","starts":"2024-01-01",
        "ends":null,"active":true,"preferred":false,"children":[]})
}

#[laravel::test]
async fn partial_grouped_bills_leave_exact_credit_and_quantity(app: Application) -> laravel::Result<()> {
    use app::models::{Account, SalesOrder, SalesOrderItem};
    let actor = User::factory().with_role("admin").create().await?;
    let party = create!(Entity {
        name: "Split",
        kind: "customer"
    })
    .await?
    .id;
    let date = app::http::handlers::posting::today().await?;
    let order = create!(SalesOrder {
        entity_id: party,
        order_number: "Split",
        status: "confirmed",
        order_date: date
    })
    .await?
    .id;
    let mut lines = vec![];
    let tax = definition("Five", "sale");
    app.post(TAXES)
        .acting_as(&actor)
        .json(json!({"data":tax.to_string()}))
        .await
        .assert_redirect_to(TAXES);
    let code = db::query!("SELECT id FROM tax_codes").scalar::<u64>().await?.unwrap();
    db::query!("UPDATE company_settings SET detailed_vat=true")
        .update()
        .await?;
    for qty in [10, 4, 2] {
        let item = create!(InventoryItem {
            name: format!("Item {qty}"),
            quantity: qty,
            unit: "pc",
            unit_cost: Decimal::from(1)
        })
        .await?
        .id;
        let id = create!(SalesOrderItem {
            sales_order_id: order,
            inventory_item_id: item,
            quantity: qty,
            unit_price: Decimal::from(10)
        })
        .await?
        .id;
        let spec =
            json!({"description":"Snapshot","taxes":[code],"discount":"0","fixed":false,"reason":"","detailed":true})
                .to_string();
        db::query!("UPDATE sales_order_items SET spec={spec}::text::jsonb WHERE id={id}")
            .update()
            .await?;
        lines.push(id);
    }
    let url = format!("/sales/{order}/documents");
    for (a, b, qty, expected, other) in [(0, 1, 6, 0, 4), (0, 2, 4, 6, 2)] {
        let batch = json!({"date":date,"rows":[{"line":lines[a],"qty":qty,"expected":expected},{"line":lines[b],"qty":other,"expected":0}]});
        app.post(&url).acting_as(&actor).json(json!({"kind":"invoice","line_id":lines[a],"quantity":qty,"expected":expected,"batch":batch.to_string()})).await.assert_redirect();
    }
    let bills = db::query!("SELECT id,total::text FROM invoice_balances ORDER BY id")
        .select_as::<(u64, String)>()
        .await?;
    assert_eq!(bills.len(), 2);
    assert_eq!(bills[0].1, "105.000");
    assert_eq!(bills[1].1, "63.000");
    let cash = create!(Account {
        code: "cash",
        name: "Cash",
        kind: "asset"
    })
    .await?
    .id;
    db::query!("INSERT INTO posting_accounts VALUES('cash',{cash})")
        .insert()
        .await?;
    let who = actor.id;
    let invoice = bills[0].0;
    let voucher=db::query!("INSERT INTO treasury_vouchers(reference,kind,entity_id,fund,amount,entry_date,description,actor_id) VALUES('Split','receipt',{party},'cash',30,{date},'Test',{who}) RETURNING id").scalar::<u64>().await?.unwrap();
    db::query!("INSERT INTO voucher_allocations VALUES({voucher},{invoice},30)")
        .insert()
        .await?;
    db::query!("UPDATE tax_codes SET active=false").update().await?;
    let note =
        json!({"line_id":lines[0],"quantity":2,"expected":0,"original_id":invoice,"kind":"note","reason":"Correction"});
    app.post(&url).acting_as(&actor).json(note).await.assert_redirect();
    let open = db::query!("SELECT balance::text FROM invoice_balances ORDER BY id")
        .select_as::<String>()
        .await?;
    assert_eq!(open, ["54.000", "63.000"]);
    assert_eq!(db::query!("SELECT count(*) FROM trade_documents n JOIN trade_documents d ON d.id=n.original_id WHERE n.kind='note' AND n.breakdown->0->'selection'=d.breakdown->0->'selection' AND n.breakdown->0->>'starts'=d.breakdown->0->>'starts'").scalar::<i64>().await?,Some(1));
    app.get(VAT)
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.output", "7.000");
    app.assert_database_empty("inventory_movements").await;
    Ok(())
}

#[laravel::test]
async fn vat_purchase_and_sale_reconcile_with_posting(app: Application) -> laravel::Result<()> {
    use app::models::Account;
    let actor = User::factory().with_role("admin").create().await?;
    let party = create!(Entity {
        name: "Tax test",
        kind: "both"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "A",
        quantity: 10,
        unit_cost: Decimal::from(10),
        unit: "pc"
    })
    .await?
    .id;
    for (purpose, kind) in [
        ("deferred", "liability"),
        ("input_tax", "asset"),
        ("output_tax", "liability"),
        ("expense", "expense"),
        ("received_unbilled", "liability"),
        ("payable", "liability"),
        ("receivable", "asset"),
    ] {
        let id = create!(Account {
            code: purpose,
            name: purpose,
            kind
        })
        .await?
        .id;
        db::query!("INSERT INTO posting_accounts VALUES({purpose},{id})")
            .insert()
            .await?;
    }
    db::query!("UPDATE company_settings SET posting_from='2024-01-01',detailed_vat=true")
        .update()
        .await?;
    let today = db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date::text")
        .scalar::<String>()
        .await?
        .unwrap();
    for (module, side, price, status) in [
        ("purchases", "purchase", "12000", "ordered"),
        ("sales", "sale", "10000", "confirmed"),
    ] {
        let mut tax = definition(module, side);
        tax["recover"] = json!("50");
        app.post(TAXES)
            .acting_as(&actor)
            .json(json!({"data":tax.to_string()}))
            .await
            .assert_redirect_to(TAXES);
        let id = db::query!("SELECT id FROM tax_codes WHERE side={side}")
            .scalar::<u64>()
            .await?
            .unwrap();
        let row = json!({"item":item,"warehouse":1,"price":price,"qty":"1","tag":"","expenses":"0","spec":{"description":"A","discount":"0","fixed":false,"taxes":[id],"reason":"QA"}});
        let body = json!({"order_number":"AUTO","entity_id":party,"order_date":today,"data":json!({"revision":"","key":module,"rebate":"0","rows":[row]}).to_string()});
        app.post(format!("/{module}"))
            .acting_as(&actor)
            .json(body)
            .await
            .assert_redirect();
        let (order, line) = db::query!("SELECT order_id,id FROM trade_lines WHERE side={side}")
            .select_as::<(u64, u64)>()
            .await?
            .pop()
            .unwrap();
        let url = format!("/{module}/{order}");
        app.post(format!("{url}/status"))
            .acting_as(&actor)
            .json(json!({"status":status}))
            .await
            .assert_redirect_to(&url);
        let batch = json!({"date":today,"reference":"Ref-1","rows":[{"line":line,"qty":1,"expected":0}]});
        app.post(format!("{url}/documents"))
            .acting_as(&actor)
            .json(json!({"kind":"invoice","line_id":line,"quantity":1,"expected":0,"batch":batch.to_string()}))
            .await
            .assert_redirect_to(&url);
        if side == "purchase" {
            app.get(VAT)
                .acting_as(&actor)
                .await
                .assert_inertia()
                .equals("data.balance", "-300.000");
        }
    }
    app.get(VAT)
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.balance", "200.000")
        .equals("data.blocked", "300.000")
        .equals("data.ledger_input", "300.000")
        .equals("data.ledger_output", "500.000");
    Ok(())
}

#[laravel::test]
async fn grouped_invoice_preserves_lines_allocations_and_vat_locks(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    let other = User::factory().with_role("pending").create().await?;
    app.get(TAXES).acting_as(&other).await.assert_status(403);
    let party = create!(Entity {
        name: "Buyer",
        kind: "both"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Part",
        unit: "pc",
        unit_cost: Decimal::from(5),
        quantity: 20
    })
    .await?
    .id;
    let today = db::query!("SELECT (now() AT TIME ZONE 'Asia/Muscat')::date::text")
        .scalar::<String>()
        .await?
        .unwrap();
    for (code, side) in [("S", "sale"), ("P", "purchase"), ("Z", "sale")] {
        let mut def = definition(code, side);
        if code == "Z" {
            def["category"] = json!("zero");
            def["amount"] = json!("0");
        }
        app.post(TAXES)
            .acting_as(&user)
            .json(json!({"data":def.to_string()}))
            .await
            .assert_redirect_to(TAXES);
    }
    app.post(format!("{TAXES}/options"))
        .acting_as(&user)
        .json(json!({"action":"enable","reason":"test"}))
        .await
        .assert_redirect_to(TAXES);
    let ids = db::query!("SELECT id FROM tax_codes ORDER BY id")
        .select_as::<u64>()
        .await?;
    let profile = json!({"sale":"Public","purchase":"Vendor only","code":"00125","sales":[ids[0]],"purchases":[ids[1]],"vendors":[{"vendor":party,"code":"NB-7","description":"Private"}],"pack_barcode":""});
    app.put(format!("/inventory/{item}"))
        .acting_as(&user)
        .json(json!({"name":"Part","unit":"pc","unit_cost":"5","reorder_level":0,"profile":profile.to_string()}))
        .await
        .assert_redirect_to("/inventory");
    app.get("/sales/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("editor.items.0.description", "Public")
        .equals("editor.items.0.vendors", Value::Null);
    let line = json!({"item":item,"qty":"10","warehouse":1,"price":"5","tag":"","expires":null,"expenses":"0","spec":{"description":"Public","discount":"10","fixed":false,"taxes":[ids[0]],"reason":""}});
    let mut second = line.clone();
    second["qty"] = json!("1");
    second["price"] = json!("40");
    second["spec"]["taxes"] = json!([ids[1]]);
    second["spec"]["reason"] = json!("approved override");
    second["spec"]["discount"] = json!("0");
    let order = |r: &Value| json!({"order_number":"AUTO","entity_id":party,"order_date":today,"data":json!({"revision":"","key":"K1","terms":15,"rebate":"0","rows":[line,r]}).to_string()});
    app.post("/sales")
        .acting_as(&user)
        .json(order(&second))
        .await
        .assert_status(422);
    app.assert_database_empty("sales_orders").await;
    app.assert_database_empty("sales_order_items").await;
    second["spec"]["taxes"] = json!([ids[2]]);
    app.post("/sales")
        .acting_as(&user)
        .json(order(&second))
        .await
        .assert_redirect();
    app.post("/sales")
        .acting_as(&user)
        .json(order(&second))
        .await
        .assert_status(422);
    let so = db::query!("SELECT id FROM sales_orders")
        .scalar::<u64>()
        .await?
        .unwrap();
    let lines = db::query!("SELECT id FROM sales_order_items ORDER BY id")
        .select_as::<u64>()
        .await?;
    let url = format!("/sales/{so}");
    let sources = db::query!("SELECT spec->'charges'->0->'selection'->>'source' FROM sales_order_items ORDER BY id")
        .select_as::<String>()
        .await?;
    assert_eq!(sources, ["item", "manual"]);
    app.post(format!("{url}/status"))
        .acting_as(&user)
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&url);
    let request = |qty: i64| json!({"kind":"invoice","line_id":lines[0],"quantity":10,"expected":0,"batch":json!({"date":today,"rows":[{"line":lines[0],"qty":10,"expected":0},{"line":lines[1],"qty":qty,"expected":0}]}).to_string()});
    let docs = format!("{url}/documents");
    app.post(&docs)
        .acting_as(&user)
        .json(request(2))
        .await
        .assert_status(422);
    app.assert_database_empty("trade_documents").await;
    app.post(&docs)
        .acting_as(&user)
        .json(request(1))
        .await
        .assert_redirect_to(&url);
    app.post(&docs)
        .acting_as(&user)
        .json(request(1))
        .await
        .assert_status(422);
    app.assert_database_count("trade_documents", 2).await;
    assert_eq!(db::query!("SELECT count(*) FROM trade_documents WHERE breakdown->0->'selection'->>'source'='order' AND breakdown->0->>'starts'='2024-01-01'").scalar::<i64>().await?,Some(2));
    let (invoice, total) = db::query!("SELECT id,total::text FROM invoice_balances")
        .select_as::<(u64, String)>()
        .await?
        .pop()
        .unwrap();
    assert_eq!(total, "87.250");
    app.get(VAT)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("data.output", "2.250");
    let lock = |action: &str, id: Option<u64>| json!({"from":today,"to":today,"action":action,"id":id,"reason":"reconciliation"});
    app.post(VAT)
        .acting_as(&user)
        .json(lock("review", None))
        .await
        .assert_redirect();
    let period = db::query!("SELECT id FROM vat_periods").scalar::<u64>().await?;
    app.post(VAT)
        .acting_as(&user)
        .json(lock("close", period))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&reviewer)
        .json(lock("close", period))
        .await
        .assert_redirect();
    let note =
        json!({"line_id":lines[0],"kind":"note","original_id":invoice,"quantity":2,"expected":0,"reason":"adjustment"});
    app.post(&docs)
        .acting_as(&user)
        .json(note.clone())
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&reviewer)
        .json(lock("reopen", period))
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&user)
        .json(note)
        .await
        .assert_redirect_to(&url);
    assert_eq!(
        db::query!("SELECT balance::text FROM invoice_balances")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("77.800")
    );
    app.get(VAT)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("data.output", "1.800");
    // Two rows on the same invoice without box assignments must block review once.
    db::query!("UPDATE trade_documents SET breakdown=jsonb_set(breakdown,ARRAY['0','box_id'],to_jsonb(' '::text)) WHERE kind='invoice'")
        .update().await?;
    app.get(VAT)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("data.unclassified", 1);
    app.post(VAT)
        .acting_as(&user)
        .json(lock("review", None))
        .await
        .assert_status(422);
    app.assert_database_count("vat_periods", 1).await;
    Ok(())
}
