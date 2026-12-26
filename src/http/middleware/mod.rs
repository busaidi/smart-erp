mod handle_inertia_requests;
mod localize;

use crate::models::{Module, User, UserPolicy};
use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn require_module(
    auth: Auth<User>,
    request: Request,
    next: Next,
    module: Module,
) -> laravel::Result<Response> {
    let path = request.path().trim_end_matches('/');
    let action = match request.method().as_str() {
        "GET" | "HEAD" if path.ends_with("/create") => "create",
        "GET" | "HEAD" if path.ends_with("/edit") => "update",
        "GET" | "HEAD" => "view",
        "POST" => "create",
        "PUT" | "PATCH" => "update",
        "DELETE" => "delete",
        _ => return Err(laravel::abort(403)),
    };
    auth.authorize(UserPolicy::access, &format!("{}.{action}", module.key()))
        .await?;
    if matches!(request.method().as_str(), "POST" | "PUT" | "PATCH" | "DELETE") {
        record_request(&auth, &request).await?;
    }
    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_action(
    auth: Auth<User>,
    request: Request,
    next: Next,
    permission: &'static str,
) -> laravel::Result<Response> {
    auth.authorize(UserPolicy::access, &permission.to_owned()).await?;
    if request.method().as_str() != "GET" {
        record_request(&auth, &request).await?;
    }
    Ok(next.run(request).await)
}

async fn record_request(auth: &Auth<User>, request: &Request) -> laravel::Result<()> {
    if let Some(actor) = auth.user().await? {
        crate::models::AccessEvent::record(
            &format!("#{}", actor.id),
            "change.requested",
            request.path(),
            serde_json::json!({"method":request.method().as_str()}),
        )
        .await?;
    }
    Ok(())
}

#[middleware]
pub async fn require_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    auth.authorize(UserPolicy::manage, ()).await?;
    Ok(next.run(request).await)
}

pub use handle_inertia_requests::HandleInertiaRequests;
pub use localize::set_locale;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
