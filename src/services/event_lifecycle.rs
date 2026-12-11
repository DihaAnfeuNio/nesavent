use laravel::db::{self, col};
use laravel::errors::Status;
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::storage;
use laravel::time::Timestamp;
use laravel::workflow;

use crate::domain::unesa::EventStatus;
use crate::events::EventCancelled;
use crate::models::{Event, Order, TicketTier};
use crate::services::audit::{self, AuditContext};
use crate::services::db_tx::with_write_tx;
use crate::workflows::{OrderHoldResolution, hold_token};

pub const MAX_POSTER_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CERT_BG_BYTES: usize = 3 * 1024 * 1024;

#[derive(Debug, thiserror::Error, Status)]
pub enum LifecycleError {
    #[error("{message}")]
    #[status(422)]
    Validation { field: &'static str, message: String },

    #[error("{0}")]
    #[status(404)]
    NotFound(String),

    #[error("Terjadi kesalahan pada server saat memproses event.")]
    Internal(String),
}

impl From<laravel::Error> for LifecycleError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

impl LifecycleError {
    pub fn validation(field: &'static str, message: impl Into<String>) -> Self {
        Self::Validation {
            field,
            message: message.into(),
        }
    }
}

#[derive(Debug, thiserror::Error, Status)]
pub enum UploadError {
    #[error("{0}")]
    #[status(422)]
    InvalidPoster(String),

    #[error("Gagal menyimpan file poster: {0}")]
    Storage(String),
}

impl From<laravel::Error> for UploadError {
    fn from(err: laravel::Error) -> Self {
        Self::Storage(err.to_string())
    }
}

impl From<std::io::Error> for UploadError {
    fn from(err: std::io::Error) -> Self {
        Self::Storage(err.to_string())
    }
}

#[derive(Clone, Debug)]
pub struct UpdateTierParams {
    pub name: String,
    pub description: Option<String>,
    pub price_idr: i64,
    pub quota: i64,
    pub max_per_order: i64,
    pub sales_start_at: Option<Timestamp>,
    pub sales_end_at: Option<Timestamp>,
    pub is_active: bool,
    pub sort_order: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PosterImageKind {
    Png,
    Jpg,
    Webp,
}

impl PosterImageKind {
    pub const fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
        }
    }

    pub const fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

/// Detects JPG/PNG/WebP strictly from file magic bytes to reject spoofed extensions or MIME headers.
pub fn detect_poster_kind(bytes: &[u8]) -> Option<PosterImageKind> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(PosterImageKind::Png);
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(PosterImageKind::Jpg);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(PosterImageKind::Webp);
    }
    None
}

/// Validates a poster filename segment for `/storage/posters/{filename}` to block traversal.
pub fn is_safe_poster_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename.len() <= 128
        && !filename.contains('/')
        && !filename.contains('\\')
        && !filename.contains("..")
        && !filename.contains('\0')
        && filename
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Maps safe poster file extensions to an image Content-Type.
pub fn poster_content_type(filename: &str) -> Option<&'static str> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Some("image/png")
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("image/jpeg")
    } else if lower.ends_with(".webp") {
        Some("image/webp")
    } else {
        None
    }
}

async fn validate_and_store_image_into(file: &UploadedFile, dir: &str, label: &str) -> Result<String, UploadError> {
    let bytes = file.bytes().await?;
    if bytes.is_empty() {
        return Err(UploadError::InvalidPoster(format!("File {label} tidak boleh kosong.")));
    }
    if bytes.len() > MAX_POSTER_BYTES {
        return Err(UploadError::InvalidPoster(format!("Ukuran {label} maksimal 2 MB.")));
    }

    let Some(kind) = detect_poster_kind(&bytes) else {
        return Err(UploadError::InvalidPoster(format!(
            "Format {label} harus berupa gambar JPG, PNG, atau WebP."
        )));
    };

    let filename = format!("{}.{}", laravel::str::uuid7(), kind.ext());
    let path = format!("{dir}/{filename}");
    storage::disk("public")?.put(&path, bytes).await?;

    Ok(path)
}

/// Validates image format (`jpg`/`png`/`webp`) and size (<= 2 MB) and stores it on the `public` disk.
pub async fn validate_and_store_poster(file: &UploadedFile) -> Result<String, UploadError> {
    validate_and_store_image_into(file, "posters", "poster").await
}

/// Validates organizer logo image (`jpg`/`png`/`webp`, <= 2 MB) and stores it under `organizers/`.
pub async fn validate_and_store_organizer_logo(file: &UploadedFile) -> Result<String, UploadError> {
    validate_and_store_image_into(file, "organizers", "logo organisasi").await
}

/// Parses `(width, height, components)` from JPEG SOF markers without external image crates.
pub fn parse_jpeg_info(bytes: &[u8]) -> Option<(u32, u32, u8)> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }

    let mut pos = 2usize;
    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }

        let marker = bytes[pos];
        pos += 1;

        if matches!(marker, 0x00 | 0x01 | 0xD0..=0xD8) {
            continue;
        }
        if marker == 0xD9 {
            break;
        }

        if pos + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > bytes.len() {
            break;
        }

        if matches!(marker, 0xC0..=0xC2) && seg_len >= 8 {
            let height = u16::from_be_bytes([bytes[pos + 3], bytes[pos + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[pos + 5], bytes[pos + 6]]) as u32;
            let components = bytes[pos + 7];
            if width > 0 && height > 0 {
                return Some((width, height, components));
            }
            return None;
        }

        pos += seg_len;
    }

    None
}

/// Parses `(width, height)` from a JPEG byte slice.
pub fn parse_jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    parse_jpeg_info(bytes).map(|(w, h, _)| (w, h))
}

/// Validates a custom certificate JPEG background (<= 3 MB, 400..=4000 px) and stores it under `certificates/`.
pub async fn validate_and_store_certificate_bg(file: &UploadedFile) -> Result<String, UploadError> {
    let bytes = file.bytes().await?;
    if bytes.is_empty() {
        return Err(UploadError::InvalidPoster(
            "File latar e-sertifikat tidak boleh kosong.".into(),
        ));
    }
    if bytes.len() > MAX_CERT_BG_BYTES {
        return Err(UploadError::InvalidPoster(
            "Ukuran latar e-sertifikat maksimal 3 MB.".into(),
        ));
    }

    let Some((width, height, components)) = parse_jpeg_info(&bytes) else {
        return Err(UploadError::InvalidPoster(
            "Latar e-sertifikat harus berupa file JPEG yang valid.".into(),
        ));
    };

    if !(400..=4000).contains(&width) || !(400..=4000).contains(&height) || !matches!(components, 1 | 3) {
        return Err(UploadError::InvalidPoster(
            "Resolusi latar e-sertifikat harus antara 400x400 hingga 4000x4000 piksel (RGB/Grayscale JPEG).".into(),
        ));
    }

    let filename = format!("{}.jpg", laravel::str::uuid7());
    let path = format!("certificates/{filename}");
    storage::disk("public")?.put(&path, bytes).await?;

    Ok(path)
}

/// Validates whether an event can transition from `current` to `target`.
pub fn can_transition_status(current: EventStatus, target: EventStatus) -> Result<(), LifecycleError> {
    if current == EventStatus::Cancelled {
        return Err(LifecycleError::validation(
            "status",
            "Event yang sudah dibatalkan bersifat final dan tidak dapat diubah statusnya.",
        ));
    }

    let allowed = matches!(
        (current, target),
        (EventStatus::Draft, EventStatus::Published)
            | (EventStatus::Published, EventStatus::Closed | EventStatus::Cancelled)
            | (EventStatus::Closed, EventStatus::Published | EventStatus::Cancelled)
    );

    if !allowed {
        return Err(LifecycleError::validation(
            "status",
            "Perubahan status event tidak diizinkan dari status saat ini.",
        ));
    }

    Ok(())
}

/// Transitions an event's lifecycle status, performing an atomic multi-table cascade on `cancelled`.
pub async fn transition_event_status(
    event_id: i64,
    target: EventStatus,
    audit_ctx: Option<&AuditContext>,
) -> Result<Event, LifecycleError> {
    let event = Event::find(event_id)
        .await?
        .ok_or_else(|| LifecycleError::NotFound("Event tidak ditemukan.".into()))?;

    can_transition_status(event.status, target)?;

    if target != EventStatus::Cancelled {
        let mut event = event;
        update!(event { status: target }).await?;
        return Ok(event);
    }

    let now = laravel::now().timestamp();
    let audit_ctx = audit_ctx.cloned();

    let cancelled_order_ids = with_write_tx::<Vec<i64>, LifecycleError, _, _>(|| {
        let audit_ctx = audit_ctx.clone();
        async move {
            #[derive(db::FromRow)]
            struct EventCancelRow {
                organizer_id: i64,
                title: String,
                slug: String,
                status: String,
            }

            let current_event: Option<EventCancelRow> = db::table("events")
                .select(["organizer_id", "title", "slug", "status"])
                .filter(col("id").eq(event_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(current_event) = current_event else {
                return Err(LifecycleError::NotFound("Event tidak ditemukan.".into()));
            };

            let current: EventStatus = current_event
                .status
                .parse()
                .map_err(|_| LifecycleError::validation("status", "Status event di basis data tidak valid."))?;
            can_transition_status(current, EventStatus::Cancelled)?;

            #[derive(db::FromRow)]
            struct PendingOrderRow {
                id: i64,
                ticket_tier_id: i64,
                quantity: i64,
                promo_code_id: Option<i64>,
            }

            let pending_orders: Vec<PendingOrderRow> = db::table("orders")
                .select(["id", "ticket_tier_id", "quantity", "promo_code_id"])
                .filter(col("event_id").eq(event_id) & col("status").eq("pending"))
                .lock_for_update()
                .get()
                .await?;

            let mut cancelled_order_ids = Vec::new();
            for pending in pending_orders {
                let order_id = pending.id;
                let tier_id = pending.ticket_tier_id;
                let qty = pending.quantity;
                let cancelled = db::query!(
                    "UPDATE orders SET status = 'cancelled', updated_at = {now} \
                     WHERE id = {order_id} AND status = 'pending'"
                )
                .update()
                .await?;

                if cancelled == 1 {
                    cancelled_order_ids.push(order_id);
                    db::query!(
                        "UPDATE ticket_tiers SET reserved_count = reserved_count - {qty}, updated_at = {now} \
                         WHERE id = {tier_id} AND reserved_count >= {qty}"
                    )
                    .update()
                    .await?;

                    if let Some(pid) = pending.promo_code_id {
                        db::query!(
                            "UPDATE promo_codes SET used_count = used_count - 1, updated_at = {now} \
                             WHERE id = {pid} AND used_count > 0"
                        )
                        .update()
                        .await?;
                    }
                }
            }

            db::query!(
                "UPDATE tickets SET status = 'cancelled', updated_at = {now} \
                 WHERE event_id = {event_id} AND status = 'valid'"
            )
            .update()
            .await?;

            db::query!("UPDATE events SET status = 'cancelled', updated_at = {now} WHERE id = {event_id}")
                .update()
                .await?;

            if let Some(ctx) = audit_ctx.as_ref() {
                audit::record_in_tx(
                    ctx.actor_user_id,
                    "event.cancel",
                    "event",
                    event_id,
                    serde_json::json!({
                        "event_title": current_event.title,
                        "event_slug": current_event.slug,
                        "organizer_id": current_event.organizer_id,
                        "previous_status": current.as_str(),
                        "new_status": "cancelled",
                    }),
                    ctx.ip.as_deref(),
                )
                .await?;
            }

            Ok(cancelled_order_ids)
        }
    })
    .await?;

    for order_id in cancelled_order_ids {
        let _ = workflow::resume(hold_token(order_id), OrderHoldResolution::Cancelled).await;
    }

    let event = Event::find(event_id)
        .await?
        .ok_or_else(|| LifecycleError::NotFound("Event tidak ditemukan.".into()))?;

    if let Err(err) = (EventCancelled { event_id: event.id }).dispatch().await {
        laravel::report(err);
    }

    Ok(event)
}

/// Updates an existing ticket tier atomically while enforcing `quota >= sold_count + reserved_count`
/// and recording an in-transaction audit entry when a published event tier's quota changes.
pub async fn update_ticket_tier(
    event: &Event,
    tier_id: i64,
    input: UpdateTierParams,
    audit_ctx: Option<&AuditContext>,
) -> Result<TicketTier, LifecycleError> {
    if input.price_idr < 0 {
        return Err(LifecycleError::validation(
            "price_idr",
            "Harga tiket tidak boleh bernilai negatif.",
        ));
    }
    if input.quota < 1 {
        return Err(LifecycleError::validation("quota", "Kuota tiket minimal 1."));
    }
    if input.max_per_order < 1 {
        return Err(LifecycleError::validation(
            "max_per_order",
            "Maksimal pembelian per pesanan minimal 1 tiket.",
        ));
    }
    if let (Some(start), Some(end)) = (input.sales_start_at, input.sales_end_at)
        && end <= start
    {
        return Err(LifecycleError::validation(
            "sales_end_at",
            "Waktu berakhir penjualan tier harus setelah waktu mulai penjualan.",
        ));
    }

    let event_id = event.id;
    let now = laravel::now().timestamp();
    let audit_ctx = audit_ctx.cloned();

    with_write_tx::<(), LifecycleError, _, _>(|| {
        let input = input.clone();
        let audit_ctx = audit_ctx.clone();
        async move {
            #[derive(db::FromRow)]
            struct EventRow {
                title: String,
                status: String,
            }

            let event_row: Option<EventRow> = db::table("events")
                .select(["title", "status"])
                .filter(col("id").eq(event_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(event_row) = event_row else {
                return Err(LifecycleError::NotFound("Event tidak ditemukan.".into()));
            };

            let current_event_status: EventStatus = event_row
                .status
                .parse()
                .map_err(|_| LifecycleError::validation("status", "Status event di basis data tidak valid."))?;
            if current_event_status == EventStatus::Cancelled {
                return Err(LifecycleError::validation(
                    "status",
                    "Tier pada event yang sudah dibatalkan tidak dapat diubah.",
                ));
            }

            #[derive(db::FromRow)]
            struct TierRow {
                quota: i64,
                sold_count: i64,
                reserved_count: i64,
            }

            let tier_row: Option<TierRow> = db::table("ticket_tiers")
                .select(["quota", "sold_count", "reserved_count"])
                .filter(col("id").eq(tier_id) & col("event_id").eq(event_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(tier_row) = tier_row else {
                return Err(LifecycleError::NotFound(
                    "Tier tiket tidak ditemukan pada event ini.".into(),
                ));
            };

            let committed = tier_row.sold_count + tier_row.reserved_count;
            if input.quota < committed {
                return Err(LifecycleError::validation(
                    "quota",
                    format!(
                        "Kuota tidak boleh lebih kecil dari jumlah tiket terjual dan sedang dipesan ({committed})."
                    ),
                ));
            }

            let tier_name = input.name.clone();
            let tier_desc = input.description.clone();
            let price_idr = input.price_idr;
            let quota = input.quota;
            let max_per_order = input.max_per_order;
            let sales_start_at = input.sales_start_at;
            let sales_end_at = input.sales_end_at;
            let is_active = input.is_active;
            let sort_order = input.sort_order;

            db::query!(
                "UPDATE ticket_tiers \
                 SET name = {tier_name}, description = {tier_desc}, price_idr = {price_idr}, \
                     quota = {quota}, max_per_order = {max_per_order}, \
                     sales_start_at = {sales_start_at}, sales_end_at = {sales_end_at}, \
                     is_active = {is_active}, sort_order = {sort_order}, updated_at = {now} \
                 WHERE id = {tier_id} AND event_id = {event_id}"
            )
            .update()
            .await?;

            if current_event_status == EventStatus::Published
                && tier_row.quota != input.quota
                && let Some(ctx) = audit_ctx.as_ref()
            {
                audit::record_in_tx(
                    ctx.actor_user_id,
                    "tier.quota_update",
                    "ticket_tier",
                    tier_id,
                    serde_json::json!({
                        "event_id": event_id,
                        "event_title": event_row.title,
                        "tier_name": input.name,
                        "previous_quota": tier_row.quota,
                        "new_quota": input.quota,
                    }),
                    ctx.ip.as_deref(),
                )
                .await?;
            }

            Ok(())
        }
    })
    .await?;

    TicketTier::find(tier_id)
        .await?
        .ok_or_else(|| LifecycleError::NotFound("Tier tiket tidak ditemukan pada event ini.".into()))
}

/// Deletes an unused ticket tier (`sold_count + reserved_count == 0` and zero orders).
pub async fn delete_ticket_tier(event: &Event, tier_id: i64) -> Result<(), LifecycleError> {
    if event.status == EventStatus::Cancelled {
        return Err(LifecycleError::validation(
            "status",
            "Tier pada event yang sudah dibatalkan tidak dapat dihapus.",
        ));
    }

    let Some(tier) = TicketTier::query()
        .filter(TicketTier::id.eq(tier_id))
        .filter(TicketTier::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Err(LifecycleError::NotFound(
            "Tier tiket tidak ditemukan pada event ini.".into(),
        ));
    };

    let has_orders = Order::query()
        .filter(Order::ticket_tier_id.eq(tier.id))
        .exists()
        .await?;
    if tier.sold_count + tier.reserved_count > 0 || has_orders {
        return Err(LifecycleError::validation(
            "tier",
            "Tier yang sudah memiliki transaksi atau reservasi tidak dapat dihapus. Nonaktifkan tier sebagai gantinya.",
        ));
    }

    tier.delete().await?;
    Ok(())
}

/// Hard-deletes a `draft` event only when it has zero orders.
pub async fn delete_event(event: &Event) -> Result<(), LifecycleError> {
    if event.status != EventStatus::Draft {
        return Err(LifecycleError::validation(
            "status",
            "Hanya event berstatus draf yang dapat dihapus permanen. Gunakan status Tutup atau Batalkan.",
        ));
    }

    let has_orders = Order::query().filter(Order::event_id.eq(event.id)).exists().await?;
    if has_orders {
        return Err(LifecycleError::validation(
            "status",
            "Event yang sudah memiliki transaksi tidak dapat dihapus permanen.",
        ));
    }

    let poster_path = event.poster_path.clone();
    event.clone().delete().await?;

    if let Some(path) = poster_path {
        let _ = storage::disk("public")?.delete(&path).await;
    }

    Ok(())
}
