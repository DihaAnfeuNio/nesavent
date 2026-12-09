mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::policies::AdminPolicy;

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
