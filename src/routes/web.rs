use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    admin, auth, bookmarks, certificates, checkin, checkout, events, feedback, my_tickets, organizer_application,
    organizer_approvals, organizer_events, organizer_finance, organizer_follows, organizer_profile, organizer_team,
    organizers, pages, profile, promo_codes, seo, verification, waitlist,
};
use crate::http::middleware::{
    require_admin, require_approved_organizer, require_organizer_event_exporter, require_organizer_event_mutator,
    require_organizer_event_scanner, require_organizer_event_viewer, require_organizer_team_mutator,
    require_organizer_team_viewer,
};

pub fn routes(route: &mut Router) {
    route.get("/", events::home);
    route.get("/events", events::index);
    route.get("/events/{event}", events::show);
    route.get("/events/{event}/calendar.ics", events::calendar_ics);
    route.get("/calendar", events::calendar);
    route.get("/organizers", organizers::index);
    route.get("/organizers/{organizer:slug}", organizers::show);
    route.get("/certificates", certificates::index);
    route.get("/certificates/{certificate}", certificates::verify);
    route.get("/buat-event", pages::for_organizers);
    route.get("/bantuan", pages::help);
    route.get("/tentang", pages::about);
    route.get("/privacy", pages::privacy);
    route.get("/terms", pages::terms);
    route.get("/robots.txt", seo::robots);
    route.get("/sitemap.xml", seo::sitemap);
    route.get("/storage/posters/{filename}", organizer_events::serve_poster);
    route.get("/storage/organizers/{filename}", organizer_profile::serve_logo);
    route.get(
        "/storage/certificates/{filename}",
        organizer_events::serve_certificate_bg,
    );

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route
            .get("/auth/google/redirect", auth::google_redirect)
            .middleware(Throttle::per_minute(20).bucket("auth-google-redirect"));
        route
            .get("/auth/google/callback", auth::google_callback)
            .middleware(Throttle::per_minute(20).bucket("auth-google-callback"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/email/verify", verification::notice);
        route
            .post("/email/verification-notification", verification::resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/email/verify/{id}/{hash}", verification::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route.get("/tickets", my_tickets::index);
        route.patch("/tickets/{ticket}/attendee", my_tickets::update_attendee);
        route
            .post("/tickets/{ticket}/transfer", my_tickets::transfer)
            .middleware(Throttle::per_minute(10).bucket("ticket-transfer"));
        route.get("/orders/{order}/receipt.pdf", my_tickets::download_receipt);
        route
            .post("/orders/{order}/refund", my_tickets::request_refund)
            .middleware(Throttle::per_minute(5).bucket("order-refund"));
        route.post("/organizers/{organizer:slug}/follow", organizer_follows::toggle);
        route.get("/saved", bookmarks::index);
        route.post("/events/{event}/bookmark", bookmarks::toggle);
        route.post("/tickets/{ticket}/feedback", feedback::store);
        route.get("/tickets/{ticket}/certificate.pdf", certificates::download);
        route
            .post("/events/{event}/checkout", checkout::store)
            .middleware(Throttle::per_minute(10).bucket("checkout"));
        route.post("/events/{event}/tiers/{ticket_tier}/waitlist", waitlist::store);
        route.get("/orders/{order}/pay", checkout::show_pay);
        route.post("/orders/{order}/pay/verify", checkout::verify_payment);
        route.post("/orders/{order}/pay/simulate", checkout::simulate_pay);
        route.post("/orders/{order}/cancel", checkout::cancel);

        route.get("/profile/unesa", profile::edit);
        route.patch("/profile/unesa", profile::update);

        route.get("/organizer/apply", organizer_application::show);
        route.post("/organizer/apply", organizer_application::store);
        route.patch("/organizer/apply", organizer_application::resubmit);

        route.get("/organizer", organizer_events::dashboard);
        route.middleware(require_organizer_team_viewer).group(|route| {
            route.get("/organizer/team", organizer_team::index);
        });
        route.middleware(require_organizer_team_mutator).group(|route| {
            route.get("/organizer/profile", organizer_profile::edit);
            route.patch("/organizer/profile", organizer_profile::update_profile);
            route.post("/organizer/team", organizer_team::store);
            route.patch("/organizer/team/{member}", organizer_team::update_member);
            route.delete("/organizer/team/{member}", organizer_team::destroy);
        });
        route.middleware(require_approved_organizer).group(|route| {
            route.get("/organizer/events/create", organizer_events::create_form);
            route.post("/organizer/events", organizer_events::store);
        });
        route.middleware(require_organizer_event_viewer).group(|route| {
            route.get("/organizer/events/{event}", organizer_events::show);
        });
        route.middleware(require_organizer_event_exporter).group(|route| {
            route.get(
                "/organizer/events/{event}/attendees/export",
                organizer_events::export_attendees,
            );
            route.get(
                "/organizer/events/{event}/feedbacks/export",
                organizer_events::export_feedbacks,
            );
        });
        route.middleware(require_organizer_event_mutator).group(|route| {
            route.get("/organizer/events/{event}/edit", organizer_events::edit_form);
            route.patch("/organizer/events/{event}", organizer_events::update_event);
            route.delete("/organizer/events/{event}", organizer_events::destroy);
            route.post("/organizer/events/{event}/status", organizer_events::update_status);
            route.post("/organizer/events/{event}/tiers", organizer_events::store_tier);
            route.patch(
                "/organizer/events/{event}/tiers/{ticket_tier}",
                organizer_events::update_tier,
            );
            route.delete(
                "/organizer/events/{event}/tiers/{ticket_tier}",
                organizer_events::destroy_tier,
            );
            route.post("/organizer/events/{event}/promos", promo_codes::store);
            route.patch("/organizer/events/{event}/promos/{promo}", promo_codes::update);
            route.delete("/organizer/events/{event}/promos/{promo}", promo_codes::destroy);
            route
                .post(
                    "/organizer/events/{event}/announcements",
                    organizer_events::store_announcement,
                )
                .middleware(Throttle::per_minute(5).bucket("event-announcements"));
            route.post("/organizer/events/{event}/payouts", organizer_finance::store_payout);
            route.post(
                "/organizer/events/{event}/refunds/{refund_request}/approve",
                organizer_finance::approve_refund,
            );
            route.post(
                "/organizer/events/{event}/refunds/{refund_request}/reject",
                organizer_finance::reject_refund,
            );
            route.post(
                "/organizer/events/{event}/registrations/{order}/approve",
                organizer_approvals::approve,
            );
            route.post(
                "/organizer/events/{event}/registrations/{order}/reject",
                organizer_approvals::reject,
            );
        });
        route.middleware(require_organizer_event_scanner).group(|route| {
            route.get("/organizer/events/{event}/check-in", checkin::index);
            route.get("/organizer/events/{event}/check-in/snapshot", checkin::snapshot);
            route
                .post("/organizer/events/{event}/check-in", checkin::scan)
                .middleware(Throttle::per_minute(120).bucket("checkin"));
        });

        route.middleware(require_admin).group(|route| {
            route.get("/admin", admin::dashboard);
            route.post("/admin/organizers/{organizer}/approve", admin::approve);
            route.post("/admin/organizers/{organizer}/reject", admin::reject);
            route.post("/admin/organizers/{organizer}/suspend", admin::suspend);
            route.post("/admin/organizers/{organizer}/unsuspend", admin::unsuspend);
            route.post("/admin/events/{event}/feature", admin::toggle_featured);
            route.post("/admin/payouts/{payout_request}/approve", admin::approve_payout);
            route.post("/admin/payouts/{payout_request}/mark-paid", admin::mark_payout_paid);
            route.post("/admin/payouts/{payout_request}/reject", admin::reject_payout);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
