use std::collections::BTreeMap;

use laravel::mail;
use laravel::model::update;
use laravel::queue::{Queueable, job};

use crate::domain::unesa::TicketStatus;
use crate::models::{Event, EventAnnouncement, Ticket, User};
use crate::services::mail_template::build_branded_message;

#[derive(Clone, Queueable)]
pub struct SendEventAnnouncement {
    pub announcement_id: i64,
}

#[job]
impl SendEventAnnouncement {
    pub async fn handle(self) -> laravel::Result<()> {
        dispatch_event_announcement(self.announcement_id).await
    }
}

/// Sends an organizer's announcement email once per unique valid ticket holder on the event and records delivery count.
pub async fn dispatch_event_announcement(announcement_id: i64) -> laravel::Result<()> {
    let Some(mut announcement) = EventAnnouncement::find(announcement_id).await? else {
        return Ok(());
    };
    if announcement.sent_at.is_some() {
        return Ok(());
    }

    let Some(event) = Event::find(announcement.event_id).await? else {
        return Ok(());
    };

    let valid_tickets = Ticket::query()
        .with(Ticket::user)
        .filter(Ticket::event_id.eq(event.id) & Ticket::status.eq(TicketStatus::Valid))
        .get()
        .await?;

    let mut recipients: BTreeMap<i64, User> = BTreeMap::new();
    for ticket in valid_tickets {
        let holder: &User = &ticket.user;
        recipients.entry(holder.id).or_insert_with(|| holder.clone());
    }

    let subject = format!("[Nesavent] {}: {}", event.title, announcement.subject);
    let mut delivered = 0i64;

    for (_user_id, recipient) in recipients {
        let body = format!(
            "Halo {},\n\n\
            Ada pengumuman dari panitia acara {}:\n\n\
            {}\n\n\
            Terima kasih telah mendaftar melalui Nesavent.",
            recipient.name, event.title, announcement.body
        );
        let heading = format!("Pengumuman Panitia: {}", event.title);
        mail::to(&recipient)
            .send(build_branded_message(subject.clone(), heading, body, None))
            .await?;
        delivered += 1;
    }

    let now = laravel::now().timestamp();
    update!(announcement {
        recipient_count: delivered,
        sent_at: Some(now),
    })
    .await?;

    Ok(())
}
