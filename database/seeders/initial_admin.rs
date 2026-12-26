use crate::models::{AccessEvent, Role, User};
use laravel::db::{self, seeder};
use laravel::model::create;

/// Bootstrap a new installation without changing existing accounts on a re-seed.
#[seeder(without_events)]
pub async fn initial_admin() -> laravel::Result<()> {
    db::transaction(async |_| {
        Role::lock_access(None).await?;
        // Serialize with signups as well as concurrent preview starts.
        db::query!("LOCK TABLE users IN SHARE ROW EXCLUSIVE MODE")
            .statement()
            .await?;
        if User::query().exists().await? {
            return Ok(());
        }

        let roles = Role::resolve(&["admin".to_owned()]).await?;
        let mut user = create!(User {
            name: "Admin",
            email: "admin@example.test",
            password: "admin"
        })
        .await?;
        user.assign(&roles, false).await?;
        AccessEvent::record(
            "initial_admin",
            "user.created",
            &format!("#{}", user.id),
            serde_json::json!({"name":"Admin","roles":["admin"]}),
        )
        .await
    })
    .await
}
