use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::{db, lang};
use serde_json::json;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_if(user.disabled, 403)?;
    let roles = user.role_codes().await?;
    Ok(inertia::render("Profile", props! { roles }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Edit {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn update(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Edit>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let mut user = User::query()
            .filter(User::id.eq(actor.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        laravel::abort_if(user.disabled, 403)?;
        if user.name == form.name {
            return Ok(());
        }
        let before = user.name.clone();
        update!(user { name: &form.name }).await?;
        AccessEvent::record(
            &format!("#{} {}", user.id, before.chars().take(100).collect::<String>()),
            "profile.updated",
            &format!("#{}", user.id),
            json!({"before":{"name":before},"after":{"name":form.name}}),
        )
        .await
    })
    .await?;
    Ok(Redirect::to("/profile").with("status", lang::get!("Profile saved.")))
}
