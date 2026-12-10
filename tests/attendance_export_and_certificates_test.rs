use app::domain::unesa::{CampusLocation, EventStatus, Faculty, OrganizerMemberRole, OrganizerStatus};
use app::models::{Certificate, Event, Order, Organizer, OrganizerMember, Ticket, TicketTier, User};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn attendance_csv_export_enforces_roles_bom_order_and_csv_injection_escaping(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let manager = User::factory().unesa_student().create().await?;
    let scanner = User::factory().unesa_student().create().await?;
    let outsider = User::factory().unesa_student().create().await?;

    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let _outsider_org = Organizer::factory()
        .for_(Organizer::user, &outsider)
        .approved()
        .create()
        .await?;

    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: owner.id,
        role: OrganizerMemberRole::Owner,
        invited_by: None::<i64>,
    })
    .await?;
    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: manager.id,
        role: OrganizerMemberRole::Manager,
        invited_by: Some(owner.id),
    })
    .await?;
    laravel::model::create!(OrganizerMember {
        organizer_id: org.id,
        user_id: scanner.id,
        role: OrganizerMemberRole::ScannerStaff,
        invited_by: Some(owner.id),
    })
    .await?;

    let event = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| e.slug("seminar-ekspor-csv-unesa"))
        .create()
        .await?;

    let tier_reg = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.name("Reguler Mahasiswa"))
        .create()
        .await?;
    let tier_vip = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .state(|t, _| t.name("VIP, \"Khusus\""))
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier_reg)
        .paid()
        .state(|o, _| o.quantity(4))
        .create()
        .await?;

    let t1 = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier_reg)
        .for_(Ticket::user, &buyer)
        .checked_in(owner.id)
        .state(|t, _| {
            t.ticket_code("NSV-EXP1-0001")
                .attendee_name("Siti Rahmawati")
                .attendee_nim(Some("23051204001"))
        })
        .create()
        .await?;

    let t2 = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier_vip)
        .for_(Ticket::user, &buyer)
        .state(|t, _| {
            t.ticket_code("NSV-EXP1-0002")
                .attendee_name("=CMD()|'/C calc'!A0")
                .attendee_nim(Some("+23051204002"))
        })
        .create()
        .await?;

    let t3 = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier_reg)
        .for_(Ticket::user, &buyer)
        .cancelled()
        .state(|t, _| {
            t.ticket_code("NSV-EXP1-0003")
                .attendee_name("-HYPERLINK(\"http://evil\",\"klik\")")
                .attendee_nim(Some("@SUM(1+1)"))
        })
        .create()
        .await?;

    let t4 = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier_reg)
        .for_(Ticket::user, &buyer)
        .state(|t, _| {
            t.ticket_code("NSV-EXP1-0004")
                .attendee_name("\tFormulaTab")
                .attendee_nim(None::<String>)
        })
        .create()
        .await?;

    // Scanner staff and unrelated organizer MUST receive 403
    app.get(format!("/organizer/events/{}/attendees/export", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();
    app.get(format!("/organizer/events/{}/attendees/export", event.slug))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    // Owner receives 200 CSV with UTF-8 BOM, headers, deterministic ID ASC order, and formula escaping
    let owner_res = app
        .get(format!("/organizer/events/{}/attendees/export?format=csv", event.slug))
        .acting_as(&owner)
        .await;
    owner_res.assert_ok();

    let content_type = owner_res.header("content-type").expect("export must set content-type");
    assert!(
        content_type.starts_with("text/csv"),
        "expected text/csv content-type, got {content_type}"
    );
    let content_disp = owner_res
        .header("content-disposition")
        .expect("export must set content-disposition");
    assert!(
        content_disp.contains(".csv"),
        "expected .csv filename in content-disposition: {content_disp}"
    );

    let body = owner_res.text();
    assert!(
        body.starts_with('\u{FEFF}'),
        "exported CSV must begin with UTF-8 BOM for Excel"
    );

    let without_bom = body.trim_start_matches('\u{FEFF}');
    let lines: Vec<&str> = without_bom.split("\r\n").filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.len(), 5, "header + 4 attendee rows expected, got: {lines:?}");
    assert_eq!(
        lines[0],
        "ticket_code,attendee_name,attendee_nim,tier_name,status,checked_in_at"
    );

    // Ordered by tickets.id ASC
    assert!(lines[1].starts_with(&format!(
        "{},Siti Rahmawati,23051204001,Reguler Mahasiswa,valid,",
        t1.ticket_code
    )));
    assert!(!lines[1].ends_with(','), "checked_in_at must be populated for t1");

    // t2: formula prefixes neutralized with leading single quote, comma/quotes in tier escaped
    assert!(lines[2].contains(&format!(
        "{},'=CMD()|'/C calc'!A0,'+23051204002,\"VIP, \"\"Khusus\"\"\",valid,",
        t2.ticket_code
    )));

    // t3: '-' and '@' formula prefixes neutralized and commas quoted
    assert!(lines[3].contains(&format!(
        "{},\"'-HYPERLINK(\"\"http://evil\"\",\"\"klik\"\")\",'@SUM(1+1),Reguler Mahasiswa,cancelled,",
        t3.ticket_code
    )));

    // t4: tab prefix neutralized
    assert!(lines[4].contains(&format!("{},'\tFormulaTab,,Reguler Mahasiswa,valid,", t4.ticket_code)));

    // Manager also receives 200 (and format=xlsx falls back cleanly to CSV)
    let mgr_res = app
        .get(format!("/organizer/events/{}/attendees/export?format=xlsx", event.slug))
        .acting_as(&manager)
        .await;
    mgr_res.assert_ok();
    assert!(mgr_res.text().starts_with('\u{FEFF}'));

    // Suspended organizer: owner/manager can still export read-only, scanner_staff still gets 403
    let mut org_susp = org.clone();
    laravel::model::update!(org_susp {
        status: OrganizerStatus::Suspended,
    })
    .await?;
    app.get(format!("/organizer/events/{}/attendees/export", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok();
    app.get(format!("/organizer/events/{}/attendees/export", event.slug))
        .acting_as(&scanner)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn certificate_pdf_enforces_strict_issuance_guards_idempotency_and_public_verification(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.name("BEM Fakultas Teknik UNESA").slug("bem-ft-unesa"))
        .create()
        .await?;

    let start_at = laravel::now().plus(2.days()).timestamp().to_string();
    let end_at = laravel::now().plus(2.days()).plus(3.hours()).timestamp().to_string();

    // Create event via organizer_events::store with certificate_enabled=false first
    app.post("/organizer/events")
        .acting_as(&owner)
        .form([
            ("title", "Lokakarya Keamanan Siber Kampus"),
            ("summary", "Pelatihan keamanan aplikasi web untuk mahasiswa UNESA."),
            (
                "description",
                "Sesi praktik langsung audit keamanan aplikasi web bersama komunitas.",
            ),
            ("category", "seminar_workshop"),
            ("campus_location", "ketintang"),
            ("faculty", "FT"),
            ("venue_name", "Auditorium Gedung A10 FT"),
            ("audience_type", "public"),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
            ("certificate_enabled", "false"),
        ])
        .await
        .assert_redirect();

    let mut event = Event::first_where(Event::organizer_id.eq(org.id))
        .await?
        .expect("event must exist");
    assert!(!event.certificate_enabled);

    laravel::model::update!(event {
        status: EventStatus::Published,
    })
    .await?;

    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .create()
        .await?;

    let buyer = User::factory().unesa_student().create().await?;
    let other_user = User::factory().unesa_student().create().await?;
    let order = Order::factory()
        .for_(Order::user, &buyer)
        .for_(Order::event, &event)
        .for_(Order::ticket_tier, &tier)
        .free()
        .state(|o, _| o.quantity(3))
        .create()
        .await?;

    let checked_in_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .checked_in(owner.id)
        .state(|t, _| t.attendee_name("Aulia Putri").ticket_code("NSV-CERT-OK01"))
        .create()
        .await?;

    let unchecked_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .state(|t, _| t.attendee_name("Budi Santoso").ticket_code("NSV-NOIN-0002"))
        .create()
        .await?;

    let cancelled_checked_in_ticket = Ticket::factory()
        .for_(Ticket::order, &order)
        .for_(Ticket::event, &event)
        .for_(Ticket::ticket_tier, &tier)
        .for_(Ticket::user, &buyer)
        .checked_in(owner.id)
        .cancelled()
        .state(|t, _| t.attendee_name("Candra Wijaya").ticket_code("NSV-CANC-0003"))
        .create()
        .await?;

    // Guard 1: certificate_enabled == false -> 422 even for valid checked-in ticket
    app.get(format!("/tickets/{}/certificate.pdf", checked_in_ticket.id))
        .acting_as(&buyer)
        .await
        .assert_unprocessable();

    // Enable certificate + custom certificate title override via PATCH /organizer/events/{slug}
    app.patch(format!("/organizer/events/{}", event.slug))
        .acting_as(&owner)
        .form([
            ("title", event.title.as_str()),
            ("summary", event.summary.as_str()),
            ("description", event.description.as_str()),
            ("category", event.category.as_str()),
            ("campus_location", event.campus_location.as_str()),
            ("faculty", event.faculty.as_str()),
            ("venue_name", event.venue_name.as_str()),
            ("audience_type", event.audience_type.as_str()),
            ("start_at", start_at.as_str()),
            ("end_at", end_at.as_str()),
            ("certificate_enabled", "true"),
            (
                "certificate_title_override",
                "Pelatihan Keamanan Aplikasi Web UNESA 2026",
            ),
        ])
        .await
        .assert_redirect();

    let updated_event = Event::find_or_fail(event.id).await?;
    assert!(updated_event.certificate_enabled);
    assert_eq!(
        updated_event.certificate_title_override.as_deref(),
        Some("Pelatihan Keamanan Aplikasi Web UNESA 2026")
    );

    // Guard 2: guest -> redirect to login; different user -> 403
    app.get(format!("/tickets/{}/certificate.pdf", checked_in_ticket.id))
        .await
        .assert_redirect_to("/login");
    app.get(format!("/tickets/{}/certificate.pdf", checked_in_ticket.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();

    // Guard 3: valid ticket without check-in -> 422
    app.get(format!("/tickets/{}/certificate.pdf", unchecked_ticket.id))
        .acting_as(&buyer)
        .await
        .assert_unprocessable();

    // Guard 4: cancelled ticket (even with checked_in_at) -> 422
    app.get(format!("/tickets/{}/certificate.pdf", cancelled_checked_in_ticket.id))
        .acting_as(&buyer)
        .await
        .assert_unprocessable();

    // Success: valid + checked_in + certificate_enabled -> 200 PDF
    let pdf_res_1 = app
        .get(format!("/tickets/{}/certificate.pdf", checked_in_ticket.id))
        .acting_as(&buyer)
        .await;
    pdf_res_1.assert_ok().assert_download("sertifikat-NSV-CERT-OK01.pdf");

    let pdf_ct = pdf_res_1.header("content-type").expect("PDF content-type header");
    assert_eq!(pdf_ct, "application/pdf");

    let pdf_text = pdf_res_1.text();
    assert!(pdf_text.starts_with("%PDF-"), "PDF must start with %PDF- header");
    assert!(pdf_text.contains("%%EOF"), "PDF must include %%EOF trailer");
    assert!(pdf_text.contains("SERTIFIKAT PARTISIPASI"));
    assert!(pdf_text.contains("Aulia Putri"));
    assert!(pdf_text.contains("Pelatihan Keamanan Aplikasi Web UNESA 2026"));
    assert!(pdf_text.contains("BEM Fakultas Teknik UNESA"));
    assert!(pdf_text.contains("NSV-CERT-"));
    assert!(!pdf_text.to_ascii_lowercase().contains("resmi unesa"));
    assert!(!pdf_text.contains('—'));
    assert!(!pdf_text.contains('–'));

    let cert = Certificate::first_where(Certificate::ticket_id.eq(checked_in_ticket.id))
        .await?
        .expect("certificate record must be created");
    assert!(cert.certificate_code.starts_with("NSV-CERT-"));
    assert_eq!(cert.recipient_name, "Aulia Putri");
    assert_eq!(cert.event_id, event.id);
    assert_eq!(cert.user_id, buyer.id);

    // Idempotency: second request reuses exact same certificate_code and row count stays 1
    let pdf_res_2 = app
        .get(format!("/tickets/{}/certificate.pdf", checked_in_ticket.id))
        .acting_as(&buyer)
        .await;
    pdf_res_2.assert_ok();
    let pdf_text_2 = pdf_res_2.text();
    assert!(pdf_text_2.contains(&cert.certificate_code));

    let cert_count = Certificate::query()
        .filter(Certificate::ticket_id.eq(checked_in_ticket.id))
        .count()
        .await?;
    assert_eq!(cert_count, 1);

    // Ensure /tickets Inertia props only mark checked-in valid ticket eligible
    let tickets_page = app.get("/tickets").acting_as(&buyer).await.assert_ok().assert_inertia();
    assert_eq!(tickets_page.page().component, "Tickets/Index");
    let ticket_props = tickets_page.page().props["tickets"].as_array().expect("tickets array");
    let eligible_codes: Vec<&str> = ticket_props
        .iter()
        .filter(|t| t["certificate_eligible"] == true)
        .filter_map(|t| t["ticket_code"].as_str())
        .collect();
    assert_eq!(eligible_codes, vec!["NSV-CERT-OK01"]);

    // Public verification page GET /certificates/{certificate_code}
    let verify_page = app
        .get(format!("/certificates/{}", cert.certificate_code))
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(verify_page.page().component, "Certificates/Verify");
    verify_page
        .equals("certificate.certificate_code", cert.certificate_code.as_str())
        .equals("certificate.recipient_name", "Aulia Putri")
        .equals(
            "certificate.event.certificate_title",
            "Pelatihan Keamanan Aplikasi Web UNESA 2026",
        )
        .equals("certificate.organizer.name", "BEM Fakultas Teknik UNESA")
        .equals("certificate.organizer.slug", "bem-ft-unesa")
        .equals("certificate.event.campus_location", CampusLocation::Ketintang.as_str())
        .equals("certificate.event.faculty", Faculty::FT.as_str())
        .missing("certificate.user_id")
        .missing("certificate.organizer.user_id");

    // Unknown certificate code returns 404
    app.get("/certificates/NSV-CERT-0000-NONE").await.assert_not_found();

    Ok(())
}
