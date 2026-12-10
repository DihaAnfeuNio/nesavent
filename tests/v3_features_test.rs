use app::domain::unesa::{EventStatus, OrganizerMemberRole, PaymentMethod};
use app::models::{
    Event, EventAnnouncement, EventBookmark, Order, Organizer, OrganizerMember, Ticket, TicketTier, User,
};
use laravel::http::client::Attachment;
use laravel::mail::Message;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel::{mail, storage};

fn sample_a4_baseline_jpeg_bytes() -> Vec<u8> {
    vec![
        0xFF, 0xD8, // SOI
        0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00,
        // SOF0: length=17, precision=8, height=1190 (0x04A6), width=1684 (0x0694), components=3
        0xFF, 0xC0, 0x00, 0x11, 0x08, 0x04, 0xA6, 0x06, 0x94, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11,
        0x01, // SOS + minimal payload + EOI
        0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x00, 0xFF, 0xD9,
    ]
}

fn assert_inertia_props(
    res: &laravel::testing::TestResponse,
    expected_component: &str,
    check: impl FnOnce(&serde_json::Map<String, serde_json::Value>),
) {
    let page = res.assert_ok().assert_inertia();
    assert_eq!(page.page().component, expected_component);
    check(&page.page().props);
}

#[laravel::test]
async fn v3_catalog_sort_and_pagination_work(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let now = laravel::now();
    let mut created_slugs = Vec::new();
    for idx in 1..=12i64 {
        let start_at = now.plus((13 - idx).days());
        let end_at = start_at.plus(2.hours());
        let ev = Event::factory()
            .for_(Event::organizer, &org)
            .published()
            .state(move |e, _| {
                e.title(format!("Event Kampus V3 #{idx:02}"))
                    .slug(format!("event-v3-{idx:02}"))
                    .start_at(start_at.clone())
                    .end_at(end_at.clone())
            })
            .create()
            .await?;
        let price = if idx == 12 { 0 } else { idx * 10_000 };
        TicketTier::factory()
            .for_(TicketTier::event, &ev)
            .state(move |t, _| t.price_idr(price).quota(30))
            .create()
            .await?;
        created_slugs.push(ev.slug);
    }

    // Page 1 returns 9 items and metadata total=12, last_page=2
    let p1 = app.get("/events?sort=soonest&page=1").await;
    assert_inertia_props(&p1, "Events/Index", |props| {
        let items = props["events"].as_array().expect("events array");
        assert_eq!(items.len(), 9);
        assert_eq!(props["pagination"]["current_page"], 1);
        assert_eq!(props["pagination"]["last_page"], 2);
        assert_eq!(props["pagination"]["per_page"], 9);
        assert_eq!(props["pagination"]["total"], 12);
        // event-v3-12 starts soonest (+1 day)
        assert_eq!(items[0]["slug"], "event-v3-12");
    });

    // Page 2 returns remaining 3 items
    let p2 = app.get("/events?sort=soonest&page=2").await;
    assert_inertia_props(&p2, "Events/Index", |props| {
        let items = props["events"].as_array().expect("events array");
        assert_eq!(items.len(), 3);
        assert_eq!(props["pagination"]["current_page"], 2);
    });

    // sort=newest orders by descending event.id
    let newest = app.get("/events?sort=newest").await;
    assert_inertia_props(&newest, "Events/Index", |props| {
        let items = props["events"].as_array().expect("events array");
        assert_eq!(items[0]["slug"], created_slugs[11]);
    });

    // sort=price_asc & sort=free_first prioritize free tier (event-v3-12)
    let price_asc = app.get("/events?sort=price_asc").await;
    assert_inertia_props(&price_asc, "Events/Index", |props| {
        let items = props["events"].as_array().expect("events array");
        assert_eq!(items[0]["slug"], "event-v3-12");
        assert_eq!(items[1]["slug"], "event-v3-01");
    });

    let free_first = app.get("/events?sort=free_first").await;
    assert_inertia_props(&free_first, "Events/Index", |props| {
        let items = props["events"].as_array().expect("events array");
        assert_eq!(items[0]["slug"], "event-v3-12");
    });

    Ok(())
}

#[laravel::test]
async fn v3_event_bookmark_toggle_and_saved_page_work(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.slug("seminar-bookmark-unesa"))
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .create()
        .await?;

    let student = User::factory().unesa_student().create().await?;

    // Guest is redirected to /login
    app.get("/saved").await.assert_redirect_to("/login");
    app.post(format!("/events/{}/bookmark", event.slug))
        .await
        .assert_redirect_to("/login");

    // Toggle on
    app.post(format!("/events/{}/bookmark", event.slug))
        .acting_as(&student)
        .await
        .assert_redirect();

    assert!(
        EventBookmark::query()
            .filter(EventBookmark::user_id.eq(student.id) & EventBookmark::event_id.eq(event.id))
            .exists()
            .await?
    );

    let saved_res = app.get("/saved").acting_as(&student).await;
    assert_inertia_props(&saved_res, "Saved/Index", |props| {
        let items = props["events"].as_array().expect("saved events array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["slug"], event.slug);
    });

    let detail_bookmarked = app.get(format!("/events/{}", event.slug)).acting_as(&student).await;
    assert_inertia_props(&detail_bookmarked, "Events/Show", |props| {
        assert_eq!(props["is_bookmarked"], true);
    });

    // Toggle off
    app.post(format!("/events/{}/bookmark", event.slug))
        .acting_as(&student)
        .await
        .assert_redirect();

    assert!(
        !EventBookmark::query()
            .filter(EventBookmark::user_id.eq(student.id) & EventBookmark::event_id.eq(event.id))
            .exists()
            .await?
    );

    let saved_after = app.get("/saved").acting_as(&student).await;
    assert_inertia_props(&saved_after, "Saved/Index", |props| {
        let items = props["events"].as_array().expect("saved events array");
        assert!(items.is_empty());
    });

    Ok(())
}

#[laravel::test]
async fn v3_custom_checkout_fields_validation_persistence_and_csv_export_work(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let start_at = laravel::now().plus(4.days()).timestamp().to_string();
    let end_at = laravel::now().plus(4.days()).plus(3.hours()).timestamp().to_string();
    let fields_json = serde_json::json!([
        { "key": "asal_institusi", "label": "Asal Institusi", "field_type": "text", "required": true, "options": [] },
        { "key": "ukuran_kaus", "label": "Ukuran Kaus", "field_type": "select", "required": true, "options": ["S", "M", "L"] },
        { "key": "setuju_aturan", "label": "Setuju Tata Tertib", "field_type": "checkbox", "required": false, "options": [] }
    ])
    .to_string();

    app.post("/organizer/events")
        .acting_as(&owner)
        .form([
            ("title", "Hackathon Mahasiswa UNESA"),
            ("summary", "Kompetisi pengembangan perangkat lunak mahasiswa UNESA."),
            ("description", "Hackathon lintas fakultas selama 24 jam di Ketintang."),
            ("category", "kompetisi_lomba"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Gedung A10 Teknik Informatika"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
            ("custom_fields_json", fields_json.as_str()),
        ])
        .await
        .assert_redirect();

    let mut event = Event::first_where(Event::organizer_id.eq(org.id))
        .await?
        .expect("event must be created");
    laravel::model::update!(event {
        status: EventStatus::Published,
    })
    .await?;

    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(50))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;

    // Missing required custom field fails validation (422)
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{
                "name": "Nadia Putri",
                "nim": "23051204011",
                "custom_answers": { "asal_institusi": "", "ukuran_kaus": "M" }
            }]
        }))
        .await
        .assert_unprocessable();

    // Disallowed select option fails validation (422)
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{
                "name": "Nadia Putri",
                "nim": "23051204011",
                "custom_answers": { "asal_institusi": "UNESA", "ukuran_kaus": "XXXL" }
            }]
        }))
        .await
        .assert_unprocessable();

    // Valid checkout persists custom_answers on issued ticket & exports in CSV
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{
                "name": "Nadia Putri",
                "nim": "23051204011",
                "custom_answers": {
                    "asal_institusi": "Universitas Negeri Surabaya",
                    "ukuran_kaus": "M",
                    "setuju_aturan": "Ya"
                }
            }]
        }))
        .await
        .assert_redirect_to("/tickets");

    let ticket = Ticket::first_where(Ticket::event_id.eq(event.id))
        .await?
        .expect("ticket must be issued");
    let answers_json = ticket
        .custom_answers_json
        .expect("ticket custom_answers_json must be saved");
    assert!(answers_json.contains("Universitas Negeri Surabaya"));
    assert!(answers_json.contains("\"M\""));

    let csv_res = app
        .get(format!("/organizer/events/{}/attendees/export?format=csv", event.slug))
        .acting_as(&owner)
        .await;
    csv_res.assert_ok();
    let csv_text = csv_res.text();
    assert!(csv_text.contains("asal_institusi,ukuran_kaus,setuju_aturan"));
    assert!(csv_text.contains("Universitas Negeri Surabaya,M,Ya"));

    Ok(())
}

#[laravel::test]
async fn v3_broadcast_announcement_emails_valid_ticket_holders_and_forbids_scanner(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let scanner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: scanner.id,
        role: OrganizerMemberRole::ScannerStaff,
        invited_by: Some(owner.id),
    })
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

    let buyer_valid_1 = User::factory().create().await?;
    let buyer_valid_2 = User::factory().create().await?;
    let buyer_cancelled = User::factory().create().await?;

    for (buyer, cancelled) in [
        (&buyer_valid_1, false),
        (&buyer_valid_2, false),
        (&buyer_cancelled, true),
    ] {
        let ord = Order::factory()
            .for_(Order::user, buyer)
            .for_(Order::event, &event)
            .for_(Order::ticket_tier, &tier)
            .free()
            .create()
            .await?;
        let builder = Ticket::factory()
            .for_(Ticket::order, &ord)
            .for_(Ticket::event, &event)
            .for_(Ticket::ticket_tier, &tier)
            .for_(Ticket::user, buyer);
        let builder = if cancelled { builder.cancelled() } else { builder };
        builder.create().await?;
    }

    // scanner_staff cannot send announcements
    app.post(format!("/organizer/events/{}/announcements", event.slug))
        .acting_as(&scanner)
        .form([
            ("subject", "Pindah Ruangan"),
            ("body", "Acara dipindah ke Auditorium Utama."),
        ])
        .await
        .assert_forbidden();

    // Owner broadcasts announcement under mail::fake()
    {
        let mail = mail::fake();
        app.post(format!("/organizer/events/{}/announcements", event.slug))
            .acting_as(&owner)
            .form([
                ("subject", "Pembaruan Lokasi Registrasi"),
                ("body", "Registrasi ulang dibuka pukul 07.30 WIB di lobi utama."),
            ])
            .await
            .assert_redirect();

        mail.assert_sent_times::<Message>(2);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&buyer_valid_1.email)
                && text.contains("Registrasi ulang dibuka pukul 07.30 WIB")
                && !text.contains('—')
        });
        mail.assert_sent_where::<Message>(|m| m.has_to(&buyer_valid_2.email));
    }

    let stored = EventAnnouncement::first_where(EventAnnouncement::event_id.eq(event.id))
        .await?
        .expect("announcement record must be saved");
    assert_eq!(stored.subject, "Pembaruan Lokasi Registrasi");
    assert_eq!(stored.recipient_count, 2);
    assert!(stored.sent_at.is_some());

    Ok(())
}

#[laravel::test]
async fn v3_custom_certificate_jpeg_background_upload_serving_and_pdf_embedding_work(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let mut event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.slug("seminar-cert-bg-v3"))
        .create()
        .await?;

    let start_at = event.start_at.to_string();
    let end_at = event.end_at.to_string();

    app.patch(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .attach(
            "certificate_bg",
            Attachment::from_data(sample_a4_baseline_jpeg_bytes(), "template-a4.jpg"),
        )
        .form([
            ("title", event.title.as_str()),
            ("summary", event.summary.as_str()),
            ("description", event.description.as_str()),
            ("category", event.category.as_str()),
            ("campus_location", event.campus_location.as_str()),
            ("faculty", event.faculty.as_str()),
            ("venue_name", event.venue_name.as_str()),
            ("audience_type", event.audience_type.as_str()),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
            ("certificate_enabled", "true"),
        ])
        .await
        .assert_redirect();

    event = Event::find_or_fail(event.id).await?;
    assert!(event.certificate_enabled);
    let bg_path = event
        .certificate_bg_path
        .clone()
        .expect("certificate_bg_path must be stored");
    assert!(bg_path.starts_with("certificates/"));
    assert!(bg_path.ends_with(".jpg"));
    disk.assert_exists(&bg_path).await;

    let filename = bg_path.trim_start_matches("certificates/");
    let bg_res = app.get(format!("/storage/certificates/{filename}")).await;
    bg_res.assert_ok();
    assert_eq!(bg_res.header("content-type"), Some("image/jpeg"));
    app.get("/storage/certificates/..%2F..%2F.env").await.assert_not_found();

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
        .free()
        .create()
        .await?;
    let ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .checked_in(owner.id)
        .state(|t, _| t.attendee_name("Raka Pratama").ticket_code("NSV-BGV3-0001"))
        .create()
        .await?;

    let pdf_res = app
        .get(format!("/tickets/{}/certificate.pdf", ticket.id))
        .acting_as(&buyer)
        .await;
    pdf_res.assert_ok();
    assert_eq!(pdf_res.header("content-type"), Some("application/pdf"));

    let pdf_text = pdf_res.text();
    assert!(pdf_text.starts_with("%PDF-"));
    assert!(pdf_text.contains("/DCTDecode"));
    assert!(pdf_text.contains("/Im1"));
    assert!(pdf_text.contains("/GS1"));
    assert!(pdf_text.contains("%%EOF"));

    Ok(())
}

#[laravel::test]
async fn v3_organizer_analytics_computes_accurate_totals_tiers_and_checkin_rate(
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
        .state(|t, _| {
            t.name("Reguler Berbayar")
                .price_idr(50_000)
                .quota(20)
                .sold_count(2)
                .reserved_count(1)
        })
        .create()
        .await?;

    let buyer1 = User::factory().create().await?;
    let buyer2 = User::factory().create().await?;

    let paid_order = Order::factory()
        .for_(Order::user, &buyer1)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| {
            o.quantity(2)
                .unit_price_idr(50_000)
                .discount_idr(10_000)
                .total_idr(90_000)
        })
        .create()
        .await?;

    Order::factory()
        .for_(Order::user, &buyer2)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| {
            o.quantity(1)
                .unit_price_idr(50_000)
                .total_idr(50_000)
                .payment_method(PaymentMethod::SimulatedQris)
        })
        .create()
        .await?;

    Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer1)
        .checked_in(owner.id)
        .create()
        .await?;
    Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer1)
        .create()
        .await?;

    let res = app
        .get(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    assert_inertia_props(&res, "Organizer/Events/Show", |props| {
        let analytics = &props["analytics"];
        assert_eq!(analytics["total_quota"], 20);
        assert_eq!(analytics["total_sold"], 2);
        assert_eq!(analytics["total_reserved"], 1);
        assert_eq!(analytics["total_checked_in"], 1);
        assert_eq!(analytics["checkin_rate_pct"], 50);
        assert_eq!(analytics["total_revenue_idr"], 90_000);
        assert_eq!(analytics["total_discount_idr"], 10_000);
        assert_eq!(analytics["unique_buyers"], 1);
        assert_eq!(analytics["tier_breakdown"].as_array().expect("tier breakdown").len(), 1);
        assert!(!analytics["daily_sales"].as_array().expect("daily sales").is_empty());
    });

    Ok(())
}

#[laravel::test]
async fn v3_seo_robots_and_sitemap_work(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.slug("ukm-seo-unesa"))
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.slug("event-publik-seo"))
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &org)
        .state(|e, _| e.status(EventStatus::Draft).slug("event-draf-rahasia"))
        .create()
        .await?;

    let robots = app.get("/robots.txt").await;
    robots.assert_ok();
    assert!(
        robots
            .header("content-type")
            .unwrap_or_default()
            .starts_with("text/plain")
    );
    let robots_text = robots.text();
    assert!(robots_text.contains("Disallow: /organizer"));
    assert!(robots_text.contains("Sitemap:"));

    let sitemap = app.get("/sitemap.xml").await;
    sitemap.assert_ok();
    assert!(
        sitemap
            .header("content-type")
            .unwrap_or_default()
            .starts_with("application/xml")
    );
    let xml = sitemap.text();
    assert!(xml.contains("/events/event-publik-seo"));
    assert!(xml.contains("/organizers/ukm-seo-unesa"));
    assert!(!xml.contains("event-draf-rahasia"));

    Ok(())
}
