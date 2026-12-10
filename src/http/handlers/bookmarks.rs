use laravel::head::{self, Head, OgType};
use laravel::http::Query;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::domain::unesa::{EventStatus, OrganizerStatus};
use crate::http::handlers::events::{PublicEventCard, to_public_event_card};
use crate::models::{Event, EventBookmark, Organizer, User};

#[derive(Clone, Debug, Default)]
#[laravel::query]
pub struct BookmarkToggleQuery {
    pub redirect: Option<String>,
}

/// Lists all published/closed events bookmarked by the authenticated user (`GET /saved`).
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let bookmarks = EventBookmark::query()
        .filter(EventBookmark::user_id.eq(user.id))
        .order_by(EventBookmark::id.desc())
        .get()
        .await?;

    let mut events: Vec<PublicEventCard> = Vec::new();
    if !bookmarks.is_empty() {
        let event_ids: Vec<i64> = bookmarks.iter().map(|b| b.event_id).collect();
        let loaded_events = Event::query()
            .with((Event::organizer, Event::ticket_tiers))
            .filter(Event::id.is_in(event_ids))
            .filter(Event::status.eq(EventStatus::Published) | Event::status.eq(EventStatus::Closed))
            .get()
            .await?;

        let by_id: std::collections::HashMap<i64, PublicEventCard> = loaded_events
            .iter()
            .filter(|ev| {
                let org: &Organizer = &ev.organizer;
                org.status == OrganizerStatus::Approved
            })
            .map(|ev| (ev.id, to_public_event_card(ev)))
            .collect();

        for bookmark in &bookmarks {
            if let Some(card) = by_id.get(&bookmark.event_id) {
                events.push(card.clone());
            }
        }
    }

    let bookmarked_event_ids: Vec<i64> = events.iter().map(|ev| ev.id).collect();

    head::merge(
        Head::new()
            .title("Event Tersimpan")
            .description("Daftar agenda kampus UNESA yang Anda simpan di Nesavent.")
            .og_type(OgType::Website)
            .hidden_from_robots(),
    );

    Ok(inertia::render(
        "Saved/Index",
        props! {
            events,
            bookmarked_event_ids,
        },
    ))
}

/// Toggles an event bookmark for the authenticated user (`POST /events/{event}/bookmark`).
pub async fn toggle(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Query(query): Query<BookmarkToggleQuery>,
) -> laravel::Result<Redirect> {
    event.load(Event::organizer).await?;
    let org: &Organizer = &event.organizer;

    if !matches!(event.status, EventStatus::Published | EventStatus::Closed) || org.status != OrganizerStatus::Approved
    {
        return Err(laravel::abort(404));
    }

    let existing = EventBookmark::query()
        .filter(EventBookmark::user_id.eq(user.id) & EventBookmark::event_id.eq(event.id))
        .first()
        .await?;

    if let Some(bookmark) = existing {
        bookmark.delete().await?;
        inertia::flash("toast", "Event dihapus dari daftar tersimpan.")?;
    } else {
        create!(EventBookmark {
            user_id: user.id,
            event_id: event.id,
        })
        .await?;
        inertia::flash("toast", "Event disimpan ke daftar tersimpan.")?;
    }

    let target = match query.redirect.as_deref().map(str::trim) {
        Some("/saved") => "/saved".to_string(),
        Some("/events") => "/events".to_string(),
        Some("/") => "/".to_string(),
        _ => format!("/events/{}", event.slug),
    };

    Ok(Redirect::to(target))
}
