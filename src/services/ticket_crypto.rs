use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QrVerifyError {
    #[error("Format payload QR tiket tidak valid.")]
    InvalidFormat,
    #[error("Tanda tangan QR tiket tidak valid atau tidak cocok.")]
    InvalidSignature,
}

/// Generates a readable, unique-format ticket code (`NSV-XXXX-YYYY`).
pub fn generate_ticket_code() -> String {
    let raw = laravel::str::random(8).to_ascii_uppercase();
    let (left, right) = raw.split_at(4);
    format!("NSV-{left}-{right}")
}

/// Returns the server HMAC signing key derived from `APP_KEY` in application config.
pub fn app_signing_key() -> Vec<u8> {
    if let Some(raw) = laravel::config().app.key.as_deref()
        && !raw.trim().is_empty()
    {
        return raw.as_bytes().to_vec();
    }
    if let Ok(raw) = std::env::var("APP_KEY")
        && !raw.trim().is_empty()
    {
        return raw.into_bytes();
    }
    b"nesavent-development-fallback-signing-key".to_vec()
}

fn compute_truncated_hmac(app_key: &[u8], event_id: i64, ticket_code: &str) -> [u8; 16] {
    let mut mac = HmacSha256::new_from_slice(app_key).expect("HMAC accepts keys of any size");
    let message = format!("nesavent-ticket:v1:{event_id}:{ticket_code}");
    mac.update(message.as_bytes());
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 16];
    out.copy_from_slice(&result[..16]);
    out
}

/// Produces signed QR payload `v1.<ticket_code>.<32-hex>` for an issued ticket.
pub fn sign_qr_payload(app_key: &[u8], event_id: i64, ticket_code: &str) -> String {
    let tag = compute_truncated_hmac(app_key, event_id, ticket_code);
    let sig_hex = hex::encode(tag);
    format!("v1.{ticket_code}.{sig_hex}")
}

/// Verifies signed QR payload `v1.<ticket_code>.<32-hex>` in constant time and returns `ticket_code`.
pub fn verify_qr_payload(app_key: &[u8], event_id: i64, payload: &str) -> Result<String, QrVerifyError> {
    let trimmed = payload.trim();
    let mut parts = trimmed.split('.');
    let version = parts.next().ok_or(QrVerifyError::InvalidFormat)?;
    let ticket_code = parts.next().ok_or(QrVerifyError::InvalidFormat)?;
    let sig_hex = parts.next().ok_or(QrVerifyError::InvalidFormat)?;
    if parts.next().is_some() || version != "v1" || ticket_code.is_empty() || sig_hex.len() != 32 {
        return Err(QrVerifyError::InvalidFormat);
    }

    let provided_bytes = hex::decode(sig_hex).map_err(|_| QrVerifyError::InvalidFormat)?;
    if provided_bytes.len() != 16 {
        return Err(QrVerifyError::InvalidFormat);
    }

    let expected = compute_truncated_hmac(app_key, event_id, ticket_code);
    if provided_bytes.ct_eq(&expected).into() {
        Ok(ticket_code.to_string())
    } else {
        Err(QrVerifyError::InvalidSignature)
    }
}
