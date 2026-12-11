#[cfg(feature = "sqlite")]
use std::path::PathBuf;
#[cfg(feature = "sqlite")]
use std::time::{SystemTime, UNIX_EPOCH};

use app::domain::unesa::{OrderStatus, PaymentMethod};
use app::models::{Event, Order, Organizer, Ticket, TicketTier, User};
#[cfg(feature = "sqlite")]
use app::services::ordering::{OrderError, ReserveTicketsParams, release_all_expired_orders, reserve_tickets};
use app::services::payment::{PaymentProvider, SimulatedQrisProvider};
use app::services::ticket_crypto::{QrVerifyError, generate_ticket_code, sign_qr_payload, verify_qr_payload};
#[cfg(feature = "sqlite")]
use laravel::db;
use laravel::testing::prelude::*;
#[cfg(feature = "sqlite")]
use laravel::time::{Dates, ToSpan};

#[cfg(feature = "sqlite")]
struct TempSqliteCleanup(PathBuf);

#[cfg(feature = "sqlite")]
impl Drop for TempSqliteCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

#[cfg(feature = "sqlite")]
async fn apply_all_schema_for_temp_db(app: &Application) -> laravel::Result<()> {
    app.command("migrate").await.assert_successful();
    Ok(())
}

#[test]
fn ticket_crypto_signs_and_verifies_hmac_qr_payloads_with_constant_time_check() {
    let key = b"nesavent-test-signing-key-32bytes";
    let code = generate_ticket_code();
    assert!(code.starts_with("NSV-"));

    let payload = sign_qr_payload(key, 42, &code);
    let parts: Vec<&str> = payload.split('.').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], "v1");
    assert_eq!(parts[1], code);
    assert_eq!(parts[2].len(), 32);
    assert!(
        parts[2]
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );

    let verified = verify_qr_payload(key, 42, &payload).expect("genuine payload must verify");
    assert_eq!(verified, code);

    assert!(matches!(
        verify_qr_payload(key, 99, &payload),
        Err(QrVerifyError::InvalidSignature)
    ));

    let mut chars: Vec<char> = payload.chars().collect();
    let last = chars.len() - 1;
    chars[last] = if chars[last] == '0' { '1' } else { '0' };
    let tampered: String = chars.into_iter().collect();
    assert!(matches!(
        verify_qr_payload(key, 42, &tampered),
        Err(QrVerifyError::InvalidSignature)
    ));
    assert!(matches!(
        verify_qr_payload(key, 42, "bad-payload"),
        Err(QrVerifyError::InvalidFormat)
    ));

    let provider = SimulatedQrisProvider;
    let qris_ref = provider.create_qris_reference("ORD-ABC123", 25_000);
    let qris_qr = provider.build_qris_payload("ORD-ABC123", &qris_ref, 25_000);
    assert!(qris_ref.contains("ORD-ABC123"));
    assert!(qris_qr.contains("ORD-ABC123"));
}

#[laravel::test]
async fn checkout_free_tier_fast_path_and_unesa_only_and_per_user_cap(app: Application) -> laravel::Result<()> {
    let org_owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .unesa_only()
        .create()
        .await?;
    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(50).max_per_order(4))
        .create()
        .await?;

    // Non-UNESA user blocked on unesa_only event
    let non_unesa = User::factory().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&non_unesa)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Budi Umum", "nim": null }]
        }))
        .await
        .assert_unprocessable();

    // User with @mhs.unesa.ac.id email OR completed NIM+faculty succeeds (free tier -> instant paid + tickets)
    let student = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&student)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 3,
            "attendees": [
                { "name": "Rani Mahasiswa", "nim": "23051204001" },
                { "name": "Dimas Pratama", "nim": "23051204002" },
                { "name": "Sinta Putri", "nim": null }
            ]
        }))
        .await
        .assert_redirect_to("/tickets");

    let refreshed_tier = TicketTier::find_or_fail(free_tier.id).await?;
    assert_eq!(refreshed_tier.sold_count, 3);
    assert_eq!(refreshed_tier.reserved_count, 0);

    let orders = Order::query()
        .filter(Order::user_id.eq(student.id) & Order::ticket_tier_id.eq(free_tier.id))
        .get()
        .await?;
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0].status, OrderStatus::Paid);
    assert_eq!(orders[0].payment_method, PaymentMethod::Free);

    // /tickets lists all 3 valid tickets with signed QR payloads
    let tickets_page = app
        .get("/tickets")
        .acting_as(&student)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(tickets_page.page().component, "Tickets/Index");
    assert_eq!(
        tickets_page.page().props["tickets"].as_array().map(|a| a.len()),
        Some(3)
    );
    tickets_page.has("tickets.0.qr_payload").has("tickets.0.ticket_code");

    // Per-user cap across orders: 3 already bought, max_per_order = 4, buying +2 returns 422
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&student)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Rani Mahasiswa", "nim": "23051204001" },
                { "name": "Teman Kedua", "nim": null }
            ]
        }))
        .await
        .assert_unprocessable();

    // User with non-UNESA email but completed valid NIM + faculty ALSO passes unesa_only
    let gmail_with_nim = User::factory()
        .state(|u, _| {
            u.email("alumni.aktif@gmail.com")
                .nim(Some("24051204099"))
                .faculty(Some(app::domain::unesa::Faculty::FT))
        })
        .create()
        .await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&gmail_with_nim)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Mahasiswa NIM Terverifikasi", "nim": "24051204099" }]
        }))
        .await
        .assert_redirect_to("/tickets");

    Ok(())
}

#[laravel::test]
async fn checkout_simulated_qris_pay_cancel_and_status_guards_work(app: Application) -> laravel::Result<()> {
    let org_owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(25_000)
        .state(|t, _| t.quota(10).max_per_order(4))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let other_user = User::factory().unesa_student().create().await?;

    // Paid checkout reserves quota -> redirects to /orders/{code}/pay
    let resp = app
        .post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Peserta Satu", "nim": "23051204011" },
                { "name": "Peserta Dua", "nim": "23051204012" }
            ]
        }))
        .await;
    resp.assert_redirect();

    let order = Order::query()
        .filter(Order::user_id.eq(buyer.id))
        .order_by(Order::id.desc())
        .first()
        .await?
        .expect("order created");
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(order.total_idr, 50_000);
    resp.assert_redirect_to(format!("/orders/{}/pay", order.order_code));

    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 2);

    // Owner views pay page; another user gets 403 on view/pay/cancel
    let pay_page = app
        .get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(pay_page.page().component, "Orders/Pay");
    pay_page.equals("is_simulation", true).has("qris_payload");

    app.get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&other_user)
        .await
        .assert_forbidden();
    app.post(format!("/orders/{}/pay/simulate", order.order_code))
        .acting_as(&other_user)
        .await
        .assert_forbidden();
    app.post(format!("/orders/{}/cancel", order.order_code))
        .acting_as(&other_user)
        .await
        .assert_forbidden();

    // Closing event does NOT block pending payment within 15-minute window
    let mut ev_mut = event.clone();
    laravel::model::update!(ev_mut {
        status: app::domain::unesa::EventStatus::Closed,
    })
    .await?;

    app.post(format!("/orders/{}/pay/simulate", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_redirect_to("/tickets");

    let paid_order = Order::find_or_fail(order.id).await?;
    assert_eq!(paid_order.status, OrderStatus::Paid);
    let tier_after = TicketTier::find_or_fail(paid_tier.id).await?;
    assert_eq!(tier_after.reserved_count, 0);
    assert_eq!(tier_after.sold_count, 2);

    let issued_tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;
    assert_eq!(issued_tickets.len(), 2);
    assert_eq!(issued_tickets[0].attendee_name, "Peserta Satu");
    assert_eq!(issued_tickets[1].attendee_nim.as_deref(), Some("23051204012"));

    // Confirming an expired order returns 422
    let mut ev_open = Event::find_or_fail(event.id).await?;
    laravel::model::update!(ev_open {
        status: app::domain::unesa::EventStatus::Published,
    })
    .await?;

    let expired_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &ev_open)
        .for_(Order::ticket_tier, &paid_tier)
        .expired()
        .create()
        .await?;
    app.post(format!("/orders/{}/pay/simulate", expired_order.order_code))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Pending order on suspended organizer event cannot simulate-pay (422)
    let suspended_owner = User::factory().unesa_student().create().await?;
    let suspended_org = Organizer::factory()
        .for_(Organizer::user, &suspended_owner)
        .suspended()
        .create()
        .await?;
    let susp_ev = Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .create()
        .await?;
    let susp_tier = TicketTier::factory().for_(TicketTier::event, &susp_ev).create().await?;
    let susp_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &susp_ev)
        .for_(Order::ticket_tier, &susp_tier)
        .create()
        .await?;
    app.post(format!("/orders/{}/pay/simulate", susp_order.order_code))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Pending order on cancelled event cannot simulate-pay (422)
    let cancelled_ev = Event::factory()
        .for_(Event::organizer, &org)
        .cancelled()
        .create()
        .await?;
    let cancelled_tier = TicketTier::factory()
        .for_(TicketTier::event, &cancelled_ev)
        .create()
        .await?;
    let cancelled_ev_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &cancelled_ev)
        .for_(Order::ticket_tier, &cancelled_tier)
        .create()
        .await?;
    app.post(format!("/orders/{}/pay/simulate", cancelled_ev_order.order_code))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Buyer can cancel pending order and release reserved_count
    let tier_cancel = TicketTier::factory()
        .for_(TicketTier::event, &ev_open)
        .paid(15_000)
        .state(|t, _| t.quota(5).reserved_count(0))
        .create()
        .await?;
    app.post(format!("/events/{}/checkout", ev_open.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": tier_cancel.id,
            "quantity": 2,
            "attendees": [{ "name": "A" }, { "name": "B" }]
        }))
        .await
        .assert_redirect();
    assert_eq!(TicketTier::find_or_fail(tier_cancel.id).await?.reserved_count, 2);

    let pending_to_cancel = Order::query()
        .filter(Order::user_id.eq(buyer.id) & Order::ticket_tier_id.eq(tier_cancel.id))
        .first()
        .await?
        .expect("pending order");
    app.post(format!("/orders/{}/cancel", pending_to_cancel.order_code))
        .acting_as(&buyer)
        .await
        .assert_redirect();
    assert_eq!(
        Order::find_or_fail(pending_to_cancel.id).await?.status,
        OrderStatus::Cancelled
    );
    assert_eq!(TicketTier::find_or_fail(tier_cancel.id).await?.reserved_count, 0);

    Ok(())
}

#[cfg(feature = "sqlite")]
#[laravel::test]
async fn checkout_ten_way_concurrency_prevents_oversell_and_expiry_release_is_idempotent() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-race-{}-{unique}.sqlite", std::process::id()));
    let _cleanup = TempSqliteCleanup(db_path.clone());
    let db_url = format!("sqlite://{}?mode=rwc", db_path.display());

    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "concurrency"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", db_url.as_str()),
            ("DB_MAX_CONNECTIONS", "4"),
        ])
        .create();

    apply_all_schema_for_temp_db(&app).await?;

    let app_outer = app.clone();
    app_outer
        .scope(async || -> laravel::Result<()> {
            let org_owner = User::factory().unesa_student().create().await?;
            let org = Organizer::factory()
                .for_(Organizer::user, &org_owner)
                .approved()
                .create()
                .await?;
            let ev = Event::factory()
                .for_(Event::organizer, &org)
                .published()
                .create()
                .await?;
            let tier = TicketTier::factory()
                .for_(TicketTier::event, &ev)
                .paid(20_000)
                .state(|t, _| t.quota(2).max_per_order(4))
                .create()
                .await?;

            let mut buyer_ids = Vec::with_capacity(10);
            for _ in 0..10 {
                let u = User::factory().unesa_student().create().await?;
                buyer_ids.push(u.id);
            }

            // 1) 10-way concurrent checkout for qty=1 against quota=2
            let mut handles = Vec::with_capacity(10);
            for user_id in buyer_ids {
                let app_clone = app.clone();
                let event_id = ev.id;
                let tier_id = tier.id;
                handles.push(tokio::spawn(async move {
                    app_clone
                        .scope(async || {
                            reserve_tickets(ReserveTicketsParams {
                                user_id,
                                event_id,
                                ticket_tier_id: tier_id,
                                quantity: 1,
                                attendees: vec![app::models::OrderAttendee {
                                    name: format!("Peserta {user_id}"),
                                    nim: None,
                                    custom_answers: Default::default(),
                                }],
                                promo_code: None,
                                now: laravel::now().timestamp(),
                            })
                            .await
                        })
                        .await
                }));
            }

            let mut successes = 0usize;
            let mut quota_failures = 0usize;
            for h in handles {
                match h.await.expect("spawned checkout task panicked") {
                    Ok(_) => successes += 1,
                    Err(OrderError::QuotaExhausted) => quota_failures += 1,
                    Err(other) => panic!("unexpected checkout error during race: {other:?}"),
                }
            }
            assert_eq!(successes, 2, "strictly 2 concurrent checkouts may win quota=2");
            assert_eq!(quota_failures, 8, "remaining 8 must fail with quota exhausted");

            let tier_after_race = TicketTier::find_or_fail(tier.id).await?;
            assert_eq!(tier_after_race.sold_count + tier_after_race.reserved_count, 2);

            // 2) Backdate both pending orders to expired and run 2-way concurrent release_all_expired_orders
            let expired_ts =
                app::services::sqlite_tx::format_sqlite_timestamp(laravel::now().minus(1.minutes()).timestamp());
            let check_now = laravel::now().timestamp();
            db::query!("UPDATE orders SET expires_at = {expired_ts} WHERE status = 'pending'")
                .update()
                .await?;

            let app_r1 = app.clone();
            let app_r2 = app.clone();
            let r1 =
                tokio::spawn(async move { app_r1.scope(async || release_all_expired_orders(check_now).await).await });
            let r2 =
                tokio::spawn(async move { app_r2.scope(async || release_all_expired_orders(check_now).await).await });
            let c1 = r1.await.expect("expiry task 1 panicked").expect("expiry task 1 error");
            let c2 = r2.await.expect("expiry task 2 panicked").expect("expiry task 2 error");
            assert_eq!(c1 + c2, 2, "each expired order released strictly once across 2 racers");

            let tier_after_release = TicketTier::find_or_fail(tier.id).await?;
            assert_eq!(
                tier_after_release.reserved_count, 0,
                "reserved_count must never go negative"
            );
            assert_eq!(
                tier_after_release.available_quota(),
                2,
                "released quota must be reservable again"
            );

            let fresh_buyer = User::factory().unesa_student().create().await?;
            let re_reserved = reserve_tickets(ReserveTicketsParams {
                user_id: fresh_buyer.id,
                event_id: ev.id,
                ticket_tier_id: tier.id,
                quantity: 2,
                attendees: vec![
                    app::models::OrderAttendee {
                        name: "Buyer Reclaim 1".into(),
                        nim: None,
                        custom_answers: Default::default(),
                    },
                    app::models::OrderAttendee {
                        name: "Buyer Reclaim 2".into(),
                        nim: None,
                        custom_answers: Default::default(),
                    },
                ],
                promo_code: None,
                now: laravel::now().timestamp(),
            })
            .await
            .expect("released quota must be reservable again");
            assert_eq!(re_reserved.status, OrderStatus::Pending);
            assert_eq!(TicketTier::find_or_fail(tier.id).await?.reserved_count, 2);

            Ok(())
        })
        .await
}
