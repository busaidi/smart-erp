use app::models::User;
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_default_to_arabic(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .equals("locale", "ar");
}

#[laravel::test]
async fn visitors_can_switch_locale(app: Application) {
    app.post("/locale")
        .from("/about")
        .form([("locale", "en")])
        .await
        .assert_redirect_back()
        .assert_session_has("locale", "en");

    app.get("/about")
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_inertia()
        .component("About")
        .equals("locale", "en");
}

#[laravel::test]
async fn locale_switcher_rejects_unsupported_locales(app: Application) {
    app.post("/locale")
        .from("/")
        .form([("locale", "fr")])
        .await
        .assert_redirect_back_with_errors(&["locale"])
        .assert_session_missing("locale");
}

#[laravel::test]
async fn english_locale_translates_contact_messages(app: Application) {
    let english = json!({ "locale": "en" });

    app.post("/contact")
        .from("/contact")
        .with_session(english.clone())
        .form([
            ("name", "Sara Ali"),
            ("email", "not-an-email"),
            ("subject", "Question"),
            ("message", "too short"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email", "message"])
        .assert_invalid_messages(&[
            ("email", "The email field must be a valid email address."),
            ("message", "The message field must be at least 10 characters."),
        ]);

    app.post("/contact")
        .from("/contact")
        .with_session(english)
        .form([
            ("name", "Sara Ali"),
            ("email", "Sara@Example.com"),
            ("subject", "Question about plans"),
            (
                "message",
                "Hello, I would like to learn more about your plans for my team.",
            ),
        ])
        .await
        .assert_redirect_to("/contact")
        .assert_session_has(
            "status",
            "Thanks for reaching out! We've received your message and will get back to you soon.",
        );

    app.assert_database_has("contact_messages", json!({ "email": "sara@example.com" }))
        .await;
}

#[laravel::test]
async fn english_locale_translates_auth_messages(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .with_session(json!({ "locale": "en" }))
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")]);

    app.post("/forgot-password")
        .from("/forgot-password")
        .with_session(json!({ "locale": "en" }))
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has(
            "status",
            "If an account exists for that email address, we have sent it a link to reset your password.",
        );

    mail.assert_queued_to::<ResetPasswordEmail>(&user);

    Ok(())
}
