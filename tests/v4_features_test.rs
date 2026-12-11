use app::domain::unesa::{OrderStatus, OrganizerMemberRole, PaymentMethod, PayoutStatus, RefundStatus, TicketStatus};
use app::models::{Event, Order, Organizer, OrganizerMember, PayoutRequest, RefundRequest, Ticket, TicketTier, User};
use laravel::http::client::Attachment;
use laravel::mail::Message;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel::{mail, storage};

fn sample_png_bytes() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D,
        0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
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
async fn v4_organizer_profile_update_and_logo_upload_work(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let owner = User::factory().unesa_student().create().await?;
    let manager = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.slug("ukm-robotik-unesa"))
        .create()
        .await?;

    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: owner.id,
        role: OrganizerMemberRole::Owner,
        invited_by: None::<i64>,
    })
    .await?;
    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: manager.id,
        role: OrganizerMemberRole::Manager,
        invited_by: Some(owner.id),
    })
    .await?;

    // Manager cannot edit organizer profile (owner-only)
    app.get("/organizer/profile")
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.get("/organizer/profile").acting_as(&owner).await.assert_ok();

    app.patch("/organizer/profile")
        .acting_as(&owner)
        .attach("logo", Attachment::from_data(sample_png_bytes(), "logo-ukm.png"))
        .form([
            ("name", "UKM Robotik UNESA Baru"),
            ("org_type", "ukm"),
            ("faculty", "FT"),
            ("campus_location", "ketintang"),
            (
                "description",
                "Komunitas riset robotika mahasiswa Kampus 1 Ketintang UNESA.",
            ),
            ("contact_info", "@robotik_unesa / 081234567899"),
        ])
        .await
        .assert_redirect_to("/organizer/profile");

    let updated = Organizer::find_or_fail(org.id).await?;
    assert_eq!(updated.name, "UKM Robotik UNESA Baru");
    let logo_path = updated.logo_path.expect("logo_path must be saved");
    assert!(logo_path.starts_with("organizers/"));
    disk.assert_exists(&logo_path).await;

    let filename = logo_path.trim_start_matches("organizers/");
    let logo_res = app.get(format!("/storage/organizers/{filename}")).await;
    logo_res.assert_ok();
    assert_eq!(logo_res.header("content-type"), Some("image/png"));

    let public_res = app.get(format!("/organizers/{}", org.slug)).await;
    assert_inertia_props(&public_res, "Organizers/Show", |props| {
        assert_eq!(props["organizer"]["name"], "UKM Robotik UNESA Baru");
        assert_eq!(props["organizer"]["logo_path"], logo_path);
    });

    Ok(())
}

#[laravel::test]
async fn v4_admin_feature_banner_curation_prioritizes_home_banners(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let now = laravel::now();
    let start_soon = now.plus(1.days());
    let end_soon = start_soon.plus(2.hours());
    let start_later = now.plus(6.days());
    let end_later = start_later.plus(2.hours());

    let ev_earlier = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(move |e, _| {
            e.slug("event-lebih-awal")
                .start_at(start_soon.clone())
                .end_at(end_soon.clone())
        })
        .create()
        .await?;
    let ev_later = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(move |e, _| {
            e.slug("event-unggulan-admin")
                .start_at(start_later.clone())
                .end_at(end_later.clone())
        })
        .create()
        .await?;

    // Non-admin receives 403
    app.post(format!("/admin/events/{}/feature", ev_later.slug))
        .acting_as(&owner)
        .json(json!({ "is_featured": true }))
        .await
        .assert_forbidden();

    app.post(format!("/admin/events/{}/feature", ev_later.slug))
        .acting_as(&admin)
        .json(json!({ "is_featured": true, "featured_rank": 1 }))
        .await
        .assert_redirect_to("/admin");

    let home = app.get("/").await;
    assert_inertia_props(&home, "Home", |props| {
        let banners = props["featured_banners"].as_array().expect("featured_banners");
        assert_eq!(banners[0]["slug"], ev_later.slug);
        assert_eq!(banners[1]["slug"], ev_earlier.slug);
    });

    Ok(())
}

#[laravel::test]
async fn v4_organizer_attendee_rows_include_custom_answers(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.custom_fields_json(Some(
                serde_json::json!([
                    { "key": "ukuran_kaus", "label": "Ukuran Kaus", "field_type": "select", "required": true, "options": ["S", "M", "L"] }
                ])
                .to_string(),
            ))
        })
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
        .free()
        .create()
        .await?;
    Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.custom_answers_json(Some(serde_json::json!({ "ukuran_kaus": "L" }).to_string())))
        .create()
        .await?;

    let show_res = app
        .get(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    assert_inertia_props(&show_res, "Organizer/Events/Show", |props| {
        let rows = props["attendee_rows"].as_array().expect("attendee_rows");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["custom_answers"]["ukuran_kaus"], "L");
    });

    Ok(())
}

#[laravel::test]
async fn v4_ticket_edit_and_transfer_enforce_guards_and_unesa_only(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .unesa_only()
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let non_unesa = User::factory().create().await?;
    let friend_unesa = User::factory().unesa_student().create().await?;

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
        .create()
        .await?;

    // Invalid NIM fails (422)
    app.patch(format!("/tickets/{}/attendee", ticket.id))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({ "attendee_name": "Budi Baru", "attendee_nim": "123" }))
        .await
        .assert_unprocessable();

    // Valid edit updates attendee details
    app.patch(format!("/tickets/{}/attendee", ticket.id))
        .acting_as(&buyer)
        .json(json!({ "attendee_name": "Budi Santoso Baru", "attendee_nim": "23051204099" }))
        .await
        .assert_redirect_to("/tickets");

    let edited = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(edited.attendee_name, "Budi Santoso Baru");
    assert_eq!(edited.attendee_nim.as_deref(), Some("23051204099"));

    // Transfer to non-UNESA account on unesa_only event fails (422)
    app.post(format!("/tickets/{}/transfer", ticket.id))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({
            "recipient_email": non_unesa.email,
            "attendee_name": non_unesa.name,
            "attendee_nim": null
        }))
        .await
        .assert_unprocessable();

    // Transfer to eligible UNESA user transfers ownership & sends 2 emails
    {
        let mail = mail::fake();
        app.post(format!("/tickets/{}/transfer", ticket.id))
            .acting_as(&buyer)
            .json(json!({
                "recipient_email": friend_unesa.email,
                "attendee_name": "Sari Penerima",
                "attendee_nim": "24051204015"
            }))
            .await
            .assert_redirect_to("/tickets");

        mail.assert_sent_times::<Message>(2);
        mail.assert_sent_where::<Message>(|m| m.has_to(&friend_unesa.email));
        mail.assert_sent_where::<Message>(|m| m.has_to(&buyer.email));
    }

    let mut transferred = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(transferred.user_id, friend_unesa.id);
    assert_eq!(transferred.transferred_from_user_id, Some(buyer.id));
    assert!(transferred.transferred_at.is_some());
    assert_eq!(transferred.attendee_name, "Sari Penerima");

    // Check-in blocks further edits
    laravel::model::update!(transferred {
        checked_in_at: Some(laravel::now().timestamp()),
        checked_in_by: Some(owner.id),
    })
    .await?;
    app.patch(format!("/tickets/{}/attendee", ticket.id))
        .acting_as(&friend_unesa)
        .header("accept", "application/json")
        .json(json!({ "attendee_name": "Tidak Bisa", "attendee_nim": null }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn v4_order_receipt_pdf_and_order_history_work(app: Application) -> laravel::Result<()> {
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
        .state(|t, _| t.price_idr(35_000).quota(20))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let outsider = User::factory().unesa_student().create().await?;

    let paid_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| {
            o.quantity(2)
                .unit_price_idr(35_000)
                .discount_idr(5_000)
                .total_idr(65_000)
                .payment_method(PaymentMethod::SimulatedQris)
        })
        .create()
        .await?;
    let pending_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| o.total_idr(35_000))
        .create()
        .await?;

    let tickets_res = app.get("/tickets").acting_as(&buyer).await;
    assert_inertia_props(&tickets_res, "Tickets/Index", |props| {
        let hist = props["order_history"].as_array().expect("order_history");
        assert_eq!(hist.len(), 2);
        let paid_item = hist.iter().find(|h| h["order_code"] == paid_order.order_code).unwrap();
        assert_eq!(paid_item["can_download_receipt"], true);
        let pend_item = hist
            .iter()
            .find(|h| h["order_code"] == pending_order.order_code)
            .unwrap();
        assert_eq!(pend_item["can_download_receipt"], false);
    });

    app.get(format!("/orders/{}/receipt.pdf", paid_order.order_code))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get(format!("/orders/{}/receipt.pdf", pending_order.order_code))
        .acting_as(&buyer)
        .await
        .assert_unprocessable();

    let pdf_res = app
        .get(format!("/orders/{}/receipt.pdf", paid_order.order_code))
        .acting_as(&buyer)
        .await;
    pdf_res.assert_ok();
    assert_eq!(pdf_res.header("content-type"), Some("application/pdf"));
    let pdf_text = pdf_res.text();
    assert!(pdf_text.starts_with("%PDF-"));
    assert!(pdf_text.contains("KUITANSI PEMBAYARAN"));
    assert!(pdf_text.contains(&paid_order.order_code));
    assert!(pdf_text.contains("%%EOF"));

    Ok(())
}

#[laravel::test]
async fn v4_refund_request_approve_restores_quota_and_reject_works(app: Application) -> laravel::Result<()> {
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
        .state(|t, _| t.price_idr(50_000).quota(10).sold_count(3))
        .create()
        .await?;

    let buyer1 = User::factory().create().await?;
    let buyer2 = User::factory().create().await?;

    let order1 = Order::factory()
        .for_(Order::user, &buyer1)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(2).unit_price_idr(50_000).total_idr(100_000))
        .create()
        .await?;
    for _ in 0..2 {
        Ticket::factory()
            .for_(Ticket::order, &order1)
            .for_(Ticket::event, &event)
            .for_(Ticket::ticket_tier, &tier)
            .for_(Ticket::user, &buyer1)
            .create()
            .await?;
    }

    let order2 = Order::factory()
        .for_(Order::user, &buyer2)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(1).unit_price_idr(50_000).total_idr(50_000))
        .create()
        .await?;
    let t2 = Ticket::factory()
        .for_(Ticket::order, &order2)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer2)
        .create()
        .await?;

    // Buyer 1 requests refund
    {
        let mail = mail::fake();
        app.post(format!("/orders/{}/refund", order1.order_code))
            .acting_as(&buyer1)
            .json(json!({
                "reason": "Berhalangan hadir karena ada agenda praktikum wajib.",
                "bank_destination": "BCA 1122334455 a.n. Buyer Satu"
            }))
            .await
            .assert_redirect_to("/tickets");
        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| m.has_to(&owner.email));
    }

    let rr1 = RefundRequest::first_where(RefundRequest::order_id.eq(order1.id))
        .await?
        .expect("refund request 1 saved");

    // Organizer approves refund -> order cancelled, tickets cancelled, tier.sold_count restored 3 -> 1
    {
        let mail = mail::fake();
        app.post(format!("/organizer/events/{}/refunds/{}/approve", event.slug, rr1.id))
            .acting_as(&owner)
            .await
            .assert_redirect();
        mail.assert_sent_where::<Message>(|m| m.has_to(&buyer1.email));
    }

    assert_eq!(
        RefundRequest::find_or_fail(rr1.id).await?.status,
        RefundStatus::Approved
    );
    assert_eq!(Order::find_or_fail(order1.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.sold_count, 1);

    // Buyer 2 requests refund and organizer rejects
    app.post(format!("/orders/{}/refund", order2.order_code))
        .acting_as(&buyer2)
        .json(json!({
            "reason": "Ingin mengganti jadwal pribadi di hari yang sama.",
            "bank_destination": "BRI 9988776655 a.n. Buyer Dua"
        }))
        .await
        .assert_redirect_to("/tickets");
    let rr2 = RefundRequest::first_where(RefundRequest::order_id.eq(order2.id))
        .await?
        .expect("refund request 2 saved");

    app.post(format!("/organizer/events/{}/refunds/{}/reject", event.slug, rr2.id))
        .acting_as(&owner)
        .json(json!({ "review_note": "Pembelian tiket non-refundable sesuai ketentuan panitia." }))
        .await
        .assert_redirect();

    assert_eq!(
        RefundRequest::find_or_fail(rr2.id).await?.status,
        RefundStatus::Rejected
    );
    assert_eq!(Order::find_or_fail(order2.id).await?.status, OrderStatus::Paid);
    assert_eq!(Ticket::find_or_fail(t2.id).await?.status, TicketStatus::Valid);

    Ok(())
}

#[laravel::test]
async fn v4_payout_request_balance_guard_and_admin_settlement_work(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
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
        .state(|t, _| t.price_idr(50_000).quota(20).sold_count(2))
        .create()
        .await?;

    let buyer1 = User::factory().create().await?;
    let buyer2 = User::factory().create().await?;

    Order::factory()
        .for_(Order::user, &buyer1)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(1).unit_price_idr(80_000).total_idr(80_000))
        .create()
        .await?;

    let order_refunding = Order::factory()
        .for_(Order::user, &buyer2)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(1).unit_price_idr(20_000).total_idr(20_000))
        .create()
        .await?;
    RefundRequest::factory()
        .for_(RefundRequest::order, &order_refunding)
        .for_(RefundRequest::user, &buyer2)
        .for_(RefundRequest::event, &event)
        .state(|r, _| r.amount_idr(20_000))
        .create()
        .await?;

    // Available balance is 100_000 - 20_000 = 80_000; requesting 90_000 fails (422)
    app.post(format!("/organizer/events/{}/payouts", event.slug))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({
            "amount_idr": 90_000,
            "bank_name": "Bank Jatim",
            "account_number": "001122334455",
            "account_holder": "Bendahara Organisasi"
        }))
        .await
        .assert_unprocessable();

    // Requesting exact available 80_000 succeeds
    app.post(format!("/organizer/events/{}/payouts", event.slug))
        .acting_as(&owner)
        .json(json!({
            "amount_idr": 80_000,
            "bank_name": "Bank Jatim",
            "account_number": "001122334455",
            "account_holder": "Bendahara Organisasi"
        }))
        .await
        .assert_redirect();

    let payout = PayoutRequest::first_where(PayoutRequest::event_id.eq(event.id))
        .await?
        .expect("payout request saved");
    assert_eq!(payout.net_amount_idr, 80_000);
    assert_eq!(payout.status, PayoutStatus::Pending);

    // Admin marks payout paid & emails organizer owner
    app.post(format!("/admin/payouts/{}/approve", payout.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");
    {
        let mail = mail::fake();
        app.post(format!("/admin/payouts/{}/mark-paid", payout.id))
            .acting_as(&admin)
            .json(json!({ "transfer_reference": "TRF-JTM-20261211-001" }))
            .await
            .assert_redirect_to("/admin");
        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| m.has_to(&owner.email));
    }

    let settled = PayoutRequest::find_or_fail(payout.id).await?;
    assert_eq!(settled.status, PayoutStatus::Paid);
    assert_eq!(settled.transfer_reference.as_deref(), Some("TRF-JTM-20261211-001"));
    assert!(settled.paid_at.is_some());

    Ok(())
}

#[laravel::test]
async fn v4_default_opengraph_image_is_configured_on_catalog_and_calendar(app: Application) -> laravel::Result<()> {
    let expected_og = format!("{}/og-default.png", laravel::config().app.url.trim_end_matches('/'));
    app.get("/events")
        .await
        .assert_ok()
        .assert_head()
        .meta("og:image", &expected_og);
    app.get("/calendar")
        .await
        .assert_ok()
        .assert_head()
        .meta("og:image", &expected_og);
    Ok(())
}
