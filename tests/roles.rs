use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn local_command_assigns_and_revokes_roles(app: Application) -> laravel::Result<()> {
    User::factory().with_role("admin").create().await?;
    let user = User::factory().create().await?;
    for role in ["admin", "hr", "pending"] {
        app.command(&format!("user:role {} {role}", user.id))
            .await
            .assert_successful();
        assert_eq!(User::find_or_fail(user.id).await?.role, role);
    }
    app.command(&format!("user:role {} unknown", user.id))
        .await
        .assert_failed();
    assert_eq!(User::find_or_fail(user.id).await?.role, "pending");
    Ok(())
}

#[laravel::test]
async fn unassigned_users_have_no_department_access(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    assert_eq!(user.role, "pending");
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats", json!({}));
    for url in [
        "/employees",
        "/sales",
        "/purchases",
        "/inventory",
        "/accounting",
        "/reports",
        "/reports/financial",
        "/entities",
    ] {
        app.get(url).acting_as(&user).await.assert_status(403);
    }
    app.post("/employees").acting_as(&user).await.assert_status(403);
    Ok(())
}

#[laravel::test]
async fn department_permissions_apply_to_pages_and_writes(app: Application) -> laravel::Result<()> {
    for (role, allowed, denied) in [
        ("hr", "/employees", "/accounting"),
        ("inventory", "/inventory", "/sales"),
        ("accounting", "/reports/financial", "/employees"),
        ("sales", "/sales", "/purchases"),
        ("purchases", "/purchases", "/sales"),
    ] {
        let user = User::factory().with_role(role).create().await?;
        app.get(allowed).acting_as(&user).await.assert_ok();
        app.get(denied).acting_as(&user).await.assert_status(403);
        let write = if denied == "/accounting" {
            "/accounting/entries"
        } else {
            denied
        };
        app.post(write).acting_as(&user).await.assert_status(403);
        app.get("/reports").acting_as(&user).await.assert_status(403);
    }
    Ok(())
}
