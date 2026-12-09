use laravel::db::sqlx;
use laravel::errors::Status;
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::storage;
use laravel::time::Timestamp;

use crate::domain::unesa::EventStatus;
use crate::models::{Event, Order, TicketTier};
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};

pub const MAX_POSTER_BYTES: usize = 2 * 1024 * 1024;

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

/// Validates image format (`jpg`/`png`/`webp`) and size (<= 2 MB) and stores it on the `public` disk.
pub async fn validate_and_store_poster(file: &UploadedFile) -> Result<String, UploadError> {
    let bytes = file.bytes().await?;
    if bytes.is_empty() {
        return Err(UploadError::InvalidPoster("File poster tidak boleh kosong.".into()));
    }
    if bytes.len() > MAX_POSTER_BYTES {
        return Err(UploadError::InvalidPoster("Ukuran poster maksimal 2 MB.".into()));
    }

    let Some(kind) = detect_poster_kind(&bytes) else {
        return Err(UploadError::InvalidPoster(
            "Format poster harus berupa gambar JPG, PNG, atau WebP.".into(),
        ));
    };

    let filename = format!("{}.{}", laravel::str::uuid7(), kind.ext());
    let path = format!("posters/{filename}");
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
pub async fn transition_event_status(event_id: i64, target: EventStatus) -> Result<Event, LifecycleError> {
    let event = Event::find(event_id)
        .await?
        .ok_or_else(|| LifecycleError::NotFound("Event tidak ditemukan.".into()))?;

    can_transition_status(event.status, target)?;

    if target != EventStatus::Cancelled {
        let mut event = event;
        update!(event { status: target }).await?;
        return Ok(event);
    }

    let now_str = format_sqlite_timestamp(laravel::now().timestamp());

    with_immediate_tx::<(), LifecycleError, _>(move |conn| {
        Box::pin(async move {
            let current_status: Option<(String,)> = sqlx::query_as("SELECT status FROM events WHERE id = ?")
                .bind(event_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

            let Some((status_raw,)) = current_status else {
                return Err(LifecycleError::NotFound("Event tidak ditemukan.".into()));
            };

            let current: EventStatus = status_raw
                .parse()
                .map_err(|_| LifecycleError::validation("status", "Status event di basis data tidak valid."))?;
            can_transition_status(current, EventStatus::Cancelled)?;

            let pending_orders: Vec<(i64, i64, i64)> = sqlx::query_as(
                "SELECT id, ticket_tier_id, quantity FROM orders WHERE event_id = ? AND status = 'pending'",
            )
            .bind(event_id)
            .fetch_all(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            for (order_id, tier_id, qty) in pending_orders {
                let cancelled = sqlx::query(
                    "UPDATE orders SET status = 'cancelled', updated_at = ? WHERE id = ? AND status = 'pending'",
                )
                .bind(&now_str)
                .bind(order_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if cancelled.rows_affected() == 1 {
                    sqlx::query(
                        "UPDATE ticket_tiers SET reserved_count = reserved_count - ?, updated_at = ? \
                         WHERE id = ? AND reserved_count >= ?",
                    )
                    .bind(qty)
                    .bind(&now_str)
                    .bind(tier_id)
                    .bind(qty)
                    .execute(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?;
                }
            }

            sqlx::query(
                "UPDATE tickets SET status = 'cancelled', updated_at = ? WHERE event_id = ? AND status = 'valid'",
            )
            .bind(&now_str)
            .bind(event_id)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            sqlx::query("UPDATE events SET status = 'cancelled', updated_at = ? WHERE id = ?")
                .bind(&now_str)
                .bind(event_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

            Ok(())
        })
    })
    .await?;

    Event::find(event_id)
        .await?
        .ok_or_else(|| LifecycleError::NotFound("Event tidak ditemukan.".into()))
}

/// Updates an existing ticket tier while enforcing `quota >= sold_count + reserved_count`.
pub async fn update_ticket_tier(
    event: &Event,
    tier_id: i64,
    input: UpdateTierParams,
) -> Result<TicketTier, LifecycleError> {
    if event.status == EventStatus::Cancelled {
        return Err(LifecycleError::validation(
            "status",
            "Tier pada event yang sudah dibatalkan tidak dapat diubah.",
        ));
    }

    let Some(mut tier) = TicketTier::query()
        .filter(TicketTier::id.eq(tier_id))
        .filter(TicketTier::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Err(LifecycleError::NotFound(
            "Tier tiket tidak ditemukan pada event ini.".into(),
        ));
    };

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

    let committed = tier.sold_count + tier.reserved_count;
    if input.quota < committed {
        return Err(LifecycleError::validation(
            "quota",
            format!("Kuota tidak boleh lebih kecil dari jumlah tiket terjual dan sedang dipesan ({committed})."),
        ));
    }

    update!(tier {
        name: input.name,
        description: input.description,
        price_idr: input.price_idr,
        quota: input.quota,
        max_per_order: input.max_per_order,
        sales_start_at: input.sales_start_at,
        sales_end_at: input.sales_end_at,
        is_active: input.is_active,
        sort_order: input.sort_order,
    })
    .await?;

    Ok(tier)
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
