use app::domain::unesa::{EventStatus, OrganizerStatus};
use app::events::{EventCancelled, OrderPaid, OrganizerStatusChanged};
use app::jobs::{SendEventH1Reminders, send_event_h1_reminders_with};
use app::listeners::{SendEventCancelledNotices, SendOrderTicketEmail, SendOrganizerStatusEmail};
use app::models::{Event, Order, Organizer, Ticket, TicketTier, User};
use laravel::event::Queued;
use laravel::mail::Message;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel::{event, mail, queue};

async fn seed_published_event_with_tiers() -> laravel::Result<(User, Organizer, Event, TicketTier, TicketTier)> {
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
    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.name("Tiket Mahasiswa Gratis").quota(50).max_per_order(2))
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.name("Reguler Berbayar").price_idr(35_000).quota(50).max_per_order(3))
        .create()
        .await?;

    Ok((owner, org, event, free_tier, paid_tier))
}

#[laravel::test]
async fn free_checkout_dispatches_order_paid_queues_listener_and_sends_ticket_email(
    app: Application,
) -> laravel::Result<()> {
    let (_owner, _org, event, free_tier, _paid_tier) = seed_published_event_with_tiers().await?;
    let buyer1 = User::factory().create().await?;
    let buyer2 = User::factory().create().await?;
    let buyer3 = User::factory().create().await?;

    // 1. event::fake() verifies OrderPaid is dispatched after commit
    {
        let events = event::fake();
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer1)
            .json(json!({
                "ticket_tier_id": free_tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Budi Santoso", "nim": "23051204001" }]
            }))
            .await
            .assert_redirect_to("/tickets");

        let order1 = Order::first_where(Order::user_id.eq(buyer1.id))
            .await?
            .expect("order1 must exist");
        events.assert_dispatched_times::<OrderPaid>(1);
        events.assert_dispatched_where::<OrderPaid>(|ev| ev.order_id == order1.id);
    }

    // 2. queue::fake() verifies queued listener is pushed
    {
        let queue = queue::fake();
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer2)
            .json(json!({
                "ticket_tier_id": free_tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Rina Putri", "nim": null }]
            }))
            .await
            .assert_redirect_to("/tickets");

        let order2 = Order::first_where(Order::user_id.eq(buyer2.id))
            .await?
            .expect("order2 must exist");
        queue.assert_pushed_where::<Queued<SendOrderTicketEmail>>(|job| job.order_id == order2.id);
    }

    // 3. mail::fake() verifies sync queue runs listener and sends Indonesian e-ticket email
    {
        let mail = mail::fake();
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer3)
            .json(json!({
                "ticket_tier_id": free_tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Dewi Lestari", "nim": null }]
            }))
            .await
            .assert_redirect_to("/tickets");

        let order3 = Order::first_where(Order::user_id.eq(buyer3.id))
            .await?
            .expect("order3 must exist");
        let ticket3 = Ticket::first_where(Ticket::order_id.eq(order3.id))
            .await?
            .expect("ticket3 must exist");

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&buyer3.email)
                && m.subject().contains(&event.title)
                && !m.subject().contains('—')
                && !m.subject().contains('–')
                && text.contains(&order3.order_code)
                && text.contains(&ticket3.ticket_code)
                && !text.to_ascii_lowercase().contains("resmi unesa")
                && !text.contains('—')
                && !text.contains('–')
        });
    }

    Ok(())
}

#[laravel::test]
async fn simulated_qris_payment_dispatches_order_paid_only_on_settlement(app: Application) -> laravel::Result<()> {
    let (_owner, _org, event, _free_tier, paid_tier) = seed_published_event_with_tiers().await?;
    let buyer = User::factory().create().await?;

    let mail = mail::fake();

    // Pending reservation does not dispatch OrderPaid or send ticket receipt email
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Ahmad Fauzi", "nim": null }]
        }))
        .await
        .assert_redirect();

    mail.assert_nothing_sent();

    let order = Order::first_where(Order::user_id.eq(buyer.id))
        .await?
        .expect("pending order must exist");

    // Settling simulated QRIS dispatches OrderPaid and sends e-ticket email
    app.post(format!("/orders/{}/pay/simulate", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_redirect_to("/tickets");

    let ticket = Ticket::first_where(Ticket::order_id.eq(order.id))
        .await?
        .expect("issued ticket must exist");

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|m| {
        let text = m.text().unwrap_or_default();
        m.has_to(&buyer.email) && text.contains(&order.order_code) && text.contains(&ticket.ticket_code)
    });

    Ok(())
}

#[laravel::test]
async fn admin_moderation_dispatches_organizer_status_changed_and_sends_emails(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    // Approve -> email sent
    let user_approve = User::factory().create().await?;
    let org_approve = Organizer::factory()
        .for_(Organizer::user, &user_approve)
        .create()
        .await?;

    {
        let mail = mail::fake();
        app.post(format!("/admin/organizers/{}/approve", org_approve.id))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/admin");

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&user_approve.email)
                && m.subject().contains(&org_approve.name)
                && !text.to_ascii_lowercase().contains("resmi unesa")
                && !text.contains('—')
                && !text.contains('–')
        });
    }

    // Reject -> queued listener carries rejection_reason and email includes reason
    let user_reject = User::factory().create().await?;
    let org_reject = Organizer::factory()
        .for_(Organizer::user, &user_reject)
        .create()
        .await?;

    {
        let queue = queue::fake();
        app.post(format!("/admin/organizers/{}/reject", org_reject.id))
            .acting_as(&admin)
            .form([(
                "rejection_reason",
                "Proposal kegiatan belum mencantumkan surat keterangan organisasi.",
            )])
            .await
            .assert_redirect_to("/admin");

        queue.assert_pushed_where::<Queued<SendOrganizerStatusEmail>>(|job| {
            job.organizer_id == org_reject.id
                && job.status == OrganizerStatus::Rejected.as_str()
                && job.rejection_reason.as_deref()
                    == Some("Proposal kegiatan belum mencantumkan surat keterangan organisasi.")
        });
    }

    // Re-test reject with mail::fake() to verify rendered rejection email body
    let user_reject_mail = User::factory().create().await?;
    let org_reject_mail = Organizer::factory()
        .for_(Organizer::user, &user_reject_mail)
        .create()
        .await?;
    {
        let mail = mail::fake();
        app.post(format!("/admin/organizers/{}/reject", org_reject_mail.id))
            .acting_as(&admin)
            .form([("rejection_reason", "Dokumen kontak panitia belum lengkap.")])
            .await
            .assert_redirect_to("/admin");

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&user_reject_mail.email)
                && text.contains("Dokumen kontak panitia belum lengkap.")
                && !text.contains('—')
                && !text.contains('–')
        });
    }

    // Suspend -> dispatches OrganizerStatusChanged & emails organizer
    {
        let mail = mail::fake();
        app.post(format!("/admin/organizers/{}/suspend", org_approve.id))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/admin");

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| m.has_to(&user_approve.email) && m.subject().contains(&org_approve.name));
    }

    // Unsuspend -> dispatches OrganizerStatusChanged with approved status
    {
        let events = event::fake();
        app.post(format!("/admin/organizers/{}/unsuspend", org_approve.id))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/admin");

        events.assert_dispatched_where::<OrganizerStatusChanged>(|ev| {
            ev.organizer_id == org_approve.id && ev.status == OrganizerStatus::Approved.as_str()
        });
    }

    Ok(())
}

#[laravel::test]
async fn cancelling_published_event_dispatches_event_cancelled_and_notifies_paid_holders(
    app: Application,
) -> laravel::Result<()> {
    let (owner, _org, event_for_event_fake, free_tier, _paid_tier) = seed_published_event_with_tiers().await?;
    let buyer_paid = User::factory().create().await?;
    let buyer_pending = User::factory().create().await?;

    // Test event dispatch + queue push on first event
    let paid_order_fake = Order::factory()
        .for_(Order::user, &buyer_paid)
        .for_(Order::event, &event_for_event_fake)
        .for_(Order::ticket_tier, &free_tier)
        .free()
        .create()
        .await?;
    Ticket::factory()
        .for_(Ticket::order, &paid_order_fake)
        .for_(Ticket::event, &event_for_event_fake)
        .for_(Ticket::ticket_tier, &free_tier)
        .for_(Ticket::user, &buyer_paid)
        .create()
        .await?;

    {
        let events = event::fake();
        app.post(format!("/organizer/events/{}/status", event_for_event_fake.slug))
            .acting_as(&owner)
            .form([("status", "cancelled")])
            .await
            .assert_redirect();

        events.assert_dispatched_times::<EventCancelled>(1);
        events.assert_dispatched_where::<EventCancelled>(|ev| ev.event_id == event_for_event_fake.id);
    }

    // Second published event: test queue::fake() + mail::fake()
    let org = Organizer::first_where(Organizer::user_id.eq(owner.id))
        .await?
        .expect("organizer must exist");
    let event2 = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let tier2 = TicketTier::factory()
        .for_(TicketTier::event, &event2)
        .state(|t, _| t.price_idr(20_000).quota(20).max_per_order(2))
        .create()
        .await?;

    let paid_order = Order::factory()
        .for_(Order::user, &buyer_paid)
        .for_(Order::event, &event2)
        .for_(Order::ticket_tier, &tier2)
        .paid()
        .create()
        .await?;
    let paid_ticket = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event2)
        .for_(Ticket::ticket_tier, &tier2)
        .for_(Ticket::user, &buyer_paid)
        .create()
        .await?;

    let _pending_order = Order::factory()
        .for_(Order::user, &buyer_pending)
        .for_(Order::event, &event2)
        .for_(Order::ticket_tier, &tier2)
        .create()
        .await?;

    let mail = mail::fake();
    app.post(format!("/organizer/events/{}/status", event2.slug))
        .acting_as(&owner)
        .form([("status", "cancelled")])
        .await
        .assert_redirect();

    let updated_event = Event::find_or_fail(event2.id).await?;
    assert_eq!(updated_event.status, EventStatus::Cancelled);

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|m| {
        let text = m.text().unwrap_or_default();
        m.has_to(&buyer_paid.email)
            && !m.has_to(&buyer_pending.email)
            && m.subject().contains(&event2.title)
            && text.contains(&paid_ticket.ticket_code)
            && !text.to_ascii_lowercase().contains("resmi unesa")
            && !text.contains('—')
            && !text.contains('–')
    });

    // Also verify queued listener type on a third event with queue::fake()
    let event3 = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let queue = queue::fake();
    app.post(format!("/organizer/events/{}/status", event3.slug))
        .acting_as(&owner)
        .form([("status", "cancelled")])
        .await
        .assert_redirect();
    queue.assert_pushed_where::<Queued<SendEventCancelledNotices>>(|job| job.event_id == event3.id);

    Ok(())
}

#[laravel::test]
async fn h1_reminder_job_sends_once_in_window_and_skips_ineligible_tickets(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

    let approved_org = Organizer::factory().approved().create().await?;
    let suspended_org = Organizer::factory().suspended().create().await?;

    // Eligible: published, approved organizer, starts in 24h
    let event_in_window = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| e.start_at(now.plus(24.hours())).end_at(now.plus(27.hours())))
        .create()
        .await?;
    let tier_in_window = TicketTier::factory()
        .for_(TicketTier::event, &event_in_window)
        .free()
        .create()
        .await?;

    let buyer_valid = User::factory().create().await?;
    let order_valid = Order::factory()
        .for_(Order::user, &buyer_valid)
        .for_(Order::event, &event_in_window)
        .for_(Order::ticket_tier, &tier_in_window)
        .free()
        .create()
        .await?;
    let ticket_valid = Ticket::factory()
        .for_(Ticket::order, &order_valid)
        .for_(Ticket::event, &event_in_window)
        .for_(Ticket::ticket_tier, &tier_in_window)
        .for_(Ticket::user, &buyer_valid)
        .create()
        .await?;
    let ticket_valid_second = Ticket::factory()
        .for_(Ticket::order, &order_valid)
        .for_(Ticket::event, &event_in_window)
        .for_(Ticket::ticket_tier, &tier_in_window)
        .for_(Ticket::user, &buyer_valid)
        .create()
        .await?;

    let buyer_cancelled = User::factory().create().await?;
    let order_cancelled = Order::factory()
        .for_(Order::user, &buyer_cancelled)
        .for_(Order::event, &event_in_window)
        .for_(Order::ticket_tier, &tier_in_window)
        .free()
        .create()
        .await?;
    let ticket_cancelled = Ticket::factory()
        .for_(Ticket::order, &order_cancelled)
        .for_(Ticket::event, &event_in_window)
        .for_(Ticket::ticket_tier, &tier_in_window)
        .for_(Ticket::user, &buyer_cancelled)
        .cancelled()
        .create()
        .await?;

    // Ineligible 1: 22h away (too soon)
    let event_too_soon = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| e.start_at(now.plus(22.hours())).end_at(now.plus(25.hours())))
        .create()
        .await?;
    let buyer_soon = User::factory().create().await?;
    Ticket::factory()
        .for_(Ticket::event, &event_too_soon)
        .for_(Ticket::user, &buyer_soon)
        .create()
        .await?;

    // Ineligible 2: 26h away (too far)
    let event_too_far = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(move |e, _| e.start_at(now.plus(26.hours())).end_at(now.plus(29.hours())))
        .create()
        .await?;
    let buyer_far = User::factory().create().await?;
    Ticket::factory()
        .for_(Ticket::event, &event_too_far)
        .for_(Ticket::user, &buyer_far)
        .create()
        .await?;

    // Ineligible 3: draft event in 24h
    let event_draft = Event::factory()
        .for_(Event::organizer, &approved_org)
        .state(move |e, _| e.start_at(now.plus(24.hours())).end_at(now.plus(27.hours())))
        .create()
        .await?;
    let buyer_draft = User::factory().create().await?;
    Ticket::factory()
        .for_(Ticket::event, &event_draft)
        .for_(Ticket::user, &buyer_draft)
        .create()
        .await?;

    // Ineligible 4: suspended organizer in 24h
    let event_suspended_org = Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .state(move |e, _| e.start_at(now.plus(24.hours())).end_at(now.plus(27.hours())))
        .create()
        .await?;
    let buyer_suspended = User::factory().create().await?;
    Ticket::factory()
        .for_(Ticket::event, &event_suspended_org)
        .for_(Ticket::user, &buyer_suspended)
        .create()
        .await?;

    // First run: sends exactly 1 reminder to buyer_valid and marks reminder_sent_at
    {
        let mail = mail::fake();
        app.job(SendEventH1Reminders).await.assert_succeeded();

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&buyer_valid.email)
                && m.subject().contains(&event_in_window.title)
                && text.contains(&ticket_valid.ticket_code)
                && text.contains(&ticket_valid_second.ticket_code)
                && !text.to_ascii_lowercase().contains("resmi unesa")
                && !text.contains('—')
                && !text.contains('–')
        });
    }

    let reloaded_valid = Ticket::find_or_fail(ticket_valid.id).await?;
    assert!(reloaded_valid.reminder_sent_at.is_some());
    let reloaded_valid_second = Ticket::find_or_fail(ticket_valid_second.id).await?;
    assert!(reloaded_valid_second.reminder_sent_at.is_some());

    let reloaded_cancelled = Ticket::find_or_fail(ticket_cancelled.id).await?;
    assert!(reloaded_cancelled.reminder_sent_at.is_none());

    // Second run: idempotent, must NOT double-send
    {
        let mail = mail::fake();
        app.job(SendEventH1Reminders).await.assert_succeeded();
        mail.assert_nothing_sent();
    }

    Ok(())
}

#[laravel::test]
async fn h1_reminder_partial_failure_attempts_all_groups_and_retries_only_failed(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

    let org = Organizer::factory().approved().create().await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(move |e, _| e.start_at(now.plus(24.hours())).end_at(now.plus(27.hours())))
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .create()
        .await?;

    let buyer_ok_1 = User::factory().create().await?;
    let buyer_fail = User::factory().create().await?;
    let buyer_ok_2 = User::factory().create().await?;

    let ticket_ok_1 = Ticket::factory()
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer_ok_1)
        .create()
        .await?;
    let ticket_fail = Ticket::factory()
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer_fail)
        .create()
        .await?;
    let ticket_ok_2 = Ticket::factory()
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer_ok_2)
        .create()
        .await?;

    let fail_user_id = buyer_fail.id;
    let attempted = std::sync::Arc::new(std::sync::Mutex::new(Vec::<i64>::new()));
    let attempted_clone = std::sync::Arc::clone(&attempted);

    let res = send_event_h1_reminders_with(move |user, _subject, _body| {
        let attempted = std::sync::Arc::clone(&attempted_clone);
        async move {
            attempted.lock().expect("mutex").push(user.id);
            if user.id == fail_user_id {
                return Err(laravel::Error::from(std::io::Error::other("simulated mailer error")));
            }
            Ok(())
        }
    })
    .await;

    assert!(res.is_err(), "partial delivery failure should return Err for job retry");

    // All three groups must have been attempted (buyer_ok_2 after buyer_fail was not stranded)
    let attempted_ids = attempted.lock().expect("mutex").clone();
    assert_eq!(attempted_ids.len(), 3);
    assert!(attempted_ids.contains(&buyer_ok_1.id));
    assert!(attempted_ids.contains(&buyer_fail.id));
    assert!(attempted_ids.contains(&buyer_ok_2.id));

    // Successful groups stay marked, failed group is reset to NULL for retry
    assert!(Ticket::find_or_fail(ticket_ok_1.id).await?.reminder_sent_at.is_some());
    assert!(Ticket::find_or_fail(ticket_ok_2.id).await?.reminder_sent_at.is_some());
    assert!(Ticket::find_or_fail(ticket_fail.id).await?.reminder_sent_at.is_none());

    // Retry delivers ONLY to buyer_fail without spamming buyer_ok_1 or buyer_ok_2
    let mail = mail::fake();
    app.job(SendEventH1Reminders).await.assert_succeeded();
    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|m| m.has_to(&buyer_fail.email));
    assert!(Ticket::find_or_fail(ticket_fail.id).await?.reminder_sent_at.is_some());

    Ok(())
}
