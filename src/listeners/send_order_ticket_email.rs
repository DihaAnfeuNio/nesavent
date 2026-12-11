use laravel::event::{Event, listener};
use laravel::mail;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::domain::unesa::OrderStatus;
use crate::events::OrderPaid;
use crate::models::Order;
use crate::services::mail_template::build_branded_message;

fn format_wib(ts: Timestamp) -> String {
    ts.plus(7.hours()).strftime("%d-%m-%Y %H:%M WIB").to_string()
}

fn format_idr(amount: i64) -> String {
    if amount <= 0 {
        return "Gratis".to_string();
    }
    let digits = amount.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("Rp {formatted}")
}

pub struct SendOrderTicketEmail;

#[listener(queued)]
impl SendOrderTicketEmail {
    pub async fn handle(event: Event<OrderPaid>) -> laravel::Result<()> {
        let Some(order) = Order::query()
            .with((Order::user, Order::event, Order::ticket_tier, Order::tickets))
            .find(event.order_id)
            .await?
        else {
            return Ok(());
        };

        if order.status != OrderStatus::Paid {
            return Ok(());
        }

        let ticket_lines = if order.tickets.is_empty() {
            "- Tiket sedang disiapkan di halaman Tiket Saya.".to_string()
        } else {
            order
                .tickets
                .iter()
                .map(|t| match t.attendee_nim.as_deref() {
                    Some(nim) if !nim.is_empty() => format!("- {} ({} | NIM: {})", t.ticket_code, t.attendee_name, nim),
                    _ => format!("- {} ({})", t.ticket_code, t.attendee_name),
                })
                .collect::<Vec<_>>()
                .join("\n")
        };

        let discount_line = if order.discount_idr > 0 {
            format!("\n        - Diskon Promo: - {}", format_idr(order.discount_idr))
        } else {
            String::new()
        };

        let subject = format!("[Nesavent] E-Tiket Anda untuk {}", order.event.title);
        let body = format!(
            "Halo {},\n\n\
        Pembayaran dan pendaftaran tiket Anda telah terkonfirmasi.\n\n\
        Ringkasan Pesanan:\n\
        - Kode Pesanan: {}\n\
        - Acara: {}\n\
        - Jadwal Mulai: {}\n\
        - Lokasi: {} ({})\n\
        - Tier Tiket: {} ({} tiket){}\n\
        - Total Pembayaran: {}\n\n\
        Daftar E-Tiket Anda:\n\
        {}\n\n\
        Simpan kode tiket ini atau buka menu Tiket Saya di Nesavent untuk menampilkan QR check-in saat hadir di lokasi.\n\n\
        Terima kasih,\n\
        Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
            order.user.name,
            order.order_code,
            order.event.title,
            format_wib(order.event.start_at),
            order.event.venue_name,
            order.event.campus_location.label(),
            order.ticket_tier.name,
            order.quantity,
            discount_line,
            format_idr(order.total_idr),
            ticket_lines,
        );

        let heading = format!("E-Tiket {}", order.event.title);
        mail::to(&order.user)
            .send(build_branded_message(subject, heading, body, None))
            .await?;

        Ok(())
    }
}
