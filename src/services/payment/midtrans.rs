use sha2::{Digest, Sha512};
use subtle::ConstantTimeEq;

use crate::domain::unesa::PaymentMethod;
use crate::services::payment::PaymentProvider;

/// Midtrans QRIS payment provider with SHA-512 webhook signature verification.
#[derive(Clone, Default)]
pub struct MidtransQrisProvider {
    pub server_key: Option<String>,
    pub is_production: bool,
}

impl std::fmt::Debug for MidtransQrisProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidtransQrisProvider")
            .field("server_key", &self.server_key.as_ref().map(|_| "[REDACTED]"))
            .field("is_production", &self.is_production)
            .finish()
    }
}

impl MidtransQrisProvider {
    pub fn new(server_key: Option<String>, is_production: bool) -> Self {
        Self {
            server_key,
            is_production,
        }
    }

    /// Verifies Midtrans `signature_key = SHA512(order_id + status_code + gross_amount + server_key)` in constant time.
    pub fn verify_signature(&self, order_id: &str, status_code: &str, gross_amount: &str, signature_key: &str) -> bool {
        let Some(server_key) = self.server_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        let trimmed_sig = signature_key.trim();
        let Ok(provided_bytes) = hex::decode(trimmed_sig) else {
            return false;
        };
        if provided_bytes.len() != 64 {
            return false;
        }

        let input = format!("{order_id}{status_code}{gross_amount}{server_key}");
        let expected = Sha512::digest(input.as_bytes());
        provided_bytes.as_slice().ct_eq(expected.as_slice()).into()
    }
}

impl PaymentProvider for MidtransQrisProvider {
    fn provider_name(&self) -> &'static str {
        "midtrans"
    }

    fn payment_method(&self) -> PaymentMethod {
        PaymentMethod::MidtransQris
    }

    fn is_simulation(&self) -> bool {
        false
    }

    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        let env_tag = if self.is_production { "PRD" } else { "SBX" };
        format!("MID-{env_tag}-{order_code}-IDR{amount_idr}")
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        format!(
            "00020101021226620016ID.MIDTRANS.QRIS0118{order_code}0215{reference}5406{amount_idr}5802ID5908NESAVENT6008SURABAYA6304MIDT"
        )
    }
}
