use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

mod demo_admin;
mod oman_chart_of_accounts;

pub use demo_admin::demo_admin;
pub use oman_chart_of_accounts::oman_chart_of_accounts;

/// Seed the application's database.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    User::first_or_create(
        User::email.eq("test@example.com"),
        create!(User::factory() {
            name: "Test User",
            email: "test@example.com",
        }),
    )
    .await?;

    oman_chart_of_accounts().await?;

    Ok(())
}
