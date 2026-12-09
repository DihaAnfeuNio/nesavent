mod inspire;
mod seed;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(crate::services::ordering::release_expired_orders_task)
        .name("release-expired-orders")
        .every_minute()
        .without_overlapping();
    schedule.job(crate::jobs::SendEventH1Reminders).hourly();
}
