use app::domain::unesa::{CampusLocation, EventStatus, Faculty, OrgType};
use app::models::{Certificate, Event, Order, Organizer, Ticket, TicketTier, User};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn organizer_slugs(props: &serde_json::Map<String, serde_json::Value>) -> Vec<String> {
    props["organizers"]
        .as_array()
        .expect("organizers prop must be an array")
        .iter()
        .map(|org| org["slug"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn calendar_slugs(props: &serde_json::Map<String, serde_json::Value>) -> Vec<String> {
    props["events"]
        .as_array()
        .expect("events prop must be an array")
        .iter()
        .map(|ev| ev["slug"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[laravel::test]
async fn public_organizer_directory_lists_only_approved_and_filters_by_campus_type_faculty_and_search(
    app: Application,
) -> laravel::Result<()> {
    let org_approved_ft = Organizer::factory()
        .approved()
        .state(|o, _| {
            o.name("HIMA Teknik Informatika UNESA")
                .slug("hima-ti-unesa")
                .org_type(OrgType::Hima)
                .faculty(Some(Faculty::FT))
                .campus_location(CampusLocation::Ketintang)
                .description("Komunitas riset dan pemrograman mahasiswa teknik.")
        })
        .create()
        .await?;

    let org_approved_fip = Organizer::factory()
        .approved()
        .state(|o, _| {
            o.name("UKM Tari Lidah Wetan")
                .slug("ukm-tari-lidah")
                .org_type(OrgType::Ukm)
                .faculty(Some(Faculty::FBS))
                .campus_location(CampusLocation::LidahWetan)
                .description("Unit kegiatan seni tari tradisional dan modern.")
        })
        .create()
        .await?;

    Organizer::factory()
        .state(|o, _| o.name("Org Pending").slug("org-pending"))
        .create()
        .await?;
    Organizer::factory()
        .rejected("Dokumen kurang lengkap")
        .state(|o, _| o.name("Org Rejected").slug("org-rejected"))
        .create()
        .await?;
    Organizer::factory()
        .suspended()
        .state(|o, _| o.name("Org Suspended").slug("org-suspended"))
        .create()
        .await?;

    Event::factory()
        .for_(Event::organizer, &org_approved_ft)
        .published()
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &org_approved_ft)
        .state(|e, _| e.status(EventStatus::Draft))
        .create()
        .await?;

    let all_page = app.get("/organizers").await.assert_ok().assert_inertia();
    assert_eq!(all_page.page().component, "Organizers/Index");
    assert_eq!(
        organizer_slugs(&all_page.page().props),
        vec![org_approved_ft.slug.clone(), org_approved_fip.slug.clone()]
    );
    all_page
        .equals("organizers.0.upcoming_event_count", 1)
        .equals("organizers.0.total_event_count", 1)
        .missing("organizers.0.user_id")
        .missing("organizers.0.reviewed_by")
        .missing("organizers.0.rejection_reason")
        .missing("organizers.0.reviewed_at");

    let by_campus = app
        .get("/organizers?campus=lidah_wetan")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(
        organizer_slugs(&by_campus.page().props),
        vec![org_approved_fip.slug.clone()]
    );

    let by_type = app.get("/organizers?org_type=hima").await.assert_ok().assert_inertia();
    assert_eq!(
        organizer_slugs(&by_type.page().props),
        vec![org_approved_ft.slug.clone()]
    );

    let by_faculty = app.get("/organizers?faculty=FT").await.assert_ok().assert_inertia();
    assert_eq!(
        organizer_slugs(&by_faculty.page().props),
        vec![org_approved_ft.slug.clone()]
    );

    let by_q = app.get("/organizers?q=tari").await.assert_ok().assert_inertia();
    assert_eq!(organizer_slugs(&by_q.page().props), vec![org_approved_fip.slug.clone()]);

    Ok(())
}

#[laravel::test]
async fn public_calendar_returns_month_events_and_filters_by_month_and_campus(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let approved_org = Organizer::factory().approved().create().await?;
    let suspended_org = Organizer::factory().suspended().create().await?;

    let jan_start: Timestamp = "2027-01-15T09:00:00+07:00".parse().expect("valid start timestamp");
    let jan_end: Timestamp = "2027-01-15T12:00:00+07:00".parse().expect("valid end timestamp");
    let feb_start: Timestamp = "2027-02-10T10:00:00+07:00".parse().expect("valid feb timestamp");
    let feb_end: Timestamp = "2027-02-10T13:00:00+07:00".parse().expect("valid feb end timestamp");

    let ev_jan_ketintang = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| {
            e.title("Seminar Januari Ketintang")
                .slug("seminar-jan-ketintang")
                .campus_location(CampusLocation::Ketintang)
                .start_at(jan_start)
                .end_at(jan_end)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_jan_ketintang)
        .free()
        .create()
        .await?;

    let ev_jan_magetan = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| {
            e.title("Festival PSDKU Magetan")
                .slug("festival-psdku-magetan")
                .campus_location(CampusLocation::Magetan)
                .start_at(jan_start)
                .end_at(jan_end)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_jan_magetan)
        .paid(20_000)
        .create()
        .await?;

    let ev_feb = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| {
            e.title("Workshop Februari")
                .slug("workshop-februari")
                .campus_location(CampusLocation::Ketintang)
                .start_at(feb_start)
                .end_at(feb_end)
        })
        .create()
        .await?;

    // Draft and suspended events must NOT appear on public calendar
    Event::factory()
        .for_(Event::organizer, &approved_org)
        .state(move |e, _| {
            e.status(EventStatus::Draft)
                .slug("draft-januari")
                .start_at(jan_start)
                .end_at(jan_end)
        })
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .state(move |e, _| e.slug("suspended-januari").start_at(jan_start).end_at(jan_end))
        .create()
        .await?;

    let jan_page = app.get("/calendar?month=2027-01").await.assert_ok().assert_inertia();
    assert_eq!(jan_page.page().component, "Events/Calendar");
    jan_page
        .equals("current_month", "2027-01")
        .equals("prev_month", "2026-12")
        .equals("next_month", "2027-02")
        .equals("year", 2027)
        .equals("month", 1)
        .equals("days_in_month", 31)
        .equals("first_weekday", 4)
        .has("today_iso");

    let jan_slugs = calendar_slugs(&jan_page.page().props);
    assert_eq!(jan_slugs.len(), 2);
    assert!(jan_slugs.contains(&ev_jan_ketintang.slug));
    assert!(jan_slugs.contains(&ev_jan_magetan.slug));

    let jan_magetan = app
        .get("/calendar?month=2027-01&campus=magetan")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(calendar_slugs(&jan_magetan.page().props), vec![ev_jan_magetan.slug]);

    let feb_page = app.get("/calendar?month=2027-02").await.assert_ok().assert_inertia();
    assert_eq!(calendar_slugs(&feb_page.page().props), vec![ev_feb.slug]);

    Ok(())
}

#[laravel::test]
async fn public_certificate_lookup_redirects_on_valid_code_and_shows_not_found_on_missing(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .create()
        .await?;
    let buyer = User::factory().unesa_student().create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .create()
        .await?;
    let ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::user, &buyer)
        .checked_in(owner.id)
        .create()
        .await?;
    let cert = Certificate::factory()
        .for_(Certificate::ticket, &ticket)
        .for_(Certificate::event, &event)
        .for_(Certificate::user, &buyer)
        .state(|c, _| c.certificate_code("NSV-CERT-2026-LOOK"))
        .create()
        .await?;

    let empty_page = app.get("/certificates").await.assert_ok().assert_inertia();
    assert_eq!(empty_page.page().component, "Certificates/Index");
    empty_page.equals("not_found", false).equals("searched_code", "");

    app.get("/certificates?code=nsv-cert-2026-look")
        .await
        .assert_found()
        .assert_redirect_to(format!("/certificates/{}", cert.certificate_code));

    let missing_page = app
        .get("/certificates?code=TIDAK-ADA-999")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(missing_page.page().component, "Certificates/Index");
    missing_page
        .equals("not_found", true)
        .equals("searched_code", "TIDAK-ADA-999");

    Ok(())
}

#[laravel::test]
async fn public_info_and_legal_pages_render_with_head_metadata(app: Application) -> laravel::Result<()> {
    let cases = [
        (
            "/buat-event",
            "Pages/ForOrganizers",
            "Untuk Panitia & Penyelenggara | Nesavent",
        ),
        ("/bantuan", "Pages/Help", "Bantuan & FAQ | Nesavent"),
        ("/tentang", "Pages/About", "Tentang Nesavent | Nesavent"),
        ("/privacy", "Pages/Privacy", "Kebijakan Privasi | Nesavent"),
        ("/terms", "Pages/Terms", "Syarat & Ketentuan | Nesavent"),
    ];

    for (path, component, expected_title) in cases {
        let res = app.get(path).await;
        res.assert_ok()
            .assert_head()
            .title(expected_title)
            .meta("og:title", expected_title)
            .meta("og:type", "website");
        let page = res.assert_inertia();
        assert_eq!(page.page().component, component);
    }

    Ok(())
}
