use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::domain::unesa::{CampusLocation, Faculty, is_valid_nim, unesa_reference_options};
use crate::http::middleware::AuthUserProp;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateUnesaProfileInput {
    #[validate(
        required.message("Nama lengkap wajib diisi."),
        max_length(255).message("Nama lengkap maksimal 255 karakter.")
    )]
    pub name: String,
    #[validate(max_length(32).message("NIM maksimal 32 karakter."))]
    pub nim: Option<String>,
    #[validate(invalid = "Pilihan fakultas tidak valid.")]
    pub faculty: Option<Faculty>,
    #[validate(max_length(255).message("Program studi maksimal 255 karakter."))]
    pub study_program: Option<String>,
    #[validate(invalid = "Pilihan kampus tidak valid.")]
    pub campus: Option<CampusLocation>,
}

/// Validates an optional NIM string against UNESA's 10-to-12 ASCII digit rule.
pub(crate) fn ensure_valid_optional_nim(nim: Option<&str>) -> laravel::Result<()> {
    if let Some(nim) = nim
        && !is_valid_nim(nim)
    {
        laravel::validation::invalid!(nim => "NIM harus terdiri dari 10 sampai 12 digit angka.");
    }

    Ok(())
}

/// Displays the authenticated user's UNESA student profile editor.
pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    let is_unesa_eligible = user.is_unesa_eligible();
    let user_prop = AuthUserProp::from(&user);

    inertia::render(
        "Profile/Edit",
        props! {
            user => user_prop,
            is_unesa_eligible,
            options => unesa_reference_options(),
        },
    )
}

/// Updates the authenticated user's profile and UNESA academic identity fields.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateUnesaProfileInput>,
) -> laravel::Result<Redirect> {
    ensure_valid_optional_nim(form.nim.as_deref())?;

    update!(user {
        name: form.name,
        nim: form.nim,
        faculty: form.faculty,
        study_program: form.study_program,
        campus: form.campus,
    })
    .await?;

    inertia::flash("toast", "Profil UNESA berhasil diperbarui.")?;

    Ok(Redirect::to("/profile/unesa"))
}
