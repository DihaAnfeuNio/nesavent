use app::domain::unesa::{EventStatus, OrderStatus, PromoDiscountType};
use app::jobs::NotifyWaitlistJob;
use app::models::{Event, Order, Organizer, PromoCode, Ticket, TicketTier, User};
use app::services::event_lifecycle::transition_event_status;
use app::services::ordering::{
    WebhookSettlementOutcome, WebhookSettlementParams, cancel_pending_order, confirm_simulated_payment,
    release_all_expired_orders, settle_order_from_webhook,
};
use app::workflows::{OrderHoldResolution, OrderHoldWorkflow, hold_token};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{queue, workflow};

#[laravel::test]
async fn paid_checkout_starts_order_hold_workflow_and_free_checkout_does_not(app: Application) -> laravel::Result<()> {
    app.freeze_second();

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

    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .state(|t, _| t.quota(10).max_per_order(4))
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(25_000)
        .state(|t, _| t.quota(10).max_per_order(4))
        .create()
        .await?;
    let _promo_100 = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .state(|p, _| {
            p.code("GRATIS100")
                .discount_type(PromoDiscountType::Percent)
                .discount_value(100)
                .max_uses(5)
        })
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let workflows = workflow::fake();

    // Free tier checkout must NOT start OrderHoldWorkflow
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Gratis", "nim": null }]
        }))
        .await
        .assert_redirect_to("/tickets");
    workflows.assert_nothing_started();

    // 100% discounted paid tier settles immediately as free -> must NOT start OrderHoldWorkflow
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Promo 100", "nim": null }],
            "promo_code": "GRATIS100"
        }))
        .await
        .assert_redirect_to("/tickets");
    workflows.assert_nothing_started();

    // Paid checkout creating pending order MUST start OrderHoldWorkflow
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Peserta Berbayar", "nim": "23051204001" }]
        }))
        .await
        .assert_redirect();

    let pending_order = Order::query()
        .filter(Order::user_id.eq(buyer.id) & Order::status.eq(OrderStatus::Pending))
        .first()
        .await?
        .expect("pending order must exist");

    workflows.assert_started_times::<OrderHoldWorkflow>(1);
    workflows.assert_started_where::<OrderHoldWorkflow>(|wf| {
        wf.order_id == pending_order.id && wf.expires_at == pending_order.expires_at.as_second()
    });

    Ok(())
}

#[laravel::test]
async fn order_hold_workflow_timeout_releases_expired_order_restores_tier_and_promo_idempotently(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();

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
        .paid(30_000)
        .state(|t, _| t.quota(2).max_per_order(2))
        .create()
        .await?;
    let promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .state(|p, _| {
            p.code("POTONG10K")
                .discount_type(PromoDiscountType::FixedIdr)
                .discount_value(10_000)
                .max_uses(1)
        })
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;

    // Fake workflow starts during checkout so we can drive the workflow instance directly below
    let order = {
        let workflows = workflow::fake();
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer)
            .json(json!({
                "ticket_tier_id": paid_tier.id,
                "quantity": 2,
                "attendees": [
                    { "name": "Peserta Satu", "nim": "23051204011" },
                    { "name": "Peserta Dua", "nim": "23051204012" }
                ],
                "promo_code": "POTONG10K"
            }))
            .await
            .assert_redirect();
        workflows.assert_started_times::<OrderHoldWorkflow>(1);

        Order::query()
            .filter(Order::user_id.eq(buyer.id) & Order::ticket_tier_id.eq(paid_tier.id))
            .first()
            .await?
            .expect("pending order must exist")
    };

    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 2);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 1);

    let run = app
        .workflow(OrderHoldWorkflow {
            order_id: order.id,
            expires_at: order.expires_at.as_second(),
        })
        .claim(hold_token(order.id))
        .await;

    run.assert_waiting_for(hold_token(order.id));
    run.assert_step_not_ran("release_if_still_pending");

    app.travel(16.minutes());

    let queue = queue::fake();
    run.advance()
        .await
        .assert_step_ran("release_if_still_pending")
        .assert_completed();

    queue.assert_pushed_times::<NotifyWaitlistJob>(1);
    queue
        .assert_pushed_where::<NotifyWaitlistJob>(|job| job.event_id == event.id && job.ticket_tier_id == paid_tier.id);

    let expired_order = Order::find_or_fail(order.id).await?;
    assert_eq!(expired_order.status, OrderStatus::Expired);
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 0);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 0);

    // Sweeping afterwards must be a strict no-op (never double-decrement)
    let swept = release_all_expired_orders(laravel::now().timestamp())
        .await
        .expect("expiry sweep must succeed");
    assert_eq!(swept, 0);
    assert_eq!(TicketTier::find_or_fail(paid_tier.id).await?.reserved_count, 0);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.used_count, 0);

    Ok(())
}

#[laravel::test]
async fn paying_or_cancelling_pending_order_resumes_hold_workflow_without_releasing_quota(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();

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
        .paid(20_000)
        .state(|t, _| t.quota(10).max_per_order(4))
        .create()
        .await?;

    // 1) Direct workflow resume test via app.workflow(...).resume(...)
    let buyer1 = User::factory().unesa_student().create().await?;
    let order1 = {
        let workflows = workflow::fake();
        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer1)
            .json(json!({
                "ticket_tier_id": paid_tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Buyer Satu", "nim": null }]
            }))
            .await
            .assert_redirect();
        workflows.assert_started_times::<OrderHoldWorkflow>(1);

        Order::query()
            .filter(Order::user_id.eq(buyer1.id))
            .first()
            .await?
            .expect("order1 must exist")
    };

    let run1 = app
        .workflow(OrderHoldWorkflow {
            order_id: order1.id,
            expires_at: order1.expires_at.as_second(),
        })
        .claim(hold_token(order1.id))
        .await;
    run1.assert_waiting_for(hold_token(order1.id));
    run1.resume(hold_token(order1.id), OrderHoldResolution::Paid)
        .await
        .assert_step_not_ran("release_if_still_pending")
        .assert_completed();

    // 2) Live confirm_simulated_payment resumes active waiting workflow cleanly
    let buyer2 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer2)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Dua", "nim": null }]
        }))
        .await
        .assert_redirect();

    let order2 = Order::query()
        .filter(Order::user_id.eq(buyer2.id))
        .first()
        .await?
        .expect("order2 must exist");
    let waiting2 = workflow::waiting_for(hold_token(order2.id))
        .await?
        .expect("workflow for order2 must be waiting");

    let paid_order2 = confirm_simulated_payment(order2.id, buyer2.id, laravel::now().timestamp())
        .await
        .expect("simulated payment must succeed");
    assert_eq!(paid_order2.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order2.id)).count().await?, 1);
    assert!(workflow::waiting_for(hold_token(order2.id)).await?.is_none());

    let info2 = workflow::find(waiting2.id()).await?.expect("workflow run2 must exist");
    assert_eq!(info2.status(), workflow::Status::Completed);
    assert!(
        !info2
            .steps()
            .iter()
            .any(|step| step.name() == "release_if_still_pending")
    );

    // 3) Live cancel_pending_order resumes active waiting workflow cleanly
    let buyer3 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer3)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Tiga", "nim": null }]
        }))
        .await
        .assert_redirect();

    let order3 = Order::query()
        .filter(Order::user_id.eq(buyer3.id))
        .first()
        .await?
        .expect("order3 must exist");
    let waiting3 = workflow::waiting_for(hold_token(order3.id))
        .await?
        .expect("workflow for order3 must be waiting");

    let cancelled_order3 = cancel_pending_order(order3.id, buyer3.id, laravel::now().timestamp())
        .await
        .expect("cancel must succeed");
    assert_eq!(cancelled_order3.status, OrderStatus::Cancelled);
    assert!(workflow::waiting_for(hold_token(order3.id)).await?.is_none());

    let info3 = workflow::find(waiting3.id()).await?.expect("workflow run3 must exist");
    assert_eq!(info3.status(), workflow::Status::Completed);
    assert!(
        !info3
            .steps()
            .iter()
            .any(|step| step.name() == "release_if_still_pending")
    );

    // 4) Webhook settlement resumes active waiting workflow cleanly
    let buyer_wh = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer_wh)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Webhook", "nim": null }]
        }))
        .await
        .assert_redirect();

    let order_wh = Order::query()
        .filter(Order::user_id.eq(buyer_wh.id))
        .first()
        .await?
        .expect("order_wh must exist");
    let waiting_wh = workflow::waiting_for(hold_token(order_wh.id))
        .await?
        .expect("workflow for order_wh must be waiting");

    let wh_outcome = settle_order_from_webhook(WebhookSettlementParams {
        provider: "midtrans",
        external_event_id: "mid-wf-test-001".to_string(),
        order_code: order_wh.order_code.clone(),
        amount_idr: order_wh.total_idr,
        payload_json: "{}".to_string(),
        now: laravel::now().timestamp(),
    })
    .await
    .expect("webhook settlement must succeed");
    assert!(matches!(wh_outcome, WebhookSettlementOutcome::Settled { .. }));
    assert!(workflow::waiting_for(hold_token(order_wh.id)).await?.is_none());

    let info_wh = workflow::find(waiting_wh.id())
        .await?
        .expect("workflow run_wh must exist");
    assert_eq!(info_wh.status(), workflow::Status::Completed);
    assert!(
        !info_wh
            .steps()
            .iter()
            .any(|step| step.name() == "release_if_still_pending")
    );

    // 5) Event cancellation resumes active waiting workflow for pending orders
    let buyer4 = User::factory().unesa_student().create().await?;
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer4)
        .json(json!({
            "ticket_tier_id": paid_tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Buyer Empat", "nim": null }]
        }))
        .await
        .assert_redirect();

    let order4 = Order::query()
        .filter(Order::user_id.eq(buyer4.id))
        .first()
        .await?
        .expect("order4 must exist");
    let waiting4 = workflow::waiting_for(hold_token(order4.id))
        .await?
        .expect("workflow for order4 must be waiting");

    transition_event_status(event.id, EventStatus::Cancelled, None)
        .await
        .expect("event cancellation must succeed");
    assert_eq!(Order::find_or_fail(order4.id).await?.status, OrderStatus::Cancelled);
    assert!(workflow::waiting_for(hold_token(order4.id)).await?.is_none());

    let info4 = workflow::find(waiting4.id()).await?.expect("workflow run4 must exist");
    assert_eq!(info4.status(), workflow::Status::Completed);
    assert!(
        !info4
            .steps()
            .iter()
            .any(|step| step.name() == "release_if_still_pending")
    );

    Ok(())
}
