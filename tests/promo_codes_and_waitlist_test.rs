use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use app::domain::unesa::{EventStatus, OrderStatus, PaymentMethod, PromoDiscountType};
use app::jobs::NotifyWaitlistJob;
use app::models::{
    AuditLog, Event, EventWaitlist, Order, OrderAttendee, Organizer, OrganizerMember, PromoCode, Ticket, TicketTier,
    User,
};
use app::services::event_lifecycle::transition_event_status;
use app::services::ordering::{
    OrderError, ReserveTicketsParams, cancel_pending_order, release_all_expired_orders, reserve_tickets,
};
use laravel::mail::Message;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel::{db, mail, queue};

struct TempSqliteCleanup(PathBuf);

impl Drop for TempSqliteCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

#[laravel::test]
async fn tier_sales_window_crud_and_checkout_enforcement_work(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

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

    let future_start = now.plus(2.days()).to_string();
    let future_end = now.plus(5.days()).to_string();

    // Invalid window: sales_end_at <= sales_start_at returns 422
    app.post(format!("/organizer/events/{}/tiers", event.slug))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({
            "name": "Invalid Window",
            "price_idr": 15_000,
            "quota": 10,
            "max_per_order": 2,
            "sales_start_at": future_end,
            "sales_end_at": future_start,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sales_end_at"]);

    // Organizer creates Early Bird tier with future sales window (not open yet)
    app.post(format!("/organizer/events/{}/tiers", event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "Early Bird",
            "price_idr": 20_000,
            "quota": 20,
            "max_per_order": 2,
            "sales_start_at": future_start,
            "sales_end_at": future_end,
            "is_active": true,
            "sort_order": 1,
        }))
        .await
        .assert_redirect();

    let early_tier = TicketTier::first_where(TicketTier::event_id.eq(event.id) & TicketTier::name.eq("Early Bird"))
        .await?
        .expect("Early Bird tier must exist");
    assert!(early_tier.sales_start_at.is_some());
    assert!(early_tier.sales_end_at.is_some());

    // Checkout before sales_start_at fails with 422
    let buyer = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": early_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Andi Mahasiswa", "nim": "23051204001" }]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // Update tier with ended sales window -> checkout after sales_end_at fails with 422
    let past_start = now.minus(5.days()).to_string();
    let past_end = now.minus(1.hours()).to_string();
    app.patch(format!("/organizer/events/{}/tiers/{}", event.slug, early_tier.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Early Bird",
            "price_idr": 20_000,
            "quota": 20,
            "max_per_order": 2,
            "sales_start_at": past_start,
            "sales_end_at": past_end,
            "is_active": true,
            "sort_order": 1,
        }))
        .await
        .assert_redirect();

    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": early_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Andi Mahasiswa", "nim": "23051204001" }]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // Sending empty strings clears sales_start_at and sales_end_at to None -> checkout succeeds
    app.patch(format!("/organizer/events/{}/tiers/{}", event.slug, early_tier.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Early Bird",
            "price_idr": 20_000,
            "quota": 20,
            "max_per_order": 2,
            "sales_start_at": "",
            "sales_end_at": "",
            "is_active": true,
            "sort_order": 1,
        }))
        .await
        .assert_redirect();

    let cleared_tier = TicketTier::find_or_fail(early_tier.id).await?;
    assert!(cleared_tier.sales_start_at.is_none());
    assert!(cleared_tier.sales_end_at.is_none());

    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": early_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Andi Mahasiswa", "nim": "23051204001" }]
        }))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn organizer_promo_crud_rbac_and_discount_checkout_math_work(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let manager = User::factory().unesa_student().create().await?;
    OrganizerMember::factory()
        .for_(OrganizerMember::organizer, &org)
        .for_(OrganizerMember::user, &manager)
        .manager()
        .create()
        .await?;
    let scanner = User::factory().unesa_student().create().await?;
    OrganizerMember::factory()
        .for_(OrganizerMember::organizer, &org)
        .for_(OrganizerMember::user, &scanner)
        .scanner_staff()
        .create()
        .await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(30_000)
        .state(|t, _| t.quota(50).max_per_order(4))
        .create()
        .await?;

    // Scanner staff receives 403 on promo mutations
    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "code": "SCANNER10",
            "discount_type": "percent",
            "discount_value": 10,
            "max_uses": 5,
        }))
        .await
        .assert_forbidden();

    // Manager creates fixed_idr promo (normalized uppercase) and percent promo
    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&manager)
        .json(json!({
            "code": "  potong50k ",
            "discount_type": "fixed_idr",
            "discount_value": 50_000,
            "max_uses": 5,
            "expires_at": now.plus(3.days()).to_string(),
        }))
        .await
        .assert_redirect_to(format!("/organizer/events/{}", event.slug));

    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "hemat20",
            "discount_type": "percent",
            "discount_value": 20,
            "max_uses": 10,
        }))
        .await
        .assert_redirect();

    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "gratis100",
            "discount_type": "percent",
            "discount_value": 100,
            "max_uses": 5,
        }))
        .await
        .assert_redirect();

    let fixed_promo = PromoCode::first_where(PromoCode::event_id.eq(event.id) & PromoCode::code.eq("POTONG50K"))
        .await?
        .expect("normalized POTONG50K promo must exist");
    assert_eq!(fixed_promo.discount_type, PromoDiscountType::FixedIdr);
    assert_eq!(fixed_promo.discount_value, 50_000);
    assert!(fixed_promo.is_active);

    // Invalid percent > 100 returns 422
    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({
            "code": "OVER150",
            "discount_type": "percent",
            "discount_value": 150,
            "max_uses": 5,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["discount_value"]);

    // 1) Percent promo reduces subtotal cleanly (qty=2 * 30_000 = 60_000, 20% off = 12_000 -> total 48_000)
    let buyer1 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer1)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Buyer Satu A", "nim": null },
                { "name": "Buyer Satu B", "nim": null }
            ],
            "promo_code": "HEMAT20",
        }))
        .await
        .assert_redirect();

    let order1 = Order::first_where(Order::user_id.eq(buyer1.id))
        .await?
        .expect("order1 must exist");
    assert_eq!(order1.unit_price_idr, 30_000);
    assert_eq!(order1.discount_idr, 12_000);
    assert_eq!(order1.total_idr, 48_000);
    assert_eq!(order1.status, OrderStatus::Pending);

    // 2) Fixed promo exceeding subtotal clamps total_idr >= 0 AND settles immediately to Paid!
    // (qty=1 * 30_000 - 50_000 => discount_idr=30_000, total_idr=0 -> Paid + tickets issued)
    let buyer2 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer2)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Dua", "nim": null }],
            "promo_code": "potong50k",
        }))
        .await
        .assert_redirect_to("/tickets");

    let order2 = Order::first_where(Order::user_id.eq(buyer2.id))
        .await?
        .expect("order2 must exist");
    assert_eq!(order2.promo_code_id, Some(fixed_promo.id));
    assert_eq!(order2.discount_idr, 30_000);
    assert_eq!(order2.total_idr, 0);
    assert_eq!(order2.status, OrderStatus::Paid);
    assert_eq!(order2.payment_method, PaymentMethod::Free);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order2.id)).count().await?, 1);

    // 3) 100%-off percent promo settles immediately to Paid!
    let buyer3 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer3)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Buyer Tiga A", "nim": null },
                { "name": "Buyer Tiga B", "nim": null }
            ],
            "promo_code": "GRATIS100",
        }))
        .await
        .assert_redirect_to("/tickets");

    let order3 = Order::first_where(Order::user_id.eq(buyer3.id))
        .await?
        .expect("order3 must exist");
    assert_eq!(order3.discount_idr, 60_000);
    assert_eq!(order3.total_idr, 0);
    assert_eq!(order3.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order3.id)).count().await?, 2);

    // Used promo cannot be deleted (422), and max_uses cannot be lowered below used_count (422)
    app.delete(format!("/organizer/events/{}/promos/{}", event.slug, fixed_promo.id))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Use fixed_promo a second time so used_count == 2, then lowering max_uses to 1 returns 422
    let buyer4 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer4)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Empat", "nim": null }],
            "promo_code": "POTONG50K",
        }))
        .await
        .assert_redirect_to("/tickets");
    app.patch(format!("/organizer/events/{}/promos/{}", event.slug, fixed_promo.id))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({ "max_uses": 1 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["max_uses"]);

    // 4) Expired promo and cross-event promo return 422
    let expired_promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .state(move |p, _| p.code("EXPIRED10").expires_at(Some(now.minus(5.minutes()))))
        .create()
        .await?;
    let other_event = Event::factory().published().create().await?;
    let other_promo = PromoCode::factory()
        .for_(PromoCode::event, &other_event)
        .state(|p, _| p.code("OTHER20"))
        .create()
        .await?;
    let buyer_bad_promo = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_bad_promo)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Bad Promo User", "nim": null }],
            "promo_code": expired_promo.code,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["promo_code"]);
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_bad_promo)
        .header("accept", "application/json")
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Cross Event User", "nim": null }],
            "promo_code": other_promo.code,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["promo_code"]);

    // Partial PATCH with is_active preserves expires_at; PATCH with expires_at: "" clears it
    assert!(fixed_promo.expires_at.is_some());
    app.patch(format!("/organizer/events/{}/promos/{}", event.slug, fixed_promo.id))
        .acting_as(&owner)
        .json(json!({ "is_active": false }))
        .await
        .assert_redirect();
    let toggled_promo = PromoCode::find_or_fail(fixed_promo.id).await?;
    assert!(!toggled_promo.is_active);
    assert!(
        toggled_promo.expires_at.is_some(),
        "omitting expires_at on PATCH must preserve existing expires_at"
    );

    app.patch(format!("/organizer/events/{}/promos/{}", event.slug, fixed_promo.id))
        .acting_as(&owner)
        .json(json!({ "expires_at": "" }))
        .await
        .assert_redirect();
    assert!(PromoCode::find_or_fail(fixed_promo.id).await?.expires_at.is_none());

    // Organizer show page exposes promo_codes prop cleanly
    app.get(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .has("event.promo_codes");

    // Unused promo CAN be deleted
    let unused_promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .state(|p, _| p.code("UNUSED99"))
        .create()
        .await?;
    app.delete(format!("/organizer/events/{}/promos/{}", event.slug, unused_promo.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    app.assert_model_missing(&unused_promo).await;

    let promo_audit_actions: Vec<String> = AuditLog::query()
        .filter(AuditLog::target_type.eq("promo_code"))
        .order_by(AuditLog::id.asc())
        .pluck(AuditLog::action)
        .await?;
    assert!(promo_audit_actions.contains(&"promo.create".to_string()));
    assert!(promo_audit_actions.contains(&"promo.update".to_string()));
    assert!(promo_audit_actions.contains(&"promo.delete".to_string()));

    // Scanner cannot delete promos (403); suspended organizer cannot mutate promos (403)
    app.delete(format!("/organizer/events/{}/promos/{}", event.slug, fixed_promo.id))
        .acting_as(&scanner)
        .await
        .assert_forbidden();

    let mut org_susp = org.clone();
    update!(org_susp {
        status: app::domain::unesa::OrganizerStatus::Suspended,
    })
    .await?;
    app.post(format!("/organizer/events/{}/promos", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "SUSPENDED10",
            "discount_type": "percent",
            "discount_value": 10,
            "max_uses": 5,
        }))
        .await
        .assert_forbidden();

    // DB CHECK constraints on promo_codes reject negative discount_value, max_uses < 1, used_count > max_uses
    let neg_disc_err = db::query!("UPDATE promo_codes SET discount_value = -1 WHERE id = {fixed_promo.id}")
        .update()
        .await
        .expect_err("negative discount_value must fail CHECK constraint");
    assert!(db::is_check_violation(&neg_disc_err));
    let zero_max_err = db::query!("UPDATE promo_codes SET max_uses = 0, used_count = 0 WHERE id = {fixed_promo.id}")
        .update()
        .await
        .expect_err("max_uses < 1 must fail CHECK constraint");
    assert!(db::is_check_violation(&zero_max_err));
    let over_used_err = db::query!("UPDATE promo_codes SET used_count = max_uses + 1 WHERE id = {fixed_promo.id}")
        .update()
        .await
        .expect_err("used_count > max_uses must fail CHECK constraint");
    assert!(db::is_check_violation(&over_used_err));

    Ok(())
}

#[laravel::test]
async fn promo_code_five_way_concurrency_and_restore_on_cancel_and_expiry_work() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-promo-race-{}-{unique}.sqlite", std::process::id()));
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

    app.command("migrate").await.assert_successful();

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
                .paid(40_000)
                .state(|t, _| t.quota(20).max_per_order(4))
                .create()
                .await?;
            let promo = PromoCode::factory()
                .for_(PromoCode::event, &ev)
                .state(|p, _| {
                    p.code("ONCEONLY")
                        .discount_type(PromoDiscountType::FixedIdr)
                        .discount_value(10_000)
                        .max_uses(1)
                })
                .create()
                .await?;

            let mut buyer_ids = Vec::with_capacity(5);
            for _ in 0..5 {
                let u = User::factory().unesa_student().create().await?;
                buyer_ids.push(u.id);
            }

            let mut handles = Vec::with_capacity(5);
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
                                attendees: vec![OrderAttendee {
                                    name: format!("Peserta {user_id}"),
                                    nim: None,
                                    custom_answers: Default::default(),
                                }],
                                promo_code: Some("ONCEONLY".to_string()),
                                now: laravel::now().timestamp(),
                            })
                            .await
                        })
                        .await
                }));
            }

            let mut winners = Vec::new();
            let mut validation_failures = 0usize;
            for h in handles {
                match h.await.expect("spawned promo checkout task panicked") {
                    Ok(order) => winners.push(order),
                    Err(OrderError::Validation {
                        field: "promo_code", ..
                    }) => validation_failures += 1,
                    Err(other) => panic!("unexpected checkout error during promo race: {other:?}"),
                }
            }

            assert_eq!(winners.len(), 1, "strictly 1 redemption may succeed for max_uses=1");
            assert_eq!(
                validation_failures, 4,
                "remaining 4 racers must get 422 promo validation error"
            );
            assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 1);
            assert_eq!(TicketTier::find_or_fail(tier.id).await?.reserved_count, 1);

            let winning_order = &winners[0];
            assert_eq!(winning_order.total_idr, 30_000);
            assert_eq!(winning_order.discount_idr, 10_000);

            // Cancelling the pending order restores used_count == 0
            cancel_pending_order(winning_order.id, winning_order.user_id, laravel::now().timestamp())
                .await
                .expect("cancel pending order must succeed");
            assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 0);
            assert_eq!(TicketTier::find_or_fail(tier.id).await?.reserved_count, 0);

            // Re-reserve using the restored promo code, then expire concurrently (2-way) -> used_count == 0 idempotently
            let second_buyer = User::factory().unesa_student().create().await?;
            let second_order = reserve_tickets(ReserveTicketsParams {
                user_id: second_buyer.id,
                event_id: ev.id,
                ticket_tier_id: tier.id,
                quantity: 1,
                attendees: vec![OrderAttendee {
                    name: "Second Buyer".into(),
                    nim: None,
                    custom_answers: Default::default(),
                }],
                promo_code: Some("onceonly".to_string()),
                now: laravel::now().timestamp(),
            })
            .await
            .expect("restored promo code must be redeemable again");
            assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 1);

            let expired_ts =
                app::services::sqlite_tx::format_sqlite_timestamp(laravel::now().minus(1.minutes()).timestamp());
            let check_now = laravel::now().timestamp();
            db::query!("UPDATE orders SET expires_at = {expired_ts} WHERE id = {second_order.id}")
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
            assert_eq!(c1 + c2, 1, "expired order must release strictly once");
            assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 0);

            Ok(())
        })
        .await
}

#[laravel::test]
async fn sold_out_waitlist_join_validation_and_notify_job_dispatch_work(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let now = laravel::now().timestamp();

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

    let available_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(25_000)
        .state(|t, _| t.name("Tersedia").quota(5))
        .create()
        .await?;
    let sold_out_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(30_000)
        .state(|t, _| t.name("Early Sold Out").quota(1))
        .create()
        .await?;

    let first_buyer = User::factory().unesa_student().create().await?;
    let waiter = User::factory().unesa_student().create().await?;

    // Joining waitlist on tier with available quota fails with 422
    app.post(format!("/events/{}/tiers/{}/waitlist", event.slug, available_tier.id))
        .acting_as(&waiter)
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid(&["waitlist"]);

    // Reserve the 1 available seat on sold_out_tier -> now available_quota == 0
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&first_buyer)
        .json(json!({
            "ticket_tier_id": sold_out_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "First Buyer", "nim": null }]
        }))
        .await
        .assert_redirect();
    assert_eq!(TicketTier::find_or_fail(sold_out_tier.id).await?.available_quota(), 0);

    // Joining waitlist on sold-out tier succeeds and is idempotent
    app.post(format!("/events/{}/tiers/{}/waitlist", event.slug, sold_out_tier.id))
        .acting_as(&waiter)
        .await
        .assert_redirect_to(format!("/events/{}", event.slug));
    app.post(format!("/events/{}/tiers/{}/waitlist", event.slug, sold_out_tier.id))
        .acting_as(&waiter)
        .await
        .assert_redirect_to(format!("/events/{}", event.slug));

    assert_eq!(
        EventWaitlist::query()
            .filter(EventWaitlist::ticket_tier_id.eq(sold_out_tier.id) & EventWaitlist::user_id.eq(waiter.id))
            .count()
            .await?,
        1
    );

    // Public event detail exposes waitlisted_tier_ids for authenticated waiter
    let event_page = app
        .get(format!("/events/{}", event.slug))
        .acting_as(&waiter)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(
        event_page.page().props["waitlisted_tier_ids"],
        json!([sold_out_tier.id])
    );

    // NotifyWaitlistJob skips while quota is still 0
    {
        let mail = mail::fake();
        app.job(NotifyWaitlistJob {
            event_id: event.id,
            ticket_tier_id: sold_out_tier.id,
        })
        .await
        .assert_succeeded();
        mail.assert_nothing_sent();
    }

    let pending_order =
        Order::first_where(Order::user_id.eq(first_buyer.id) & Order::ticket_tier_id.eq(sold_out_tier.id))
            .await?
            .expect("pending order must exist");

    // Cancelling pending order dispatches NotifyWaitlistJob after commit
    {
        let queue = queue::fake();
        app.post(format!("/orders/{}/cancel", pending_order.order_code))
            .acting_as(&first_buyer)
            .await
            .assert_redirect();

        queue.assert_pushed_times::<NotifyWaitlistJob>(1);
        queue.assert_pushed_where::<NotifyWaitlistJob>(|job| {
            job.event_id == event.id && job.ticket_tier_id == sold_out_tier.id
        });
    }

    // Running NotifyWaitlistJob emails waiter in Bahasa Indonesia and sets notified_at atomically
    {
        let mail = mail::fake();
        app.job(NotifyWaitlistJob {
            event_id: event.id,
            ticket_tier_id: sold_out_tier.id,
        })
        .await
        .assert_succeeded();

        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| {
            let text = m.text().unwrap_or_default();
            m.has_to(&waiter.email)
                && m.subject().contains(&event.title)
                && text.contains(&sold_out_tier.name)
                && !text.to_ascii_lowercase().contains("resmi unesa")
                && !text.contains('—')
                && !text.contains('–')
        });
    }

    let entry_after = EventWaitlist::first_where(
        EventWaitlist::ticket_tier_id.eq(sold_out_tier.id) & EventWaitlist::user_id.eq(waiter.id),
    )
    .await?
    .expect("waitlist entry must exist");
    assert!(entry_after.notified_at.is_some());

    // Second run is idempotent (no duplicate email)
    {
        let mail = mail::fake();
        app.job(NotifyWaitlistJob {
            event_id: event.id,
            ticket_tier_id: sold_out_tier.id,
        })
        .await
        .assert_succeeded();
        mail.assert_nothing_sent();
    }

    // Expiry path: waiter2 joins when sold out again, expired order release dispatches & notifies
    let second_buyer = User::factory().unesa_student().create().await?;
    let waiter2 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&second_buyer)
        .json(json!({
            "ticket_tier_id": sold_out_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Second Buyer", "nim": null }]
        }))
        .await
        .assert_redirect();
    app.post(format!("/events/{}/tiers/{}/waitlist", event.slug, sold_out_tier.id))
        .acting_as(&waiter2)
        .await
        .assert_redirect();

    let order_to_expire =
        Order::first_where(Order::user_id.eq(second_buyer.id) & Order::status.eq(OrderStatus::Pending))
            .await?
            .expect("order to expire must exist");
    let mut order_mut = order_to_expire.clone();
    update!(order_mut {
        expires_at: now.minus(2.minutes()),
    })
    .await?;

    {
        let mail = mail::fake();
        let released = release_all_expired_orders(now).await?;
        assert_eq!(released, 1);

        // Sync queue in tests runs NotifyWaitlistJob immediately and emails waiter2
        mail.assert_sent_times::<Message>(1);
        mail.assert_sent_where::<Message>(|m| m.has_to(&waiter2.email));
    }

    // Previously-notified waiter can re-join waitlist if tier sells out again (notified_at resets to NULL)
    let buyer_regrab = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_regrab)
        .json(json!({
            "ticket_tier_id": sold_out_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Regrab Buyer", "nim": null }]
        }))
        .await
        .assert_redirect();
    app.post(format!("/events/{}/tiers/{}/waitlist", event.slug, sold_out_tier.id))
        .acting_as(&waiter)
        .await
        .assert_redirect();
    let rejoined = EventWaitlist::first_where(
        EventWaitlist::ticket_tier_id.eq(sold_out_tier.id) & EventWaitlist::user_id.eq(waiter.id),
    )
    .await?
    .expect("rejoined entry");
    assert!(rejoined.notified_at.is_none());

    // Cancelling event restores promo_codes.used_count on any pending orders and causes NotifyWaitlistJob to skip
    let promo_cancel_ev = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .state(|p, _| p.code("EVCANCEL1").max_uses(5))
        .create()
        .await?;
    let promo_buyer = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&promo_buyer)
        .json(json!({
            "ticket_tier_id": available_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Promo Cancel Buyer", "nim": null }],
            "promo_code": "EVCANCEL1",
        }))
        .await
        .assert_redirect();
    assert_eq!(PromoCode::find_or_fail(promo_cancel_ev.id).await?.used_count, 1);

    transition_event_status(event.id, EventStatus::Closed, None).await?;
    {
        let mail = mail::fake();
        app.job(NotifyWaitlistJob {
            event_id: event.id,
            ticket_tier_id: sold_out_tier.id,
        })
        .await
        .assert_succeeded();
        mail.assert_nothing_sent();
    }

    transition_event_status(event.id, EventStatus::Cancelled, None).await?;
    assert_eq!(PromoCode::find_or_fail(promo_cancel_ev.id).await?.used_count, 0);

    {
        let mail = mail::fake();
        app.job(NotifyWaitlistJob {
            event_id: event.id,
            ticket_tier_id: sold_out_tier.id,
        })
        .await
        .assert_succeeded();
        mail.assert_nothing_sent();
    }

    Ok(())
}
