use laravel::db::{self, sqlx};
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Sometimes, ValidRequest};

use crate::domain::unesa::{EventStatus, PromoDiscountType};
use crate::http::handlers::organizer_events::{parse_optional_timestamp, require_event_mutator_organizer};
use crate::models::{Event, PromoCode, User};
use crate::services::audit;
use crate::services::sqlite_tx::{format_sqlite_timestamp, with_immediate_tx};

const fn default_is_active() -> bool {
    true
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePromoCodeInput {
    #[validate(
        required.message("Kode promo wajib diisi."),
        min_length(3).message("Kode promo minimal 3 karakter."),
        max_length(40).message("Kode promo maksimal 40 karakter.")
    )]
    pub code: String,
    #[validate(invalid = "Tipe diskon promo tidak valid.")]
    pub discount_type: PromoDiscountType,
    #[validate(min_value(1).message("Nilai diskon minimal 1."))]
    pub discount_value: i64,
    #[validate(min_value(1).message("Batas pemakaian minimal 1 kali."))]
    pub max_uses: i64,
    pub expires_at: Option<String>,
    #[serde(default = "default_is_active")]
    pub is_active: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePromoCodeInput {
    pub is_active: Option<bool>,
    #[validate(min_value(1).message("Batas pemakaian minimal 1 kali."))]
    pub max_uses: Option<i64>,
    #[serde(default)]
    pub expires_at: Sometimes<Option<String>>,
}

fn normalize_promo_code(raw: &str) -> laravel::Result<String> {
    let normalized = raw.trim().to_ascii_uppercase();
    if normalized.len() < 3 || normalized.len() > 40 {
        laravel::validation::invalid!(code => "Kode promo harus terdiri dari 3 hingga 40 karakter.");
    }
    if !normalized
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        laravel::validation::invalid!(
            code => "Kode promo hanya boleh berisi huruf, angka, tanda hubung (-), atau garis bawah (_)."
        );
    }
    Ok(normalized)
}

/// Creates an event promo code (`POST /organizer/events/{event}/promos`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<StorePromoCodeInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    if event.status == EventStatus::Cancelled {
        laravel::validation::invalid!(promo => "Tidak dapat menambah kode promo pada event yang sudah dibatalkan.");
    }

    let (form, request) = input.into_parts();
    let code = normalize_promo_code(&form.code)?;

    match form.discount_type {
        PromoDiscountType::FixedIdr if form.discount_value <= 0 => {
            laravel::validation::invalid!(discount_value => "Nilai potongan nominal harus lebih dari Rp 0.");
        }
        PromoDiscountType::Percent if !(1..=100).contains(&form.discount_value) => {
            laravel::validation::invalid!(discount_value => "Persentase diskon harus antara 1% hingga 100%.");
        }
        _ => {}
    }

    let expires_at = parse_optional_timestamp("expires_at", form.expires_at.as_deref())?;

    let existing = PromoCode::query()
        .filter(PromoCode::event_id.eq(event.id) & PromoCode::code.eq(&code))
        .exists()
        .await?;
    if existing {
        laravel::validation::invalid!(code => "Kode promo tersebut sudah terdaftar pada event ini.");
    }

    let promo = match create!(PromoCode {
        event_id: event.id,
        code: code.clone(),
        discount_type: form.discount_type,
        discount_value: form.discount_value,
        max_uses: form.max_uses,
        used_count: 0,
        expires_at,
        is_active: form.is_active,
    })
    .await
    {
        Ok(promo) => promo,
        Err(err) if db::is_unique_violation(&err) => {
            laravel::validation::invalid!(code => "Kode promo tersebut sudah terdaftar pada event ini.");
        }
        Err(err) => return Err(err),
    };

    audit::record(
        Some(user.id),
        "promo.create",
        "promo_code",
        promo.id,
        serde_json::json!({
            "event_id": event.id,
            "code": promo.code,
            "discount_type": promo.discount_type.as_str(),
            "discount_value": promo.discount_value,
            "max_uses": promo.max_uses,
        }),
        Some(&request.ip().to_string()),
    )
    .await?;

    inertia::flash("toast", "Kode promo berhasil ditambahkan.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Updates an event promo code's status, usage cap, or expiration (`PATCH /organizer/events/{event}/promos/{promo}`).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<UpdatePromoCodeInput>,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    let (form, request) = input.into_parts();
    let promo = request.model::<PromoCode>("promo").await?;
    if promo.event_id != event.id {
        return Err(laravel::abort(404));
    }
    if event.status == EventStatus::Cancelled {
        laravel::validation::invalid!(promo => "Kode promo pada event yang sudah dibatalkan tidak dapat diubah.");
    }
    let parsed_expires_patch: Option<Option<String>> = match form.expires_at {
        Sometimes::Missing => None,
        Sometimes::Present(None) => Some(None),
        Sometimes::Present(Some(raw)) => {
            let ts = parse_optional_timestamp("expires_at", Some(&raw))?;
            Some(ts.map(format_sqlite_timestamp))
        }
    };

    let now_str = format_sqlite_timestamp(laravel::now().timestamp());
    let promo_id = promo.id;
    let event_id = event.id;
    let requested_active = form.is_active;
    let requested_max_uses = form.max_uses;

    enum UpdateErr {
        NotFound,
        MaxUsesTooLow(i64),
        Db(laravel::Error),
    }

    impl From<laravel::Error> for UpdateErr {
        fn from(value: laravel::Error) -> Self {
            Self::Db(value)
        }
    }

    let outcome = with_immediate_tx::<(bool, i64), UpdateErr, _>(move |conn| {
        Box::pin(async move {
            let row: Option<(i64, i64, i64, Option<String>)> = sqlx::query_as(
                "SELECT used_count, max_uses, is_active, expires_at \
                 FROM promo_codes WHERE id = ? AND event_id = ?",
            )
            .bind(promo_id)
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            let Some((used_count, cur_max_uses, cur_active, cur_expires_at)) = row else {
                return Err(UpdateErr::NotFound);
            };

            let next_active = requested_active.unwrap_or(cur_active == 1);
            let next_max_uses = requested_max_uses.unwrap_or(cur_max_uses);
            if next_max_uses < used_count {
                return Err(UpdateErr::MaxUsesTooLow(used_count));
            }
            let next_expires_at = match parsed_expires_patch {
                None => cur_expires_at,
                Some(explicit) => explicit,
            };

            let updated = sqlx::query(
                "UPDATE promo_codes \
                 SET is_active = ?, max_uses = ?, expires_at = ?, updated_at = ? \
                 WHERE id = ? AND event_id = ? AND used_count <= ?",
            )
            .bind(i64::from(next_active))
            .bind(next_max_uses)
            .bind(next_expires_at)
            .bind(&now_str)
            .bind(promo_id)
            .bind(event_id)
            .bind(next_max_uses)
            .execute(&mut *conn)
            .await
            .map_err(laravel::Error::from)?;

            if updated.rows_affected() != 1 {
                return Err(UpdateErr::MaxUsesTooLow(used_count));
            }

            Ok((next_active, next_max_uses))
        })
    })
    .await;

    let (next_active, next_max_uses) = match outcome {
        Ok(res) => res,
        Err(UpdateErr::NotFound) => return Err(laravel::abort(404)),
        Err(UpdateErr::MaxUsesTooLow(used)) => {
            laravel::validation::invalid!(
                max_uses => format!("Batas pemakaian tidak boleh lebih kecil dari jumlah yang sudah digunakan ({used}).")
            );
        }
        Err(UpdateErr::Db(err)) => return Err(err),
    };

    audit::record(
        Some(user.id),
        "promo.update",
        "promo_code",
        promo.id,
        serde_json::json!({
            "event_id": event.id,
            "code": promo.code,
            "is_active": next_active,
            "max_uses": next_max_uses,
        }),
        Some(&request.ip().to_string()),
    )
    .await?;

    inertia::flash("toast", "Kode promo berhasil diperbarui.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}

/// Deletes an unused event promo code (`DELETE /organizer/events/{event}/promos/{promo}`).
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    let _ = require_event_mutator_organizer(&user, &event).await?;
    let promo = request.model::<PromoCode>("promo").await?;
    if promo.event_id != event.id {
        return Err(laravel::abort(404));
    }
    if event.status == EventStatus::Cancelled {
        laravel::validation::invalid!(promo => "Kode promo pada event yang sudah dibatalkan tidak dapat dihapus.");
    }

    let promo_id = promo.id;
    let event_id = event.id;
    let promo_code = promo.code.clone();

    enum DeleteOutcome {
        Deleted,
        InUse,
        NotFound,
    }

    let outcome = with_immediate_tx::<DeleteOutcome, laravel::Error, _>(move |conn| {
        Box::pin(async move {
            let deleted = sqlx::query("DELETE FROM promo_codes WHERE id = ? AND event_id = ? AND used_count = 0")
                .bind(promo_id)
                .bind(event_id)
                .execute(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

            if deleted.rows_affected() == 1 {
                return Ok(DeleteOutcome::Deleted);
            }

            let exists: Option<(i64,)> = sqlx::query_as("SELECT id FROM promo_codes WHERE id = ? AND event_id = ?")
                .bind(promo_id)
                .bind(event_id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(laravel::Error::from)?;

            if exists.is_some() {
                Ok(DeleteOutcome::InUse)
            } else {
                Ok(DeleteOutcome::NotFound)
            }
        })
    })
    .await?;

    match outcome {
        DeleteOutcome::NotFound => return Err(laravel::abort(404)),
        DeleteOutcome::InUse => {
            laravel::validation::invalid!(
                promo => "Kode promo yang sudah digunakan tidak dapat dihapus. Nonaktifkan kode sebagai gantinya."
            );
        }
        DeleteOutcome::Deleted => {}
    }

    audit::record(
        Some(user.id),
        "promo.delete",
        "promo_code",
        promo_id,
        serde_json::json!({
            "event_id": event.id,
            "code": promo_code,
        }),
        Some(&request.ip().to_string()),
    )
    .await?;

    inertia::flash("toast", "Kode promo berhasil dihapus.")?;
    Ok(Redirect::to(format!("/organizer/events/{}", event.slug)))
}
