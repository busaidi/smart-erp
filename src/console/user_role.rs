use crate::models::{AccessEvent, Role, User};
use laravel::console::{Console, command};

/// Assign a department to a verified user ID. Use pending to revoke access.
#[command("user:role")]
async fn user_role(
    id: u64,
    #[arg(value_parser = ["admin", "accounting", "hr", "inventory", "sales", "purchases", "pending"])] role: String,
    console: &mut Console,
) -> laravel::Result<()> {
    laravel::db::transaction(async |_| {
        Role::lock_access(None).await?;
        let mut user = User::find_or_fail(id).await?;
        let before = user.role_codes().await?;
        let codes = if role == "pending" { vec![] } else { vec![role.clone()] };
        let roles = Role::resolve(&codes).await?;
        let disabled = user.disabled;
        user.assign(&roles, disabled).await?;
        AccessEvent::record(
            "CLI",
            "user.roles",
            &format!("#{id}"),
            serde_json::json!({"before":before,"after":codes}),
        )
        .await
    })
    .await?;
    console.info(format!("User {id}: {role}"));
    Ok(())
}
