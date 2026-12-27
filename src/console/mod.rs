mod inspire;
mod user_role;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("finance:close-month").hourly();
}

/// Close last month on the first Muscat day when scheduled closing is enabled.
#[laravel::console::command("finance:close-month")]
async fn close_month() -> laravel::Result<()> {
    use crate::http::handlers::{posting, settings};
    settings::scheduled_close(posting::today().await?).await
}
