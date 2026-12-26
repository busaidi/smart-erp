use app::{models::User, seeders};
use laravel::model::create;
use laravel::testing::prelude::*;

const EMAIL: &str = "admin@example.test";
const PASSWORD: &str = "preview-test-password";

fn demo_app() -> Application {
    app::testing::configure()
        .with_env("SMART_ERP_DEMO_ADMIN_PASSWORD", PASSWORD)
        .create()
}

#[laravel::test(app = demo_app)]
async fn preview_admin_can_sign_in_after_repeated_seeding(app: Application) -> laravel::Result<()> {
    app.seed(seeders::demo_admin).await;
    app.seed(seeders::demo_admin).await;
    app.assert_database_count("users", 1).await;
    let user = User::query().first_or_fail().await?;
    assert!(user.is_admin());
    app.post("/login")
        .form([("email", EMAIL), ("password", PASSWORD)])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    app.get("/admin").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = demo_app)]
async fn existing_account_keeps_its_role_and_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: EMAIL }).await?;
    app.seed(seeders::demo_admin).await;
    app.assert_database_count("users", 1).await;
    assert!(!User::query().first_or_fail().await?.is_admin());
    app.post("/login")
        .form([("email", EMAIL), ("password", "password")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test(app = demo_app)]
async fn skips_a_database_with_other_users(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    app.seed(seeders::demo_admin).await;
    app.assert_database_count("users", 1).await;
    Ok(())
}

fn blank_password_app() -> Application {
    app::testing::configure()
        .with_env("SMART_ERP_DEMO_ADMIN_PASSWORD", "  ")
        .create()
}

#[laravel::test(app = blank_password_app)]
async fn no_admin_without_explicit_password(app: Application) {
    app.seed(seeders::demo_admin).await;
    app.assert_database_count("users", 0).await;
}
