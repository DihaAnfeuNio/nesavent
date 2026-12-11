use app::database::seed_dev_data;
use app::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrderStatus, OrgType, OrganizerStatus,
    PaymentMethod, TicketStatus, UserRole, is_unesa_eligible, is_valid_nim, unesa_reference_options,
};
use app::models::{Event, Order, OrderAttendee, Organizer, Ticket, TicketTier, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
fn domain_and_schema_nim_and_unesa_eligibility_validators_work() {
    assert!(is_valid_nim("23051204001"));
    assert!(is_valid_nim("2305120401"));
    assert!(is_valid_nim("230512040012"));
    assert!(!is_valid_nim("12345"));
    assert!(!is_valid_nim("123456789"));
    assert!(!is_valid_nim("1234567890123"));
    assert!(!is_valid_nim("2305120400A"));
    assert!(!is_valid_nim(" 23051204001"));

    assert!(is_unesa_eligible("ani@mhs.unesa.ac.id", None, None));
    assert!(is_unesa_eligible("  ANI@MHS.UNESA.AC.ID ", None, None));
    assert!(is_unesa_eligible("dosen@unesa.ac.id", None, None));
    assert!(!is_unesa_eligible("@unesa.ac.id", None, None));
    assert!(!is_unesa_eligible("budi@fakeunesa.ac.id", None, None));
    assert!(is_unesa_eligible("budi@gmail.com", Some("23051204001"), Some("FT")));
    assert!(is_unesa_eligible("budi@gmail.com", Some("23051204001"), Some("FPsi")));
    assert!(is_unesa_eligible("budi@gmail.com", Some("23051204001"), Some("PSDKU")));
    assert!(is_unesa_eligible(
        "budi@gmail.com",
        Some("23051204001"),
        Some("LINTAS_FAKULTAS")
    ));
    assert!(!is_unesa_eligible("budi@gmail.com", Some("23051204001"), None));
    assert!(!is_unesa_eligible(
        "budi@gmail.com",
        Some("23051204001"),
        Some("FAKULTAS_TIDAK_ADA")
    ));
    assert!(!is_unesa_eligible("budi@gmail.com", Some("123"), Some("FT")));
}

#[laravel::test]
fn domain_and_schema_enums_and_reference_options_match_spec_strings() {
    assert_eq!(serde_json::to_value(CampusLocation::Ketintang).unwrap(), "ketintang");
    assert_eq!(serde_json::to_value(CampusLocation::LidahWetan).unwrap(), "lidah_wetan");
    assert_eq!(serde_json::to_value(CampusLocation::Moestopo).unwrap(), "moestopo");
    assert_eq!(serde_json::to_value(CampusLocation::Magetan).unwrap(), "magetan");
    assert_eq!(serde_json::to_value(CampusLocation::Online).unwrap(), "online");

    assert_eq!(serde_json::to_value(Faculty::FT).unwrap(), "FT");
    assert_eq!(serde_json::to_value(Faculty::FEB).unwrap(), "FEB");
    assert_eq!(serde_json::to_value(Faculty::FPsi).unwrap(), "FPsi");
    assert_eq!(serde_json::to_value(Faculty::PSDKU).unwrap(), "PSDKU");
    assert_eq!(
        serde_json::to_value(Faculty::LINTAS_FAKULTAS).unwrap(),
        "LINTAS_FAKULTAS"
    );

    assert_eq!(
        serde_json::to_value(EventCategory::SeminarWorkshop).unwrap(),
        "seminar_workshop"
    );
    assert_eq!(serde_json::to_value(AudienceType::UnesaOnly).unwrap(), "unesa_only");
    assert_eq!(serde_json::to_value(OrgType::Ukm).unwrap(), "ukm");
    assert_eq!(serde_json::to_value(OrgType::Dpm).unwrap(), "dpm");
    assert_eq!(serde_json::to_value(UserRole::Admin).unwrap(), "admin");
    assert_eq!(serde_json::to_value(OrganizerStatus::Suspended).unwrap(), "suspended");
    assert_eq!(serde_json::to_value(EventStatus::Published).unwrap(), "published");
    assert_eq!(serde_json::to_value(OrderStatus::Expired).unwrap(), "expired");
    assert_eq!(serde_json::to_value(TicketStatus::Valid).unwrap(), "valid");
    assert_eq!(
        serde_json::to_value(PaymentMethod::SimulatedQris).unwrap(),
        "simulated_qris"
    );
    assert_eq!(serde_json::to_value(PaymentMethod::Free).unwrap(), "free");

    let options = unesa_reference_options();
    assert_eq!(options.campuses.len(), 5);
    assert_eq!(options.faculties.len(), 14);
    assert_eq!(options.categories.len(), 6);
    assert_eq!(options.audiences.len(), 2);
    assert_eq!(options.org_types.len(), 6);
    assert!(options.org_types.iter().any(|o| o.value == "dpm"));
    assert!(options.campuses.iter().any(|o| o.value == "moestopo"));
    assert!(options.faculties.iter().any(|o| o.value == "FPsi"));
    assert!(options.faculties.iter().any(|o| o.value == "PSDKU"));
    assert!(options.faculties.iter().any(|o| o.value == "LINTAS_FAKULTAS"));
}

#[laravel::test]
async fn domain_and_schema_tables_indexes_and_ticket_tier_check_constraints(_app: Application) -> laravel::Result<()> {
    for table in ["users", "organizers", "events", "ticket_tiers", "orders", "tickets"] {
        let count = db::query!("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = {table}")
            .scalar::<i64>()
            .await?;
        assert_eq!(count, Some(1), "missing table {table}");
    }

    for index_name in [
        "events_status_campus_location_faculty_category_index",
        "orders_status_expires_at_index",
        "tickets_event_id_ticket_code_index",
    ] {
        let count = db::query!("SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = {index_name}")
            .scalar::<i64>()
            .await?;
        assert_eq!(count, Some(1), "missing index {index_name}");
    }

    let user_cols = db::query!("PRAGMA table_info('users')").select().await?;
    let user_col_names: Vec<String> = user_cols
        .into_iter()
        .filter_map(|row| row.try_get::<String>("name").ok())
        .collect();
    for expected_col in ["role", "nim", "faculty", "study_program", "campus"] {
        assert!(
            user_col_names.iter().any(|c| c == expected_col),
            "users table missing column {expected_col}"
        );
    }

    // Verify DB defaults via #[default] fields when omitted in create!
    let plain_user = create!(User {
        name: "Tamu Umum",
        email: "tamu.default@example.com",
    })
    .await?;
    assert_eq!(plain_user.role, UserRole::User);
    assert!(!plain_user.is_admin());
    assert!(!plain_user.is_unesa_eligible());

    // Verify SQLite foreign keys enforce referential integrity
    let fk_err = db::query!(
        "INSERT INTO organizers (user_id, name, slug, org_type, campus_location, description, contact_info) \
         VALUES (99999999, 'Orphan Org', 'orphan-org', 'ukm', 'ketintang', 'desc', 'contact')"
    )
    .insert()
    .await
    .expect_err("nonexistent user_id must fail foreign key constraint");
    assert!(db::is_foreign_key_violation(&fk_err));

    // Verify 1 user = max 1 organizer (UNIQUE on organizers.user_id) and reviewed_by FK
    let org_owner = User::factory().create().await?;
    let org = Organizer::factory().for_(Organizer::user, &org_owner).create().await?;
    let dup_org_err = db::query!(
        "INSERT INTO organizers (user_id, name, slug, org_type, campus_location, description, contact_info) \
         VALUES ({org_owner.id}, 'Second Org', 'second-org-unique-check', 'ukm', 'ketintang', 'desc', 'contact')"
    )
    .insert()
    .await
    .expect_err("duplicate organizers.user_id must fail UNIQUE constraint");
    assert!(db::is_unique_violation(&dup_org_err));

    let bad_reviewer_err = db::query!("UPDATE organizers SET reviewed_by = 99999999 WHERE id = {org.id}")
        .update()
        .await
        .expect_err("nonexistent organizers.reviewed_by must fail foreign key constraint");
    assert!(db::is_foreign_key_violation(&bad_reviewer_err));

    let event = Event::factory().for_(Event::organizer, &org).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.quota(5).sold_count(2).reserved_count(1))
        .create()
        .await?;
    assert_eq!(tier.available_quota(), 2);

    let order = Order::factory()
        .for_(Order::user, &plain_user)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .create()
        .await?;
    let zero_qty_err = db::query!("UPDATE orders SET quantity = 0 WHERE id = {order.id}")
        .update()
        .await
        .expect_err("orders.quantity < 1 must fail CHECK constraint");
    assert!(db::is_check_violation(&zero_qty_err));

    let neg_unit_price_err = db::query!("UPDATE orders SET unit_price_idr = -1 WHERE id = {order.id}")
        .update()
        .await
        .expect_err("orders.unit_price_idr < 0 must fail CHECK constraint");
    assert!(db::is_check_violation(&neg_unit_price_err));

    let neg_total_err = db::query!("UPDATE orders SET total_idr = -500 WHERE id = {order.id}")
        .update()
        .await
        .expect_err("orders.total_idr < 0 must fail CHECK constraint");
    assert!(db::is_check_violation(&neg_total_err));

    let ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &plain_user)
        .create()
        .await?;
    let bad_checkin_staff_err = db::query!("UPDATE tickets SET checked_in_by = 99999999 WHERE id = {ticket.id}")
        .update()
        .await
        .expect_err("nonexistent tickets.checked_in_by must fail foreign key constraint");
    assert!(db::is_foreign_key_violation(&bad_checkin_staff_err));

    let oversell_err = db::query!("UPDATE ticket_tiers SET reserved_count = 4 WHERE id = {tier.id}")
        .update()
        .await
        .expect_err("sold_count (2) + reserved_count (4) > quota (5) must fail CHECK constraint");
    assert!(db::is_check_violation(&oversell_err));

    let negative_reserved_err = db::query!("UPDATE ticket_tiers SET reserved_count = -1 WHERE id = {tier.id}")
        .update()
        .await
        .expect_err("negative reserved_count must fail CHECK constraint");
    assert!(db::is_check_violation(&negative_reserved_err));

    let negative_sold_err = db::query!("UPDATE ticket_tiers SET sold_count = -1 WHERE id = {tier.id}")
        .update()
        .await
        .expect_err("negative sold_count must fail CHECK constraint");
    assert!(db::is_check_violation(&negative_sold_err));

    let zero_quota_err =
        db::query!("UPDATE ticket_tiers SET quota = 0, sold_count = 0, reserved_count = 0 WHERE id = {tier.id}")
            .update()
            .await
            .expect_err("quota < 1 must fail CHECK constraint");
    assert!(db::is_check_violation(&zero_quota_err));

    let negative_price_err = db::query!("UPDATE ticket_tiers SET price_idr = -1000 WHERE id = {tier.id}")
        .update()
        .await
        .expect_err("negative price_idr must fail CHECK constraint");
    assert!(db::is_check_violation(&negative_price_err));

    let zero_max_order_err = db::query!("UPDATE ticket_tiers SET max_per_order = 0 WHERE id = {tier.id}")
        .update()
        .await
        .expect_err("max_per_order < 1 must fail CHECK constraint");
    assert!(db::is_check_violation(&zero_max_order_err));

    Ok(())
}

#[laravel::test]
async fn domain_and_schema_models_eager_loading_and_enum_roundtrip(_app: Application) -> laravel::Result<()> {
    let buyer = User::factory().unesa_student().create().await?;
    assert!(buyer.is_unesa_eligible());

    let organizer = Organizer::factory()
        .approved()
        .state(|o, _| {
            o.faculty(Some(Faculty::LINTAS_FAKULTAS))
                .campus_location(CampusLocation::LidahWetan)
        })
        .create()
        .await?;
    let event = Event::factory()
        .for_(Event::organizer, &organizer)
        .published()
        .state(|e, _| {
            e.faculty(Faculty::FPsi)
                .campus_location(CampusLocation::LidahWetan)
                .audience_type(AudienceType::UnesaOnly)
        })
        .create()
        .await?;
    let tier = TicketTier::factory().for_(TicketTier::event, &event).create().await?;
    let attendees_json = serde_json::to_string(&[OrderAttendee {
        name: buyer.name.clone(),
        nim: buyer.nim.clone(),
        custom_answers: Default::default(),
    }])
    .expect("serialize attendees");
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .state(move |o, _| o.attendees_json(&attendees_json))
        .paid()
        .create()
        .await?;
    let ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .create()
        .await?;

    let loaded_event = Event::query()
        .with((Event::organizer, Event::ticket_tiers))
        .find_or_fail(event.id)
        .await?;
    assert_eq!(loaded_event.faculty, Faculty::FPsi);
    assert_eq!(loaded_event.campus_location, CampusLocation::LidahWetan);
    assert_eq!(loaded_event.audience_type, AudienceType::UnesaOnly);
    assert_eq!(loaded_event.organizer.id, organizer.id);
    assert_eq!(loaded_event.ticket_tiers.len(), 1);
    assert_eq!(loaded_event.ticket_tiers[0].id, tier.id);

    let loaded_order = Order::query()
        .with((Order::user, Order::event, Order::ticket_tier, Order::tickets))
        .find_or_fail(order.id)
        .await?;
    assert_eq!(loaded_order.user.id, buyer.id);
    assert_eq!(loaded_order.event.id, event.id);
    assert_eq!(loaded_order.ticket_tier.id, tier.id);
    assert_eq!(loaded_order.tickets.len(), 1);
    assert_eq!(loaded_order.tickets[0].id, ticket.id);
    assert_eq!(loaded_order.attendees().expect("parse attendees").len(), 1);

    let loaded_ticket = Ticket::query()
        .with((Ticket::order, Ticket::event, Ticket::ticket_tier, Ticket::user))
        .find_or_fail(ticket.id)
        .await?;
    assert_eq!(loaded_ticket.status, TicketStatus::Valid);
    assert_eq!(loaded_ticket.order.id, order.id);

    // Assert raw SQLite TEXT column values stored by #[derive(Enum)]
    let raw_event =
        db::query!("SELECT faculty, campus_location, audience_type, status FROM events WHERE id = {event.id}")
            .select_one()
            .await?
            .expect("raw event row must exist");
    assert_eq!(raw_event.try_get::<String>("faculty")?, "FPsi");
    assert_eq!(raw_event.try_get::<String>("campus_location")?, "lidah_wetan");
    assert_eq!(raw_event.try_get::<String>("audience_type")?, "unesa_only");
    assert_eq!(raw_event.try_get::<String>("status")?, "published");

    let raw_org = db::query!("SELECT faculty, campus_location, status FROM organizers WHERE id = {organizer.id}")
        .select_one()
        .await?
        .expect("raw organizer row must exist");
    assert_eq!(
        raw_org.try_get::<Option<String>>("faculty")?,
        Some("LINTAS_FAKULTAS".to_string())
    );
    assert_eq!(raw_org.try_get::<String>("campus_location")?, "lidah_wetan");
    assert_eq!(raw_org.try_get::<String>("status")?, "approved");

    let raw_order = db::query!("SELECT status, payment_method FROM orders WHERE id = {order.id}")
        .select_one()
        .await?
        .expect("raw order row must exist");
    assert_eq!(raw_order.try_get::<String>("status")?, "paid");
    assert_eq!(raw_order.try_get::<String>("payment_method")?, "simulated_qris");

    let raw_ticket = db::query!("SELECT status FROM tickets WHERE id = {ticket.id}")
        .select_one()
        .await?
        .expect("raw ticket row must exist");
    assert_eq!(raw_ticket.try_get::<String>("status")?, "valid");

    Ok(())
}

#[laravel::test]
async fn domain_and_schema_dev_seeder_is_idempotent_and_seeds_unesa_ecosystem(
    _app: Application,
) -> laravel::Result<()> {
    seed_dev_data().await?;

    let admin_count_1 = User::query().filter(User::role.eq(UserRole::Admin)).count().await?;
    let org_count_1 = Organizer::query()
        .filter(Organizer::status.eq(OrganizerStatus::Approved))
        .count()
        .await?;
    let event_count_1 = Event::query()
        .filter(Event::status.eq(EventStatus::Published))
        .count()
        .await?;
    let tier_count_1 = TicketTier::query().count().await?;
    let user_count_1 = User::query().count().await?;

    seed_dev_data().await?;

    assert_eq!(admin_count_1, 1);
    assert_eq!(org_count_1, 2);
    assert!(event_count_1 >= 5);
    assert_eq!(User::query().count().await?, user_count_1);
    assert_eq!(User::query().filter(User::role.eq(UserRole::Admin)).count().await?, 1);
    assert_eq!(
        Organizer::query()
            .filter(Organizer::status.eq(OrganizerStatus::Approved))
            .count()
            .await?,
        2
    );
    assert_eq!(
        Event::query()
            .filter(Event::status.eq(EventStatus::Published))
            .count()
            .await?,
        event_count_1
    );
    assert_eq!(TicketTier::query().count().await?, tier_count_1);

    let admin = User::query()
        .filter(User::email.eq("admin@unesa.ac.id"))
        .first()
        .await?
        .expect("seeded admin must exist");
    assert!(admin.is_admin());
    assert!(admin.password.is_none());
    assert!(admin.email_verified_at.is_some());

    let student = User::query()
        .filter(User::email.eq("mahasiswa@mhs.unesa.ac.id"))
        .first()
        .await?
        .expect("seeded UNESA student must exist");
    assert_eq!(student.role, UserRole::User);
    assert!(student.password.is_none());
    assert!(student.email_verified_at.is_some());
    assert!(is_valid_nim(student.nim.as_deref().unwrap_or_default()));
    assert_eq!(student.faculty, Some(Faculty::FT));
    assert_eq!(student.campus, Some(CampusLocation::Ketintang));

    let events = Event::query()
        .with(Event::ticket_tiers)
        .filter(Event::status.eq(EventStatus::Published))
        .get()
        .await?;
    for campus in CampusLocation::ALL {
        assert!(
            events.iter().any(|e| e.campus_location == *campus),
            "expected at least one published event for campus {:?}",
            campus
        );
    }
    assert!(
        events
            .iter()
            .any(|e| e.faculty == Faculty::FKP && e.campus_location == CampusLocation::Moestopo)
    );
    assert!(
        events
            .iter()
            .any(|e| e.faculty == Faculty::PSDKU && e.campus_location == CampusLocation::Magetan)
    );
    assert!(events.iter().any(|e| e.ticket_tiers.iter().any(|t| t.price_idr == 0)));
    assert!(events.iter().any(|e| e.ticket_tiers.iter().any(|t| t.price_idr > 0)));

    Ok(())
}
