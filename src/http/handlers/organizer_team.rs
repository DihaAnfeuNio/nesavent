use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::domain::unesa::{OrganizerMemberRole, OrganizerStatus, SelectOption};
use crate::models::{Organizer, OrganizerMember, User};
use crate::policies::{
    can_manage_organizer_team_with_role, can_view_organizer_team_with_role, ensure_owner_membership,
    resolve_user_organizer_membership,
};
use crate::services::audit;

#[laravel::input]
#[validate(authenticated)]
pub struct InviteTeamMemberInput {
    #[transform(lowercase)]
    #[validate(
        required.message("Email anggota wajib diisi."),
        email.message("Format email anggota tidak valid."),
        max_length(255).message("Email maksimal 255 karakter.")
    )]
    pub email: String,
    #[validate(invalid = "Peran anggota tidak valid.")]
    pub role: OrganizerMemberRole,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTeamMemberInput {
    #[validate(invalid = "Peran anggota tidak valid.")]
    pub role: OrganizerMemberRole,
}

fn assignable_role_options() -> Vec<SelectOption> {
    vec![
        OrganizerMemberRole::Manager.to_option(),
        OrganizerMemberRole::ScannerStaff.to_option(),
    ]
}

async fn require_owner_for_view(user: &User) -> laravel::Result<Organizer> {
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        laravel::abort!(403, "Anda tidak memiliki akses ke pengelolaan tim organizer.");
    };
    laravel::abort_unless(
        can_view_organizer_team_with_role(membership.role, &membership.organizer),
        403,
    )?;
    Ok(membership.organizer)
}

async fn require_owner_for_mutation(user: &User) -> laravel::Result<Organizer> {
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        laravel::abort!(403, "Anda tidak memiliki akses untuk mengubah tim organizer.");
    };
    laravel::abort_unless(
        can_manage_organizer_team_with_role(membership.role, &membership.organizer),
        403,
    )?;
    Ok(membership.organizer)
}

/// Renders the organizer team management console (`GET /organizer/team`).
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizer = require_owner_for_view(&user).await?;
    ensure_owner_membership(&organizer).await?;

    let members = OrganizerMember::query()
        .with((OrganizerMember::user, OrganizerMember::inviter))
        .filter(OrganizerMember::organizer_id.eq(organizer.id))
        .in_order_of(
            OrganizerMember::role,
            [
                OrganizerMemberRole::Owner,
                OrganizerMemberRole::Manager,
                OrganizerMemberRole::ScannerStaff,
            ],
        )
        .order_by(OrganizerMember::id.asc())
        .get()
        .await?;

    let is_suspended = organizer.status == OrganizerStatus::Suspended;

    Ok(inertia::render(
        "Organizer/Team",
        props! {
            organizer,
            members,
            is_suspended,
            assignable_roles => assignable_role_options(),
        },
    ))
}

/// Invites a registered Nesavent user to the organizer team (`POST /organizer/team`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<InviteTeamMemberInput>,
) -> laravel::Result<Redirect> {
    let organizer = require_owner_for_mutation(&user).await?;
    ensure_owner_membership(&organizer).await?;
    let (form, request) = input.into_parts();

    if form.role == OrganizerMemberRole::Owner {
        laravel::validation::invalid!(
            role => "Peran yang dapat diundang hanya Manajer Event atau Petugas Check-in."
        );
    }

    let email = form.email.trim().to_ascii_lowercase();
    let Some(target_user) = User::first_where(User::email.eq(&email)).await? else {
        laravel::validation::invalid!(
            email => "Akun pengguna dengan email tersebut belum terdaftar di Nesavent."
        );
    };

    if target_user.id == organizer.user_id
        || OrganizerMember::query()
            .filter(OrganizerMember::organizer_id.eq(organizer.id) & OrganizerMember::user_id.eq(target_user.id))
            .exists()
            .await?
    {
        laravel::validation::invalid!(email => "Pengguna ini sudah tergabung dalam tim organizer.");
    }

    let created = match create!(OrganizerMember {
        organizer_id: organizer.id,
        user_id: target_user.id,
        role: form.role,
        invited_by: Some(user.id),
    })
    .await
    {
        Ok(member) => member,
        Err(err) if db::is_unique_violation(&err) => {
            laravel::validation::invalid!(email => "Pengguna ini sudah tergabung dalam tim organizer.");
        }
        Err(err) => return Err(err),
    };

    audit::record(
        Some(user.id),
        "organizer_team.invite",
        "organizer_member",
        created.id,
        serde_json::json!({
            "organizer_id": organizer.id,
            "member_user_id": target_user.id,
            "member_email": target_user.email,
            "role": form.role.as_str(),
        }),
        Some(&request.ip().to_string()),
    )
    .await?;

    inertia::flash("toast", "Anggota tim panitia berhasil ditambahkan.")?;
    Ok(Redirect::to("/organizer/team"))
}

/// Updates an existing team member's role (`PATCH /organizer/team/{member}`).
pub async fn update_member(
    Authenticated(user): Authenticated<User>,
    Params(member_id): Params<i64>,
    input: ValidRequest<UpdateTeamMemberInput>,
) -> laravel::Result<Redirect> {
    let organizer = require_owner_for_mutation(&user).await?;
    let (form, request) = input.into_parts();

    let mut member = OrganizerMember::find_or_fail(member_id).await?;
    laravel::abort_unless(member.organizer_id == organizer.id, 403)?;

    if member.role == OrganizerMemberRole::Owner || member.user_id == organizer.user_id {
        laravel::validation::invalid!(role => "Peran pemilik utama organizer tidak dapat diubah.");
    }

    if form.role == OrganizerMemberRole::Owner {
        laravel::validation::invalid!(
            role => "Peran hanya dapat diubah menjadi Manajer Event atau Petugas Check-in."
        );
    }

    let previous_role = member.role;
    update!(member { role: form.role }).await?;

    if previous_role != form.role {
        audit::record(
            Some(user.id),
            "organizer_team.role_update",
            "organizer_member",
            member.id,
            serde_json::json!({
                "organizer_id": organizer.id,
                "member_user_id": member.user_id,
                "previous_role": previous_role.as_str(),
                "new_role": form.role.as_str(),
            }),
            Some(&request.ip().to_string()),
        )
        .await?;
    }

    inertia::flash("toast", "Peran anggota tim berhasil diperbarui.")?;
    Ok(Redirect::to("/organizer/team"))
}

/// Removes a non-owner member from the organizer team (`DELETE /organizer/team/{member}`).
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(member_id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    let organizer = require_owner_for_mutation(&user).await?;

    let member = OrganizerMember::find_or_fail(member_id).await?;
    laravel::abort_unless(member.organizer_id == organizer.id, 403)?;

    if member.role == OrganizerMemberRole::Owner || member.user_id == organizer.user_id {
        laravel::validation::invalid!(member => "Pemilik utama organizer tidak dapat dihapus dari tim.");
    }

    let removed_id = member.id;
    let removed_user_id = member.user_id;
    let removed_role = member.role;

    member.delete().await?;

    audit::record(
        Some(user.id),
        "organizer_team.remove",
        "organizer_member",
        removed_id,
        serde_json::json!({
            "organizer_id": organizer.id,
            "member_user_id": removed_user_id,
            "role": removed_role.as_str(),
        }),
        Some(&request.ip().to_string()),
    )
    .await?;

    inertia::flash("toast", "Anggota tim panitia berhasil dihapus.")?;
    Ok(Redirect::to("/organizer/team"))
}
