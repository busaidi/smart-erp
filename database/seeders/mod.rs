use laravel::db::seeder;

mod initial_admin;
mod oman_chart_of_accounts;

pub use initial_admin::initial_admin;
pub use oman_chart_of_accounts::oman_chart_of_accounts;

/// Seed the application's database.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    initial_admin().await?;
    oman_chart_of_accounts().await?;
    Ok(())
}
