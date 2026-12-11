pub mod duitku;
pub mod midtrans;
pub mod xendit;

use crate::config::services::PaymentConfig;
use crate::domain::unesa::PaymentMethod;

pub use duitku::{DuitkuInvoiceParams, DuitkuInvoiceResponse, DuitkuProvider, DuitkuStatusResponse};
pub use midtrans::MidtransQrisProvider;
pub use xendit::XenditQrisProvider;

/// Payment gateway abstraction so simulated QRIS can be swapped for a real provider (Midtrans/Xendit/Duitku) cleanly.
pub trait PaymentProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    fn payment_method(&self) -> PaymentMethod;
    fn is_simulation(&self) -> bool;
    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String;
    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String;
}

/// Local simulated QRIS provider used in MVP development and verification.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimulatedQrisProvider;

impl PaymentProvider for SimulatedQrisProvider {
    fn provider_name(&self) -> &'static str {
        "simulated_qris"
    }

    fn payment_method(&self) -> PaymentMethod {
        PaymentMethod::SimulatedQris
    }

    fn is_simulation(&self) -> bool {
        true
    }

    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        format!("SIM-QRIS-{order_code}-IDR{amount_idr}")
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        format!(
            "00020101021226620016ID.NESAVENT.UNESA0118{order_code}0215{reference}5406{amount_idr}5802ID5908NESAVENT6008SURABAYA6304SIMU"
        )
    }
}

#[derive(Clone, Debug)]
pub enum ActivePaymentProvider {
    Simulated(SimulatedQrisProvider),
    Midtrans(MidtransQrisProvider),
    Xendit(XenditQrisProvider),
    Duitku(DuitkuProvider),
}

impl PaymentProvider for ActivePaymentProvider {
    fn provider_name(&self) -> &'static str {
        match self {
            Self::Simulated(p) => p.provider_name(),
            Self::Midtrans(p) => p.provider_name(),
            Self::Xendit(p) => p.provider_name(),
            Self::Duitku(p) => p.provider_name(),
        }
    }

    fn payment_method(&self) -> PaymentMethod {
        match self {
            Self::Simulated(p) => p.payment_method(),
            Self::Midtrans(p) => p.payment_method(),
            Self::Xendit(p) => p.payment_method(),
            Self::Duitku(p) => p.payment_method(),
        }
    }

    fn is_simulation(&self) -> bool {
        match self {
            Self::Simulated(p) => p.is_simulation(),
            Self::Midtrans(p) => p.is_simulation(),
            Self::Xendit(p) => p.is_simulation(),
            Self::Duitku(p) => p.is_simulation(),
        }
    }

    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        match self {
            Self::Simulated(p) => p.create_qris_reference(order_code, amount_idr),
            Self::Midtrans(p) => p.create_qris_reference(order_code, amount_idr),
            Self::Xendit(p) => p.create_qris_reference(order_code, amount_idr),
            Self::Duitku(p) => p.create_qris_reference(order_code, amount_idr),
        }
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        match self {
            Self::Simulated(p) => p.build_qris_payload(order_code, reference, amount_idr),
            Self::Midtrans(p) => p.build_qris_payload(order_code, reference, amount_idr),
            Self::Xendit(p) => p.build_qris_payload(order_code, reference, amount_idr),
            Self::Duitku(p) => p.build_qris_payload(order_code, reference, amount_idr),
        }
    }
}

/// Resolves the active payment provider from explicit `PaymentConfig`.
pub fn active_provider_from_config(config: &PaymentConfig) -> ActivePaymentProvider {
    match config.provider.trim().to_ascii_lowercase().as_str() {
        "midtrans" | "midtrans_qris" => ActivePaymentProvider::Midtrans(MidtransQrisProvider::new(
            config.midtrans_server_key.clone(),
            config.midtrans_is_production,
        )),
        "xendit" | "xendit_qris" => ActivePaymentProvider::Xendit(XenditQrisProvider::new(
            config.xendit_callback_token.clone(),
            config.xendit_secret_key.clone(),
        )),
        "duitku" | "duitku_pop" => ActivePaymentProvider::Duitku(DuitkuProvider::new(
            config.duitku_merchant_code.clone(),
            config.duitku_api_key.clone(),
            config.duitku_is_production,
            config.duitku_callback_url.clone(),
        )),
        _ => ActivePaymentProvider::Simulated(SimulatedQrisProvider),
    }
}

/// Resolves the active payment provider from application configuration (`PAYMENT_PROVIDER`).
pub fn active_provider() -> ActivePaymentProvider {
    let config = laravel::config();
    active_provider_from_config(config.section::<PaymentConfig>())
}
