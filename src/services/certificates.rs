use std::fmt::Write as _;

use laravel::db::{self, col};
use laravel::time::Timestamp;

use crate::domain::unesa::{EventStatus, TicketStatus};
use crate::models::{Certificate, Event, EventFeedback, Organizer, Ticket};
use crate::services::db_tx::with_write_tx;
use crate::services::event_lifecycle::parse_jpeg_info;

#[derive(Debug, thiserror::Error)]
pub enum CertificateError {
    #[error("{0}")]
    Unprocessable(String),
    #[error("{0}")]
    Internal(String),
}

impl From<laravel::Error> for CertificateError {
    fn from(value: laravel::Error) -> Self {
        Self::Internal(value.to_string())
    }
}

fn generate_certificate_code() -> String {
    let raw = laravel::str::random(8).to_ascii_uppercase();
    let (left, right) = raw.split_at(4);
    format!("NSV-CERT-{left}-{right}")
}

/// Resolves the certificate title using the organizer's optional override or falling back to `event.title`.
pub fn resolve_certificate_title(event: &Event) -> String {
    event
        .certificate_title_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&event.title)
        .to_string()
}

/// Idempotently fetches or issues a `Certificate` row for a valid, checked-in ticket on a certificate-enabled event.
pub async fn issue_or_fetch_certificate(ticket: &Ticket, event: &Event) -> Result<Certificate, CertificateError> {
    if !event.certificate_enabled {
        return Err(CertificateError::Unprocessable(
            "E-sertifikat belum diaktifkan untuk event ini.".to_string(),
        ));
    }

    if event.status == EventStatus::Cancelled || ticket.status != TicketStatus::Valid || ticket.checked_in_at.is_none()
    {
        return Err(CertificateError::Unprocessable(
            "E-sertifikat hanya dapat diunduh untuk tiket aktif yang sudah melakukan check-in.".to_string(),
        ));
    }

    if event.require_feedback_for_certificate {
        let has_feedback = EventFeedback::query()
            .filter(EventFeedback::ticket_id.eq(ticket.id))
            .exists()
            .await?;
        if !has_feedback {
            return Err(CertificateError::Unprocessable(
                "Isi ulasan acara terlebih dahulu di halaman Tiket Saya untuk mengunduh e-sertifikat.".to_string(),
            ));
        }
    }

    let ticket_id = ticket.id;
    let event_id = event.id;
    let user_id = ticket.user_id;
    let recipient_name = ticket.attendee_name.trim().to_string();
    let now = laravel::now().timestamp();

    with_write_tx::<(), CertificateError, _, _>(|| {
        let recipient_name = recipient_name.clone();
        async move {
            let existing_id: Option<i64> = db::query!(
                "SELECT id FROM certificates WHERE ticket_id = {ticket_id}"
            )
            .scalar()
            .await?;

            if existing_id.is_some() {
                return Ok(());
            }

            #[derive(db::FromRow)]
            struct TicketStateRow {
                status: String,
                checked_in_at: Option<Timestamp>,
            }

            let Some(ticket_state) = db::table("tickets")
                .select(["status", "checked_in_at"])
                .filter(col("id").eq(ticket_id) & col("event_id").eq(event_id))
                .lock_for_update()
                .first::<TicketStateRow>()
                .await?
            else {
                return Err(CertificateError::Unprocessable(
                    "Data tiket atau event tidak ditemukan.".to_string(),
                ));
            };

            #[derive(db::FromRow)]
            struct EventCertRow {
                certificate_enabled: bool,
                status: String,
            }

            let Some(event_state) = db::query!(
                "SELECT certificate_enabled, status FROM events WHERE id = {event_id}"
            )
            .select_one_as::<EventCertRow>()
            .await?
            else {
                return Err(CertificateError::Unprocessable(
                    "Data tiket atau event tidak ditemukan.".to_string(),
                ));
            };

            if !event_state.certificate_enabled {
                return Err(CertificateError::Unprocessable(
                    "E-sertifikat belum diaktifkan untuk event ini.".to_string(),
                ));
            }

            if event_state.status == EventStatus::Cancelled.as_str()
                || ticket_state.status != TicketStatus::Valid.as_str()
                || ticket_state.checked_in_at.is_none()
            {
                return Err(CertificateError::Unprocessable(
                    "E-sertifikat hanya dapat diunduh untuk tiket aktif yang sudah melakukan check-in."
                        .to_string(),
                ));
            }

            for attempt in 0..8 {
                let code = generate_certificate_code();
                let insert_res = db::transaction(async |_| {
                    db::query!(
                        "INSERT INTO certificates \
                         (ticket_id, event_id, user_id, certificate_code, recipient_name, issued_at, created_at, updated_at) \
                         VALUES ({ticket_id}, {event_id}, {user_id}, {code}, {recipient_name}, {now}, {now}, {now})"
                    )
                    .insert()
                    .await
                })
                .await;

                match insert_res {
                    Ok(_) => return Ok(()),
                    Err(err) => {
                        if db::is_unique_violation(&err) {
                            let raced: Option<i64> = db::query!(
                                "SELECT id FROM certificates WHERE ticket_id = {ticket_id}"
                            )
                            .scalar()
                            .await?;
                            if raced.is_some() {
                                return Ok(());
                            }
                            if attempt < 7 {
                                continue;
                            }
                        }
                        return Err(CertificateError::Internal(err.to_string()));
                    }
                }
            }

            Err(CertificateError::Internal(
                "Gagal membuat kode e-sertifikat unik.".to_string(),
            ))
        }
    })
    .await?;

    let certificate = Certificate::query()
        .filter(Certificate::ticket_id.eq(ticket.id))
        .first_or_fail()
        .await
        .map_err(|err| CertificateError::Internal(err.to_string()))?;

    Ok(certificate)
}

fn sanitize_pdf_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;

    for ch in input.chars() {
        let mapped = match ch {
            '\u{2018}' | '\u{2019}' | '`' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            '\u{00A0}' | '\r' | '\n' | '\t' => ' ',
            c if c.is_ascii() && (0x20..=0x7E).contains(&(c as u8)) => c,
            _ => ' ',
        };

        if mapped == ' ' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }

    out.trim().to_string()
}

fn escape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(ch),
        }
    }
    out
}

fn truncate_with_ellipsis(raw: &str, max_chars: usize) -> String {
    if raw.len() <= max_chars || max_chars <= 3 {
        return raw.chars().take(max_chars).collect();
    }
    let mut trimmed = raw.to_string();
    trimmed.truncate(max_chars - 3);
    trimmed = trimmed.trim_end().to_string();
    trimmed.push_str("...");
    trimmed
}

pub(crate) fn wrap_text(input: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let clean = sanitize_pdf_ascii(input);
    if clean.is_empty() || max_lines == 0 || max_chars == 0 {
        return Vec::new();
    }

    let words: Vec<&str> = clean.split_whitespace().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();

    for (idx, word) in words.iter().enumerate() {
        if current.is_empty() {
            current.push_str(word);
            continue;
        }
        if current.len() + 1 + word.len() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else if lines.len() >= max_lines.saturating_sub(1) {
            let mut rest = current;
            for remaining in &words[idx..] {
                rest.push(' ');
                rest.push_str(remaining);
            }
            lines.push(truncate_with_ellipsis(&rest, max_chars));
            return lines;
        } else {
            lines.push(current);
            current = (*word).to_string();
        }
    }

    if !current.is_empty() {
        lines.push(truncate_with_ellipsis(&current, max_chars));
    }

    lines
}

fn approx_text_width(text: &str, font_size: f64, font_key: &str) -> f64 {
    if font_key == "F3" {
        return text.len() as f64 * font_size * 0.60;
    }
    let scale = if font_key == "F2" { 0.56 } else { 0.52 };
    let mut units = 0.0;
    for ch in text.chars() {
        units += match ch {
            'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'f' | 'j' | 'r' | 't' | '(' | ')' | '-' => 0.34,
            ' ' => 0.28,
            'm' | 'w' | 'M' | 'W' => 0.82,
            c if c.is_ascii_uppercase() => 0.66,
            _ => scale,
        };
    }
    units * font_size
}

fn push_centered_text(stream: &mut String, font_key: &str, font_size: f64, y: f64, rgb: &str, text: &str) {
    let clean = sanitize_pdf_ascii(text);
    if clean.is_empty() {
        return;
    }
    let width = approx_text_width(&clean, font_size, font_key);
    let x = (421.0 - width / 2.0).max(56.0);
    let escaped = escape_pdf_literal(&clean);
    let _ = writeln!(
        stream,
        "BT /{font_key} {font_size:.1} Tf {rgb} rg 1 0 0 1 {x:.2} {y:.2} Tm ({escaped}) Tj ET"
    );
}

pub(crate) fn push_left_text(
    stream: &mut String,
    font_key: &str,
    font_size: f64,
    x: f64,
    y: f64,
    rgb: &str,
    text: &str,
) {
    let clean = sanitize_pdf_ascii(text);
    if clean.is_empty() {
        return;
    }
    let escaped = escape_pdf_literal(&clean);
    let _ = writeln!(
        stream,
        "BT /{font_key} {font_size:.1} Tf {rgb} rg 1 0 0 1 {x:.2} {y:.2} Tm ({escaped}) Tj ET"
    );
}

pub(crate) fn push_right_text(
    stream: &mut String,
    font_key: &str,
    font_size: f64,
    right_x: f64,
    y: f64,
    rgb: &str,
    text: &str,
) {
    let clean = sanitize_pdf_ascii(text);
    if clean.is_empty() {
        return;
    }
    let width = approx_text_width(&clean, font_size, font_key);
    let x = (right_x - width).max(56.0);
    let escaped = escape_pdf_literal(&clean);
    let _ = writeln!(
        stream,
        "BT /{font_key} {font_size:.1} Tf {rgb} rg 1 0 0 1 {x:.2} {y:.2} Tm ({escaped}) Tj ET"
    );
}

pub(crate) fn format_indonesian_date(ts: Timestamp) -> String {
    let month_num = ts.strftime("%m").to_string();
    let month_name = match month_num.as_str() {
        "01" => "Januari",
        "02" => "Februari",
        "03" => "Maret",
        "04" => "April",
        "05" => "Mei",
        "06" => "Juni",
        "07" => "Juli",
        "08" => "Agustus",
        "09" => "September",
        "10" => "Oktober",
        "11" => "November",
        "12" => "Desember",
        _ => "",
    };
    let day = ts.strftime("%d").to_string();
    let day_trimmed = day.trim_start_matches('0');
    let year = ts.strftime("%Y").to_string();
    format!("{day_trimmed} {month_name} {year}")
}

/// Generates a clean, self-contained pure-Rust `%PDF-1.4` certificate document (A4 landscape).
pub fn render_certificate_pdf(certificate: &Certificate, event: &Event, organizer: &Organizer) -> Vec<u8> {
    render_certificate_pdf_with_bg(certificate, event, organizer, None)
}

/// Generates a pure-Rust `%PDF-1.4` certificate (A4 landscape), optionally embedding a JPEG background via `/DCTDecode`.
pub fn render_certificate_pdf_with_bg(
    certificate: &Certificate,
    event: &Event,
    organizer: &Organizer,
    bg_jpeg: Option<&[u8]>,
) -> Vec<u8> {
    let cert_title = resolve_certificate_title(event);
    let event_date = format_indonesian_date(event.start_at);
    let issued_date = format_indonesian_date(certificate.issued_at);
    let location_line = format!(
        "{}  |  {} ({})",
        event_date,
        event.venue_name,
        event.campus_location.label()
    );

    let bg_image = bg_jpeg.and_then(|bytes| {
        parse_jpeg_info(bytes)
            .filter(|(_, _, comps)| matches!(*comps, 1 | 3))
            .map(|(w, h, comps)| (bytes, w, h, comps))
    });

    let mut stream = String::with_capacity(2560);

    if bg_image.is_some() {
        stream.push_str("q 842 0 0 595 0 0 cm /Im1 Do Q\n");
        stream.push_str("q /GS1 gs 1 1 1 rg 46 44 750 507 re f Q\n");
        stream.push_str("0.059 0.165 0.373 RG 2.5 w 46 44 750 507 re S\n");
    } else {
        // Outer UNESA Navy frame and inner Warm Gold frame on A4 landscape (842 x 595 pt)
        stream.push_str("1 1 1 rg 0 0 842 595 re f\n");
        stream.push_str("0.059 0.165 0.373 RG 4 w 28 28 786 539 re S\n");
        stream.push_str("0.851 0.608 0.086 RG 1.5 w 38 38 766 519 re S\n");
    }

    // Top UNESA Navy header bar + Warm Gold accent divider
    if bg_image.is_some() {
        stream.push_str("0.059 0.165 0.373 rg 46 472 750 79 re f\n");
        stream.push_str("0.851 0.608 0.086 rg 46 467 750 5 re f\n");
    } else {
        stream.push_str("0.059 0.165 0.373 rg 38 475 766 82 re f\n");
        stream.push_str("0.851 0.608 0.086 rg 38 470 766 5 re f\n");
    }

    push_left_text(&mut stream, "F2", 12.0, 58.0, 530.0, "0.988 0.827 0.302", "NESAVENT");
    push_right_text(
        &mut stream,
        "F1",
        9.5,
        784.0,
        530.0,
        "0.886 0.910 0.941",
        "PLATFORM INDEPENDEN AGENDA KAMPUS UNESA",
    );
    push_centered_text(&mut stream, "F2", 24.0, 493.0, "1 1 1", "SERTIFIKAT PARTISIPASI");

    // Recipient section
    push_centered_text(&mut stream, "F1", 12.0, 424.0, "0.278 0.333 0.412", "Diberikan kepada:");

    let name_lines = wrap_text(&certificate.recipient_name, 38, 2);
    let mut cursor_y = 382.0;
    for line in &name_lines {
        push_centered_text(&mut stream, "F2", 28.0, cursor_y, "0.059 0.165 0.373", line);
        cursor_y -= 32.0;
    }

    // Gold underline below recipient name
    let rule_y = cursor_y + 16.0;
    let _ = writeln!(
        stream,
        "0.851 0.608 0.086 RG 1.8 w 221 {rule_y:.2} m 621 {rule_y:.2} l S"
    );

    let intro_y = rule_y - 30.0;
    push_centered_text(
        &mut stream,
        "F1",
        12.0,
        intro_y,
        "0.278 0.333 0.412",
        "Atas partisipasinya sebagai peserta dalam kegiatan:",
    );

    let title_lines = wrap_text(&cert_title, 54, 2);
    let mut title_y = intro_y - 32.0;
    for line in &title_lines {
        push_centered_text(&mut stream, "F2", 18.5, title_y, "0.059 0.090 0.165", line);
        title_y -= 24.0;
    }

    let org_y = title_y - 10.0;
    push_centered_text(
        &mut stream,
        "F2",
        12.5,
        org_y,
        "0.059 0.165 0.373",
        &format!("Diselenggarakan oleh: {}", organizer.name),
    );

    let loc_lines = wrap_text(&location_line, 78, 2);
    let mut loc_y = org_y - 22.0;
    for line in &loc_lines {
        push_centered_text(&mut stream, "F1", 10.5, loc_y, "0.278 0.333 0.412", line);
        loc_y -= 15.0;
    }

    // Footer divider and verification metadata
    stream.push_str("0.886 0.910 0.941 RG 1 w 58 112 m 784 112 l S\n");
    push_left_text(
        &mut stream,
        "F3",
        10.5,
        58.0,
        86.0,
        "0.059 0.165 0.373",
        &format!("Kode Sertifikat: {}", certificate.certificate_code),
    );
    push_left_text(
        &mut stream,
        "F1",
        9.0,
        58.0,
        68.0,
        "0.278 0.333 0.412",
        &format!("Verifikasi keaslian: /certificates/{}", certificate.certificate_code),
    );

    push_right_text(
        &mut stream,
        "F2",
        10.0,
        784.0,
        86.0,
        "0.059 0.090 0.165",
        &format!("Diterbitkan pada {issued_date}"),
    );
    push_right_text(
        &mut stream,
        "F1",
        8.5,
        784.0,
        68.0,
        "0.392 0.455 0.545",
        "Platform independen komunitas kampus di lingkungan UNESA",
    );

    let stream_bytes = stream.as_bytes();
    assemble_single_page_pdf(842, 595, stream_bytes, bg_image)
}

pub(crate) fn assemble_single_page_pdf(
    width_pt: u32,
    height_pt: u32,
    stream_bytes: &[u8],
    bg_image: Option<(&[u8], u32, u32, u8)>,
) -> Vec<u8> {
    let page_resources = if bg_image.is_some() {
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width_pt} {height_pt}] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R >> /XObject << /Im1 8 0 R >> /ExtGState << /GS1 << /Type /ExtGState /ca 0.88 /CA 0.88 >> >> >> /Contents 7 0 R >>\nendobj\n"
        )
    } else {
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width_pt} {height_pt}] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R >> >> /Contents 7 0 R >>\nendobj\n"
        )
    };

    let mut objects: Vec<Vec<u8>> = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        page_resources.as_bytes().to_vec(),
        b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_vec(),
        b"5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>\nendobj\n".to_vec(),
        b"6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>\nendobj\n".to_vec(),
        {
            let mut obj = Vec::with_capacity(64 + stream_bytes.len());
            obj.extend_from_slice(format!("7 0 obj\n<< /Length {} >>\nstream\n", stream_bytes.len()).as_bytes());
            obj.extend_from_slice(stream_bytes);
            obj.extend_from_slice(b"endstream\nendobj\n");
            obj
        },
    ];

    if let Some((jpeg_bytes, width, height, components)) = bg_image {
        let color_space = if components == 1 { "/DeviceGray" } else { "/DeviceRGB" };
        let header = format!(
            "8 0 obj\n<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace {color_space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg_bytes.len()
        );
        let mut obj = Vec::with_capacity(header.len() + jpeg_bytes.len() + 20);
        obj.extend_from_slice(header.as_bytes());
        obj.extend_from_slice(jpeg_bytes);
        obj.extend_from_slice(b"\nendstream\nendobj\n");
        objects.push(obj);
    }

    let mut pdf = Vec::with_capacity(4096);
    pdf.extend_from_slice(b"%PDF-1.4\n");

    let mut offsets = Vec::with_capacity(objects.len());
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj);
    }

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );

    pdf
}

#[cfg(test)]
mod tests {
    use super::wrap_text;

    #[test]
    fn wrap_text_max_lines_one_truncates_with_ellipsis() {
        let lines = wrap_text("Senin 12 Januari 2026 Pukul 19.00 WIB", 20, 1);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].len() <= 20, "line exceeded max_chars: {}", lines[0]);
        assert!(lines[0].ends_with("..."), "expected ellipsis, got: {}", lines[0]);

        let single_long = wrap_text("Supercalifragilisticexpialidocious", 12, 1);
        assert_eq!(single_long, vec!["Supercali..."]);

        let multi_long_word = wrap_text("Supercalifragilisticexpialidocious Akhir", 12, 1);
        assert_eq!(multi_long_word, vec!["Supercali..."]);
    }
}
