use std::collections::BTreeMap;

use laravel::config::Section;
use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::services::PaymentConfig;
use crate::services::ordering::{
    WebhookSettlementError, WebhookSettlementOutcome, WebhookSettlementParams, settle_order_from_webhook,
};
use crate::services::payment::{DuitkuProvider, MidtransQrisProvider, XenditQrisProvider};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebhookProvider {
    Midtrans,
    Xendit,
    Duitku,
}

fn parse_idr_amount_str(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((int_part, frac_part)) = trimmed.split_once('.') {
        if int_part.is_empty()
            || frac_part.is_empty()
            || !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b == b'0')
        {
            return None;
        }
        int_part.parse::<i64>().ok()
    } else if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        trimmed.parse::<i64>().ok()
    } else {
        None
    }
}

fn parse_idr_amount_value(val: &Value) -> Option<i64> {
    match val {
        Value::String(s) => parse_idr_amount_str(s),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                (i >= 0).then_some(i)
            } else if let Some(u) = n.as_u64() {
                i64::try_from(u).ok()
            } else if let Some(f) = n.as_f64() {
                (f.is_finite() && f >= 0.0 && f <= i64::MAX as f64 && f.fract() == 0.0).then_some(f as i64)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn non_empty_str<'a>(val: &'a Value, key: &str) -> Option<&'a str> {
    val.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn outcome_to_response(outcome: Result<WebhookSettlementOutcome, WebhookSettlementError>) -> Response {
    match outcome {
        Ok(WebhookSettlementOutcome::Settled { order_code, .. }) => (
            StatusCode::OK,
            Json(json!({ "status": "settled", "order_code": order_code })),
        )
            .into_response(),
        Ok(WebhookSettlementOutcome::AlreadyProcessed { order_code }) => (
            StatusCode::OK,
            Json(json!({ "status": "already_processed", "order_code": order_code })),
        )
            .into_response(),
        Ok(WebhookSettlementOutcome::AlreadyPaid { order_code }) => (
            StatusCode::OK,
            Json(json!({ "status": "already_paid", "order_code": order_code })),
        )
            .into_response(),
        Ok(WebhookSettlementOutcome::Rejected { order_code, reason }) => (
            StatusCode::OK,
            Json(json!({ "status": "rejected", "order_code": order_code, "reason": reason })),
        )
            .into_response(),
        Err(WebhookSettlementError::NotFound(msg)) => {
            (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response()
        }
        Err(WebhookSettlementError::AmountMismatch(msg)) => {
            (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "error": msg }))).into_response()
        }
        Err(WebhookSettlementError::Internal(msg)) => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": msg }))).into_response()
        }
    }
}

async fn handle_midtrans(config: &PaymentConfig, raw_body: &str) -> Response {
    let provider = MidtransQrisProvider::new(config.midtrans_server_key.clone(), config.midtrans_is_production);

    let Ok(payload) = serde_json::from_str::<Value>(raw_body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Payload JSON tidak valid." })),
        )
            .into_response();
    };

    let order_id = non_empty_str(&payload, "order_id").unwrap_or_default();
    let status_code = non_empty_str(&payload, "status_code").unwrap_or_default();
    let gross_amount_raw = match payload.get("gross_amount") {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let signature_key = non_empty_str(&payload, "signature_key").unwrap_or_default();

    if order_id.is_empty()
        || status_code.is_empty()
        || gross_amount_raw.is_empty()
        || signature_key.is_empty()
        || !provider.verify_signature(order_id, status_code, &gross_amount_raw, signature_key)
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Tanda tangan webhook Midtrans tidak valid atau belum dikonfigurasi." })),
        )
            .into_response();
    }

    let tx_status = non_empty_str(&payload, "transaction_status")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let fraud_status = non_empty_str(&payload, "fraud_status").map(str::to_ascii_lowercase);

    let is_settled = match tx_status.as_str() {
        "settlement" => fraud_status.as_deref() != Some("deny"),
        "capture" => !matches!(fraud_status.as_deref(), Some("challenge" | "deny")),
        _ => false,
    };

    if !is_settled {
        return (
            StatusCode::OK,
            Json(json!({
                "status": "ignored",
                "order_code": order_id,
                "transaction_status": tx_status,
            })),
        )
            .into_response();
    }

    let Some(amount_idr) = parse_idr_amount_str(&gross_amount_raw) else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "Format gross_amount tidak valid." })),
        )
            .into_response();
    };

    let external_event_id = non_empty_str(&payload, "transaction_id")
        .or_else(|| non_empty_str(&payload, "id"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{order_id}:{status_code}:{tx_status}"));

    let outcome = settle_order_from_webhook(WebhookSettlementParams {
        provider: "midtrans",
        external_event_id,
        order_code: order_id.to_string(),
        amount_idr,
        payload_json: raw_body.to_string(),
        now: laravel::now().timestamp(),
    })
    .await;

    outcome_to_response(outcome)
}

async fn handle_xendit(config: &PaymentConfig, callback_token: Option<&str>, raw_body: &str) -> Response {
    let provider = XenditQrisProvider::new(config.xendit_callback_token.clone(), config.xendit_secret_key.clone());

    if !provider.verify_callback_token(callback_token) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Token callback Xendit tidak valid atau belum dikonfigurasi." })),
        )
            .into_response();
    }

    let Ok(payload) = serde_json::from_str::<Value>(raw_body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Payload JSON tidak valid." })),
        )
            .into_response();
    };

    let data = payload.get("data");

    let order_code = non_empty_str(&payload, "external_id")
        .or_else(|| non_empty_str(&payload, "reference_id"))
        .or_else(|| non_empty_str(&payload, "order_code"))
        .or_else(|| data.and_then(|d| non_empty_str(d, "reference_id")))
        .or_else(|| data.and_then(|d| non_empty_str(d, "external_id")))
        .or_else(|| data.and_then(|d| non_empty_str(d, "order_code")))
        .or_else(|| payload.get("qr_code").and_then(|qr| non_empty_str(qr, "external_id")));

    let Some(order_code) = order_code else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "Kode pesanan tidak ditemukan pada payload Xendit." })),
        )
            .into_response();
    };

    let status = non_empty_str(&payload, "status")
        .or_else(|| data.and_then(|d| non_empty_str(d, "status")))
        .unwrap_or_default()
        .to_ascii_uppercase();

    if !matches!(status.as_str(), "PAID" | "SUCCEEDED") {
        return (
            StatusCode::OK,
            Json(json!({
                "status": "ignored",
                "order_code": order_code,
            })),
        )
            .into_response();
    }

    let amount_idr = payload
        .get("amount")
        .and_then(parse_idr_amount_value)
        .or_else(|| payload.get("paid_amount").and_then(parse_idr_amount_value))
        .or_else(|| data.and_then(|d| d.get("amount").and_then(parse_idr_amount_value)));

    let Some(amount_idr) = amount_idr else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "Nominal pembayaran Xendit tidak valid atau tidak ditemukan." })),
        )
            .into_response();
    };

    let external_event_id = non_empty_str(&payload, "id")
        .or_else(|| non_empty_str(&payload, "event_id"))
        .or_else(|| non_empty_str(&payload, "callback_id"))
        .or_else(|| data.and_then(|d| non_empty_str(d, "id")))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{order_code}:{status}"));

    let outcome = settle_order_from_webhook(WebhookSettlementParams {
        provider: "xendit",
        external_event_id,
        order_code: order_code.to_string(),
        amount_idr,
        payload_json: raw_body.to_string(),
        now: laravel::now().timestamp(),
    })
    .await;

    outcome_to_response(outcome)
}

fn extract_duitku_fields(raw_body: &str) -> Result<BTreeMap<String, String>, ()> {
    let trimmed = raw_body.trim();
    if trimmed.starts_with('{') {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed) else {
            return Err(());
        };
        let mut out = BTreeMap::new();
        for (k, v) in map {
            match v {
                Value::String(s) => {
                    out.insert(k, s);
                }
                Value::Number(n) => {
                    out.insert(k, n.to_string());
                }
                _ => {}
            }
        }
        return Ok(out);
    }

    serde_urlencoded::from_str::<BTreeMap<String, String>>(raw_body).map_err(|_| ())
}

async fn handle_duitku(config: &PaymentConfig, raw_body: &str) -> Response {
    let provider = DuitkuProvider::new(
        config.duitku_merchant_code.clone(),
        config.duitku_api_key.clone(),
        config.duitku_is_production,
        config.duitku_callback_url.clone(),
    );

    let Ok(fields) = extract_duitku_fields(raw_body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Payload callback Duitku tidak valid." })),
        )
            .into_response();
    };

    let get_field = |key: &str| fields.get(key).map(|s| s.trim()).filter(|s| !s.is_empty());

    let merchant_code = get_field("merchantCode").unwrap_or_default();
    let amount_raw = get_field("amount").unwrap_or_default();
    let merchant_order_id = get_field("merchantOrderId").unwrap_or_default();
    let signature = get_field("signature").unwrap_or_default();

    if merchant_code.is_empty()
        || amount_raw.is_empty()
        || merchant_order_id.is_empty()
        || signature.is_empty()
        || !provider.verify_callback_signature(merchant_code, amount_raw, merchant_order_id, signature)
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Tanda tangan webhook Duitku tidak valid atau belum dikonfigurasi." })),
        )
            .into_response();
    }

    let result_code = get_field("resultCode").unwrap_or_default();
    if result_code != "00" {
        return (
            StatusCode::OK,
            Json(json!({
                "status": "ignored",
                "order_code": merchant_order_id,
                "result_code": result_code,
            })),
        )
            .into_response();
    }

    let Some(amount_idr) = parse_idr_amount_str(amount_raw) else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "Format amount Duitku tidak valid." })),
        )
            .into_response();
    };

    let external_event_id = get_field("reference")
        .map(str::to_string)
        .unwrap_or_else(|| format!("{merchant_order_id}:{result_code}"));

    let outcome = settle_order_from_webhook(WebhookSettlementParams {
        provider: "duitku",
        external_event_id,
        order_code: merchant_order_id.to_string(),
        amount_idr,
        payload_json: raw_body.to_string(),
        now: laravel::now().timestamp(),
    })
    .await;

    outcome_to_response(outcome)
}

/// Handles signed idempotent payment gateway webhooks (`POST /api/webhooks/payments/{provider}`).
pub async fn handle(
    Params(provider): Params<WebhookProvider>,
    config: Section<PaymentConfig>,
    headers: HeaderMap,
    raw_body: String,
) -> laravel::Result<Response> {
    let callback_token = headers
        .get("x-callback-token")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);

    let response = match provider {
        WebhookProvider::Midtrans => handle_midtrans(&config, &raw_body).await,
        WebhookProvider::Xendit => handle_xendit(&config, callback_token.as_deref(), &raw_body).await,
        WebhookProvider::Duitku => handle_duitku(&config, &raw_body).await,
    };

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::parse_idr_amount_value;

    #[test]
    fn parse_idr_amount_value_rejects_float_overflow() {
        assert_eq!(parse_idr_amount_value(&serde_json::json!(25_000.0)), Some(25_000));
        assert_eq!(parse_idr_amount_value(&serde_json::json!(1e30)), None);
        assert_eq!(parse_idr_amount_value(&serde_json::json!(-100.0)), None);
        assert_eq!(parse_idr_amount_value(&serde_json::json!(100.5)), None);
    }
}
