use laravel::http::client;
use laravel::time::ToSpan;
use md5::Md5;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::domain::unesa::PaymentMethod;
use crate::services::payment::PaymentProvider;

/// Duitku POP payment gateway provider with SHA-256 request signing and MD5 callback verification.
#[derive(Clone, Default)]
pub struct DuitkuProvider {
    pub merchant_code: Option<String>,
    pub api_key: Option<String>,
    pub is_production: bool,
    pub callback_url_override: Option<String>,
}

impl std::fmt::Debug for DuitkuProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DuitkuProvider")
            .field("merchant_code", &self.merchant_code)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("is_production", &self.is_production)
            .field("callback_url_override", &self.callback_url_override)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct DuitkuInvoiceParams {
    pub order_code: String,
    pub amount_idr: i64,
    pub product_details: String,
    pub customer_name: String,
    pub customer_email: String,
    pub callback_url: String,
    pub return_url: String,
    pub expiry_period_minutes: i64,
}

#[derive(Clone, Debug)]
pub struct DuitkuInvoiceResponse {
    pub reference: String,
    pub payment_url: String,
}

#[derive(Clone, Debug)]
pub struct DuitkuStatusResponse {
    pub status_code: String,
    pub status_message: String,
    pub reference: Option<String>,
    pub amount_idr: Option<i64>,
    pub raw_json: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DuitkuApiResponse {
    status_code: Option<String>,
    status_message: Option<String>,
    reference: Option<String>,
    payment_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DuitkuTransactionStatusApiResponse {
    status_code: Option<String>,
    status_message: Option<String>,
    reference: Option<String>,
    amount: Option<serde_json::Value>,
}

fn parse_duitku_amount(val: Option<&serde_json::Value>) -> Option<i64> {
    match val? {
        serde_json::Value::Number(n) => n.as_i64(),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            let int_part = trimmed.split('.').next().unwrap_or(trimmed).trim();
            int_part.parse::<i64>().ok()
        }
        _ => None,
    }
}

fn trimmed_non_empty(opt: &Option<String>) -> Option<&str> {
    opt.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl DuitkuProvider {
    pub fn new(
        merchant_code: Option<String>,
        api_key: Option<String>,
        is_production: bool,
        callback_url_override: Option<String>,
    ) -> Self {
        Self {
            merchant_code,
            api_key,
            is_production,
            callback_url_override,
        }
    }

    pub fn is_configured(&self) -> bool {
        trimmed_non_empty(&self.merchant_code).is_some() && trimmed_non_empty(&self.api_key).is_some()
    }

    pub fn create_invoice_endpoint(&self) -> &'static str {
        if self.is_production {
            "https://api-prod.duitku.com/api/merchant/createInvoice"
        } else {
            "https://api-sandbox.duitku.com/api/merchant/createInvoice"
        }
    }

    pub fn transaction_status_endpoint(&self) -> &'static str {
        if self.is_production {
            "https://passport.duitku.com/webapi/api/merchant/transactionStatus"
        } else {
            "https://sandbox.duitku.com/webapi/api/merchant/transactionStatus"
        }
    }

    /// Computes Duitku `transactionStatus` `signature = MD5(merchantCode + merchantOrderId + apiKey)`.
    pub fn sign_transaction_status(&self, order_code: &str) -> Option<String> {
        let merchant_code = trimmed_non_empty(&self.merchant_code)?;
        let api_key = trimmed_non_empty(&self.api_key)?;
        let raw = format!("{merchant_code}{}{api_key}", order_code.trim());
        Some(hex::encode(Md5::digest(raw.as_bytes())))
    }

    /// Computes Duitku POP `x-duitku-signature = SHA256(merchantCode + timestampMs + apiKey)`.
    pub fn sign_create_invoice(&self, timestamp_ms: i64) -> Option<String> {
        let merchant_code = trimmed_non_empty(&self.merchant_code)?;
        let api_key = trimmed_non_empty(&self.api_key)?;
        let raw = format!("{merchant_code}{timestamp_ms}{api_key}");
        Some(hex::encode(Sha256::digest(raw.as_bytes())))
    }

    /// Verifies Duitku callback `signature = MD5(merchantCode + amount + merchantOrderId + apiKey)` in constant time.
    pub fn verify_callback_signature(
        &self,
        merchant_code: &str,
        amount: &str,
        merchant_order_id: &str,
        signature: &str,
    ) -> bool {
        let Some(expected_merchant) = trimmed_non_empty(&self.merchant_code) else {
            return false;
        };
        let Some(api_key) = trimmed_non_empty(&self.api_key) else {
            return false;
        };
        let provided_merchant = merchant_code.trim();
        if !bool::from(provided_merchant.as_bytes().ct_eq(expected_merchant.as_bytes())) {
            return false;
        }
        let Ok(provided_bytes) = hex::decode(signature.trim()) else {
            return false;
        };
        if provided_bytes.len() != 16 {
            return false;
        }

        let input = format!("{provided_merchant}{amount}{merchant_order_id}{api_key}");
        let expected = Md5::digest(input.as_bytes());
        provided_bytes.as_slice().ct_eq(expected.as_slice()).into()
    }

    /// Calls Duitku POP `createInvoice` API to obtain a hosted `paymentUrl` and `reference`.
    pub async fn create_invoice(
        &self,
        params: DuitkuInvoiceParams,
        now_ms: i64,
    ) -> Result<DuitkuInvoiceResponse, String> {
        let merchant_code = trimmed_non_empty(&self.merchant_code)
            .ok_or_else(|| "DUITKU_MERCHANT_CODE belum dikonfigurasi.".to_string())?;
        let signature = self
            .sign_create_invoice(now_ms)
            .ok_or_else(|| "DUITKU_API_KEY belum dikonfigurasi.".to_string())?;
        let timestamp_str = now_ms.to_string();

        let body = json!({
            "paymentAmount": params.amount_idr,
            "merchantOrderId": params.order_code,
            "productDetails": params.product_details,
            "customerVaName": params.customer_name,
            "email": params.customer_email,
            "callbackUrl": params.callback_url,
            "returnUrl": params.return_url,
            "expiryPeriod": params.expiry_period_minutes,
        });

        let response = client::post(self.create_invoice_endpoint())
            .timeout(15.seconds())
            .accept_json()
            .headers([
                ("x-duitku-merchantcode", merchant_code),
                ("x-duitku-timestamp", timestamp_str.as_str()),
                ("x-duitku-signature", signature.as_str()),
            ])
            .json(body)
            .await
            .map_err(|err| format!("Gagal menghubungi server Duitku: {err}"))?;

        let status = response.status();
        let parsed: DuitkuApiResponse = response
            .json()
            .map_err(|err| format!("Respons Duitku (HTTP {}) tidak valid: {err}", status.as_u16()))?;

        if !status.is_success() {
            let detail = parsed.status_message.as_deref().unwrap_or("Permintaan ditolak");
            return Err(format!("Duitku mengembalikan HTTP {}: {detail}", status.as_u16()));
        }

        if parsed.status_code.as_deref().map(str::trim) != Some("00") {
            let code = parsed.status_code.as_deref().unwrap_or("-");
            let msg = parsed.status_message.as_deref().unwrap_or("Gagal membuat invoice");
            return Err(format!("Duitku statusCode {code}: {msg}"));
        }

        let reference = parsed
            .reference
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Duitku tidak mengembalikan reference invoice.".to_string())?;
        let payment_url = parsed
            .payment_url
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Duitku tidak mengembalikan paymentUrl.".to_string())?;

        Ok(DuitkuInvoiceResponse { reference, payment_url })
    }

    /// Queries Duitku `transactionStatus` API as a fallback if payment callback has not arrived.
    pub async fn check_transaction_status(&self, order_code: &str) -> Result<DuitkuStatusResponse, String> {
        self.check_transaction_status_at(self.transaction_status_endpoint(), order_code)
            .await
    }

    /// Queries a specific Duitku `transactionStatus` URL (used in production and mock HTTP tests).
    pub async fn check_transaction_status_at(
        &self,
        endpoint: &str,
        order_code: &str,
    ) -> Result<DuitkuStatusResponse, String> {
        let merchant_code = trimmed_non_empty(&self.merchant_code)
            .ok_or_else(|| "DUITKU_MERCHANT_CODE belum dikonfigurasi.".to_string())?;
        let signature = self
            .sign_transaction_status(order_code)
            .ok_or_else(|| "DUITKU_API_KEY belum dikonfigurasi.".to_string())?;

        let response = client::post(endpoint)
            .timeout(15.seconds())
            .accept_json()
            .json(json!({
                "merchantCode": merchant_code,
                "merchantOrderId": order_code.trim(),
                "signature": signature,
            }))
            .await
            .map_err(|err| format!("Gagal menghubungi server status Duitku: {err}"))?;

        let http_status = response.status();
        let raw_json = response.text().into_owned();
        let parsed: DuitkuTransactionStatusApiResponse = serde_json::from_str(&raw_json).map_err(|err| {
            format!(
                "Respons status Duitku (HTTP {}) tidak valid: {err}",
                http_status.as_u16()
            )
        })?;

        if !http_status.is_success() {
            let detail = parsed.status_message.as_deref().unwrap_or("Permintaan ditolak");
            return Err(format!("Duitku mengembalikan HTTP {}: {detail}", http_status.as_u16()));
        }

        let status_code = parsed
            .status_code
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Duitku tidak mengembalikan statusCode.".to_string())?;
        let status_message = parsed
            .status_message
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Status transaksi diterima".to_string());
        let amount_idr = parse_duitku_amount(parsed.amount.as_ref());
        let reference = parsed.reference.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        Ok(DuitkuStatusResponse {
            status_code,
            status_message,
            reference,
            amount_idr,
            raw_json,
        })
    }
}

impl PaymentProvider for DuitkuProvider {
    fn provider_name(&self) -> &'static str {
        "duitku"
    }

    fn payment_method(&self) -> PaymentMethod {
        PaymentMethod::Duitku
    }

    fn is_simulation(&self) -> bool {
        false
    }

    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        let env_tag = if self.is_production { "PRD" } else { "SBX" };
        format!("DTK-{env_tag}-{order_code}-IDR{amount_idr}")
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        format!(
            "00020101021226620016ID.DUITKU.QRIS0118{order_code}0215{reference}5406{amount_idr}5802ID5908NESAVENT6008SURABAYA6304DTKU"
        )
    }
}
