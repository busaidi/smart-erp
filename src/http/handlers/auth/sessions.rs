use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;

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
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        laravel::validation::invalid!(email=>laravel::lang::get!("These credentials do not match our records."));
    };
    if user.disabled {
        laravel::validation::invalid!(email=>laravel::lang::get!("This account is disabled."));
    }
    let id = user.id;
    // Protected accounts must complete a fresh challenge after signing out.
    auth.login(&user)
        .with_two_factor()
        .remember(form.remember && user.two_factor.is_none())
        .await?;
    crate::models::AccessEvent::record(
        &format!("#{id}"),
        "login.success",
        "auth",
        serde_json::json!({"two_factor":false}),
    )
    .await?;
    Ok(Redirect::intended(dashboard::show, ()))
}

#[laravel::auth::page(two_factor_challenge)]
pub async fn show_challenge(factor: TwoFactor<User>) -> laravel::Result<Response> {
    if factor.challenged_user().await?.is_none_or(|user| user.disabled) {
        return Ok(Redirect::to("/login").into_response());
    }
    Ok(inertia::render("auth/TwoFactorChallenge", props! {}).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required)]
    code: Password,
}

pub async fn challenge(
    factor: TwoFactor<User>,
    auth: Auth<User>,
    Valid(form): Valid<Challenge>,
) -> laravel::Result<Redirect> {
    let Some(pending) = factor.challenged_user().await? else {
        return Ok(Redirect::to("/login"));
    };
    if pending.disabled {
        return Ok(Redirect::to("/login"));
    }
    let user = match factor.challenge(&form.code).await {
        Ok(user) => user,
        Err(error) => {
            crate::models::AccessEvent::record(
                &format!("#{}", pending.id),
                "login.denied",
                "auth",
                serde_json::json!({"two_factor":true}),
            )
            .await?;
            return Err(error);
        }
    };
    if user.disabled {
        auth.logout().await?;
        return Ok(Redirect::to("/login"));
    }
    crate::models::AccessEvent::record(
        &format!("#{}", user.id),
        "login.success",
        "auth",
        serde_json::json!({"two_factor":true}),
    )
    .await?;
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
