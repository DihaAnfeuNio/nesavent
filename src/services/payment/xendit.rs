use subtle::ConstantTimeEq;

use crate::domain::unesa::PaymentMethod;
use crate::services::payment::PaymentProvider;

/// Xendit QRIS payment provider with constant-time callback token verification.
#[derive(Clone, Default)]
pub struct XenditQrisProvider {
    pub callback_token: Option<String>,
    pub secret_key: Option<String>,
}

impl std::fmt::Debug for XenditQrisProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XenditQrisProvider")
            .field("callback_token", &self.callback_token.as_ref().map(|_| "[REDACTED]"))
            .field("secret_key", &self.secret_key.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

impl XenditQrisProvider {
    pub fn new(callback_token: Option<String>, secret_key: Option<String>) -> Self {
        Self {
            callback_token,
            secret_key,
        }
    }

    /// Verifies Xendit's `x-callback-token` header against configured `XENDIT_CALLBACK_TOKEN` in constant time.
    pub fn verify_callback_token(&self, provided_token: Option<&str>) -> bool {
        let Some(expected) = self.callback_token.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        let Some(provided) = provided_token.map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };

        provided.as_bytes().ct_eq(expected.as_bytes()).into()
    }
}

impl PaymentProvider for XenditQrisProvider {
    fn provider_name(&self) -> &'static str {
        "xendit"
    }

    fn payment_method(&self) -> PaymentMethod {
        PaymentMethod::XenditQris
    }

    fn is_simulation(&self) -> bool {
        false
    }

    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        format!("XND-QRIS-{order_code}-IDR{amount_idr}")
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        format!(
            "00020101021226620016ID.XENDIT.QRIS0118{order_code}0215{reference}5406{amount_idr}5802ID5908NESAVENT6008SURABAYA6304XNDT"
        )
    }
}
