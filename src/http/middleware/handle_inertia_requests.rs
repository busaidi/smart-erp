use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let permissions = match &user {
            Some(user) => user.permissions().await?,
            None => Default::default(),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            locale => laravel::lang::locale(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": user }),
            permissions,
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
