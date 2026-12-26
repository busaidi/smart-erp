use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_visit_the_public_pages(app: Application) {
    app.get("/").await.assert_ok().assert_inertia().component("Landing");

    app.get("/about").await.assert_ok().assert_inertia().component("About");

    app.get("/contact")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Contact");
}

#[laravel::test]
async fn signed_in_users_see_the_public_pages_with_their_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .equals("auth.user.id", user.id)
        .equals("auth.user.name", user.name.as_str());

    app.get("/contact")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Contact")
        .equals("auth.user.email", user.email.as_str());

    Ok(())
}
