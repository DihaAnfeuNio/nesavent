use laravel::auth::{EmailVerification, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::domain::unesa::is_unesa_email;
use crate::http::handlers::events;
use crate::models::User;

/// Displays the email verification notice page when the authenticated user is unverified.
#[laravel::auth::page(verification_notice)]
pub async fn notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(events::home, ()).into_response();
    }

    inertia::render(
        "Auth/VerifyEmail",
        props! {
            email => &user.email,
            is_unesa_email => is_unesa_email(&user.email),
        },
    )
    .into_response()
}

/// Verifies the user's email address using the signed temporary verification link.
#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    verification.verify().await?;

    inertia::flash("toast", "Alamat email Anda berhasil diverifikasi.")?;
    Ok(Redirect::intended(events::home, ()))
}

/// Resends a signed email verification link to the authenticated unverified user.
pub async fn resend(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(events::home, ()));
    }

    verification.send_link(&user).await?;

    inertia::flash("toast", "Tautan verifikasi baru telah dikirim ke alamat email Anda.")?;
    Ok(Redirect::back())
}
