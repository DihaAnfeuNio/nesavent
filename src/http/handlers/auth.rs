use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::hash::PasswordHash;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::GoogleOAuthConfig;
use crate::domain::unesa::UserRole;
use crate::http::handlers::events;
use crate::models::User;

/// Renders the Inertia Google login page for guests.
#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    let config = laravel::config();
    let google = config.section::<GoogleOAuthConfig>();
    let google_configured = google
        .client_id
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
        && google
            .client_secret
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());

    inertia::render(
        "Auth/Login",
        props! {
            google_configured,
            is_debug => config.app.debug,
        },
    )
}

/// Redirects the user to Google's OAuth consent screen with account selection enabled.
pub async fn google_redirect() -> laravel::Result<Redirect> {
    social::provider(Provider::GOOGLE)
        .with([("prompt", "select_account")])
        .redirect()
}

/// Completes the Google OAuth callback, linking or creating the user account.
pub async fn google_callback(auth: Auth<User>) -> laravel::Result<Redirect> {
    let profile = match social::user(Provider::GOOGLE).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => {
            return Ok(Redirect::to("/login").with("status", "Login dengan Google dibatalkan."));
        }
        Err(err) => return Err(err.into()),
    };

    let user = match find_or_create_google_user(&profile).await? {
        Ok(user) => user,
        Err(reason) => return Ok(Redirect::to("/login").with("status", reason)),
    };

    auth.login(&user).remember(true).await?;
    inertia::flash("toast", "Berhasil masuk dengan akun Google.")?;

    Ok(Redirect::intended(events::home, ()))
}

async fn find_or_create_google_user(profile: &social::User) -> laravel::Result<Result<User, &'static str>> {
    if let Some(user) =
        User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?
    {
        return Ok(Ok(user));
    }

    let Some(verified_email) = profile
        .verified_email()
        .map(str::trim)
        .filter(|email| !email.is_empty())
    else {
        return Ok(Err("Google tidak dapat memverifikasi alamat email akun Anda."));
    };
    let normalized_email = verified_email.to_ascii_lowercase();

    if let Some(mut existing) = User::first_where(User::email.eq(&normalized_email)).await? {
        if existing.provider.is_some()
            && (existing.provider.as_ref() != Some(&profile.provider)
                || existing.provider_id.as_deref() != Some(&profile.id))
        {
            return Ok(Err("Alamat email ini sudah tertaut ke akun Google lain."));
        }

        let email_verified_at = existing.email_verified_at.unwrap_or_else(|| laravel::now().timestamp());
        update!(existing {
            provider: Some(&profile.provider),
            provider_id: Some(&profile.id),
            password: None::<PasswordHash>,
            email_verified_at: Some(email_verified_at),
        })
        .await?;

        return Ok(Ok(existing));
    }

    let display_name = profile
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&normalized_email);

    let user = create!(User {
        name: display_name,
        email: &normalized_email,
        email_verified_at: laravel::now(),
        role: UserRole::User,
        provider: Some(&profile.provider),
        provider_id: Some(&profile.id),
    })
    .await?;

    Ok(Ok(user))
}

/// Signs out the current user and clears encrypted Inertia history.
pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
