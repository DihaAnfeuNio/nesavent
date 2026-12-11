#[cfg(feature = "sqlite")]
use std::path::PathBuf;
#[cfg(feature = "sqlite")]
use std::time::{SystemTime, UNIX_EPOCH};

use app::domain::unesa::{EventStatus, OrderStatus, PaymentMethod};
use app::models::{Event, Order, Organizer, PaymentWebhookEvent, Ticket, TicketTier, User};
#[cfg(feature = "sqlite")]
use app::services::ordering::release_all_expired_orders;
use app::services::payment::{DuitkuProvider, MidtransQrisProvider, PaymentProvider, XenditQrisProvider};
use app::services::ticket_crypto::{app_signing_key, verify_qr_payload};
#[cfg(feature = "sqlite")]
use laravel::db;
use laravel::http::{Method, client};
use laravel::mail::{self, Message};
use laravel::testing::prelude::*;
#[cfg(feature = "sqlite")]
use laravel::time::{Dates, ToSpan};
use md5::Md5;
use sha2::{Digest, Sha256, Sha512};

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

fn midtrans_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_PROVIDER", "midtrans"),
            ("MIDTRANS_SERVER_KEY", "SB-Mid-server-test-secret-123"),
            ("MIDTRANS_IS_PRODUCTION", "false"),
        ])
        .create()
}

fn xendit_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_PROVIDER", "xendit"),
            ("XENDIT_CALLBACK_TOKEN", "xnd-callback-token-secret-456"),
            ("XENDIT_SECRET_KEY", "xnd_development_secret_789"),
        ])
        .create()
}

fn duitku_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://nesavent.id"),
            ("PAYMENT_PROVIDER", "duitku"),
            ("DUITKU_MERCHANT_CODE", "DS0001"),
            ("DUITKU_API_KEY", "duitku-sandbox-api-key-999"),
            ("DUITKU_IS_PRODUCTION", "false"),
        ])
        .create()
}

fn unconfigured_gateway_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYMENT_PROVIDER", "midtrans"),
            ("MIDTRANS_SERVER_KEY", ""),
            ("XENDIT_CALLBACK_TOKEN", ""),
            ("DUITKU_MERCHANT_CODE", ""),
            ("DUITKU_API_KEY", ""),
        ])
        .create()
}

fn sign_midtrans(order_id: &str, status_code: &str, gross_amount: &str, server_key: &str) -> String {
    let raw = format!("{order_id}{status_code}{gross_amount}{server_key}");
    let digest = Sha512::digest(raw.as_bytes());
    hex::encode(digest)
}

fn sign_duitku_callback(merchant_code: &str, amount: &str, merchant_order_id: &str, api_key: &str) -> String {
    let raw = format!("{merchant_code}{amount}{merchant_order_id}{api_key}");
    hex::encode(Md5::digest(raw.as_bytes()))
}

async fn seed_paid_tier_event() -> laravel::Result<(Organizer, Event, TicketTier)> {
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
        .paid(25_000)
        .state(|t, _| t.quota(5).max_per_order(5))
        .create()
        .await?;
    Ok((org, event, tier))
}

#[test]
fn provider_signature_helpers_and_payloads_verify_in_constant_time() {
    let mid = MidtransQrisProvider {
        server_key: Some("SB-Mid-server-key".to_string()),
        is_production: false,
    };
    let mid_ref = mid.create_qris_reference("ORD-TEST01", 50_000);
    let mid_qr = mid.build_qris_payload("ORD-TEST01", &mid_ref, 50_000);
    assert!(mid_ref.contains("ORD-TEST01"));
    assert!(mid_qr.contains("ORD-TEST01"));

    let valid_sig = sign_midtrans("ORD-TEST01", "200", "50000.00", "SB-Mid-server-key");
    assert!(mid.verify_signature("ORD-TEST01", "200", "50000.00", &valid_sig));
    assert!(!mid.verify_signature("ORD-TEST01", "200", "50000.00", "deadbeef"));
    assert!(!mid.verify_signature("ORD-TEST01", "200", "10000.00", &valid_sig));

    let xnd = XenditQrisProvider {
        callback_token: Some("xnd-secret-token".to_string()),
        secret_key: Some("xnd-secret-key".to_string()),
    };
    let xnd_ref = xnd.create_qris_reference("ORD-TEST02", 75_000);
    let xnd_qr = xnd.build_qris_payload("ORD-TEST02", &xnd_ref, 75_000);
    assert!(xnd_ref.contains("ORD-TEST02"));
    assert!(xnd_qr.contains("ORD-TEST02"));
    assert!(xnd.verify_callback_token(Some("xnd-secret-token")));
    assert!(!xnd.verify_callback_token(Some("wrong-token")));
    assert!(!xnd.verify_callback_token(None));

    let dtk = DuitkuProvider::new(
        Some("DS12345".to_string()),
        Some("secret-duitku-key".to_string()),
        false,
        None,
    );
    assert!(dtk.is_configured());
    assert_eq!(
        dtk.create_invoice_endpoint(),
        "https://api-sandbox.duitku.com/api/merchant/createInvoice"
    );
    let expected_req_sig = hex::encode(Sha256::digest(b"DS123451705318245000secret-duitku-key"));
    assert_eq!(
        dtk.sign_create_invoice(1705318245000).as_deref(),
        Some(expected_req_sig.as_str())
    );
    let dtk_cb_sig = sign_duitku_callback("DS12345", "50000", "ORD-TEST03", "secret-duitku-key");
    assert!(dtk.verify_callback_signature("DS12345", "50000", "ORD-TEST03", &dtk_cb_sig));
    assert!(!dtk.verify_callback_signature("DS99999", "50000", "ORD-TEST03", &dtk_cb_sig));
    assert!(!dtk.verify_callback_signature("DS12345", "10000", "ORD-TEST03", &dtk_cb_sig));
    assert!(!dtk.verify_callback_signature("DS12345", "50000", "ORD-TEST03", "deadbeef"));
}

#[laravel::test(app = duitku_app)]
async fn duitku_checkout_create_invoice_and_form_webhook_settles_idempotently(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let http = client::fake().with(
        "https://api-sandbox.duitku.com/api/merchant/createInvoice",
        client::response().json(json!({
            "merchantCode": "DS0001",
            "reference": "DTK-INV-20261211",
            "paymentUrl": "https://sandbox.duitku.com/topup/topupdirectv2.aspx?ref=DTK-INV-20261211",
            "statusCode": "00",
            "statusMessage": "SUCCESS"
        })),
    );

    let (_org, event, tier) = seed_paid_tier_event().await?;
    let buyer = User::factory().unesa_student().create().await?;

    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Diha Peserta", "nim": "24051204001" },
                { "name": "Nio Peserta", "nim": "24051204002" }
            ]
        }))
        .await
        .assert_redirect();

    let order = Order::query()
        .filter(Order::user_id.eq(buyer.id))
        .first()
        .await?
        .expect("Duitku order must be created");
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(order.payment_method, PaymentMethod::Duitku);
    assert_eq!(order.payment_reference.as_deref(), Some("DTK-INV-20261211"));
    assert_eq!(
        order.payment_url.as_deref(),
        Some("https://sandbox.duitku.com/topup/topupdirectv2.aspx?ref=DTK-INV-20261211")
    );

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://api-sandbox.duitku.com/api/merchant/createInvoice"
            && request.has_header("x-duitku-merchantcode", "DS0001")
            && request.header("x-duitku-timestamp").is_some()
            && request.header("x-duitku-signature").is_some()
            && request.data()["paymentAmount"] == 50_000
            && request.data()["merchantOrderId"] == order.order_code
            && request.data()["callbackUrl"] == "https://nesavent.id/api/webhooks/payments/duitku"
            && request.data()["returnUrl"] == format!("https://nesavent.id/orders/{}/pay", order.order_code)
    });

    app.get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("payment_provider", "duitku")
        .equals(
            "payment_url",
            "https://sandbox.duitku.com/topup/topupdirectv2.aspx?ref=DTK-INV-20261211",
        )
        .equals("is_simulation", false)
        .etc();

    // 1) Invalid MD5 signature -> 401
    app.post("/api/webhooks/payments/duitku")
        .form([
            ("merchantCode", "DS0001"),
            ("amount", "50000"),
            ("merchantOrderId", order.order_code.as_str()),
            ("resultCode", "00"),
            ("reference", "DTK-INV-20261211"),
            ("signature", "00000000000000000000000000000000"),
        ])
        .await
        .assert_unauthorized();

    let valid_sig = sign_duitku_callback("DS0001", "50000", &order.order_code, "duitku-sandbox-api-key-999");

    // 2) Non-00 resultCode is ignored cleanly without settling
    app.post("/api/webhooks/payments/duitku")
        .form([
            ("merchantCode", "DS0001"),
            ("amount", "50000"),
            ("merchantOrderId", order.order_code.as_str()),
            ("resultCode", "01"),
            ("reference", "DTK-INV-20261211"),
            ("signature", valid_sig.as_str()),
        ])
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ignored", "order_code": order.order_code, "result_code": "01" }));

    // 3) Amount mismatch with valid signature for tampered amount -> 422
    let mismatch_sig = sign_duitku_callback("DS0001", "10000", &order.order_code, "duitku-sandbox-api-key-999");
    app.post("/api/webhooks/payments/duitku")
        .form([
            ("merchantCode", "DS0001"),
            ("amount", "10000"),
            ("merchantOrderId", order.order_code.as_str()),
            ("resultCode", "00"),
            ("reference", "DTK-INV-20261211"),
            ("signature", mismatch_sig.as_str()),
        ])
        .await
        .assert_unprocessable();

    // 4) Valid form callback -> 200 settled, order paid, 2 tickets issued
    app.post("/api/webhooks/payments/duitku")
        .form([
            ("merchantCode", "DS0001"),
            ("amount", "50000"),
            ("merchantOrderId", order.order_code.as_str()),
            ("resultCode", "00"),
            ("reference", "DTK-INV-20261211"),
            ("signature", valid_sig.as_str()),
        ])
        .await
        .assert_ok()
        .assert_json(json!({ "status": "settled", "order_code": order.order_code }));

    let settled = Order::find_or_fail(order.id).await?;
    assert_eq!(settled.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);
    mail.assert_sent_times::<Message>(1);

    // 5) Replay -> 200 already_processed
    app.post("/api/webhooks/payments/duitku")
        .form([
            ("merchantCode", "DS0001"),
            ("amount", "50000"),
            ("merchantOrderId", order.order_code.as_str()),
            ("resultCode", "00"),
            ("reference", "DTK-INV-20261211"),
            ("signature", valid_sig.as_str()),
        ])
        .await
        .assert_ok()
        .assert_json(json!({ "status": "already_processed", "order_code": order.order_code }));
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);

    Ok(())
}

#[laravel::test(app = unconfigured_gateway_app)]
async fn webhook_rejects_unconfigured_provider_secrets_before_db_writes(app: Application) -> laravel::Result<()> {
    let (_org, event, tier) = seed_paid_tier_event().await?;
    let buyer = User::factory().unesa_student().create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| o.total_idr(50_000).quantity(2))
        .create()
        .await?;

    let sig = sign_midtrans(&order.order_code, "200", "50000.00", "");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-unconf-1",
            "order_id": order.order_code,
            "status_code": "200",
            "gross_amount": "50000.00",
            "transaction_status": "settlement",
            "signature_key": sig,
        }))
        .await
        .assert_unauthorized();

    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "")
        .json(json!({
            "id": "xnd-unconf-1",
            "external_id": order.order_code,
            "status": "PAID",
            "amount": 50000,
        }))
        .await
        .assert_unauthorized();

    assert_eq!(PaymentWebhookEvent::query().count().await?, 0);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 0);

    Ok(())
}

#[laravel::test(app = midtrans_app)]
async fn midtrans_webhook_rejects_bad_signature_and_settles_valid_order_idempotently(
    app: Application,
) -> laravel::Result<()> {
    let (_org, event, tier) = seed_paid_tier_event().await?;
    let buyer = User::factory().unesa_student().create().await?;
    let mail = mail::fake();

    // Checkout under Midtrans creates pending order with midtrans_qris method and live pay UI
    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 2,
            "attendees": [
                { "name": "Siti Aminah", "nim": "23051204021" },
                { "name": "Bagus Saputra", "nim": null }
            ]
        }))
        .await
        .assert_redirect();

    let order = Order::query()
        .filter(Order::user_id.eq(buyer.id))
        .order_by(Order::id.desc())
        .first()
        .await?
        .expect("pending order created");
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(order.payment_method, PaymentMethod::MidtransQris);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.reserved_count, 2);

    // Pay page passes is_simulation: false and simulate endpoint is blocked
    let pay_page = app
        .get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_ok()
        .assert_inertia();
    pay_page.equals("is_simulation", false).has("qris_payload");

    app.post(format!("/orders/{}/pay/simulate", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_forbidden();

    // Invalid signature -> 401 with zero DB mutations
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-bad-sig-1",
            "order_id": order.order_code,
            "status_code": "200",
            "gross_amount": "50000.00",
            "transaction_status": "settlement",
            "signature_key": "0000000000000000",
        }))
        .await
        .assert_unauthorized();

    assert_eq!(PaymentWebhookEvent::query().count().await?, 0);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    mail.assert_nothing_sent();

    // Intermediate pending notification -> 200 OK without marking paid or blocking subsequent settlement
    let pending_sig = sign_midtrans(&order.order_code, "201", "50000.00", "SB-Mid-server-test-secret-123");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-tx-001",
            "order_id": order.order_code,
            "status_code": "201",
            "gross_amount": "50000.00",
            "transaction_status": "pending",
            "signature_key": pending_sig,
        }))
        .await
        .assert_ok();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    mail.assert_nothing_sent();

    // Closing sales window after hold started still permits settlement while pending
    let mut ev_mut = event.clone();
    laravel::model::update!(ev_mut {
        status: EventStatus::Closed,
    })
    .await?;

    // Valid settlement webhook -> 200 OK, reserved -> sold, signed tickets issued, OrderPaid dispatched
    let settle_sig = sign_midtrans(&order.order_code, "200", "50000.00", "SB-Mid-server-test-secret-123");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-tx-001",
            "order_id": order.order_code,
            "status_code": "200",
            "gross_amount": "50000.00",
            "transaction_status": "settlement",
            "signature_key": settle_sig,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "settled", "order_code": order.order_code }));

    let settled_order = Order::find_or_fail(order.id).await?;
    assert_eq!(settled_order.status, OrderStatus::Paid);
    assert!(settled_order.paid_at.is_some());

    let refreshed_tier = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(refreshed_tier.reserved_count, 0);
    assert_eq!(refreshed_tier.sold_count, 2);

    let tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;
    assert_eq!(tickets.len(), 2);
    let key = app_signing_key();
    for t in &tickets {
        let payload = app::services::ticket_crypto::sign_qr_payload(&key, event.id, &t.ticket_code);
        assert_eq!(verify_qr_payload(&key, event.id, &payload).unwrap(), t.ticket_code);
    }

    mail.assert_sent_times::<Message>(1);

    // Sequential replay with identical (provider, external_event_id) -> 200 OK idempotently, zero duplicates
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-tx-001",
            "order_id": order.order_code,
            "status_code": "200",
            "gross_amount": "50000.00",
            "transaction_status": "settlement",
            "signature_key": settle_sig,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "already_processed" }));

    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);
    let tier_after_replay = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(tier_after_replay.sold_count, 2);
    assert_eq!(tier_after_replay.reserved_count, 0);
    mail.assert_sent_times::<Message>(1);

    // Different external_event_id for an already-paid order -> 200 OK idempotently (already_paid)
    let second_sig = sign_midtrans(&order.order_code, "200", "50000.00", "SB-Mid-server-test-secret-123");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-tx-002",
            "order_id": order.order_code,
            "status_code": "200",
            "gross_amount": "50000.00",
            "transaction_status": "settlement",
            "signature_key": second_sig,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "already_paid", "order_code": order.order_code }));
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);
    mail.assert_sent_times::<Message>(1);

    // Unknown provider returns 404 and missing order returns 404 without recording webhook event
    app.post("/api/webhooks/payments/unknown")
        .json(json!({ "order_id": order.order_code }))
        .await
        .assert_not_found();
    let missing_sig = sign_midtrans("ORD-MISSING99", "200", "25000.00", "SB-Mid-server-test-secret-123");
    app.post("/api/webhooks/payments/midtrans")
        .json(json!({
            "transaction_id": "mid-tx-missing",
            "order_id": "ORD-MISSING99",
            "status_code": "200",
            "gross_amount": "25000.00",
            "transaction_status": "settlement",
            "signature_key": missing_sig,
        }))
        .await
        .assert_not_found();
    assert_eq!(
        PaymentWebhookEvent::query()
            .filter(PaymentWebhookEvent::external_event_id.eq("mid-tx-missing"))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test(app = xendit_app)]
async fn xendit_webhook_validates_token_amount_and_live_ui(app: Application) -> laravel::Result<()> {
    let (org, event, tier) = seed_paid_tier_event().await?;
    let buyer = User::factory().unesa_student().create().await?;
    let mail = mail::fake();

    app.post(format!("/events/{}/checkout", event.slug))
        .acting_as(&buyer)
        .json(json!({
            "ticket_tier_id": tier.id,
            "quantity": 1,
            "attendees": [{ "name": "Raka Pratama", "nim": "23051204033" }]
        }))
        .await
        .assert_redirect();

    let order = Order::query()
        .filter(Order::user_id.eq(buyer.id))
        .order_by(Order::id.desc())
        .first()
        .await?
        .expect("xendit pending order");
    assert_eq!(order.payment_method, PaymentMethod::XenditQris);

    app.get(format!("/orders/{}/pay", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_simulation", false);

    // Invalid x-callback-token -> 401
    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "wrong-token")
        .json(json!({
            "id": "xnd-evt-bad",
            "external_id": order.order_code,
            "status": "PAID",
            "amount": 25000,
        }))
        .await
        .assert_unauthorized();
    assert_eq!(PaymentWebhookEvent::query().count().await?, 0);

    // Amount mismatch -> 422
    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "xnd-callback-token-secret-456")
        .json(json!({
            "id": "xnd-evt-mismatch",
            "external_id": order.order_code,
            "status": "PAID",
            "amount": 10000,
        }))
        .await
        .assert_unprocessable();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // Valid Xendit PAID callback -> 200 OK
    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "xnd-callback-token-secret-456")
        .json(json!({
            "id": "xnd-evt-001",
            "external_id": order.order_code,
            "status": "PAID",
            "amount": 25000,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "settled", "order_code": order.order_code }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 1);
    mail.assert_sent_times::<Message>(1);

    // Cancelled order or suspended organizer must NOT issue tickets
    let cancelled_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .cancelled()
        .state(|o, _| o.total_idr(25_000).quantity(1))
        .create()
        .await?;
    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "xnd-callback-token-secret-456")
        .json(json!({
            "id": "xnd-evt-cancelled",
            "external_id": cancelled_order.order_code,
            "status": "SUCCEEDED",
            "amount": 25000,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "rejected" }));
    assert_eq!(
        Ticket::query()
            .filter(Ticket::order_id.eq(cancelled_order.id))
            .count()
            .await?,
        0
    );

    let mut org_mut = org;
    laravel::model::update!(org_mut {
        status: app::domain::unesa::OrganizerStatus::Suspended,
    })
    .await?;
    let susp_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(|o, _| o.total_idr(25_000).quantity(1))
        .create()
        .await?;
    app.post("/api/webhooks/payments/xendit")
        .header("x-callback-token", "xnd-callback-token-secret-456")
        .json(json!({
            "id": "xnd-evt-susp",
            "external_id": susp_order.order_code,
            "status": "PAID",
            "amount": 25000,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "rejected" }));
    assert_eq!(
        Ticket::query()
            .filter(Ticket::order_id.eq(susp_order.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[cfg(feature = "sqlite")]
#[laravel::test]
async fn concurrent_webhook_replay_and_expiry_race_never_corrupt_counts_or_oversell() -> laravel::Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let db_path = std::env::temp_dir().join(format!("nesavent-webhook-race-{}-{unique}.sqlite", std::process::id()));
    let _cleanup = TempSqliteCleanup(db_path.clone());
    let db_url = format!("sqlite://{}?mode=rwc", db_path.display());

    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "concurrency"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", db_url.as_str()),
            ("DB_MAX_CONNECTIONS", "4"),
            ("MAIL_MAILER", "log"),
            ("QUEUE_CONNECTION", "sync"),
            ("PAYMENT_PROVIDER", "xendit"),
            ("XENDIT_CALLBACK_TOKEN", "xnd-race-token"),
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
            let event = Event::factory()
                .for_(Event::organizer, &org)
                .published()
                .create()
                .await?;
            let tier = TicketTier::factory()
                .for_(TicketTier::event, &event)
                .paid(25_000)
                .state(|t, _| t.quota(2).max_per_order(2))
                .create()
                .await?;

            let buyer1 = User::factory().unesa_student().create().await?;
            let buyer2 = User::factory().unesa_student().create().await?;

            // 1) Concurrent webhook replay (8 simultaneous identical Xendit callbacks for 2-ticket order)
            app.post(format!("/events/{}/checkout", event.slug))
                .acting_as(&buyer1)
                .json(json!({
                    "ticket_tier_id": tier.id,
                    "quantity": 2,
                    "attendees": [{ "name": "Racer 1" }, { "name": "Racer 2" }]
                }))
                .await
                .assert_redirect();

            let order1 = Order::query()
                .filter(Order::user_id.eq(buyer1.id))
                .first()
                .await?
                .expect("order1 exists");

            let mut replay_handles = Vec::with_capacity(8);
            for _ in 0..8 {
                let app_clone = app.clone();
                let code = order1.order_code.clone();
                replay_handles.push(tokio::spawn(async move {
                    let resp = app_clone
                        .post("/api/webhooks/payments/xendit")
                        .header("x-callback-token", "xnd-race-token")
                        .json(json!({
                            "id": "xnd-replay-race-001",
                            "external_id": code,
                            "status": "SUCCEEDED",
                            "amount": 50000,
                        }))
                        .await;
                    assert_eq!(resp.status().as_u16(), 200);
                    resp.text().to_string()
                }));
            }

            let mut settled_count = 0usize;
            for h in replay_handles {
                let body = h.await.expect("webhook replay task panicked");
                if body.contains("\"settled\"") {
                    settled_count += 1;
                }
            }
            assert_eq!(
                settled_count, 1,
                "exactly 1 concurrent replay may transition to settled"
            );
            assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order1.id)).count().await?, 2);
            let tier_after_replay = TicketTier::find_or_fail(tier.id).await?;
            assert_eq!(tier_after_replay.sold_count, 2);
            assert_eq!(tier_after_replay.reserved_count, 0);

            // 2) Expiry + late webhook race: tier2 quota=2, order2 expired and buyer2 claimed the freed quota,
            //    then late webhook arrives -> must NEVER corrupt reserved_count < 0 or oversell > quota.
            let tier2 = TicketTier::factory()
                .for_(TicketTier::event, &event)
                .paid(25_000)
                .state(|t, _| t.quota(2).max_per_order(2))
                .create()
                .await?;

            app.post(format!("/events/{}/checkout", event.slug))
                .acting_as(&buyer1)
                .json(json!({
                    "ticket_tier_id": tier2.id,
                    "quantity": 2,
                    "attendees": [{ "name": "Exp 1" }, { "name": "Exp 2" }]
                }))
                .await
                .assert_redirect();

            let order2 = Order::query()
                .filter(Order::ticket_tier_id.eq(tier2.id))
                .first()
                .await?
                .expect("order2 exists");

            let past_ts =
                app::services::sqlite_tx::format_sqlite_timestamp(laravel::now().minus(1.minutes()).timestamp());
            let oid2 = order2.id;
            db::query!("UPDATE orders SET expires_at = {past_ts} WHERE id = {oid2}")
                .update()
                .await?;

            let check_now = laravel::now().timestamp();
            let app_exp = app.clone();
            let app_wh = app.clone();
            let code2 = order2.order_code.clone();

            let exp_task = tokio::spawn(async move {
                app_exp
                    .scope(async || release_all_expired_orders(check_now).await)
                    .await
            });
            let wh_task = tokio::spawn(async move {
                app_wh
                    .post("/api/webhooks/payments/xendit")
                    .header("x-callback-token", "xnd-race-token")
                    .json(json!({
                        "id": "xnd-expiry-race-002",
                        "external_id": code2,
                        "status": "PAID",
                        "amount": 50000,
                    }))
                    .await
                    .status()
                    .as_u16()
            });

            let _ = exp_task.await.expect("expiry task panicked");
            let wh_status = wh_task.await.expect("webhook task panicked");
            assert_eq!(wh_status, 200);

            let t2_after = TicketTier::find_or_fail(tier2.id).await?;
            assert!(t2_after.reserved_count >= 0, "reserved_count must never be negative");
            assert!(
                t2_after.sold_count + t2_after.reserved_count <= t2_after.quota,
                "sold + reserved must never exceed quota"
            );

            // Now force-test the already-expired + sold-out scenario:
            let tier3 = TicketTier::factory()
                .for_(TicketTier::event, &event)
                .paid(25_000)
                .state(|t, _| t.quota(1).max_per_order(1))
                .create()
                .await?;
            app.post(format!("/events/{}/checkout", event.slug))
                .acting_as(&buyer1)
                .json(json!({
                    "ticket_tier_id": tier3.id,
                    "quantity": 1,
                    "attendees": [{ "name": "Late Buyer" }]
                }))
                .await
                .assert_redirect();
            let late_order = Order::query()
                .filter(Order::ticket_tier_id.eq(tier3.id))
                .first()
                .await?
                .expect("late order exists");
            let late_id = late_order.id;
            db::query!("UPDATE orders SET expires_at = {past_ts} WHERE id = {late_id}")
                .update()
                .await?;
            release_all_expired_orders(laravel::now().timestamp()).await.unwrap();

            // Another buyer claims the freed 1-ticket quota
            app.post(format!("/events/{}/checkout", event.slug))
                .acting_as(&buyer2)
                .json(json!({
                    "ticket_tier_id": tier3.id,
                    "quantity": 1,
                    "attendees": [{ "name": "Buyer Two" }]
                }))
                .await
                .assert_redirect();

            // Late webhook arrives for already-expired order while quota is now held by buyer2 -> rejected safely!
            app.post("/api/webhooks/payments/xendit")
                .header("x-callback-token", "xnd-race-token")
                .json(json!({
                    "id": "xnd-late-soldout-003",
                    "external_id": late_order.order_code,
                    "status": "PAID",
                    "amount": 25000,
                }))
                .await
                .assert_ok()
                .assert_json(json!({ "status": "rejected" }));

            let t3_after = TicketTier::find_or_fail(tier3.id).await?;
            assert_eq!(t3_after.reserved_count, 1);
            assert_eq!(t3_after.sold_count, 0);
            assert_eq!(
                Ticket::query()
                    .filter(Ticket::order_id.eq(late_order.id))
                    .count()
                    .await?,
                0
            );

            Ok(())
        })
        .await
}

#[laravel::test(app = duitku_app)]
async fn duitku_verify_payment_fallback_checks_transaction_status_and_settles_order(
    app: Application,
) -> laravel::Result<()> {
    let provider = DuitkuProvider::new(
        Some("DS0001".into()),
        Some("duitku-sandbox-api-key-999".into()),
        false,
        None,
    );
    let expected_sig = hex::encode(Md5::digest(b"DS0001NSV-ORD-TEST1duitku-sandbox-api-key-999"));
    assert_eq!(
        provider.sign_transaction_status("NSV-ORD-TEST1").as_deref(),
        Some(expected_sig.as_str())
    );

    let (_org, event, tier) = seed_paid_tier_event().await?;
    let buyer = User::factory().unesa_student().create().await?;

    // 1. Checkout creates Duitku invoice
    {
        let _http = client::fake().with(
            "https://api-sandbox.duitku.com/api/merchant/createInvoice",
            client::response().json(json!({
                "merchantCode": "DS0001",
                "reference": "DTK-VERIFY-001",
                "paymentUrl": "https://sandbox.duitku.com/topup/topupdirectv2.aspx?ref=DTK-VERIFY-001",
                "statusCode": "00",
                "statusMessage": "SUCCESS"
            })),
        );

        app.post(format!("/events/{}/checkout", event.slug))
            .acting_as(&buyer)
            .json(json!({
                "ticket_tier_id": tier.id,
                "quantity": 1,
                "attendees": [{ "name": "Diha Verify", "nim": "24051204009" }]
            }))
            .await
            .assert_redirect();
    }

    let order = Order::query()
        .filter(Order::user_id.eq(buyer.id))
        .first()
        .await?
        .expect("Duitku order exists");
    let expected_status_sig = provider
        .sign_transaction_status(&order.order_code)
        .expect("signature generated");

    // 2. While Duitku still returns statusCode "01" (Pending), verify keeps order Pending
    {
        let http = client::fake().with(
            "https://sandbox.duitku.com/webapi/api/merchant/transactionStatus",
            client::response().json(json!({
                "merchantOrderId": order.order_code,
                "reference": "DTK-VERIFY-001",
                "amount": "25000",
                "statusCode": "01",
                "statusMessage": "PENDING"
            })),
        );

        app.post(format!("/orders/{}/pay/verify", order.order_code))
            .acting_as(&buyer)
            .await
            .assert_redirect_to(format!("/orders/{}/pay", order.order_code));

        http.assert_sent(|req| {
            req.method() == Method::POST
                && req.url() == "https://sandbox.duitku.com/webapi/api/merchant/transactionStatus"
                && req.data()["merchantCode"] == "DS0001"
                && req.data()["merchantOrderId"] == order.order_code
                && req.data()["signature"] == expected_status_sig
        });
    }
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // 3. When Duitku returns statusCode "00" (Paid), verify settles order and issues e-ticket
    {
        let mail = mail::fake();
        let _http = client::fake().with(
            "https://sandbox.duitku.com/webapi/api/merchant/transactionStatus",
            client::response().json(json!({
                "merchantOrderId": order.order_code,
                "reference": "DTK-VERIFY-001",
                "amount": "25000",
                "statusCode": "00",
                "statusMessage": "SUCCESS"
            })),
        );

        app.post(format!("/orders/{}/pay/verify", order.order_code))
            .acting_as(&buyer)
            .await
            .assert_redirect_to("/tickets");

        mail.assert_sent_times::<Message>(1);
    }

    let paid = Order::find_or_fail(order.id).await?;
    assert_eq!(paid.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 1);

    // 4. Calling verify again on an already-paid order is idempotent
    app.post(format!("/orders/{}/pay/verify", order.order_code))
        .acting_as(&buyer)
        .await
        .assert_redirect_to("/tickets");
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 1);

    Ok(())
}
