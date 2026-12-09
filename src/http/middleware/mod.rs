mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::{Event, Organizer, User};
use crate::policies::{AdminPolicy, can_create_organizer_event, can_mutate_organizer_event, can_view_organizer_event};

pub use handle_inertia_requests::{AuthOrganizerProp, AuthUserProp, HandleInertiaRequests};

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

/// Ensures the authenticated user owns an Approved organizer before creating events.
#[middleware]
pub async fn require_approved_organizer(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(organizer) = Organizer::first_where(Organizer::user_id.eq(user.id)).await? else {
        return Err(laravel::abort(403));
    };
    laravel::abort_unless(can_create_organizer_event(&user, &organizer), 403)?;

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

/// Ensures the authenticated user owns the organizer event targeted by `/organizer/events/{slug}` (view).
#[middleware]
pub async fn require_organizer_event_viewer(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(organizer) = Organizer::first_where(Organizer::user_id.eq(user.id)).await? else {
        return Err(laravel::abort(403));
    };
    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::first_where(Event::slug.eq(slug)).await?
    {
        laravel::abort_unless(can_view_organizer_event(&user, &organizer, &event), 403)?;
    }

    Ok(next.run(request).await)
}

/// Ensures the authenticated user owns an Approved organizer and the targeted event before validation runs.
#[middleware]
pub async fn require_organizer_event_mutator(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(401));
    };
    let Some(organizer) = Organizer::first_where(Organizer::user_id.eq(user.id)).await? else {
        return Err(laravel::abort(403));
    };
    laravel::abort_unless(can_create_organizer_event(&user, &organizer), 403)?;

    if let Some(slug) = extract_organizer_event_slug(request.uri().path())
        && let Some(event) = Event::first_where(Event::slug.eq(slug)).await?
    {
        laravel::abort_unless(can_mutate_organizer_event(&user, &organizer, &event), 403)?;
    }

    Ok(next.run(request).await)
}
