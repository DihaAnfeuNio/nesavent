use std::fmt::Write as _;

use laravel::http::{Response, StatusCode, header};
use laravel::prelude::*;

use crate::config::app_domains::AppDomainsConfig;
use crate::domain::unesa::{EventStatus, OrganizerStatus};
use crate::models::{Event, Organizer};

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Serves `/robots.txt` pointing crawlers to the public sitemap while excluding private dashboard/account paths.
pub async fn robots() -> Response {
    let origin = AppDomainsConfig::resolve(&laravel::config()).public_origin;
    let base = origin.trim_end_matches('/');
    let body = format!(
        "User-agent: *\n\
         Disallow: /admin\n\
         Disallow: /organizer\n\
         Disallow: /orders\n\
         Disallow: /tickets\n\
         Disallow: /profile\n\
         Disallow: /saved\n\n\
         Sitemap: {base}/sitemap.xml\n"
    );

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8".to_string())],
        body,
    )
        .into_response()
}

/// Serves `/sitemap.xml` containing static public pages, published events, and approved organizers.
pub async fn sitemap() -> laravel::Result<Response> {
    let origin = AppDomainsConfig::resolve(&laravel::config()).public_origin;
    let base = origin.trim_end_matches('/');

    let events = Event::query()
        .with(Event::organizer)
        .filter(Event::status.eq(EventStatus::Published))
        .order_by(Event::updated_at.desc())
        .get()
        .await?;

    let organizers = Organizer::query()
        .filter(Organizer::status.eq(OrganizerStatus::Approved))
        .order_by(Organizer::updated_at.desc())
        .get()
        .await?;

    let mut xml = String::with_capacity(2048);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");

    const STATIC_PATHS: [&str; 10] = [
        "/",
        "/events",
        "/calendar",
        "/organizers",
        "/certificates",
        "/buat-event",
        "/bantuan",
        "/tentang",
        "/privacy",
        "/terms",
    ];

    for path in STATIC_PATHS {
        let loc = xml_escape(&format!("{base}{path}"));
        let _ = writeln!(xml, "  <url><loc>{loc}</loc></url>");
    }

    for ev in &events {
        let org: &Organizer = &ev.organizer;
        if org.status != OrganizerStatus::Approved {
            continue;
        }
        let loc = xml_escape(&format!("{base}/events/{}", ev.slug));
        let lastmod = ev.updated_at.strftime("%Y-%m-%d").to_string();
        let _ = writeln!(xml, "  <url><loc>{loc}</loc><lastmod>{lastmod}</lastmod></url>");
    }

    for org in &organizers {
        let loc = xml_escape(&format!("{base}/organizers/{}", org.slug));
        let lastmod = org.updated_at.strftime("%Y-%m-%d").to_string();
        let _ = writeln!(xml, "  <url><loc>{loc}</loc><lastmod>{lastmod}</lastmod></url>");
    }

    xml.push_str("</urlset>\n");

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8".to_string())],
        xml,
    )
        .into_response())
}
