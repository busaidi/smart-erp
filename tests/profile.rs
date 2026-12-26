use app::models::{AccessEvent, User};
use laravel::model::update;
use laravel::testing::prelude::*;

#[laravel::test]
async fn profile_is_private_and_only_updates_the_signed_in_users_name(app: Application) -> laravel::Result<()> {
    app.get("/profile").await.assert_redirect_to("/login");
    app.put("/profile")
        .form([("name", "Guest")])
        .await
        .assert_redirect_to("/login");
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile");
    for name in ["   ", &"x".repeat(101)] {
        app.put("/profile")
            .acting_as(&user)
            .form([("name", name)])
            .await
            .assert_invalid(&["name"]);
    }
    for _ in 0..2 {
        app.put("/profile")
            .acting_as(&user)
            .form([
                ("name", "سالم"),
                ("id", &other.id.to_string()),
                ("role", "admin"),
                ("email", "other@example.test"),
            ])
            .await
            .assert_redirect_to("/profile");
    }
    let saved = User::find_or_fail(user.id).await?;
    assert_eq!(saved.name, "سالم");
    assert_eq!(saved.email, user.email);
    assert_eq!(saved.role, user.role);
    assert_eq!(User::find_or_fail(other.id).await?.name, other.name);
    assert_eq!(
        AccessEvent::query()
            .filter(AccessEvent::action.eq("profile.updated"))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn disabled_users_cannot_edit_their_profile(app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    update!(user { disabled: true }).await?;
    app.get("/profile").acting_as(&user).await.assert_status(403);
    app.put("/profile")
        .acting_as(&user)
        .form([("name", "Changed")])
        .await
        .assert_status(403);
    assert_eq!(User::find_or_fail(user.id).await?.name, user.name);
    Ok(())
}
