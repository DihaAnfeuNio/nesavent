use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, organizer_application, profile, welcome};
use crate::http::middleware::require_admin;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/profile/unesa", profile::edit);
        route.patch("/profile/unesa", profile::update);

        route.get("/organizer/apply", organizer_application::show);
        route.post("/organizer/apply", organizer_application::store);
        route.patch("/organizer/apply", organizer_application::resubmit);

        route.middleware(require_admin).group(|route| {
            route.get("/admin", admin::dashboard);
            route.post("/admin/organizers/{organizer}/approve", admin::approve);
            route.post("/admin/organizers/{organizer}/reject", admin::reject);
            route.post("/admin/organizers/{organizer}/suspend", admin::suspend);
            route.post("/admin/organizers/{organizer}/unsuspend", admin::unsuspend);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
