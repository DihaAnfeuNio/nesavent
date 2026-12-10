use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::domain::unesa::{
    CampusLocation, Faculty, OrgType, OrganizerMemberRole, OrganizerStatus, unesa_reference_options,
};
use crate::models::{Organizer, OrganizerMember, User};
use crate::services::db_tx::with_write_tx;

#[laravel::input]
#[validate(authenticated)]
pub struct OrganizerApplicationInput {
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
}

async fn slug_exists(slug: &str, exclude_id: Option<i64>) -> laravel::Result<bool> {
    let mut query = Organizer::query().filter(Organizer::slug.eq(slug));
    if let Some(id) = exclude_id {
        query = query.filter(Organizer::id.ne(id));
    }
    query.exists().await
}

async fn generate_unique_slug(name: &str, exclude_id: Option<i64>) -> laravel::Result<String> {
    let raw = name.ascii().slug();
    let base = if raw.is_empty() {
        "organisasi-unesa".to_string()
    } else {
        raw
    };

    for attempt in 0..25 {
        let candidate = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{}", attempt + 1)
        };

        if !slug_exists(&candidate, exclude_id).await? {
            return Ok(candidate);
        }
    }

    Ok(format!("{base}-{}", laravel::str::random(6).to_ascii_lowercase()))
}

/// Displays the organizer application page or current submission status for the signed-in user.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizer = Organizer::first_where(Organizer::user_id.eq(user.id)).await?;

    Ok(inertia::render(
        "Organizer/Apply",
        props! {
            organizer,
            options => unesa_reference_options(),
        },
    ))
}

/// Creates a new pending organizer application for the authenticated user.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<OrganizerApplicationInput>,
) -> laravel::Result<Redirect> {
    let slug = generate_unique_slug(&form.name, None).await?;

    #[derive(Debug)]
    enum StoreOrgErr {
        AlreadyExists,
        Db(laravel::Error),
    }

    impl From<laravel::Error> for StoreOrgErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let user_id = user.id;
    let org_name = form.name;
    let org_type = form.org_type;
    let faculty = form.faculty;
    let campus_location = form.campus_location;
    let description = form.description;
    let contact_info = form.contact_info;

    let res = with_write_tx::<(), StoreOrgErr, _, _>(|| {
        let org_name = org_name.clone();
        let slug = slug.clone();
        let description = description.clone();
        let contact_info = contact_info.clone();
        async move {
            if db::table("organizers")
                .filter(col("user_id").eq(user_id))
                .exists()
                .await?
            {
                return Err(StoreOrgErr::AlreadyExists);
            }

            // Nested db::transaction uses a savepoint so a slug collision does not abort PostgreSQL's outer tx.
            let attempt = db::transaction(async |_| {
                create!(Organizer {
                    user_id,
                    name: &org_name,
                    slug: &slug,
                    org_type,
                    faculty,
                    campus_location,
                    description: &description,
                    contact_info: &contact_info,
                    status: OrganizerStatus::Pending,
                })
                .await
            })
            .await;

            let organizer = match attempt {
                Ok(org) => org,
                Err(err) if db::is_unique_violation(&err) => {
                    if db::table("organizers")
                        .filter(col("user_id").eq(user_id))
                        .exists()
                        .await?
                    {
                        return Err(StoreOrgErr::AlreadyExists);
                    }

                    let fallback_slug = format!("{slug}-{}", laravel::str::random(6).to_ascii_lowercase());
                    match db::transaction(async |_| {
                        create!(Organizer {
                            user_id,
                            name: org_name,
                            slug: fallback_slug,
                            org_type,
                            faculty,
                            campus_location,
                            description,
                            contact_info,
                            status: OrganizerStatus::Pending,
                        })
                        .await
                    })
                    .await
                    {
                        Ok(org) => org,
                        Err(retry_err) if db::is_unique_violation(&retry_err) => {
                            return Err(StoreOrgErr::AlreadyExists);
                        }
                        Err(retry_err) => return Err(StoreOrgErr::Db(retry_err)),
                    }
                }
                Err(err) => return Err(StoreOrgErr::Db(err)),
            };

            create!(OrganizerMember {
                organizer_id: organizer.id,
                user_id,
                role: OrganizerMemberRole::Owner,
                invited_by: None::<i64>,
            })
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {}
        Err(StoreOrgErr::AlreadyExists) => {
            laravel::validation::invalid!(name => "Akun ini sudah memiliki pengajuan atau organisasi terdaftar.");
        }
        Err(StoreOrgErr::Db(err)) => return Err(err),
    }

    inertia::flash(
        "toast",
        "Pengajuan organizer berhasil dikirim dan sedang menunggu peninjauan admin.",
    )?;

    Ok(Redirect::to("/organizer/apply"))
}

/// Resubmits a rejected organizer application, resetting status to pending and clearing review metadata.
pub async fn resubmit(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<OrganizerApplicationInput>,
) -> laravel::Result<Redirect> {
    let Some(mut organizer) = Organizer::first_where(Organizer::user_id.eq(user.id)).await? else {
        laravel::abort!(404, "Pengajuan organizer tidak ditemukan.");
    };

    if organizer.status != OrganizerStatus::Rejected {
        laravel::validation::invalid!(
            status => "Pengajuan ulang hanya dapat dilakukan jika pengajuan sebelumnya ditolak."
        );
    }

    let slug = if organizer.name == form.name {
        organizer.slug.clone()
    } else {
        generate_unique_slug(&form.name, Some(organizer.id)).await?
    };

    update!(organizer {
        name: form.name,
        slug,
        org_type: form.org_type,
        faculty: form.faculty,
        campus_location: form.campus_location,
        description: form.description,
        contact_info: form.contact_info,
        status: OrganizerStatus::Pending,
        rejection_reason: None::<String>,
        reviewed_by: None::<i64>,
        reviewed_at: None::<Timestamp>,
    })
    .await?;

    inertia::flash(
        "toast",
        "Pengajuan ulang organizer berhasil dikirim dan menunggu peninjauan admin.",
    )?;

    Ok(Redirect::to("/organizer/apply"))
}
