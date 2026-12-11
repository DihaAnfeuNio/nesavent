use app::domain::unesa::{OrderApprovalStatus, OrderStatus, OrganizerMemberRole};
use app::jobs::{NotifyOrganizerFollowers, notify_followers_for_event};
use app::models::{
    Event, EventFeedback, Order, Organizer, OrganizerFollower, OrganizerMember, Ticket, TicketTier, User,
};
use app::services::mail_template::build_branded_message;
use app::services::ordering::release_all_expired_orders;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel::{mail, queue};

async fn create_approved_organizer_with_owner(owner: &User, slug: &str) -> laravel::Result<Organizer> {
    let slug = slug.to_string();
    let org = Organizer::factory()
        .for_(Organizer::user, owner)
        .approved()
        .state(move |o, _| o.slug(slug.clone()))
        .create()
        .await?;

    create!(OrganizerMember {
        organizer_id: org.id,
        user_id: owner.id,
        role: OrganizerMemberRole::Owner,
        invited_by: None::<i64>,
    })
    .await?;

    Ok(org)
}

#[laravel::test]
async fn v5_branded_mail_template_renders_html_and_plain_text(app: Application) -> laravel::Result<()> {
    let _ = app;
    let user = User::factory().unesa_student().create().await?;
    let mail = mail::fake();

    laravel::mail::to(&user)
        .send(build_branded_message(
            "[Nesavent] Tes Email",
            "Halo Peserta",
            "Tiket Anda sudah siap.\n\nDetail:\n- Kode: NSV-1",
            Some(("Buka Tiket", "https://nesavent.id/tickets")),
        ))
        .await?;

    mail.assert_sent_where::<laravel::mail::Message>(|m| {
        let html = m.html().unwrap_or_default();
        let text = m.text().unwrap_or_default();
        html.contains("#0F2A5F")
            && html.contains("#D99B16")
            && html.contains("Buka Tiket")
            && text.contains("Tiket Anda sudah siap.")
            && !html.contains('—')
            && !text.contains('—')
    });

    Ok(())
}

#[laravel::test]
async fn v5_ticket_gated_attendee_access_link_hidden_publicly_and_visible_to_holders(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let holder = User::factory().unesa_student().create().await?;
    let non_holder = User::factory().unesa_student().create().await?;
    let org = create_approved_organizer_with_owner(&owner, "ukm-akses-v5").await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.attendee_access_url(Some("https://chat.whatsapp.com/SecretV5GroupInvite"))
                .attendee_access_label(Some("Gabung Grup WhatsApp Resmi"))
        })
        .create()
        .await?;

    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(10).max_per_order(2))
        .create()
        .await?;

    // Public Events/Show MUST NEVER leak attendee_access_url to guest or non-ticket-holder
    let guest_res = app.get(format!("/events/{}", event.slug)).await;
    guest_res.assert_ok();
    assert!(!guest_res.text().contains("SecretV5GroupInvite"));

    let non_holder_res = app.get(format!("/events/{}", event.slug)).acting_as(&non_holder).await;
    non_holder_res.assert_ok();
    assert!(!non_holder_res.text().contains("SecretV5GroupInvite"));

    // Holder claims free ticket -> URL appears in GET /tickets
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&holder)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Holder V5" }]
        }))
        .await
        .assert_redirect_to("/tickets");

    let tickets_page = app
        .get("/tickets")
        .acting_as(&holder)
        .await
        .assert_ok()
        .assert_inertia();
    let tickets_json = serde_json::to_string(&tickets_page.page().props)?;
    assert!(tickets_json.contains("SecretV5GroupInvite"));
    assert!(tickets_json.contains("Gabung Grup WhatsApp Resmi"));

    // Non-holder has no tickets and does not see it
    let empty_tickets = app
        .get("/tickets")
        .acting_as(&non_holder)
        .await
        .assert_ok()
        .assert_inertia();
    assert!(!serde_json::to_string(&empty_tickets.page().props)?.contains("SecretV5GroupInvite"));

    Ok(())
}

#[laravel::test]
async fn v5_feedback_gates_certificate_download_and_exports_csv(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let attendee = User::factory().unesa_student().create().await?;
    let org = create_approved_organizer_with_owner(&owner, "hima-feedback-v5").await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.certificate_enabled(true).require_feedback_for_certificate(true))
        .create()
        .await?;

    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(10))
        .create()
        .await?;

    let order = Order::factory()
        .for_(Order::user, &attendee)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.total_idr(0))
        .create()
        .await?;

    let mut ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &attendee)
        .state(|t, _| t.attendee_name("Siti Ulasan"))
        .create()
        .await?;

    // Check in the ticket
    let checked_at = laravel::now().timestamp();
    update!(ticket {
        checked_in_at: Some(checked_at)
    })
    .await?;

    // Before submitting feedback -> certificate download returns 422
    app.get(format!("/tickets/{}/certificate.pdf", ticket.id))
        .acting_as(&attendee)
        .await
        .assert_unprocessable();

    // Submit feedback rating & comment
    app.post(format!("/tickets/{}/feedback", ticket.id))
        .acting_as(&attendee)
        .json(json!({
            "rating": 5,
            "comment": "Materinya sangat bermanfaat untuk mahasiswa."
        }))
        .await
        .assert_redirect_to("/tickets");

    let saved = EventFeedback::query()
        .filter(EventFeedback::ticket_id.eq(ticket.id))
        .first()
        .await?
        .expect("feedback saved");
    assert_eq!(saved.rating, 5);

    // After feedback -> certificate PDF downloads cleanly
    let pdf_res = app
        .get(format!("/tickets/{}/certificate.pdf", ticket.id))
        .acting_as(&attendee)
        .await;
    pdf_res.assert_ok();
    assert_eq!(
        pdf_res.header("content-type"),
        Some("application/pdf"),
        "expected PDF content type"
    );

    // Organizer show includes feedback summary & export endpoint streams UTF-8 BOM CSV
    let org_show = app
        .get(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let feedback_summary = &org_show.page().props["feedback_summary"];
    assert_eq!(feedback_summary["total_count"], 1);
    assert_eq!(feedback_summary["average_rating"], 5.0);

    let csv_res = app
        .get(format!("/organizer/events/{}/feedbacks/export", event.slug))
        .acting_as(&owner)
        .await;
    csv_res.assert_ok();
    let csv_text = csv_res.text();
    assert!(csv_text.starts_with('\u{FEFF}'));
    assert!(csv_text.contains("Nama Peserta,Kode Tiket,Rating,Komentar,Waktu Kirim"));
    assert!(csv_text.contains("Siti Ulasan"));
    assert!(csv_text.contains("Materinya sangat bermanfaat"));

    Ok(())
}

#[laravel::test]
async fn v5_follow_organizer_and_publish_dispatches_follower_notifications(app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let follower = User::factory().unesa_student().create().await?;
    let org = create_approved_organizer_with_owner(&owner, "bem-follow-v5").await?;

    // Toggle follow ON
    app.post(format!("/organizers/{}/follow", org.slug))
        .acting_as(&follower)
        .await
        .assert_redirect_to(format!("/organizers/{}", org.slug));

    assert_eq!(
        OrganizerFollower::query()
            .filter(OrganizerFollower::organizer_id.eq(org.id))
            .count()
            .await?,
        1
    );

    let org_page = app
        .get(format!("/organizers/{}", org.slug))
        .acting_as(&follower)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(org_page.page().props["follower_count"], 1);
    assert_eq!(org_page.page().props["is_following"], true);

    // Create draft event + active tier, then publish -> dispatches NotifyOrganizerFollowers
    let event = Event::factory().for_(Event::organizer, &org).create().await?;
    TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(20))
        .create()
        .await?;

    {
        let queue = queue::fake();
        app.post(format!("/organizer/events/{}/status", event.slug))
            .acting_as(&owner)
            .json(json!({ "status": "published" }))
            .await
            .assert_redirect();

        queue.assert_pushed_times::<NotifyOrganizerFollowers>(1);
        queue.assert_pushed_where::<NotifyOrganizerFollowers>(|job| {
            job.organizer_id == org.id && job.event_id == event.id
        });
    }

    // Running job emails follower
    {
        let mail = mail::fake();
        let sent = notify_followers_for_event(org.id, event.id).await?;
        assert_eq!(sent, 1);
        mail.assert_sent_times::<laravel::mail::Message>(1);
        mail.assert_sent_where::<laravel::mail::Message>(|m| {
            m.has_to(&follower.email) && m.html().is_some_and(|h| h.contains(&event.slug))
        });
    }

    // Toggle follow OFF
    app.post(format!("/organizers/{}/follow", org.slug))
        .acting_as(&follower)
        .await
        .assert_redirect_to(format!("/organizers/{}", org.slug));
    assert_eq!(
        OrganizerFollower::query()
            .filter(OrganizerFollower::organizer_id.eq(org.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn v5_requires_approval_holds_quota_and_supports_free_paid_approve_and_reject(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let buyer_free = User::factory().unesa_student().create().await?;
    let buyer_paid = User::factory().unesa_student().create().await?;
    let buyer_reject = User::factory().unesa_student().create().await?;
    let org = create_approved_organizer_with_owner(&owner, "hmp-approval-v5").await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.requires_approval(true))
        .create()
        .await?;

    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(5).max_per_order(1))
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(30_000)
        .state(|t, _| t.quota(5).max_per_order(1))
        .create()
        .await?;

    // 1. Free checkout holds reserved_count without issuing tickets
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_free)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Calon Peserta Gratis" }]
        }))
        .await
        .assert_redirect_to("/tickets");

    let free_order = Order::query()
        .filter(Order::user_id.eq(buyer_free.id))
        .first()
        .await?
        .expect("free pending approval order");
    assert_eq!(free_order.status, OrderStatus::Pending);
    assert_eq!(free_order.approval_status, OrderApprovalStatus::PendingApproval);
    assert_eq!(
        Ticket::query()
            .filter(Ticket::order_id.eq(free_order.id))
            .count()
            .await?,
        0
    );

    let free_tier_after = TicketTier::find_or_fail(free_tier.id).await?;
    assert_eq!(free_tier_after.reserved_count, 1);
    assert_eq!(free_tier_after.sold_count, 0);

    // Expiry sweep MUST NOT expire pending_approval orders
    let expired = release_all_expired_orders(laravel::now().timestamp().plus(2.hours())).await?;
    assert_eq!(expired, 0);
    assert_eq!(Order::find_or_fail(free_order.id).await?.status, OrderStatus::Pending);

    // Cannot open /pay while pending_approval
    app.get(format!("/orders/{}/pay", free_order.order_code))
        .acting_as(&buyer_free)
        .await
        .assert_redirect_to("/tickets");

    // Organizer approves free order -> transitions to Paid, moves reserved->sold, issues 1 ticket
    app.post(format!(
        "/organizer/events/{}/registrations/{}/approve",
        event.slug, free_order.order_code
    ))
    .acting_as(&owner)
    .await
    .assert_redirect_to(format!("/organizer/events/{}", event.slug));

    let free_approved = Order::find_or_fail(free_order.id).await?;
    assert_eq!(free_approved.status, OrderStatus::Paid);
    assert_eq!(free_approved.approval_status, OrderApprovalStatus::Approved);
    assert_eq!(
        Ticket::query()
            .filter(Ticket::order_id.eq(free_order.id))
            .count()
            .await?,
        1
    );
    let free_tier_final = TicketTier::find_or_fail(free_tier.id).await?;
    assert_eq!(free_tier_final.reserved_count, 0);
    assert_eq!(free_tier_final.sold_count, 1);

    // 2. Paid checkout holds quota, organizer approves -> buyer can open /pay & simulate payment
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_paid)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Calon Peserta Bayar" }]
        }))
        .await
        .assert_redirect_to("/tickets");

    let paid_order = Order::query()
        .filter(Order::user_id.eq(buyer_paid.id))
        .first()
        .await?
        .expect("paid pending approval order");
    assert_eq!(paid_order.approval_status, OrderApprovalStatus::PendingApproval);

    app.post(format!(
        "/organizer/events/{}/registrations/{}/approve",
        event.slug, paid_order.order_code
    ))
    .acting_as(&owner)
    .await
    .assert_redirect();

    let approved_paid = Order::find_or_fail(paid_order.id).await?;
    assert_eq!(approved_paid.status, OrderStatus::Pending);
    assert_eq!(approved_paid.approval_status, OrderApprovalStatus::Approved);

    app.get(format!("/orders/{}/pay", approved_paid.order_code))
        .acting_as(&buyer_paid)
        .await
        .assert_ok()
        .assert_inertia();
    app.post(format!("/orders/{}/pay/simulate", approved_paid.order_code))
        .acting_as(&buyer_paid)
        .await
        .assert_redirect_to("/tickets");
    assert_eq!(Order::find_or_fail(paid_order.id).await?.status, OrderStatus::Paid);

    // 3. Rejecting pending_approval order releases reserved_count cleanly
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_reject)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Calon Ditolak" }]
        }))
        .await
        .assert_redirect_to("/tickets");

    let rej_order = Order::query()
        .filter(Order::user_id.eq(buyer_reject.id))
        .first()
        .await?
        .expect("reject candidate order");
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 1);

    app.post(format!(
        "/organizer/events/{}/registrations/{}/reject",
        event.slug, rej_order.order_code
    ))
    .acting_as(&owner)
    .json(json!({ "approval_note": "Kuota khusus anggota aktif." }))
    .await
    .assert_redirect_to(format!("/organizer/events/{}", event.slug));

    let rejected = Order::find_or_fail(rej_order.id).await?;
    assert_eq!(rejected.status, OrderStatus::Cancelled);
    assert_eq!(rejected.approval_status, OrderApprovalStatus::Rejected);
    assert_eq!(rejected.approval_note.as_deref(), Some("Kuota khusus anggota aktif."));
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 0);
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.sold_count, 1);
    assert_eq!(
        Ticket::query()
            .filter(Ticket::order_id.eq(rej_order.id))
            .count()
            .await?,
        0
    );

    Ok(())
}
