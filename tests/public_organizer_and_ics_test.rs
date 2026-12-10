use app::domain::unesa::{CampusLocation, EventStatus, Faculty, OrgType};
use app::models::{Event, Organizer, TicketTier, User};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

fn event_slugs(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .expect("events array must exist")
        .iter()
        .map(|ev| ev["slug"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[laravel::test]
async fn public_organizer_profile_shows_approved_and_suspended_splits_events_and_hides_private_fields(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| {
            o.name("HIMA Teknik Informatika UNESA")
                .slug("hima-ti-unesa")
                .org_type(OrgType::Hima)
                .faculty(Some(Faculty::FT))
                .campus_location(CampusLocation::Ketintang)
                .description("Himpunan mahasiswa Teknik Informatika UNESA untuk kegiatan akademik dan teknologi.")
                .contact_info("@himati.unesa / himati@example.id")
        })
        .create()
        .await?;

    // Upcoming published (earlier)
    let upcoming_early = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(move |e, _| {
            e.title("Workshop Rust Dasar")
                .start_at(now.plus(2.days()))
                .end_at(now.plus(2.days()).plus(3.hours()))
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &upcoming_early)
        .free()
        .state(|t, _| t.quota(40))
        .create()
        .await?;

    // Upcoming closed (later) - should still appear in public organizer profile
    let upcoming_late = Event::factory()
        .for_(Event::organizer, &org)
        .closed()
        .state(move |e, _| {
            e.title("Bootcamp Jaringan Kampus")
                .start_at(now.plus(5.days()))
                .end_at(now.plus(5.days()).plus(4.hours()))
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &upcoming_late)
        .paid(25_000)
        .state(|t, _| t.quota(30))
        .create()
        .await?;

    // Past events: newer past vs older past (should be ordered start_at DESC)
    let past_recent = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(move |e, _| {
            e.title("Seminar Karier IT Kemarin")
                .start_at(now.minus(2.days()))
                .end_at(now.minus(2.days()).plus(2.hours()))
        })
        .create()
        .await?;
    let past_older = Event::factory()
        .for_(Event::organizer, &org)
        .closed()
        .state(move |e, _| {
            e.title("Kuliah Tamu Bulan Lalu")
                .start_at(now.minus(10.days()))
                .end_at(now.minus(10.days()).plus(2.hours()))
        })
        .create()
        .await?;

    // Must NOT leak Draft or Cancelled events
    Event::factory()
        .for_(Event::organizer, &org)
        .state(move |e, _| {
            e.status(EventStatus::Draft)
                .title("Draf Rahasia Panitia")
                .start_at(now.plus(3.days()))
                .end_at(now.plus(3.days()).plus(2.hours()))
        })
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &org)
        .cancelled()
        .state(move |e, _| {
            e.title("Acara Dibatalkan")
                .start_at(now.plus(4.days()))
                .end_at(now.plus(4.days()).plus(2.hours()))
        })
        .create()
        .await?;

    let page = app.get("/organizers/hima-ti-unesa").await.assert_ok().assert_inertia();
    assert_eq!(page.page().component, "Organizers/Show");

    page.equals("organizer.name", "HIMA Teknik Informatika UNESA")
        .equals("organizer.slug", "hima-ti-unesa")
        .equals("organizer.org_type", "hima")
        .equals("organizer.faculty", "FT")
        .equals("organizer.campus_location", "ketintang")
        .equals(
            "organizer.description",
            "Himpunan mahasiswa Teknik Informatika UNESA untuk kegiatan akademik dan teknologi.",
        )
        .equals("organizer.contact_info", "@himati.unesa / himati@example.id")
        .equals("is_suspended", false)
        .missing("organizer.user_id")
        .missing("organizer.reviewed_by")
        .missing("organizer.rejection_reason")
        .missing("organizer.reviewed_at");

    let upcoming_slugs = event_slugs(&page.page().props["upcoming_events"]);
    assert_eq!(
        upcoming_slugs,
        vec![upcoming_early.slug.clone(), upcoming_late.slug.clone()]
    );

    let past_slugs = event_slugs(&page.page().props["past_events"]);
    assert_eq!(past_slugs, vec![past_recent.slug.clone(), past_older.slug.clone()]);

    // Suspended organizer is still accessible with is_suspended = true
    let suspended_org = Organizer::factory()
        .suspended()
        .state(|o, _| o.name("Komunitas Suspended").slug("komunitas-suspended"))
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .state(move |e, _| {
            e.title("Agenda Suspended")
                .start_at(now.plus(1.days()))
                .end_at(now.plus(1.days()).plus(2.hours()))
        })
        .create()
        .await?;

    let suspended_page = app
        .get("/organizers/komunitas-suspended")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(suspended_page.page().component, "Organizers/Show");
    suspended_page
        .equals("is_suspended", true)
        .has_count("upcoming_events", 1);

    Ok(())
}

#[laravel::test]
async fn public_organizer_profile_returns_404_for_pending_rejected_or_missing(app: Application) -> laravel::Result<()> {
    let pending_org = Organizer::factory()
        .state(|o, _| o.slug("org-pending"))
        .create()
        .await?;
    let rejected_org = Organizer::factory()
        .rejected("Dokumen belum lengkap.")
        .state(|o, _| o.slug("org-rejected"))
        .create()
        .await?;

    app.get(format!("/organizers/{}", pending_org.slug))
        .await
        .assert_not_found();
    app.get(format!("/organizers/{}", rejected_org.slug))
        .await
        .assert_not_found();
    app.get("/organizers/tidak-ada-sama-sekali").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn event_calendar_ics_returns_valid_icalendar_for_published_and_closed_and_404_for_draft(
    app: Application,
) -> laravel::Result<()> {
    let approved_org = Organizer::factory()
        .approved()
        .state(|o, _| o.name("BEM Fakultas Teknik UNESA"))
        .create()
        .await?;

    let published_event = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(|e, _| {
            e.title("Seminar Teknologi, Cloud; dan AI")
                .slug("seminar-teknologi-cloud-ai")
                .summary("Belajar arsitektur sistem modern bersama mahasiswa.")
                .description("Baris satu acara.\nBaris dua: bawa laptop & KTM.")
                .campus_location(CampusLocation::Ketintang)
                .venue_name("Auditorium A1, Gedung Teknik")
        })
        .create()
        .await?;

    let res = app.get(format!("/events/{}/calendar.ics", published_event.slug)).await;
    res.assert_ok();

    let content_type = res.header("content-type").expect("content-type header must exist");
    assert!(
        content_type.starts_with("text/calendar"),
        "expected text/calendar content-type, got {content_type}"
    );
    let content_disposition = res
        .header("content-disposition")
        .expect("content-disposition header must exist");
    assert!(
        content_disposition.contains("seminar-teknologi-cloud-ai.ics"),
        "unexpected content-disposition: {content_disposition}"
    );

    let body = res.text();
    assert!(body.contains("\r\n"), "ICS must use CRLF line endings");
    for line in body.split("\r\n") {
        assert!(
            line.len() <= 75,
            "ICS line exceeds RFC 5545 75-octet limit ({} bytes): {line}",
            line.len()
        );
    }
    assert!(body.contains("BEGIN:VCALENDAR\r\n"));
    assert!(body.contains("VERSION:2.0\r\n"));
    assert!(body.contains("PRODID:-//Nesavent//Agenda Kampus UNESA//ID\r\n"));
    assert!(body.contains("CALSCALE:GREGORIAN\r\n"));
    assert!(body.contains("BEGIN:VEVENT\r\n"));
    assert!(body.contains(&format!("UID:event-{}@nesavent.id\r\n", published_event.id)));
    assert!(body.contains("DTSTAMP:"));
    assert!(body.contains(&format!(
        "DTSTART:{}\r\n",
        published_event.start_at.strftime("%Y%m%dT%H%M%SZ")
    )));
    assert!(body.contains(&format!(
        "DTEND:{}\r\n",
        published_event.end_at.strftime("%Y%m%dT%H%M%SZ")
    )));
    assert!(body.contains("SUMMARY:Seminar Teknologi\\, Cloud\\; dan AI\r\n"));
    assert!(body.contains("LOCATION:Auditorium A1\\, Gedung Teknik\\, Kampus 1 Ketintang (Surabaya)\r\n"));
    assert!(body.contains("DESCRIPTION:"));
    let unfolded = body.replace("\r\n ", "");
    let url_line = unfolded
        .lines()
        .find(|l| l.starts_with("URL:"))
        .expect("URL line must exist in ICS");
    assert!(
        url_line.starts_with("URL:http://") || url_line.starts_with("URL:https://"),
        "ICS URL must be absolute, got: {url_line}"
    );
    assert_eq!(
        url_line.matches("://").count(),
        1,
        "ICS URL must not duplicate scheme/origin: {url_line}"
    );
    assert!(body.contains("END:VEVENT\r\n"));
    assert!(body.ends_with("END:VCALENDAR\r\n"));
    assert!(!body.to_ascii_lowercase().contains("resmi unesa"));
    assert!(!body.contains('—'));
    assert!(!body.contains('–'));

    // Closed event should also allow calendar export
    let closed_event = Event::factory()
        .for_(Event::organizer, &approved_org)
        .closed()
        .state(|e, _| e.slug("event-tutup-kalender"))
        .create()
        .await?;
    app.get(format!("/events/{}/calendar.ics", closed_event.slug))
        .await
        .assert_ok();

    // Draft and Cancelled events must return 404
    let draft_event = Event::factory()
        .for_(Event::organizer, &approved_org)
        .state(|e, _| e.status(EventStatus::Draft).slug("event-draft-kalender"))
        .create()
        .await?;
    app.get(format!("/events/{}/calendar.ics", draft_event.slug))
        .await
        .assert_not_found();

    let cancelled_event = Event::factory()
        .for_(Event::organizer, &approved_org)
        .cancelled()
        .state(|e, _| e.slug("event-batal-kalender"))
        .create()
        .await?;
    app.get(format!("/events/{}/calendar.ics", cancelled_event.slug))
        .await
        .assert_not_found();

    // Pending/rejected organizer events must return 404
    let pending_org = Organizer::factory().create().await?;
    let pending_org_event = Event::factory()
        .for_(Event::organizer, &pending_org)
        .published()
        .state(|e, _| e.slug("event-org-pending-kalender"))
        .create()
        .await?;
    app.get(format!("/events/{}/calendar.ics", pending_org_event.slug))
        .await
        .assert_not_found();

    let rejected_org = Organizer::factory().rejected("Ditolak").create().await?;
    let rejected_org_event = Event::factory()
        .for_(Event::organizer, &rejected_org)
        .published()
        .state(|e, _| e.slug("event-org-rejected-kalender"))
        .create()
        .await?;
    app.get(format!("/events/{}/calendar.ics", rejected_org_event.slug))
        .await
        .assert_not_found();

    Ok(())
}
