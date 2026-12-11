#[cfg(feature = "sqlite")]
use std::path::PathBuf;
#[cfg(feature = "sqlite")]
use std::time::{SystemTime, UNIX_EPOCH};

use app::domain::unesa::{EventStatus, OrganizerStatus};
use app::models::{Event, Order, Organizer, Ticket, TicketTier, User};
#[cfg(feature = "sqlite")]
use app::services::checkin::{CheckInInput, CheckInOutcome, verify_and_check_in};
use app::services::ticket_crypto::{app_signing_key, sign_qr_payload};
use laravel::testing::prelude::*;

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

#[laravel::test]
async fn checkin_qr_and_manual_code_and_duplicate_and_tamper_guards_work(app: Application) -> laravel::Result<()> {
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
        .state(|t, _| t.name("VIP Ketintang").sold_count(3))
        .create()
        .await?;

    let other_owner = User::factory().unesa_student().create().await?;
    let _other_org = Organizer::factory()
        .for_(Organizer::user, &other_owner)
        .approved()
        .create()
        .await?;
    let event_b = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let tier_b = TicketTier::factory().for_(TicketTier::event, &event_b).create().await?;

    let buyer = User::factory().unesa_student().create().await?;
    let paid_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(3))
        .create()
        .await?;

    let ticket_1 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Dewi Kartika").attendee_nim(Some("23051204007")))
        .create()
        .await?;
    let ticket_2 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Bagus Setiawan"))
        .create()
        .await?;
    let cancelled_ticket = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .cancelled()
        .create()
        .await?;

    let order_b = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event_b)
        .for_(Order::ticket_tier, &tier_b)
        .paid()
        .create()
        .await?;
    let ticket_b = Ticket::factory()
        .for_(Ticket::order, &order_b)
        .for_(Ticket::event, &event_b)
        .for_(Ticket::ticket_tier, &tier_b)
        .for_(Ticket::user, &buyer)
        .create()
        .await?;

    // Non-owner organizer receives 403 on GET & POST check-in (even with partial payload)
    app.get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&other_owner)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&other_owner)
        .json(json!({}))
        .await
        .assert_forbidden();

    // GET check-in console renders Organizer/CheckIn with counters & attendees
    let page = app
        .get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(page.page().component, "Organizer/CheckIn");
    page.equals("stats.total_valid", 2)
        .equals("stats.checked_in", 0)
        .equals("stats.remaining", 2);

    // 1) Genuine QR scan -> CheckedIn
    let qr_1 = sign_qr_payload(&app_signing_key(), event.id, &ticket_1.ticket_code);
    let scan_1 = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "qr_payload": qr_1 }))
        .await;
    let scan_1_json = scan_1.assert_ok().json();
    assert_eq!(scan_1_json["outcome"], "checked_in");
    assert_eq!(scan_1_json["ticket"]["attendee_name"], "Dewi Kartika");
    assert_eq!(scan_1_json["ticket"]["attendee_nim"], "23051204007");
    assert_eq!(scan_1_json["ticket"]["tier_name"], "VIP Ketintang");
    assert_eq!(scan_1_json["stats"]["checked_in"], 1);
    assert_eq!(scan_1_json["stats"]["remaining"], 1);

    let first_checked_in_at = scan_1_json["ticket"]["checked_in_at"]
        .as_str()
        .expect("checked_in_at present")
        .to_string();

    // 2) Duplicate QR scan -> AlreadyCheckedIn preserving original checked_in_at
    let scan_dup = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "qr_payload": qr_1 }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_dup["outcome"], "already_checked_in");
    assert_eq!(scan_dup["ticket"]["checked_in_at"], first_checked_in_at);

    // 3) Tampered HMAC -> InvalidSignature
    let mut tampered: Vec<char> = qr_1.chars().collect();
    let last = tampered.len() - 1;
    tampered[last] = if tampered[last] == '0' { '1' } else { '0' };
    let tampered_qr: String = tampered.into_iter().collect();
    let scan_tampered = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "qr_payload": tampered_qr }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_tampered["outcome"], "invalid_signature");

    // 4) Valid QR from Event B scanned at Event A -> WrongEvent
    let qr_b = sign_qr_payload(&app_signing_key(), event_b.id, &ticket_b.ticket_code);
    let scan_wrong = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "qr_payload": qr_b }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_wrong["outcome"], "wrong_event");

    // 5) Check-in still works on `closed` event via manual trimmed lowercase ticket_code
    let mut ev_closed = event.clone();
    laravel::model::update!(ev_closed {
        status: EventStatus::Closed,
    })
    .await?;

    let manual_input = format!("  {}  ", ticket_2.ticket_code.to_ascii_lowercase());
    let scan_manual = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "ticket_code": manual_input }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_manual["outcome"], "checked_in");
    assert_eq!(scan_manual["ticket"]["attendee_name"], "Bagus Setiawan");

    // Unknown manual code -> NotFound outcome
    let scan_unknown = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "ticket_code": "NSV-0000-NONE" }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_unknown["outcome"], "not_found");

    // Cancelled ticket -> TicketCancelled outcome
    let scan_cancelled_ticket = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "ticket_code": cancelled_ticket.ticket_code }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_cancelled_ticket["outcome"], "ticket_cancelled");

    // Cancelled event -> EventUnavailable outcome
    let mut ev_cancelled = Event::find_or_fail(event.id).await?;
    laravel::model::update!(ev_cancelled {
        status: EventStatus::Cancelled,
    })
    .await?;
    let scan_cancelled_ev = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({ "ticket_code": ticket_2.ticket_code }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_cancelled_ev["outcome"], "event_unavailable");

    // Suspended organizer -> 403
    let mut org_susp = org.clone();
    laravel::model::update!(org_susp {
        status: OrganizerStatus::Suspended,
    })
    .await?;
    app.get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_forbidden();

    Ok(())
}

#[cfg(feature = "sqlite")]
#[laravel::test]
async fn checkin_five_way_concurrent_double_scan_allows_strictly_one_entry() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-checkin-race-{}-{unique}.sqlite", std::process::id()));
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
            let owner = User::factory().unesa_student().create().await?;
            let org = Organizer::factory()
                .for_(Organizer::user, &owner)
                .approved()
                .create()
                .await?;
            let ev = Event::factory()
                .for_(Event::organizer, &org)
                .published()
                .create()
                .await?;
            let tier = TicketTier::factory().for_(TicketTier::event, &ev).create().await?;
            let buyer = User::factory().unesa_student().create().await?;
            let order = Order::factory()
                .for_(Order::user, &buyer)
                .for_(Order::event, &ev)
                .for_(Order::ticket_tier, &tier)
                .paid()
                .create()
                .await?;
            let ticket = Ticket::factory()
                .for_(Ticket::order, &order)
                .for_(Ticket::event, &ev)
                .for_(Ticket::ticket_tier, &tier)
                .for_(Ticket::user, &buyer)
                .state(|t, _| t.attendee_name("Mahasiswa Balapan"))
                .create()
                .await?;

            let key = app_signing_key();
            let qr = sign_qr_payload(&key, ev.id, &ticket.ticket_code);

            let mut handles = Vec::with_capacity(5);
            for _ in 0..5 {
                let app_clone = app.clone();
                let key_clone = key.clone();
                let qr_clone = qr.clone();
                let staff_id = owner.id;
                let event_id = ev.id;
                handles.push(tokio::spawn(async move {
                    app_clone
                        .scope(async || {
                            verify_and_check_in(
                                &key_clone,
                                staff_id,
                                event_id,
                                CheckInInput::QrPayload(qr_clone),
                                laravel::now().timestamp(),
                            )
                            .await
                        })
                        .await
                }));
            }

            let mut checked_in = 0usize;
            let mut already_checked_in = 0usize;
            let mut original_ts: Option<String> = None;
            let mut dup_ts_list = Vec::new();

            for h in handles {
                match h.await.expect("spawned checkin task panicked").expect("checkin error") {
                    CheckInOutcome::CheckedIn(details) => {
                        checked_in += 1;
                        original_ts = Some(details.checked_in_at.to_string());
                    }
                    CheckInOutcome::AlreadyCheckedIn(details) => {
                        already_checked_in += 1;
                        dup_ts_list.push(details.checked_in_at.to_string());
                    }
                    other => panic!("unexpected check-in outcome during 5-way race: {other:?}"),
                }
            }

            assert_eq!(checked_in, 1, "strictly 1 concurrent scan may succeed as CheckedIn");
            assert_eq!(already_checked_in, 4, "remaining 4 scans must return AlreadyCheckedIn");

            let orig = original_ts.expect("original checked_in_at must exist");
            for dup_ts in dup_ts_list {
                assert_eq!(dup_ts, orig, "duplicate scans must preserve original checked_in_at");
            }

            let refreshed = Ticket::find_or_fail(ticket.id).await?;
            assert!(refreshed.checked_in_at.is_some());
            assert_eq!(refreshed.checked_in_by, Some(owner.id));

            Ok(())
        })
        .await
}
