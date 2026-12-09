use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::domain::unesa::{CampusLocation, Faculty, UserRole, unesa_reference_options};
use crate::http::handlers::events;
use crate::http::handlers::profile::ensure_valid_optional_nim;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(
        bail,
        required.message("Email wajib diisi."),
        email.message("Format email tidak valid.")
    )]
    pub email: String,
    #[validate(required.message("Kata sandi wajib diisi."))]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(
        required.message("Nama lengkap wajib diisi."),
        max_length(255).message("Nama lengkap maksimal 255 karakter.")
    )]
    pub name: String,
    #[transform(lowercase)]
    #[validate(
        bail,
        required.message("Email wajib diisi."),
        email.message("Format email tidak valid."),
        unique(User::email).message("Email ini sudah terdaftar.")
    )]
    pub email: String,
    #[validate(
        required.message("Kata sandi wajib diisi."),
        password.message("Kata sandi minimal 8 karakter."),
        confirmed.message("Konfirmasi kata sandi tidak cocok.")
    )]
    pub password: Password,
    #[validate(max_length(32).message("NIM maksimal 32 karakter."))]
    pub nim: Option<String>,
    #[validate(invalid = "Pilihan fakultas tidak valid.")]
    pub faculty: Option<Faculty>,
    #[validate(max_length(255).message("Program studi maksimal 255 karakter."))]
    pub study_program: Option<String>,
    #[validate(invalid = "Pilihan kampus tidak valid.")]
    pub campus: Option<CampusLocation>,
}

/// Renders the Inertia login page for guests.
#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", ())
}

/// Authenticates an account with email and password, regenerating the session ID.
pub async fn login(auth: Auth<User>, Valid(form): Valid<LoginInput>) -> laravel::Result<Redirect> {
    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        laravel::validation::invalid!(email => "Email atau kata sandi tidak sesuai.");
    };

    auth.login(&user).remember(form.remember).await?;
    inertia::flash("toast", "Berhasil masuk ke akun Nesavent.")?;

    Ok(Redirect::intended(events::home, ()))
}

/// Renders the Inertia registration page with UNESA reference options.
pub async fn show_register() -> Page {
    inertia::render(
        "Auth/Register",
        props! {
            options => unesa_reference_options(),
        },
    )
}

/// Registers a regular user account with optional UNESA student profile fields and logs them in.
pub async fn register(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Redirect> {
    ensure_valid_optional_nim(form.nim.as_deref())?;

    let user = create!(User {
        name: form.name,
        email: form.email,
        password: &form.password,
        role: UserRole::User,
        nim: form.nim,
        faculty: form.faculty,
        study_program: form.study_program,
        campus: form.campus,
    })
    .await?;

    auth.login(&user).await?;

    if let Err(err) = verification.send_link(&user).await {
        tracing::warn!(
            user_id = user.id,
            error = %err,
            "Gagal mengirim email verifikasi awal setelah registrasi"
        );
    }

    inertia::flash("toast", "Pendaftaran berhasil. Selamat datang di Nesavent!")?;

    Ok(Redirect::to("/"))
}

/// Signs out the current user and clears encrypted Inertia history.
pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
