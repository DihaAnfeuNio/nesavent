use std::fmt::Write as _;

use crate::models::{Event, Order, Organizer, TicketTier, User};
use crate::services::certificates::{
    assemble_single_page_pdf, format_indonesian_date, push_left_text, push_right_text, wrap_text,
};

fn format_idr(amount: i64) -> String {
    let neg = amount < 0;
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + 8);
    if neg {
        out.push('-');
    }
    out.push_str("Rp ");
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Generates a pure-Rust `%PDF-1.4` portrait A4 (`595 x 842 pt`) payment receipt for a paid order.
pub fn render_order_receipt_pdf(
    order: &Order,
    event: &Event,
    tier: &TicketTier,
    organizer: &Organizer,
    buyer: &User,
) -> Vec<u8> {
    let mut stream = String::with_capacity(2048);

    // Clean white canvas + outer subtle frame + UNESA Navy header bar + Warm Gold stripe
    stream.push_str("1 1 1 rg 0 0 595 842 re f\n");
    stream.push_str("0.886 0.910 0.941 RG 1 w 36 36 523 770 re S\n");
    stream.push_str("0.059 0.165 0.373 rg 36 720 523 86 re f\n");
    stream.push_str("0.851 0.608 0.086 rg 36 715 523 5 re f\n");

    push_left_text(&mut stream, "F2", 14.0, 56.0, 774.0, "0.988 0.827 0.302", "NESAVENT");
    push_left_text(&mut stream, "F2", 18.0, 56.0, 742.0, "1 1 1", "KUITANSI PEMBAYARAN");
    push_right_text(&mut stream, "F3", 11.0, 539.0, 774.0, "1 1 1", &order.order_code);
    push_right_text(
        &mut stream,
        "F2",
        10.5,
        539.0,
        742.0,
        "0.529 0.937 0.675",
        "STATUS: LUNAS",
    );

    let paid_label = order
        .paid_at
        .map(format_indonesian_date)
        .unwrap_or_else(|| format_indonesian_date(order.created_at));
    let event_date = format_indonesian_date(event.start_at);

    // Metadata block
    push_left_text(
        &mut stream,
        "F2",
        10.0,
        56.0,
        682.0,
        "0.278 0.333 0.412",
        "DIBAYARKAN OLEH",
    );
    push_left_text(&mut stream, "F2", 12.0, 56.0, 664.0, "0.059 0.090 0.165", &buyer.name);
    push_left_text(&mut stream, "F1", 10.0, 56.0, 648.0, "0.278 0.333 0.412", &buyer.email);

    push_right_text(
        &mut stream,
        "F2",
        10.0,
        539.0,
        682.0,
        "0.278 0.333 0.412",
        "TANGGAL BAYAR",
    );
    push_right_text(&mut stream, "F2", 11.5, 539.0, 664.0, "0.059 0.090 0.165", &paid_label);
    push_right_text(
        &mut stream,
        "F1",
        10.0,
        539.0,
        648.0,
        "0.278 0.333 0.412",
        &format!("Metode: {}", order.payment_method.label()),
    );

    stream.push_str("0.886 0.910 0.941 RG 1 w 56 628 m 539 628 l S\n");

    // Event block
    push_left_text(
        &mut stream,
        "F2",
        10.0,
        56.0,
        604.0,
        "0.278 0.333 0.412",
        "RINCIAN KEGIATAN",
    );
    let mut cursor_y = 584.0;
    for line in wrap_text(&event.title, 62, 2) {
        push_left_text(&mut stream, "F2", 13.0, 56.0, cursor_y, "0.059 0.165 0.373", &line);
        cursor_y -= 17.0;
    }
    push_left_text(
        &mut stream,
        "F1",
        10.0,
        56.0,
        cursor_y - 2.0,
        "0.278 0.333 0.412",
        &format!("Penyelenggara: {}", organizer.name),
    );
    cursor_y -= 18.0;
    push_left_text(
        &mut stream,
        "F1",
        10.0,
        56.0,
        cursor_y,
        "0.278 0.333 0.412",
        &format!(
            "Jadwal & Lokasi: {} | {} ({})",
            event_date,
            event.venue_name,
            event.campus_location.label()
        ),
    );

    // Line items table
    let table_top = cursor_y - 26.0;
    stream.push_str("0.945 0.961 0.976 rg 56 ");
    let _ = writeln!(stream, "{:.2} 483 26 re f", table_top - 26.0);
    push_left_text(
        &mut stream,
        "F2",
        9.5,
        66.0,
        table_top - 17.0,
        "0.059 0.165 0.373",
        "ITEM TIKET",
    );
    push_right_text(
        &mut stream,
        "F2",
        9.5,
        529.0,
        table_top - 17.0,
        "0.059 0.165 0.373",
        "SUBTOTAL",
    );

    let row_y = table_top - 48.0;
    let subtotal_idr = order.unit_price_idr * order.quantity;
    push_left_text(
        &mut stream,
        "F2",
        10.5,
        66.0,
        row_y,
        "0.059 0.090 0.165",
        &format!(
            "{} ({} x {})",
            tier.name,
            order.quantity,
            format_idr(order.unit_price_idr)
        ),
    );
    push_right_text(
        &mut stream,
        "F2",
        10.5,
        529.0,
        row_y,
        "0.059 0.090 0.165",
        &format_idr(subtotal_idr),
    );

    let mut summary_y = row_y - 24.0;
    if order.discount_idr > 0 {
        push_left_text(
            &mut stream,
            "F1",
            10.0,
            66.0,
            summary_y,
            "0.016 0.471 0.341",
            "Potongan Promo",
        );
        push_right_text(
            &mut stream,
            "F2",
            10.0,
            529.0,
            summary_y,
            "0.016 0.471 0.341",
            &format!("- {}", format_idr(order.discount_idr)),
        );
        summary_y -= 22.0;
    }

    stream.push_str("0.059 0.165 0.373 RG 1.2 w 56 ");
    let _ = writeln!(stream, "{:.2} m 539 {:.2} l S", summary_y + 8.0, summary_y + 8.0);
    push_left_text(
        &mut stream,
        "F2",
        12.0,
        66.0,
        summary_y - 12.0,
        "0.059 0.165 0.373",
        "TOTAL DIBAYAR",
    );
    push_right_text(
        &mut stream,
        "F2",
        13.5,
        529.0,
        summary_y - 12.0,
        "0.059 0.165 0.373",
        &format_idr(order.total_idr),
    );

    if let Some(ref reference) = order.payment_reference {
        push_left_text(
            &mut stream,
            "F3",
            9.0,
            56.0,
            summary_y - 44.0,
            "0.392 0.455 0.545",
            &format!("Referensi Pembayaran: {reference}"),
        );
    }

    // Footer
    stream.push_str("0.886 0.910 0.941 RG 1 w 56 88 m 539 88 l S\n");
    push_left_text(
        &mut stream,
        "F1",
        8.5,
        56.0,
        66.0,
        "0.392 0.455 0.545",
        "Dokumen ini diterbitkan otomatis oleh Nesavent sebagai bukti transaksi kegiatan mahasiswa.",
    );
    push_left_text(
        &mut stream,
        "F1",
        8.5,
        56.0,
        53.0,
        "0.392 0.455 0.545",
        "Nesavent merupakan platform independen komunitas kampus di lingkungan UNESA.",
    );

    assemble_single_page_pdf(595, 842, stream.as_bytes(), None)
}
