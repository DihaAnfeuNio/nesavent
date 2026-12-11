use std::collections::BTreeSet;

use laravel::db::{self, col};
use laravel::errors::Status;
use laravel::mail;
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::workflow;

use crate::config::services::UnesaConfig;
use crate::domain::unesa::{
    AudienceType, EventStatus, OrderApprovalStatus, OrderStatus, OrganizerStatus, PromoDiscountType,
    is_unesa_eligible_with_verification, is_valid_nim,
};
use crate::events::{OrderPaid, TierQuotaUpdated};
use crate::jobs::NotifyWaitlistJob;
use crate::models::{CustomRegistrationField, Order, OrderAttendee, TicketTier, User};
use crate::services::db_tx::with_write_tx;
use crate::services::mail_template::build_branded_message;
use crate::services::payment::{PaymentProvider, active_provider};
use crate::services::ticket_crypto::generate_ticket_code;
use crate::workflows::{OrderHoldResolution, OrderHoldWorkflow, hold_token};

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
        "Event ini khusus civitas akademika UNESA. Gunakan email @mhs.unesa.ac.id / @unesa.ac.id terverifikasi atau lengkapi NIM dan Fakultas di Profil UNESA."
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
    pub promo_code: Option<String>,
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
                "Format NIM peserta tidak valid (harus 11-12 digit angka).",
            ));
        }

        normalized.push(OrderAttendee {
            name,
            nim,
            custom_answers: attendee.custom_answers.clone(),
        });
    }

    Ok(normalized)
}

pub(crate) async fn dispatch_waitlist_notifications(released_tiers: Vec<(i64, i64)>) {
    let unique: BTreeSet<(i64, i64)> = released_tiers.into_iter().collect();
    for (event_id, ticket_tier_id) in unique {
        if let Err(err) = (NotifyWaitlistJob {
            event_id,
            ticket_tier_id,
        })
        .dispatch()
        .await
        {
            laravel::report(err);
        }
    }
}

pub(crate) async fn dispatch_tier_quota_updates(tiers: impl IntoIterator<Item = (i64, i64)>) {
    let unique: BTreeSet<(i64, i64)> = tiers.into_iter().collect();
    for (event_id, tier_id) in unique {
        match TicketTier::find(tier_id).await {
            Ok(Some(tier)) => {
                if let Err(err) = (TierQuotaUpdated {
                    event_id,
                    tier_id,
                    available_quota: tier.available_quota(),
                })
                .dispatch()
                .await
                {
                    laravel::report(err);
                }
            }
            Ok(None) => {}
            Err(err) => laravel::report(err),
        }
    }
}

#[derive(db::FromRow)]
struct ExpiredOrderRow {
    id: i64,
    event_id: i64,
    ticket_tier_id: i64,
    quantity: i64,
    promo_code_id: Option<i64>,
}

async fn release_expired_rows_in_tx(
    now: Timestamp,
    expired_rows: Vec<ExpiredOrderRow>,
) -> Result<Vec<(i64, i64)>, OrderError> {
    let mut released_tiers = Vec::new();
    for row in expired_rows {
        let order_id = row.id;
        let event_id = row.event_id;
        let tier_id = row.ticket_tier_id;
        let qty = row.quantity;
        let updated = db::query!(
            "UPDATE orders SET status = 'expired', updated_at = {now} \
             WHERE id = {order_id} AND status = 'pending' AND expires_at <= {now}"
        )
        .update()
        .await?;

        if updated == 1 {
            db::query!(
                "UPDATE ticket_tiers SET reserved_count = reserved_count - {qty}, updated_at = {now} \
                 WHERE id = {tier_id} AND reserved_count >= {qty}"
            )
            .update()
            .await?;

            if let Some(pid) = row.promo_code_id {
                db::query!(
                    "UPDATE promo_codes SET used_count = used_count - 1, updated_at = {now} \
                     WHERE id = {pid} AND used_count > 0"
                )
                .update()
                .await?;
            }

            released_tiers.push((event_id, tier_id));
        }
    }

    Ok(released_tiers)
}

async fn release_expired_in_tx(now: Timestamp, filter_tier_id: Option<i64>) -> Result<Vec<(i64, i64)>, OrderError> {
    let expired_rows: Vec<ExpiredOrderRow> = db::table("orders")
        .select(["id", "event_id", "ticket_tier_id", "quantity", "promo_code_id"])
        .filter(col("status").eq("pending") & col("approval_status").eq("approved") & col("expires_at").le(now))
        .when_some(filter_tier_id, |q, tier_id| q.filter(col("ticket_tier_id").eq(tier_id)))
        .lock_for_update()
        .get()
        .await?;

    release_expired_rows_in_tx(now, expired_rows).await
}

async fn release_user_expired_in_tx(now: Timestamp, user_id: i64) -> Result<Vec<(i64, i64)>, OrderError> {
    let expired_rows: Vec<ExpiredOrderRow> = db::table("orders")
        .select(["id", "event_id", "ticket_tier_id", "quantity", "promo_code_id"])
        .filter(
            col("user_id").eq(user_id)
                & col("status").eq("pending")
                & col("approval_status").eq("approved")
                & col("expires_at").le(now),
        )
        .lock_for_update()
        .get()
        .await?;

    release_expired_rows_in_tx(now, expired_rows).await
}

fn normalize_and_validate_custom_answers(
    fields: &[CustomRegistrationField],
    attendees: &mut [OrderAttendee],
) -> Result<(), OrderError> {
    if fields.is_empty() {
        for attendee in attendees.iter_mut() {
            attendee.custom_answers.clear();
        }
        return Ok(());
    }

    for (idx, attendee) in attendees.iter_mut().enumerate() {
        let mut normalized = std::collections::BTreeMap::new();
        for field in fields {
            let raw = attendee.custom_answers.get(&field.key).map(|v| v.trim()).unwrap_or("");

            match field.field_type.as_str() {
                "checkbox" => {
                    let accepted = matches!(raw.to_ascii_lowercase().as_str(), "ya" | "true" | "1" | "yes" | "on");
                    if field.required && !accepted {
                        return Err(OrderError::validation(
                            "attendees",
                            format!("Peserta #{} wajib menyetujui \"{}\".", idx + 1, field.label),
                        ));
                    }
                    normalized.insert(field.key.clone(), if accepted { "Ya" } else { "Tidak" }.to_string());
                }
                "select" => {
                    if raw.is_empty() {
                        if field.required {
                            return Err(OrderError::validation(
                                "attendees",
                                format!("Peserta #{} wajib memilih \"{}\".", idx + 1, field.label),
                            ));
                        }
                        continue;
                    }
                    if !field.options.iter().any(|opt| opt == raw) {
                        return Err(OrderError::validation(
                            "attendees",
                            format!("Pilihan \"{}\" untuk peserta #{} tidak valid.", field.label, idx + 1),
                        ));
                    }
                    normalized.insert(field.key.clone(), raw.to_string());
                }
                _ => {
                    if raw.is_empty() {
                        if field.required {
                            return Err(OrderError::validation(
                                "attendees",
                                format!("Peserta #{} wajib mengisi \"{}\".", idx + 1, field.label),
                            ));
                        }
                        continue;
                    }
                    if raw.chars().count() > 300 {
                        return Err(OrderError::validation(
                            "attendees",
                            format!("Jawaban \"{}\" maksimal 300 karakter.", field.label),
                        ));
                    }
                    normalized.insert(field.key.clone(), raw.to_string());
                }
            }
        }
        attendee.custom_answers = normalized;
    }

    Ok(())
}

async fn insert_issued_tickets(
    order_id: i64,
    event_id: i64,
    ticket_tier_id: i64,
    user_id: i64,
    attendees: &[OrderAttendee],
    now: Timestamp,
) -> Result<(), OrderError> {
    for attendee in attendees {
        let attendee_name = &attendee.name;
        let attendee_nim = &attendee.nim;
        let custom_answers_json: Option<String> = if attendee.custom_answers.is_empty() {
            None
        } else {
            Some(
                serde_json::to_string(&attendee.custom_answers)
                    .map_err(|err| OrderError::Internal(format!("Gagal menyimpan jawaban peserta: {err}")))?,
            )
        };
        let mut inserted = false;
        for _ in 0..8 {
            let ticket_code = generate_ticket_code();
            let custom_answers_json = custom_answers_json.clone();
            let res = db::transaction(async |_| {
                db::query!(
                    "INSERT INTO tickets \
                     (order_id, event_id, ticket_tier_id, user_id, ticket_code, attendee_name, attendee_nim, custom_answers_json, status, created_at, updated_at) \
                     VALUES ({order_id}, {event_id}, {ticket_tier_id}, {user_id}, {ticket_code}, {attendee_name}, {attendee_nim}, {custom_answers_json}, 'valid', {now}, {now})"
                )
                .insert()
                .await
            })
            .await;

            match res {
                Ok(_) => {
                    inserted = true;
                    break;
                }
                Err(err) if db::is_unique_violation(&err) => continue,
                Err(err) => return Err(OrderError::from(err)),
            }
        }
        if !inserted {
            return Err(OrderError::Internal("Gagal menghasilkan kode tiket unik.".to_string()));
        }
    }
    Ok(())
}

/// Idempotently marks a single expired `pending` order as `expired`, restores `reserved_count`
/// and promo `used_count`, and dispatches waitlist notifications post-commit.
pub async fn release_single_expired_order(order_id: i64, now: Timestamp) -> Result<u64, OrderError> {
    let released_tiers = with_write_tx::<Vec<(i64, i64)>, OrderError, _, _>(|| async {
        let expired_rows: Vec<ExpiredOrderRow> = db::table("orders")
            .select(["id", "event_id", "ticket_tier_id", "quantity", "promo_code_id"])
            .filter(
                col("id").eq(order_id)
                    & col("status").eq("pending")
                    & col("approval_status").eq("approved")
                    & col("expires_at").le(now),
            )
            .lock_for_update()
            .get()
            .await?;

        release_expired_rows_in_tx(now, expired_rows).await
    })
    .await?;

    let released_count = released_tiers.len() as u64;
    if released_count > 0 {
        dispatch_waitlist_notifications(released_tiers.clone()).await;
        dispatch_tier_quota_updates(released_tiers).await;
    }

    Ok(released_count)
}

/// Idempotently marks expired `pending` orders as `expired`, restores `reserved_count`
/// and promo `used_count`, and dispatches waitlist notifications post-commit.
pub async fn release_all_expired_orders(now: Timestamp) -> Result<u64, OrderError> {
    let released_tiers =
        with_write_tx::<Vec<(i64, i64)>, OrderError, _, _>(|| async { release_expired_in_tx(now, None).await }).await?;

    let released_count = released_tiers.len() as u64;
    if released_count > 0 {
        dispatch_waitlist_notifications(released_tiers.clone()).await;
        dispatch_tier_quota_updates(released_tiers).await;
    }

    Ok(released_count)
}

/// Scheduled entrypoint invoking `release_all_expired_orders` every minute.
pub async fn release_expired_orders_task() -> laravel::Result<()> {
    release_all_expired_orders(laravel::now().timestamp())
        .await
        .map_err(|err| laravel::Error::from(std::io::Error::other(err.to_string())))?;
    Ok(())
}

/// Atomically reserves paid tickets (15-min hold) or issues free/100%-discounted tickets immediately.
pub async fn reserve_tickets(params: ReserveTicketsParams) -> Result<Order, OrderError> {
    let attendees = normalize_attendees(params.quantity, params.attendees)?;

    let promo_code_normalized = params
        .promo_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);

    let now = params.now;
    let expires_at = params.now.plus(15.minutes());
    let user_id = params.user_id;
    let event_id = params.event_id;
    let ticket_tier_id = params.ticket_tier_id;
    let quantity = params.quantity;

    let (order_id, released_tiers) = with_write_tx::<(i64, Vec<(i64, i64)>), OrderError, _, _>(|| {
        let promo_code_normalized = promo_code_normalized.clone();
        let attendees = attendees.clone();
        async move {
            let mut attendees = attendees;
            // Reclaim any expired pending holds on this tier or user before checking quota or user caps.
            let mut released_tiers = release_expired_in_tx(now, Some(ticket_tier_id)).await?;
            released_tiers.extend(release_user_expired_in_tx(now, user_id).await?);

            let require_verified = laravel::config().section::<UnesaConfig>().require_verified_email;
            #[derive(db::FromRow)]
            struct UserEligibilityRow {
                email: String,
                email_verified_at: Option<Timestamp>,
                nim: Option<String>,
                faculty: Option<String>,
            }
            let user_row: Option<UserEligibilityRow> = db::query!(
                "SELECT email, email_verified_at, nim, faculty FROM users WHERE id = {user_id}"
            )
            .select_one_as()
            .await?;
            let Some(user) = user_row else {
                return Err(OrderError::NotFound("Pengguna tidak ditemukan.".into()));
            };

            #[derive(db::FromRow)]
            struct EventOrgRow {
                event_status: String,
                audience_type: String,
                org_status: String,
                custom_fields_json: Option<String>,
                requires_approval: bool,
            }
            let event_row: Option<EventOrgRow> = db::query!(
                "SELECT e.status AS event_status, e.audience_type, o.status AS org_status, e.custom_fields_json, e.requires_approval \
                 FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
                 WHERE e.id = {event_id}"
            )
            .select_one_as()
            .await?;
            let Some(event) = event_row else {
                return Err(OrderError::NotFound("Event tidak ditemukan.".into()));
            };

            let custom_fields: Vec<CustomRegistrationField> = event
                .custom_fields_json
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default();
            normalize_and_validate_custom_answers(&custom_fields, &mut attendees)?;
            let attendees_json = serde_json::to_string(&attendees)
                .map_err(|err| OrderError::Internal(format!("Gagal memproses data peserta: {err}")))?;

            if event.event_status != EventStatus::Published.as_str() {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Event ini tidak sedang membuka pendaftaran atau penjualan tiket.",
                ));
            }
            if event.org_status != OrganizerStatus::Approved.as_str() {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Penyelenggara event sedang tidak aktif untuk menerima pesanan.",
                ));
            }
            if event.audience_type == AudienceType::UnesaOnly.as_str()
                && !is_unesa_eligible_with_verification(
                    &user.email,
                    user.email_verified_at.is_some(),
                    user.nim.as_deref(),
                    user.faculty.as_deref(),
                    require_verified,
                )
            {
                return Err(OrderError::UnesaEligibilityRequired);
            }

            #[derive(db::FromRow)]
            struct TierLookupRow {
                event_id: i64,
                price_idr: i64,
                max_per_order: i64,
                is_active: bool,
                sales_start_at: Option<Timestamp>,
                sales_end_at: Option<Timestamp>,
            }
            let tier_row: Option<TierLookupRow> = db::table("ticket_tiers")
                .select([
                    "event_id",
                    "price_idr",
                    "max_per_order",
                    "is_active",
                    "sales_start_at",
                    "sales_end_at",
                ])
                .filter(col("id").eq(ticket_tier_id))
                .lock_for_update()
                .first()
                .await?;
            let Some(tier) = tier_row else {
                return Err(OrderError::NotFound("Tier tiket tidak ditemukan.".into()));
            };

            if tier.event_id != event_id {
                return Err(OrderError::NotFound("Tier tiket tidak cocok dengan event.".into()));
            }
            if !tier.is_active {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Tier tiket ini sedang tidak aktif.",
                ));
            }
            if let Some(start_at) = tier.sales_start_at
                && now < start_at
            {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Penjualan untuk tier tiket ini belum dimulai.",
                ));
            }
            if let Some(end_at) = tier.sales_end_at
                && now > end_at
            {
                return Err(OrderError::validation(
                    "ticket_tier_id",
                    "Masa penjualan untuk tier tiket ini telah berakhir.",
                ));
            }

            let existing_qty: i64 = db::table("orders")
                .filter(
                    col("user_id").eq(user_id)
                        & col("ticket_tier_id").eq(ticket_tier_id)
                        & col("status").is_in(["pending", "paid"]),
                )
                .sum("quantity")
                .await?
                .unwrap_or(0);

            if existing_qty + quantity > tier.max_per_order {
                return Err(OrderError::validation(
                    "quantity",
                    format!(
                        "Maksimal pembelian untuk tier ini adalah {} tiket per akun.",
                        tier.max_per_order
                    ),
                ));
            }

            let subtotal_idr = tier.price_idr.saturating_mul(quantity);
            let active_true = true;
            let (promo_code_id, discount_idr): (Option<i64>, i64) = if let Some(ref code) = promo_code_normalized {
                if tier.price_idr == 0 {
                    return Err(OrderError::validation(
                        "promo_code",
                        "Kode promo hanya berlaku untuk tier tiket berbayar.",
                    ));
                }

                #[derive(db::FromRow)]
                struct PromoLookupRow {
                    id: i64,
                    discount_type: String,
                    discount_value: i64,
                    max_uses: i64,
                    used_count: i64,
                    expires_at: Option<Timestamp>,
                    is_active: bool,
                }
                let promo_row: Option<PromoLookupRow> = db::table("promo_codes")
                    .select([
                        "id",
                        "discount_type",
                        "discount_value",
                        "max_uses",
                        "used_count",
                        "expires_at",
                        "is_active",
                    ])
                    .filter(col("event_id").eq(event_id) & col("code").eq(code))
                    .lock_for_update()
                    .first()
                    .await?;

                let Some(promo) = promo_row else {
                    return Err(OrderError::validation(
                        "promo_code",
                        "Kode promo tidak ditemukan untuk event ini.",
                    ));
                };

                if !promo.is_active || promo.used_count >= promo.max_uses {
                    return Err(OrderError::validation(
                        "promo_code",
                        "Kuota kode promo sudah habis atau tidak lagi berlaku.",
                    ));
                }
                if promo.expires_at.is_some_and(|exp| exp <= now) {
                    return Err(OrderError::validation(
                        "promo_code",
                        "Kode promo sudah melewati batas waktu berlaku.",
                    ));
                }

                let discount_type: PromoDiscountType = promo
                    .discount_type
                    .parse()
                    .map_err(|_| OrderError::Internal("Tipe diskon promo tidak valid.".into()))?;
                let computed_discount = match discount_type {
                    PromoDiscountType::FixedIdr => promo.discount_value.max(0).min(subtotal_idr),
                    PromoDiscountType::Percent => {
                        let pct = promo.discount_value.clamp(0, 100) as i128;
                        (((subtotal_idr as i128 * pct) / 100) as i64).clamp(0, subtotal_idr)
                    }
                };

                let pid = promo.id;
                let promo_updated = db::query!(
                    "UPDATE promo_codes SET used_count = used_count + 1, updated_at = {now} \
                     WHERE id = {pid} AND event_id = {event_id} AND is_active = {active_true} \
                       AND used_count < max_uses AND (expires_at IS NULL OR expires_at > {now})"
                )
                .update()
                .await?;

                if promo_updated != 1 {
                    return Err(OrderError::validation(
                        "promo_code",
                        "Kuota kode promo sudah habis atau tidak lagi berlaku.",
                    ));
                }

                (Some(pid), computed_discount)
            } else {
                (None, 0)
            };

            let total_idr = (subtotal_idr - discount_idr).max(0);
            let is_free_order = total_idr == 0;
            let settles_immediately = is_free_order && !event.requires_approval;
            let order_code = generate_order_code();

            if !settles_immediately {
                let active_pending_count = db::table("orders")
                    .filter(
                        col("user_id").eq(user_id)
                            & col("status").eq("pending")
                            & (col("approval_status").eq("pending_approval") | col("expires_at").gt(now)),
                    )
                    .count()
                    .await? as i64;

                if active_pending_count >= MAX_ACTIVE_PENDING_ORDERS_PER_USER {
                    return Err(OrderError::validation(
                        "order",
                        format!(
                            "Anda masih memiliki {MAX_ACTIVE_PENDING_ORDERS_PER_USER} pesanan atau pengajuan pendaftaran yang sedang menunggu proses. Selesaikan atau batalkan salah satunya terlebih dahulu."
                        ),
                    ));
                }
            }

            let quota_updated = if settles_immediately {
                db::query!(
                    "UPDATE ticket_tiers SET sold_count = sold_count + {quantity}, updated_at = {now} \
                     WHERE id = {ticket_tier_id} AND event_id = {event_id} AND is_active = {active_true} \
                       AND (sold_count + reserved_count + {quantity}) <= quota"
                )
                .update()
                .await?
            } else {
                db::query!(
                    "UPDATE ticket_tiers SET reserved_count = reserved_count + {quantity}, updated_at = {now} \
                     WHERE id = {ticket_tier_id} AND event_id = {event_id} AND is_active = {active_true} \
                       AND (sold_count + reserved_count + {quantity}) <= quota"
                )
                .update()
                .await?
            };

            if quota_updated != 1 {
                return Err(OrderError::QuotaExhausted);
            }

            let (status_str, approval_status_str, payment_method_str, payment_ref, paid_at_val, exp_val): (
                &str,
                &str,
                &str,
                Option<String>,
                Option<Timestamp>,
                Timestamp,
            ) = if settles_immediately {
                ("paid", "approved", "free", None, Some(now), now)
            } else if event.requires_approval {
                if is_free_order {
                    ("pending", "pending_approval", "free", None, None, expires_at)
                } else {
                    let provider = active_provider();
                    let ref_code = provider.create_qris_reference(&order_code, total_idr);
                    (
                        "pending",
                        "pending_approval",
                        provider.payment_method().as_str(),
                        Some(ref_code),
                        None,
                        expires_at,
                    )
                }
            } else {
                let provider = active_provider();
                let ref_code = provider.create_qris_reference(&order_code, total_idr);
                (
                    "pending",
                    "approved",
                    provider.payment_method().as_str(),
                    Some(ref_code),
                    None,
                    expires_at,
                )
            };

            let unit_price_idr = tier.price_idr;
            let inserted_order_id = db::query!(
                "INSERT INTO orders \
                 (order_code, user_id, event_id, ticket_tier_id, quantity, unit_price_idr, promo_code_id, discount_idr, total_idr, \
                  status, approval_status, payment_method, payment_reference, expires_at, paid_at, attendees_json, created_at, updated_at) \
                 VALUES ({order_code}, {user_id}, {event_id}, {ticket_tier_id}, {quantity}, {unit_price_idr}, {promo_code_id}, {discount_idr}, {total_idr}, \
                         {status_str}, {approval_status_str}, {payment_method_str}, {payment_ref}, {exp_val}, {paid_at_val}, {attendees_json}, {now}, {now}) \
                 RETURNING id"
            )
            .insert_returning_id()
            .await?
            .ok_or_else(|| OrderError::Internal("Gagal mendapatkan ID pesanan baru.".into()))?;

            if settles_immediately {
                insert_issued_tickets(
                    inserted_order_id,
                    event_id,
                    ticket_tier_id,
                    user_id,
                    &attendees,
                    now,
                )
                .await?;
            }

            Ok((inserted_order_id, released_tiers))
        }
    })
    .await?;

    let mut quota_changed_tiers = released_tiers.clone();
    quota_changed_tiers.push((event_id, ticket_tier_id));
    if !released_tiers.is_empty() {
        dispatch_waitlist_notifications(released_tiers).await;
    }
    dispatch_tier_quota_updates(quota_changed_tiers).await;

    let order = Order::find_or_fail(order_id).await.map_err(OrderError::from)?;
    if order.status == OrderStatus::Paid {
        if let Err(err) = (OrderPaid { order_id: order.id }).dispatch().await {
            laravel::report(err);
        }
    } else if order.status == OrderStatus::Pending
        && order.approval_status == OrderApprovalStatus::Approved
        && let Err(err) = (OrderHoldWorkflow {
            order_id: order.id,
            expires_at: order.expires_at.as_second(),
        })
        .start()
        .unique(format!("orders.hold.{}", order.id))
        .claim(hold_token(order.id))
        .await
    {
        laravel::report(err);
    }

    Ok(order)
}

/// Completes a pending simulated QRIS order, moving reserved quota -> sold and issuing tickets.
pub async fn confirm_simulated_payment(order_id: i64, actor_user_id: i64, now: Timestamp) -> Result<Order, OrderError> {
    // Persist any newly expired orders first before validating payment eligibility.
    release_all_expired_orders(now).await?;

    with_write_tx::<(), OrderError, _, _>(|| async {
        #[derive(db::FromRow)]
        struct OrderLockRow {
            user_id: i64,
            event_id: i64,
            ticket_tier_id: i64,
            quantity: i64,
            status: String,
            approval_status: String,
            expires_at: Timestamp,
            attendees_json: String,
        }

        let row: Option<OrderLockRow> = db::table("orders")
            .select([
                "user_id",
                "event_id",
                "ticket_tier_id",
                "quantity",
                "status",
                "approval_status",
                "expires_at",
                "attendees_json",
            ])
            .filter(col("id").eq(order_id))
            .lock_for_update()
            .first()
            .await?;

        let Some(order) = row else {
            return Err(OrderError::NotFound("Pesanan tidak ditemukan.".into()));
        };

        if order.user_id != actor_user_id {
            return Err(OrderError::Forbidden(
                "Anda tidak memiliki akses ke pesanan ini.".into(),
            ));
        }
        if order.approval_status != OrderApprovalStatus::Approved.as_str() {
            return Err(OrderError::validation(
                "order",
                "Pesanan masih menunggu persetujuan panitia atau telah ditolak.",
            ));
        }
        if order.status != "pending" || order.expires_at <= now {
            return Err(OrderError::validation(
                "order",
                "Pesanan sudah kedaluwarsa, dibatalkan, atau telah lunas.",
            ));
        }

        #[derive(db::FromRow)]
        struct EvOrgStatus {
            event_status: String,
            org_status: String,
        }
        let event_id = order.event_id;
        let ev_row: Option<EvOrgStatus> = db::query!(
            "SELECT e.status AS event_status, o.status AS org_status \
             FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
             WHERE e.id = {event_id}"
        )
        .select_one_as()
        .await?;
        let Some(ev) = ev_row else {
            return Err(OrderError::NotFound("Event pesanan tidak ditemukan.".into()));
        };

        if !matches!(ev.event_status.as_str(), "published" | "closed")
            || ev.org_status != OrganizerStatus::Approved.as_str()
        {
            return Err(OrderError::validation(
                "order",
                "Pembayaran tidak dapat diselesaikan karena event dibatalkan atau penyelenggara ditangguhkan.",
            ));
        }

        let paid_updated = db::query!(
            "UPDATE orders SET status = 'paid', paid_at = {now}, updated_at = {now} \
             WHERE id = {order_id} AND status = 'pending' AND expires_at > {now}"
        )
        .update()
        .await?;

        if paid_updated != 1 {
            return Err(OrderError::validation(
                "order",
                "Pesanan tidak dapat dibayar karena status berubah atau masa tunggu habis.",
            ));
        }

        let tier_id = order.ticket_tier_id;
        let quantity = order.quantity;
        let tier_moved = db::query!(
            "UPDATE ticket_tiers \
             SET reserved_count = reserved_count - {quantity}, sold_count = sold_count + {quantity}, updated_at = {now} \
             WHERE id = {tier_id} AND reserved_count >= {quantity}"
        )
        .update()
        .await?;

        if tier_moved != 1 {
            return Err(OrderError::Internal(
                "Gagal memindahkan kuota reservasi menjadi terjual.".into(),
            ));
        }

        let attendees: Vec<OrderAttendee> = serde_json::from_str(&order.attendees_json)
            .map_err(|err| OrderError::Internal(format!("Data peserta rusak: {err}")))?;
        insert_issued_tickets(order_id, order.event_id, tier_id, order.user_id, &attendees, now).await?;

        Ok(())
    })
    .await?;

    let order = Order::find_or_fail(order_id).await.map_err(OrderError::from)?;
    if let Err(err) = (OrderPaid { order_id: order.id }).dispatch().await {
        laravel::report(err);
    }
    let _ = workflow::resume(hold_token(order.id), OrderHoldResolution::Paid).await;

    Ok(order)
}

/// Cancels a buyer's `pending` order, returns its reserved quota and promo usage,
/// and dispatches a waitlist notification post-commit.
pub async fn cancel_pending_order(order_id: i64, actor_user_id: i64, now: Timestamp) -> Result<Order, OrderError> {
    let released_tier = with_write_tx::<Option<(i64, i64)>, OrderError, _, _>(|| async {
        #[derive(db::FromRow)]
        struct CancelOrderRow {
            user_id: i64,
            event_id: i64,
            ticket_tier_id: i64,
            quantity: i64,
            status: String,
            promo_code_id: Option<i64>,
        }

        let row: Option<CancelOrderRow> = db::table("orders")
            .select([
                "user_id",
                "event_id",
                "ticket_tier_id",
                "quantity",
                "status",
                "promo_code_id",
            ])
            .filter(col("id").eq(order_id))
            .lock_for_update()
            .first()
            .await?;

        let Some(order) = row else {
            return Err(OrderError::NotFound("Pesanan tidak ditemukan.".into()));
        };
        if order.user_id != actor_user_id {
            return Err(OrderError::Forbidden(
                "Anda tidak memiliki akses ke pesanan ini.".into(),
            ));
        }
        if order.status != "pending" {
            return Err(OrderError::validation(
                "order",
                "Pesanan hanya dapat dibatalkan saat masih menunggu pembayaran.",
            ));
        }

        let updated = db::query!(
            "UPDATE orders SET status = 'cancelled', updated_at = {now} \
             WHERE id = {order_id} AND user_id = {actor_user_id} AND status = 'pending'"
        )
        .update()
        .await?;

        if updated == 1 {
            let tier_id = order.ticket_tier_id;
            let quantity = order.quantity;
            db::query!(
                "UPDATE ticket_tiers SET reserved_count = reserved_count - {quantity}, updated_at = {now} \
                 WHERE id = {tier_id} AND reserved_count >= {quantity}"
            )
            .update()
            .await?;

            if let Some(pid) = order.promo_code_id {
                db::query!(
                    "UPDATE promo_codes SET used_count = used_count - 1, updated_at = {now} \
                     WHERE id = {pid} AND used_count > 0"
                )
                .update()
                .await?;
            }

            Ok(Some((order.event_id, tier_id)))
        } else {
            Ok(None)
        }
    })
    .await?;

    if let Some((event_id, ticket_tier_id)) = released_tier {
        dispatch_waitlist_notifications(vec![(event_id, ticket_tier_id)]).await;
        dispatch_tier_quota_updates([(event_id, ticket_tier_id)]).await;
        let _ = workflow::resume(hold_token(order_id), OrderHoldResolution::Cancelled).await;
    }

    Order::find_or_fail(order_id).await.map_err(OrderError::from)
}

/// Approves a `pending_approval` registration: issues tickets immediately for free orders,
/// or unlocks the 15-minute payment countdown for paid orders.
pub async fn approve_pending_registration(
    order_id: i64,
    event_id: i64,
    reviewer_user_id: i64,
    now: Timestamp,
) -> Result<Order, OrderError> {
    struct ApprovalOutcome {
        settled_free: bool,
        user_id: i64,
        tier_id: i64,
        order_code: String,
        event_title: String,
        expires_at: Timestamp,
    }

    let outcome = with_write_tx::<ApprovalOutcome, OrderError, _, _>(|| async {
        #[derive(db::FromRow)]
        struct LockRow {
            user_id: i64,
            order_code: String,
            ticket_tier_id: i64,
            quantity: i64,
            total_idr: i64,
            status: String,
            approval_status: String,
            attendees_json: String,
        }

        let row: Option<LockRow> = db::table("orders")
            .select([
                "user_id",
                "order_code",
                "ticket_tier_id",
                "quantity",
                "total_idr",
                "status",
                "approval_status",
                "attendees_json",
            ])
            .filter(col("id").eq(order_id) & col("event_id").eq(event_id))
            .lock_for_update()
            .first()
            .await?;

        let Some(order) = row else {
            return Err(OrderError::NotFound("Pengajuan pendaftaran tidak ditemukan.".into()));
        };
        if order.status != "pending" || order.approval_status != OrderApprovalStatus::PendingApproval.as_str() {
            return Err(OrderError::validation(
                "approval",
                "Pengajuan pendaftaran ini sudah diproses atau dibatalkan.",
            ));
        }

        #[derive(db::FromRow)]
        struct EvRow {
            title: String,
            status: String,
            org_status: String,
        }
        let ev_row: Option<EvRow> = db::query!(
            "SELECT e.title, e.status, o.status AS org_status \
             FROM events e INNER JOIN organizers o ON o.id = e.organizer_id \
             WHERE e.id = {event_id}"
        )
        .select_one_as()
        .await?;
        let Some(ev) = ev_row else {
            return Err(OrderError::NotFound("Event tidak ditemukan.".into()));
        };
        if !matches!(ev.status.as_str(), "published" | "closed") || ev.org_status != OrganizerStatus::Approved.as_str()
        {
            return Err(OrderError::validation(
                "approval",
                "Pendaftaran tidak dapat disetujui karena event dibatalkan atau penyelenggara nonaktif.",
            ));
        }

        let tier_id = order.ticket_tier_id;
        let quantity = order.quantity;

        if order.total_idr == 0 {
            let updated = db::query!(
                "UPDATE orders \
                 SET status = 'paid', approval_status = 'approved', approved_by_user_id = {reviewer_user_id}, \
                     approved_at = {now}, paid_at = {now}, expires_at = {now}, updated_at = {now} \
                 WHERE id = {order_id} AND status = 'pending' AND approval_status = 'pending_approval'"
            )
            .update()
            .await?;
            if updated != 1 {
                return Err(OrderError::validation(
                    "approval",
                    "Status pendaftaran berubah saat diproses.",
                ));
            }

            let moved = db::query!(
                "UPDATE ticket_tiers \
                 SET reserved_count = reserved_count - {quantity}, sold_count = sold_count + {quantity}, updated_at = {now} \
                 WHERE id = {tier_id} AND reserved_count >= {quantity}"
            )
            .update()
            .await?;
            if moved != 1 {
                return Err(OrderError::Internal("Kuota reservasi tier tidak konsisten.".into()));
            }

            let attendees: Vec<OrderAttendee> = serde_json::from_str(&order.attendees_json)
                .map_err(|err| OrderError::Internal(format!("Data peserta tidak valid: {err}")))?;
            insert_issued_tickets(order_id, event_id, tier_id, order.user_id, &attendees, now).await?;

            Ok(ApprovalOutcome {
                settled_free: true,
                user_id: order.user_id,
                tier_id,
                order_code: order.order_code,
                event_title: ev.title,
                expires_at: now,
            })
        } else {
            let pay_expires_at = now.plus(15.minutes());
            let updated = db::query!(
                "UPDATE orders \
                 SET approval_status = 'approved', approved_by_user_id = {reviewer_user_id}, \
                     approved_at = {now}, expires_at = {pay_expires_at}, updated_at = {now} \
                 WHERE id = {order_id} AND status = 'pending' AND approval_status = 'pending_approval'"
            )
            .update()
            .await?;
            if updated != 1 {
                return Err(OrderError::validation(
                    "approval",
                    "Status pendaftaran berubah saat diproses.",
                ));
            }

            Ok(ApprovalOutcome {
                settled_free: false,
                user_id: order.user_id,
                tier_id,
                order_code: order.order_code,
                event_title: ev.title,
                expires_at: pay_expires_at,
            })
        }
    })
    .await?;

    if outcome.settled_free {
        dispatch_tier_quota_updates([(event_id, outcome.tier_id)]).await;
        if let Err(err) = (OrderPaid { order_id }).dispatch().await {
            laravel::report(err);
        }
    } else {
        if let Err(err) = (OrderHoldWorkflow {
            order_id,
            expires_at: outcome.expires_at.as_second(),
        })
        .start()
        .unique(format!("orders.hold.{order_id}"))
        .claim(hold_token(order_id))
        .await
        {
            laravel::report(err);
        }

        if let Ok(Some(buyer)) = User::find(outcome.user_id).await {
            let app_cfg = laravel::config();
            let base_url = app_cfg.app.url.trim_end_matches('/');
            let pay_url = format!("{base_url}/orders/{}/pay", outcome.order_code);
            let _ = mail::to(&buyer)
                .send(build_branded_message(
                    format!("[Nesavent] Pendaftaran Disetujui - {}", outcome.event_title),
                    format!("Pendaftaran Disetujui: {}", outcome.event_title),
                    format!(
                        "Halo {},\n\n\
                        Panitia telah menyetujui pendaftaran Anda untuk acara {}.\n\
                        Silakan selesaikan pembayaran pesanan {} dalam 15 menit untuk menerbitkan e-tiket Anda.",
                        buyer.name, outcome.event_title, outcome.order_code
                    ),
                    Some(("Lanjutkan Pembayaran", &pay_url)),
                ))
                .await;
        }
    }

    Order::find_or_fail(order_id).await.map_err(OrderError::from)
}

/// Rejects a `pending_approval` registration, cancels the order, and releases reserved quota + promo usage.
pub async fn reject_pending_registration(
    order_id: i64,
    event_id: i64,
    reviewer_user_id: i64,
    approval_note: Option<String>,
    now: Timestamp,
) -> Result<Order, OrderError> {
    struct RejectionOutcome {
        user_id: i64,
        tier_id: i64,
        order_code: String,
        event_title: String,
        note: Option<String>,
    }

    let clean_note = approval_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let outcome = with_write_tx::<RejectionOutcome, OrderError, _, _>(|| {
        let clean_note = clean_note.clone();
        async move {
            #[derive(db::FromRow)]
            struct LockRow {
                user_id: i64,
                order_code: String,
                ticket_tier_id: i64,
                quantity: i64,
                status: String,
                approval_status: String,
                promo_code_id: Option<i64>,
            }

            let row: Option<LockRow> = db::table("orders")
                .select([
                    "user_id",
                    "order_code",
                    "ticket_tier_id",
                    "quantity",
                    "status",
                    "approval_status",
                    "promo_code_id",
                ])
                .filter(col("id").eq(order_id) & col("event_id").eq(event_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(order) = row else {
                return Err(OrderError::NotFound("Pengajuan pendaftaran tidak ditemukan.".into()));
            };
            if order.status != "pending" || order.approval_status != OrderApprovalStatus::PendingApproval.as_str() {
                return Err(OrderError::validation(
                    "approval",
                    "Pengajuan pendaftaran ini sudah diproses atau dibatalkan.",
                ));
            }

            #[derive(db::FromRow)]
            struct EvTitleRow {
                title: String,
            }
            let ev_title: Option<EvTitleRow> = db::query!("SELECT title FROM events WHERE id = {event_id}")
                .select_one_as()
                .await?;
            let event_title = ev_title
                .map(|r| r.title)
                .unwrap_or_else(|| "Acara Nesavent".to_string());

            let updated = db::query!(
                "UPDATE orders \
                 SET status = 'cancelled', approval_status = 'rejected', approval_note = {clean_note}, \
                     approved_by_user_id = {reviewer_user_id}, approved_at = {now}, updated_at = {now} \
                 WHERE id = {order_id} AND status = 'pending' AND approval_status = 'pending_approval'"
            )
            .update()
            .await?;
            if updated != 1 {
                return Err(OrderError::validation(
                    "approval",
                    "Status pendaftaran berubah saat diproses.",
                ));
            }

            let tier_id = order.ticket_tier_id;
            let quantity = order.quantity;
            db::query!(
                "UPDATE ticket_tiers SET reserved_count = reserved_count - {quantity}, updated_at = {now} \
                 WHERE id = {tier_id} AND reserved_count >= {quantity}"
            )
            .update()
            .await?;

            if let Some(pid) = order.promo_code_id {
                db::query!(
                    "UPDATE promo_codes SET used_count = used_count - 1, updated_at = {now} \
                     WHERE id = {pid} AND used_count > 0"
                )
                .update()
                .await?;
            }

            Ok(RejectionOutcome {
                user_id: order.user_id,
                tier_id,
                order_code: order.order_code,
                event_title,
                note: clean_note,
            })
        }
    })
    .await?;

    dispatch_waitlist_notifications(vec![(event_id, outcome.tier_id)]).await;
    dispatch_tier_quota_updates([(event_id, outcome.tier_id)]).await;

    if let Ok(Some(buyer)) = User::find(outcome.user_id).await {
        let note_line = outcome
            .note
            .as_deref()
            .map(|n| format!("\n\nCatatan panitia:\n{n}"))
            .unwrap_or_default();
        let _ = mail::to(&buyer)
            .send(build_branded_message(
                format!("[Nesavent] Pendaftaran Ditolak - {}", outcome.event_title),
                format!("Pendaftaran Tidak Disetujui: {}", outcome.event_title),
                format!(
                    "Halo {},\n\n\
                    Mohon maaf, pengajuan pendaftaran {} untuk acara {} belum dapat disetujui oleh panitia.{note_line}",
                    buyer.name, outcome.order_code, outcome.event_title
                ),
                None,
            ))
            .await;
    }

    Order::find_or_fail(order_id).await.map_err(OrderError::from)
}

#[derive(Clone, Debug)]
pub struct WebhookSettlementParams {
    pub provider: &'static str,
    pub external_event_id: String,
    pub order_code: String,
    pub amount_idr: i64,
    pub payload_json: String,
    pub now: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebhookSettlementOutcome {
    Settled { order_id: i64, order_code: String },
    AlreadyProcessed { order_code: String },
    AlreadyPaid { order_code: String },
    Rejected { order_code: String, reason: &'static str },
}

#[derive(Debug, thiserror::Error, Status)]
pub enum WebhookSettlementError {
    #[error("{0}")]
    #[status(404)]
    NotFound(String),

    #[error("{0}")]
    #[status(422)]
    AmountMismatch(String),

    #[error("{0}")]
    Internal(String),
}

impl From<laravel::Error> for WebhookSettlementError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

/// Atomically records and settles a verified payment gateway webhook inside a write transaction,
/// guarding against replay duplicates and expiry-sweep races before dispatching `OrderPaid` post-commit.
pub async fn settle_order_from_webhook(
    params: WebhookSettlementParams,
) -> Result<WebhookSettlementOutcome, WebhookSettlementError> {
    let now = params.now;
    let provider = params.provider;
    let external_event_id = params.external_event_id;
    let order_code = params.order_code;
    let amount_idr = params.amount_idr;
    let payload_json = params.payload_json;

    let (outcome, quota_changed_tier) =
        with_write_tx::<(WebhookSettlementOutcome, Option<(i64, i64)>), WebhookSettlementError, _, _>(|| {
            let external_event_id = external_event_id.clone();
            let order_code = order_code.clone();
            let payload_json = payload_json.clone();
            async move {
                let webhook_res = db::query!(
                    "INSERT INTO payment_webhook_events \
                     (provider, external_event_id, order_code, payload_json, processed_at, created_at, updated_at) \
                     VALUES ({provider}, {external_event_id}, {order_code}, {payload_json}, {now}, {now}, {now}) \
                     ON CONFLICT (provider, external_event_id) DO NOTHING"
                )
                .insert()
                .await?;

                if webhook_res.rows_affected() == 0 {
                    return Ok((WebhookSettlementOutcome::AlreadyProcessed { order_code }, None));
                }

                #[derive(db::FromRow)]
                struct WebhookOrderRow {
                    id: i64,
                    user_id: i64,
                    event_id: i64,
                    ticket_tier_id: i64,
                    quantity: i64,
                    total_idr: i64,
                    status: String,
                    approval_status: String,
                    promo_code_id: Option<i64>,
                    attendees_json: String,
                }
                let order_row: Option<WebhookOrderRow> = db::table("orders")
                    .select([
                        "id",
                        "user_id",
                        "event_id",
                        "ticket_tier_id",
                        "quantity",
                        "total_idr",
                        "status",
                        "approval_status",
                        "promo_code_id",
                        "attendees_json",
                    ])
                    .filter(col("order_code").eq(&order_code))
                    .lock_for_update()
                    .first()
                    .await?;

                let Some(order) = order_row else {
                    return Err(WebhookSettlementError::NotFound("Pesanan tidak ditemukan.".into()));
                };

                #[derive(db::FromRow)]
                struct EvOrgStatus {
                    event_status: String,
                    organizer_status: String,
                }
                let event_id = order.event_id;
                let ev_org: Option<EvOrgStatus> = db::query!(
                    "SELECT e.status AS event_status, org.status AS organizer_status \
                     FROM events e INNER JOIN organizers org ON org.id = e.organizer_id \
                     WHERE e.id = {event_id}"
                )
                .select_one_as()
                .await?;

                let Some(ev_org) = ev_org else {
                    return Err(WebhookSettlementError::NotFound("Pesanan tidak ditemukan.".into()));
                };

                if order.total_idr != amount_idr {
                    return Err(WebhookSettlementError::AmountMismatch(
                        "Nominal pembayaran tidak sesuai dengan total pesanan.".into(),
                    ));
                }

                if order.status == OrderStatus::Paid.as_str() {
                    return Ok((WebhookSettlementOutcome::AlreadyPaid { order_code }, None));
                }

                if order.status == OrderStatus::Cancelled.as_str() {
                    return Ok((
                        WebhookSettlementOutcome::Rejected {
                            order_code,
                            reason: "order_cancelled",
                        },
                        None,
                    ));
                }

                if order.approval_status != OrderApprovalStatus::Approved.as_str() {
                    return Ok((
                        WebhookSettlementOutcome::Rejected {
                            order_code,
                            reason: "order_pending_approval",
                        },
                        None,
                    ));
                }

                if !matches!(ev_org.event_status.as_str(), "published" | "closed")
                    || ev_org.organizer_status != OrganizerStatus::Approved.as_str()
                {
                    return Ok((
                        WebhookSettlementOutcome::Rejected {
                            order_code,
                            reason: "event_or_organizer_unavailable",
                        },
                        None,
                    ));
                }

                let order_id = order.id;
                let tier_id = order.ticket_tier_id;
                let quantity = order.quantity;
                let mut quota_changed = None;
                let active_true = true;

                if order.status == OrderStatus::Pending.as_str() {
                    let paid_updated = db::query!(
                        "UPDATE orders SET status = 'paid', paid_at = {now}, updated_at = {now} \
                         WHERE id = {order_id} AND status = 'pending'"
                    )
                    .update()
                    .await?;

                    if paid_updated != 1 {
                        return Err(WebhookSettlementError::Internal(
                            "Status pesanan berubah saat memproses webhook.".into(),
                        ));
                    }

                    let tier_moved = db::query!(
                        "UPDATE ticket_tiers \
                         SET reserved_count = reserved_count - {quantity}, sold_count = sold_count + {quantity}, updated_at = {now} \
                         WHERE id = {tier_id} AND reserved_count >= {quantity}"
                    )
                    .update()
                    .await?;

                    if tier_moved != 1 {
                        return Err(WebhookSettlementError::Internal(
                            "Gagal memindahkan kuota reservasi menjadi terjual.".into(),
                        ));
                    }
                } else if order.status == OrderStatus::Expired.as_str() {
                    // Expiry sweep already released reserved_count; re-claim safely without ever touching reserved_count.
                    let reclaimed = db::query!(
                        "UPDATE ticket_tiers \
                         SET sold_count = sold_count + {quantity}, updated_at = {now} \
                         WHERE id = {tier_id} AND (sold_count + reserved_count + {quantity}) <= quota"
                    )
                    .update()
                    .await?;

                    if reclaimed != 1 {
                        return Ok((
                            WebhookSettlementOutcome::Rejected {
                                order_code,
                                reason: "order_expired_quota_exhausted",
                            },
                            None,
                        ));
                    }

                    if let Some(pid) = order.promo_code_id {
                        let promo_reclaimed = db::query!(
                            "UPDATE promo_codes SET used_count = used_count + 1, updated_at = {now} \
                             WHERE id = {pid} AND is_active = {active_true} AND used_count < max_uses"
                        )
                        .update()
                        .await?;

                        if promo_reclaimed != 1 {
                            db::query!(
                                "UPDATE ticket_tiers SET sold_count = sold_count - {quantity}, updated_at = {now} \
                                 WHERE id = {tier_id} AND sold_count >= {quantity}"
                            )
                            .update()
                            .await?;

                            return Ok((
                                WebhookSettlementOutcome::Rejected {
                                    order_code,
                                    reason: "order_expired_promo_exhausted",
                                },
                                None,
                            ));
                        }
                    }

                    let paid_updated = db::query!(
                        "UPDATE orders SET status = 'paid', paid_at = {now}, updated_at = {now} \
                         WHERE id = {order_id} AND status = 'expired'"
                    )
                    .update()
                    .await?;

                    if paid_updated != 1 {
                        return Err(WebhookSettlementError::Internal(
                            "Status pesanan kedaluwarsa berubah saat memproses webhook.".into(),
                        ));
                    }

                    quota_changed = Some((event_id, tier_id));
                } else {
                    return Ok((
                        WebhookSettlementOutcome::Rejected {
                            order_code,
                            reason: "invalid_order_status",
                        },
                        None,
                    ));
                }

                let attendees: Vec<OrderAttendee> = serde_json::from_str(&order.attendees_json)
                    .map_err(|err| WebhookSettlementError::Internal(format!("Data peserta rusak: {err}")))?;
                insert_issued_tickets(
                    order_id,
                    event_id,
                    tier_id,
                    order.user_id,
                    &attendees,
                    now,
                )
                .await
                .map_err(|err| WebhookSettlementError::Internal(err.to_string()))?;

                Ok((
                    WebhookSettlementOutcome::Settled { order_id, order_code },
                    quota_changed,
                ))
            }
        })
        .await?;

    if let Some((ev_id, t_id)) = quota_changed_tier {
        dispatch_tier_quota_updates([(ev_id, t_id)]).await;
    }

    if let WebhookSettlementOutcome::Settled { order_id, .. } = &outcome {
        if let Err(err) = (OrderPaid { order_id: *order_id }).dispatch().await {
            laravel::report(err);
        }
        let _ = workflow::resume(hold_token(*order_id), OrderHoldResolution::Paid).await;
    }

    Ok(outcome)
}
