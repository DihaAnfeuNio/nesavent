use std::collections::HashSet;

use laravel::auth::{Access, policy};
use laravel::model::create;

use crate::domain::unesa::{OrganizerMemberRole, OrganizerStatus};
use crate::models::{Event, Organizer, OrganizerMember, User};

#[derive(Clone, Debug)]
pub struct OrganizerMembership {
    pub organizer: Organizer,
    pub role: OrganizerMemberRole,
}

/// Resolves the active user's primary organizer membership deterministically.
/// Prioritizes approved over suspended/pending/rejected, then higher role (Owner > Manager > ScannerStaff),
/// and falls back to `organizers.user_id` as Owner for factory-created records.
pub async fn resolve_user_organizer_membership(user_id: i64) -> laravel::Result<Option<OrganizerMembership>> {
    let memberships = OrganizerMember::query()
        .with(OrganizerMember::organizer)
        .filter(OrganizerMember::user_id.eq(user_id))
        .order_by(OrganizerMember::id.asc())
        .get()
        .await?;

    let owned_org = Organizer::first_where(Organizer::user_id.eq(user_id)).await?;

    let mut candidates: Vec<(u8, u8, i64, Organizer, OrganizerMemberRole)> = Vec::new();
    let mut seen_org_ids = HashSet::new();

    for member in memberships {
        let org = (*member.organizer).clone();
        seen_org_ids.insert(org.id);
        candidates.push((
            organizer_status_rank(org.status),
            member_role_rank(member.role),
            member.id,
            org,
            member.role,
        ));
    }

    if let Some(org) = owned_org
        && !seen_org_ids.contains(&org.id)
    {
        candidates.push((
            organizer_status_rank(org.status),
            member_role_rank(OrganizerMemberRole::Owner),
            0,
            org,
            OrganizerMemberRole::Owner,
        ));
    }

    candidates.sort_by_key(|(status_rank, role_rank, member_id, _, _)| (*status_rank, *role_rank, *member_id));

    Ok(candidates
        .into_iter()
        .next()
        .map(|(_, _, _, organizer, role)| OrganizerMembership { organizer, role }))
}

/// Resolves a user's specific role within a given organizer (checking `organizer_members` and factory owner fallback).
pub async fn resolve_user_role_for_organizer(
    user_id: i64,
    organizer: &Organizer,
) -> laravel::Result<Option<OrganizerMemberRole>> {
    if let Some(member) = OrganizerMember::first_where(
        OrganizerMember::organizer_id.eq(organizer.id) & OrganizerMember::user_id.eq(user_id),
    )
    .await?
    {
        return Ok(Some(member.role));
    }

    if organizer.user_id == user_id {
        return Ok(Some(OrganizerMemberRole::Owner));
    }

    Ok(None)
}

/// Ensures an `Owner` row exists in `organizer_members` for an organizer's owner user.
pub async fn ensure_owner_membership(organizer: &Organizer) -> laravel::Result<OrganizerMember> {
    OrganizerMember::first_or_create(
        OrganizerMember::organizer_id.eq(organizer.id) & OrganizerMember::user_id.eq(organizer.user_id),
        create!(OrganizerMember {
            role: OrganizerMemberRole::Owner,
            invited_by: None::<i64>,
            ..
        }),
    )
    .await
}

const fn organizer_status_rank(status: OrganizerStatus) -> u8 {
    match status {
        OrganizerStatus::Approved => 0,
        OrganizerStatus::Suspended => 1,
        OrganizerStatus::Pending => 2,
        OrganizerStatus::Rejected => 3,
    }
}

const fn member_role_rank(role: OrganizerMemberRole) -> u8 {
    match role {
        OrganizerMemberRole::Owner => 0,
        OrganizerMemberRole::Manager => 1,
        OrganizerMemberRole::ScannerStaff => 2,
    }
}

pub struct EventPolicy;

#[policy]
impl EventPolicy {
    /// Allows any active member (Owner, Manager, ScannerStaff) of the event's organizer (Approved or Suspended) to view.
    pub async fn view(user: &User, organizer: &Organizer, event: &Event) -> laravel::Result<Access> {
        let role = resolve_user_role_for_organizer(user.id, organizer).await?;
        if role.is_some_and(|r| can_view_organizer_event_with_role(r, organizer, event)) {
            Ok(Access::allow())
        } else {
            Ok(Access::deny("Anda tidak memiliki akses ke event organizer ini."))
        }
    }

    /// Allows only Owner or Manager of an Approved organizer to mutate events or ticket tiers.
    pub async fn mutate(user: &User, organizer: &Organizer, event: &Event) -> laravel::Result<Access> {
        let role = resolve_user_role_for_organizer(user.id, organizer).await?;
        if role.is_some_and(|r| can_mutate_organizer_event_with_role(r, organizer, event)) {
            Ok(Access::allow())
        } else if role.is_some_and(OrganizerMemberRole::can_manage_events)
            && event.organizer_id == organizer.id
            && organizer.status == OrganizerStatus::Suspended
        {
            Ok(Access::deny("Akun organizer sedang ditangguhkan (mode baca saja)."))
        } else {
            Ok(Access::deny("Anda tidak memiliki izin untuk mengubah event ini."))
        }
    }

    /// Allows Owner, Manager, or ScannerStaff of an Approved organizer to operate event check-in.
    pub async fn scan(user: &User, organizer: &Organizer, event: &Event) -> laravel::Result<Access> {
        let role = resolve_user_role_for_organizer(user.id, organizer).await?;
        if role.is_some_and(|r| can_scan_organizer_event_with_role(r, organizer, event)) {
            Ok(Access::allow())
        } else if role.is_some() && event.organizer_id == organizer.id && organizer.status == OrganizerStatus::Suspended
        {
            Ok(Access::deny("Akun organizer sedang ditangguhkan (mode baca saja)."))
        } else {
            Ok(Access::deny("Anda tidak memiliki izin check-in untuk event ini."))
        }
    }
}

/// Returns true if `role` can view `event` belonging to `organizer`.
pub fn can_view_organizer_event_with_role(_role: OrganizerMemberRole, organizer: &Organizer, event: &Event) -> bool {
    event.organizer_id == organizer.id
}

/// Returns true if `role` can mutate `event` belonging to an Approved `organizer`.
pub fn can_mutate_organizer_event_with_role(role: OrganizerMemberRole, organizer: &Organizer, event: &Event) -> bool {
    role.can_manage_events() && organizer.status == OrganizerStatus::Approved && event.organizer_id == organizer.id
}

/// Returns true if `role` can access or perform check-in on `event` belonging to an Approved `organizer`.
pub fn can_scan_organizer_event_with_role(role: OrganizerMemberRole, organizer: &Organizer, event: &Event) -> bool {
    role.can_scan_checkin() && organizer.status == OrganizerStatus::Approved && event.organizer_id == organizer.id
}

/// Returns true if `role` (Owner or Manager) can export attendees for an Approved or Suspended organizer's event.
pub fn can_export_organizer_attendees_with_role(
    role: OrganizerMemberRole,
    organizer: &Organizer,
    event: &Event,
) -> bool {
    role.can_manage_events()
        && matches!(organizer.status, OrganizerStatus::Approved | OrganizerStatus::Suspended)
        && event.organizer_id == organizer.id
}

/// Returns true if `role` can create events for an Approved `organizer`.
pub fn can_create_organizer_event_with_role(role: OrganizerMemberRole, organizer: &Organizer) -> bool {
    role.can_manage_events() && organizer.status == OrganizerStatus::Approved
}

/// Returns true if `role` (Owner) can view the organizer team page.
pub fn can_view_organizer_team_with_role(role: OrganizerMemberRole, organizer: &Organizer) -> bool {
    role.can_manage_team() && matches!(organizer.status, OrganizerStatus::Approved | OrganizerStatus::Suspended)
}

/// Returns true if `role` (Owner) can mutate team membership on an Approved `organizer`.
pub fn can_manage_organizer_team_with_role(role: OrganizerMemberRole, organizer: &Organizer) -> bool {
    role.can_manage_team() && organizer.status == OrganizerStatus::Approved
}
