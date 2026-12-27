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
        if side == "purchase" {
            for category in ["import", "reverse"] {
                let mut unsupported = definition(category, side);
                unsupported["category"] = json!(category);
                app.post(TAXES)
                    .acting_as(&actor)
                    .json(json!({"data":unsupported.to_string()}))
                    .await
                    .assert_redirect_to(TAXES);
                let child = db::query!("SELECT id FROM tax_codes WHERE code=upper({category})")
                    .scalar::<u64>()
                    .await?
                    .unwrap();
                let code = format!("group-{category}");
                let mut group = definition(&code, side);
                group["category"] = json!("group");
                group["method"] = json!("group");
                group["amount"] = json!("0");
                group["children"] = json!([child]);
                app.post(TAXES)
                    .acting_as(&actor)
                    .json(json!({"data":group.to_string()}))
                    .await
                    .assert_redirect_to(TAXES);
                let parent = db::query!("SELECT id FROM tax_codes WHERE code=upper({code})")
                    .scalar::<u64>()
                    .await?
                    .unwrap();
                for tax in [child, parent] {
                    let denied = json!({"date":today,"reference":"Ref-1","rows":[{"line":line,"qty":1,"expected":0,"taxes":[tax],"reason":"Test"}]});
                    app.post(format!("{url}/documents")).acting_as(&actor).json(json!({"kind":"invoice","line_id":line,"quantity":1,"expected":0,"batch":denied.to_string()})).await.assert_status(422);
                    app.assert_database_empty("trade_documents").await;
                }
            }
        }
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
    let settlement = create!(Account {
        code: "VATCLEAR",
        name: "VAT clearing",
        kind: "liability"
    })
    .await?
    .id;
    db::query!("INSERT INTO posting_accounts VALUES('vat_settlement',{settlement})")
        .insert()
        .await?;
    let review = User::factory().with_role("admin").create().await?;
    app.post(VAT)
        .acting_as(&actor)
        .json(json!({"action":"review","from":today,"to":today,"reason":"Test"}))
        .await
        .assert_redirect();
    let period = db::query!("SELECT id FROM vat_periods").scalar::<u64>().await?.unwrap();
    let change = |action: &str, journal: Option<u64>| json!({"action":action,"from":today,"to":today,"reason":"Test","id":period,"journal":journal});
    app.post(VAT)
        .acting_as(&review)
        .json(change("close", None))
        .await
        .assert_redirect();
    let mut posted = vec![];
    for reverse in [false, true] {
        let id=db::query!("INSERT INTO journal_entries(entry_date,description,status,created_at,updated_at) VALUES({today}::text::date,'Clearing','posted',now(),now()) RETURNING id").scalar::<u64>().await?.unwrap();
        db::query!("INSERT INTO journal_entry_lines(journal_entry_id,account_id,debit,credit,created_at,updated_at)
            SELECT {id},account_id,greatest(delta,0),greatest(-delta,0),now(),now() FROM (
            SELECT account_id,(CASE purpose WHEN 'output_tax' THEN 500 WHEN 'input_tax' THEN -300 ELSE -200 END)*(CASE WHEN {reverse} THEN -1 ELSE 1 END) delta
            FROM posting_accounts WHERE purpose IN ('output_tax','input_tax','vat_settlement')) q").insert().await?;
        posted.push(id);
    }
    app.post(VAT)
        .acting_as(&review)
        .json(change("settle", Some(posted[1])))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&actor)
        .json(change("settle", Some(posted[0])))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&review)
        .json(change("settle", Some(posted[0])))
        .await
        .assert_redirect();
    app.post(VAT)
        .acting_as(&review)
        .json(change("settle", Some(posted[0])))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&review)
        .json(change("reopen", None))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&review)
        .json(change("reverse_settlement", Some(posted[1])))
        .await
        .assert_redirect();
    app.post(VAT)
        .acting_as(&review)
        .json(change("reopen", None))
        .await
        .assert_redirect();
    app.get(VAT)
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.ledger_input", "300.000")
        .equals("data.ledger_output", "500.000");
    app.assert_database_count("vat_settlement_entries", 2).await;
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

#[laravel::test]
async fn rollout_freezes_language_and_tax_selection_but_can_pause_new_issues(app: Application) -> laravel::Result<()> {
    let actor = User::factory().with_role("admin").create().await?;
    let party = create!(Entity {
        name: "VAT QA",
        kind: "both"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Stock",
        quantity: 10,
        unit: "pc",
        unit_cost: Decimal::from(1)
    })
    .await?
    .id;
    let today = app::http::handlers::posting::today().await?;
    let options = format!("{TAXES}/options");
    let rollout = |stage: &str, category: &str| json!({"action":"rollout","reason":"QA", "settings":json!({"stage":stage,"require_approval":false,"sale":[category],"purchase":["standard"]}).to_string()});
    let update = |key: &str, value: &str| json!({"key":key,"value":value,"party":party,"reason":"QA"});
    let policies = "/admin/settings/policies";
    app.post(&options)
        .acting_as(&User::factory().with_role("sales").create().await?)
        .json(rollout("drafts", "standard"))
        .await
        .assert_status(403);
    for category in ["reverse", "import", "other"] {
        app.post(&options)
            .acting_as(&actor)
            .json(rollout("grouped", category))
            .await
            .assert_status(422);
    }
    for code in ["first", "second"] {
        app.post(TAXES)
            .acting_as(&actor)
            .json(json!({"data":definition(code,"sale").to_string()}))
            .await
            .assert_redirect();
    }
    app.post(&options)
        .acting_as(&actor)
        .json(json!({"action":"enable","reason":"Test"}))
        .await
        .assert_redirect();
    let ids = db::query!("SELECT id FROM tax_codes ORDER BY id")
        .select_as::<u64>()
        .await?;
    let profile = json!({"sale":"Public","purchase":"Vendor only","code":"QA","sales":[ids[0]],"purchases":[],"vendors":[],"pack_barcode":""});
    app.put(format!("/inventory/{item}"))
        .acting_as(&actor)
        .json(json!({"name":"Stock","unit":"pc","unit_cost":"1","reorder_level":0,"profile":profile.to_string()}))
        .await
        .assert_redirect();
    let order = |tax: u64, reason: &str| {
        let line = json!({"item":item,"warehouse":1,"price":"5","qty":"2","tag":"","expenses":"0","spec":{"description":"Stock","discount":"0","fixed":false,"taxes":[tax],"reason":reason}});
        json!({"order_number":"AUTO","entity_id":party,"order_date":today,"data":json!({"revision":"","key":"Rollout","rebate":"0","rows":[line]}).to_string()})
    };
    app.post(policies)
        .acting_as(&actor)
        .json(update("sale_tax_selection", "manual"))
        .await
        .assert_redirect();
    app.post("/sales")
        .acting_as(&actor)
        .json(order(ids[0], ""))
        .await
        .assert_status(422);
    app.post(policies)
        .acting_as(&actor)
        .json(update("sale_tax_selection", "automatic"))
        .await
        .assert_redirect();
    app.post(policies)
        .acting_as(&actor)
        .json(update("document_language", "bilingual"))
        .await
        .assert_redirect();
    app.post(&options)
        .acting_as(&actor)
        .json(rollout("drafts", "standard"))
        .await
        .assert_redirect();
    app.post("/sales")
        .acting_as(&actor)
        .json(order(ids[1], "Change"))
        .await
        .assert_status(422);
    app.assert_database_empty("sales_orders").await;
    app.post("/sales")
        .acting_as(&actor)
        .json(order(ids[0], ""))
        .await
        .assert_redirect();
    let (order, line) = db::query!("SELECT order_id,id FROM trade_lines WHERE side='sale'")
        .select_as::<(u64, u64)>()
        .await?
        .pop()
        .unwrap();
    let url = format!("/sales/{order}");
    app.post(format!("{url}/status"))
        .acting_as(&actor)
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&url);
    app.post(policies)
        .acting_as(&actor)
        .json(update("document_language", "en"))
        .await
        .assert_redirect();
    app.post(policies)
        .acting_as(&actor)
        .json(update("sale_tax_selection", "flexible"))
        .await
        .assert_redirect();
    let invoice = |tax: u64, expected: i64| json!({"kind":"invoice","line_id":line,"quantity":1,"expected":expected,"batch":json!({"date":today,"rows":[{"line":line,"qty":1,"expected":expected,"taxes":[tax],"reason":"QA"}]}).to_string()});
    let docs = format!("{url}/documents");
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 0))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(rollout("single", "exempt"))
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 0))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(rollout("grouped", "standard"))
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[1], 0))
        .await
        .assert_status(422);
    let protected = json!({"action":"rollout","reason":"QA", "settings":json!({"stage":"grouped","require_approval":true,"sale":["standard"],"purchase":["standard"]}).to_string()});
    app.post(&options)
        .acting_as(&actor)
        .json(protected)
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 0))
        .await
        .assert_status(422);
    let grant = json!({"action":"approve","id":ids[0],"reason":"Test sales only", "settings":json!({"starts":today,"reference":"QA-TEST"}).to_string()});
    app.post(&options)
        .acting_as(&actor)
        .json(grant.clone())
        .await
        .assert_redirect();
    app.post(&options)
        .acting_as(&actor)
        .json(grant)
        .await
        .assert_status(422);
    app.assert_database_empty("trade_documents").await;
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 0))
        .await
        .assert_redirect_to(&url);
    let grant = db::query!("SELECT id FROM vat_approvals")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(&options)
        .acting_as(&actor)
        .json(json!({"action":"revoke","id":grant,"reason":"Withdraw QA approval"}))
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 1))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(rollout("drafts", "standard"))
        .await
        .assert_redirect();
    app.post(&docs)
        .acting_as(&actor)
        .json(invoice(ids[0], 1))
        .await
        .assert_status(422);
    app.assert_database_count("trade_documents", 1).await;
    app.get(&url)
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("billing.documents.0.document_language", "bilingual")
        .equals("billing.editor.issue.stage", "drafts")
        .equals("billing.editor.issue.selection", "automatic");
    let template = json!({"reference":"QA-only","starts":today,"boxes":["different"]});
    app.post(&options)
        .acting_as(&actor)
        .json(json!({"action":"template","settings":template.to_string(),"reason":"QA"}))
        .await
        .assert_redirect();
    app.get(format!("{VAT}?from={today}&to={today}"))
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.unmapped.0", "1a");
    app.post(VAT)
        .acting_as(&actor)
        .json(json!({"from":today,"to":today,"reason":"QA","action":"review"}))
        .await
        .assert_status(422);
    app.assert_database_empty("vat_periods").await;
    Ok(())
}

#[laravel::test]
async fn vat_template_is_dated_and_frozen_on_review(app: Application) -> laravel::Result<()> {
    let actor = User::factory().with_role("admin").create().await?;
    let template = |starts: &str, boxes: Vec<&str>| json!({"action":"template","reason":"QA", "settings":json!({"starts":starts,"boxes":boxes,"reference":"QA template"}).to_string()});
    let options = format!("{TAXES}/options");
    app.post(&options)
        .acting_as(&actor)
        .json(template("2024-02-01", vec!["a", "a"]))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(template("2024-02-01", vec!["a", "b"]))
        .await
        .assert_redirect();
    let submit = |from: &str| json!({"action":"review","from":from,"to":"2024-02-29","reason":"QA"});
    app.post(VAT)
        .acting_as(&actor)
        .json(submit("2024-01-31"))
        .await
        .assert_status(422);
    app.post(VAT)
        .acting_as(&actor)
        .json(submit("2024-02-01"))
        .await
        .assert_redirect();
    app.post(&options)
        .acting_as(&actor)
        .json(template("2024-02-10", vec!["c"]))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(template("2024-03-01", vec!["c"]))
        .await
        .assert_redirect();
    let id = db::query!("SELECT id FROM vat_periods").scalar::<u64>().await?.unwrap();
    app.get(format!("{VAT}?version={id}"))
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.template.starts", "2024-02-01")
        .equals("data.boxes.1.box", "b");
    Ok(())
}

#[test]
fn partial_deduction_and_milli_unit_rounding_are_conserved() -> laravel::Result<()> {
    use app::http::handlers::{order_lines::calculate, taxes::Tax};
    let mut tax: Tax = serde_json::from_value(definition("QA", "purchase"))?;
    tax.recover = Decimal::from(60);
    let (_, parts) = calculate(&Decimal::from(200), 3, &[&tax])?;
    assert_eq!(parts[0].tax, Decimal::from(10));
    assert_eq!(parts[0].deductible, Decimal::from(6));
    let mut total = Decimal::default();
    for used in 0..3 {
        let mut part = parts[0].clone();
        part.portion(used, 1, 3);
        assert!(part.tax >= part.deductible);
        total += part.tax - part.deductible;
    }
    assert_eq!(total, Decimal::from(4));
    let small = "0.010".parse::<Decimal>().unwrap();
    let (_, per_line) = calculate(&small, 1, &[&tax])?;
    let (_, together) = calculate(&(small * Decimal::from(3)), 3, &[&tax])?;
    assert_eq!(&per_line[0].tax * Decimal::from(3), "0.003".parse::<Decimal>().unwrap());
    assert_eq!(together[0].tax, "0.002".parse::<Decimal>().unwrap());
    Ok(())
}

struct VatSale {
    actor: User,
    tax: u64,
    regular: u64,
    extra: u64,
    line: u64,
    url: String,
}

fn distribution(tax: u64, parts: Value) -> Value {
    json!({"action":"distribution","id":tax,"reason":"QA approval","settings":parts.to_string()})
}

async fn vat_sale(app: &Application) -> laravel::Result<VatSale> {
    use app::models::{Account, SalesOrder, SalesOrderItem};
    let actor = User::factory().with_role("admin").create().await?;
    let party = create!(Entity {
        name: "Allocation QA",
        kind: "customer"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "A",
        quantity: 4,
        unit_cost: Decimal::from(1),
        unit: "pc"
    })
    .await?
    .id;
    for (purpose, kind) in [
        ("receivable", "asset"),
        ("sales", "revenue"),
        ("deferred", "liability"),
        ("input_tax", "asset"),
        ("output_tax", "liability"),
    ] {
        let account = create!(Account {
            code: purpose,
            name: purpose,
            kind
        })
        .await?
        .id;
        db::query!("INSERT INTO posting_accounts VALUES({purpose},{account})")
            .insert()
            .await?;
    }
    let extra = create!(Account {
        code: "V2",
        name: "Additional VAT",
        kind: "liability"
    })
    .await?
    .id;
    let regular = db::query!("SELECT account_id FROM posting_accounts WHERE purpose='output_tax'")
        .scalar::<u64>()
        .await?
        .unwrap();
    db::query!("UPDATE company_settings SET detailed_vat=true,posting_from='2024-01-01'")
        .update()
        .await?;
    let date = app::http::handlers::posting::today().await?;
    app.post(TAXES)
        .acting_as(&actor)
        .json(json!({"data":definition("Sale","sale").to_string()}))
        .await
        .assert_redirect();
    let tax = db::query!("SELECT id FROM tax_codes").scalar::<u64>().await?.unwrap();
    let order = create!(SalesOrder {
        entity_id: party,
        order_number: "Distribution",
        status: "confirmed",
        order_date: date
    })
    .await?
    .id;
    let line = create!(SalesOrderItem {
        sales_order_id: order,
        inventory_item_id: item,
        quantity: 2,
        unit_price: Decimal::from(100)
    })
    .await?
    .id;
    let spec =
        json!({"description":"QA","taxes":[tax],"discount":"0","fixed":false,"reason":"","detailed":true}).to_string();
    db::query!("UPDATE sales_order_items SET spec={spec}::text::jsonb WHERE id={line}")
        .update()
        .await?;
    let url = format!("/sales/{order}/documents");
    Ok(VatSale {
        actor,
        tax,
        regular,
        extra,
        line,
        url,
    })
}

#[laravel::test]
async fn vat_accounts_split_and_notes_follow_the_original_allocation(app: Application) -> laravel::Result<()> {
    let VatSale {
        actor,
        tax,
        regular,
        extra,
        line,
        url,
    } = vat_sale(&app).await?;
    let config = |parts| distribution(tax, parts);
    let options = format!("{TAXES}/options");
    app.post(&options)
        .acting_as(&actor)
        .json(config(json!([{"account":extra,"share":"40"}])))
        .await
        .assert_status(422);
    app.post(&options)
        .acting_as(&actor)
        .json(config(
            json!([{"account":extra,"share":"40"},{"account":regular,"share":"60"}]),
        ))
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&actor)
        .json(json!({"line_id":line,"kind":"invoice","quantity":2,"expected":0}))
        .await
        .assert_redirect();
    let invoice = db::query!("SELECT id FROM trade_documents WHERE sale_id={line}")
        .scalar::<u64>()
        .await?
        .unwrap();
    let balance = || async {
        db::query!("SELECT sum(credit-debit) FROM journal_entry_lines WHERE account_id={extra}")
            .scalar::<Decimal>()
            .await
    };
    assert_eq!(balance().await?, Some(Decimal::from(4)));
    app.post(&options)
        .acting_as(&actor)
        .json(config(json!([])))
        .await
        .assert_redirect();
    for used in 0..2 {
        app.post(&url).acting_as(&actor).json(json!({"kind":"note","line_id":line,"quantity":1,"expected":used,"original_id":invoice,"reason":"Correction"})).await.assert_redirect();
        assert_eq!(balance().await?, Some(Decimal::from(2 - 2 * used)));
        app.get(VAT)
            .acting_as(&actor)
            .await
            .assert_inertia()
            .equals("data.ledger_output", if used == 0 { "5.000" } else { "0.000" });
    }
    Ok(())
}

#[laravel::test]
async fn vat_missing_mapping_rolls_back_the_whole_invoice_before_retry(app: Application) -> laravel::Result<()> {
    let VatSale {
        actor,
        tax,
        regular,
        extra,
        line,
        url,
    } = vat_sale(&app).await?;
    let options = format!("{TAXES}/options");
    let request = json!({"line_id":line,"kind":"invoice","quantity":2,"expected":0});
    let split = json!([{"account":extra,"share":"40"},{"account":regular,"share":"60"}]);
    // Simulate a company activated before all posting accounts had been assigned.
    // The first attempt lacks the default tax account. The second fails after allocation.
    for purpose in ["output_tax", "receivable"] {
        if purpose == "receivable" {
            app.post(&options)
                .acting_as(&actor)
                .json(distribution(tax, split.clone()))
                .await
                .assert_redirect();
        }
        let account = db::query!("DELETE FROM posting_accounts WHERE purpose={purpose} RETURNING account_id")
            .scalar::<u64>()
            .await?
            .unwrap();
        app.post(&url)
            .acting_as(&actor)
            .json(request.clone())
            .await
            .assert_invalid(&["status"]);
        assert_eq!(
            db::query!(
                "SELECT NOT EXISTS(
                SELECT 1 FROM trade_documents UNION ALL SELECT 1 FROM vat_allocations
                UNION ALL SELECT 1 FROM journal_entries UNION ALL SELECT 1 FROM journal_sources
                UNION ALL SELECT 1 FROM recognition_state UNION ALL SELECT 1 FROM invoice_numbers
                UNION ALL SELECT 1 FROM invoice_series)"
            )
            .scalar::<bool>()
            .await?,
            Some(true)
        );
        app.post("/admin/settings/accounts")
            .acting_as(&actor)
            .json(json!({"purpose":purpose,"account_id":account}))
            .await
            .assert_redirect_to("/admin/settings");
    }
    app.post(&url).acting_as(&actor).json(request).await.assert_redirect();
    assert_eq!(
        db::query!("SELECT count(*) FROM vat_allocations")
            .scalar::<i64>()
            .await?,
        Some(2)
    );
    app.get(VAT)
        .acting_as(&actor)
        .await
        .assert_inertia()
        .equals("data.ledger_output", "10.000");
    Ok(())
}

#[laravel::test]
async fn vat_draft_and_independent_posting_preserve_the_issued_distribution(app: Application) -> laravel::Result<()> {
    let VatSale {
        actor,
        tax,
        regular,
        extra,
        line,
        url,
    } = vat_sale(&app).await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    let policy = "/admin/settings/policies";
    let options = format!("{TAXES}/options");
    for (expected, mode, before, after) in [(0, "draft", "0", "5.000"), (1, "independent", "5.000", "10.000")] {
        app.post(policy)
            .acting_as(&actor)
            .json(json!({"key":"document_posting","value":mode,"reason":"VAT posting review"}))
            .await
            .assert_redirect_to(policy);
        let split = json!([{"account":extra,"share":"40"},{"account":regular,"share":"60"}]);
        app.post(&options)
            .acting_as(&actor)
            .json(distribution(tax, split))
            .await
            .assert_redirect();
        app.post(&url)
            .acting_as(&actor)
            .json(json!({"line_id":line,"kind":"invoice","quantity":1,"expected":expected}))
            .await
            .assert_redirect();
        let (journal, document) = db::query!(
            "SELECT j.id,s.source_id FROM journal_entries j JOIN journal_sources s ON s.journal_id=j.id
            WHERE j.status='draft' AND s.source_kind='document' AND s.posting_mode={mode}"
        )
        .select_as::<(u64, u64)>()
        .await?
        .pop()
        .unwrap();
        let post = format!("/accounting/entries/{journal}/post");
        app.post(&options)
            .acting_as(&actor)
            .json(distribution(tax, json!([])))
            .await
            .assert_redirect();
        if mode == "independent" {
            app.post(&post)
                .acting_as(&actor)
                .json(json!({"revision":1}))
                .await
                .assert_invalid(&["status"]);
        }
        app.get(VAT)
            .acting_as(&actor)
            .await
            .assert_inertia()
            .equals("data.output", after)
            .equals("data.ledger_output", before);
        app.assert_database_has("journal_entries", json!({"id":journal,"status":"draft"}))
            .await;
        let approver = if mode == "independent" { &reviewer } else { &actor };
        app.post(&post)
            .acting_as(approver)
            .json(json!({"revision":1}))
            .await
            .assert_redirect_to(format!("/accounting/entries/{journal}"));
        let rows = db::query!(
            "SELECT a.account_id,a.amount,l.credit-l.debit FROM vat_allocations a
            JOIN journal_entry_lines l ON l.account_id=a.account_id AND l.journal_entry_id={journal}
            WHERE a.document_id={document} AND a.tax_id={tax} ORDER BY a.account_id"
        )
        .select_as::<(u64, Decimal, Decimal)>()
        .await?;
        assert_eq!(
            rows,
            vec![
                (regular, Decimal::from(3), Decimal::from(3)),
                (extra, Decimal::from(2), Decimal::from(2))
            ]
        );
        app.get(VAT)
            .acting_as(&actor)
            .await
            .assert_inertia()
            .equals("data.ledger_output", after);
    }
    Ok(())
}

#[laravel::test]
async fn copied_purchase_lines_recheck_supplier_date_and_override_permission(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let buyer = User::factory().with_role("purchases").create().await?;
    let first = create!(Entity {
        name: "A",
        kind: "both"
    })
    .await?
    .id;
    let second = create!(Entity {
        name: "B",
        kind: "both"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Part",
        unit: "pc",
        unit_cost: Decimal::from(1)
    })
    .await?
    .id;
    let today = app::http::handlers::posting::today().await?;
    let yesterday = db::query!("SELECT ({today}::date-1)::text")
        .scalar::<String>()
        .await?
        .unwrap();
    for code in ["base", "mapped"] {
        let mut tax = definition(code, "purchase");
        if code == "mapped" {
            tax["starts"] = json!(today);
        }
        app.post(TAXES)
            .acting_as(&admin)
            .json(json!({"data":tax.to_string()}))
            .await
            .assert_redirect_to(TAXES);
    }
    let codes = db::query!("SELECT id FROM tax_codes ORDER BY id")
        .select_as::<u64>()
        .await?;
    let (base, mapped) = (codes[0], codes[1]);
    for action in [
        json!({"action":"enable","reason":"QA"}),
        json!({"action":"map","party":second,"id":base,"replacement":mapped,"reason":"QA"}),
    ] {
        app.post(format!("{TAXES}/options"))
            .acting_as(&admin)
            .json(action)
            .await
            .assert_redirect_to(TAXES);
    }
    let profile = json!({"sale":"Public","purchase":"Vendor","code":"QA","sales":[],"purchases":[base],"vendors":[],"pack_barcode":""});
    app.put(format!("/inventory/{item}"))
        .acting_as(&admin)
        .json(json!({"name":"Part","unit":"pc","unit_cost":"1","reorder_level":0,"profile":profile.to_string()}))
        .await
        .assert_redirect();
    let rows = |taxes: Value, reason: &str| {
        let line = json!({"item":item,"warehouse":1,"price":"5","qty":"1","tag":"","expenses":"0","spec":{"description":"Part","discount":"0","fixed":false,"taxes":taxes,"reason":reason}});
        json!([line, line])
    };
    let order = |party: u64, day: Value, key: &str, lines: Value| json!({"order_number":"AUTO","entity_id":party,"order_date":day,"data":json!({"revision":"","key":key,"rebate":"0","rows":lines}).to_string()});
    for mode in ["automatic", "manual", "flexible"] {
        app.post("/admin/settings/policies")
            .acting_as(&admin)
            .json(json!({"key":"purchase_tax_selection","value":mode,"reason":"QA"}))
            .await
            .assert_redirect();
        let key = format!("{mode}-supplier");
        let mut stale = rows(json!([mapped]), "QA");
        stale[1]["spec"]["taxes"] = json!([base]);
        if mode == "automatic" {
            app.post("/purchases")
                .acting_as(&admin)
                .json(order(first, json!(today), "first", rows(json!([base]), "")))
                .await
                .assert_redirect();
            app.post("/purchases")
                .acting_as(&admin)
                .json(order(second, json!(today), &key, stale))
                .await
                .assert_status(422);
        }
        if mode == "manual" {
            app.post("/purchases")
                .acting_as(&admin)
                .json(order(second, json!(today), &key, rows(json!([]), "QA")))
                .await
                .assert_status(422);
            app.post("/purchases")
                .acting_as(&buyer)
                .json(order(second, json!(today), &key, rows(json!([mapped]), "QA")))
                .await
                .assert_status(422);
        }
        app.post("/purchases")
            .acting_as(&admin)
            .json(order(second, json!(yesterday), &key, rows(json!([mapped]), "QA")))
            .await
            .assert_status(422);
        app.post("/purchases")
            .acting_as(&admin)
            .json(order(second, json!(today), &key, rows(json!([mapped]), "QA")))
            .await
            .assert_redirect();
        let count=db::query!("SELECT count(*) FROM purchase_order_items i JOIN purchase_orders o ON i.purchase_order_id=o.id WHERE o.request_key={key} AND (i.spec->'taxes'->>0)::bigint={mapped} AND i.spec->>'tax_selection'={mode} AND (i.spec->>'manual')::bool=({mode}='manual')").scalar::<u64>().await?;
        assert_eq!(count, Some(2));
    }
    app.assert_database_count("purchase_orders", 4).await;
    // Replacing one saved manual selection must leave a complete audit trail, even on reset.
    let (id, number) = db::query!("SELECT id,order_number FROM purchase_orders WHERE request_key='manual-supplier'")
        .select_as::<(u64, String)>()
        .await?
        .pop()
        .unwrap();
    let replacement = create!(InventoryItem {
        name: "New item",
        unit: "pc",
        unit_cost: Decimal::from(1)
    })
    .await?
    .id;
    let mut data = app::http::handlers::order_lines::editor("purchase", id).await?;
    data["key"] = json!("manual-edit");
    data["rows"][0]["item"] = json!(replacement);
    data["rows"][0]["spec"]["taxes"] = json!([]);
    data["rows"][0]["spec"]["reason"] = json!("");
    data["rows"][1]["spec"]["taxes"] = json!([base]);
    let edit =
        |data: &Value| json!({"order_number":number,"order_date":yesterday,"entity_id":first,"data":data.to_string()});
    let url = format!("/purchases/{id}");
    app.put(&url)
        .acting_as(&admin)
        .json(edit(&data))
        .await
        .assert_status(422);
    data["rows"][0]["spec"]["reason"] = json!("Reset item selection");
    app.put(&url)
        .acting_as(&admin)
        .json(edit(&data))
        .await
        .assert_redirect_to(&url);
    let event=db::query!("SELECT details FROM access_events WHERE action='tax.override' AND details::jsonb->>'reason'='Reset item selection'").scalar::<String>().await?.unwrap();
    let event: Value = serde_json::from_str(&event)?;
    assert_eq!(
        event["before_context"],
        json!({"item":item,"party":second,"date":today})
    );
    assert_eq!(
        event["context"],
        json!({"item":replacement,"party":first,"date":yesterday})
    );
    assert_eq!(event["from"], json!([mapped]));
    assert_eq!(event["taxes"], json!([]));

    Ok(())
}

#[laravel::test]
async fn supplier_bid_requires_a_reasoned_choice_for_existing_manual_taxes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let old = create!(Entity {
        name: "Old",
        kind: "supplier"
    })
    .await?
    .id;
    let new = create!(Entity {
        name: "New",
        kind: "supplier"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Part",
        unit: "pc",
        unit_cost: Decimal::from(1)
    })
    .await?
    .id;
    for code in ["standard", "alternate"] {
        app.post(TAXES)
            .acting_as(&admin)
            .json(json!({"data":definition(code,"purchase").to_string()}))
            .await
            .assert_redirect_to(TAXES);
    }
    let codes = db::query!("SELECT id FROM tax_codes ORDER BY id")
        .select_as::<u64>()
        .await?;
    let (default, manual) = (codes[0], codes[1]);
    app.post(format!("{TAXES}/options"))
        .acting_as(&admin)
        .json(json!({"action":"enable","reason":"QA"}))
        .await
        .assert_redirect();
    let profile = json!({"sale":"Public","purchase":"Vendor","code":"QA","sales":[],"purchases":[default],"vendors":[],"pack_barcode":""});
    app.put(format!("/inventory/{item}"))
        .acting_as(&admin)
        .json(json!({"name":"Part","unit":"pc","unit_cost":"1","reorder_level":0,"profile":profile.to_string()}))
        .await
        .assert_redirect();
    for (choice, expected) in [("keep", manual), ("reset", default)] {
        let row = json!({"item":item,"warehouse":1,"price":"5","qty":"1","tag":"","expenses":"0","spec":{"description":"Part","discount":"0","fixed":false,"taxes":[manual],"reason":"Original"}});
        let data = json!({"revision":"","key":choice,"rebate":"0","rows":[row]}).to_string();
        app.post("/purchases")
            .acting_as(&admin)
            .json(json!({"order_number":"AUTO","entity_id":old,"order_date":"2026-01-01","data":data}))
            .await
            .assert_redirect();
        let (order,line)=db::query!("SELECT o.id,l.id FROM purchase_orders o JOIN purchase_order_items l ON l.purchase_order_id=o.id WHERE request_key={choice}").select_as::<(u64,u64)>().await?.pop().unwrap();
        let url = format!("/purchases/{order}");
        app.post(format!("{url}/proposals"))
            .acting_as(&admin)
            .json(json!({"kind":"bid","reference":choice,"supplier":new,"prices":[{"line_id":line,"price":"4"}]}))
            .await
            .assert_redirect_to(&url);
        let bid = db::query!("SELECT id FROM order_proposals WHERE purchase_id={order}")
            .scalar::<u64>()
            .await?
            .unwrap();
        let status = || app.post(format!("{url}/status")).acting_as(&admin);
        status()
            .json(json!({"status":"ordered","proposal_id":bid}))
            .await
            .assert_status(422);
        status().json(json!({"status":"ordered","proposal_id":bid,"tax_choice":choice,"tax_reason":"Reviewed for new supplier"})).await.assert_redirect_to(&url);
        let actual=db::query!("SELECT o.entity_id,(l.spec->'taxes'->>0)::bigint,l.spec->>'reason' FROM purchase_orders o JOIN purchase_order_items l ON l.purchase_order_id=o.id WHERE l.id={line}").select_as::<(u64,u64,String)>().await?.pop().unwrap();
        assert_eq!(actual, (new, expected, "Reviewed for new supplier".into()));
    }
    Ok(())
}
