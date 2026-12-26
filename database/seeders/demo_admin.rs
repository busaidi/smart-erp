use crate::models::{AccessEvent, Role, User};
use laravel::config::Section;
use laravel::db::{self, seeder};
use laravel::model::create;

#[derive(Clone, Section)]
struct DemoAdmin {
    #[env("SMART_ERP_DEMO_ADMIN_PASSWORD")]
    password: Option<String>,
}

/// Run explicitly on a fresh private preview, never as part of the default seed.
#[seeder(without_events)]
pub async fn demo_admin() -> laravel::Result<()> {
    let config = laravel::config();
    if !matches!(config.app.env.as_str(), "demo" | "testing") {
        return Ok(());
    }
    let Some(password) = config
        .section::<DemoAdmin>()
        .password
        .as_deref()
        .filter(|p| !p.trim().is_empty())
    else {
        return Ok(());
    };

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
            password: password
        })
        .await?;
        user.assign(&roles, false).await?;
        AccessEvent::record(
            "demo_admin",
            "user.created",
            &format!("#{}", user.id),
            serde_json::json!({"name":"Admin","roles":["admin"]}),
        )
        .await
    })
    .await
}
