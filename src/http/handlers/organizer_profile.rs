use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::ValidRequest;

use crate::domain::unesa::{CampusLocation, Faculty, OrgType, OrganizerStatus, unesa_reference_options};
use crate::http::handlers::organizer_events::serve_public_image;
use crate::models::{Organizer, User};
use crate::policies::{can_manage_organizer_team_with_role, resolve_user_organizer_membership};
use crate::services::audit;
use crate::services::event_lifecycle::{UploadError, validate_and_store_organizer_logo};

#[laravel::input]
#[validate(authenticated)]
pub struct OrganizerProfileUpdateInput {
    #[validate(
        required.message("Nama organisasi wajib diisi."),
        min_length(3).message("Nama organisasi minimal 3 karakter."),
        max_length(150).message("Nama organisasi maksimal 150 karakter.")
    )]
    pub name: String,
    #[validate(invalid = "Jenis organisasi tidak valid.")]
    pub org_type: OrgType,
    #[validate(invalid = "Pilihan fakultas tidak valid.")]
    pub faculty: Option<Faculty>,
    #[validate(invalid = "Pilihan lokasi kampus tidak valid.")]
    pub campus_location: CampusLocation,
    #[validate(
        required.message("Deskripsi organisasi wajib diisi."),
        min_length(10).message("Deskripsi organisasi minimal 10 karakter."),
        max_length(2000).message("Deskripsi organisasi maksimal 2000 karakter.")
    )]
    pub description: String,
    #[validate(
        required.message("Kontak penyelenggara wajib diisi."),
        min_length(3).message("Kontak penyelenggara minimal 3 karakter."),
        max_length(255).message("Kontak penyelenggara maksimal 255 karakter.")
    )]
    pub contact_info: String,
    pub logo: Option<UploadedFile>,
    #[serde(default)]
    pub remove_logo: bool,
}

async fn require_profile_editor_organizer(user: &User) -> laravel::Result<Organizer> {
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        laravel::abort!(403, "Anda belum terdaftar sebagai anggota organizer.");
    };
    laravel::abort_unless(
        can_manage_organizer_team_with_role(membership.role, &membership.organizer)
            && membership.organizer.status == OrganizerStatus::Approved,
        403,
    )?;
    Ok(membership.organizer)
}

/// Renders the organizer public profile & logo edit page (`GET /organizer/profile`).
pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizer = require_profile_editor_organizer(&user).await?;

    Ok(inertia::render(
        "Organizer/Profile",
        props! {
            organizer,
            options => unesa_reference_options(),
        },
    ))
}

/// Updates an approved organizer's public profile and optional logo (`PATCH /organizer/profile`).
pub async fn update_profile(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<OrganizerProfileUpdateInput>,
) -> laravel::Result<Redirect> {
    let mut organizer = require_profile_editor_organizer(&user).await?;
    let (form, request) = input.into_parts();

    let (next_logo, old_logo) = if let Some(file) = form.logo.as_ref() {
        let uploaded = match validate_and_store_organizer_logo(file).await {
            Ok(path) => path,
            Err(UploadError::InvalidPoster(msg)) => {
                laravel::validation::invalid!(logo => msg);
            }
            Err(UploadError::Storage(msg)) => {
                return Err(laravel::Error::from(std::io::Error::other(msg)));
            }
        };
        (Some(uploaded), organizer.logo_path.clone())
    } else if form.remove_logo {
        (None, organizer.logo_path.clone())
    } else {
        (organizer.logo_path.clone(), None)
    };

    let name = form.name.trim().to_string();
    let description = form.description.trim().to_string();
    let contact_info = form.contact_info.trim().to_string();

    update!(organizer {
        name,
        org_type: form.org_type,
        faculty: form.faculty,
        campus_location: form.campus_location,
        description,
        contact_info,
        logo_path: next_logo,
    })
    .await?;

    if let Some(old_path) = old_logo {
        let _ = storage::disk("public")?.delete(&old_path).await;
    }

    let ip = request.ip().to_string();
    let _ = audit::record(
        Some(user.id),
        "organizer.profile_updated",
        "organizer",
        organizer.id,
        serde_json::json!({
            "organizer_name": organizer.name,
            "has_logo": organizer.logo_path.is_some(),
        }),
        Some(ip.as_str()),
    )
    .await;

    inertia::flash("toast", "Profil publik organisasi berhasil diperbarui.")?;
    Ok(Redirect::to("/organizer/profile"))
}

/// Safely serves uploaded organizer logos (`/storage/organizers/{filename}`).
pub async fn serve_logo(request: Request) -> laravel::Result<Response> {
    let filename = request
        .uri()
        .path()
        .strip_prefix("/storage/organizers/")
        .unwrap_or_default();
    serve_public_image("organizers", filename).await
}
