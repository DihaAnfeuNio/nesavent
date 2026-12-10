use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::domain::unesa::{OrganizerMemberRole, OrganizerStatus, SelectOption};
use crate::models::{Organizer, OrganizerMember, User};
use crate::policies::{
    can_manage_organizer_team_with_role, can_view_organizer_team_with_role, ensure_owner_membership,
    resolve_user_organizer_membership,
};
use crate::services::audit;
use crate::services::db_tx::with_write_tx;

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

    if target_user.id == organizer.user_id {
        laravel::validation::invalid!(email => "Pengguna ini sudah tergabung dalam tim organizer.");
    }

    #[derive(Debug)]
    enum InviteErr {
        AlreadyMember,
        Db(laravel::Error),
    }

    impl From<laravel::Error> for InviteErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let organizer_id = organizer.id;
    let target_user_id = target_user.id;
    let target_email = target_user.email.clone();
    let actor_id = user.id;
    let role_str = form.role.as_str();
    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();

    let res = with_write_tx::<(), InviteErr, _, _>(|| {
        let target_email = target_email.clone();
        let ip = ip.clone();
        async move {
            if db::table("organizer_members")
                .filter(col("organizer_id").eq(organizer_id) & col("user_id").eq(target_user_id))
                .exists()
                .await?
            {
                return Err(InviteErr::AlreadyMember);
            }

            let created_id = match db::query!(
                "INSERT INTO organizer_members (organizer_id, user_id, role, invited_by, created_at, updated_at) \
                 VALUES ({organizer_id}, {target_user_id}, {role_str}, {actor_id}, {now}, {now}) \
                 RETURNING id"
            )
            .insert_returning_id()
            .await
            {
                Ok(Some(id)) => id,
                Ok(None) => return Err(laravel::abort(500).into()),
                Err(err) if db::is_unique_violation(&err) => return Err(InviteErr::AlreadyMember),
                Err(err) => return Err(InviteErr::Db(err)),
            };

            audit::record_in_tx(
                Some(actor_id),
                "organizer_team.invite",
                "organizer_member",
                created_id,
                serde_json::json!({
                    "organizer_id": organizer_id,
                    "member_user_id": target_user_id,
                    "member_email": target_email,
                    "role": role_str,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {}
        Err(InviteErr::AlreadyMember) => {
            laravel::validation::invalid!(email => "Pengguna ini sudah tergabung dalam tim organizer.");
        }
        Err(InviteErr::Db(err)) => return Err(err),
    }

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

    if form.role == OrganizerMemberRole::Owner {
        laravel::validation::invalid!(
            role => "Peran hanya dapat diubah menjadi Manajer Event atau Petugas Check-in."
        );
    }

    #[derive(Debug)]
    enum UpdateErr {
        NotFound,
        Forbidden,
        OwnerProtected,
        Db(laravel::Error),
    }

    impl From<laravel::Error> for UpdateErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let organizer_id = organizer.id;
    let organizer_user_id = organizer.user_id;
    let actor_id = user.id;
    let new_role_str = form.role.as_str();
    let ip = request.ip().to_string();
    let now = laravel::now().timestamp();

    let res = with_write_tx::<(), UpdateErr, _, _>(|| {
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct MemberRow {
                organizer_id: i64,
                user_id: i64,
                role: String,
            }

            let row: Option<MemberRow> = db::table("organizer_members")
                .select(["organizer_id", "user_id", "role"])
                .filter(col("id").eq(member_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(row) = row else {
                return Err(UpdateErr::NotFound);
            };
            if row.organizer_id != organizer_id {
                return Err(UpdateErr::Forbidden);
            }
            if row.role == OrganizerMemberRole::Owner.as_str() || row.user_id == organizer_user_id {
                return Err(UpdateErr::OwnerProtected);
            }

            let updated = db::query!(
                "UPDATE organizer_members SET role = {new_role_str}, updated_at = {now} \
                 WHERE id = {member_id} AND organizer_id = {organizer_id}"
            )
            .update()
            .await?;

            if updated != 1 {
                return Err(UpdateErr::NotFound);
            }

            if row.role != new_role_str {
                audit::record_in_tx(
                    Some(actor_id),
                    "organizer_team.role_update",
                    "organizer_member",
                    member_id,
                    serde_json::json!({
                        "organizer_id": organizer_id,
                        "member_user_id": row.user_id,
                        "previous_role": row.role,
                        "new_role": new_role_str,
                    }),
                    Some(&ip),
                )
                .await?;
            }

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {}
        Err(UpdateErr::NotFound) => return Err(laravel::abort(404)),
        Err(UpdateErr::Forbidden) => return Err(laravel::abort(403)),
        Err(UpdateErr::OwnerProtected) => {
            laravel::validation::invalid!(role => "Peran pemilik utama organizer tidak dapat diubah.");
        }
        Err(UpdateErr::Db(err)) => return Err(err),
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

    #[derive(Debug)]
    enum DestroyErr {
        NotFound,
        Forbidden,
        OwnerProtected,
        Db(laravel::Error),
    }

    impl From<laravel::Error> for DestroyErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let organizer_id = organizer.id;
    let organizer_user_id = organizer.user_id;
    let actor_id = user.id;
    let ip = request.ip().to_string();

    let res = with_write_tx::<(), DestroyErr, _, _>(|| {
        let ip = ip.clone();
        async move {
            #[derive(db::FromRow)]
            struct MemberRow {
                organizer_id: i64,
                user_id: i64,
                role: String,
            }

            let row: Option<MemberRow> = db::table("organizer_members")
                .select(["organizer_id", "user_id", "role"])
                .filter(col("id").eq(member_id))
                .lock_for_update()
                .first()
                .await?;

            let Some(row) = row else {
                return Err(DestroyErr::NotFound);
            };
            if row.organizer_id != organizer_id {
                return Err(DestroyErr::Forbidden);
            }
            if row.role == OrganizerMemberRole::Owner.as_str() || row.user_id == organizer_user_id {
                return Err(DestroyErr::OwnerProtected);
            }

            let deleted =
                db::query!("DELETE FROM organizer_members WHERE id = {member_id} AND organizer_id = {organizer_id}")
                    .delete()
                    .await?;

            if deleted != 1 {
                return Err(DestroyErr::NotFound);
            }

            audit::record_in_tx(
                Some(actor_id),
                "organizer_team.remove",
                "organizer_member",
                member_id,
                serde_json::json!({
                    "organizer_id": organizer_id,
                    "member_user_id": row.user_id,
                    "role": row.role,
                }),
                Some(&ip),
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {}
        Err(DestroyErr::NotFound) => return Err(laravel::abort(404)),
        Err(DestroyErr::Forbidden) => return Err(laravel::abort(403)),
        Err(DestroyErr::OwnerProtected) => {
            laravel::validation::invalid!(member => "Pemilik utama organizer tidak dapat dihapus dari tim.");
        }
        Err(DestroyErr::Db(err)) => return Err(err),
    }

    inertia::flash("toast", "Anggota tim panitia berhasil dihapus.")?;
    Ok(Redirect::to("/organizer/team"))
}
