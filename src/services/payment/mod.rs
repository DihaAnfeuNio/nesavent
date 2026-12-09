/// Payment gateway abstraction so simulated QRIS can be swapped for a real provider (e.g. Midtrans/Xendit) cleanly.
pub trait PaymentProvider: Send + Sync {
    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String;
    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String;
}

/// Local simulated QRIS provider used in MVP development and verification.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimulatedQrisProvider;

impl PaymentProvider for SimulatedQrisProvider {
    fn create_qris_reference(&self, order_code: &str, amount_idr: i64) -> String {
        format!("SIM-QRIS-{order_code}-IDR{amount_idr}")
    }

    fn build_qris_payload(&self, order_code: &str, reference: &str, amount_idr: i64) -> String {
        format!(
            "00020101021226620016ID.NESAVENT.UNESA0118{order_code}0215{reference}5406{amount_idr}5802ID5908NESAVENT6008SURABAYA6304SIMU"
        )
    }
}
