use laravel::head::{self, Head, OgType};
use laravel::http::{Query, Response, StatusCode, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::unesa::{CampusLocation, Faculty};
use crate::http::handlers::events::PublicOrganizerSummary;
use crate::models::{Certificate, Event, Organizer, Ticket, User};
use crate::services::certificates::{
    CertificateError, issue_or_fetch_certificate, render_certificate_pdf_with_bg, resolve_certificate_title,
};

#[derive(Clone, Debug, Default, Serialize)]
#[laravel::query]
pub struct CertificateLookupQuery {
    pub code: Option<String>,
}

/// Public certificate lookup form & quick verification redirect (`GET /certificates`).
pub async fn index(Query(query): Query<CertificateLookupQuery>) -> laravel::Result<Response> {
    let raw = query.code.as_deref().map(str::trim).unwrap_or("");
    if !raw.is_empty() {
        let normalized = raw.to_ascii_uppercase();
        if let Some(cert) = Certificate::query()
            .filter(Certificate::certificate_code.eq(&normalized))
            .first()
            .await?
        {
            return Ok(Redirect::to(format!("/certificates/{}", cert.certificate_code)).into_response());
        }
    }

    head::merge(
        Head::new()
            .title("Cek & Verifikasi E-Sertifikat")
            .description(
                "Masukkan kode e-sertifikat Nesavent untuk memverifikasi keaslian sertifikat kegiatan mahasiswa.",
            )
            .og_type(OgType::Website),
    );

    Ok(inertia::render(
        "Certificates/Index",
        props! {
            searched_code => raw,
            not_found => !raw.is_empty(),
        },
    )
    .into_response())
}

#[derive(Clone, Debug, Serialize)]
pub struct CertificateVerifyEventProp {
    pub title: String,
    pub certificate_title: String,
    pub slug: String,
    pub venue_name: String,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct CertificateVerifyProp {
    pub certificate_code: String,
    pub recipient_name: String,
    pub issued_at: Timestamp,
    pub ticket_code: String,
    pub event: CertificateVerifyEventProp,
    pub organizer: PublicOrganizerSummary,
}

/// Downloads a generated PDF participation certificate for an eligible checked-in ticket (`GET /tickets/{ticket}/certificate.pdf`).
pub async fn download(Authenticated(user): Authenticated<User>, mut ticket: Ticket) -> laravel::Result<Response> {
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }

    ticket.load(Ticket::event).await?;
    let event: &Event = &ticket.event;
    let organizer = Organizer::find_or_fail(event.organizer_id).await?;

    let certificate = match issue_or_fetch_certificate(&ticket, event).await {
        Ok(cert) => cert,
        Err(CertificateError::Unprocessable(message)) => laravel::abort!(422, "{message}"),
        Err(CertificateError::Internal(message)) => return Err(laravel::Error::from(std::io::Error::other(message))),
    };

    let bg_bytes = match event.certificate_bg_path.as_deref() {
        Some(path) => match storage::disk("public") {
            Ok(disk) => disk.get(path).await.ok(),
            Err(_) => None,
        },
        None => None,
    };

    let pdf_bytes = render_certificate_pdf_with_bg(&certificate, event, &organizer, bg_bytes.as_deref());
    let safe_code: String = ticket
        .ticket_code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = if safe_code.is_empty() {
        "tiket".to_string()
    } else {
        safe_code
    };

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"sertifikat-{filename}.pdf\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        pdf_bytes,
    )
        .into_response())
}

/// Publicly verifies a certificate by its unique code (`GET /certificates/{certificate}`).
pub async fn verify(mut certificate: Certificate) -> laravel::Result<Page> {
    certificate.load((Certificate::event, Certificate::ticket)).await?;
    let event: &Event = &certificate.event;
    let ticket: &Ticket = &certificate.ticket;
    let organizer = Organizer::find_or_fail(event.organizer_id).await?;

    let certificate_title = resolve_certificate_title(event);
    let meta_desc = format!(
        "Sertifikat partisipasi terverifikasi untuk {} pada kegiatan {} oleh {}.",
        certificate.recipient_name, certificate_title, organizer.name
    );
    head::merge(
        Head::new()
            .title(format!("Verifikasi Sertifikat {}", certificate.certificate_code))
            .description(meta_desc)
            .og_type(OgType::Website),
    );

    let prop = CertificateVerifyProp {
        certificate_code: certificate.certificate_code,
        recipient_name: certificate.recipient_name,
        issued_at: certificate.issued_at,
        ticket_code: ticket.ticket_code.clone(),
        event: CertificateVerifyEventProp {
            title: event.title.clone(),
            certificate_title,
            slug: event.slug.clone(),
            venue_name: event.venue_name.clone(),
            campus_location: event.campus_location,
            faculty: event.faculty,
            start_at: event.start_at,
            end_at: event.end_at,
        },
        organizer: PublicOrganizerSummary::from(&organizer),
    };

    Ok(inertia::render(
        "Certificates/Verify",
        props! {
            certificate => prop,
        },
    ))
}
