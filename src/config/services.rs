use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct UnesaConfig {
    #[env("UNESA_REQUIRE_VERIFIED_EMAIL", default = false)]
    pub require_verified_email: bool,
}
