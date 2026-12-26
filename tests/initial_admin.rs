use app::{models::User, seeders};
use laravel::model::create;
use laravel::testing::prelude::*;

const EMAIL: &str = "admin@example.test";
#[laravel::test]
async fn initial_admin_can_sign_in_after_repeated_seeding(app: Application) -> laravel::Result<()> {
    app.seed(seeders::initial_admin).await;
    app.seed(seeders::initial_admin).await;
    app.assert_database_count("users", 1).await;
    let user = User::query().first_or_fail().await?;
    assert!(user.is_admin());
    app.post("/login")
        .form([("email", EMAIL), ("password", "admin")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    app.get("/admin").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn existing_account_keeps_its_role_and_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: EMAIL }).await?;
    app.seed(seeders::initial_admin).await;
    app.assert_database_count("users", 1).await;
    assert!(!User::query().first_or_fail().await?.is_admin());
    app.post("/login")
        .form([("email", EMAIL), ("password", "password")])
        .await
        .assert_authenticated_as(&user);
    Ok(())
}

#[laravel::test]
async fn skips_a_database_with_other_users(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    app.seed(seeders::initial_admin).await;
    app.assert_database_count("users", 1).await;
    Ok(())
}
