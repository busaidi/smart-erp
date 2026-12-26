use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
    #[validate(max_length(64))]
    token: Option<String>,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let email = &form.email;
    let protected =
        laravel::db::query!("SELECT u.id FROM users u JOIN authenticators a ON u.id=a.user_id WHERE u.email={email}")
            .scalar::<u64>()
            .await?;
    if let Some(id) = protected {
        let Some(user) = auth.validate(email, &form.password).await? else {
            laravel::validation::invalid!(email=>laravel::lang::get!("These credentials do not match our records."));
        };
        if user.id != id
            || user.disabled
            || !crate::http::handlers::security::verify(id, form.token.as_deref().unwrap_or_default().trim()).await?
        {
            crate::models::AccessEvent::record(&format!("#{id}"), "login.denied", "auth", serde_json::json!({}))
                .await?;
            laravel::validation::invalid!(token=>laravel::lang::get!("Invalid authentication code."));
        }
        auth.login(&user).await?;
    } else {
        auth.attempt(&form.email, &form.password)
            .remember(form.remember)
            .throttle(Limit::per_minute(5))
            .await?;
    }

    if auth.user().await?.is_some_and(|user| user.disabled) {
        auth.logout().await?;
        laravel::validation::invalid!(email => laravel::lang::get!("This account is disabled."));
    }

    if let Some(user) = auth.user().await? {
        let id = user.id;
        if protected.is_none()
            && laravel::db::query!("SELECT user_id FROM authenticators WHERE user_id={id}")
                .scalar::<u64>()
                .await?
                .is_some()
        {
            auth.logout().await?;
            laravel::validation::invalid!(token=>laravel::lang::get!("Invalid authentication code."));
        }
        crate::models::AccessEvent::record(
            &format!("#{id}"),
            "login.success",
            "auth",
            serde_json::json!({"two_factor":protected.is_some()}),
        )
        .await?;
    }
    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    if let Some(user) = auth.user().await? {
        crate::models::AccessEvent::record(&format!("#{}", user.id), "logout", "auth", serde_json::json!({})).await?;
    }
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
