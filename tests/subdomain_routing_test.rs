use app::config::app_domains::AppDomainsConfig;
use app::models::{Organizer, User};
use laravel::auth::social::{self, Provider};
use laravel::http::StatusCode;
use laravel::testing::prelude::*;

fn split_domain_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://nesavent.id"),
            ("APP_DOMAIN", "nesavent.id"),
            ("DASHBOARD_DOMAIN", "dashboard.nesavent.id"),
            ("SESSION_DOMAIN", ".nesavent.id"),
        ])
        .create()
}

fn split_port_domain_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "http://nesavent.local:8000"),
            ("APP_DOMAIN", "nesavent.local:8000"),
            ("DASHBOARD_DOMAIN", "dashboard.nesavent.local:8000"),
        ])
        .create()
}

#[laravel::test]
async fn single_host_fallback_serves_all_routes_without_redirects_or_noindex(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let org_owner = User::factory().unesa_student().create().await?;
    Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .create()
        .await?;

    let home = app.get("/").await;
    home.assert_ok()
        .assert_header_missing("x-robots-tag")
        .assert_inertia()
        .scope("domains", |d| {
            d.equals("is_subdomain_split", false)
                .equals("is_dashboard_host", false)
                .has("public_origin")
                .has("dashboard_origin")
        });

    app.get("/events")
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    app.get("/organizer")
        .acting_as(&org_owner)
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    Ok(())
}

#[laravel::test(app = split_domain_app)]
async fn split_domain_routes_redirect_across_hosts_and_set_noindex_on_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let org_owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .state(|o, _| o.slug("bem-ft-unesa"))
        .create()
        .await?;

    // Public host: /organizer* and /admin* redirect to dashboard_origin
    let pub_org = app.get("/organizer").header("host", "nesavent.id").await;
    pub_org
        .assert_found()
        .assert_redirect_to("https://dashboard.nesavent.id/organizer")
        .assert_header_missing("x-robots-tag");

    let pub_admin = app.get("/admin").header("host", "nesavent.id").await;
    pub_admin
        .assert_found()
        .assert_redirect_to("https://dashboard.nesavent.id/admin")
        .assert_header_missing("x-robots-tag");

    let pub_apply_post = app
        .post("/organizer/apply")
        .acting_as(&org_owner)
        .header("host", "nesavent.id")
        .await;
    assert_eq!(pub_apply_post.status(), StatusCode::TEMPORARY_REDIRECT);
    pub_apply_post.assert_redirect_to("https://dashboard.nesavent.id/organizer/apply");

    // Public host: /organizers/{slug} must NOT match /organizer prefix redirect
    app.get(format!("/organizers/{}", org.slug))
        .header("host", "nesavent.id")
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    // Dashboard host: / redirects to /organizer for non-admin and /admin for admin, with X-Robots-Tag
    let dash_root_org = app
        .get("/")
        .acting_as(&org_owner)
        .header("host", "dashboard.nesavent.id")
        .await;
    dash_root_org
        .assert_found()
        .assert_redirect_to("/organizer")
        .assert_header("x-robots-tag", "noindex, nofollow");

    let dash_root_admin = app
        .get("/")
        .acting_as(&admin)
        .header("host", "dashboard.nesavent.id")
        .await;
    dash_root_admin
        .assert_found()
        .assert_redirect_to("/admin")
        .assert_header("x-robots-tag", "noindex, nofollow");

    // Dashboard host: public catalog paths redirect to public_origin with X-Robots-Tag
    let dash_events = app
        .get("/events?campus=ketintang")
        .header("host", "dashboard.nesavent.id")
        .await;
    dash_events
        .assert_found()
        .assert_redirect_to("https://nesavent.id/events?campus=ketintang")
        .assert_header("x-robots-tag", "noindex, nofollow");

    let dash_organizers = app
        .get(format!("/organizers/{}", org.slug))
        .header("host", "dashboard.nesavent.id")
        .await;
    dash_organizers
        .assert_found()
        .assert_redirect_to(format!("https://nesavent.id/organizers/{}", org.slug))
        .assert_header("x-robots-tag", "noindex, nofollow");

    app.get("/calendar?month=2027-01")
        .header("host", "dashboard.nesavent.id")
        .await
        .assert_found()
        .assert_redirect_to("https://nesavent.id/calendar?month=2027-01")
        .assert_header("x-robots-tag", "noindex, nofollow");

    app.get("/privacy")
        .header("host", "dashboard.nesavent.id")
        .await
        .assert_found()
        .assert_redirect_to("https://nesavent.id/privacy")
        .assert_header("x-robots-tag", "noindex, nofollow");

    // Dashboard host: /organizer succeeds with X-Robots-Tag and Inertia domains prop
    let dash_org_page = app
        .get("/organizer")
        .acting_as(&org_owner)
        .header("host", "dashboard.nesavent.id")
        .await;
    dash_org_page
        .assert_ok()
        .assert_header("x-robots-tag", "noindex, nofollow")
        .assert_inertia()
        .scope("domains", |d| {
            d.equals("public_origin", "https://nesavent.id")
                .equals("dashboard_origin", "https://dashboard.nesavent.id")
                .equals("is_subdomain_split", true)
                .equals("is_dashboard_host", true)
        });

    // Public host exposes is_dashboard_host = false
    app.get("/")
        .header("host", "nesavent.id")
        .await
        .assert_ok()
        .assert_inertia()
        .scope("domains", |d| {
            d.equals("is_subdomain_split", true)
                .equals("is_dashboard_host", false)
                .etc()
        });

    // Shared routes work on both hosts; dashboard host sets noindex AND is_dashboard_host = true
    app.get("/login")
        .header("host", "nesavent.id")
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag")
        .assert_inertia()
        .scope("domains", |d| d.equals("is_dashboard_host", false).etc());
    app.get("/login")
        .header("host", "dashboard.nesavent.id")
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex, nofollow")
        .assert_inertia()
        .scope("domains", |d| d.equals("is_dashboard_host", true).etc());
    app.get("/profile/unesa")
        .acting_as(&org_owner)
        .header("host", "dashboard.nesavent.id")
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex, nofollow")
        .assert_inertia()
        .scope("domains", |d| d.equals("is_dashboard_host", true).etc());
    app.get("/up").header("host", "dashboard.nesavent.id").await.assert_ok();

    Ok(())
}

#[laravel::test(app = split_domain_app)]
async fn session_cookie_persists_across_public_and_dashboard_subdomains(app: Application) -> laravel::Result<()> {
    let owner = User::factory()
        .unesa_student()
        .state(|u, _| u.email("panitia.split@mhs.unesa.ac.id"))
        .create()
        .await?;
    Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-split-001")
            .name("Panitia Split")
            .verified_email("panitia.split@mhs.unesa.ac.id"),
    );

    let login_resp = app.get("/auth/google/callback").header("host", "nesavent.id").await;
    login_resp.assert_redirect_to("/").assert_authenticated_as(&owner);

    let set_cookie_headers: Vec<&str> = login_resp
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    assert!(
        set_cookie_headers
            .iter()
            .any(|c| c.to_ascii_lowercase().contains("domain=nesavent.id")),
        "expected Set-Cookie with Domain=nesavent.id, got: {set_cookie_headers:?}"
    );

    // Same session cookies authorize authenticated organizer page on dashboard subdomain
    app.get("/organizer")
        .header("host", "dashboard.nesavent.id")
        .with_cookies_from(&login_resp)
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex, nofollow");

    // And still work on public host
    app.get("/tickets")
        .header("host", "nesavent.id")
        .with_cookies_from(&login_resp)
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    Ok(())
}

#[laravel::test(app = split_domain_app)]
async fn inertia_cross_host_visit_returns_inertia_location_conflict(app: Application) -> laravel::Result<()> {
    let pub_inertia = app
        .get("/organizer")
        .header("host", "nesavent.id")
        .header("x-inertia", "true")
        .await;
    assert_eq!(pub_inertia.status(), StatusCode::CONFLICT);
    pub_inertia
        .assert_header("x-inertia-location", "https://dashboard.nesavent.id/organizer")
        .assert_header_missing("x-robots-tag");

    let dash_inertia = app
        .get("/events")
        .header("host", "dashboard.nesavent.id")
        .header("x-inertia", "true")
        .await;
    assert_eq!(dash_inertia.status(), StatusCode::CONFLICT);
    dash_inertia
        .assert_header("x-inertia-location", "https://nesavent.id/events")
        .assert_header("x-robots-tag", "noindex, nofollow");

    Ok(())
}

#[laravel::test(app = split_port_domain_app)]
async fn domain_resolution_matches_case_insensitively_and_rejects_mismatched_port(
    app: Application,
) -> laravel::Result<()> {
    let resolved = AppDomainsConfig::resolve(app.config());
    assert!(resolved.is_subdomain_split);
    assert_eq!(resolved.scheme, "http");
    assert_eq!(resolved.public_origin, "http://nesavent.local:8000");
    assert_eq!(resolved.dashboard_origin, "http://dashboard.nesavent.local:8000");

    assert!(resolved.is_dashboard_request(Some("DASHBOARD.NESAVENT.LOCAL:8000")));
    assert!(resolved.is_dashboard_request(Some("dashboard.nesavent.local")));
    assert!(!resolved.is_dashboard_request(Some("dashboard.nesavent.local:9000")));
    assert!(!resolved.is_dashboard_request(Some("nesavent.local:8000")));

    // Matching port routes as dashboard host
    app.get("/events")
        .header("host", "DASHBOARD.NESAVENT.LOCAL:8000")
        .await
        .assert_found()
        .assert_redirect_to("http://nesavent.local:8000/events")
        .assert_header("x-robots-tag", "noindex, nofollow");

    // Mismatched port is NOT treated as dashboard host
    app.get("/events")
        .header("host", "dashboard.nesavent.local:9000")
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    Ok(())
}

fn app_domain_only_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("SESSION_DRIVER", "memory"),
            ("APP_URL", "https://portal.nesavent.id"),
            ("APP_DOMAIN", "custom.nesavent.id"),
        ])
        .create()
}

#[laravel::test(app = app_domain_only_app)]
async fn app_domain_without_dashboard_domain_registers_trust_hosts(app: Application) -> laravel::Result<()> {
    app.get("/login").header("host", "custom.nesavent.id").await.assert_ok();

    let untrusted = app.get("/login").header("host", "evil.example.com").await;
    assert_ne!(
        untrusted.status(),
        StatusCode::OK,
        "untrusted Host header must be rejected when APP_DOMAIN is configured"
    );

    Ok(())
}
