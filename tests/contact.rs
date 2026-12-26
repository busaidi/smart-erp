use laravel::testing::prelude::*;

#[laravel::test]
async fn visitors_can_send_a_message(app: Application) {
    app.post("/contact")
        .from("/contact")
        .form([
            ("name", "سارة أحمد"),
            ("email", "Sara@Example.com"),
            ("subject", "استفسار عن الخدمات"),
            ("message", "أرغب في معرفة المزيد عن خدماتكم وخطط الأسعار المتاحة."),
        ])
        .await
        .assert_redirect_to("/contact")
        .assert_session_has("status", "شكراً لتواصلك معنا! تم استلام رسالتك وسنعود إليك في أقرب وقت.");

    app.assert_database_has(
        "contact_messages",
        json!({
            "name": "سارة أحمد",
            "email": "sara@example.com",
            "subject": "استفسار عن الخدمات",
            "message": "أرغب في معرفة المزيد عن خدماتكم وخطط الأسعار المتاحة.",
        }),
    )
    .await;
}

#[laravel::test]
async fn contact_form_validates_input(app: Application) {
    app.post("/contact")
        .from("/contact")
        .form([
            ("name", ""),
            ("email", "not-an-email"),
            ("subject", ""),
            ("message", "قصيرة"),
        ])
        .await
        .assert_redirect_back_with_errors(&["name", "email", "subject", "message"])
        .assert_session_has_input("email", "not-an-email")
        .assert_invalid_messages(&[("email", "عنوان بريد إلكتروني صالحاً"), ("message", "10 أحرف على الأقل")]);

    app.assert_database_empty("contact_messages").await;
}
