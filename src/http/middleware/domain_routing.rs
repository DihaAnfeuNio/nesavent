use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::config::app_domains::AppDomainsConfig;
use crate::models::User;

/// Isolates `/organizer*` and `/admin*` onto `DASHBOARD_DOMAIN` when subdomain split is enabled.
#[middleware]
pub async fn domain_routing(request: Request, next: Next) -> laravel::Result<Response> {
    let domains = AppDomainsConfig::resolve(&laravel::config());
    if !domains.is_subdomain_split {
        return Ok(next.run(request).await);
    }

    let on_dashboard = domains.is_dashboard_request(request.header("host"));
    let path = request.uri().path();
    let path_and_query = request.uri().path_and_query().map_or("/", |pq| pq.as_str());

    if is_shared_path(path) {
        let response = next.run(request).await;
        return Ok(if on_dashboard { with_noindex(response) } else { response });
    }

    if !on_dashboard {
        if is_dashboard_path(path) {
            let target = format!("{}{}", domains.dashboard_origin, path_and_query);
            return cross_host_redirect(&request, &target);
        }
        return Ok(next.run(request).await);
    }

    if path == "/" {
        let user = request.user::<User>().await.ok().flatten();
        let target = if user.as_ref().is_some_and(User::is_admin) {
            "/admin"
        } else {
            "/organizer"
        };
        return Ok(with_noindex(Redirect::to(target).into_response()));
    }

    if is_public_catalog_path(path) {
        let target = format!("{}{}", domains.public_origin, path_and_query);
        return Ok(with_noindex(cross_host_redirect(&request, &target)?));
    }

    Ok(with_noindex(next.run(request).await))
}

fn cross_host_redirect(request: &Request, target: &str) -> laravel::Result<Response> {
    if request.header("x-inertia").is_some() {
        return Ok(StatusCode::CONFLICT
            .with_header("x-inertia-location", target)
            .into_response());
    }

    let redirect = if matches!(*request.method(), Method::GET | Method::HEAD) {
        Redirect::to(target)
    } else {
        Redirect::to(target).status(StatusCode::TEMPORARY_REDIRECT)
    };

    Ok(redirect.into_response())
}

fn with_noindex(response: Response) -> Response {
    response.with_header("x-robots-tag", "noindex, nofollow")
}

fn matches_prefix(path: &str, prefix: &str) -> bool {
    path == prefix || path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/'))
}

fn is_dashboard_path(path: &str) -> bool {
    matches_prefix(path, "/organizer") || matches_prefix(path, "/admin")
}

fn is_public_catalog_path(path: &str) -> bool {
    matches_prefix(path, "/events")
        || matches_prefix(path, "/calendar")
        || matches_prefix(path, "/organizers")
        || matches_prefix(path, "/certificates")
        || matches_prefix(path, "/saved")
        || matches_prefix(path, "/buat-event")
        || matches_prefix(path, "/bantuan")
        || matches_prefix(path, "/tentang")
        || matches_prefix(path, "/privacy")
        || matches_prefix(path, "/terms")
        || path == "/robots.txt"
        || path == "/sitemap.xml"
}

fn is_shared_path(path: &str) -> bool {
    path == "/login"
        || path == "/logout"
        || path == "/up"
        || path == "/email/verification-notification"
        || matches_prefix(path, "/auth/google")
        || matches_prefix(path, "/email/verify")
        || matches_prefix(path, "/profile/unesa")
        || matches_prefix(path, "/broadcasting")
        || matches_prefix(path, "/storage")
        || matches_prefix(path, "/build")
        || matches_prefix(path, "/assets")
}
