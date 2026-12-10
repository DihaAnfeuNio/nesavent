use app::domain::unesa::UserRole;
use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::db;
use laravel::testing::prelude::*;

#[laravel::test]
async fn google_oauth_first_time_unesa_student_login_creates_verified_user_and_hides_secrets(
    app: Application,
) -> laravel::Result<()> {
    let login_page = app.get("/login").await.assert_ok().assert_inertia();
    assert_eq!(login_page.page().component, "Auth/Login");
    login_page.has("google_configured").has("is_debug");

    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-sub-001")
            .name("Siti Nurhaliza")
            .verified_email("Siti.Nurhaliza@mhs.unesa.ac.id"),
    );

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    let callback_response = app.get("/auth/google/callback").await;
    callback_response.assert_redirect_to("/").assert_authenticated();

    let created = User::first_where(User::email.eq("siti.nurhaliza@mhs.unesa.ac.id"))
        .await?
        .expect("google user must be created");
    assert_eq!(created.name, "Siti Nurhaliza");
    assert_eq!(created.role, UserRole::User);
    assert!(created.email_verified_at.is_some());
    assert!(created.is_unesa_eligible());

    let raw = db::query!("SELECT password, provider, provider_id FROM users WHERE id = {created.id}")
        .select_one()
        .await?
        .expect("user row must exist");
    assert_eq!(raw.try_get::<Option<String>>("password")?, None);
    assert_eq!(raw.try_get::<Option<String>>("provider")?, Some("google".to_string()));
    assert_eq!(
        raw.try_get::<Option<String>>("provider_id")?,
        Some("google-sub-001".to_string())
    );

    let home_page = app
        .get("/")
        .with_cookies_from(&callback_response)
        .await
        .assert_ok()
        .assert_inertia();
    home_page.scope("auth.user", |u| {
        u.equals("id", created.id)
            .equals("name", "Siti Nurhaliza")
            .equals("email", "siti.nurhaliza@mhs.unesa.ac.id")
            .equals("is_unesa_eligible", true)
            .missing("password")
            .missing("remember_token")
            .missing("provider")
            .missing("provider_id")
            .etc()
    });

    // Intended URL redirect after visiting a protected route as a guest
    let _social_intended = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-sub-002")
            .name("Rizal Pratama")
            .verified_email("rizal@mhs.unesa.ac.id"),
    );
    let guarded = app.get("/profile/unesa").await;
    guarded.assert_redirect_to("/login");
    app.get("/auth/google/callback")
        .with_cookies_from(&guarded)
        .await
        .assert_redirect_to("/profile/unesa")
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn google_oauth_returning_user_matches_by_provider_and_provider_id_even_if_email_changes(
    app: Application,
) -> laravel::Result<()> {
    let _first = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-returning-99")
            .name("Adi Saputra")
            .verified_email("awal@gmail.com"),
    );
    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/")
        .assert_authenticated();

    let initial_user = User::first_where(User::email.eq("awal@gmail.com"))
        .await?
        .expect("initial user must exist");

    let _second = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-returning-99")
            .name("Adi Saputra")
            .verified_email("baru@gmail.com"),
    );
    let second_resp = app.get("/auth/google/callback").await;
    second_resp
        .assert_redirect_to("/")
        .assert_authenticated_as(&initial_user);

    assert_eq!(User::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn google_oauth_links_precreated_account_by_verified_email_clears_password_and_preserves_role(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory()
        .admin()
        .unverified()
        .state(|u, _| u.email("admin@unesa.ac.id").name("Admin Kampus"))
        .create()
        .await?;

    db::query!("UPDATE users SET password = 'legacy-password-hash' WHERE id = {admin.id}")
        .update()
        .await?;

    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-admin-1")
            .name("Admin Kampus")
            .verified_email("Admin@unesa.ac.id"),
    );

    let resp = app.get("/auth/google/callback").await;
    resp.assert_redirect_to("/").assert_authenticated_as(&admin);

    let updated = User::find_or_fail(admin.id).await?;
    assert_eq!(updated.role, UserRole::Admin);
    assert!(updated.email_verified_at.is_some());

    let raw = db::query!("SELECT password, provider, provider_id FROM users WHERE id = {admin.id}")
        .select_one()
        .await?
        .expect("admin row must exist");
    assert_eq!(raw.try_get::<Option<String>>("password")?, None);
    assert_eq!(raw.try_get::<Option<String>>("provider")?, Some("google".to_string()));
    assert_eq!(
        raw.try_get::<Option<String>>("provider_id")?,
        Some("google-admin-1".to_string())
    );

    Ok(())
}

#[laravel::test]
async fn google_oauth_rejects_hijack_when_email_already_linked_to_different_provider_id(
    app: Application,
) -> laravel::Result<()> {
    let _owner_login = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-owner-1")
            .name("Pemilik Asli")
            .verified_email("korban@unesa.ac.id"),
    );
    app.get("/auth/google/callback").await.assert_redirect_to("/");

    let owner = User::first_where(User::email.eq("korban@unesa.ac.id"))
        .await?
        .expect("owner user must exist");

    let _attacker_login = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-attacker-2")
            .name("Penyerang")
            .verified_email("korban@unesa.ac.id"),
    );
    let hijack_resp = app.get("/auth/google/callback").await;
    hijack_resp
        .assert_redirect_to("/login")
        .assert_guest()
        .assert_session_has("status", "Alamat email ini sudah tertaut ke akun Google lain.");

    let login_page = app
        .get("/login")
        .with_cookies_from(&hijack_resp)
        .await
        .assert_ok()
        .assert_inertia();
    login_page.equals("status", "Alamat email ini sudah tertaut ke akun Google lain.");

    let raw = db::query!("SELECT provider_id FROM users WHERE id = {owner.id}")
        .select_one()
        .await?
        .expect("owner row must exist");
    assert_eq!(
        raw.try_get::<Option<String>>("provider_id")?,
        Some("google-owner-1".to_string())
    );

    Ok(())
}

#[laravel::test]
async fn google_oauth_denied_and_unverified_email_redirect_to_login_without_authenticating(
    app: Application,
) -> laravel::Result<()> {
    let _denied = social::fake().denied(Provider::GOOGLE);
    let denied_resp = app.get("/auth/google/callback").await;
    denied_resp
        .assert_redirect_to("/login")
        .assert_guest()
        .assert_session_has("status", "Login dengan Google dibatalkan.");

    let denied_login_page = app
        .get("/login")
        .with_cookies_from(&denied_resp)
        .await
        .assert_ok()
        .assert_inertia();
    denied_login_page.equals("status", "Login dengan Google dibatalkan.");

    let _unverified = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-unverified")
            .name("Budi")
            .unverified_email("budi@gmail.com"),
    );
    let unverified_resp = app.get("/auth/google/callback").await;
    unverified_resp
        .assert_redirect_to("/login")
        .assert_guest()
        .assert_session_has("status", "Google tidak dapat memverifikasi alamat email akun Anda.");

    let unverified_login_page = app
        .get("/login")
        .with_cookies_from(&unverified_resp)
        .await
        .assert_ok()
        .assert_inertia();
    unverified_login_page.equals("status", "Google tidak dapat memverifikasi alamat email akun Anda.");

    assert!(User::first_where(User::email.eq("budi@gmail.com")).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn legacy_password_login_and_register_routes_are_removed(app: Application) -> laravel::Result<()> {
    let post_login = app
        .post("/login")
        .json(json!({ "email": "a@unesa.ac.id", "password": "password" }))
        .await;
    assert!(
        matches!(post_login.status().as_u16(), 404 | 405),
        "expected 404 or 405 for POST /login, got {}",
        post_login.status()
    );

    app.get("/register").await.assert_not_found();
    app.post("/register")
        .json(json!({ "name": "A", "email": "a@unesa.ac.id", "password": "password123" }))
        .await
        .assert_not_found();

    Ok(())
}

fn configured_google_app() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .create()
}

#[laravel::test(app = configured_google_app)]
async fn login_page_reports_google_configured_when_credentials_are_set(app: Application) -> laravel::Result<()> {
    let login_page = app.get("/login").await.assert_ok().assert_inertia();
    assert_eq!(login_page.page().component, "Auth/Login");
    login_page.equals("google_configured", true).has("is_debug");

    Ok(())
}
