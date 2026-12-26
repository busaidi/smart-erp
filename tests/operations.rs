use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn operations_require_separate_grants(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("sales").create().await?;
    let admin = User::factory().with_role("admin").create().await?;
    for path in ["/pos", "/crm", "/projects", "/assets", "/manufacturing", "/currencies"] {
        app.get(path).acting_as(&user).await.assert_status(403);
        app.post(path).acting_as(&user).await.assert_status(403);
        if path != "/currencies" {
            app.put(path).acting_as(&user).await.assert_status(403);
        }
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("rows", json!([]));
    }
    app.post("/admin/roles")
        .acting_as(&admin)
        .form([
            ("code", "project_reader"),
            ("name", "Reader"),
            ("permissions[0]", "projects.view"),
        ])
        .await
        .assert_redirect_to("/admin");
    let reader = User::factory().with_role("project_reader").create().await?;
    app.get("/projects").acting_as(&reader).await.assert_ok();
    app.post("/projects").acting_as(&reader).await.assert_status(403);
    app.get("/dashboard")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("stats", json!({"projects":0}));
    Ok(())
}

#[laravel::test]
async fn cash_shift_reconciles_once(app: Application) -> laravel::Result<()> {
    let a = User::factory().with_role("admin").create().await?;
    let opening = [("register", "Main"), ("opening", "10.000")];
    app.post("/pos")
        .acting_as(&a)
        .form(opening)
        .await
        .assert_redirect_to("/pos");
    app.post("/pos")
        .acting_as(&a)
        .form(opening)
        .await
        .assert_invalid(&["status"]);
    let receipt = [
        ("id", "1"),
        ("action", "receipt"),
        ("amount", "1.250"),
        ("reference", "R1"),
    ];
    app.put("/pos")
        .acting_as(&a)
        .form(receipt)
        .await
        .assert_redirect_to("/pos");
    app.put("/pos")
        .acting_as(&a)
        .form(receipt)
        .await
        .assert_invalid(&["status"]);
    app.put("/pos")
        .acting_as(&a)
        .form([("id", "1"), ("action", "close"), ("amount", "11")])
        .await
        .assert_redirect_to("/pos");
    app.put("/pos")
        .acting_as(&a)
        .form([("id", "1"), ("action", "receipt"), ("amount", "1"), ("reference", "R2")])
        .await
        .assert_invalid(&["status"]);
    app.get("/pos")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.0.difference", "-0.250");
    app.assert_database_count("pos_receipts", 1).await;
    Ok(())
}

#[laravel::test]
async fn opportunity_stages_and_asset_retirement(app: Application) -> laravel::Result<()> {
    let a = User::factory().with_role("admin").create().await?;
    app.post("/crm")
        .acting_as(&a)
        .form([
            ("customer", "Sample"),
            ("contact", "123"),
            ("owner_name", "Sam"),
            ("expected", "45"),
        ])
        .await
        .assert_redirect_to("/crm");
    app.put("/crm")
        .acting_as(&a)
        .form([("id", "1"), ("stage", "won")])
        .await
        .assert_invalid(&["status"]);
    for stage in ["qualified", "won"] {
        app.put("/crm")
            .acting_as(&a)
            .form([("id", "1"), ("stage", stage)])
            .await
            .assert_redirect_to("/crm");
    }
    app.put("/crm")
        .acting_as(&a)
        .form([("id", "1"), ("stage", "lost")])
        .await
        .assert_invalid(&["status"]);
    app.get("/crm")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.0.stage", "won");
    app.post("/assets")
        .acting_as(&a)
        .form([
            ("code", "eq1"),
            ("name", "Desk"),
            ("acquired", "2026-01-02"),
            ("cost", "300"),
            ("months", "24"),
        ])
        .await
        .assert_redirect_to("/assets");
    for state in ["maintenance", "active", "retired"] {
        app.put("/assets")
            .acting_as(&a)
            .form([("id", "1"), ("state", state)])
            .await
            .assert_redirect_to("/assets");
    }
    app.put("/assets")
        .acting_as(&a)
        .form([("id", "1"), ("state", "active")])
        .await
        .assert_invalid(&["status"]);
    app.get("/assets")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.0.monthly", "12.500");
    Ok(())
}

#[laravel::test]
async fn tasks_cannot_cross_projects(app: Application) -> laravel::Result<()> {
    let a = User::factory().with_role("admin").create().await?;
    for name in ["A", "B"] {
        app.post("/projects")
            .acting_as(&a)
            .form([("name", name), ("cost_center", "IT"), ("budget", "20")])
            .await
            .assert_redirect_to("/projects");
    }
    app.put("/projects")
        .acting_as(&a)
        .form([("id", "1"), ("title", "Plan"), ("estimate", "3.625")])
        .await
        .assert_redirect_to("/projects");
    app.put("/projects")
        .acting_as(&a)
        .form([("id", "2"), ("task_id", "1")])
        .await
        .assert_invalid(&["status"]);
    app.put("/projects")
        .acting_as(&a)
        .form([("id", "1"), ("task_id", "1")])
        .await
        .assert_redirect_to("/projects");
    app.get("/projects")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.1.remaining", "16.375")
        .equals("rows.1.tasks.0.done", true);
    Ok(())
}

#[laravel::test]
async fn production_consumption_is_a_plan_only(app: Application) -> laravel::Result<()> {
    let a = User::factory().with_role("admin").create().await?;
    app.post("/manufacturing")
        .acting_as(&a)
        .form([("product", "Chair"), ("planned", "10")])
        .await
        .assert_redirect_to("/manufacturing");
    let finish = [("id", "1"), ("finished", "9")];
    app.put("/manufacturing")
        .acting_as(&a)
        .form(finish)
        .await
        .assert_invalid(&["status"]);
    let material = [("id", "1"), ("material", "Fabric (m)"), ("per_unit", "0.75")];
    app.put("/manufacturing")
        .acting_as(&a)
        .form(material)
        .await
        .assert_redirect_to("/manufacturing");
    app.put("/manufacturing")
        .acting_as(&a)
        .form([("id", "1"), ("finished", "11")])
        .await
        .assert_invalid(&["status"]);
    app.put("/manufacturing")
        .acting_as(&a)
        .form(finish)
        .await
        .assert_redirect_to("/manufacturing");
    app.put("/manufacturing")
        .acting_as(&a)
        .form(material)
        .await
        .assert_invalid(&["status"]);
    app.get("/manufacturing")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.0.waste", 1)
        .equals("rows.0.materials.0.total", "7.500");
    app.assert_database_count("inventory_movements", 0).await;
    Ok(())
}

#[laravel::test]
async fn exchange_rates_are_positive_and_dated(app: Application) -> laravel::Result<()> {
    let a = User::factory().with_role("admin").create().await?;
    let rate = [("currency", "usd"), ("effective", "2026-01-04"), ("rate", "0.3845")];
    app.post("/currencies")
        .acting_as(&a)
        .form(rate)
        .await
        .assert_redirect_to("/currencies");
    app.post("/currencies")
        .acting_as(&a)
        .form(rate)
        .await
        .assert_invalid(&["status"]);
    app.post("/currencies")
        .acting_as(&a)
        .form([("currency", "OMR"), ("effective", "2026-01-04"), ("rate", "1")])
        .await
        .assert_invalid(&["currency"]);
    app.post("/currencies")
        .acting_as(&a)
        .form([("currency", "EUR"), ("effective", "2026-01-04"), ("rate", "0")])
        .await
        .assert_invalid(&["rate"]);
    app.get("/currencies")
        .acting_as(&a)
        .await
        .assert_inertia()
        .equals("rows.0.currency", "USD")
        .equals("rows.0.rate", "0.38450000");
    Ok(())
}
