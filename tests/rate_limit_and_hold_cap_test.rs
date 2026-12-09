use app::domain::unesa::OrderStatus;
use app::models::{Event, Order, Organizer, TicketTier, User};
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn rate_limit_throttles_login_and_checkout_bursts_and_recovers_after_window(
    app: Application,
) -> laravel::Result<()> {
    // 10 login attempts per minute allowed before throttling
    for _ in 0..10 {
        app.post("/login")
            .json(json!({
                "email": "bukan-user@example.com",
                "password": "salah-password"
            }))
            .await
            .assert_unprocessable();
    }

    app.post("/login")
        .json(json!({
            "email": "bukan-user@example.com",
            "password": "salah-password"
        }))
        .await
        .assert_status(429)
        .assert_header("x-ratelimit-remaining", "0")
        .assert_error::<TooManyAttempts>();

    app.travel(2.minutes());

    app.post("/login")
        .json(json!({
            "email": "bukan-user@example.com",
            "password": "salah-password"
        }))
        .await
        .assert_unprocessable();

    // 10 checkout attempts per minute allowed per authenticated user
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
        .state(|t, _| t.quota(50).max_per_order(20))
        .create()
        .await?;
    let buyer = User::factory().create().await?;

    for _ in 0..10 {
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer)
            .json(json!({
                "ticket_tier_id": free_tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Peserta Burst", "nim": null }]
            }))
            .await
            .assert_redirect_to("/tickets");
    }

    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Kena Throttle", "nim": null }]
        }))
        .await
        .assert_status(429)
        .assert_header("x-ratelimit-remaining", "0")
        .assert_error::<TooManyAttempts>();

    Ok(())
}

#[laravel::test]
async fn checkout_caps_active_pending_holds_per_user_and_recovers_on_cancel_or_expiry(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let mut paid_events = Vec::new();
    let mut paid_tiers = Vec::new();
    for _ in 0..4 {
        let ev = Event::factory()
            .for_(Event::organizer, &org)
            .published()
            .create()
            .await?;
        let tier = TicketTier::factory()
            .for_(TicketTier::event, &ev)
            .paid(25_000)
            .state(|t, _| t.quota(10).max_per_order(5))
            .create()
            .await?;
        paid_events.push(ev);
        paid_tiers.push(tier);
    }

    let free_event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &free_event)
        .free()
        .state(|t, _| t.quota(10).max_per_order(5))
        .create()
        .await?;

    let buyer = User::factory().create().await?;

    // First 3 paid holds succeed
    for i in 0..3 {
        app.post(format!("/events/{}/checkout", paid_events[i].slug))
            .acting_as(&buyer)
            .json(json!({
                "ticket_tier_id": paid_tiers[i].id,
                "quantity": 1,
                "attendees": [{ "name": format!("Peserta {i}"), "nim": null }]
            }))
            .await
            .assert_redirect();
    }

    // 4th active pending hold is blocked cleanly with 422 and zero quota lock
    app.post(format!("/events/{}/checkout", paid_events[3].slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tiers[3].id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Keempat", "nim": null }]
        }))
        .await
        .assert_unprocessable();

    let tier4_check = TicketTier::find_or_fail(paid_tiers[3].id).await?;
    assert_eq!(tier4_check.reserved_count, 0);

    // Free tier still succeeds immediately without counting against pending holds
    app.post(format!("/events/{}/checkout", free_event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Gratis", "nim": null }]
        }))
        .await
        .assert_redirect_to("/tickets");

    // Cancel first pending order -> 4th event hold now succeeds
    let first_order = Order::query()
        .filter(Order::user_id.eq(buyer.id) & Order::event_id.eq(paid_events[0].id))
        .first()
        .await?
        .expect("first pending order must exist");

    app.post(format!("/orders/{}/cancel", first_order.order_code))
        .acting_as(&buyer)
        .await
        .assert_redirect();

    app.post(format!("/events/{}/checkout", paid_events[3].slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tiers[3].id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Keempat Ulang", "nim": null }]
        }))
        .await
        .assert_redirect();

    // Travel past 15-minute expiry -> all 3 active pending holds expire automatically on next checkout
    app.travel(16.minutes());

    app.post(format!("/events/{}/checkout", paid_events[0].slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tiers[0].id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Baru", "nim": null }]
        }))
        .await
        .assert_redirect();

    let expired_order_2 = Order::query()
        .filter(Order::user_id.eq(buyer.id) & Order::event_id.eq(paid_events[1].id))
        .first()
        .await?
        .expect("order on event 2 must exist");
    assert_eq!(expired_order_2.status, OrderStatus::Expired);

    let reclaimed_tier_2 = TicketTier::find_or_fail(paid_tiers[1].id).await?;
    assert_eq!(reclaimed_tier_2.reserved_count, 0);

    Ok(())
}
