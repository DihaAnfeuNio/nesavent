use app::domain::unesa::{AudienceType, CampusLocation, EventCategory, EventStatus, Faculty};
use app::models::{Event, Organizer, TicketTier, User};
use laravel::testing::prelude::*;

fn catalog_slugs(props: &serde_json::Map<String, serde_json::Value>) -> Vec<String> {
    props["events"]
        .as_array()
        .expect("events prop must be an array")
        .iter()
        .map(|ev| ev["slug"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[laravel::test]
async fn public_catalog_lists_only_published_events_of_approved_organizers(app: Application) -> laravel::Result<()> {
    let org_owner = User::factory().unesa_student().create().await?;
    let approved_org = Organizer::factory()
        .for_(Organizer::user, &org_owner)
        .approved()
        .create()
        .await?;

    let published_ev = Event::factory()
        .for_(Event::organizer, &approved_org)
        .published()
        .state(|e, _| e.title("Seminar Publik Resmi UNESA"))
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &published_ev)
        .free()
        .state(|t, _| t.quota(100))
        .create()
        .await?;

    Event::factory()
        .for_(Event::organizer, &approved_org)
        .state(|e, _| e.status(EventStatus::Draft).title("Draf Internal"))
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &approved_org)
        .closed()
        .state(|e, _| e.title("Event Sudah Tutup"))
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &approved_org)
        .cancelled()
        .state(|e, _| e.title("Event Dibatalkan"))
        .create()
        .await?;

    let suspended_owner = User::factory().unesa_student().create().await?;
    let suspended_org = Organizer::factory()
        .for_(Organizer::user, &suspended_owner)
        .suspended()
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &suspended_org)
        .published()
        .state(|e, _| e.title("Event Organizer Ditangguhkan"))
        .create()
        .await?;

    let pending_owner = User::factory().unesa_student().create().await?;
    let pending_org = Organizer::factory()
        .for_(Organizer::user, &pending_owner)
        .create()
        .await?;
    Event::factory()
        .for_(Event::organizer, &pending_org)
        .published()
        .state(|e, _| e.title("Event Organizer Pending"))
        .create()
        .await?;

    let home_page = app.get("/").await.assert_ok().assert_inertia();
    assert_eq!(home_page.page().component, "Home");
    let banner_slugs: Vec<String> = home_page.page().props["featured_banners"]
        .as_array()
        .expect("featured_banners must be an array")
        .iter()
        .map(|ev| ev["slug"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(banner_slugs, vec![published_ev.slug.clone()]);
    let recommended_slugs: Vec<String> = home_page.page().props["recommended_events"]
        .as_array()
        .expect("recommended_events must be an array")
        .iter()
        .map(|ev| ev["slug"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(recommended_slugs, vec![published_ev.slug.clone()]);
    home_page
        .equals("total_published_events", 1)
        .has("categories.5")
        .has("campuses.4");

    let catalog_page = app.get("/events").await.assert_ok().assert_inertia();
    assert_eq!(catalog_page.page().component, "Events/Index");
    let slugs = catalog_slugs(&catalog_page.page().props);
    assert_eq!(slugs, vec![published_ev.slug.clone()]);
    catalog_page
        .has("events.0.organizer.name")
        .has("options.campuses")
        .has("filters");

    Ok(())
}

#[laravel::test]
async fn public_catalog_filters_by_campus_faculty_category_audience_price_and_search(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .state(|o, _| o.name("BEM FT UNESA"))
        .create()
        .await?;

    let ev_rust = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.title("Workshop Rust Kampus Ketintang")
                .campus_location(CampusLocation::Ketintang)
                .faculty(Faculty::FT)
                .category(EventCategory::SeminarWorkshop)
                .audience_type(AudienceType::UnesaOnly)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_rust)
        .free()
        .create()
        .await?;

    let ev_tari = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.title("Pagelaran Tari Sawunggaling")
                .campus_location(CampusLocation::LidahWetan)
                .faculty(Faculty::FBS)
                .category(EventCategory::SeniBudaya)
                .audience_type(AudienceType::Public)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_tari)
        .paid(50_000)
        .create()
        .await?;

    let ev_sains = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.title("Olimpiade Sains Mahasiswa")
                .campus_location(CampusLocation::Ketintang)
                .faculty(Faculty::FMIPA)
                .category(EventCategory::KompetisiLomba)
                .audience_type(AudienceType::UnesaOnly)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_sains)
        .paid(35_000)
        .create()
        .await?;

    let ev_webinar = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .state(|e, _| {
            e.title("Webinar Karier Alumni UNESA")
                .campus_location(CampusLocation::Online)
                .faculty(Faculty::LINTAS_FAKULTAS)
                .category(EventCategory::OrganisasiPelatihan)
                .audience_type(AudienceType::Public)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_webinar)
        .free()
        .create()
        .await?;

    let p_campus = app.get("/events?campus=ketintang").await.assert_ok().assert_inertia();
    let slugs = catalog_slugs(&p_campus.page().props);
    assert_eq!(slugs.len(), 2);
    assert!(slugs.contains(&ev_rust.slug));
    assert!(slugs.contains(&ev_sains.slug));

    let p_faculty = app.get("/events?faculty=FT").await.assert_ok().assert_inertia();
    assert_eq!(catalog_slugs(&p_faculty.page().props), vec![ev_rust.slug.clone()]);

    let p_cat = app
        .get("/events?category=seni_budaya")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(catalog_slugs(&p_cat.page().props), vec![ev_tari.slug.clone()]);

    let p_aud = app
        .get("/events?audience=unesa_only")
        .await
        .assert_ok()
        .assert_inertia();
    let aud_slugs = catalog_slugs(&p_aud.page().props);
    assert_eq!(aud_slugs.len(), 2);
    assert!(aud_slugs.contains(&ev_rust.slug));
    assert!(aud_slugs.contains(&ev_sains.slug));

    let p_free = app.get("/events?price_type=free").await.assert_ok().assert_inertia();
    let free_slugs = catalog_slugs(&p_free.page().props);
    assert_eq!(free_slugs.len(), 2);
    assert!(free_slugs.contains(&ev_rust.slug));
    assert!(free_slugs.contains(&ev_webinar.slug));

    let p_paid = app.get("/events?price_type=paid").await.assert_ok().assert_inertia();
    let paid_slugs = catalog_slugs(&p_paid.page().props);
    assert_eq!(paid_slugs.len(), 2);
    assert!(paid_slugs.contains(&ev_tari.slug));
    assert!(paid_slugs.contains(&ev_sains.slug));

    let p_q = app.get("/events?q=Sawunggaling").await.assert_ok().assert_inertia();
    assert_eq!(catalog_slugs(&p_q.page().props), vec![ev_tari.slug.clone()]);

    let p_combo = app
        .get("/events?campus=ketintang&audience=unesa_only&price_type=free")
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(catalog_slugs(&p_combo.page().props), vec![ev_rust.slug]);

    Ok(())
}

#[laravel::test]
async fn public_catalog_event_detail_handles_status_banners_eligibility_and_draft_privacy(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().unesa_student().create().await?;
    let org = Organizer::factory()
        .for_(Organizer::user, &owner)
        .approved()
        .create()
        .await?;
    let ev_pub = Event::factory()
        .for_(Event::organizer, &org)
        .published()
        .create()
        .await?;

    TicketTier::factory()
        .for_(TicketTier::event, &ev_pub)
        .state(|t, _| {
            t.name("Reguler")
                .quota(20)
                .sold_count(5)
                .reserved_count(3)
                .is_active(true)
        })
        .create()
        .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &ev_pub)
        .state(|t, _| t.name("Tersembunyi").is_active(false))
        .create()
        .await?;

    // Guest detail check
    let guest_page = app
        .get(format!("/events/{}", ev_pub.slug))
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(guest_page.page().component, "Events/Show");
    guest_page
        .equals("status_banner", serde_json::Value::Null)
        .equals("can_checkout", true)
        .equals("user_unesa_eligible", false)
        .equals("tiers.0.available_quota", 12)
        .has("organizer.name");
    assert_eq!(guest_page.page().props["tiers"].as_array().map(|a| a.len()), Some(1));

    // Non-UNESA user vs UNESA student
    let guest_user = User::factory().create().await?;
    app.get(format!("/events/{}", ev_pub.slug))
        .acting_as(&guest_user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user_unesa_eligible", false);

    let student = User::factory().unesa_student().create().await?;
    app.get(format!("/events/{}", ev_pub.slug))
        .acting_as(&student)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user_unesa_eligible", true);

    // Closed event
    let ev_closed = Event::factory().for_(Event::organizer, &org).closed().create().await?;
    app.get(format!("/events/{}", ev_closed.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status_banner", "closed")
        .equals("can_checkout", false);

    // Cancelled event
    let ev_cancelled = Event::factory()
        .for_(Event::organizer, &org)
        .cancelled()
        .create()
        .await?;
    app.get(format!("/events/{}", ev_cancelled.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status_banner", "cancelled")
        .equals("can_checkout", false);

    // Suspended organizer's published event
    let susp_owner = User::factory().unesa_student().create().await?;
    let susp_org = Organizer::factory()
        .for_(Organizer::user, &susp_owner)
        .suspended()
        .create()
        .await?;
    let ev_susp = Event::factory()
        .for_(Event::organizer, &susp_org)
        .published()
        .create()
        .await?;
    app.get(format!("/events/{}", ev_susp.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status_banner", "organizer_suspended")
        .equals("can_checkout", false);

    // Draft event is 404 for guests and non-owners, previewable with banner for owner
    let ev_draft = Event::factory().for_(Event::organizer, &org).create().await?;
    app.get(format!("/events/{}", ev_draft.slug)).await.assert_not_found();
    app.get(format!("/events/{}", ev_draft.slug))
        .acting_as(&student)
        .await
        .assert_not_found();
    app.get(format!("/events/{}", ev_draft.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status_banner", "draft")
        .equals("can_checkout", false);

    Ok(())
}
