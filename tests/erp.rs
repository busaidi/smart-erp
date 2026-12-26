use app::models::{Account, Employee, Entity, InventoryItem, User};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

fn decimal(value: &str) -> Decimal {
    value.parse().expect("valid decimal")
}

#[laravel::test]
async fn guests_are_redirected_from_the_erp_apps(app: Application) {
    for path in [
        "/entities",
        "/inventory",
        "/accounting",
        "/employees",
        "/sales",
        "/purchases",
        "/reports",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }

    app.post("/entities")
        .form([("name", "متجر الواحة"), ("kind", "customer")])
        .await
        .assert_redirect_to("/login");

    app.post("/inventory")
        .form([
            ("name", "صنف"),
            ("unit", "قطعة"),
            ("quantity", "1"),
            ("unit_cost", "1.00"),
            ("reorder_level", "0"),
        ])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn dashboard_shows_the_app_launcher_with_live_counts(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("admin").create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("user.id", user.id)
        .equals(
            "stats",
            json!({
                "pos_shifts": 0,
                "opportunities": 0,
                "fixed_assets": 0,
                "projects": 0,
                "production_orders": 0,
                "exchange_rates": 0,
                "entities": 0,
                "inventory_items": 0,
                "accounts": 0,
                "employees": 0,
                "sales_orders": 0,
                "purchase_orders": 0,
                "entries": 0,
            }),
        );

    create!(Entity {
        name: "شركة النور",
        kind: "customer"
    })
    .await?;
    create!(InventoryItem {
        name: "ورق A4",
        unit: "رزمة",
        unit_cost: decimal("12.50"),
    })
    .await?;
    create!(Account {
        code: "1000",
        name: "الصندوق",
        kind: "asset",
    })
    .await?;
    create!(Employee {
        name: "سارة العتيبي",
        job_title: "محاسبة",
        department: "المالية",
        salary: decimal("8500.00"),
        hire_date: laravel::time::civil::Date::new(2026, 1, 15).expect("valid date"),
    })
    .await?;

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
                "entities": 1,
                "inventory_items": 1,
                "accounts": 1,
                "employees": 1,
                "sales_orders": 0,
                "purchase_orders": 0,
                "entries": 0,
            }),
        );

    Ok(())
}

#[laravel::test]
async fn users_can_manage_entities(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("sales").create().await?;

    app.get("/entities")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Entities/Index")
        .equals("entities", json!([]))
        .equals("locale", "ar");

    app.get("/entities/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Entities/Form")
        .equals("entity", json!(null));

    app.post("/entities")
        .acting_as(&user)
        .from("/entities/create")
        .form([
            ("name", "شركة النور للتجارة"),
            ("kind", "customer"),
            ("phone", "+966500000000"),
            ("email", "info@alnoor.example"),
            ("address", "الرياض"),
            ("notes", "عميل رئيسي"),
        ])
        .await
        .assert_redirect_to("/entities")
        .assert_session_has("status", "تمت إضافة الجهة بنجاح.");

    app.assert_database_has(
        "entities",
        json!({
            "name": "شركة النور للتجارة",
            "kind": "customer",
            "phone": "+966500000000",
            "email": "info@alnoor.example",
            "address": "الرياض",
            "notes": "عميل رئيسي",
        }),
    )
    .await;

    let entity = Entity::first_where(Entity::name.eq("شركة النور للتجارة"))
        .await?
        .expect("entity was created");

    app.get("/entities")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Entities/Index")
        .equals("entities.0.id", entity.id)
        .equals("entities.0.name", "شركة النور للتجارة")
        .equals("entities.0.kind", "customer");

    app.get(format!("/entities/{}/edit", entity.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Entities/Form")
        .equals("entity.id", entity.id)
        .equals("entity.name", "شركة النور للتجارة");

    app.put(format!("/entities/{}", entity.id))
        .acting_as(&user)
        .from(&format!("/entities/{}/edit", entity.id))
        .form([
            ("name", "شركة النور القابضة"),
            ("kind", "both"),
            ("phone", ""),
            ("email", ""),
            ("address", "جدة"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_to("/entities")
        .assert_session_has("status", "تم تحديث بيانات الجهة بنجاح.");

    app.assert_database_has(
        "entities",
        json!({
            "id": entity.id,
            "name": "شركة النور القابضة",
            "kind": "both",
            "phone": null,
            "email": null,
            "address": "جدة",
            "notes": null,
        }),
    )
    .await;

    app.delete(format!("/entities/{}", entity.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/entities")
        .assert_session_has("status", "تم حذف الجهة بنجاح.");

    app.assert_database_empty("entities").await;

    Ok(())
}

#[laravel::test]
async fn entity_form_validates_input(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("purchases").create().await?;

    app.post("/entities")
        .acting_as(&user)
        .from("/entities/create")
        .form([
            ("name", ""),
            ("kind", "partner"),
            ("email", "not-an-email"),
            ("phone", "123"),
            ("address", ""),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["name", "kind", "email"])
        .assert_valid(&["phone"])
        .assert_invalid_messages(&[
            ("name", "حقل الاسم مطلوب."),
            ("kind", "القيمة المختارة لحقل النوع غير صالحة."),
            ("email", "يجب أن يكون حقل البريد الإلكتروني عنوان بريد إلكتروني صالحاً."),
        ]);

    app.assert_database_empty("entities").await;

    Ok(())
}

#[laravel::test]
async fn users_can_manage_inventory_and_record_stock_movements(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("inventory").create().await?;

    app.get("/inventory")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Inventory/Index")
        .equals("items", json!([]));

    app.get("/inventory/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Inventory/Form")
        .equals("item", json!(null));

    app.post("/inventory")
        .acting_as(&user)
        .from("/inventory/create")
        .form([
            ("name", "ورق طباعة A4"),
            ("sku", "PAP-A4"),
            ("unit", "رزمة"),
            ("quantity", "10"),
            ("unit_cost", "12.50"),
            ("reorder_level", "5"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_to("/inventory")
        .assert_session_has("status", "تمت إضافة الصنف بنجاح.");

    app.assert_database_has(
        "inventory_items",
        json!({
            "name": "ورق طباعة A4",
            "sku": "PAP-A4",
            "unit": "رزمة",
            "quantity": 10,
            "unit_cost": "12.500",
            "reorder_level": 5,
            "notes": null,
        }),
    )
    .await;

    let item = InventoryItem::first_where(InventoryItem::sku.eq("PAP-A4"))
        .await?
        .expect("item was created");

    app.post("/inventory")
        .acting_as(&user)
        .from("/inventory/create")
        .form([
            ("name", "ورق آخر"),
            ("sku", "PAP-A4"),
            ("unit", "رزمة"),
            ("quantity", "1"),
            ("unit_cost", "10.00"),
            ("reorder_level", "0"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["sku"])
        .assert_invalid_messages(&[("sku", "قيمة حقل رمز الصنف (SKU) مستخدمة بالفعل.")]);

    app.post(format!("/inventory/{}/movements", item.id))
        .acting_as(&user)
        .from(&format!("/inventory/{}", item.id))
        .form([("kind", "in"), ("quantity", "15"), ("note", "توريد أول")])
        .await
        .assert_redirect_to(format!("/inventory/{}", item.id))
        .assert_session_has("status", "تم تسجيل حركة المخزون بنجاح.");

    app.post(format!("/inventory/{}/movements", item.id))
        .acting_as(&user)
        .from(&format!("/inventory/{}", item.id))
        .form([("kind", "out"), ("quantity", "4"), ("note", "")])
        .await
        .assert_redirect_to(format!("/inventory/{}", item.id));

    app.assert_database_has("inventory_items", json!({ "id": item.id, "quantity": 21 }))
        .await;
    app.assert_database_has(
        "inventory_movements",
        json!({ "inventory_item_id": item.id, "kind": "out", "quantity": 4, "note": null }),
    )
    .await;
    app.assert_database_count("inventory_movements", 2).await;

    app.post(format!("/inventory/{}/movements", item.id))
        .acting_as(&user)
        .from(&format!("/inventory/{}", item.id))
        .form([("kind", "out"), ("quantity", "100"), ("note", "")])
        .await
        .assert_redirect_back_with_errors(&["quantity"])
        .assert_invalid_messages(&[("quantity", "لا توجد كمية كافية في المخزون لهذه الحركة.")]);

    app.assert_database_has("inventory_items", json!({ "id": item.id, "quantity": 21 }))
        .await;
    app.assert_database_count("inventory_movements", 2).await;

    app.post(format!("/inventory/{}/movements", item.id))
        .acting_as(&user)
        .from(&format!("/inventory/{}", item.id))
        .form([("kind", "unknown"), ("quantity", "0"), ("note", "")])
        .await
        .assert_redirect_back_with_errors(&["kind", "quantity"])
        .assert_invalid_messages(&[
            ("kind", "القيمة المختارة لحقل نوع الحركة غير صالحة."),
            ("quantity", "يجب ألا تقل قيمة حقل الكمية عن 0.000001."),
        ]);

    app.get(format!("/inventory/{}", item.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Inventory/Show")
        .equals("item.id", item.id)
        .equals("item.quantity", 21)
        .equals("item.unit_cost", "12.500")
        .has_count("movements", 2)
        .equals("movements.0.note", json!(null));

    app.get(format!("/inventory/{}/edit", item.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Inventory/Form")
        .equals("item.id", item.id);

    app.put(format!("/inventory/{}", item.id))
        .acting_as(&user)
        .from(&format!("/inventory/{}/edit", item.id))
        .form([
            ("name", "ورق طباعة A4 فاخر"),
            ("sku", "PAP-A4"),
            ("unit", "رزمة"),
            ("quantity", "999"),
            ("unit_cost", "12.50"),
            ("reorder_level", "8"),
            ("notes", "محدث"),
        ])
        .await
        .assert_redirect_to("/inventory")
        .assert_session_has("status", "تم تحديث بيانات الصنف بنجاح.");

    app.assert_database_has(
        "inventory_items",
        json!({
            "id": item.id,
            "name": "ورق طباعة A4 فاخر",
            "unit_cost": "12.500",
            "quantity": 21,
            "reorder_level": 8,
            "notes": "محدث",
        }),
    )
    .await;

    app.delete(format!("/inventory/{}", item.id))
        .acting_as(&user)
        .await
        .assert_invalid(&["item"]);
    app.assert_database_has("inventory_items", json!({"id":item.id,"quantity":21}))
        .await;
    let unused = create!(InventoryItem {
        name: "Unused",
        unit: "pc",
        unit_cost: decimal("1.00"),
        quantity: 0
    })
    .await?;
    app.delete(format!("/inventory/{}", unused.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/inventory");
    app.assert_database_missing("inventory_items", json!({"id":unused.id}))
        .await;

    Ok(())
}

#[laravel::test]
async fn inventory_form_validates_input(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("inventory").create().await?;

    app.post("/inventory")
        .acting_as(&user)
        .from("/inventory/create")
        .form([
            ("name", ""),
            ("sku", ""),
            ("unit", ""),
            ("quantity", "-1"),
            ("unit_cost", "12.3456"),
            ("reorder_level", "-5"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["name", "unit", "quantity", "unit_cost", "reorder_level"])
        .assert_invalid_messages(&[
            ("name", "حقل الاسم مطلوب."),
            ("quantity", "يجب ألا تقل قيمة حقل الكمية عن 0."),
            ("unit_cost", "يجب أن يحتوي حقل تكلفة الوحدة على 0-3 منازل عشرية."),
            ("reorder_level", "يجب ألا تقل قيمة حقل حد إعادة الطلب عن 0."),
        ]);

    app.assert_database_empty("inventory_items").await;

    Ok(())
}

#[laravel::test]
async fn users_can_manage_accounts_and_entries(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;

    app.get("/accounting")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/Index")
        .equals("accounts", json!([]))
        .equals("entries", json!([]))
        .equals(
            "summary",
            json!({
                "total_debit": "0",
                "total_credit": "0",
                "balance": "0",
                "accounts": 0,
                "entries": 0,
            }),
        );

    app.get("/accounting/accounts/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/AccountForm")
        .equals("account", json!(null));

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([("code", "1000"), ("name", "الصندوق"), ("kind", "asset")])
        .await
        .assert_redirect_to("/accounting")
        .assert_session_has("status", "تم إنشاء الحساب بنجاح.");

    app.assert_database_has(
        "accounts",
        json!({ "code": "1000", "name": "الصندوق", "kind": "asset" }),
    )
    .await;

    let account = Account::first_where(Account::code.eq("1000"))
        .await?
        .expect("account was created");

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([("code", "1000"), ("name", "حساب مكرر"), ("kind", "asset")])
        .await
        .assert_redirect_back_with_errors(&["code"])
        .assert_invalid_messages(&[("code", "قيمة حقل رمز الحساب مستخدمة بالفعل.")]);

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([("code", "9999"), ("name", "حساب"), ("kind", "unknown")])
        .await
        .assert_redirect_back_with_errors(&["kind"])
        .assert_invalid_messages(&[("kind", "القيمة المختارة لحقل نوع الحساب غير صالحة.")]);

    app.get("/accounting/entries/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/EntryForm")
        .equals("entry", json!(null))
        .equals("accounts.0.code", "1000");

    app.put(format!("/accounting/accounts/{}", account.id))
        .acting_as(&user)
        .from(&format!("/accounting/accounts/{}/edit", account.id))
        .form([("code", "1000"), ("name", "الصندوق الرئيسي"), ("kind", "asset")])
        .await
        .assert_redirect_to("/accounting")
        .assert_session_has("status", "تم تحديث الحساب بنجاح.");

    app.assert_database_has("accounts", json!({ "id": account.id, "name": "الصندوق الرئيسي" }))
        .await;

    app.post("/accounting/entries")
        .acting_as(&user)
        .from("/accounting/entries/create")
        .form([("description", ""), ("entry_date", "2026-02-30")])
        .await
        .assert_redirect_back_with_errors(&["lines", "description", "entry_date"]);

    app.delete(format!("/accounting/accounts/{}", account.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/accounting")
        .assert_session_has("status", "تم حذف الحساب بنجاح.");

    app.assert_database_empty("accounts").await;
    app.assert_database_empty("journal_entry_lines").await;

    Ok(())
}

#[laravel::test]
async fn users_can_manage_employees(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("hr").create().await?;

    app.get("/employees")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Employees/Index")
        .equals("employees", json!([]));

    app.get("/employees/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Employees/Form")
        .equals("employee", json!(null));

    app.post("/employees")
        .acting_as(&user)
        .from("/employees/create")
        .form([
            ("name", "سارة العتيبي"),
            ("job_title", "محاسبة"),
            ("department", "المالية"),
            ("email", "sara@example.com"),
            ("phone", "+966511111111"),
            ("salary", "8500.00"),
            ("hire_date", "2026-01-15"),
        ])
        .await
        .assert_redirect_to("/employees")
        .assert_session_has("status", "تمت إضافة الموظف بنجاح.");

    app.assert_database_has(
        "employees",
        json!({
            "name": "سارة العتيبي",
            "job_title": "محاسبة",
            "department": "المالية",
            "email": "sara@example.com",
            "phone": "+966511111111",
            "salary": "8500.000",
            "hire_date": "2026-01-15",
        }),
    )
    .await;

    let employee = Employee::first_where(Employee::email.eq("sara@example.com"))
        .await?
        .expect("employee was created");

    app.post("/employees")
        .acting_as(&user)
        .from("/employees/create")
        .form([
            ("name", ""),
            ("job_title", ""),
            ("department", ""),
            ("email", "not-an-email"),
            ("phone", ""),
            ("salary", ""),
            ("hire_date", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["name", "job_title", "department", "email", "salary", "hire_date"])
        .assert_invalid_messages(&[
            ("name", "حقل الاسم مطلوب."),
            ("job_title", "حقل المسمى الوظيفي مطلوب."),
            ("department", "حقل القسم مطلوب."),
            ("email", "يجب أن يكون حقل البريد الإلكتروني عنوان بريد إلكتروني صالحاً."),
            ("salary", "حقل الراتب غير صالح."),
            ("hire_date", "حقل تاريخ التعيين مطلوب."),
        ]);

    app.get("/employees")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Employees/Index")
        .equals("employees.0.id", employee.id)
        .equals("employees.0.name", "سارة العتيبي")
        .equals("employees.0.salary", "8500.000");

    app.get(format!("/employees/{}/edit", employee.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Employees/Form")
        .equals("employee.id", employee.id)
        .equals("employee.job_title", "محاسبة");

    app.put(format!("/employees/{}", employee.id))
        .acting_as(&user)
        .from(&format!("/employees/{}/edit", employee.id))
        .form([
            ("name", "سارة العتيبي"),
            ("job_title", "رئيسة المحاسبة"),
            ("department", "العمليات"),
            ("email", ""),
            ("phone", ""),
            ("salary", "9000.50"),
            ("hire_date", "2026-01-15"),
        ])
        .await
        .assert_redirect_to("/employees")
        .assert_session_has("status", "تم تحديث بيانات الموظف بنجاح.");

    app.assert_database_has(
        "employees",
        json!({
            "id": employee.id,
            "job_title": "رئيسة المحاسبة",
            "department": "العمليات",
            "email": null,
            "phone": null,
            "salary": "9000.500",
        }),
    )
    .await;

    app.delete(format!("/employees/{}", employee.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/employees")
        .assert_session_has("status", "تم حذف الموظف بنجاح.");

    app.assert_database_empty("employees").await;

    Ok(())
}

#[laravel::test]
async fn erp_pages_follow_the_selected_locale(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("sales").create().await?;

    app.get("/entities")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Entities/Index")
        .equals("locale", "en");

    app.post("/entities")
        .acting_as(&user)
        .with_session(json!({ "locale": "en" }))
        .from("/entities/create")
        .form([("name", "Acme Trading"), ("kind", "customer")])
        .await
        .assert_redirect_to("/entities")
        .assert_session_has("status", "Entity created successfully.");

    Ok(())
}
