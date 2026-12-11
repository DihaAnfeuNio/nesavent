use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgImage, OgType, Robots, TwitterCard};
use laravel::{Application, inertia, model};

use crate::config::app_domains::AppDomainsConfig;
use crate::http::middleware::{HandleInertiaRequests, domain_routing, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let domains_config = config.section::<AppDomainsConfig>();
            let domains = AppDomainsConfig::resolve(config);
            if domains.is_subdomain_split
                || domains_config
                    .app_domain
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
            {
                let trusted = domains.trusted_hosts(&config.app.url);
                if !trusted.is_empty() {
                    middleware.trust_hosts(trusted);
                }
            }
            middleware.web(|web| {
                web.append(domain_routing)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
        .with_head(|head, config| {
            let default_og = format!("{}/og-default.png", config.app.url.trim_end_matches('/'));
            head.defaults(
                Head::new()
                    .title("Nesavent: Tiket & Event Kampus UNESA")
                    .title_template("%s | Nesavent")
                    .description("Platform tiket dan direktori agenda kegiatan kampus di lingkungan UNESA.")
                    .canonical()
                    .og_type(OgType::Website)
                    .og_site_name("Nesavent")
                    .og_image(OgImage::new(default_og).alt("Nesavent: Tiket & Event Kampus UNESA"))
                    .twitter_card(TwitterCard::SummaryLargeImage),
            );
            head.errors(Head::new().robots([Robots::NoIndex, Robots::Follow]));
        })
}

pub fn create() -> Application {
    configure().create()
}
