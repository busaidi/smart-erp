use crate::models::{AccessEvent, User};
use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{crypt, db, lang};
use serde_json::json;
use sha2::{Digest, Sha256};
use totp_rs::{Builder, Secret, Totp};

fn generator(raw: &str) -> laravel::Result<Totp> {
    let secret = Secret::try_from_base32(raw).map_err(|_| laravel::abort(500))?;
    Builder::new()
        .with_secret(secret)
        .build()
        .map_err(|_| laravel::abort(500))
}
fn digest(code: &str) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(code.as_bytes()) {
        write!(&mut output, "{byte:02x}").expect("string write");
    }
    output
}

pub async fn verify(id: u64, token: &str) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let row = db::query!("SELECT secret,last_step FROM authenticators WHERE user_id={id} FOR UPDATE")
            .select_as::<(String, i64)>()
            .await?
            .pop();
        let Some((secret, last)) = row else {
            return Ok(false);
        };
        if let Some(step) = generator(&crypt::decrypt_string(&secret)?)?
            .check_current(token)
            .filter(|step| *step > last as u64)
        {
            db::query!("UPDATE authenticators SET last_step={step} WHERE user_id={id}")
                .update()
                .await?;
            return Ok(true);
        }
        let hash = digest(token);
        Ok(
            db::query!("DELETE FROM recovery_tokens WHERE user_id={id} AND digest={hash} RETURNING user_id")
                .scalar::<u64>()
                .await?
                .is_some(),
        )
    })
    .await
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    laravel::abort_if(user.disabled, 403)?;
    let id = user.id;
    let enabled = db::query!("SELECT user_id FROM authenticators WHERE user_id={id}")
        .scalar::<u64>()
        .await?
        .is_some();
    let secret = if enabled {
        None
    } else {
        session.get::<String>(&format!("setup_{id}"))
    };
    let codes = session.pull::<Vec<String>>(&format!("recovery_{id}"));
    Ok(inertia::render("Security", props! {enabled,secret,codes}))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required, current_password)]
    password: Password,
    #[validate(required,one_of(["start","confirm","disable","sessions"]))]
    action: String,
    #[validate(max_length(64))]
    token: Option<String>,
}

pub async fn store(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(user.disabled, 403)?;
    let id = user.id;
    let key = format!("setup_{id}");
    let token = form.token.as_deref().unwrap_or_default().trim();
    match form.action.as_str() {
        "start" => {
            session.put(&key, Secret::generate().to_base32());
        }
        "confirm" => {
            let Some(raw) = session.get::<String>(&key) else {
                invalid!(token=>lang::get!("Invalid authentication code."));
            };
            let Some(step) = generator(&raw)?.check_current(token) else {
                invalid!(token=>lang::get!("Invalid authentication code."));
            };
            let secret = crypt::encrypt_string(&raw)?;
            let codes: Vec<_> = (0..8).map(|_| Secret::generate().to_base32()).collect();
            auth.update_password(&form.password).await?;
            db::transaction(async |_| {
                if db::query!(
                    "INSERT INTO authenticators VALUES({id},{secret},{step}) ON CONFLICT DO NOTHING RETURNING user_id"
                )
                .scalar::<u64>()
                .await?
                .is_none()
                {
                    invalid!(token=>lang::get!("Invalid authentication code."));
                }
                for code in &codes {
                    let hash = digest(code);
                    db::query!("INSERT INTO recovery_tokens VALUES({id},{hash})")
                        .insert()
                        .await?;
                }
                Ok(())
            })
            .await?;
            session.forget(&key);
            session.put(&format!("recovery_{id}"), codes);
        }
        "disable" => {
            if !verify(id, token).await? {
                invalid!(token=>lang::get!("Invalid authentication code."));
            }
            auth.update_password(&form.password).await?;
            db::query!("DELETE FROM authenticators WHERE user_id={id}")
                .delete()
                .await?;
            session.forget(&key);
        }
        _ => auth.update_password(&form.password).await?,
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
