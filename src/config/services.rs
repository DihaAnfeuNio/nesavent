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

#[derive(Clone, Section)]
pub struct GoogleOAuthConfig {
    #[env("GOOGLE_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub client_secret: Option<String>,
}

impl std::fmt::Debug for GoogleOAuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleOAuthConfig")
            .field("client_id", &self.client_id.as_ref().map(|_| "[SET]"))
            .field("client_secret", &self.client_secret.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

#[derive(Clone, Section)]
pub struct PaymentConfig {
    #[env("PAYMENT_PROVIDER", default = "simulated_qris")]
    pub provider: String,
    #[env("MIDTRANS_SERVER_KEY")]
    pub midtrans_server_key: Option<String>,
    #[env("MIDTRANS_IS_PRODUCTION", default = false)]
    pub midtrans_is_production: bool,
    #[env("XENDIT_CALLBACK_TOKEN")]
    pub xendit_callback_token: Option<String>,
    #[env("XENDIT_SECRET_KEY")]
    pub xendit_secret_key: Option<String>,
    #[env("DUITKU_MERCHANT_CODE")]
    pub duitku_merchant_code: Option<String>,
    #[env("DUITKU_API_KEY")]
    pub duitku_api_key: Option<String>,
    #[env("DUITKU_IS_PRODUCTION", default = false)]
    pub duitku_is_production: bool,
    #[env("DUITKU_CALLBACK_URL")]
    pub duitku_callback_url: Option<String>,
}

impl std::fmt::Debug for PaymentConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaymentConfig")
            .field("provider", &self.provider)
            .field(
                "midtrans_server_key",
                &self.midtrans_server_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("midtrans_is_production", &self.midtrans_is_production)
            .field(
                "xendit_callback_token",
                &self.xendit_callback_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field(
                "xendit_secret_key",
                &self.xendit_secret_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("duitku_merchant_code", &self.duitku_merchant_code)
            .field("duitku_api_key", &self.duitku_api_key.as_ref().map(|_| "[REDACTED]"))
            .field("duitku_is_production", &self.duitku_is_production)
            .field("duitku_callback_url", &self.duitku_callback_url)
            .finish()
    }
}
