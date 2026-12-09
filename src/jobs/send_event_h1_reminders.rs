use std::collections::{BTreeMap, HashSet};
use std::future::Future;

use laravel::db::sqlx;
use laravel::mail::{self, Message};
use laravel::queue::{Queueable, job};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::domain::unesa::{EventStatus, OrganizerStatus, TicketStatus};
use crate::models::{Event, Ticket, User};
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};

#[derive(Clone, Default, Queueable)]
pub struct SendEventH1Reminders;

#[job]
impl SendEventH1Reminders {
    pub async fn handle(self) -> laravel::Result<()> {
        send_event_h1_reminders().await?;
        Ok(())
    }
}

fn format_wib(ts: Timestamp) -> String {
    ts.plus(7.hours()).strftime("%d-%m-%Y %H:%M WIB").to_string()
}

/// Finds `published` events (with `approved` organizers) starting within `23..=25` hours,
/// atomically marks `reminder_sent_at` on eligible `valid` tickets, and sends H-1 reminder emails.
pub async fn send_event_h1_reminders() -> laravel::Result<usize> {
    send_event_h1_reminders_with(|user, subject, body| async move {
        mail::to(&user).send(Message::new().subject(subject).text(body)).await?;
        Ok(())
    })
    .await
}

/// Executes the H-1 reminder pass using a custom async delivery closure so partial delivery
/// failures can be tested deterministically while keeping retry state consistent.
pub async fn send_event_h1_reminders_with<F, Fut>(mut sender: F) -> laravel::Result<usize>
where
    F: FnMut(User, String, String) -> Fut,
    Fut: Future<Output = laravel::Result<()>>,
{
    let now = laravel::now().timestamp();
    let window_start = now.plus(23.hours());
    let window_end = now.plus(25.hours());

    let candidate_events = Event::query()
        .with(Event::organizer)
        .filter(Event::status.eq(EventStatus::Published))
        .filter(Event::start_at.ge(window_start))
        .filter(Event::start_at.le(window_end))
        .get()
        .await?;

    let eligible_event_ids: Vec<i64> = candidate_events
        .iter()
        .filter(|ev| ev.organizer.status == OrganizerStatus::Approved)
        .map(|ev| ev.id)
        .collect();

    if eligible_event_ids.is_empty() {
        return Ok(0);
    }

    let tickets = Ticket::query()
        .with((Ticket::user, Ticket::event, Ticket::ticket_tier))
        .filter(Ticket::event_id.is_in(eligible_event_ids))
        .filter(Ticket::status.eq(TicketStatus::Valid))
        .filter(Ticket::reminder_sent_at.is_null())
        .get()
        .await?;

    if tickets.is_empty() {
        return Ok(0);
    }

    let candidate_ticket_ids: Vec<i64> = tickets.iter().map(|t| t.id).collect();
    let now_str = format_sqlite_timestamp(now);

    let claimed_ids: HashSet<i64> = with_immediate_tx::<HashSet<i64>, laravel::Error, _>(move |conn| {
        Box::pin(async move {
            let mut claimed = HashSet::new();
            for ticket_id in candidate_ticket_ids {
                let updated = sqlx::query(
                    "UPDATE tickets SET reminder_sent_at = ?, updated_at = ? \
                     WHERE id = ? AND status = 'valid' AND reminder_sent_at IS NULL",
                )
                .bind(&now_str)
                .bind(&now_str)
                .bind(ticket_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if updated.rows_affected() == 1 {
                    claimed.insert(ticket_id);
                }
            }
            Ok(claimed)
        })
    })
    .await?;

    if claimed_ids.is_empty() {
        return Ok(0);
    }

    // Group claimed tickets by (event_id, user_id) so each holder gets one clean H-1 reminder per event.
    struct ReminderGroup {
        user: User,
        event: Event,
        ticket_lines: Vec<String>,
        ticket_ids: Vec<i64>,
    }

    let mut groups: BTreeMap<(i64, i64), ReminderGroup> = BTreeMap::new();
    for ticket in tickets {
        if !claimed_ids.contains(&ticket.id) {
            continue;
        }
        let user: &User = &ticket.user;
        let event: &Event = &ticket.event;
        let tier_name = ticket.ticket_tier.name.as_str();
        let line = format!("- {} ({} | {})", ticket.ticket_code, ticket.attendee_name, tier_name);

        let entry = groups
            .entry((ticket.event_id, ticket.user_id))
            .or_insert_with(|| ReminderGroup {
                user: user.clone(),
                event: event.clone(),
                ticket_lines: Vec::new(),
                ticket_ids: Vec::new(),
            });
        entry.ticket_lines.push(line);
        entry.ticket_ids.push(ticket.id);
    }

    let mut sent_ticket_count = 0usize;
    let mut failed_ticket_ids: Vec<i64> = Vec::new();
    let mut first_error: Option<laravel::Error> = None;

    for (_key, group) in groups {
        let subject = format!("[Nesavent] Pengingat Besok (H-1): {}", group.event.title);
        let body = format!(
            "Halo {},\n\n\
            Acara yang Anda ikuti akan dimulai sekitar 24 jam lagi.\n\n\
            Detail Acara:\n\
            - Acara: {}\n\
            - Jadwal Mulai: {}\n\
            - Lokasi: {} ({})\n\n\
            E-Tiket Anda:\n\
            {}\n\n\
            Pastikan Anda menyiapkan QR e-tiket melalui menu Tiket Saya di Nesavent untuk proses check-in di lokasi.\n\n\
            Sampai jumpa di lokasi,\n\
            Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
            group.user.name,
            group.event.title,
            format_wib(group.event.start_at),
            group.event.venue_name,
            group.event.campus_location.label(),
            group.ticket_lines.join("\n"),
        );

        match sender(group.user, subject, body).await {
            Ok(()) => {
                sent_ticket_count += group.ticket_ids.len();
            }
            Err(err) => {
                failed_ticket_ids.extend(group.ticket_ids);
                first_error.get_or_insert(err);
            }
        }
    }

    if !failed_ticket_ids.is_empty() {
        let reset_ts = format_sqlite_timestamp(laravel::now().timestamp());
        with_immediate_tx::<(), laravel::Error, _>(move |conn| {
            Box::pin(async move {
                for ticket_id in failed_ticket_ids {
                    sqlx::query("UPDATE tickets SET reminder_sent_at = NULL, updated_at = ? WHERE id = ?")
                        .bind(&reset_ts)
                        .bind(ticket_id)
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

    Ok(sent_ticket_count)
}
