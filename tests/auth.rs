use app::models::User;
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_visit_authentication_pages(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");

    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Register");

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ForgotPassword");

    app.get("/reset-password/not-a-real-token?email=taylor@example.com")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetLinkExpired");
}

#[laravel::test]
async fn guests_are_redirected_from_the_dashboard(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn new_users_can_register_and_are_logged_in(app: Application) {
    app.post("/register")
        .form([
            ("name", "Taylor Otwell"),
            ("email", "Taylor@Example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("user.name", "Taylor Otwell")
        .equals("user.email", "taylor@example.com")
        .missing("user.password")
        .missing("user.remember_token");
}

#[laravel::test]
async fn registration_validates_input(app: Application) -> laravel::Result<()> {
    let existing = User::factory().create().await?;
    let taken_email = existing.email.to_uppercase();

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Taylor"),
            ("email", taken_email.as_str()),
            ("password", "password123"),
            ("password_confirmation", "something-else"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email", "password"])
        .assert_guest();

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Taylor"),
            ("email", "new-user@example.com"),
            ("password", "short"),
            ("password_confirmation", "short"),
        ])
        .await
        .assert_redirect_back_with_errors(&["password"])
        .assert_invalid_messages(&[("password", "8 أحرف على الأقل")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_log_in_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn users_cannot_log_in_with_invalid_credentials(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "بيانات الاعتماد هذه لا تطابق سجلاتنا.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_attempts_are_throttled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_redirect_back_with_errors(&["email"])
            .assert_guest();
    }

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "محاولات تسجيل دخول كثيرة جداً.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn authenticated_users_are_redirected_away_from_guest_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");
    app.get("/register")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");
    app.get("/forgot-password")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn authenticated_users_can_see_the_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("user.id", user.id)
        .equals("user.name", user.name.as_str())
        .equals("user.email", user.email.as_str())
        .equals("auth.user.id", user.id)
        .missing("user.password")
        .missing("user.remember_token");

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_reset_their_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User {
        name: "Taylor",
        email: "taylor@example.com",
        password: "password",
    })
    .await?;

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", "Taylor@Example.com")])
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has(
            "status",
            "إذا كان هذا البريد الإلكتروني مرتبطاً بحساب، فقد أرسلنا إليه رابط إعادة التعيين.",
        );

    mail.assert_queued_to::<ResetPasswordEmail>(&user);

    let emails = mail.queued::<ResetPasswordEmail>();
    let token = emails[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("token", token.as_str())
        .equals("email", user.email.as_str());

    app.post("/reset-password")
        .from(format!("/reset-password/{token}?email={}", user.email).as_str())
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password-123"),
            ("password_confirmation", "new-password-123"),
        ])
        .await
        .assert_redirect_to("/login")
        .assert_session_has("status", "تمت إعادة تعيين كلمة المرور بنجاح.")
        .assert_guest();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetLinkExpired");

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-password-123")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn password_reset_rejects_an_invalid_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/reset-password")
        .from("/forgot-password")
        .form([
            ("token", "invalid-token"),
            ("email", user.email.as_str()),
            ("password", "new-password-123"),
            ("password_confirmation", "new-password-123"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn forgot_password_does_not_reveal_missing_accounts(app: Application) {
    let mail = mail::fake();

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has(
            "status",
            "إذا كان هذا البريد الإلكتروني مرتبطاً بحساب، فقد أرسلنا إليه رابط إعادة التعيين.",
        );

    mail.assert_nothing_sent();
}

#[laravel::test]
async fn native_two_factor_enrollment_and_recovery(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let setup = app
        .post("/security")
        .acting_as(&user)
        .form([("action", "start"), ("password", "password")])
        .await;
    setup.assert_redirect_to("/security");
    let code = setup.two_factor_code();
    let confirmed = app
        .post("/security")
        .acting_as(&user)
        .with_cookies_from(&setup)
        .form([
            ("action", "confirm"),
            ("password", "password"),
            ("token", code.as_str()),
        ])
        .await;
    confirmed.assert_redirect_to("/security");
    let user = User::find_or_fail(user.id).await?;
    let codes = user.two_factor.as_ref().unwrap().recovery_codes();
    assert_eq!(codes.len(), 8);
    let login = [
        ("email", user.email.as_str()),
        ("password", "password"),
        ("remember", "1"),
    ];
    let pending = app.post("/login").form(login).await;
    pending.assert_redirect_to("/two-factor-challenge").assert_guest();
    app.get("/two-factor-challenge")
        .with_cookies_from(&pending)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/TwoFactorChallenge");
    app.post("/two-factor-challenge")
        .with_cookies_from(&pending)
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();
    app.post("/two-factor-challenge")
        .with_cookies_from(&pending)
        .form([("code", codes[0].as_str())])
        .await
        .assert_authenticated_as(&user);
    let pending = app.post("/login").form(login).await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&pending)
        .form([("code", codes[0].as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();
    let fresh = User::find_or_fail(user.id).await?;
    app.post("/security")
        .acting_as(&fresh)
        .form([
            ("password", "password"),
            ("action", "regenerate"),
            ("token", codes[1].as_str()),
        ])
        .await
        .assert_redirect_to("/security");
    let fresh = User::find_or_fail(user.id).await?;
    let replacement = fresh.two_factor.as_ref().unwrap().recovery_codes();
    assert_eq!(replacement.len(), 8);
    assert!(!replacement.contains(&codes[2]));
    app.post("/security")
        .acting_as(&fresh)
        .form([
            ("password", "password"),
            ("action", "disable"),
            ("token", replacement[0].as_str()),
        ])
        .await
        .assert_redirect_to("/security");
    assert!(User::find_or_fail(user.id).await?.two_factor.is_none());
    Ok(())
}

#[laravel::test]
async fn disabled_accounts_cannot_finish_a_pending_challenge(app: Application) -> laravel::Result<()> {
    let credentials = laravel::auth::TwoFactorCredentials::generate()?;
    let user = create!(User::factory() {password:"password",two_factor:&credentials}).await?;
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");
    let pending = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    pending.assert_redirect_to("/two-factor-challenge").assert_guest();
    let id = user.id;
    laravel::db::query!("UPDATE users SET disabled=true WHERE id={id}")
        .update()
        .await?;
    app.post("/two-factor-challenge")
        .with_cookies_from(&pending)
        .form([("code", credentials.current_code())])
        .await
        .assert_guest()
        .assert_redirect_to("/login");
    Ok(())
}

#[path = "../database/migrations/2026_12_27_000023_user_two_factor.rs"]
mod two_factor_migration;

#[laravel::test]
async fn imported_authenticator_requires_a_fresh_code(app: Application) -> laravel::Result<()> {
    use laravel::db;
    let user = User::factory().create().await?;
    let id = user.id;
    let key = laravel::crypt::encrypt_string("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")?;
    // Exercise the real migration against temporary tables, then load its output via the model.
    let imported = db::transaction(async |tx| {
        db::query!(tx, "CREATE TEMP TABLE users(id bigint PRIMARY KEY) ON COMMIT DROP")
            .statement()
            .await?;
        db::query!(tx, "INSERT INTO users VALUES({id})").insert().await?;
        db::query!(
            tx,
            "CREATE TEMP TABLE authenticators(user_id bigint, secret text, last_step bigint)"
        )
        .statement()
        .await?;
        db::query!(tx, "CREATE TEMP TABLE recovery_tokens(user_id bigint, digest text)")
            .statement()
            .await?;
        db::query!(tx, "INSERT INTO authenticators VALUES({id},{key},9223372036854775807)")
            .insert()
            .await?;
        two_factor_migration::migrate(tx).await?;
        let value = db::query!(tx, "SELECT two_factor FROM users WHERE id={id}")
            .scalar::<String>()
            .await?
            .unwrap();
        db::query!(tx, "DROP TABLE pg_temp.users").statement().await?;
        Ok(value)
    })
    .await?;
    db::query!("UPDATE users SET two_factor={imported} WHERE id={id}")
        .update()
        .await?;
    let user = User::find_or_fail(id).await?;
    let credentials = user.two_factor.as_ref().unwrap();
    assert!(credentials.recovery_codes().is_empty());
    app.get("/security")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("needs_codes", true);
    let pending = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    pending.assert_guest().assert_redirect_to("/two-factor-challenge");
    app.post("/two-factor-challenge")
        .with_cookies_from(&pending)
        .form([("code", credentials.current_code())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();
    Ok(())
}
