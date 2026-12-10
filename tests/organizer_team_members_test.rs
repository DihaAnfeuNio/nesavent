use app::database::seed_dev_data;
use app::domain::unesa::{EventStatus, OrganizerMemberRole, OrganizerStatus};
use app::models::{AuditLog, Event, Order, Organizer, OrganizerMember, Ticket, TicketTier, User};
use app::services::ticket_crypto::{app_signing_key, sign_qr_payload};
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn organizer_team_migration_backfills_owners_and_enforces_schema_constraints(
    app: Application,
) -> laravel::Result<()> {
    assert_eq!(serde_json::to_value(OrganizerMemberRole::Owner).unwrap(), "owner");
    assert_eq!(serde_json::to_value(OrganizerMemberRole::Manager).unwrap(), "manager");
    assert_eq!(
        serde_json::to_value(OrganizerMemberRole::ScannerStaff).unwrap(),
        "scanner_staff"
    );

    let table_exists =
        db::query!("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'organizer_members'")
            .scalar::<i64>()
            .await?;
    assert_eq!(table_exists, Some(1), "missing organizer_members table");

    for index_name in [
        "organizer_members_organizer_id_user_id_unique",
        "organizer_members_user_id_index",
    ] {
        let count = db::query!("SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = {index_name}")
            .scalar::<i64>()
            .await?;
        assert_eq!(count, Some(1), "missing index {index_name}");
    }

    // Submitting organizer application creates both Organizer and Owner OrganizerMember row
    let applicant = User::factory().unesa_student().create().await?;
    app.post("/organizer/apply")
        .acting_as(&applicant)
        .form([
            ("name", "UKM Sains Data UNESA"),
            ("org_type", "ukm"),
            ("faculty", "FMIPA"),
            ("campus_location", "ketintang"),
            (
                "description",
                "Unit Kegiatan Mahasiswa bidang sains data dan pemodelan di FMIPA UNESA.",
            ),
            ("contact_info", "@ukmsainsdata_unesa"),
        ])
        .await
        .assert_redirect_to("/organizer/apply");

    let organizer = Organizer::first_where(Organizer::user_id.eq(applicant.id))
        .await?
        .expect("organizer must exist");

    let owner_member = OrganizerMember::query()
        .with((OrganizerMember::organizer, OrganizerMember::user))
        .filter(OrganizerMember::organizer_id.eq(organizer.id) & OrganizerMember::user_id.eq(applicant.id))
        .first()
        .await?
        .expect("owner membership row must be created on organizer application");
    assert_eq!(owner_member.role, OrganizerMemberRole::Owner);
    assert_eq!(owner_member.invited_by, None);
    assert_eq!(owner_member.organizer.id, organizer.id);
    assert_eq!(owner_member.user.id, applicant.id);

    // Duplicate (organizer_id, user_id) fails UNIQUE constraint
    let dup_err = db::query!(
        "INSERT INTO organizer_members (organizer_id, user_id, role) \
         VALUES ({organizer.id}, {applicant.id}, 'scanner_staff')"
    )
    .insert()
    .await
    .expect_err("duplicate (organizer_id, user_id) must fail UNIQUE constraint");
    assert!(db::is_unique_violation(&dup_err));

    // Foreign key check on organizer_id and user_id
    let fk_err = db::query!(
        "INSERT INTO organizer_members (organizer_id, user_id, role) \
         VALUES (99999999, {applicant.id}, 'scanner_staff')"
    )
    .insert()
    .await
    .expect_err("nonexistent organizer_id must fail FK constraint");
    assert!(db::is_foreign_key_violation(&fk_err));

    // Dev seeder idempotently ensures owner rows exist in organizer_members
    seed_dev_data().await?;
    let bem_ft = Organizer::first_where(Organizer::slug.eq("bem-fakultas-teknik-unesa"))
        .await?
        .expect("seeded organizer must exist");
    let bem_owner_member = OrganizerMember::first_where(
        OrganizerMember::organizer_id.eq(bem_ft.id) & OrganizerMember::user_id.eq(bem_ft.user_id),
    )
    .await?
    .expect("seeded organizer must have owner member row");
    assert_eq!(bem_owner_member.role, OrganizerMemberRole::Owner);

    Ok(())
}

#[laravel::test]
async fn organizer_team_owner_can_invite_update_role_and_remove_members_with_guards(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let other_owner = User::factory().unesa_student().create().await?;
    let _other_org = Organizer::factory()
        .for_(Organizer::user, &other_owner)
        .approved()
        .create()
        .await?;

    let staff_user = User::factory().unesa_student().create().await?;
    let manager_user = User::factory().unesa_student().create().await?;

    // Owner views team page cleanly (even for factory-created organizer, owner row is listed)
    let team_page = app
        .get("/organizer/team")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(team_page.page().component, "Organizer/Team");
    team_page
        .equals("organizer.id", org.id)
        .equals("is_suspended", false)
        .has_count("members", 1)
        .first("members", |m| {
            m.equals("user_id", owner.id)
                .equals("role", "owner")
                .missing("user.password")
                .missing("user.remember_token")
                .etc()
        });

    let owner_member = OrganizerMember::query()
        .filter(OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(owner.id))
        .first()
        .await?
        .expect("owner member row must exist");

    // Unregistered email fails 422
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": "belum.terdaftar@mhs.unesa.ac.id",
            "role": "scanner_staff",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    // Inviting as owner fails 422
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": staff_user.email,
            "role": "owner",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role"]);

    // Inviting owner's own email fails 422
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": owner.email,
            "role": "manager",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    // Owner invites staff_user as scanner_staff
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": staff_user.email,
            "role": "scanner_staff",
        }))
        .await
        .assert_redirect_to("/organizer/team");

    let staff_member = OrganizerMember::query()
        .filter(OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(staff_user.id))
        .first()
        .await?
        .expect("staff member row must exist");
    assert_eq!(staff_member.role, OrganizerMemberRole::ScannerStaff);
    assert_eq!(staff_member.invited_by, Some(owner.id));

    // Duplicate invite (even uppercase) fails 422
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": staff_user.email.to_ascii_uppercase(),
            "role": "manager",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    // Owner invites manager_user as manager
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": manager_user.email,
            "role": "manager",
        }))
        .await
        .assert_redirect_to("/organizer/team");

    // Owner updates staff_user role from scanner_staff -> manager -> scanner_staff
    app.patch(format!("/organizer/team/{}", staff_member.id))
        .acting_as(&owner)
        .json(json!({ "role": "manager" }))
        .await
        .assert_redirect_to("/organizer/team");
    assert_eq!(
        OrganizerMember::find_or_fail(staff_member.id).await?.role,
        OrganizerMemberRole::Manager
    );

    app.patch(format!("/organizer/team/{}", staff_member.id))
        .acting_as(&owner)
        .json(json!({ "role": "scanner_staff" }))
        .await
        .assert_redirect_to("/organizer/team");
    assert_eq!(
        OrganizerMember::find_or_fail(staff_member.id).await?.role,
        OrganizerMemberRole::ScannerStaff
    );

    // Owner cannot be demoted or deleted
    app.patch(format!("/organizer/team/{}", owner_member.id))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({ "role": "manager" }))
        .await
        .assert_unprocessable();
    assert_eq!(
        OrganizerMember::find_or_fail(owner_member.id).await?.role,
        OrganizerMemberRole::Owner
    );

    app.delete(format!("/organizer/team/{}", owner_member.id))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
    assert!(OrganizerMember::find(owner_member.id).await?.is_some());

    // Cross-organizer owner gets 403 when mutating another organizer's member
    app.patch(format!("/organizer/team/{}", staff_member.id))
        .acting_as(&other_owner)
        .json(json!({ "role": "manager" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/team/{}", staff_member.id))
        .acting_as(&other_owner)
        .await
        .assert_forbidden();

    // Owner removes staff_user
    app.delete(format!("/organizer/team/{}", staff_member.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/organizer/team");
    app.assert_model_missing(&staff_member).await;

    // Team mutations emit audit log entries
    let actions: Vec<String> = AuditLog::query()
        .order_by(AuditLog::id.asc())
        .pluck(AuditLog::action)
        .await?;
    assert!(actions.contains(&"organizer_team.invite".to_string()));
    assert!(actions.contains(&"organizer_team.role_update".to_string()));
    assert!(actions.contains(&"organizer_team.remove".to_string()));

    // Suspended organizer owner gets read-only GET /organizer/team (200) and 403 on mutations
    let manager_member = OrganizerMember::query()
        .filter(OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(manager_user.id))
        .first()
        .await?
        .expect("manager member row must exist");

    let mut org_susp = org.clone();
    update!(org_susp {
        status: OrganizerStatus::Suspended,
    })
    .await?;

    app.get("/organizer/team")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_suspended", true);
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({ "email": staff_user.email, "role": "scanner_staff" }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/team/{}", manager_member.id))
        .acting_as(&owner)
        .json(json!({ "role": "scanner_staff" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/team/{}", manager_member.id))
        .acting_as(&owner)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn organizer_team_pending_owner_who_is_approved_scanner_keeps_approved_checkin_access(
    app: Application,
) -> laravel::Result<()> {
    let approved_owner = User::factory().unesa_student().create().await?;
    let approved_org = Organizer::factory()
        .for_(Organizer::user, &approved_owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .create()
        .await?;

    let multi_user = User::factory().unesa_student().create().await?;
    let _pending_own_org = Organizer::factory().for_(Organizer::user, &multi_user).create().await?;

    app.post("/organizer/team")
        .acting_as(&approved_owner)
        .json(json!({
            "email": multi_user.email,
            "role": "scanner_staff",
        }))
        .await
        .assert_redirect_to("/organizer/team");

    // Approved scanner membership takes precedence over pending own application
    app.get("/")
        .acting_as(&multi_user)
        .await
        .assert_ok()
        .assert_inertia()
        .scope("auth.organizer", |o| {
            o.equals("id", approved_org.id)
                .equals("status", "approved")
                .equals("member_role", "scanner_staff")
                .etc()
        });

    app.get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&multi_user)
        .await
        .assert_ok();
    app.get("/organizer/events/create")
        .acting_as(&multi_user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn organizer_team_scanner_staff_permissions_allow_readonly_and_checkin_only_and_revoke_on_removal(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.quota(30).sold_count(2))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let paid_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .state(|o, _| o.quantity(2))
        .create()
        .await?;
    let ticket_1 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Putri Lestari"))
        .create()
        .await?;
    let ticket_2 = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Dimas Pratama"))
        .create()
        .await?;

    let scanner = User::factory().unesa_student().create().await?;
    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": scanner.email,
            "role": "scanner_staff",
        }))
        .await
        .assert_redirect_to("/organizer/team");

    let scanner_member = OrganizerMember::query()
        .filter(OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(scanner.id))
        .first()
        .await?
        .expect("scanner member row must exist");

    // Shared Inertia auth.organizer prop exposes member_role = scanner_staff
    let home = app.get("/").acting_as(&scanner).await.assert_ok().assert_inertia();
    home.scope("auth.organizer", |o| {
        o.equals("id", org.id)
            .equals("name", &org.name)
            .equals("slug", &org.slug)
            .equals("status", "approved")
            .equals("rejection_reason", serde_json::Value::Null)
            .equals("member_role", "scanner_staff")
    });

    // Scanner sees /organizer (200) & /organizer/events/{event} (200)
    let dash = app
        .get("/organizer")
        .acting_as(&scanner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(dash.page().component, "Organizer/Dashboard");
    dash.equals("organizer.id", org.id)
        .equals("member_role", "scanner_staff");

    let show = app
        .get(format!("/organizer/events/{}", event.slug))
        .acting_as(&scanner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(show.page().component, "Organizer/Events/Show");
    show.equals("event.id", event.id).equals("member_role", "scanner_staff");

    // Scanner opens GET check-in console (200) and scans QR + manual ticket (200)
    let checkin_page = app
        .get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(checkin_page.page().component, "Organizer/CheckIn");

    let qr_1 = sign_qr_payload(&app_signing_key(), event.id, &ticket_1.ticket_code);
    let scan_1 = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({ "qr_payload": qr_1 }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_1["outcome"], "checked_in");
    assert_eq!(Ticket::find_or_fail(ticket_1.id).await?.checked_in_by, Some(scanner.id));

    let scan_2 = app
        .post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({ "ticket_code": ticket_2.ticket_code }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_2["outcome"], "checked_in");
    assert_eq!(Ticket::find_or_fail(ticket_2.id).await?.checked_in_by, Some(scanner.id));

    // Scanner receives 403 on ALL event mutations, tier mutations, and team management routes
    app.get("/organizer/events/create")
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.post("/organizer/events")
        .acting_as(&scanner)
        .json(json!({ "title": "Ilegal" }))
        .await
        .assert_forbidden();
    app.get(format!("/organizer/events/{}/edit", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/events/{}", event.slug))
        .acting_as(&scanner)
        .json(json!({ "title": "Diubah Scanner" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/events/{}", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/status", event.slug))
        .acting_as(&scanner)
        .json(json!({ "status": "closed" }))
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/tiers", event.slug))
        .acting_as(&scanner)
        .json(json!({ "name": "Ilegal", "price_idr": 0, "quota": 10 }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/events/{}/tiers/{}", event.slug, tier.id))
        .acting_as(&scanner)
        .json(json!({ "name": "Ilegal", "price_idr": 0, "quota": 10 }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/events/{}/tiers/{}", event.slug, tier.id))
        .acting_as(&scanner)
        .await
        .assert_forbidden();

    app.get("/organizer/team").acting_as(&scanner).await.assert_forbidden();
    app.post("/organizer/team")
        .acting_as(&scanner)
        .json(json!({ "email": buyer.email, "role": "scanner_staff" }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/team/{}", scanner_member.id))
        .acting_as(&scanner)
        .json(json!({ "role": "manager" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/team/{}", scanner_member.id))
        .acting_as(&scanner)
        .await
        .assert_forbidden();

    // Suspended organizer blocks check-in writes (403) while keeping read-only /organizer (200)
    let mut org_susp = org.clone();
    update!(org_susp {
        status: OrganizerStatus::Suspended,
    })
    .await?;

    app.get("/organizer")
        .acting_as(&scanner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_suspended", true);
    app.get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({ "ticket_code": ticket_1.ticket_code }))
        .await
        .assert_forbidden();

    // Reactivate organizer, then remove scanner from team -> immediate revocation (403 / redirect)
    update!(org_susp {
        status: OrganizerStatus::Approved,
    })
    .await?;

    app.delete(format!("/organizer/team/{}", scanner_member.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/organizer/team");

    app.get("/")
        .acting_as(&scanner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("auth.organizer", serde_json::Value::Null);

    app.get("/organizer")
        .acting_as(&scanner)
        .await
        .assert_redirect_to("/organizer/apply");

    app.get(format!("/organizer/events/{}", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.get(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.post(format!("/organizer/events/{}/check-in", event.slug))
        .acting_as(&scanner)
        .json(json!({ "ticket_code": ticket_2.ticket_code }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn organizer_team_manager_can_manage_events_and_checkin_but_not_team_management(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;

    let manager = User::factory().unesa_student().create().await?;
    let outsider = User::factory().unesa_student().create().await?;

    app.post("/organizer/team")
        .acting_as(&owner)
        .json(json!({
            "email": manager.email,
            "role": "manager",
        }))
        .await
        .assert_redirect_to("/organizer/team");

    let manager_member = OrganizerMember::query()
        .filter(OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(manager.id))
        .first()
        .await?
        .expect("manager member row must exist");

    // Manager sees auth.organizer.member_role = manager
    app.get("/")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("auth.organizer.member_role", "manager");

    // Manager accesses dashboard, create form, creates event, adds tier, edits, publishes, and checks in
    app.get("/organizer")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("member_role", "manager");
    app.get("/organizer/events/create")
        .acting_as(&manager)
        .await
        .assert_ok();

    let start_at = laravel::now().plus(6.days()).timestamp().to_string();
    let end_at = laravel::now().plus(6.days()).plus(3.hours()).timestamp().to_string();

    app.post("/organizer/events")
        .acting_as(&manager)
        .form([
            ("title", "Lokakarya Riset Mahasiswa UNESA"),
            ("summary", "Pelatihan penulisan proposal riset dan publikasi ilmiah."),
            (
                "description",
                "Kegiatan pembinaan riset mahasiswa yang dikelola oleh manajer event panitia.",
            ),
            ("category", "seminar_workshop"),
            ("campus_location", "lidah_wetan"),
            ("faculty", "FIP"),
            ("venue_name", "Auditorium FIP Lidah Wetan"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();

    let created_ev = Event::first_where(Event::organizer_id.eq(org.id))
        .await?
        .expect("manager-created event must exist");

    app.post(format!("/organizer/events/{}/tiers", created_ev.slug))
        .acting_as(&manager)
        .form([
            ("name", "Gratis Peserta"),
            ("price_idr", "0"),
            ("quota", "50"),
            ("max_per_order", "2"),
            ("is_active", "true"),
            ("sort_order", "1"),
        ])
        .await
        .assert_redirect();

    let tier = TicketTier::first_where(TicketTier::event_id.eq(created_ev.id))
        .await?
        .expect("tier must exist");

    app.patch(format!("/organizer/events/{}", created_ev.slug))
        .acting_as(&manager)
        .form([
            ("title", "Lokakarya Riset Mahasiswa UNESA 2026"),
            ("summary", "Pelatihan penulisan proposal riset dan publikasi ilmiah."),
            (
                "description",
                "Kegiatan pembinaan riset mahasiswa yang dikelola oleh manajer event panitia.",
            ),
            ("category", "seminar_workshop"),
            ("campus_location", "lidah_wetan"),
            ("faculty", "FIP"),
            ("venue_name", "Gedung Utama FIP UNESA"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
        ])
        .await
        .assert_redirect();

    app.post(format!("/organizer/events/{}/status", created_ev.slug))
        .acting_as(&manager)
        .json(json!({ "status": EventStatus::Published }))
        .await
        .assert_redirect();

    let buyer = User::factory().unesa_student().create().await?;
    let paid_order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &created_ev)
        .for_(Order::ticket_tier, &tier)
        .paid()
        .create()
        .await?;
    let ticket = Ticket::factory()
        .for_(Ticket::order, &paid_order)
        .for_(Ticket::event, &created_ev)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .create()
        .await?;

    app.get(format!("/organizer/events/{}/check-in", created_ev.slug))
        .acting_as(&manager)
        .await
        .assert_ok();
    let scan_res = app
        .post(format!("/organizer/events/{}/check-in", created_ev.slug))
        .acting_as(&manager)
        .json(json!({ "ticket_code": ticket.ticket_code }))
        .await
        .assert_ok()
        .json();
    assert_eq!(scan_res["outcome"], "checked_in");

    // Manager receives 403 on ALL team management routes
    app.get("/organizer/team").acting_as(&manager).await.assert_forbidden();
    app.post("/organizer/team")
        .acting_as(&manager)
        .json(json!({ "email": outsider.email, "role": "scanner_staff" }))
        .await
        .assert_forbidden();
    app.patch(format!("/organizer/team/{}", manager_member.id))
        .acting_as(&manager)
        .json(json!({ "role": "scanner_staff" }))
        .await
        .assert_forbidden();
    app.delete(format!("/organizer/team/{}", manager_member.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    Ok(())
}
