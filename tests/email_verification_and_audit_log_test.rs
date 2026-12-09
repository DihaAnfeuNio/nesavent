use app::domain::unesa::EventStatus;
use app::models::{AuditLog, Event, Organizer, TicketTier, User};
use app::services::audit::AuditContext;
use app::services::event_lifecycle::{UpdateTierParams, transition_event_status, update_ticket_tier};
use laravel::auth::{InvalidVerificationLink, MustVerifyEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::url::InvalidSignature;

fn strict_verification_app() -> Application {
    app::testing::configure()
        .with_env("UNESA_REQUIRE_VERIFIED_EMAIL", "true")
        .create()
}

#[laravel::test(app = strict_verification_app)]
async fn strict_unesa_verification_blocks_unverified_domain_email_until_signed_link_verified(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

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
        .state(|t, _| t.quota(30).max_per_order(2))
        .create()
        .await?;

    // Registration sends initial verification email and keeps email_verified_at = None
    let reg_resp = app
        .post("/register")
        .form([
            ("name", "Siti Rahma"),
            ("email", "siti.rahma@mhs.unesa.ac.id"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await;
    reg_resp.assert_redirect_to("/").assert_authenticated();

    let initial_emails = mail.queued::<VerificationEmail>();
    assert_eq!(initial_emails.len(), 1);
    let initial_link = initial_emails[0].mailable().url.clone();

    let unverified_user = User::first_where(User::email.eq("siti.rahma@mhs.unesa.ac.id"))
        .await?
        .expect("registered user must exist");
    assert!(!unverified_user.has_verified_email());
    assert!(!unverified_user.is_unesa_eligible());

    // Unverified @mhs.unesa.ac.id without NIM+faculty cannot bypass unesa_only when strict flag is on
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&unverified_user)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Siti Rahma", "nim": null }]
        }))
        .await
        .assert_unprocessable();

    // Notice page renders Auth/VerifyEmail
    let notice_page = app
        .get("/email/verify")
        .acting_as(&unverified_user)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(notice_page.page().component, "Auth/VerifyEmail");
    notice_page
        .equals("email", "siti.rahma@mhs.unesa.ac.id")
        .equals("is_unesa_email", true);

    // Tampered signature fails cleanly with 403 InvalidSignature and does not verify
    let tampered_link = format!("{initial_link}tampered");
    app.get(&tampered_link)
        .acting_as(&unverified_user)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_error::<InvalidSignature>();
    assert!(!User::find_or_fail(unverified_user.id).await?.has_verified_email());

    // Link opened by another user fails cleanly with 403 InvalidVerificationLink
    app.get(&initial_link)
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_error::<InvalidVerificationLink>();
    assert!(!User::find_or_fail(unverified_user.id).await?.has_verified_email());

    // Expired link fails cleanly with 403 InvalidSignature
    app.travel(61.minutes());
    app.get(&initial_link)
        .acting_as(&unverified_user)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_error::<InvalidSignature>();
    assert!(!User::find_or_fail(unverified_user.id).await?.has_verified_email());

    // Resending verification notification queues a fresh valid link
    app.post("/email/verification-notification")
        .acting_as(&unverified_user)
        .await
        .assert_redirect();

    let all_emails = mail.queued::<VerificationEmail>();
    assert_eq!(all_emails.len(), 2);
    let fresh_link = all_emails[1].mailable().url.clone();

    // Opening the valid signed link marks email_verified_at and grants UNESA eligibility
    app.get(&fresh_link).acting_as(&unverified_user).await.assert_redirect();

    let verified_user = User::find_or_fail(unverified_user.id).await?;
    assert!(verified_user.has_verified_email());
    assert!(verified_user.is_unesa_eligible());

    // Already-verified user visiting /email/verify redirects away cleanly
    app.get("/email/verify")
        .acting_as(&verified_user)
        .await
        .assert_redirect();

    // Verified UNESA user can now complete unesa_only checkout
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&verified_user)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Siti Rahma", "nim": null }]
        }))
        .await
        .assert_redirect_to("/tickets");

    Ok(())
}

#[laravel::test]
async fn default_config_keeps_unesa_domain_email_eligible_when_strict_flag_is_off(
    _app: Application,
) -> laravel::Result<()> {
    let user = User::factory()
        .unverified()
        .state(|u, _| u.email("unverified.student@mhs.unesa.ac.id"))
        .create()
        .await?;

    assert!(!user.has_verified_email());
    assert!(user.is_unesa_eligible());

    Ok(())
}

#[laravel::test]
async fn audit_logs_record_admin_moderation_and_organizer_critical_actions_and_render_on_admin_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let owner = User::factory().unesa_student().create().await?;
    let applicant_reject = User::factory().unesa_student().create().await?;

    let pending_approve = Organizer::factory().for_(Organizer::user, &owner).create().await?;
    let pending_reject = Organizer::factory()
        .for_(Organizer::user, &applicant_reject)
        .create()
        .await?;

    // 1. Admin approve -> audit log
    app.post(format!("/admin/organizers/{}/approve", pending_approve.id))
        .acting_as(&admin)
        .with_ip([203, 0, 113, 10])
        .await
        .assert_redirect_to("/admin");

    // 2. Admin reject -> audit log with reason
    app.post(format!("/admin/organizers/{}/reject", pending_reject.id))
        .acting_as(&admin)
        .with_ip([203, 0, 113, 11])
        .form([("rejection_reason", "Dokumen pengajuan perlu dilengkapi.")])
        .await
        .assert_redirect_to("/admin");

    // 3. Admin suspend & unsuspend -> audit logs
    app.post(format!("/admin/organizers/{}/suspend", pending_approve.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");

    app.post(format!("/admin/organizers/{}/unsuspend", pending_approve.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");

    // 4. Draft tier quota edit should NOT emit published tier quota audit log,
    //    whereas published tier quota edit MUST emit tier.quota_update audit log
    let draft_event = Event::factory()
        .for_(Event::organizer, &pending_approve)
        .create()
        .await?;
    let draft_tier = TicketTier::factory()
        .for_(TicketTier::event, &draft_event)
        .state(|t, _| t.quota(20))
        .create()
        .await?;

    app.patch(format!(
        "/organizer/events/{}/tiers/{}",
        draft_event.slug, draft_tier.id
    ))
    .acting_as(&owner)
    .json(json!({
        "name": draft_tier.name,
        "description": draft_tier.description,
        "price_idr": draft_tier.price_idr,
        "quota": 40,
        "max_per_order": draft_tier.max_per_order,
        "is_active": true,
        "sort_order": draft_tier.sort_order,
    }))
    .await
    .assert_redirect();

    let published_event = Event::factory()
        .for_(Event::organizer, &pending_approve)
        .published()
        .create()
        .await?;
    let published_tier = TicketTier::factory()
        .for_(TicketTier::event, &published_event)
        .state(|t, _| t.quota(50))
        .create()
        .await?;

    app.patch(format!(
        "/organizer/events/{}/tiers/{}",
        published_event.slug, published_tier.id
    ))
    .acting_as(&owner)
    .with_ip([198, 51, 100, 42])
    .json(json!({
        "name": published_tier.name,
        "description": published_tier.description,
        "price_idr": published_tier.price_idr,
        "quota": 75,
        "max_per_order": published_tier.max_per_order,
        "is_active": true,
        "sort_order": published_tier.sort_order,
    }))
    .await
    .assert_redirect();

    // 5. Organizer event cancellation -> event.cancel audit log
    app.post(format!("/organizer/events/{}/status", published_event.slug))
        .acting_as(&owner)
        .with_ip([198, 51, 100, 43])
        .json(json!({ "status": EventStatus::Cancelled }))
        .await
        .assert_redirect();

    let logs = AuditLog::query().order_by(AuditLog::id.asc()).get().await?;
    assert_eq!(logs.len(), 6);

    assert_eq!(logs[0].action, "organizer.approve");
    assert_eq!(logs[0].actor_user_id, Some(admin.id));
    assert_eq!(logs[0].target_type, "organizer");
    assert_eq!(logs[0].target_id, pending_approve.id);
    assert_eq!(logs[0].ip_address.as_deref(), Some("203.0.113.10"));

    assert_eq!(logs[1].action, "organizer.reject");
    assert_eq!(logs[1].target_id, pending_reject.id);
    assert!(logs[1].metadata_json.contains("Dokumen pengajuan perlu dilengkapi."));

    assert_eq!(logs[2].action, "organizer.suspend");
    assert_eq!(logs[3].action, "organizer.unsuspend");

    assert_eq!(logs[4].action, "tier.quota_update");
    assert_eq!(logs[4].actor_user_id, Some(owner.id));
    assert_eq!(logs[4].target_type, "ticket_tier");
    assert_eq!(logs[4].target_id, published_tier.id);
    assert_eq!(logs[4].ip_address.as_deref(), Some("198.51.100.42"));
    assert!(logs[4].metadata_json.contains("50"));
    assert!(logs[4].metadata_json.contains("75"));

    assert_eq!(logs[5].action, "event.cancel");
    assert_eq!(logs[5].actor_user_id, Some(owner.id));
    assert_eq!(logs[5].target_type, "event");
    assert_eq!(logs[5].target_id, published_event.id);
    assert_eq!(logs[5].ip_address.as_deref(), Some("198.51.100.43"));

    // Admin dashboard eager-loads audit_logs with actor without leaking secrets
    let dashboard = app.get("/admin").acting_as(&admin).await.assert_ok().assert_inertia();
    dashboard.has_count("audit_logs", 6).first("audit_logs", |log| {
        log.equals("action", "event.cancel")
            .equals("target_type", "event")
            .equals("target_id", published_event.id)
            .equals("actor.email", &owner.email)
            .missing("actor.password")
            .missing("actor.remember_token")
            .etc()
    });

    Ok(())
}

#[laravel::test]
async fn audit_log_uses_live_in_tx_event_status_and_previous_quota(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let stale_draft_event = Event::factory().for_(Event::organizer, &org).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &stale_draft_event)
        .state(|t, _| t.quota(40))
        .create()
        .await?;

    // Publish event in DB while caller still holds a stale Draft Event copy,
    // and first bump quota to 60 in DB so live previous_quota is 60 (not 40).
    transition_event_status(stale_draft_event.id, EventStatus::Published, None)
        .await
        .expect("publish event");
    update_ticket_tier(
        &stale_draft_event,
        tier.id,
        UpdateTierParams {
            name: tier.name.clone(),
            description: tier.description.clone(),
            price_idr: tier.price_idr,
            quota: 60,
            max_per_order: tier.max_per_order,
            sales_start_at: tier.sales_start_at,
            sales_end_at: tier.sales_end_at,
            is_active: tier.is_active,
            sort_order: tier.sort_order,
        },
        None,
    )
    .await
    .expect("bump quota to 60");

    let audit_ctx = AuditContext {
        actor_user_id: Some(owner.id),
        ip: Some("203.0.113.77".to_string()),
    };
    update_ticket_tier(
        &stale_draft_event,
        tier.id,
        UpdateTierParams {
            name: tier.name.clone(),
            description: tier.description.clone(),
            price_idr: tier.price_idr,
            quota: 90,
            max_per_order: tier.max_per_order,
            sales_start_at: tier.sales_start_at,
            sales_end_at: tier.sales_end_at,
            is_active: tier.is_active,
            sort_order: tier.sort_order,
        },
        Some(&audit_ctx),
    )
    .await
    .expect("update quota to 90 with live in-tx audit");

    let logs = AuditLog::query().order_by(AuditLog::id.desc()).get().await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].action, "tier.quota_update");
    assert_eq!(logs[0].ip_address.as_deref(), Some("203.0.113.77"));
    let meta: serde_json::Value = serde_json::from_str(&logs[0].metadata_json).expect("valid audit json");
    assert_eq!(meta["previous_quota"], 60);
    assert_eq!(meta["new_quota"], 90);

    Ok(())
}
