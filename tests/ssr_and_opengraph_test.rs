use app::models::{Certificate, Event, Order, Organizer, Ticket, TicketTier, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn catalog_and_event_detail_render_opengraph_and_twitter_head_tags(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.name("BEM Fakultas Teknik UNESA"))
        .create()
        .await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.title("Konferensi Inovasi Mahasiswa 2026")
                .slug("konferensi-inovasi-2026")
                .summary("Forum kolaborasi teknologi lintas fakultas di kampus Ketintang.")
                .poster_path(Some("posters/konferensi-2026.png".to_string()))
        })
        .create()
        .await?;

    let expected_title = "Konferensi Inovasi Mahasiswa 2026 | Nesavent";
    let expected_desc = "Forum kolaborasi teknologi lintas fakultas di kampus Ketintang.";
    let expected_image = format!(
        "{}/storage/posters/konferensi-2026.png",
        laravel::config().app.url.trim_end_matches('/')
    );

    // Dedicated Beranda homepage renders Beranda title, OG defaults, and featured banner poster
    app.get("/")
        .await
        .assert_ok()
        .assert_head()
        .title("Beranda | Nesavent")
        .meta("og:title", "Beranda | Nesavent")
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image")
        .meta("og:image", &expected_image);

    // Full catalog page (/events) renders catalog title and OpenGraph defaults
    app.get("/events")
        .await
        .assert_ok()
        .assert_head()
        .title("Katalog Event Kampus | Nesavent")
        .meta("og:title", "Katalog Event Kampus | Nesavent")
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image");

    // Non-Inertia initial HTML renders server <meta> tags directly inside <head>
    let initial_response = app.get(format!("/events/{}", event.slug)).await;
    initial_response
        .assert_ok()
        .assert_head()
        .title(expected_title)
        .meta("og:title", expected_title)
        .meta("og:description", expected_desc)
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image")
        .meta("og:image", &expected_image);

    let html = initial_response.text();
    assert!(
        html.contains(r#"<meta data-inertia="og:title" property="og:title""#)
            || html.contains(r#"<meta property="og:title""#),
        "initial HTML must include og:title meta tag in <head>: {html}"
    );
    assert!(
        html.contains(r#"property="og:image""#) && html.contains("/storage/posters/konferensi-2026.png"),
        "initial HTML must include og:image ending with /storage/posters/konferensi-2026.png"
    );

    // Inertia XHR visit (carrying the active asset version) carries the head metadata prop
    let asset_version = initial_response.assert_inertia().page().version.clone();
    app.get(format!("/events/{}", event.slug))
        .header("x-inertia", "true")
        .header("x-inertia-version", asset_version)
        .await
        .assert_ok()
        .assert_head()
        .title(expected_title)
        .meta("og:title", expected_title)
        .meta("og:description", expected_desc)
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image")
        .meta("og:image", &expected_image);

    Ok(())
}

#[laravel::test]
async fn organizer_profile_renders_opengraph_head_tags(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| {
            o.name("HIMA Informatika UNESA")
                .slug("hima-informatika-unesa")
                .description("Himpunan mahasiswa jurusan teknik informatika kampus Ketintang.")
        })
        .create()
        .await?;

    let expected_title = format!("{} | Nesavent", org.name);
    let expected_desc = "Himpunan mahasiswa jurusan teknik informatika kampus Ketintang.";

    app.get(format!("/organizers/{}", org.slug))
        .await
        .assert_ok()
        .assert_head()
        .title(&expected_title)
        .meta("og:title", &expected_title)
        .meta("og:description", expected_desc)
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image");

    Ok(())
}

#[laravel::test]
async fn certificate_verification_renders_opengraph_head_tags(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.name("UKM Riset UNESA"))
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.title("Sekolah Riset Mahasiswa"))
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
        .state(|c, _| {
            c.certificate_code("NSV-CERT-2026-HEAD")
                .recipient_name("Siti Rahmawati")
        })
        .create()
        .await?;

    let expected_title = "Verifikasi Sertifikat NSV-CERT-2026-HEAD | Nesavent";

    let resp = app.get(format!("/certificates/{}", cert.certificate_code)).await;
    resp.assert_ok()
        .assert_head()
        .title(expected_title)
        .meta("og:title", expected_title)
        .meta("og:type", "website")
        .meta("og:site_name", "Nesavent")
        .meta("twitter:card", "summary_large_image")
        .has("og:description");

    let html = resp.text();
    assert!(
        html.contains("Siti Rahmawati") && html.contains("Sekolah Riset Mahasiswa"),
        "certificate verification head description should mention recipient and event"
    );

    Ok(())
}

#[laravel::test]
async fn event_detail_and_order_pay_provide_hydration_safe_server_now_ts(app: Application) -> laravel::Result<()> {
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
        .paid(25_000)
        .create()
        .await?;
    let buyer = User::factory().unesa_student().create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .create()
        .await?;

    let before_ts = laravel::now().timestamp().as_second();

    app.get(format!("/events/{}", event.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("server_now_ts", move |ts: i64| (ts - before_ts).abs() <= 5);

    let pay_before_ts = laravel::now().timestamp().as_second();
    app.get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("server_now_ts", move |ts: i64| (ts - pay_before_ts).abs() <= 5);

    Ok(())
}
