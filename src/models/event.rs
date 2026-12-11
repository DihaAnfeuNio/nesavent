use std::collections::HashSet;

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::domain::unesa::{AudienceType, CampusLocation, EventCategory, EventStatus, Faculty};
use crate::models::{
    Certificate, EventAnnouncement, EventBookmark, EventFeedback, EventWaitlist, Order, Organizer, PayoutRequest,
    PromoCode, RefundRequest, Ticket, TicketTier,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRegistrationField {
    pub key: String,
    pub label: String,
    pub field_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

fn sanitize_field_key(raw: &str, fallback_idx: usize) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("pertanyaan_{}", fallback_idx + 1)
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Validates and normalizes JSON-encoded organizer custom checkout fields (`None` if empty).
pub fn parse_and_validate_custom_fields(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed: Vec<CustomRegistrationField> =
        serde_json::from_str(trimmed).map_err(|_| "Format daftar pertanyaan checkout tidak valid.".to_string())?;
    if parsed.is_empty() {
        return Ok(None);
    }
    if parsed.len() > 8 {
        return Err("Maksimal 8 pertanyaan kustom per event.".to_string());
    }

    let mut normalized = Vec::with_capacity(parsed.len());
    let mut seen_keys = HashSet::new();

    for (idx, field) in parsed.into_iter().enumerate() {
        let label = field.label.trim().to_string();
        if label.len() < 2 || label.len() > 100 {
            return Err(format!(
                "Label pertanyaan #{} harus antara 2 hingga 100 karakter.",
                idx + 1
            ));
        }

        let field_type = field.field_type.trim().to_ascii_lowercase();
        if !matches!(field_type.as_str(), "text" | "select" | "checkbox") {
            return Err(format!(
                "Tipe pertanyaan #{} harus berupa text, select, atau checkbox.",
                idx + 1
            ));
        }

        let mut options = Vec::new();
        if field_type == "select" {
            for opt in field.options {
                let clean = opt.trim().to_string();
                if !clean.is_empty() && !options.contains(&clean) {
                    options.push(clean);
                }
            }
            if options.len() < 2 {
                return Err(format!(
                    "Pertanyaan pilihan \"{label}\" minimal harus memiliki 2 opsi jawaban."
                ));
            }
            if options.len() > 15 {
                return Err(format!("Pertanyaan pilihan \"{label}\" maksimal memiliki 15 opsi."));
            }
        }

        let base_key = sanitize_field_key(
            if field.key.trim().is_empty() {
                &label
            } else {
                &field.key
            },
            idx,
        );
        let mut key = base_key.clone();
        let mut suffix = 2usize;
        while !seen_keys.insert(key.clone()) {
            key = format!("{base_key}_{suffix}");
            suffix += 1;
        }

        normalized.push(CustomRegistrationField {
            key,
            label,
            field_type,
            required: field.required,
            options,
        });
    }

    let json = serde_json::to_string(&normalized)
        .map_err(|err| format!("Gagal menyusun daftar pertanyaan checkout: {err}"))?;
    Ok(Some(json))
}

#[model(route_key = "slug")]
pub struct Event {
    pub id: i64,
    pub organizer_id: i64,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub description: String,
    pub poster_path: Option<String>,
    pub category: EventCategory,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub venue_name: String,
    pub audience_type: AudienceType,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    #[default]
    pub status: EventStatus,
    #[default]
    pub certificate_enabled: bool,
    pub certificate_title_override: Option<String>,
    pub certificate_bg_path: Option<String>,
    pub custom_fields_json: Option<String>,
    #[default]
    pub is_featured: bool,
    pub featured_rank: Option<i64>,
    pub attendee_access_url: Option<String>,
    pub attendee_access_label: Option<String>,
    #[default]
    pub require_feedback_for_certificate: bool,
    #[default]
    pub requires_approval: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organizer: BelongsTo<Organizer>,
    #[has_many]
    pub ticket_tiers: HasMany<TicketTier>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub promo_codes: HasMany<PromoCode>,
    #[has_many]
    pub waitlists: HasMany<EventWaitlist>,
    #[has_many]
    pub certificates: HasMany<Certificate>,
    #[has_many]
    pub bookmarks: HasMany<EventBookmark>,
    #[has_many]
    pub announcements: HasMany<EventAnnouncement>,
    #[has_many]
    pub payout_requests: HasMany<PayoutRequest>,
    #[has_many]
    pub refund_requests: HasMany<RefundRequest>,
    #[has_many]
    pub feedbacks: HasMany<EventFeedback>,
}

impl Event {
    pub fn custom_fields(&self) -> Vec<CustomRegistrationField> {
        self.custom_fields_json
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Vec<CustomRegistrationField>>(raw).ok())
            .unwrap_or_default()
    }
}

#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        let code = fake.unique().alphanumeric(6).to_ascii_lowercase();
        let title = format!("Kegiatan Kampus UNESA {code}");
        let slug = title.slug();
        let start_at = fake.future(14.days());
        let end_at = start_at.plus(3.hours());

        create!(Event {
            organizer: Organizer::factory().approved(),
            title,
            slug,
            summary: "Agenda kegiatan mahasiswa dan civitas akademika Universitas Negeri Surabaya.",
            description: "Deskripsi lengkap acara kampus UNESA lengkap dengan informasi pembicara dan jadwal.",
            category: EventCategory::SeminarWorkshop,
            campus_location: CampusLocation::Ketintang,
            faculty: Faculty::FT,
            venue_name: "Auditorium Utama Kampus Ketintang UNESA",
            audience_type: AudienceType::Public,
            start_at,
            end_at,
            status: EventStatus::Draft,
        })
    }

    pub fn published(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Published))
    }

    pub fn closed(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Closed))
    }

    pub fn cancelled(self) -> Self {
        self.state(|event, _| event.status(EventStatus::Cancelled))
    }

    pub fn unesa_only(self) -> Self {
        self.state(|event, _| event.audience_type(AudienceType::UnesaOnly))
    }
}
