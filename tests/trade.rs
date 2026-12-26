use app::models::{
    Account, Employee, Entity, InventoryItem, JournalEntry, JournalEntryLine, PurchaseOrder, PurchaseOrderItem,
    SalesOrder, SalesOrderItem, User,
};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

fn decimal(value: &str) -> Decimal {
    value.parse().expect("valid decimal")
}

#[laravel::test]
async fn automatic_document_numbers_skip_manual_numbers(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let entity = create!(Entity {
        name: "Business",
        kind: "both"
    })
    .await?;
    let id = entity.id.to_string();
    for (path, prefix, table) in [
        ("/sales", "SO", "sales_orders"),
        ("/purchases", "PO", "purchase_orders"),
    ] {
        let manual = format!("{prefix}-0001");
        for (i, number) in [manual.as_str(), "AUTO", "AUTO"].into_iter().enumerate() {
            app.post(path)
                .acting_as(&admin)
                .form([
                    ("entity_id", id.as_str()),
                    ("order_date", "2026-12-01"),
                    ("order_number", number),
                ])
                .await
                .assert_valid(&["order_number"]);
            app.assert_database_has(table, json!({"order_number":format!("{prefix}-{:04}",i+1)}))
                .await;
        }
    }
    Ok(())
}

#[laravel::test]
async fn users_can_manage_sales_orders_and_fulfill_them(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("sales").create().await?;
    let customer = create!(Entity {
        name: "شركة النور",
        kind: "customer"
    })
    .await?;
    let supplier = create!(Entity {
        name: "مؤسسة الإمداد",
        kind: "supplier"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "ورق A4",
        unit: "رزمة",
        quantity: 10,
        unit_cost: decimal("12.50"),
    })
    .await?;

    let customer_id = customer.id.to_string();
    let supplier_id = supplier.id.to_string();
    let item_id = item.id.to_string();

    app.get("/sales")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Index")
        .equals("orders", json!([]));

    app.get("/sales/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Form")
        .equals("order", json!(null))
        .equals("suggested_number", "SO-0001")
        .has_count("customers", 1)
        .equals("customers.0.id", customer.id);

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", "99999"),
            ("order_number", ""),
            ("order_date", "2026-02-30"),
        ])
        .await
        .assert_redirect_back_with_errors(&["entity_id", "order_number", "order_date"])
        .assert_invalid_messages(&[
            ("entity_id", "القيمة المختارة لحقل العميل غير صالحة."),
            ("order_number", "حقل رقم الطلب مطلوب."),
            ("order_date", "يجب أن يكون حقل تاريخ الطلب تاريخاً صالحاً."),
        ]);

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["entity_id"])
        .assert_invalid_messages(&[("entity_id", "الجهة المختارة ليست عميلاً.")]);

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", "تسليم فوري"),
        ])
        .await
        .assert_redirect_contains("/sales/")
        .assert_session_has("status", "تم إنشاء أمر البيع بنجاح.");

    app.assert_database_has(
        "sales_orders",
        json!({
            "entity_id": customer.id,
            "order_number": "SO-0001",
            "status": "draft",
            "order_date": "2026-12-26",
            "notes": "تسليم فوري",
        }),
    )
    .await;

    let order = SalesOrder::first_where(SalesOrder::order_number.eq("SO-0001"))
        .await?
        .expect("sales order was created");

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["order_number"])
        .assert_invalid_messages(&[("order_number", "قيمة حقل رقم الطلب مستخدمة بالفعل.")]);

    app.get(format!("/sales/{}", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Show")
        .equals("order.id", order.id)
        .equals("order.status", "draft")
        .equals("order.entity.name", "شركة النور")
        .equals("total", "0")
        .has_count("items", 0)
        .equals("inventory.0.id", item.id);

    app.post(format!("/sales/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([
            ("inventory_item_id", "99999"),
            ("quantity", "0"),
            ("unit_price", "12.3456"),
        ])
        .await
        .assert_redirect_back_with_errors(&["inventory_item_id", "quantity", "unit_price"])
        .assert_invalid_messages(&[
            ("inventory_item_id", "القيمة المختارة لحقل الصنف غير صالحة."),
            ("quantity", "يجب ألا تقل قيمة حقل الكمية عن 1."),
            ("unit_price", "يجب أن يحتوي حقل سعر الوحدة على 0-3 منازل عشرية."),
        ]);

    app.post(format!("/sales/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "5"),
            ("unit_price", "20.00"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id))
        .assert_session_has("status", "تمت إضافة البند بنجاح.");

    app.post(format!("/sales/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "2"),
            ("unit_price", "22.00"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id));

    app.assert_database_has(
        "sales_order_items",
        json!({
            "sales_order_id": order.id,
            "inventory_item_id": item.id,
            "quantity": 5,
            "unit_price": "20.000",
        }),
    )
    .await;
    app.assert_database_has(
        "sales_order_items",
        json!({
            "sales_order_id": order.id,
            "inventory_item_id": item.id,
            "quantity": 2,
            "unit_price": "22.000",
        }),
    )
    .await;

    app.get(format!("/sales/{}", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Show")
        .equals("total", "144.000")
        .has_count("items", 2)
        .equals("items.0.quantity", 5)
        .equals("items.0.unit_price", "20.000")
        .missing("items.0.inventory_item.unit_cost")
        .missing("inventory.0.unit_cost")
        .equals("items.0.inventory_item.name", "ورق A4");

    app.get("/sales")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Index")
        .has_count("orders", 1)
        .equals("orders.0.id", order.id)
        .equals("orders.0.order_number", "SO-0001")
        .equals("orders.0.status", "draft")
        .equals("orders.0.can_delete", true)
        .equals("orders.0.items_count", 2)
        .equals("orders.0.total_quantity", 7)
        .equals("orders.0.total", "144.000")
        .equals("orders.0.entity.name", "شركة النور");

    app.get(format!("/sales/{}/edit", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Form")
        .equals("order.id", order.id)
        .equals("order.order_number", "SO-0001")
        .has_count("customers", 1);

    app.put(format!("/sales/{}", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}/edit", order.id))
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-27"),
            ("notes", "محدث"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id))
        .assert_session_has("status", "تم تحديث أمر البيع بنجاح.");

    app.assert_database_has(
        "sales_orders",
        json!({ "id": order.id, "order_date": "2026-12-27", "notes": "محدث" }),
    )
    .await;

    app.post(format!("/sales/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "تغيير الحالة هذا غير مسموح به لحالة الطلب الحالية.")]);

    app.post(format!("/sales/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([("status", "confirmed")])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id))
        .assert_session_has("status", "تم تأكيد أمر البيع بنجاح.");

    app.assert_database_has("sales_orders", json!({ "id": order.id, "status": "confirmed" }))
        .await;

    app.put(format!("/sales/{}", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-27"),
            ("notes", "محدث"),
        ])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا يمكن تعديل إلا أوامر البيع التي ما زالت مسودة.")]);

    let first_line = SalesOrderItem::query()
        .filter(SalesOrderItem::sales_order_id.eq(order.id))
        .order_by(SalesOrderItem::id.asc())
        .first()
        .await?
        .expect("line item exists");

    app.post(format!("/sales/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "1"),
            ("unit_price", "10.00"),
        ])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا يمكن تعديل البنود إلا عندما يكون الطلب مسودة.")]);

    app.delete(format!("/sales/{}/items/{}", order.id, first_line.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا يمكن تعديل البنود إلا عندما يكون الطلب مسودة.")]);

    app.post(format!("/sales/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_to(format!("/sales/{}", order.id))
        .assert_session_has("status", "تم تنفيذ أمر البيع بنجاح.");

    app.assert_database_has("sales_orders", json!({ "id": order.id, "status": "fulfilled" }))
        .await;
    app.assert_database_has("inventory_items", json!({ "id": item.id, "quantity": 3 }))
        .await;
    app.assert_database_has(
        "inventory_movements",
        json!({
            "inventory_item_id": item.id,
            "kind": "out",
            "quantity": 5,
            "source":"sale",
            "document_id":order.id,
            "actor_id":user.id,
            "note": "Sales order SO-0001",
        }),
    )
    .await;

    app.delete(format!("/sales/{}", order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", order.id))
        .await
        .assert_redirect_back_with_errors(&["order"])
        .assert_invalid_messages(&[("order", "لا يمكن حذف إلا أوامر البيع المسودة أو الملغاة.")]);

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0002"),
            ("order_date", "2026-12-28"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/sales/");

    let empty_order = SalesOrder::first_where(SalesOrder::order_number.eq("SO-0002"))
        .await?
        .expect("second sales order was created");

    app.post(format!("/sales/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", empty_order.id))
        .form([("status", "confirmed")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "أضف بنداً واحداً على الأقل قبل اعتماد هذا الطلب.")]);
    app.assert_database_has("sales_orders", json!({"id":empty_order.id,"status":"draft"}))
        .await;
    // Simulate a legacy order confirmed before the line-item check.
    let mut legacy = empty_order;
    laravel::model::update!(legacy { status: "confirmed" }).await?;
    let empty_order = legacy;

    app.post(format!("/sales/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", empty_order.id))
        .form([("status", "fulfilled")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "أضف بنداً واحداً على الأقل قبل تنفيذ هذا الطلب.")]);

    app.post(format!("/sales/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", empty_order.id))
        .form([("status", "cancelled")])
        .await
        .assert_redirect_to(format!("/sales/{}", empty_order.id))
        .assert_session_has("status", "تم إلغاء أمر البيع بنجاح.");

    app.assert_database_has("sales_orders", json!({ "id": empty_order.id, "status": "cancelled" }))
        .await;
    app.assert_database_has(
        "access_events",
        json!({"action":"sales.status","target":format!("sales:{}",empty_order.id),"actor":format!("#{}",user.id)}),
    )
    .await;

    app.get(format!("/sales/{}", empty_order.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("can_cancel", false)
        .equals("can_delete", true);
    app.delete(format!("/sales/{}", empty_order.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/sales")
        .assert_session_has("status", "تم حذف أمر البيع بنجاح.");

    app.assert_database_missing("sales_orders", json!({ "id": empty_order.id }))
        .await;

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0003"),
            ("order_date", "2026-12-29"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/sales/");

    let stock_order = SalesOrder::first_where(SalesOrder::order_number.eq("SO-0003"))
        .await?
        .expect("third sales order was created");

    app.post(format!("/sales/{}/items", stock_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", stock_order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "11"),
            ("unit_price", "15.00"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", stock_order.id));

    let stock_line = SalesOrderItem::query()
        .filter(SalesOrderItem::sales_order_id.eq(stock_order.id))
        .first()
        .await?
        .expect("line item exists");

    app.delete(format!("/sales/{}/items/{}", stock_order.id, stock_line.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", stock_order.id))
        .await
        .assert_redirect_to(format!("/sales/{}", stock_order.id))
        .assert_session_has("status", "تم حذف البند بنجاح.");

    app.assert_database_missing("sales_order_items", json!({ "id": stock_line.id }))
        .await;

    app.post(format!("/sales/{}/items", stock_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", stock_order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "11"),
            ("unit_price", "15.00"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", stock_order.id));

    app.post(format!("/sales/{}/status", stock_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", stock_order.id))
        .form([("status", "confirmed")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا توجد كمية كافية في المخزون لتنفيذ هذا الطلب.")]);

    app.assert_database_has("inventory_items", json!({ "id": item.id, "quantity": 3 }))
        .await;
    app.assert_database_has("sales_orders", json!({ "id": stock_order.id, "status": "draft" }))
        .await;

    app.post(format!("/sales/{}/status", stock_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", stock_order.id))
        .form([("status", "cancelled")])
        .await
        .assert_redirect_to(format!("/sales/{}", stock_order.id));

    app.delete(format!("/sales/{}", stock_order.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/sales");

    app.post("/sales")
        .acting_as(&user)
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0004"),
            ("order_date", "2026-12-30"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/sales/");

    let draft_order = SalesOrder::first_where(SalesOrder::order_number.eq("SO-0004"))
        .await?
        .expect("fourth sales order was created");

    app.post(format!("/sales/{}/items", draft_order.id))
        .acting_as(&user)
        .from(&format!("/sales/{}", draft_order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "1"),
            ("unit_price", "15.00"),
        ])
        .await
        .assert_redirect_to(format!("/sales/{}", draft_order.id));

    app.delete(format!("/sales/{}", draft_order.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/sales")
        .assert_session_has("status", "تم حذف أمر البيع بنجاح.");

    app.assert_database_missing("sales_orders", json!({ "id": draft_order.id }))
        .await;
    app.assert_database_missing("sales_order_items", json!({ "sales_order_id": draft_order.id }))
        .await;

    app.get("/sales")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Index")
        .has_count("orders", 1)
        .equals("orders.0.order_number", "SO-0001")
        .equals("orders.0.status", "fulfilled");

    Ok(())
}

#[laravel::test]
async fn users_can_manage_purchase_orders_and_receive_stock(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("purchases").create().await?;
    let supplier = create!(Entity {
        name: "مؤسسة الإمداد",
        kind: "supplier"
    })
    .await?;
    let customer = create!(Entity {
        name: "شركة النور",
        kind: "customer"
    })
    .await?;
    let item = create!(InventoryItem {
        name: "حبر ملون",
        unit: "علبة",
        quantity: 5,
        unit_cost: decimal("10.00"),
    })
    .await?;

    let supplier_id = supplier.id.to_string();
    let customer_id = customer.id.to_string();
    let item_id = item.id.to_string();

    app.get("/purchases")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Index")
        .equals("orders", json!([]));

    app.get("/purchases/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Form")
        .equals("order", json!(null))
        .equals("suggested_number", "PO-0001")
        .has_count("suppliers", 1)
        .equals("suppliers.0.id", supplier.id);

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", "99999"),
            ("order_number", ""),
            ("order_date", "2026-02-30"),
        ])
        .await
        .assert_redirect_back_with_errors(&["entity_id", "order_number", "order_date"])
        .assert_invalid_messages(&[
            ("entity_id", "القيمة المختارة لحقل المورد غير صالحة."),
            ("order_number", "حقل رقم الطلب مطلوب."),
            ("order_date", "يجب أن يكون حقل تاريخ الطلب تاريخاً صالحاً."),
        ]);

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["entity_id"])
        .assert_invalid_messages(&[("entity_id", "الجهة المختارة ليست مورداً.")]);

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", "توريد أول"),
        ])
        .await
        .assert_redirect_contains("/purchases/")
        .assert_session_has("status", "تم إنشاء أمر الشراء بنجاح.");

    app.assert_database_has(
        "purchase_orders",
        json!({
            "entity_id": supplier.id,
            "order_number": "PO-0001",
            "status": "draft",
            "order_date": "2026-12-26",
            "notes": "توريد أول",
        }),
    )
    .await;

    let order = PurchaseOrder::first_where(PurchaseOrder::order_number.eq("PO-0001"))
        .await?
        .expect("purchase order was created");

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["order_number"])
        .assert_invalid_messages(&[("order_number", "قيمة حقل رقم الطلب مستخدمة بالفعل.")]);

    app.get(format!("/purchases/{}", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Show")
        .equals("order.id", order.id)
        .equals("order.status", "draft")
        .equals("order.entity.name", "مؤسسة الإمداد")
        .equals("total", "0")
        .has_count("items", 0)
        .equals("inventory.0.id", item.id);

    app.post(format!("/purchases/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([
            ("inventory_item_id", "99999"),
            ("quantity", "0"),
            ("unit_cost", "12.3456"),
        ])
        .await
        .assert_redirect_back_with_errors(&["inventory_item_id", "quantity", "unit_cost"])
        .assert_invalid_messages(&[
            ("inventory_item_id", "القيمة المختارة لحقل الصنف غير صالحة."),
            ("quantity", "يجب ألا تقل قيمة حقل الكمية عن 1."),
            ("unit_cost", "يجب أن يحتوي حقل تكلفة الوحدة على 0-3 منازل عشرية."),
        ]);

    app.post(format!("/purchases/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "20"),
            ("unit_cost", "15.50"),
        ])
        .await
        .assert_redirect_to(format!("/purchases/{}", order.id))
        .assert_session_has("status", "تمت إضافة البند بنجاح.");

    app.assert_database_has(
        "purchase_order_items",
        json!({
            "purchase_order_id": order.id,
            "inventory_item_id": item.id,
            "quantity": 20,
            "unit_cost": "15.500",
        }),
    )
    .await;

    app.get(format!("/purchases/{}", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Show")
        .equals("total", "310.000")
        .has_count("items", 1)
        .equals("items.0.quantity", 20)
        .equals("items.0.unit_cost", "15.500")
        .equals("items.0.inventory_item.name", "حبر ملون");

    app.get(format!("/purchases/{}/edit", order.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Form")
        .equals("order.id", order.id)
        .equals("order.order_number", "PO-0001")
        .has_count("suppliers", 1);

    app.put(format!("/purchases/{}", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}/edit", order.id))
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-27"),
            ("notes", "محدث"),
        ])
        .await
        .assert_redirect_to(format!("/purchases/{}", order.id))
        .assert_session_has("status", "تم تحديث أمر الشراء بنجاح.");

    app.assert_database_has(
        "purchase_orders",
        json!({ "id": order.id, "order_date": "2026-12-27", "notes": "محدث" }),
    )
    .await;

    app.post(format!("/purchases/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([("status", "received")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "تغيير الحالة هذا غير مسموح به لحالة الطلب الحالية.")]);

    app.post(format!("/purchases/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([("status", "ordered")])
        .await
        .assert_redirect_to(format!("/purchases/{}", order.id))
        .assert_session_has("status", "تم اعتماد أمر الشراء بنجاح.");

    app.assert_database_has("purchase_orders", json!({ "id": order.id, "status": "ordered" }))
        .await;

    app.put(format!("/purchases/{}", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-27"),
            ("notes", "محدث"),
        ])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا يمكن تعديل إلا أوامر الشراء التي ما زالت مسودة.")]);

    app.post(format!("/purchases/{}/items", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "1"),
            ("unit_cost", "10.00"),
        ])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "لا يمكن تعديل البنود إلا عندما يكون الطلب مسودة.")]);

    app.post(format!("/purchases/{}/status", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .form([("status", "received")])
        .await
        .assert_redirect_to(format!("/purchases/{}", order.id))
        .assert_session_has("status", "تم استلام أمر الشراء بنجاح.");

    app.assert_database_has("purchase_orders", json!({ "id": order.id, "status": "received" }))
        .await;
    app.assert_database_has(
        "inventory_items",
        json!({ "id": item.id, "quantity": 25,"unit_cost":"14.400" }),
    )
    .await;
    app.assert_database_has(
        "inventory_movements",
        json!({
            "inventory_item_id": item.id,
            "kind": "in",
            "quantity": 20,
            "note": "Purchase order PO-0001",
        }),
    )
    .await;

    app.delete(format!("/purchases/{}", order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", order.id))
        .await
        .assert_redirect_back_with_errors(&["order"])
        .assert_invalid_messages(&[("order", "لا يمكن حذف إلا أوامر الشراء المسودة أو الملغاة.")]);

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0002"),
            ("order_date", "2026-12-28"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/purchases/");

    let empty_order = PurchaseOrder::first_where(PurchaseOrder::order_number.eq("PO-0002"))
        .await?
        .expect("second purchase order was created");

    app.post(format!("/purchases/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", empty_order.id))
        .form([("status", "ordered")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "أضف بنداً واحداً على الأقل قبل اعتماد هذا الطلب.")]);
    app.assert_database_has("purchase_orders", json!({"id":empty_order.id,"status":"draft"}))
        .await;
    let mut legacy = empty_order;
    laravel::model::update!(legacy { status: "ordered" }).await?;
    let empty_order = legacy;

    app.post(format!("/purchases/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", empty_order.id))
        .form([("status", "received")])
        .await
        .assert_redirect_back_with_errors(&["status"])
        .assert_invalid_messages(&[("status", "أضف بنداً واحداً على الأقل قبل استلام هذا الطلب.")]);

    app.post(format!("/purchases/{}/status", empty_order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", empty_order.id))
        .form([("status", "cancelled")])
        .await
        .assert_redirect_to(format!("/purchases/{}", empty_order.id))
        .assert_session_has("status", "تم إلغاء أمر الشراء بنجاح.");

    app.assert_database_has(
        "purchase_orders",
        json!({ "id": empty_order.id, "status": "cancelled" }),
    )
    .await;

    app.delete(format!("/purchases/{}", empty_order.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/purchases")
        .assert_session_has("status", "تم حذف أمر الشراء بنجاح.");

    app.assert_database_missing("purchase_orders", json!({ "id": empty_order.id }))
        .await;

    app.post("/purchases")
        .acting_as(&user)
        .from("/purchases/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0003"),
            ("order_date", "2026-12-29"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/purchases/");

    let draft_order = PurchaseOrder::first_where(PurchaseOrder::order_number.eq("PO-0003"))
        .await?
        .expect("third purchase order was created");

    app.post(format!("/purchases/{}/items", draft_order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", draft_order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "2"),
            ("unit_cost", "5.00"),
        ])
        .await
        .assert_redirect_to(format!("/purchases/{}", draft_order.id));

    let draft_line = PurchaseOrderItem::query()
        .filter(PurchaseOrderItem::purchase_order_id.eq(draft_order.id))
        .first()
        .await?
        .expect("line item exists");

    app.delete(format!("/purchases/{}/items/{}", draft_order.id, draft_line.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", draft_order.id))
        .await
        .assert_redirect_to(format!("/purchases/{}", draft_order.id))
        .assert_session_has("status", "تم حذف البند بنجاح.");

    app.assert_database_missing("purchase_order_items", json!({ "id": draft_line.id }))
        .await;

    app.post(format!("/purchases/{}/items", draft_order.id))
        .acting_as(&user)
        .from(&format!("/purchases/{}", draft_order.id))
        .form([
            ("inventory_item_id", item_id.as_str()),
            ("quantity", "3"),
            ("unit_cost", "7.00"),
        ])
        .await
        .assert_redirect_to(format!("/purchases/{}", draft_order.id));

    app.delete(format!("/purchases/{}", draft_order.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/purchases")
        .assert_session_has("status", "تم حذف أمر الشراء بنجاح.");

    app.assert_database_missing("purchase_orders", json!({ "id": draft_order.id }))
        .await;
    app.assert_database_missing("purchase_order_items", json!({ "purchase_order_id": draft_order.id }))
        .await;

    app.get("/purchases")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Index")
        .has_count("orders", 1)
        .equals("orders.0.id", order.id)
        .equals("orders.0.order_number", "PO-0001")
        .equals("orders.0.status", "received")
        .equals("orders.0.items_count", 1)
        .equals("orders.0.total_quantity", 20)
        .equals("orders.0.total", "310.000")
        .equals("orders.0.entity.name", "مؤسسة الإمداد");

    Ok(())
}

#[laravel::test]
async fn report_grants_separate_payroll_and_inventory_costs(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (code, grant) in [
        ("basic", "reports.view"),
        ("costs", "reports.costs"),
        ("payroll", "reports.payroll"),
    ] {
        app.post("/admin/roles")
            .acting_as(&admin)
            .form([("code", code), ("name", code), ("permissions[0]", grant)])
            .await
            .assert_redirect_to("/admin");
        let reader = User::factory().with_role(code).create().await?;
        let page = app
            .get("/reports")
            .acting_as(&reader)
            .await
            .assert_ok()
            .assert_inertia();
        if code == "costs" {
            page.has_count("inventory_valuation", 0)
                .missing("totals.payroll")
                .missing("payroll_by_department");
        } else if code == "payroll" {
            page.has_count("payroll_by_department", 0)
                .missing("inventory_valuation")
                .missing("totals.inventory_value")
                .missing("low_stock");
        } else {
            page.missing("totals.inventory_value")
                .missing("inventory_valuation")
                .missing("low_stock")
                .missing("totals.payroll")
                .missing("payroll_by_department");
        }
    }
    Ok(())
}

#[laravel::test]
async fn reports_keep_identically_named_entities_separate(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    let date = laravel::time::civil::Date::new(2026, 12, 10).expect("valid date");
    let mut ids = Vec::new();
    for n in 1..=2 {
        let entity = create!(Entity {
            name: "Same name",
            kind: "both"
        })
        .await?;
        ids.push(entity.id);
        let sale = format!("SO-{n}");
        let purchase = format!("PO-{n}");
        create!(SalesOrder {
            entity_id: entity.id,
            order_number: sale,
            status: "draft",
            order_date: date
        })
        .await?;
        create!(PurchaseOrder {
            entity_id: entity.id,
            order_number: purchase,
            status: "draft",
            order_date: date
        })
        .await?;
    }
    app.get("/reports")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("sales_by_customer", 2)
        .has_count("purchases_by_supplier", 2)
        .equals("sales_by_customer.0.entity_id", ids[0])
        .equals("sales_by_customer.1.entity_id", ids[1])
        .equals("purchases_by_supplier.0.entity_id", ids[0])
        .equals("purchases_by_supplier.1.entity_id", ids[1]);
    Ok(())
}

#[laravel::test]
async fn reports_aggregate_business_data(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    let customer = create!(Entity {
        name: "شركة النور",
        kind: "customer"
    })
    .await?;
    let customer_two = create!(Entity {
        name: "متجر الواحة",
        kind: "customer"
    })
    .await?;
    let supplier = create!(Entity {
        name: "مؤسسة الإمداد",
        kind: "supplier"
    })
    .await?;

    let paper = create!(InventoryItem {
        name: "ورق A4",
        unit: "رزمة",
        quantity: 10,
        unit_cost: decimal("12.50"),
        reorder_level: 5,
    })
    .await?;
    let ink = create!(InventoryItem {
        name: "حبر ملون",
        unit: "علبة",
        quantity: 2,
        unit_cost: decimal("30.00"),
        reorder_level: 5,
    })
    .await?;
    let stapler = create!(InventoryItem {
        name: "دباسة",
        unit: "قطعة",
        quantity: 0,
        unit_cost: decimal("15.00"),
        reorder_level: 3,
    })
    .await?;

    let so1 = create!(SalesOrder {
        entity_id: customer.id,
        order_number: "SO-0001",
        status: "fulfilled",
        order_date: laravel::time::civil::Date::new(2026, 12, 10).expect("valid date"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so1.id,
        inventory_item_id: paper.id,
        quantity: 2,
        unit_price: decimal("25.00"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so1.id,
        inventory_item_id: ink.id,
        quantity: 1,
        unit_price: decimal("40.00"),
    })
    .await?;

    let so2 = create!(SalesOrder {
        entity_id: customer.id,
        order_number: "SO-0002",
        status: "confirmed",
        order_date: laravel::time::civil::Date::new(2026, 12, 12).expect("valid date"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so2.id,
        inventory_item_id: paper.id,
        quantity: 1,
        unit_price: decimal("30.00"),
    })
    .await?;

    let so3 = create!(SalesOrder {
        entity_id: customer_two.id,
        order_number: "SO-0003",
        status: "fulfilled",
        order_date: laravel::time::civil::Date::new(2026, 12, 15).expect("valid date"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so3.id,
        inventory_item_id: paper.id,
        quantity: 4,
        unit_price: decimal("20.00"),
    })
    .await?;

    create!(SalesOrder {
        entity_id: customer_two.id,
        order_number: "SO-0004",
        status: "draft",
        order_date: laravel::time::civil::Date::new(2026, 12, 16).expect("valid date"),
    })
    .await?;

    let so5 = create!(SalesOrder {
        entity_id: customer.id,
        order_number: "SO-0005",
        status: "cancelled",
        order_date: laravel::time::civil::Date::new(2026, 12, 17).expect("valid date"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so5.id,
        inventory_item_id: paper.id,
        quantity: 10,
        unit_price: decimal("50.00"),
    })
    .await?;

    let so6 = create!(SalesOrder {
        entity_id: customer.id,
        order_number: "SO-0006",
        status: "fulfilled",
        order_date: laravel::time::civil::Date::new(2026, 12, 18).expect("valid date"),
    })
    .await?;
    create!(SalesOrderItem {
        sales_order_id: so6.id,
        inventory_item_id: ink.id,
        quantity: 3,
        unit_price: decimal("10.00"),
    })
    .await?;

    let po1 = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PO-0001",
        status: "received",
        order_date: laravel::time::civil::Date::new(2026, 12, 11).expect("valid date"),
    })
    .await?;
    create!(PurchaseOrderItem {
        purchase_order_id: po1.id,
        inventory_item_id: paper.id,
        quantity: 10,
        unit_cost: decimal("10.00"),
    })
    .await?;
    create!(PurchaseOrderItem {
        purchase_order_id: po1.id,
        inventory_item_id: stapler.id,
        quantity: 5,
        unit_cost: decimal("12.00"),
    })
    .await?;

    let po2 = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PO-0002",
        status: "ordered",
        order_date: laravel::time::civil::Date::new(2026, 12, 13).expect("valid date"),
    })
    .await?;
    create!(PurchaseOrderItem {
        purchase_order_id: po2.id,
        inventory_item_id: ink.id,
        quantity: 2,
        unit_cost: decimal("20.00"),
    })
    .await?;

    create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PO-0003",
        status: "draft",
        order_date: laravel::time::civil::Date::new(2026, 12, 14).expect("valid date"),
    })
    .await?;

    let po4 = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PO-0004",
        status: "cancelled",
        order_date: laravel::time::civil::Date::new(2026, 12, 19).expect("valid date"),
    })
    .await?;
    create!(PurchaseOrderItem {
        purchase_order_id: po4.id,
        inventory_item_id: paper.id,
        quantity: 1,
        unit_cost: decimal("5.00"),
    })
    .await?;

    let po5 = create!(PurchaseOrder {
        entity_id: supplier.id,
        order_number: "PO-0005",
        status: "received",
        order_date: laravel::time::civil::Date::new(2026, 12, 20).expect("valid date"),
    })
    .await?;
    create!(PurchaseOrderItem {
        purchase_order_id: po5.id,
        inventory_item_id: ink.id,
        quantity: 1,
        unit_cost: decimal("15.00"),
    })
    .await?;

    let cash = create!(Account {
        code: "1000",
        name: "الصندوق",
        kind: "asset"
    })
    .await?;
    let revenue = create!(Account {
        code: "4000",
        name: "إيرادات المبيعات",
        kind: "revenue",
    })
    .await?;
    let journal = create!(JournalEntry {
        description: "Sale",
        status: "posted",
        entry_date: "2026-12-01".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    for (account_id, debit, credit) in [(cash.id, "250", "0"), (revenue.id, "0", "250")] {
        create!(JournalEntryLine {
            journal_entry_id: journal.id,
            account_id,
            debit: decimal(debit),
            credit: decimal(credit)
        })
        .await?;
    }

    create!(Employee {
        name: "سارة",
        job_title: "محاسبة",
        department: "المالية",
        salary: decimal("8500.00"),
        hire_date: laravel::time::civil::Date::new(2026, 1, 10).expect("valid date"),
    })
    .await?;
    create!(Employee {
        name: "خالد",
        job_title: "محاسب",
        department: "المالية",
        salary: decimal("7500.00"),
        hire_date: laravel::time::civil::Date::new(2026, 2, 10).expect("valid date"),
    })
    .await?;
    create!(Employee {
        name: "ليان",
        job_title: "منسقة",
        department: "العمليات",
        salary: decimal("6000.00"),
        hire_date: laravel::time::civil::Date::new(2026, 3, 10).expect("valid date"),
    })
    .await?;

    app.get("/reports")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Reports/Index")
        .equals("totals.sales_revenue", "200.000")
        .equals("totals.fulfilled_sales", 3)
        .equals("totals.open_sales", "30.000")
        .equals("totals.open_sales_orders", 2)
        .equals("totals.purchases_total", "175.000")
        .equals("totals.received_purchases", 2)
        .equals("totals.open_purchases", "40.000")
        .equals("totals.open_purchase_orders", 2)
        .equals("totals.inventory_value", "185.000")
        .equals("totals.inventory_items", 3)
        .equals("totals.inventory_quantity", 12)
        .equals("totals.low_stock", 1)
        .equals("totals.out_of_stock", 1)
        .equals("totals.accounts", 2)
        .equals("totals.entries", 1)
        .equals("totals.total_debit", "250.000")
        .equals("totals.total_credit", "250.000")
        .equals("totals.net_balance", "0.000")
        .equals("totals.employees", 3)
        .equals("totals.payroll", "22000.000")
        .equals("totals.departments", 2)
        .has_count("sales_by_status", 4)
        .equals("sales_by_status.0.status", "draft")
        .equals("sales_by_status.0.orders", 1)
        .equals("sales_by_status.0.total", "0")
        .equals("sales_by_status.1.status", "confirmed")
        .equals("sales_by_status.1.orders", 1)
        .equals("sales_by_status.1.total", "30.000")
        .equals("sales_by_status.2.status", "fulfilled")
        .equals("sales_by_status.2.orders", 3)
        .equals("sales_by_status.2.total", "200.000")
        .equals("sales_by_status.3.status", "cancelled")
        .equals("sales_by_status.3.orders", 1)
        .equals("sales_by_status.3.total", "500.000")
        .has_count("sales_by_customer", 2)
        .equals("sales_by_customer.0.entity_name", "شركة النور")
        .equals("sales_by_customer.0.orders", 3)
        .equals("sales_by_customer.0.total", "150.000")
        .equals("sales_by_customer.1.entity_name", "متجر الواحة")
        .equals("sales_by_customer.1.orders", 2)
        .equals("sales_by_customer.1.total", "80.000")
        .has_count("purchases_by_status", 4)
        .equals("purchases_by_status.0.status", "draft")
        .equals("purchases_by_status.0.orders", 1)
        .equals("purchases_by_status.1.total", "40.000")
        .equals("purchases_by_status.2.status", "received")
        .equals("purchases_by_status.2.orders", 2)
        .equals("purchases_by_status.2.total", "175.000")
        .equals("purchases_by_status.3.status", "cancelled")
        .equals("purchases_by_status.3.total", "5.000")
        .has_count("purchases_by_supplier", 1)
        .equals("purchases_by_supplier.0.entity_name", "مؤسسة الإمداد")
        .equals("purchases_by_supplier.0.orders", 4)
        .equals("purchases_by_supplier.0.total", "215.000")
        .has_count("low_stock", 2)
        .equals("low_stock.0.id", stapler.id)
        .equals("low_stock.0.stock_status", "out")
        .equals("low_stock.0.value", "0.000")
        .equals("low_stock.1.id", ink.id)
        .equals("low_stock.1.stock_status", "low")
        .equals("low_stock.1.value", "60.000")
        .has_count("inventory_valuation", 3)
        .equals("inventory_valuation.0.id", paper.id)
        .equals("inventory_valuation.0.value", "125.000")
        .equals("inventory_valuation.0.stock_status", "in")
        .equals("inventory_valuation.1.id", ink.id)
        .equals("inventory_valuation.2.id", stapler.id)
        .has_count("account_balances", 2)
        .equals("account_balances.0.code", "1000")
        .equals("account_balances.0.balance", "250.000")
        .equals("account_balances.1.code", "4000")
        .equals("account_balances.1.balance", "-250.000")
        .has_count("payroll_by_department", 2)
        .equals("payroll_by_department.0.department", "المالية")
        .equals("payroll_by_department.0.employees", 2)
        .equals("payroll_by_department.0.total_salary", "16000.000")
        .equals("payroll_by_department.1.department", "العمليات")
        .equals("payroll_by_department.1.employees", 1)
        .equals("payroll_by_department.1.total_salary", "6000.000");

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals(
            "stats",
            json!({
                "pos_shifts": 0,
                "opportunities": 0,
                "fixed_assets": 0,
                "projects": 0,
                "production_orders": 0,
                "exchange_rates": 0,
                "entities": 3,
                "inventory_items": 3,
                "accounts": 2,
                "employees": 3,
                "sales_orders": 6,
                "purchase_orders": 5,
                "entries": 1,
            }),
        );

    Ok(())
}

#[laravel::test]
async fn trade_pages_and_flash_messages_follow_the_selected_locale(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;
    let customer = create!(Entity {
        name: "Acme Trading",
        kind: "customer"
    })
    .await?;
    let supplier = create!(Entity {
        name: "Global Supplies",
        kind: "supplier"
    })
    .await?;
    create!(InventoryItem {
        name: "A4 Paper",
        unit: "Pack",
        quantity: 10,
        unit_cost: decimal("5.00"),
    })
    .await?;

    let customer_id = customer.id.to_string();
    let supplier_id = supplier.id.to_string();

    app.get("/sales")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Sales/Index")
        .equals("locale", "en");

    app.post("/sales")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .from("/sales/create")
        .form([
            ("entity_id", customer_id.as_str()),
            ("order_number", "SO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/sales/")
        .assert_session_has("status", "Sales order created successfully.");

    app.get("/purchases")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Purchases/Index")
        .equals("locale", "en");

    app.post("/purchases")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .from("/purchases/create")
        .form([
            ("entity_id", supplier_id.as_str()),
            ("order_number", "PO-0001"),
            ("order_date", "2026-12-26"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_contains("/purchases/")
        .assert_session_has("status", "Purchase order created successfully.");

    app.get("/reports")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Reports/Index")
        .equals("locale", "en");

    app.get("/reports")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Reports/Index")
        .equals("locale", "ar");

    Ok(())
}

#[laravel::test]
async fn sales_policy_checks_both_editors_and_combined_discount(app: Application) -> laravel::Result<()> {
    use laravel::db;
    let admin = User::factory().with_role("admin").create().await?;
    let reviewer = User::factory().with_role("admin").create().await?;
    let seller = User::factory().with_role("sales").create().await?;
    let customer = create!(Entity {
        name: "Buyer",
        kind: "customer"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "Part",
        unit: "pc",
        quantity: 20,
        unit_cost: decimal("3")
    })
    .await?
    .id;
    db::query!("INSERT INTO sale_prices VALUES('Retail',{item},100)")
        .insert()
        .await?;
    let path = "/admin/sales-policy";
    let policy = json!({"customer":customer,"list_name":"Retail","discount_limit":"10","quote":"yes","reason":"Contract","action":"save"});
    app.post(path)
        .acting_as(&seller)
        .json(policy.clone())
        .await
        .assert_forbidden();
    app.post(path)
        .acting_as(&admin)
        .json(policy)
        .await
        .assert_redirect_to("/work");
    app.get("/work").acting_as(&admin).await.assert_ok();
    let draft = |key: &str, price: &str, rebate: &str| json!({"order_number":key,"entity_id":customer,"order_date":"2026-12-26","data":json!({"revision":"","key":key,"rebate":rebate,"rows":[{"item":item,"warehouse":1,"price":price,"qty":"1","tag":"","expenses":"0","spec":{"description":"Part","discount":"6","fixed":false,"taxes":[],"reason":""}}]}).to_string()});
    app.post("/sales")
        .acting_as(&admin)
        .json(draft("BAD", "99", "4"))
        .await
        .assert_invalid(&["data"]);
    app.post("/sales")
        .acting_as(&admin)
        .json(json!({"order_number":"OLD","entity_id":customer,"order_date":"2026-12-26"}))
        .await
        .assert_redirect();
    let old = db::query!("SELECT id FROM sales_orders WHERE order_number='OLD'")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post(format!("/sales/{old}/items"))
        .acting_as(&admin)
        .json(json!({"inventory_item_id":item,"unit_price":"99","quantity":1}))
        .await
        .assert_invalid(&["unit_price"]);
    for (key, rebate) in [("EXACT", "4"), ("OVER", "4.001")] {
        app.post("/sales")
            .acting_as(&admin)
            .json(draft(key, "100", rebate))
            .await
            .assert_redirect();
        let id = db::query!("SELECT id FROM sales_orders WHERE order_number={key}")
            .scalar::<u64>()
            .await?
            .unwrap();
        let status = format!("/sales/{id}/status");
        app.post(&status)
            .acting_as(&reviewer)
            .json(json!({"status":"confirmed"}))
            .await
            .assert_invalid(&["status"]);
        app.post(format!("/sales/{id}/proposals"))
            .acting_as(&admin)
            .json(json!({"kind":"quote","reference":key}))
            .await
            .assert_redirect();
        let quote = db::query!("SELECT id FROM order_proposals WHERE sale_id={id}")
            .scalar::<u64>()
            .await?
            .unwrap();
        let confirm = json!({"status":"confirmed","proposal_id":quote});
        if key == "OVER" {
            app.post(&status)
                .acting_as(&admin)
                .json(confirm.clone())
                .await
                .assert_invalid(&["status"]);
        }
        app.post(&status)
            .acting_as(if key == "OVER" { &reviewer } else { &admin })
            .json(confirm)
            .await
            .assert_redirect();
        app.assert_database_has("sales_orders", json!({"id":id,"status":"confirmed"}))
            .await;
    }
    app.post(path)
        .acting_as(&admin)
        .json(json!({"customer":customer,"action":"remove","reason":"End"}))
        .await
        .assert_redirect();
    assert_eq!(
        db::query!("SELECT count(*) FROM sales_orders WHERE pricing_snapshot->'quote'->>'quote_required'='true'")
            .scalar::<i64>()
            .await?,
        Some(2)
    );
    app.post(format!("/sales/{old}/items"))
        .acting_as(&admin)
        .json(json!({"inventory_item_id":item,"unit_price":"99","quantity":1}))
        .await
        .assert_redirect();
    Ok(())
}

#[laravel::test]
async fn sales_policy_priority_and_revalidation(app: Application) -> laravel::Result<()> {
    use laravel::db;
    let admin = User::factory().with_role("admin").create().await?;
    let customer = create!(Entity {
        name: "A",
        kind: "customer"
    })
    .await?
    .id;
    let item = create!(InventoryItem {
        name: "B",
        unit: "pc",
        quantity: 10,
        unit_cost: decimal("3")
    })
    .await?
    .id;
    db::query!("INSERT INTO sale_prices VALUES('General',{item},10),('Product',{item},11),('Contract',{item},12)")
        .insert()
        .await?;
    let path = "/admin/sales-policy";
    for (party, product, list, quote) in [
        (None, None, Some("General"), Some("yes")),
        (None, Some(item), Some("Product"), None),
        (Some(customer), None, Some("Contract"), Some("no")),
        (Some(customer), Some(item), None, None),
    ] {
        app.post(path)
            .acting_as(&admin)
            .json(json!({"action":"save","reason":"QA","customer":party,"item":product,"list_name":list,"quote":quote}))
            .await
            .assert_redirect_to("/work");
    }
    app.post("/sales")
        .acting_as(&admin)
        .json(json!({"order_number":"QA","entity_id":customer,"order_date":"2026-12-26"}))
        .await
        .assert_redirect();
    let id = db::query!("SELECT id FROM sales_orders WHERE order_number='QA'")
        .scalar::<u64>()
        .await?
        .unwrap();
    let page = format!("/sales/{id}");
    app.post(format!("{page}/items"))
        .acting_as(&admin)
        .json(json!({"inventory_item_id":item,"unit_price":"9","quantity":1}))
        .await
        .assert_redirect_to(&page);
    app.post(path)
        .acting_as(&admin)
        .json(json!({"action":"remove","reason":"QA","customer":customer,"item":item}))
        .await
        .assert_redirect_to("/work");
    let status = format!("{page}/status");
    app.post(&status)
        .acting_as(&admin)
        .json(json!({"status":"confirmed"}))
        .await
        .assert_invalid(&["status"]);
    db::query!("UPDATE sales_order_items SET unit_price=12 WHERE sales_order_id={id}")
        .update()
        .await?;
    app.post(&status)
        .acting_as(&admin)
        .json(json!({"status":"confirmed"}))
        .await
        .assert_redirect_to(&page);
    app.assert_database_has("sales_orders", json!({"id":id,"status":"confirmed"}))
        .await;
    Ok(())
}
