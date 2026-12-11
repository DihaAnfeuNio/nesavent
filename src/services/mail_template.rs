use laravel::mail::Message;

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_body_paragraphs(body: &str) -> String {
    let blocks: Vec<String> = body
        .split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty())
        .map(|block| {
            let lines: Vec<String> = block
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(escape_html)
                .collect();

            format!(
                "<p style=\"margin:0 0 14px 0;font-size:15px;line-height:1.65;color:#1F2937;\">{}</p>",
                lines.join("<br />")
            )
        })
        .collect();

    blocks.join("\n")
}

/// Renders a responsive HTML email using Nesavent UNESA Navy and Warm Gold styling.
pub fn render_branded_html(heading: &str, body: &str, cta: Option<(&str, &str)>) -> String {
    let heading_html = escape_html(heading.trim());
    let content_html = format_body_paragraphs(body);
    let cta_html = match cta {
        Some((label, url)) if url.starts_with("http://") || url.starts_with("https://") => {
            format!(
                "<div style=\"margin:24px 0 8px 0;\">\
                    <a href=\"{}\" style=\"display:inline-block;background-color:#0F2A5F;color:#FFFFFF;text-decoration:none;font-weight:600;font-size:14px;padding:12px 22px;border-radius:8px;border-bottom:2px solid #D99B16;\">{}</a>\
                </div>",
                escape_html(url),
                escape_html(label),
            )
        }
        _ => String::new(),
    };

    format!(
        "<!doctype html>\
<html lang=\"id\">\
<head><meta charset=\"utf-8\" /><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" /></head>\
<body style=\"margin:0;padding:0;background-color:#F6F4EF;font-family:'Plus Jakarta Sans',-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;\">\
<table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"background-color:#F6F4EF;padding:28px 16px;\">\
<tr><td align=\"center\">\
<table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"max-width:600px;background-color:#FFFFFF;border:1px solid #E5E0D5;border-radius:14px;overflow:hidden;\">\
<tr><td style=\"background-color:#0F2A5F;padding:20px 28px;border-bottom:4px solid #D99B16;\">\
<span style=\"display:inline-block;font-size:18px;font-weight:800;letter-spacing:0.04em;color:#FFFFFF;\">NESAVENT</span>\
<div style=\"margin-top:4px;font-size:12px;color:#E5E7EB;\">Direktori &amp; Tiket Kegiatan Mahasiswa UNESA</div>\
</td></tr>\
<tr><td style=\"padding:28px;\">\
<h1 style=\"margin:0 0 18px 0;font-size:20px;line-height:1.35;font-weight:700;color:#0F2A5F;\">{}</h1>\
{}\
{}\
</td></tr>\
<tr><td style=\"padding:18px 28px;background-color:#FAF8F3;border-top:1px solid #ECE7DC;font-size:12px;line-height:1.55;color:#6B7280;\">\
Nesavent adalah platform independen untuk publikasi acara dan pengelolaan tiket kegiatan di lingkungan kampus UNESA.\
</td></tr>\
</table>\
</td></tr>\
</table>\
</body>\
</html>",
        heading_html, content_html, cta_html
    )
}

/// Builds a transactional email with both branded HTML and plain-text fallback.
pub fn build_branded_message(
    subject: impl Into<String>,
    heading: impl AsRef<str>,
    body: impl AsRef<str>,
    cta: Option<(&str, &str)>,
) -> Message {
    let subject = subject.into();
    let plain_text = body.as_ref();
    let html_body = render_branded_html(heading.as_ref(), plain_text, cta);

    Message::new().subject(subject).html(html_body).text(plain_text)
}

#[cfg(test)]
mod tests {
    use super::render_branded_html;

    #[test]
    fn renders_escaped_heading_and_cta() {
        let html = render_branded_html(
            "Tiket <Konfirmasi>",
            "Halo & selamat datang.\n\nDetail:\n- Kode: NV-1",
            Some(("Lihat Tiket", "https://nesavent.id/tickets?a=1&b=2")),
        );

        assert!(html.contains("#0F2A5F"));
        assert!(html.contains("#D99B16"));
        assert!(html.contains("Tiket &lt;Konfirmasi&gt;"));
        assert!(html.contains("Halo &amp; selamat datang."));
        assert!(html.contains("https://nesavent.id/tickets?a=1&amp;b=2"));
    }
}
