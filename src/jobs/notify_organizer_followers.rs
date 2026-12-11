use laravel::mail;
use laravel::queue::{Queueable, job};
use laravel::time::{Dates, ToSpan};

use crate::domain::unesa::{EventStatus, OrganizerStatus};
use crate::models::{Event, Organizer, OrganizerFollower, User};
use crate::services::mail_template::build_branded_message;

#[derive(Clone, Queueable)]
pub struct NotifyOrganizerFollowers {
    pub organizer_id: i64,
    pub event_id: i64,
}

#[job]
impl NotifyOrganizerFollowers {
    pub async fn handle(self) -> laravel::Result<()> {
        notify_followers_for_event(self.organizer_id, self.event_id).await?;
        Ok(())
    }
}

/// Sends a branded email notice to every follower of an approved organizer when a new event is published.
pub async fn notify_followers_for_event(organizer_id: i64, event_id: i64) -> laravel::Result<usize> {
    let Some(organizer) = Organizer::find(organizer_id).await? else {
        return Ok(0);
    };
    if organizer.status != OrganizerStatus::Approved {
        return Ok(0);
    }

    let Some(event) = Event::find(event_id).await? else {
        return Ok(0);
    };
    if event.organizer_id != organizer.id || event.status != EventStatus::Published {
        return Ok(0);
    }

    let followers = OrganizerFollower::query()
        .with(OrganizerFollower::user)
        .filter(OrganizerFollower::organizer_id.eq(organizer.id))
        .get()
        .await?;

    if followers.is_empty() {
        return Ok(0);
    }

    let start_wib = event
        .start_at
        .plus(7.hours())
        .strftime("%d-%m-%Y %H:%M WIB")
        .to_string();
    let app_cfg = laravel::config();
    let base_url = app_cfg.app.url.trim_end_matches('/');
    let event_url = format!("{base_url}/events/{}", event.slug);
    let subject = format!("[Nesavent] Acara Baru dari {}: {}", organizer.name, event.title);
    let heading = format!("Acara Baru dari {}", organizer.name);

    let mut sent = 0usize;
    for follower in followers {
        let user: &User = &follower.user;
        let body = format!(
            "Halo {},\n\n\
            {} yang Anda ikuti baru saja mempublikasikan acara baru di Nesavent:\n\n\
            - Acara: {}\n\
            - Jadwal: {}\n\
            - Lokasi: {} ({})\n\n\
            {}\n\n\
            Buka halaman acara di Nesavent untuk melihat detail lengkap dan mendaftar.",
            user.name,
            organizer.name,
            event.title,
            start_wib,
            event.venue_name,
            event.campus_location.label(),
            event.summary,
        );

        if let Err(err) = mail::to(user)
            .send(build_branded_message(
                subject.clone(),
                &heading,
                body,
                Some(("Lihat Detail Acara", &event_url)),
            ))
            .await
        {
            laravel::report(err);
        } else {
            sent += 1;
        }
    }

    Ok(sent)
}
