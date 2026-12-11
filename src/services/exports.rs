use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use laravel::time::{Dates, ToSpan};

use crate::models::{Event, EventFeedback, Ticket, TicketTier};

fn neutralize_csv_formula(value: &str) -> Cow<'_, str> {
    let first = value.chars().next();
    let trimmed_first = value.trim_start_matches(' ').chars().next();
    let needs_prefix = matches!(first, Some('=' | '+' | '-' | '@' | '\t' | '\r'))
        || matches!(trimmed_first, Some('=' | '+' | '-' | '@'));
    if needs_prefix {
        Cow::Owned(format!("'{value}"))
    } else {
        Cow::Borrowed(value)
    }
}

/// Escapes a single CSV cell per RFC 4180 and neutralizes spreadsheet formula-injection prefixes.
pub fn escape_csv_cell(value: &str) -> String {
    let safe = neutralize_csv_formula(value);
    if safe.contains([',', '"', '\n', '\r']) {
        let mut out = String::with_capacity(safe.len() + 4);
        out.push('"');
        for ch in safe.chars() {
            if ch == '"' {
                out.push_str("\"\"");
            } else {
                out.push(ch);
            }
        }
        out.push('"');
        out
    } else {
        safe.into_owned()
    }
}

/// Builds an Excel-compatible UTF-8 BOM RFC 4180 CSV export of all event tickets ordered by `tickets.id ASC`.
pub async fn build_attendees_csv(event_id: i64) -> laravel::Result<String> {
    let event = Event::find_or_fail(event_id).await?;
    let custom_fields = event.custom_fields();

    let tickets = Ticket::query()
        .with(Ticket::ticket_tier)
        .filter(Ticket::event_id.eq(event_id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let mut csv = String::with_capacity(256 + tickets.len() * 128);
    csv.push('\u{FEFF}');
    csv.push_str("ticket_code,attendee_name,attendee_nim,tier_name,status,checked_in_at");
    for field in &custom_fields {
        csv.push(',');
        csv.push_str(&escape_csv_cell(&field.key));
    }
    csv.push_str("\r\n");

    for ticket in tickets {
        let tier: &TicketTier = &ticket.ticket_tier;
        let nim = ticket.attendee_nim.as_deref().unwrap_or("");
        let checked_in_at = ticket.checked_in_at.map(|ts| ts.to_string()).unwrap_or_default();

        let _ = write!(
            csv,
            "{},{},{},{},{},{}",
            escape_csv_cell(&ticket.ticket_code),
            escape_csv_cell(&ticket.attendee_name),
            escape_csv_cell(nim),
            escape_csv_cell(&tier.name),
            escape_csv_cell(ticket.status.as_str()),
            escape_csv_cell(&checked_in_at),
        );

        if !custom_fields.is_empty() {
            let answers: BTreeMap<String, String> = ticket
                .custom_answers_json
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default();
            for field in &custom_fields {
                let ans = answers.get(&field.key).map(String::as_str).unwrap_or("");
                csv.push(',');
                csv.push_str(&escape_csv_cell(ans));
            }
        }

        csv.push_str("\r\n");
    }

    Ok(csv)
}

/// Builds an Excel-compatible UTF-8 BOM RFC 4180 CSV export of all event feedback entries.
pub async fn build_feedbacks_csv(event_id: i64) -> laravel::Result<String> {
    let feedbacks = EventFeedback::query()
        .with(EventFeedback::ticket)
        .filter(EventFeedback::event_id.eq(event_id))
        .order_by(EventFeedback::id.asc())
        .get()
        .await?;

    let mut csv = String::with_capacity(256 + feedbacks.len() * 96);
    csv.push('\u{FEFF}');
    csv.push_str("Nama Peserta,Kode Tiket,Rating,Komentar,Waktu Kirim\r\n");

    for entry in feedbacks {
        let ticket: &Ticket = &entry.ticket;
        let comment = entry.comment.as_deref().unwrap_or("");
        let submitted_wib = entry
            .created_at
            .plus(7.hours())
            .strftime("%Y-%m-%d %H:%M WIB")
            .to_string();

        let _ = write!(
            csv,
            "{},{},{},{},{}\r\n",
            escape_csv_cell(&ticket.attendee_name),
            escape_csv_cell(&ticket.ticket_code),
            entry.rating,
            escape_csv_cell(comment),
            escape_csv_cell(&submitted_wib),
        );
    }

    Ok(csv)
}
