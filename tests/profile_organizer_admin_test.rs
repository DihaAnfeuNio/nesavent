use app::domain::unesa::{CampusLocation, Faculty, OrgType, OrganizerStatus, UserRole};
use app::models::{Event, Order, Organizer, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn profile_organizer_admin_shared_inertia_auth_props_include_user_and_organizer_without_secrets(
    app: Application,
) -> laravel::Result<()> {
    // Guest sees auth.user = null and auth.organizer = null
    let guest_page = app.get("/").await.assert_ok().assert_inertia();
    guest_page
        .equals("auth.user", serde_json::Value::Null)
        .equals("auth.organizer", serde_json::Value::Null);

    // Authenticated user without organizer sees auth.user fields + is_unesa_eligible, auth.organizer = null
    let student = User::factory().unesa_student().create().await?;
    let user_page = app.get("/").acting_as(&student).await.assert_ok().assert_inertia();
    user_page
        .scope("auth.user", |u| {
            u.equals("id", student.id)
                .equals("name", &student.name)
                .equals("email", &student.email)
                .has("email_verified_at")
                .equals("role", "user")
                .equals("nim", student.nim.as_deref())
                .equals("faculty", "FT")
                .equals("study_program", "S1 Teknik Informatika")
                .equals("campus", "ketintang")
                .equals("is_unesa_eligible", true)
                .missing("password")
                .missing("remember_token")
        })
        .equals("auth.organizer", serde_json::Value::Null);

    // Authenticated user with organizer sees auth.organizer summary
    let organizer = Organizer::factory()
        .for_(Organizer::user, &student)
        .rejected("Dokumen kepengurusan belum lengkap.")
        .create()
        .await?;

    let org_page = app.get("/").acting_as(&student).await.assert_ok().assert_inertia();
    org_page.scope("auth.organizer", |org| {
        org.equals("id", organizer.id)
            .equals("name", &organizer.name)
            .equals("slug", &organizer.slug)
            .equals("status", "rejected")
            .equals("rejection_reason", "Dokumen kepengurusan belum lengkap.")
            .equals("member_role", "owner")
    });

    Ok(())
}

#[laravel::test]
async fn profile_organizer_admin_auth_register_login_and_logout_flows_work(app: Application) -> laravel::Result<()> {
    // GET /login & GET /register render expected Inertia pages for guests
    let login_page = app.get("/login").await.assert_ok().assert_inertia();
    assert_eq!(login_page.page().component, "Auth/Login");

    let register_page = app.get("/register").await.assert_ok().assert_inertia();
    assert_eq!(register_page.page().component, "Auth/Register");
    register_page
        .has("options.campuses")
        .has("options.faculties")
        .has("options.org_types");

    // Invalid NIM during registration returns 422
    app.post("/register")
        .json(json!({
            "name": "Mahasiswa Baru",
            "email": "maba@gmail.com",
            "password": "password123",
            "password_confirmation": "password123",
            "nim": "abc123",
            "faculty": "FT",
            "study_program": "S1 Teknik Informatika",
            "campus": "ketintang",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["nim"]);

    // Valid registration creates user with role=user, logs in, and redirects to /
    let reg_response = app
        .post("/register")
        .form([
            ("name", "Nadia Putri"),
            ("email", "Nadia.Putri@mhs.unesa.ac.id"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
            ("nim", "24051204015"),
            ("faculty", "FT"),
            ("study_program", "S1 Teknik Informatika"),
            ("campus", "ketintang"),
        ])
        .await;

    reg_response.assert_redirect_to("/").assert_authenticated();

    let registered = User::first_where(User::email.eq("nadia.putri@mhs.unesa.ac.id"))
        .await?
        .expect("registered user must exist");
    assert_eq!(registered.role, UserRole::User);
    assert_eq!(registered.nim.as_deref(), Some("24051204015"));
    assert_eq!(registered.faculty, Some(Faculty::FT));
    assert_eq!(registered.campus, Some(CampusLocation::Ketintang));
    assert!(registered.is_unesa_eligible());

    // Authenticated user visiting /login or /register redirects to /
    app.get("/login")
        .with_cookies_from(&reg_response)
        .await
        .assert_redirect_to("/");

    // Logout clears auth session and redirects to /
    let logout_response = app.post("/logout").with_cookies_from(&reg_response).await;
    logout_response.assert_redirect_to("/").assert_guest();

    // Protected route redirects guest to /login and remembers intended URL
    app.get("/profile/unesa")
        .with_cookies_from(&logout_response)
        .await
        .assert_redirect_to("/login");

    // Wrong password returns 422 on email and stays guest
    app.post("/login")
        .json(json!({
            "email": "nadia.putri@mhs.unesa.ac.id",
            "password": "salah-password",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"])
        .assert_guest();

    // Valid login succeeds and redirects to /
    let login_response = app
        .post("/login")
        .form([
            ("email", "nadia.putri@mhs.unesa.ac.id"),
            ("password", "password123"),
            ("remember", "1"),
        ])
        .await;
    login_response
        .assert_redirect_to("/")
        .assert_authenticated_as(&registered);

    // Intended URL redirect after visiting protected route as guest
    let guarded = app.get("/profile/unesa").await;
    guarded.assert_redirect_to("/login");
    app.post("/login")
        .with_cookies_from(&guarded)
        .form([("email", "nadia.putri@mhs.unesa.ac.id"), ("password", "password123")])
        .await
        .assert_redirect_to("/profile/unesa");

    Ok(())
}

#[laravel::test]
async fn profile_organizer_admin_unesa_profile_updates_persist_and_reject_invalid_nim(
    app: Application,
) -> laravel::Result<()> {
    // Guest is redirected to /login (browser) or 401 (JSON)
    app.get("/profile/unesa").await.assert_redirect_to("/login");
    app.get("/profile/unesa")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    let user = create!(User {
        name: "Budi Santoso",
        email: "budi.umum@gmail.com",
        password: "password",
        role: UserRole::User,
    })
    .await?;
    assert!(!user.is_unesa_eligible());

    // GET /profile/unesa renders Profile/Edit with user, is_unesa_eligible, options
    let edit_page = app
        .get("/profile/unesa")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(edit_page.page().component, "Profile/Edit");
    edit_page
        .equals("is_unesa_eligible", false)
        .has("options.faculties")
        .has("options.campuses")
        .equals("user.email", "budi.umum@gmail.com");

    // Invalid NIM returns 422 and does not modify database
    app.patch("/profile/unesa")
        .acting_as(&user)
        .json(json!({
            "name": "Budi Santoso",
            "nim": "abc123",
            "faculty": "FT",
            "study_program": "S1 Teknik Informatika",
            "campus": "ketintang",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["nim"]);

    let unchanged = User::find_or_fail(user.id).await?;
    assert_eq!(unchanged.nim, None);
    assert!(!unchanged.is_unesa_eligible());

    // Valid NIM "23051204001" + FT + ketintang persists and sets is_unesa_eligible = true
    let update_resp = app
        .patch("/profile/unesa")
        .acting_as(&user)
        .form([
            ("name", "Budi Santoso, S.T."),
            ("nim", "23051204001"),
            ("faculty", "FT"),
            ("study_program", "S1 Teknik Informatika"),
            ("campus", "ketintang"),
        ])
        .await;
    update_resp.assert_redirect_to("/profile/unesa");

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.name, "Budi Santoso, S.T.");
    assert_eq!(updated.nim.as_deref(), Some("23051204001"));
    assert_eq!(updated.faculty, Some(Faculty::FT));
    assert_eq!(updated.study_program.as_deref(), Some("S1 Teknik Informatika"));
    assert_eq!(updated.campus, Some(CampusLocation::Ketintang));
    assert!(updated.is_unesa_eligible());

    // Followed page reflects updated eligibility and flash toast
    let refreshed = app
        .get("/profile/unesa")
        .with_cookies_from(&update_resp)
        .acting_as(&updated)
        .await
        .assert_ok()
        .assert_inertia();
    refreshed
        .equals("is_unesa_eligible", true)
        .equals("auth.user.is_unesa_eligible", true)
        .has_flash("toast");

    // Clearing optional UNESA fields writes NULL and revokes eligibility for non-UNESA email
    app.patch("/profile/unesa")
        .acting_as(&updated)
        .json(json!({
            "name": "Budi Santoso, S.T.",
            "nim": null,
            "faculty": null,
            "study_program": null,
            "campus": null,
        }))
        .await
        .assert_redirect_to("/profile/unesa");

    let cleared = User::find_or_fail(user.id).await?;
    assert_eq!(cleared.nim, None);
    assert_eq!(cleared.faculty, None);
    assert_eq!(cleared.study_program, None);
    assert_eq!(cleared.campus, None);
    assert!(!cleared.is_unesa_eligible());

    Ok(())
}

#[laravel::test]
async fn profile_organizer_admin_organizer_application_create_duplicate_rejection_and_resubmission_work(
    app: Application,
) -> laravel::Result<()> {
    let applicant = User::factory().unesa_student().create().await?;
    let other_applicant = User::factory().unesa_student().create().await?;

    let apply_page = app
        .get("/organizer/apply")
        .acting_as(&applicant)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(apply_page.page().component, "Organizer/Apply");
    apply_page
        .equals("organizer", serde_json::Value::Null)
        .has("options.org_types")
        .has("options.faculties")
        .has("options.campuses");

    // Submit organizer application -> status pending
    let submit_resp = app
        .post("/organizer/apply")
        .acting_as(&applicant)
        .form([
            ("name", "HMP Teknik Informatika UNESA"),
            ("org_type", "hima"),
            ("faculty", "FT"),
            ("campus_location", "ketintang"),
            (
                "description",
                "Himpunan Mahasiswa Prodi Teknik Informatika Universitas Negeri Surabaya.",
            ),
            ("contact_info", "@hmpti_unesa / 081234567890"),
        ])
        .await;
    submit_resp.assert_redirect_to("/organizer/apply");

    let created = Organizer::first_where(Organizer::user_id.eq(applicant.id))
        .await?
        .expect("organizer application must exist");
    assert_eq!(created.status, OrganizerStatus::Pending);
    assert_eq!(created.slug, "hmp-teknik-informatika-unesa");
    assert_eq!(created.org_type, OrgType::Hima);
    assert_eq!(created.faculty, Some(Faculty::FT));
    assert_eq!(created.campus_location, CampusLocation::Ketintang);

    // Duplicate application by same user returns 422
    app.post("/organizer/apply")
        .acting_as(&applicant)
        .json(json!({
            "name": "Organisasi Kedua Saya",
            "org_type": "ukm",
            "faculty": "LINTAS_FAKULTAS",
            "campus_location": "ketintang",
            "description": "Mencoba mengajukan organisasi kedua pada akun yang sama.",
            "contact_info": "@kedua_unesa",
        }))
        .await
        .assert_unprocessable();

    // Another user submitting the exact same name gets a unique slug without collision error
    app.post("/organizer/apply")
        .acting_as(&other_applicant)
        .form([
            ("name", "HMP Teknik Informatika UNESA"),
            ("org_type", "hima"),
            ("faculty", "FT"),
            ("campus_location", "ketintang"),
            (
                "description",
                "Cabang komunitas dengan nama serupa di Fakultas Teknik UNESA.",
            ),
            ("contact_info", "@hmpti_unesa_2"),
        ])
        .await
        .assert_redirect_to("/organizer/apply");

    let second = Organizer::first_where(Organizer::user_id.eq(other_applicant.id))
        .await?
        .expect("second organizer must exist");
    assert_ne!(second.slug, created.slug);
    assert!(second.slug.starts_with("hmp-teknik-informatika-unesa-"));

    // Resubmission while pending is rejected with 422
    app.patch("/organizer/apply")
        .acting_as(&applicant)
        .json(json!({
            "name": "HMP Teknik Informatika UNESA Baru",
            "org_type": "hima",
            "faculty": "FT",
            "campus_location": "ketintang",
            "description": "Pembaruan deskripsi saat status masih menunggu persetujuan.",
            "contact_info": "@hmpti_unesa",
        }))
        .await
        .assert_unprocessable();

    // Resubmission without an existing organizer returns 404
    let no_org_user = User::factory().unesa_student().create().await?;
    app.patch("/organizer/apply")
        .acting_as(&no_org_user)
        .json(json!({
            "name": "Komunitas Tanpa Pengajuan",
            "org_type": "komunitas",
            "faculty": null,
            "campus_location": "online",
            "description": "Pengajuan ulang oleh pengguna yang belum pernah mendaftar.",
            "contact_info": "@tanpa_pengajuan",
        }))
        .await
        .assert_not_found();

    // Application with faculty = null succeeds cleanly for cross-faculty communities
    app.post("/organizer/apply")
        .acting_as(&no_org_user)
        .json(json!({
            "name": "Komunitas Fotografi UNESA",
            "org_type": "komunitas",
            "faculty": null,
            "campus_location": "lidah_wetan",
            "description": "Komunitas fotografi mahasiswa lintas fakultas di Kampus Lidah Wetan.",
            "contact_info": "@fotomahasiswa_unesa",
        }))
        .await
        .assert_redirect_to("/organizer/apply");

    let community = Organizer::first_where(Organizer::user_id.eq(no_org_user.id))
        .await?
        .expect("community organizer must exist");
    assert_eq!(community.faculty, None);
    assert_eq!(community.campus_location, CampusLocation::LidahWetan);

    Ok(())
}

#[laravel::test]
async fn profile_organizer_admin_admin_moderation_enforces_403_reason_requirement_and_status_transitions(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let regular_user = User::factory().unesa_student().create().await?;
    let applicant = User::factory().unesa_student().create().await?;

    let organizer = Organizer::factory().for_(Organizer::user, &applicant).create().await?;
    assert_eq!(organizer.status, OrganizerStatus::Pending);

    // Seed an approved organizer + published event + tier to verify admin dashboard stats & eager-loading
    let active_org = Organizer::factory().approved().create().await?;
    let event = Event::factory()
        .for_(Event::organizer, &active_org)
        .published()
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.quota(100).sold_count(12))
        .create()
        .await?;
    Order::factory()
        .for_(Order::user, &regular_user)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(2).unit_price_idr(25_000).total_idr(50_000))
        .create()
        .await?;

    // Guest accessing /admin redirects to /login
    app.get("/admin").await.assert_redirect_to("/login");

    // Non-admin accessing /admin or moderation endpoints gets 403 Forbidden
    app.get("/admin").acting_as(&regular_user).await.assert_forbidden();
    app.post(format!("/admin/organizers/{}/approve", organizer.id))
        .acting_as(&regular_user)
        .await
        .assert_forbidden();
    app.post(format!("/admin/organizers/{}/reject", organizer.id))
        .acting_as(&regular_user)
        .json(json!({ "rejection_reason": "Tidak sah" }))
        .await
        .assert_forbidden();
    app.post(format!("/admin/organizers/{}/suspend", active_org.id))
        .acting_as(&regular_user)
        .await
        .assert_forbidden();
    app.post(format!("/admin/organizers/{}/unsuspend", active_org.id))
        .acting_as(&regular_user)
        .await
        .assert_forbidden();

    // Non-admin probing even a nonexistent organizer ID gets 403 (middleware guards before binding)
    app.post("/admin/organizers/999999/approve")
        .acting_as(&regular_user)
        .await
        .assert_forbidden();

    // Admin dashboard loads organizers + events + stats without N+1 and without leaking user secrets
    let dashboard = app.get("/admin").acting_as(&admin).await.assert_ok().assert_inertia();
    assert_eq!(dashboard.page().component, "Admin/Dashboard");
    dashboard
        .has_count("organizers", 2)
        .has_count("events", 1)
        .first("organizers", |org| {
            org.has("user.name")
                .has("user.email")
                .missing("user.password")
                .missing("user.remember_token")
                .etc()
        })
        .first("events", |ev| {
            ev.equals("organizer.id", active_org.id)
                .has_count("ticket_tiers", 1)
                .equals("ticket_tiers.0.sold_count", 12)
                .etc()
        })
        .scope("stats", |s| {
            s.equals("pending_organizers", 1)
                .equals("approved_organizers", 1)
                .equals("suspended_organizers", 0)
                .equals("total_organizers", 2)
                .equals("published_events", 1)
                .equals("total_events", 1)
                .equals("total_tickets_sold", 12)
                .equals("total_revenue_idr", 50_000)
        });

    // Reject without rejection_reason returns 422
    app.post(format!("/admin/organizers/{}/reject", organizer.id))
        .acting_as(&admin)
        .json(json!({ "rejection_reason": "   " }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["rejection_reason"]);

    // Reject with valid reason sets rejected + reason + reviewer metadata
    app.post(format!("/admin/organizers/{}/reject", organizer.id))
        .acting_as(&admin)
        .form([("rejection_reason", "Surat tugas organisasi belum dilampirkan.")])
        .await
        .assert_redirect_to("/admin");

    let rejected = Organizer::find_or_fail(organizer.id).await?;
    assert_eq!(rejected.status, OrganizerStatus::Rejected);
    assert_eq!(
        rejected.rejection_reason.as_deref(),
        Some("Surat tugas organisasi belum dilampirkan.")
    );
    assert_eq!(rejected.reviewed_by, Some(admin.id));
    assert!(rejected.reviewed_at.is_some());

    // Resubmit when rejected transitions back to pending and clears rejection_reason + review metadata
    app.patch("/organizer/apply")
        .acting_as(&applicant)
        .form([
            ("name", "UKM Robotika UNESA"),
            ("org_type", "ukm"),
            ("faculty", "LINTAS_FAKULTAS"),
            ("campus_location", "ketintang"),
            (
                "description",
                "Unit Kegiatan Mahasiswa bidang robotika dan otomasi Universitas Negeri Surabaya.",
            ),
            ("contact_info", "@robotika_unesa / SK Rektor 2026"),
        ])
        .await
        .assert_redirect_to("/organizer/apply");

    let resubmitted = Organizer::find_or_fail(organizer.id).await?;
    assert_eq!(resubmitted.status, OrganizerStatus::Pending);
    assert_eq!(resubmitted.name, "UKM Robotika UNESA");
    assert_eq!(resubmitted.slug, "ukm-robotika-unesa");
    assert_eq!(resubmitted.rejection_reason, None);
    assert_eq!(resubmitted.reviewed_by, None);
    assert_eq!(resubmitted.reviewed_at, None);

    // Admin cannot suspend a pending organizer (invalid transition -> 422)
    app.post(format!("/admin/organizers/{}/suspend", organizer.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Admin approves (pending -> approved)
    app.post(format!("/admin/organizers/{}/approve", organizer.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");

    let approved = Organizer::find_or_fail(organizer.id).await?;
    assert_eq!(approved.status, OrganizerStatus::Approved);
    assert_eq!(approved.reviewed_by, Some(admin.id));
    assert!(approved.reviewed_at.is_some());
    assert_eq!(approved.rejection_reason, None);

    // Admin cannot unsuspend an approved organizer (invalid transition -> 422)
    app.post(format!("/admin/organizers/{}/unsuspend", organizer.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();

    // Admin suspends (approved -> suspended)
    app.post(format!("/admin/organizers/{}/suspend", organizer.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");

    let suspended = Organizer::find_or_fail(organizer.id).await?;
    assert_eq!(suspended.status, OrganizerStatus::Suspended);
    assert_eq!(suspended.reviewed_by, Some(admin.id));
    assert!(suspended.reviewed_at.is_some());

    // Admin unsuspends (suspended -> approved)
    app.post(format!("/admin/organizers/{}/unsuspend", organizer.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");

    let unsuspended = Organizer::find_or_fail(organizer.id).await?;
    assert_eq!(unsuspended.status, OrganizerStatus::Approved);
    assert_eq!(unsuspended.reviewed_by, Some(admin.id));
    assert!(unsuspended.reviewed_at.is_some());

    Ok(())
}
