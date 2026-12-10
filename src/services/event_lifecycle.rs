use laravel::db::sqlx;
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
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};
use crate::workflows::{OrderHoldResolution, hold_token};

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

    let now_str = format_sqlite_timestamp(laravel::now().timestamp());
    let audit_ctx = audit_ctx.cloned();

    let cancelled_order_ids = with_immediate_tx::<Vec<i64>, LifecycleError, _>(move |conn| {
        Box::pin(async move {
            let current_event: Option<(i64, String, String, String)> =
                sqlx::query_as("SELECT organizer_id, title, slug, status FROM events WHERE id = ?")
                    .bind(event_id)
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?;

            let Some((organizer_id, title, slug, status_raw)) = current_event else {
                return Err(LifecycleError::NotFound("Event tidak ditemukan.".into()));
            };

            let current: EventStatus = status_raw
                .parse()
                .map_err(|_| LifecycleError::validation("status", "Status event di basis data tidak valid."))?;
            can_transition_status(current, EventStatus::Cancelled)?;

            let pending_orders: Vec<(i64, i64, i64, Option<i64>)> = sqlx::query_as(
                "SELECT id, ticket_tier_id, quantity, promo_code_id FROM orders \
                 WHERE event_id = ? AND status = 'pending'",
            )
            .bind(event_id)
            .fetch_all(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            let mut cancelled_order_ids = Vec::new();
            for (order_id, tier_id, qty, promo_code_id) in pending_orders {
                let cancelled = sqlx::query(
                    "UPDATE orders SET status = 'cancelled', updated_at = ? WHERE id = ? AND status = 'pending'",
                )
                .bind(&now_str)
                .bind(order_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if cancelled.rows_affected() == 1 {
                    cancelled_order_ids.push(order_id);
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

                    if let Some(pid) = promo_code_id {
                        sqlx::query(
                            "UPDATE promo_codes SET used_count = used_count - 1, updated_at = ? \
                             WHERE id = ? AND used_count > 0",
                        )
                        .bind(&now_str)
                        .bind(pid)
                        .execute(&mut *conn)
                        .await
                        .map_err(laravel::Error::from)?;
                    }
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

            if let Some(ctx) = audit_ctx.as_ref() {
                audit::record_in_tx(
                    conn,
                    ctx.actor_user_id,
                    "event.cancel",
                    "event",
                    event_id,
                    serde_json::json!({
                        "event_title": title,
                        "event_slug": slug,
                        "organizer_id": organizer_id,
                        "previous_status": current.as_str(),
                        "new_status": "cancelled",
                    }),
                    ctx.ip.as_deref(),
                )
                .await?;
            }

            Ok(cancelled_order_ids)
        })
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
    let now_str = format_sqlite_timestamp(laravel::now().timestamp());
    let sales_start_str = input.sales_start_at.map(format_sqlite_timestamp);
    let sales_end_str = input.sales_end_at.map(format_sqlite_timestamp);
    let audit_ctx = audit_ctx.cloned();

    with_immediate_tx::<(), LifecycleError, _>(move |conn| {
        Box::pin(async move {
            let event_row: Option<(String, String)> = sqlx::query_as("SELECT title, status FROM events WHERE id = ?")
                .bind(event_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;
            let Some((event_title, event_status_raw)) = event_row else {
                return Err(LifecycleError::NotFound("Event tidak ditemukan.".into()));
            };

            let current_event_status: EventStatus = event_status_raw
                .parse()
                .map_err(|_| LifecycleError::validation("status", "Status event di basis data tidak valid."))?;
            if current_event_status == EventStatus::Cancelled {
                return Err(LifecycleError::validation(
                    "status",
                    "Tier pada event yang sudah dibatalkan tidak dapat diubah.",
                ));
            }

            let tier_row: Option<(i64, i64, i64)> = sqlx::query_as(
                "SELECT quota, sold_count, reserved_count FROM ticket_tiers WHERE id = ? AND event_id = ?",
            )
            .bind(tier_id)
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;
            let Some((previous_quota, sold_count, reserved_count)) = tier_row else {
                return Err(LifecycleError::NotFound(
                    "Tier tiket tidak ditemukan pada event ini.".into(),
                ));
            };

            let committed = sold_count + reserved_count;
            if input.quota < committed {
                return Err(LifecycleError::validation(
                    "quota",
                    format!(
                        "Kuota tidak boleh lebih kecil dari jumlah tiket terjual dan sedang dipesan ({committed})."
                    ),
                ));
            }

            sqlx::query(
                "UPDATE ticket_tiers \
                 SET name = ?, description = ?, price_idr = ?, quota = ?, max_per_order = ?, \
                     sales_start_at = ?, sales_end_at = ?, is_active = ?, sort_order = ?, updated_at = ? \
                 WHERE id = ? AND event_id = ?",
            )
            .bind(&input.name)
            .bind(&input.description)
            .bind(input.price_idr)
            .bind(input.quota)
            .bind(input.max_per_order)
            .bind(&sales_start_str)
            .bind(&sales_end_str)
            .bind(i64::from(input.is_active))
            .bind(input.sort_order)
            .bind(&now_str)
            .bind(tier_id)
            .bind(event_id)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if current_event_status == EventStatus::Published
                && previous_quota != input.quota
                && let Some(ctx) = audit_ctx.as_ref()
            {
                audit::record_in_tx(
                    conn,
                    ctx.actor_user_id,
                    "tier.quota_update",
                    "ticket_tier",
                    tier_id,
                    serde_json::json!({
                        "event_id": event_id,
                        "event_title": event_title,
                        "tier_name": input.name,
                        "previous_quota": previous_quota,
                        "new_quota": input.quota,
                    }),
                    ctx.ip.as_deref(),
                )
                .await?;
            }

            Ok(())
        })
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
