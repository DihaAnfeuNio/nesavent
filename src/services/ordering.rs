use laravel::db::sqlx;
use laravel::errors::Status;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::config::services::UnesaConfig;
use crate::domain::unesa::{
    AudienceType, EventStatus, OrderStatus, OrganizerStatus, is_unesa_eligible_with_verification, is_valid_nim,
};
use crate::events::OrderPaid;
use crate::models::{Order, OrderAttendee};
use crate::services::payment::{PaymentProvider, SimulatedQrisProvider};
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};
use crate::services::ticket_crypto::generate_ticket_code;

pub const MAX_ACTIVE_PENDING_ORDERS_PER_USER: i64 = 3;

#[derive(Debug, thiserror::Error, Status)]
pub enum OrderError {
    #[error("{message}")]
    #[status(422)]
    Validation { field: &'static str, message: String },

    #[error("Kuota tiket untuk tier ini tidak mencukupi atau sudah habis.")]
    #[status(422)]
    QuotaExhausted,

    #[error(
        "Event ini khusus civitas akademika UNESA. Gunakan email @mhs.unesa.ac.id / @unesa.ac.id atau lengkapi NIM dan Fakultas di profil."
    )]
    #[status(422)]
    UnesaEligibilityRequired,

    #[error("{0}")]
    #[status(403)]
    Forbidden(String),

    #[error("{0}")]
    #[status(404)]
    NotFound(String),

    #[error("Terjadi kesalahan pada server saat memproses pesanan.")]
    Internal(String),
}

impl From<laravel::Error> for OrderError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

impl OrderError {
    pub fn validation(field: &'static str, message: impl Into<String>) -> Self {
        Self::Validation {
            field,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReserveTicketsParams {
    pub user_id: i64,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub quantity: i64,
    pub attendees: Vec<OrderAttendee>,
    pub now: Timestamp,
}

fn generate_order_code() -> String {
    let suffix = laravel::str::random(8).to_ascii_uppercase();
    format!("ORD-{suffix}")
}

fn normalize_attendees(quantity: i64, attendees: Vec<OrderAttendee>) -> Result<Vec<OrderAttendee>, OrderError> {
    if quantity < 1 {
        return Err(OrderError::validation("quantity", "Jumlah tiket minimal 1."));
    }
    if attendees.len() != quantity as usize {
        return Err(OrderError::validation(
            "attendees",
            "Jumlah data peserta harus sesuai dengan jumlah tiket yang dipesan.",
        ));
    }

    let mut normalized = Vec::with_capacity(attendees.len());
    for attendee in attendees {
        let name = attendee.name.trim().to_string();
        if name.is_empty() {
            return Err(OrderError::validation(
                "attendees",
                "Nama lengkap setiap peserta wajib diisi.",
            ));
        }

        let nim = attendee
            .nim
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref nim_val) = nim
            && !is_valid_nim(nim_val)
        {
            return Err(OrderError::validation(
                "attendees",
                "Format NIM peserta tidak valid (harus 11–12 digit angka).",
            ));
        }

        normalized.push(OrderAttendee { name, nim });
    }

    Ok(normalized)
}

async fn release_expired_rows_in_tx(
    conn: &mut sqlx::SqliteConnection,
    now_str: &str,
    expired_rows: Vec<(i64, i64, i64)>,
) -> Result<u64, OrderError> {
    let mut released = 0u64;
    for (order_id, tier_id, qty) in expired_rows {
        let updated = sqlx::query(
            "UPDATE orders SET status = 'expired', updated_at = ? \
             WHERE id = ? AND status = 'pending' AND expires_at <= ?",
        )
        .bind(now_str)
        .bind(order_id)
        .bind(now_str)
        .execute(&mut *conn)
        .await
        .map_err(laravel::Error::from)?;

        if updated.rows_affected() == 1 {
            sqlx::query(
                "UPDATE ticket_tiers SET reserved_count = reserved_count - ?, updated_at = ? \
                 WHERE id = ? AND reserved_count >= ?",
            )
            .bind(qty)
            .bind(now_str)
            .bind(tier_id)
            .bind(qty)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;
            released += 1;
        }
    }

    Ok(released)
}

async fn release_expired_in_tx(
    conn: &mut sqlx::SqliteConnection,
    now_str: &str,
    filter_tier_id: Option<i64>,
) -> Result<u64, OrderError> {
    let expired_rows: Vec<(i64, i64, i64)> = if let Some(tier_id) = filter_tier_id {
        sqlx::query_as(
            "SELECT id, ticket_tier_id, quantity FROM orders \
             WHERE ticket_tier_id = ? AND status = 'pending' AND expires_at <= ?",
        )
        .bind(tier_id)
        .bind(now_str)
        .fetch_all(&mut *conn)
        .await
        .map_err(laravel::Error::from)?
    } else {
        sqlx::query_as(
            "SELECT id, ticket_tier_id, quantity FROM orders \
             WHERE status = 'pending' AND expires_at <= ?",
        )
        .bind(now_str)
        .fetch_all(&mut *conn)
        .await
        .map_err(laravel::Error::from)?
    };

    release_expired_rows_in_tx(conn, now_str, expired_rows).await
}

async fn release_user_expired_in_tx(
    conn: &mut sqlx::SqliteConnection,
    now_str: &str,
    user_id: i64,
) -> Result<u64, OrderError> {
    let expired_rows: Vec<(i64, i64, i64)> = sqlx::query_as(
        "SELECT id, ticket_tier_id, quantity FROM orders \
         WHERE user_id = ? AND status = 'pending' AND expires_at <= ?",
    )
    .bind(user_id)
    .bind(now_str)
    .fetch_all(&mut *conn)
    .await
    .map_err(laravel::Error::from)?;

    release_expired_rows_in_tx(conn, now_str, expired_rows).await
}

async fn insert_issued_tickets(
    conn: &mut sqlx::SqliteConnection,
    order_id: i64,
    event_id: i64,
    ticket_tier_id: i64,
    user_id: i64,
    attendees: &[OrderAttendee],
    now_str: &str,
) -> Result<(), OrderError> {
    for attendee in attendees {
        let mut inserted = false;
        for _ in 0..8 {
            let ticket_code = generate_ticket_code();
            let res = sqlx::query(
                "INSERT INTO tickets \
                 (order_id, event_id, ticket_tier_id, user_id, ticket_code, attendee_name, attendee_nim, status, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, 'valid', ?, ?)",
            )
            .bind(order_id)
            .bind(event_id)
            .bind(ticket_tier_id)
            .bind(user_id)
            .bind(&ticket_code)
            .bind(&attendee.name)
            .bind(&attendee.nim)
            .bind(now_str)
            .bind(now_str)
            .execute(&mut *conn)
            .await;

            match res {
                Ok(_) => {
                    inserted = true;
                    break;
                }
                Err(err) if err.to_string().contains("UNIQUE constraint failed") => continue,
                Err(err) => return Err(OrderError::from(laravel::Error::from(err))),
            }
        }
        if !inserted {
            return Err(OrderError::Internal("Gagal menghasilkan kode tiket unik.".to_string()));
        }
    }
    Ok(())
}

/// Idempotently marks expired `pending` orders as `expired` and restores `reserved_count`.
pub async fn release_all_expired_orders(now: Timestamp) -> Result<u64, OrderError> {
    let now_str = format_sqlite_timestamp(now);
    with_immediate_tx::<u64, OrderError, _>(move |conn| {
        Box::pin(async move { release_expired_in_tx(conn, &now_str, None).await })
    })
    .await
}

/// Scheduled entrypoint invoking `release_all_expired_orders` every minute.
pub async fn release_expired_orders_task() -> laravel::Result<()> {
    release_all_expired_orders(laravel::now().timestamp())
        .await
        .map_err(|err| laravel::Error::from(std::io::Error::other(err.to_string())))?;
    Ok(())
}

/// Atomically reserves paid tickets (15-min hold) or issues free tickets immediately (`price_idr == 0`).
pub async fn reserve_tickets(params: ReserveTicketsParams) -> Result<Order, OrderError> {
    let attendees = normalize_attendees(params.quantity, params.attendees)?;
    let attendees_json = serde_json::to_string(&attendees)
        .map_err(|err| OrderError::Internal(format!("Gagal memproses data peserta: {err}")))?;

    let now_str = format_sqlite_timestamp(params.now);
    let expires_str = format_sqlite_timestamp(params.now.plus(15.minutes()));
    let user_id = params.user_id;
    let event_id = params.event_id;
    let ticket_tier_id = params.ticket_tier_id;
    let quantity = params.quantity;

    let order_id = with_immediate_tx::<i64, OrderError, _>(move |conn| {
        Box::pin(async move {
            // Reclaim any expired pending holds on this tier or user before checking quota or user caps.
            release_expired_in_tx(conn, &now_str, Some(ticket_tier_id)).await?;
            release_user_expired_in_tx(conn, &now_str, user_id).await?;

            let require_verified = laravel::config().section::<UnesaConfig>().require_verified_email;
            type UserEligibilityRow = (String, Option<String>, Option<String>, Option<String>);
            let user_row: Option<UserEligibilityRow> =
                sqlx::query_as("SELECT email, email_verified_at, nim, faculty FROM users WHERE id = ?")
                    .bind(user_id)
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?;
            let Some((user_email, user_verified_at, user_nim, user_faculty)) = user_row else {
                return Err(OrderError::NotFound("Pengguna tidak ditemukan.".into()));
            };

            let event_row: Option<(String, String, String)> = sqlx::query_as(
                "SELECT e.status, e.audience_type, o.status \
                 FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
                 WHERE e.id = ?",
            )
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;
            let Some((event_status_raw, audience_raw, org_status_raw)) = event_row else {
                return Err(OrderError::NotFound("Event tidak ditemukan.".into()));
            };

            if event_status_raw != EventStatus::Published.as_str() {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Event ini tidak sedang membuka pendaftaran atau penjualan tiket.",
                ));
            }
            if org_status_raw != OrganizerStatus::Approved.as_str() {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Penyelenggara event sedang tidak aktif untuk menerima pesanan.",
                ));
            }
            if audience_raw == AudienceType::UnesaOnly.as_str()
                && !is_unesa_eligible_with_verification(
                    &user_email,
                    user_verified_at.is_some(),
                    user_nim.as_deref(),
                    user_faculty.as_deref(),
                    require_verified,
                )
            {
                return Err(OrderError::UnesaEligibilityRequired);
            }

            type TierLookupRow = (i64, i64, i64, i64, Option<String>, Option<String>);
            let tier_row: Option<TierLookupRow> = sqlx::query_as(
                "SELECT event_id, price_idr, max_per_order, is_active, sales_start_at, sales_end_at \
                 FROM ticket_tiers WHERE id = ?",
            )
            .bind(ticket_tier_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;
            let Some((tier_event_id, price_idr, max_per_order, is_active, sales_start_at, sales_end_at)) = tier_row
            else {
                return Err(OrderError::NotFound("Tier tiket tidak ditemukan.".into()));
            };

            if tier_event_id != event_id {
                return Err(OrderError::NotFound("Tier tiket tidak cocok dengan event.".into()));
            }
            if is_active != 1 {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Tier tiket ini sedang tidak aktif.",
                ));
            }
            if let Some(ref start_at) = sales_start_at
                && now_str < *start_at
            {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Penjualan untuk tier tiket ini belum dimulai.",
                ));
            }
            if let Some(ref end_at) = sales_end_at
                && now_str > *end_at
            {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Masa penjualan untuk tier tiket ini telah berakhir.",
                ));
            }

            let (existing_qty,): (i64,) = sqlx::query_as(
                "SELECT COALESCE(SUM(quantity), 0) FROM orders \
                 WHERE user_id = ? AND ticket_tier_id = ? AND status IN ('pending', 'paid')",
            )
            .bind(user_id)
            .bind(ticket_tier_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if existing_qty + quantity > max_per_order {
                return Err(OrderError::validation(
                    "quantity",
                    format!("Maksimal pembelian untuk tier ini adalah {max_per_order} tiket per akun."),
                ));
            }

            let order_code = generate_order_code();
            let is_free = price_idr == 0;

            if !is_free {
                let (active_pending_count,): (i64,) = sqlx::query_as(
                    "SELECT COUNT(*) FROM orders \
                     WHERE user_id = ? AND status = 'pending' AND expires_at > ?",
                )
                .bind(user_id)
                .bind(&now_str)
                .fetch_one(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

                if active_pending_count >= MAX_ACTIVE_PENDING_ORDERS_PER_USER {
                    return Err(OrderError::validation(
                        "order",
                        format!(
                            "Anda masih memiliki {MAX_ACTIVE_PENDING_ORDERS_PER_USER} pesanan menunggu pembayaran. Selesaikan atau batalkan salah satu pesanan sebelum membuat reservasi baru."
                        ),
                    ));
                }
            }

            let quota_res = if is_free {
                sqlx::query(
                    "UPDATE ticket_tiers SET sold_count = sold_count + ?, updated_at = ? \
                     WHERE id = ? AND event_id = ? AND is_active = 1 AND (sold_count + reserved_count + ?) <= quota",
                )
                .bind(quantity)
                .bind(&now_str)
                .bind(ticket_tier_id)
                .bind(event_id)
                .bind(quantity)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?
            } else {
                sqlx::query(
                    "UPDATE ticket_tiers SET reserved_count = reserved_count + ?, updated_at = ? \
                     WHERE id = ? AND event_id = ? AND is_active = 1 AND (sold_count + reserved_count + ?) <= quota",
                )
                .bind(quantity)
                .bind(&now_str)
                .bind(ticket_tier_id)
                .bind(event_id)
                .bind(quantity)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?
            };

            if quota_res.rows_affected() != 1 {
                return Err(OrderError::QuotaExhausted);
            }

            let total_idr = price_idr * quantity;
            let (status_str, payment_method_str, payment_ref, paid_at_val, exp_val): (
                &str,
                &str,
                Option<String>,
                Option<String>,
                String,
            ) = if is_free {
                ("paid", "free", None, Some(now_str.clone()), now_str.clone())
            } else {
                let ref_code = SimulatedQrisProvider.create_qris_reference(&order_code, total_idr);
                ("pending", "simulated_qris", Some(ref_code), None, expires_str)
            };

            let insert_res = sqlx::query(
                "INSERT INTO orders \
                 (order_code, user_id, event_id, ticket_tier_id, quantity, unit_price_idr, total_idr, \
                  status, payment_method, payment_reference, expires_at, paid_at, attendees_json, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&order_code)
            .bind(user_id)
            .bind(event_id)
            .bind(ticket_tier_id)
            .bind(quantity)
            .bind(price_idr)
            .bind(total_idr)
            .bind(status_str)
            .bind(payment_method_str)
            .bind(payment_ref)
            .bind(exp_val)
            .bind(paid_at_val)
            .bind(attendees_json)
            .bind(&now_str)
            .bind(&now_str)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            let inserted_order_id = insert_res.last_insert_rowid();

            if is_free {
                insert_issued_tickets(
                    conn,
                    inserted_order_id,
                    event_id,
                    ticket_tier_id,
                    user_id,
                    &attendees,
                    &now_str,
                )
                .await?;
            }

            Ok(inserted_order_id)
        })
    })
    .await?;

    let order = Order::find_or_fail(order_id).await.map_err(OrderError::from)?;
    if order.status == OrderStatus::Paid
        && let Err(err) = (OrderPaid { order_id: order.id }).dispatch().await
    {
        laravel::report(err);
    }

    Ok(order)
}

/// Completes a pending simulated QRIS order, moving reserved quota -> sold and issuing tickets.
pub async fn confirm_simulated_payment(order_id: i64, actor_user_id: i64, now: Timestamp) -> Result<Order, OrderError> {
    // Persist any newly expired orders first before validating payment eligibility.
    release_all_expired_orders(now).await?;

    let now_str = format_sqlite_timestamp(now);
    with_immediate_tx::<(), OrderError, _>(move |conn| {
        Box::pin(async move {
            let row: Option<(i64, i64, i64, i64, String, String, String)> = sqlx::query_as(
                "SELECT user_id, event_id, ticket_tier_id, quantity, status, expires_at, attendees_json \
                 FROM orders WHERE id = ?",
            )
            .bind(order_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            let Some((owner_id, event_id, tier_id, quantity, status_raw, expires_at, attendees_json)) = row else {
                return Err(OrderError::NotFound("Pesanan tidak ditemukan.".into()));
            };

            if owner_id != actor_user_id {
                return Err(OrderError::Forbidden(
                    "Anda tidak memiliki akses ke pesanan ini.".into(),
                ));
            }
            if status_raw != "pending" || expires_at <= now_str {
                return Err(OrderError::validation(
                    "order",
                    "Pesanan sudah kedaluwarsa, dibatalkan, atau telah lunas.",
                ));
            }

            let ev_row: Option<(String, String)> = sqlx::query_as(
                "SELECT e.status, o.status \
                 FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
                 WHERE e.id = ?",
            )
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;
            let Some((event_status_raw, org_status_raw)) = ev_row else {
                return Err(OrderError::NotFound("Event pesanan tidak ditemukan.".into()));
            };

            if !matches!(event_status_raw.as_str(), "published" | "closed")
                || org_status_raw != OrganizerStatus::Approved.as_str()
            {
                return Err(OrderError::validation(
                    "order",
                    "Pembayaran tidak dapat diselesaikan karena event dibatalkan atau penyelenggara ditangguhkan.",
                ));
            }

            let paid_update = sqlx::query(
                "UPDATE orders SET status = 'paid', paid_at = ?, updated_at = ? \
                 WHERE id = ? AND status = 'pending' AND expires_at > ?",
            )
            .bind(&now_str)
            .bind(&now_str)
            .bind(order_id)
            .bind(&now_str)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if paid_update.rows_affected() != 1 {
                return Err(OrderError::validation(
                    "order",
                    "Pesanan tidak dapat dibayar karena status berubah atau masa tunggu habis.",
                ));
            }

            let tier_move = sqlx::query(
                "UPDATE ticket_tiers \
                 SET reserved_count = reserved_count - ?, sold_count = sold_count + ?, updated_at = ? \
                 WHERE id = ? AND reserved_count >= ?",
            )
            .bind(quantity)
            .bind(quantity)
            .bind(&now_str)
            .bind(tier_id)
            .bind(quantity)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if tier_move.rows_affected() != 1 {
                return Err(OrderError::Internal(
                    "Gagal memindahkan kuota reservasi menjadi terjual.".into(),
                ));
            }

            let attendees: Vec<OrderAttendee> = serde_json::from_str(&attendees_json)
                .map_err(|err| OrderError::Internal(format!("Data peserta rusak: {err}")))?;
            insert_issued_tickets(conn, order_id, event_id, tier_id, owner_id, &attendees, &now_str).await?;

            Ok(())
        })
    })
    .await?;

    let order = Order::find_or_fail(order_id).await.map_err(OrderError::from)?;
    if let Err(err) = (OrderPaid { order_id: order.id }).dispatch().await {
        laravel::report(err);
    }

    Ok(order)
}

/// Cancels a buyer's `pending` order and returns its reserved quota to the ticket tier.
pub async fn cancel_pending_order(order_id: i64, actor_user_id: i64, now: Timestamp) -> Result<Order, OrderError> {
    let now_str = format_sqlite_timestamp(now);
    with_immediate_tx::<(), OrderError, _>(move |conn| {
        Box::pin(async move {
            let row: Option<(i64, i64, i64, String)> =
                sqlx::query_as("SELECT user_id, ticket_tier_id, quantity, status FROM orders WHERE id = ?")
                    .bind(order_id)
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(laravel::Error::from)?;

            let Some((owner_id, tier_id, quantity, status_raw)) = row else {
                return Err(OrderError::NotFound("Pesanan tidak ditemukan.".into()));
            };
            if owner_id != actor_user_id {
                return Err(OrderError::Forbidden(
                    "Anda tidak memiliki akses ke pesanan ini.".into(),
                ));
            }
            if status_raw != "pending" {
                return Err(OrderError::validation(
                    "order",
                    "Pesanan hanya dapat dibatalkan saat masih menunggu pembayaran.",
                ));
            }

            let updated = sqlx::query(
                "UPDATE orders SET status = 'cancelled', updated_at = ? \
                 WHERE id = ? AND user_id = ? AND status = 'pending'",
            )
            .bind(&now_str)
            .bind(order_id)
            .bind(actor_user_id)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if updated.rows_affected() == 1 {
                sqlx::query(
                    "UPDATE ticket_tiers SET reserved_count = reserved_count - ?, updated_at = ? \
                     WHERE id = ? AND reserved_count >= ?",
                )
                .bind(quantity)
                .bind(&now_str)
                .bind(tier_id)
                .bind(quantity)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;
            }

            Ok(())
        })
    })
    .await?;

    Order::find_or_fail(order_id).await.map_err(OrderError::from)
}
