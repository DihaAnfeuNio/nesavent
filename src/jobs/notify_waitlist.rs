use std::collections::HashSet;

use laravel::db::sqlx;
use laravel::mail::{self, Message};
use laravel::queue::{Queueable, job};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::domain::unesa::{EventStatus, OrganizerStatus};
use crate::models::{Event, EventWaitlist, TicketTier, User};
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};

#[derive(Clone, Queueable)]
pub struct NotifyWaitlistJob {
    pub event_id: i64,
    pub ticket_tier_id: i64,
}

#[job]
impl NotifyWaitlistJob {
    pub async fn handle(self) -> laravel::Result<()> {
        notify_waitlist_for_tier(self.event_id, self.ticket_tier_id).await
    }
}

fn format_wib(ts: Timestamp) -> String {
    ts.plus(7.hours()).strftime("%d-%m-%Y %H:%M WIB").to_string()
}

/// Notifies un-notified waitlisted users in Bahasa Indonesia when a published event tier
/// has available quota again, atomically claiming `notified_at` and rolling back failed sends for retry.
pub async fn notify_waitlist_for_tier(event_id: i64, ticket_tier_id: i64) -> laravel::Result<()> {
    let Some(event) = Event::query().with(Event::organizer).find(event_id).await? else {
        return Ok(());
    };
    if event.status != EventStatus::Published || event.organizer.status != OrganizerStatus::Approved {
        return Ok(());
    }

    let Some(tier) = TicketTier::find(ticket_tier_id).await? else {
        return Ok(());
    };
    if tier.event_id != event.id || !tier.is_active || tier.available_quota() <= 0 {
        return Ok(());
    }

    let now = laravel::now().timestamp();
    if tier.sales_end_at.is_some_and(|end_at| now > end_at) {
        return Ok(());
    }

    let entries = EventWaitlist::query()
        .with(EventWaitlist::user)
        .filter(
            EventWaitlist::event_id.eq(event.id)
                & EventWaitlist::ticket_tier_id.eq(tier.id)
                & EventWaitlist::notified_at.is_null(),
        )
        .order_by(EventWaitlist::created_at.asc())
        .order_by(EventWaitlist::id.asc())
        .get()
        .await?;

    if entries.is_empty() {
        return Ok(());
    }

    let candidate_ids: Vec<i64> = entries.iter().map(|e| e.id).collect();
    let now_str = format_sqlite_timestamp(now);

    let claimed_ids: HashSet<i64> = with_immediate_tx::<HashSet<i64>, laravel::Error, _>(move |conn| {
        Box::pin(async move {
            let mut claimed = HashSet::new();
            for entry_id in candidate_ids {
                let updated = sqlx::query(
                    "UPDATE event_waitlists SET notified_at = ?, updated_at = ? \
                     WHERE id = ? AND notified_at IS NULL",
                )
                .bind(&now_str)
                .bind(&now_str)
                .bind(entry_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if updated.rows_affected() == 1 {
                    claimed.insert(entry_id);
                }
            }
            Ok(claimed)
        })
    })
    .await?;

    if claimed_ids.is_empty() {
        return Ok(());
    }

    let base_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let event_url = format!("{base_url}/events/{}", event.slug);
    let available = tier.available_quota();
    let start_wib = format_wib(event.start_at);

    let mut failed_ids: Vec<i64> = Vec::new();
    let mut first_error: Option<laravel::Error> = None;

    for entry in entries {
        if !claimed_ids.contains(&entry.id) {
            continue;
        }
        let user: &User = &entry.user;
        let subject = format!("[Nesavent] Kuota Tier {} Tersedia Lagi: {}", tier.name, event.title);
        let body = format!(
            "Halo {},\n\n\
            Kabar baik! Kuota untuk tier tiket \"{}\" pada acara \"{}\" kini tersedia kembali ({} kuota tersisa).\n\n\
            Detail Acara:\n\
            - Acara: {}\n\
            - Tier Tiket: {}\n\
            - Jadwal Mulai: {}\n\
            - Lokasi: {} ({})\n\n\
            Segera buka halaman acara di Nesavent ({}) untuk memesan tiket sebelum kuota kembali penuh.\n\n\
            Salam,\n\
            Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
            user.name,
            tier.name,
            event.title,
            available,
            event.title,
            tier.name,
            start_wib,
            event.venue_name,
            event.campus_location.label(),
            event_url,
        );

        if let Err(err) = mail::to(user).send(Message::new().subject(subject).text(body)).await {
            failed_ids.push(entry.id);
            first_error.get_or_insert(err);
        }
    }

    if !failed_ids.is_empty() {
        let reset_ts = format_sqlite_timestamp(laravel::now().timestamp());
        with_immediate_tx::<(), laravel::Error, _>(move |conn| {
            Box::pin(async move {
                for entry_id in failed_ids {
                    sqlx::query("UPDATE event_waitlists SET notified_at = NULL, updated_at = ? WHERE id = ?")
                        .bind(&reset_ts)
                        .bind(entry_id)
                        .execute(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;
                }
                Ok(())
            })
        })
        .await?;
    }

    if let Some(err) = first_error {
        return Err(err);
    }

    Ok(())
}
