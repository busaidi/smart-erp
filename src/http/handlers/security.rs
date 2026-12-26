use crate::models::{AccessEvent, User};
use laravel::auth::{Auth, Authenticated, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

pub async fn index(
    Authenticated(user): Authenticated<User>,
    factor: TwoFactor<User>,
    session: Session,
) -> laravel::Result<Page> {
    laravel::abort_if(user.disabled, 403)?;
    let id = user.id;
    let enabled = user.two_factor.is_some();
    let needs_codes = user.two_factor.as_ref().is_some_and(|c| c.recovery_codes().is_empty());
    let setup = factor.pending()?;
    let secret = setup.as_ref().map(|s| s.secret().to_owned());
    let qr = setup.as_ref().map(|s| s.qr_code_svg()).transpose()?;
    let codes = session
        .pull::<bool>(&format!("show_codes_{id}"))
        .filter(|v| *v)
        .and_then(|_| user.two_factor.as_ref().map(|c| c.recovery_codes().to_vec()));
    Ok(inertia::render(
        "Security",
        props! {enabled,needs_codes,secret,qr,codes},
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required, current_password)]
    password: Password,
    #[validate(required,one_of(["start","confirm","disable","sessions","regenerate","cancel"]))]
    action: String,
    #[validate(max_length(64))]
    token: Option<Password>,
}

pub async fn store(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    factor: TwoFactor<User>,
    session: Session,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(user.disabled, 403)?;
    let id = user.id;
    let show = format!("show_codes_{id}");
    let token = || -> laravel::Result<&Password> {
        let Some(code) = form.token.as_ref() else {
            invalid!(token=>lang::get!("Invalid authentication code."));
        };
        Ok(code)
    };
    match form.action.as_str() {
        "start" if user.two_factor.is_none() => {
            factor.enable().await?;
        }
        "confirm" if user.two_factor.is_none() => {
            factor.confirm(token()?).await?;
            session.put(&show, true);
        }
        "cancel" if user.two_factor.is_none() => factor.disable().await?,
        "disable" | "regenerate" if user.two_factor.is_some() => {
            // Verification consumes a code. Refresh the guard before the next conditional write.
            let verified = factor.verify(&user, token()?).await?;
            auth.login(&verified).await?;
            if form.action == "disable" {
                factor.disable().await?;
            } else {
                factor.regenerate_recovery_codes().await?;
                session.put(&show, true);
            }
        }
        "sessions" => auth.logout_other_devices(&form.password).await?,
        _ => invalid!(token=>lang::get!("Invalid authentication code.")),
    }
    AccessEvent::record(
        &format!("#{id}"),
        "security.changed",
        &format!("user:{id}"),
        json!({"action":form.action}),
    )
    .await?;
    Ok(Redirect::to("/security"))
}
