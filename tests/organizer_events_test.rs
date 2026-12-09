use app::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrderStatus, TicketStatus,
};
use app::models::{Event, Order, Organizer, Ticket, TicketTier, User};
use app::services::event_lifecycle::{
    LifecycleError, UpdateTierParams, delete_event, delete_ticket_tier, transition_event_status, update_ticket_tier,
};
use app::services::sqlite_tx::with_immediate_tx;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

fn sample_png_bytes() -> Vec<u8> {
    // Valid 1x1 transparent PNG
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D,
        0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

fn sample_jpg_bytes() -> Vec<u8> {
    vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xD9,
    ]
}

fn sample_webp_bytes() -> Vec<u8> {
    vec![
        b'R', b'I', b'F', b'F', 0x1A, 0x00, 0x00, 0x00, b'W', b'E', b'B', b'P', b'V', b'P', b'8', b' ', 0x0E, 0x00,
        0x00, 0x00, 0x30, 0x01, 0x00, 0x9D, 0x01, 0x2A, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
}

#[laravel::test]
async fn organizer_events_approved_organizer_crud_tiers_and_status_lifecycle_work(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let organizer = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    // Unapproved/pending organizer accessing /organizer redirects to /organizer/apply
    let pending_user = User::factory().unesa_student().create().await?;
    Organizer::factory()
        .for_(Organizer::user, &pending_user)
        .create()
        .await?;
    app.get("/organizer")
        .acting_as(&pending_user)
        .await
        .assert_redirect_to("/organizer/apply");

    // Approved organizer views dashboard & create form
    let dash = app
        .get("/organizer")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(dash.page().component, "Organizer/Dashboard");
    dash.equals("is_suspended", false).equals("organizer.id", organizer.id);

    let create_page = app
        .get("/organizer/events/create")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(create_page.page().component, "Organizer/Events/Form");
    create_page
        .equals("event", serde_json::Value::Null)
        .has("options.campuses");

    let start_at = laravel::now().plus(7.days()).timestamp().to_string();
    let end_at = laravel::now().plus(7.days()).plus(4.hours()).timestamp().to_string();

    // Create draft event via HTTP
    let create_resp = app
        .post("/organizer/events")
        .acting_as(&owner)
        .form([
            ("title", "Seminar Nasional Teknologi Kampus UNESA 2026"),
            (
                "summary",
                "Seminar inovasi AI dan rekayasa perangkat lunak untuk mahasiswa UNESA.",
            ),
            (
                "description",
                "Acara tahunan BEM FT UNESA menghadirkan praktisi industri teknologi dan dosen tamu.",
            ),
            ("category", "seminar_workshop"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Auditorium Gedung A10 FT UNESA Ketintang"),
            ("audience_type", "unesa_only"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await;
    create_resp.assert_redirect();

    let created = Event::first_where(Event::organizer_id.eq(organizer.id))
        .await?
        .expect("event must be created");
    assert_eq!(created.status, EventStatus::Draft);
    assert_eq!(created.campus_location, CampusLocation::Ketintang);
    assert_eq!(created.faculty, Faculty::FT);
    assert_eq!(created.audience_type, AudienceType::UnesaOnly);
    assert_eq!(created.category, EventCategory::SeminarWorkshop);

    // Add multi-tier tickets: Gratis 0, Presale 25000, VIP 75000
    for (name, price, quota, max_per_order, sort_order) in [
        ("Gratis Mahasiswa", "0", "100", "2", "1"),
        ("Presale", "25000", "50", "4", "2"),
        ("VIP", "75000", "20", "2", "3"),
    ] {
        app.post(format!("/organizer/events/{}/tiers", created.slug))
            .acting_as(&owner)
            .form([
                ("name", name),
                ("description", "Akses penuh sesi seminar dan e-sertifikat"),
                ("price_idr", price),
                ("quota", quota),
                ("max_per_order", max_per_order),
                ("is_active", "true"),
                ("sort_order", sort_order),
            ])
            .await
            .assert_redirect_to(format!("/organizer/events/{}", created.slug));
    }

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(created.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;
    assert_eq!(tiers.len(), 3);
    assert_eq!(tiers[0].price_idr, 0);
    assert_eq!(tiers[1].price_idr, 25_000);
    assert_eq!(tiers[2].price_idr, 75_000);

    // Publish (draft -> published), close (published -> closed), reopen (closed -> published)
    app.post(format!("/organizer/events/{}/status", created.slug))
        .acting_as(&owner)
        .json(json!({ "status": "published" }))
        .await
        .assert_redirect();
    assert_eq!(Event::find_or_fail(created.id).await?.status, EventStatus::Published);

    app.post(format!("/organizer/events/{}/status", created.slug))
        .acting_as(&owner)
        .json(json!({ "status": "closed" }))
        .await
        .assert_redirect();
    assert_eq!(Event::find_or_fail(created.id).await?.status, EventStatus::Closed);

    app.post(format!("/organizer/events/{}/status", created.slug))
        .acting_as(&owner)
        .json(json!({ "status": "published" }))
        .await
        .assert_redirect();
    assert_eq!(Event::find_or_fail(created.id).await?.status, EventStatus::Published);

    // Organizer show & edit pages render cleanly
    let show_page = app
        .get(format!("/organizer/events/{}", created.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(show_page.page().component, "Organizer/Events/Show");
    show_page
        .has_count("event.ticket_tiers", 3)
        .equals("is_suspended", false);

    let edit_page = app
        .get(format!("/organizer/events/{}/edit", created.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(edit_page.page().component, "Organizer/Events/Form");

    app.patch(format!("/organizer/events/{}", created.slug))
        .acting_as(&owner)
        .form([
            ("title", "Seminar Nasional Teknologi Kampus UNESA 2026 (Edisi Khusus)"),
            ("summary", "Pembaruan ringkasan acara seminar FT UNESA."),
            (
                "description",
                "Detail terbaru lokasi dan susunan pembicara seminar FT UNESA.",
            ),
            ("category", "seminar_workshop"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Gedung Rektorat UNESA"),
            ("audience_type", "unesa_only"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();
    assert_eq!(
        Event::find_or_fail(created.id).await?.venue_name,
        "Gedung Rektorat UNESA"
    );

    Ok(())
}

#[laravel::test]
async fn organizer_events_isolates_other_organizers_and_enforces_suspended_read_only(
    app: Application,
) -> laravel::Result<()> {
    let owner_a = User::factory().unesa_student().create().await?;
    let org_a = Organizer::factory()
        .for_(Organizer::user, &owner_a)
        .approved()
        .create()
        .await?;
    let event_a = Event::factory()
        .for_(Event::organizer, &org_a)
        .published()
        .create()
        .await?;
    let tier_a = TicketTier::factory().for_(TicketTier::event, &event_a).create().await?;

    let owner_b = User::factory().unesa_student().create().await?;
    let _org_b = Organizer::factory()
        .for_(Organizer::user, &owner_b)
        .approved()
        .create()
        .await?;

    // Organizer B gets 403 when viewing/editing/closing/mutating Organizer A's event or tiers
    app.get(format!("/organizer/events/{}", event_a.slug))
        .acting_as(&owner_b)
        .await
        .assert_forbidden();
    app.get(format!("/organizer/events/{}/edit", event_a.slug))
        .acting_as(&owner_b)
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/events/{}", event_a.slug))
        .acting_as(&owner_b)
        .json(json!({ "title": "Dibajak" }))
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/status", event_a.slug))
        .acting_as(&owner_b)
        .json(json!({ "status": "closed" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/events/{}", event_a.slug))
        .acting_as(&owner_b)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/tiers", event_a.slug))
        .acting_as(&owner_b)
        .json(json!({ "name": "Ilegal", "price_idr": 0, "quota": 10 }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/events/{}/tiers/{}", event_a.slug, tier_a.id))
        .acting_as(&owner_b)
        .json(json!({ "name": "Ilegal", "price_idr": 0, "quota": 10 }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/events/{}/tiers/{}", event_a.slug, tier_a.id))
        .acting_as(&owner_b)
        .await
        .assert_forbidden();

    // Suspended organizer can GET /organizer (read-only) with is_suspended = true, and GET own event
    let suspended_user = User::factory().unesa_student().create().await?;
    let suspended_org = Organizer::factory()
        .for_(Organizer::user, &suspended_user)
        .suspended()
        .create()
        .await?;
    let suspended_event = Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .create()
        .await?;
    let suspended_tier = TicketTier::factory()
        .for_(TicketTier::event, &suspended_event)
        .create()
        .await?;

    let dash = app
        .get("/organizer")
        .acting_as(&suspended_user)
        .await
        .assert_ok()
        .assert_inertia();
    dash.equals("is_suspended", true);

    app.get(format!("/organizer/events/{}", suspended_event.slug))
        .acting_as(&suspended_user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_suspended", true);

    // Suspended organizer gets 403 on all event and tier mutations (create, edit, status, delete)
    app.get("/organizer/events/create")
        .acting_as(&suspended_user)
        .await
        .assert_forbidden();
    app.post("/organizer/events")
        .acting_as(&suspended_user)
        .json(json!({ "title": "Event Baru" }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/events/{}", suspended_event.slug))
        .acting_as(&suspended_user)
        .json(json!({ "title": "Diubah" }))
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/status", suspended_event.slug))
        .acting_as(&suspended_user)
        .json(json!({ "status": "closed" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/events/{}", suspended_event.slug))
        .acting_as(&suspended_user)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/tiers", suspended_event.slug))
        .acting_as(&suspended_user)
        .json(json!({ "name": "Baru", "price_idr": 0, "quota": 10 }))
        .await
        .assert_forbidden();
    app.patch(format!(
        "/organizer/events/{}/tiers/{}",
        suspended_event.slug, suspended_tier.id
    ))
    .acting_as(&suspended_user)
    .json(json!({ "name": "Ubah", "price_idr": 0, "quota": 10 }))
    .await
    .assert_forbidden();
    app.delete(format!(
        "/organizer/events/{}/tiers/{}",
        suspended_event.slug, suspended_tier.id
    ))
    .acting_as(&suspended_user)
    .await
    .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn organizer_events_tier_quota_and_delete_guards_and_draft_deletion_work(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let published_event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;

    let used_tier = TicketTier::factory()
        .for_(TicketTier::event, &published_event)
        .state(|t, _| t.quota(10).sold_count(3).reserved_count(2))
        .create()
        .await?;
    let unused_tier = TicketTier::factory()
        .for_(TicketTier::event, &published_event)
        .state(|t, _| t.quota(20).sold_count(0).reserved_count(0))
        .create()
        .await?;

    // Lowering quota below sold_count + reserved_count (3 + 2 = 5) returns 422
    app.patch(format!(
        "/organizer/events/{}/tiers/{}",
        published_event.slug, used_tier.id
    ))
    .acting_as(&owner)
    .json(json!({
        "name": used_tier.name,
        "price_idr": used_tier.price_idr,
        "quota": 4,
        "max_per_order": 4,
        "is_active": true,
        "sort_order": 0,
    }))
    .await
    .assert_unprocessable()
    .assert_invalid(&["quota"]);

    // Raising or keeping quota >= 5 succeeds
    app.patch(format!(
        "/organizer/events/{}/tiers/{}",
        published_event.slug, used_tier.id
    ))
    .acting_as(&owner)
    .json(json!({
        "name": "Presale Diperbarui",
        "price_idr": 30000,
        "quota": 5,
        "max_per_order": 3,
        "is_active": true,
        "sort_order": 1,
    }))
    .await
    .assert_redirect();
    assert_eq!(TicketTier::find_or_fail(used_tier.id).await?.quota, 5);

    // Service unit check for lower quota failure
    let err = update_ticket_tier(
        &published_event,
        used_tier.id,
        UpdateTierParams {
            name: "Presale".to_string(),
            description: None,
            price_idr: 30_000,
            quota: 4,
            max_per_order: 3,
            sales_start_at: None,
            sales_end_at: None,
            is_active: true,
            sort_order: 1,
        },
        None,
    )
    .await
    .expect_err("lowering quota below sold+reserved must fail");
    assert!(matches!(err, LifecycleError::Validation { .. }));

    // Deleting tier with sold_count + reserved_count > 0 returns 422
    app.delete(format!(
        "/organizer/events/{}/tiers/{}",
        published_event.slug, used_tier.id
    ))
    .acting_as(&owner)
    .header("accept", "application/json")
    .await
    .assert_unprocessable();
    assert!(matches!(
        delete_ticket_tier(&published_event, used_tier.id).await,
        Err(LifecycleError::Validation { .. })
    ));

    // Deleting unused tier succeeds
    app.delete(format!(
        "/organizer/events/{}/tiers/{}",
        published_event.slug, unused_tier.id
    ))
    .acting_as(&owner)
    .await
    .assert_redirect();
    app.assert_model_missing(&unused_tier).await;

    // Hard-deleting a published event (or event with orders) returns 422
    let buyer = User::factory().unesa_student().create().await?;
    let draft_with_order = Event::factory().for_(Event::organizer, &org).create().await?;
    let draft_tier = TicketTier::factory()
        .for_(TicketTier::event, &draft_with_order)
        .create()
        .await?;
    Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &draft_with_order)
        .for_(Order::ticket_tier, &draft_tier)
        .create()
        .await?;

    app.delete(format!("/organizer/events/{}", published_event.slug))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
    app.delete(format!("/organizer/events/{}", draft_with_order.slug))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
    assert!(matches!(
        delete_event(&draft_with_order).await,
        Err(LifecycleError::Validation { .. })
    ));

    // Hard-deleting a draft event with zero orders succeeds
    let clean_draft = Event::factory().for_(Event::organizer, &org).create().await?;
    TicketTier::factory()
        .for_(TicketTier::event, &clean_draft)
        .create()
        .await?;
    app.delete(format!("/organizer/events/{}", clean_draft.slug))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/organizer");
    app.assert_model_missing(&clean_draft).await;

    Ok(())
}

#[laravel::test]
async fn organizer_events_cancellation_cascade_is_atomic_and_final(app: Application) -> laravel::Result<()> {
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
        .state(|t, _| t.quota(20).sold_count(2).reserved_count(3))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;

    // 2 pending orders totaling qty=3 (matching reserved_count=3)
    let pending_1 = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| o.quantity(2))
        .create()
        .await?;
    let pending_2 = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| o.quantity(1))
        .create()
        .await?;

    // 1 expired order (must remain expired and NOT double-decrement reserved_count)
    let expired_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .expired()
        .state(|o, _| o.quantity(4))
        .create()
        .await?;

    // 1 paid order with 2 valid tickets
    let paid_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(2))
        .create()
        .await?;

    let ticket_1 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .create()
        .await?;
    let ticket_2 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .create()
        .await?;

    // Cancel event via HTTP
    app.post(format!("/organizer/events/{}/status", event.slug))
        .acting_as(&owner)
        .json(json!({ "status": "cancelled" }))
        .await
        .assert_redirect();

    assert_eq!(Event::find_or_fail(event.id).await?.status, EventStatus::Cancelled);
    assert_eq!(Order::find_or_fail(pending_1.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(Order::find_or_fail(pending_2.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(
        Order::find_or_fail(expired_order.id).await?.status,
        OrderStatus::Expired
    );
    assert_eq!(Order::find_or_fail(paid_order.id).await?.status, OrderStatus::Paid);

    let updated_tier = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(updated_tier.reserved_count, 0);
    assert_eq!(updated_tier.sold_count, 2);

    assert_eq!(Ticket::find_or_fail(ticket_1.id).await?.status, TicketStatus::Cancelled);
    assert_eq!(Ticket::find_or_fail(ticket_2.id).await?.status, TicketStatus::Cancelled);

    // Attempting cancelled -> published returns 422
    app.post(format!("/organizer/events/{}/status", event.slug))
        .acting_as(&owner)
        .json(json!({ "status": "published" }))
        .await
        .assert_unprocessable();
    assert!(matches!(
        transition_event_status(event.id, EventStatus::Published, None).await,
        Err(LifecycleError::Validation { .. })
    ));

    Ok(())
}

#[laravel::test]
async fn organizer_events_poster_upload_validation_and_safe_serving_work(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let start_at = laravel::now().plus(5.days()).timestamp().to_string();
    let end_at = laravel::now().plus(5.days()).plus(3.hours()).timestamp().to_string();

    // Valid PNG upload succeeds and serves safely at /storage/posters/{filename}
    app.post("/organizer/events")
        .acting_as(&owner)
        .attach("poster", Attachment::from_data(sample_png_bytes(), "poster-unesa.png"))
        .form([
            ("title", "Festival Tari Kampus Lidah Wetan"),
            (
                "summary",
                "Pertunjukan tari tradisional dan kontemporer mahasiswa UNESA.",
            ),
            ("description", "Festival seni tahunan UKM Tari di Kampus Lidah Wetan."),
            ("category", "seni_budaya"),
            ("campus_location", "lidah_wetan"),
            ("faculty", "FBS"),
            ("venue_name", "Gedung Pertunjukan Sawunggaling UNESA"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();

    let ev_png = Event::first_where(Event::organizer_id.eq(org.id))
        .await?
        .expect("event with PNG poster must exist");
    let poster_path = ev_png.poster_path.expect("poster_path must be stored");
    assert!(poster_path.starts_with("posters/"));
    assert!(poster_path.ends_with(".png"));

    disk.assert_exists(&poster_path).await;
    let filename = poster_path.trim_start_matches("posters/");
    app.get(format!("/storage/posters/{filename}")).await.assert_ok();

    // Path traversal or non-existent file returns 404
    app.get("/storage/posters/..%2F..%2F.env").await.assert_not_found();
    app.get("/storage/posters/tidak-ada.png").await.assert_not_found();

    // Valid JPG & WebP uploads succeed on update
    app.patch(format!("/organizer/events/{}", ev_png.slug))
        .acting_as(&owner)
        .attach("poster", Attachment::from_data(sample_jpg_bytes(), "poster.jpg"))
        .form([
            ("title", "Festival Tari Kampus Lidah Wetan"),
            (
                "summary",
                "Pertunjukan tari tradisional dan kontemporer mahasiswa UNESA.",
            ),
            ("description", "Festival seni tahunan UKM Tari di Kampus Lidah Wetan."),
            ("category", "seni_budaya"),
            ("campus_location", "lidah_wetan"),
            ("faculty", "FBS"),
            ("venue_name", "Gedung Pertunjukan Sawunggaling UNESA"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();
    let updated_jpg = Event::find_or_fail(ev_png.id)
        .await?
        .poster_path
        .expect("jpg poster_path");
    assert!(updated_jpg.ends_with(".jpg"));

    app.patch(format!("/organizer/events/{}", ev_png.slug))
        .acting_as(&owner)
        .attach("poster", Attachment::from_data(sample_webp_bytes(), "poster.webp"))
        .form([
            ("title", "Festival Tari Kampus Lidah Wetan"),
            (
                "summary",
                "Pertunjukan tari tradisional dan kontemporer mahasiswa UNESA.",
            ),
            ("description", "Festival seni tahunan UKM Tari di Kampus Lidah Wetan."),
            ("category", "seni_budaya"),
            ("campus_location", "lidah_wetan"),
            ("faculty", "FBS"),
            ("venue_name", "Gedung Pertunjukan Sawunggaling UNESA"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();
    let updated_webp = Event::find_or_fail(ev_png.id)
        .await?
        .poster_path
        .expect("webp poster_path");
    assert!(updated_webp.ends_with(".webp"));

    // Non-image spoofed payload returns 422
    app.post("/organizer/events")
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach(
            "poster",
            Attachment::from_data(b"#!/bin/sh\necho evil\n".to_vec(), "evil.png"),
        )
        .form([
            ("title", "Event Poster Palsu"),
            ("summary", "Ringkasan event poster tidak valid."),
            ("description", "Deskripsi lengkap event poster tidak valid."),
            ("category", "seminar_workshop"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Aula FT"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_unprocessable()
        .assert_invalid(&["poster"]);

    // Oversized (> 2 MB) PNG returns 422
    let mut big_png = sample_png_bytes();
    big_png.resize(2 * 1024 * 1024 + 128, 0);
    app.post("/organizer/events")
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("poster", Attachment::from_data(big_png, "terlalu-besar.png"))
        .form([
            ("title", "Event Poster Kebesaran"),
            ("summary", "Ringkasan event poster lebih dari 2 MB."),
            ("description", "Deskripsi lengkap event poster lebih dari 2 MB."),
            ("category", "seminar_workshop"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Aula FT"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_unprocessable()
        .assert_invalid(&["poster"]);

    Ok(())
}

#[laravel::test]
async fn organizer_events_with_immediate_tx_works_on_file_backed_pool() -> laravel::Result<()> {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-tx-{}-{unique}.sqlite", std::process::id()));
    let db_url = format!("sqlite://{}?mode=rwc", db_path.display());

    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "concurrency"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", db_url.as_str()),
            ("DB_MAX_CONNECTIONS", "2"),
        ])
        .create();

    let db_url_for_contender = db_url.clone();
    let result = app
        .scope(async || -> laravel::Result<i64> {
            with_immediate_tx(|conn| {
                Box::pin(async move {
                    // Before executing any write statement, verify a second connection with busy_timeout=0
                    // cannot start BEGIN IMMEDIATE because AnyConnection::begin_with("BEGIN IMMEDIATE")
                    // already holds SQLite's RESERVED write lock.
                    use laravel::db::sqlx::{Connection as _, Executor as _};
                    let mut contender = laravel::db::sqlx::SqliteConnection::connect(&db_url_for_contender)
                        .await
                        .map_err(laravel::Error::from)?;
                    contender
                        .execute("PRAGMA busy_timeout = 0")
                        .await
                        .map_err(laravel::Error::from)?;
                    let lock_err = contender
                        .begin_with("BEGIN IMMEDIATE")
                        .await
                        .expect_err("contender must hit database is locked while BEGIN IMMEDIATE lock is held");
                    let msg = lock_err.to_string();
                    assert!(
                        msg.contains("database is locked") || msg.contains("SQLITE_BUSY"),
                        "unexpected contender error: {msg}"
                    );
                    drop(contender);

                    laravel::db::sqlx::query("CREATE TABLE IF NOT EXISTS _tx_probe (val INTEGER NOT NULL)")
                        .execute(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;
                    laravel::db::sqlx::query("INSERT INTO _tx_probe (val) VALUES (42)")
                        .execute(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;
                    let row: (i64,) = laravel::db::sqlx::query_as("SELECT val FROM _tx_probe LIMIT 1")
                        .fetch_one(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;
                    Ok::<i64, laravel::Error>(row.0)
                })
            })
            .await
        })
        .await?;

    assert_eq!(result, 42);

    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
    Ok(())
}
