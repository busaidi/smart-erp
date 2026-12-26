use app::models::{Role, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn journal_view_does_not_grant_posting_or_editing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let reader = User::factory().create().await?;
    app.post("/admin/roles")
        .acting_as(&admin)
        .form([
            ("code", "reader"),
            ("name", "Reader"),
            ("permissions[0]", "accounting.view"),
        ])
        .await
        .assert_redirect_to("/admin");
    app.put(format!("/admin/users/{}", reader.id))
        .acting_as(&admin)
        .json(json!({"name":"Ledger Reader","email":reader.email,"disabled":false,"roles":["reader"]}))
        .await
        .assert_redirect_to("/admin");
    let reader = User::find_or_fail(reader.id).await?;
    app.get("/admin?search=ledger")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 1)
        .equals("users.0.id", reader.id);
    let draft = laravel::model::create!(app::models::JournalEntry {
        description: "Draft",
        entry_date: "2026-12-26".parse::<laravel::time::civil::Date>().unwrap()
    })
    .await?;
    let url = format!("/accounting/entries/{}", draft.id);
    app.get(&url).acting_as(&reader).await.assert_ok();
    app.get(format!("{url}/edit"))
        .acting_as(&reader)
        .await
        .assert_status(403);
    app.post(format!("{url}/post"))
        .acting_as(&reader)
        .form([("revision", "1")])
        .await
        .assert_status(403);
    app.delete(&url).acting_as(&reader).await.assert_status(403);
    Ok(())
}

#[laravel::test]
async fn administration_is_restricted_to_active_admins(app: Application) -> laravel::Result<()> {
    app.get("/admin").await.assert_redirect_to("/login");
    let staff = User::factory().with_role("hr").create().await?;
    app.get("/admin").acting_as(&staff).await.assert_status(403);
    app.post("/admin/users").acting_as(&staff).await.assert_status(403);
    app.post("/admin/roles").acting_as(&staff).await.assert_status(403);
    app.put(format!("/admin/users/{}", staff.id))
        .acting_as(&staff)
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn last_admin_cannot_be_deactivated_or_demoted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (code, disabled) in [("admin", "1"), ("hr", "0")] {
        app.put(format!("/admin/users/{}", admin.id))
            .acting_as(&admin)
            .form([
                ("name", "Manager"),
                ("email", admin.email.as_str()),
                ("roles[0]", code),
                ("disabled", disabled),
            ])
            .await
            .assert_invalid(&["roles"]);
    }
    app.command(&format!("user:role {} pending", admin.id))
        .await
        .assert_failed();
    assert!(User::find_or_fail(admin.id).await?.is_admin());
    app.assert_database_empty("access_events").await;
    Ok(())
}

#[laravel::test]
async fn admin_manages_users_and_combined_grants(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    app.post("/admin/roles")
        .acting_as(&admin)
        .form([
            ("code", "observer"),
            ("name", "Observer"),
            ("permissions[0]", "inventory.view"),
        ])
        .await
        .assert_redirect_to("/admin");
    let role = Role::query().filter(Role::code.eq("observer")).first_or_fail().await?;
    app.post("/admin/users")
        .acting_as(&admin)
        .form([
            ("name", "Test staff"),
            ("email", "staff@example.test"),
            ("password", "Test-pass-12345!"),
            ("password_confirmation", "Test-pass-12345!"),
            ("roles[0]", "observer"),
            ("roles[1]", "hr"),
        ])
        .await
        .assert_redirect_to("/admin");
    let staff = User::query()
        .filter(User::email.eq("staff@example.test"))
        .first_or_fail()
        .await?;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin")
        .has_count("events", 2)
        .has_count("roles", 7);
    app.get("/inventory").acting_as(&staff).await.assert_ok();
    app.get("/employees").acting_as(&staff).await.assert_ok();
    app.post("/inventory").acting_as(&staff).await.assert_status(403);
    app.get("/inventory/create").acting_as(&staff).await.assert_status(403);
    app.delete(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["roles"]);
    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .form([
            ("code", "observer"),
            ("name", "Observer"),
            ("permissions[0]", "inventory.create"),
        ])
        .await
        .assert_redirect_to("/admin");
    app.get("/inventory/create").acting_as(&staff).await.assert_ok();
    app.put(format!("/admin/users/{}", staff.id))
        .acting_as(&admin)
        .form([("name", "Disabled"), ("email", "staff@example.test"), ("disabled", "1")])
        .await
        .assert_redirect_to("/admin");
    let staff = User::find_or_fail(staff.id).await?;
    assert!(staff.disabled);
    app.get("/dashboard").acting_as(&staff).await.assert_status(403);
    app.post("/login")
        .form([("email", "staff@example.test"), ("password", "Test-pass-12345!")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    app.delete(format!("/admin/roles/{}", role.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");
    app.assert_database_count("access_events", 5).await;
    Ok(())
}

#[laravel::test]
async fn unknown_permissions_and_reserved_roles_are_rejected(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    app.post("/admin/roles")
        .acting_as(&admin)
        .form([("code", "other"), ("name", "Other"), ("permissions[0]", "admin.manage")])
        .await
        .assert_invalid(&["permissions"]);
    app.post("/admin/roles")
        .acting_as(&admin)
        .form([("code", "admin"), ("name", "Other")])
        .await
        .assert_invalid(&["code"]);
    app.assert_database_empty("access_events").await;
    Ok(())
}
