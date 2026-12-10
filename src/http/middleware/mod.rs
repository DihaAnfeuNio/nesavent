#[path = "domain_routing.rs"]
mod domain_routing_impl;
mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::domain::unesa::OrganizerStatus;
use crate::models::{Event, OrganizerMember, User};
use crate::policies::{
    AdminPolicy, can_create_organizer_event_with_role, can_export_organizer_attendees_with_role,
    can_manage_organizer_team_with_role, can_mutate_organizer_event_with_role, can_scan_organizer_event_with_role,
    can_view_organizer_event_with_role, can_view_organizer_team_with_role, resolve_user_organizer_membership,
    resolve_user_role_for_organizer,
};

pub use domain_routing_impl::domain_routing;
pub use handle_inertia_requests::{AuthOrganizerProp, AuthUserProp, HandleInertiaRequests, SharedDomainsProp};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Authorizes platform admin access before route model binding or validation runs.
#[middleware]
pub async fn require_admin(request: Request, next: Next) -> laravel::Result<Response> {
    request.authorize(AdminPolicy::access, ()).await?;
    Ok(next.run(request).await)
}

/// Ensures the authenticated user belongs to an Approved organizer with event creation permissions.
#[middleware]
pub async fn require_approved_organizer(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };
    laravel::abort_unless(
        can_create_organizer_event_with_role(membership.role, &membership.organizer),
        403,
    )?;

    Ok(next.run(request).await)
}

fn extract_organizer_event_slug(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/organizer/events/")?;
    let slug = rest.split('/').next()?;
    if slug.is_empty() || slug == "create" {
        None
    } else {
        Some(slug)
    }
}

fn extract_organizer_team_member_id(path: &str) -> Option<i64> {
    let rest = path.strip_prefix("/organizer/team/")?;
    rest.split('/').next()?.parse::<i64>().ok()
}

/// Ensures the authenticated user is a member of the organizer owning `/organizer/events/{slug}` (view).
#[middleware]
pub async fn require_organizer_event_viewer(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(_membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };
    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::query()
            .with(Event::organizer)
            .filter(Event::slug.eq(slug))
            .first()
            .await?
    {
        let role = resolve_user_role_for_organizer(user.id, &event.organizer).await?;
        laravel::abort_unless(
            role.is_some_and(|r| can_view_organizer_event_with_role(r, &event.organizer, &event)),
            403,
        )?;
    }

    Ok(next.run(request).await)
}

/// Ensures the authenticated user is Owner or Manager of an Approved or Suspended organizer owning the targeted event.
#[middleware]
pub async fn require_organizer_event_exporter(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };

    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::query()
            .with(Event::organizer)
            .filter(Event::slug.eq(slug))
            .first()
            .await?
    {
        let role = resolve_user_role_for_organizer(user.id, &event.organizer).await?;
        laravel::abort_unless(
            role.is_some_and(|r| can_export_organizer_attendees_with_role(r, &event.organizer, &event)),
            403,
        )?;
    } else {
        laravel::abort_unless(
            membership.role.can_manage_events()
                && matches!(
                    membership.organizer.status,
                    OrganizerStatus::Approved | OrganizerStatus::Suspended
                ),
            403,
        )?;
    }

    Ok(next.run(request).await)
}

/// Ensures the authenticated user is Owner or Manager of an Approved organizer owning the targeted event.
#[middleware]
pub async fn require_organizer_event_mutator(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };

    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::query()
            .with(Event::organizer)
            .filter(Event::slug.eq(slug))
            .first()
            .await?
    {
        let role = resolve_user_role_for_organizer(user.id, &event.organizer).await?;
        laravel::abort_unless(
            role.is_some_and(|r| can_mutate_organizer_event_with_role(r, &event.organizer, &event)),
            403,
        )?;
    } else {
        laravel::abort_unless(
            can_create_organizer_event_with_role(membership.role, &membership.organizer),
            403,
        )?;
    }

    Ok(next.run(request).await)
}

/// Ensures the authenticated user is Owner, Manager, or ScannerStaff of an Approved organizer owning the targeted event.
#[middleware]
pub async fn require_organizer_event_scanner(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };

    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::query()
            .with(Event::organizer)
            .filter(Event::slug.eq(slug))
            .first()
            .await?
    {
        let role = resolve_user_role_for_organizer(user.id, &event.organizer).await?;
        laravel::abort_unless(
            role.is_some_and(|r| can_scan_organizer_event_with_role(r, &event.organizer, &event)),
            403,
        )?;
    } else {
        laravel::abort_unless(
            membership.role.can_scan_checkin() && membership.organizer.status == OrganizerStatus::Approved,
            403,
        )?;
    }

    Ok(next.run(request).await)
}

/// Ensures the authenticated user is the Owner of an Approved or Suspended organizer to view team management.
#[middleware]
pub async fn require_organizer_team_viewer(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };
    laravel::abort_unless(
        can_view_organizer_team_with_role(membership.role, &membership.organizer),
        403,
    )?;

    Ok(next.run(request).await)
}

/// Ensures the authenticated user is the Owner of an Approved organizer before mutating team members.
#[middleware]
pub async fn require_organizer_team_mutator(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(membership) = resolve_user_organizer_membership(user.id).await? else {
        return Err(laravel::abort(403));
    };
    laravel::abort_unless(
        can_manage_organizer_team_with_role(membership.role, &membership.organizer),
        403,
    )?;

    if let Some(member_id) = extract_organizer_team_member_id(request.uri().path())
        && let Some(member) = OrganizerMember::find(member_id).await?
    {
        laravel::abort_unless(member.organizer_id == membership.organizer.id, 403)?;
    }

    Ok(next.run(request).await)
}
