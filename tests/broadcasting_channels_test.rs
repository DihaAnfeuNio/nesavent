use app::domain::unesa::OrganizerStatus;
use app::events::{TicketCheckedIn, TierQuotaUpdated};
use app::models::{Event, Order, Organizer, OrganizerMember, Ticket, TicketTier, User};
use app::services::ordering::{ReserveTicketsParams, cancel_pending_order, reserve_tickets};
use app::services::ticket_crypto::{app_signing_key, sign_qr_payload};
use laravel::broadcast;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use sha2::{Digest, Sha256};

fn sha256_upper_hex(code: &str) -> String {
    let digest = Sha256::digest(code.trim().to_ascii_uppercase().as_bytes());
    hex::encode(digest)
}

#[laravel::test]
async fn broadcasting_auth_for_organizer_checkin_channel_enforces_rbac_and_status() -> laravel::Result<()> {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "nesavent-test"),
            ("REVERB_APP_KEY", "nesavent-test-key"),
            ("REVERB_APP_SECRET", "nesavent-test-secret"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
        .create();

    app.scope(async || -> laravel::Result<()> {
        let owner = User::factory().unesa_student().create().await?;
        let manager = User::factory().unesa_student().create().await?;
        let scanner = User::factory().unesa_student().create().await?;
        let outsider = User::factory().unesa_student().create().await?;
        let other_owner = User::factory().unesa_student().create().await?;
        let suspended_owner = User::factory().unesa_student().create().await?;

        let org = Organizer::factory()
            .for_(Organizer::user, &owner)
            .approved()
            .create()
            .await?;
        let _other_org = Organizer::factory()
            .for_(Organizer::user, &other_owner)
            .approved()
            .create()
            .await?;
        let suspended_org = Organizer::factory()
            .for_(Organizer::user, &suspended_owner)
            .state(|o, _| o.status(OrganizerStatus::Suspended))
            .create()
            .await?;

        OrganizerMember::factory()
            .for_(OrganizerMember::organizer, &org)
            .for_(OrganizerMember::user, &manager)
            .manager()
            .create()
            .await?;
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
        let suspended_event = Event::factory()
            .for_(Event::organizer, &suspended_org)
            .published()
            .create()
            .await?;

        let channel_name = format!("private-organizer.event.{}.checkin", event.id);
        let suspended_channel = format!("private-organizer.event.{}.checkin", suspended_event.id);

        // Guest denied with 403
        app.post("/broadcasting/auth")
            .json(json!({
                "socket_id": "1234.5678",
                "channel_name": channel_name,
            }))
            .await
            .assert_forbidden();

        // Unrelated user denied with 403
        app.post("/broadcasting/auth")
            .acting_as(&outsider)
            .json(json!({
                "socket_id": "1234.5678",
                "channel_name": channel_name,
            }))
            .await
            .assert_forbidden();

        // Another organizer owner denied with 403
        app.post("/broadcasting/auth")
            .acting_as(&other_owner)
            .json(json!({
                "socket_id": "1234.5678",
                "channel_name": channel_name,
            }))
            .await
            .assert_forbidden();

        // Suspended organizer denied with 403
        app.post("/broadcasting/auth")
            .acting_as(&suspended_owner)
            .json(json!({
                "socket_id": "1234.5678",
                "channel_name": suspended_channel,
            }))
            .await
            .assert_forbidden();

        // Owner, Manager, and ScannerStaff of approved organizer are granted auth signature
        for authorized_user in [&owner, &manager, &scanner] {
            let resp = app
                .post("/broadcasting/auth")
                .acting_as(authorized_user)
                .json(json!({
                    "socket_id": "1234.5678",
                    "channel_name": channel_name,
                }))
                .await
                .assert_ok()
                .json();
            let auth = resp["auth"].as_str().expect("auth signature string");
            assert!(
                auth.starts_with("nesavent-test-key:"),
                "expected signed reverb auth token, got {auth}"
            );
        }

        Ok(())
    })
    .await
}

#[laravel::test]
async fn checkout_and_checkin_dispatch_expected_broadcast_events(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();

    let owner = User::factory().unesa_student().create().await?;
    let buyer = User::factory().unesa_student().create().await?;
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
        .state(|t, _| t.quota(5).max_per_order(4))
        .create()
        .await?;
    let paid_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .paid(25_000)
        .state(|t, _| t.quota(10).max_per_order(4))
        .create()
        .await?;

    let now = laravel::now().timestamp();

    // Free checkout reduces quota 5 -> 4 and broadcasts TierQuotaUpdated
    reserve_tickets(ReserveTicketsParams {
        user_id: buyer.id,
        event_id: event.id,
        ticket_tier_id: free_tier.id,
        quantity: 1,
        attendees: vec![app::models::OrderAttendee {
            name: "Budi Santoso".to_string(),
            nim: Some("23051204001".to_string()),
            custom_answers: Default::default(),
        }],
        promo_code: None,
        now,
    })
    .await
    .expect("free checkout succeeds");

    broadcasts.assert_broadcasted_where::<TierQuotaUpdated>(|ev| {
        ev.channels == [format!("event.{}", event.id)]
            && ev.payload["event_id"] == event.id
            && ev.payload["tier_id"] == free_tier.id
            && ev.payload["available_quota"] == 4
    });

    // Paid reservation reduces quota 10 -> 8 and broadcasts TierQuotaUpdated
    let pending_order = reserve_tickets(ReserveTicketsParams {
        user_id: buyer.id,
        event_id: event.id,
        ticket_tier_id: paid_tier.id,
        quantity: 2,
        attendees: vec![
            app::models::OrderAttendee {
                name: "Siti Aminah".to_string(),
                nim: None,
                custom_answers: Default::default(),
            },
            app::models::OrderAttendee {
                name: "Rizky Pratama".to_string(),
                nim: None,
                custom_answers: Default::default(),
            },
        ],
        promo_code: None,
        now,
    })
    .await
    .expect("paid reservation succeeds");

    broadcasts.assert_broadcasted_where::<TierQuotaUpdated>(|ev| {
        ev.channels == [format!("event.{}", event.id)]
            && ev.payload["tier_id"] == paid_tier.id
            && ev.payload["available_quota"] == 8
    });

    // Cancelling pending order restores quota 8 -> 10 and broadcasts TierQuotaUpdated
    cancel_pending_order(pending_order.id, buyer.id, now)
        .await
        .expect("cancel succeeds");

    broadcasts.assert_broadcasted_where::<TierQuotaUpdated>(|ev| {
        ev.channels == [format!("event.{}", event.id)]
            && ev.payload["tier_id"] == paid_tier.id
            && ev.payload["available_quota"] == 10
    });

    // Check-in broadcasts TicketCheckedIn on private-organizer.event.{id}.checkin
    let issued_ticket = Ticket::first_where(Ticket::event_id.eq(event.id))
        .await?
        .expect("issued free ticket exists");
    let qr_payload = sign_qr_payload(&app_signing_key(), event.id, &issued_ticket.ticket_code);

    let scan_resp = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "qr_payload": qr_payload }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_resp["outcome"], "checked_in");

    broadcasts.assert_broadcasted_times::<TicketCheckedIn>(1);
    broadcasts.assert_broadcasted_where::<TicketCheckedIn>(|ev| {
        ev.channels == [format!("private-organizer.event.{}.checkin", event.id)]
            && ev.payload["event_id"] == event.id
            && ev.payload["ticket_id"] == issued_ticket.id
            && ev.payload["ticket_code"] == issued_ticket.ticket_code
            && ev.payload["attendee_name"] == "Budi Santoso"
            && ev.payload["total_valid"] == 1
            && ev.payload["checked_in"] == 1
            && ev.payload["remaining"] == 0
    });

    // Duplicate scan must NOT emit a second TicketCheckedIn broadcast
    let dup_resp = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "ticket_code": issued_ticket.ticket_code }))
        .await
        .assert_ok()
        .json();
    assert_eq!(dup_resp["outcome"], "already_checked_in");
    broadcasts.assert_broadcasted_times::<TicketCheckedIn>(1);

    Ok(())
}

#[laravel::test]
async fn offline_snapshot_and_sync_replay_protect_hashes_and_preserve_earliest_timestamp(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let scanner = User::factory().unesa_student().create().await?;
    let outsider = User::factory().unesa_student().create().await?;
    let buyer = User::factory().unesa_student().create().await?;

    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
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
    let tier = TicketTier::factory().for_(TicketTier::event, &event).create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .create()
        .await?;

    let valid_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Offline Tester"))
        .create()
        .await?;
    let clamped_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Epoch Skew Tester"))
        .create()
        .await?;
    let cancelled_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .cancelled()
        .create()
        .await?;

    // Outsider receives 403 on snapshot endpoint
    app.get(format!("/organizer/events/{}/check-in/snapshot", event.slug))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    // ScannerStaff receives snapshot with SHA-256 hashes and zero plaintext ticket codes
    let snapshot_resp = app
        .get(format!("/organizer/events/{}/check-in/snapshot", event.slug))
        .acting_as(&scanner)
        .await;
    snapshot_resp.assert_ok();
    let raw_body = snapshot_resp.text();
    assert!(
        !raw_body.contains(&valid_ticket.ticket_code),
        "snapshot must never expose raw ticket_code plaintext"
    );
    assert!(
        !raw_body.contains(&cancelled_ticket.ticket_code),
        "snapshot must never expose cancelled raw ticket_code plaintext"
    );

    let snapshot = snapshot_resp.json();
    assert_eq!(snapshot["event_id"], event.id);
    assert!(snapshot["generated_at"].as_str().is_some());
    let tickets = snapshot["tickets"].as_array().expect("tickets array");
    assert_eq!(tickets.len(), 3);

    let expected_valid_hash = sha256_upper_hex(&valid_ticket.ticket_code);
    let expected_cancelled_hash = sha256_upper_hex(&cancelled_ticket.ticket_code);

    let valid_entry = tickets
        .iter()
        .find(|item| item["ticket_id"] == valid_ticket.id)
        .expect("valid ticket in snapshot");
    assert_eq!(valid_entry["ticket_code_hash"], expected_valid_hash);
    assert_eq!(valid_entry["status"], "valid");

    let cancelled_entry = tickets
        .iter()
        .find(|item| item["ticket_id"] == cancelled_ticket.id)
        .expect("cancelled ticket in snapshot");
    assert_eq!(cancelled_entry["ticket_code_hash"], expected_cancelled_hash);
    assert_eq!(cancelled_entry["status"], "cancelled");

    // Replaying offline scan with earlier scanned_at stores that earlier check-in time
    let offline_scanned_at = laravel::now().timestamp().minus(5.minutes());
    let offline_iso = offline_scanned_at.to_string();

    let replay_first = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "ticket_code": valid_ticket.ticket_code,
            "scanned_at": offline_iso,
        }))
        .await
        .assert_ok()
        .json();
    assert_eq!(replay_first["outcome"], "checked_in");
    let recorded_ts = replay_first["ticket"]["checked_in_at"]
        .as_str()
        .expect("checked_in_at")
        .to_string();

    // Duplicate replay with a different scanned_at (earlier OR later) preserves recorded_ts
    let even_earlier_iso = offline_scanned_at.minus(10.minutes()).to_string();
    let replay_dup = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "ticket_code": valid_ticket.ticket_code,
            "scanned_at": even_earlier_iso,
        }))
        .await
        .assert_ok()
        .json();
    assert_eq!(replay_dup["outcome"], "already_checked_in");
    assert_eq!(replay_dup["ticket"]["checked_in_at"], recorded_ts);

    // Cancelled ticket replay is rejected cleanly
    let replay_cancelled = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "ticket_code": cancelled_ticket.ticket_code,
            "scanned_at": offline_iso,
        }))
        .await
        .assert_ok()
        .json();
    assert_eq!(replay_cancelled["outcome"], "ticket_cancelled");

    // Malformed scanned_at returns 422 with validation error under `scanned_at`
    let bad_ts_resp = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "ticket_code": clamped_ticket.ticket_code,
            "scanned_at": "not-a-timestamp",
        }))
        .await;
    bad_ts_resp.assert_unprocessable();
    let bad_ts_json = bad_ts_resp.json();
    assert!(
        bad_ts_json["errors"]["scanned_at"].is_string() || bad_ts_json["errors"]["scanned_at"].is_array(),
        "expected validation error keyed under `scanned_at`, got: {bad_ts_json}"
    );

    // Far-past scanned_at (1970 epoch) clamps safely to >= ticket.created_at
    let epoch_resp = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({
            "ticket_code": clamped_ticket.ticket_code,
            "scanned_at": "1970-01-01T00:00:00Z",
        }))
        .await
        .assert_ok()
        .json();
    assert_eq!(epoch_resp["outcome"], "checked_in");
    let clamped_ts_str = epoch_resp["ticket"]["checked_in_at"]
        .as_str()
        .expect("clamped checked_in_at");
    assert!(
        !clamped_ts_str.starts_with("1970"),
        "far-past scanned_at must not be persisted verbatim: {clamped_ts_str}"
    );
    let clamped_ts: laravel::time::Timestamp = clamped_ts_str.parse().expect("valid timestamp");
    assert!(
        clamped_ts >= clamped_ticket.created_at,
        "clamped checked_in_at ({clamped_ts}) must be >= ticket.created_at ({})",
        clamped_ticket.created_at
    );

    Ok(())
}
