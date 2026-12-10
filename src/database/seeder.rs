use laravel::model::create;
use laravel::time::{Dates, ToSpan};

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventCategory, EventStatus, Faculty, OrgType, OrganizerMemberRole, OrganizerStatus,
    UserRole,
};
use crate::models::{Event, Organizer, OrganizerMember, TicketTier, User};

struct SeedTier<'a> {
    name: &'a str,
    description: &'a str,
    price_idr: i64,
    quota: i64,
    max_per_order: i64,
    sort_order: i64,
}

struct SeedEvent<'a> {
    organizer_id: i64,
    title: &'a str,
    slug: &'a str,
    summary: &'a str,
    description: &'a str,
    category: EventCategory,
    campus_location: CampusLocation,
    faculty: Faculty,
    venue_name: &'a str,
    audience_type: AudienceType,
    days_from_now: i64,
    duration_hours: i64,
    tiers: &'a [SeedTier<'a>],
}

/// Seeds idempotent UNESA development accounts, approved organizers, events, and ticket tiers.
pub async fn seed_dev_data() -> laravel::Result<()> {
    let now = laravel::now();
    let verified_at = now.timestamp();

    let admin = User::first_or_create(
        User::email.eq("admin@unesa.ac.id"),
        create!(User {
            name: "Admin Nesavent UNESA",
            email_verified_at: Some(verified_at),
            password: "password",
            role: UserRole::Admin,
            ..
        }),
    )
    .await?;

    let bem_ft_owner = User::first_or_create(
        User::email.eq("bem.ft@unesa.ac.id"),
        create!(User {
            name: "Pengurus BEM FT UNESA",
            email_verified_at: Some(verified_at),
            password: "password",
            role: UserRole::User,
            faculty: Some(Faculty::FT),
            campus: Some(CampusLocation::Ketintang),
            ..
        }),
    )
    .await?;

    let ukm_tari_owner = User::first_or_create(
        User::email.eq("ukm.tari@unesa.ac.id"),
        create!(User {
            name: "Pengurus UKM Tari & Seni UNESA",
            email_verified_at: Some(verified_at),
            password: "password",
            role: UserRole::User,
            faculty: Some(Faculty::LINTAS_FAKULTAS),
            campus: Some(CampusLocation::LidahWetan),
            ..
        }),
    )
    .await?;

    let _student = User::first_or_create(
        User::email.eq("mahasiswa@mhs.unesa.ac.id"),
        create!(User {
            name: "Raka Pratama Putra",
            email_verified_at: Some(verified_at),
            password: "password",
            role: UserRole::User,
            nim: Some("23051204001".to_string()),
            faculty: Some(Faculty::FT),
            study_program: Some("S1 Teknik Informatika".to_string()),
            campus: Some(CampusLocation::Ketintang),
            ..
        }),
    )
    .await?;

    let bem_ft = Organizer::first_or_create(
        Organizer::slug.eq("bem-fakultas-teknik-unesa"),
        create!(Organizer {
            user_id: bem_ft_owner.id,
            name: "BEM Fakultas Teknik UNESA",
            org_type: OrgType::Bem,
            faculty: Some(Faculty::FT),
            campus_location: CampusLocation::Ketintang,
            description: "Badan Eksekutif Mahasiswa Fakultas Teknik UNESA Kampus Ketintang yang mewadahi kegiatan teknologi, riset, dan inovasi mahasiswa.",
            contact_info: "bemft@unesa.ac.id / IG @bemft_unesa",
            status: OrganizerStatus::Approved,
            reviewed_by: Some(admin.id),
            reviewed_at: Some(verified_at),
            ..
        }),
    )
    .await?;

    let ukm_tari = Organizer::first_or_create(
        Organizer::slug.eq("ukm-tari-seni-unesa"),
        create!(Organizer {
            user_id: ukm_tari_owner.id,
            name: "UKM Tari & Seni UNESA",
            org_type: OrgType::Ukm,
            faculty: Some(Faculty::LINTAS_FAKULTAS),
            campus_location: CampusLocation::LidahWetan,
            description: "Unit Kegiatan Mahasiswa bidang seni tari, musik, dan pertunjukan budaya Universitas Negeri Surabaya di Kampus Lidah Wetan.",
            contact_info: "ukmtari@unesa.ac.id / IG @ukmtariseni_unesa",
            status: OrganizerStatus::Approved,
            reviewed_by: Some(admin.id),
            reviewed_at: Some(verified_at),
            ..
        }),
    )
    .await?;

    for (org, owner) in [(&bem_ft, &bem_ft_owner), (&ukm_tari, &ukm_tari_owner)] {
        OrganizerMember::first_or_create(
            OrganizerMember::organizer_id.eq(org.id) & OrganizerMember::user_id.eq(owner.id),
            create!(OrganizerMember {
                role: OrganizerMemberRole::Owner,
                invited_by: None::<i64>,
                ..
            }),
        )
        .await?;
    }

    let events = [
        SeedEvent {
            organizer_id: bem_ft.id,
            title: "UNESA TechFest & Seminar Nasional AI 2026",
            slug: "unesa-techfest-seminar-ai-2026",
            summary: "Seminar nasional kecerdasan buatan, pameran karya mahasiswa FT, dan sesi praktik pengembangan aplikasi bersama praktisi industri.",
            description: "Rangkaian acara tahunan BEM Fakultas Teknik UNESA di Kampus Ketintang. Peserta mendapatkan akses seminar utama, pameran proyek rekayasa perangkat lunak, serta sesi tanya jawab karir teknologi.",
            category: EventCategory::SeminarWorkshop,
            campus_location: CampusLocation::Ketintang,
            faculty: Faculty::FT,
            venue_name: "Auditorium Gedung A10 Fakultas Teknik, Kampus Ketintang",
            audience_type: AudienceType::Public,
            days_from_now: 10,
            duration_hours: 5,
            tiers: &[
                SeedTier {
                    name: "Mahasiswa UNESA (Gratis)",
                    description: "Kuota khusus civitas UNESA dengan akses area seminar utama.",
                    price_idr: 0,
                    quota: 150,
                    max_per_order: 2,
                    sort_order: 1,
                },
                SeedTier {
                    name: "Reguler Umum",
                    description: "Tiket masuk seminar dan area pameran inovasi FT UNESA.",
                    price_idr: 35_000,
                    quota: 100,
                    max_per_order: 4,
                    sort_order: 2,
                },
                SeedTier {
                    name: "VIP Workshop + Sertifikat",
                    description: "Termasuk sesi workshop praktis, snack, dan e-sertifikat.",
                    price_idr: 85_000,
                    quota: 40,
                    max_per_order: 2,
                    sort_order: 3,
                },
            ],
        },
        SeedEvent {
            organizer_id: ukm_tari.id,
            title: "Gema Budaya & Konser Nusantara UNESA",
            slug: "gema-budaya-konser-nusantara-unesa",
            summary: "Pertunjukan kolaborasi tari tradisional Jawa Timur, orkestra kampus, dan bintang tamu musik akustik di Graha UNESA.",
            description: "Pagelaran seni lintas angkatan persembahan UKM Tari & Seni UNESA bersama mahasiswa FBS Kampus Lidah Wetan untuk merayakan kekayaan seni pertunjukan Nusantara.",
            category: EventCategory::KonserHiburan,
            campus_location: CampusLocation::LidahWetan,
            faculty: Faculty::FBS,
            venue_name: "Gedung Pertunjukan Graha UNESA, Kampus Lidah Wetan",
            audience_type: AudienceType::Public,
            days_from_now: 16,
            duration_hours: 4,
            tiers: &[
                SeedTier {
                    name: "Presale Festival",
                    description: "Harga hemat gelombang awal untuk area tribun festival.",
                    price_idr: 25_000,
                    quota: 120,
                    max_per_order: 4,
                    sort_order: 1,
                },
                SeedTier {
                    name: "Reguler Tribun",
                    description: "Kursi tribun utama dengan jarak pandang penuh ke panggung.",
                    price_idr: 45_000,
                    quota: 200,
                    max_per_order: 4,
                    sort_order: 2,
                },
                SeedTier {
                    name: "VIP Front Row",
                    description: "Area barisan depan panggung lengkap dengan suvenir acara.",
                    price_idr: 95_000,
                    quota: 50,
                    max_per_order: 2,
                    sort_order: 3,
                },
            ],
        },
        SeedEvent {
            organizer_id: bem_ft.id,
            title: "Pekan Kompetisi Inovasi & E-Sport PSDKU Magetan",
            slug: "pekan-kompetisi-inovasi-esport-magetan",
            summary: "Ajang kompetisi e-sport antar mahasiswa dan pameran karya kreatif kampus PSDKU UNESA Kampus 5 Magetan.",
            description: "Turnamen mahasiswa UNESA di Kampus 5 Magetan yang mempertemukan tim fakultas dan PSDKU dalam kompetisi Mobile Legends, Valorant, serta ekshibisi teknologi terapan.",
            category: EventCategory::OlahragaEsport,
            campus_location: CampusLocation::Magetan,
            faculty: Faculty::PSDKU,
            venue_name: "Aula Utama Kampus 5 UNESA Magetan",
            audience_type: AudienceType::UnesaOnly,
            days_from_now: 21,
            duration_hours: 7,
            tiers: &[
                SeedTier {
                    name: "Suporter Civitas UNESA (Gratis)",
                    description: "Tiket menonton langsung di aula untuk mahasiswa dan civitas UNESA.",
                    price_idr: 0,
                    quota: 100,
                    max_per_order: 2,
                    sort_order: 1,
                },
                SeedTier {
                    name: "Slot Peserta Turnamen",
                    description: "Registrasi slot pemain peserta kompetisi kampus.",
                    price_idr: 50_000,
                    quota: 32,
                    max_per_order: 2,
                    sort_order: 2,
                },
            ],
        },
        SeedEvent {
            organizer_id: ukm_tari.id,
            title: "Pelatihan Manajemen Organisasi & Desain Kreatif Kampus",
            slug: "pelatihan-manajemen-organisasi-desain-kreatif",
            summary: "Kelas daring interaktif bagi fungsionaris UKM, BEM, dan HIMA UNESA untuk merancang publikasi acara dan tata kelola panitia.",
            description: "Pelatihan daring terstruktur bagi aktivis organisasi kemahasiswaan UNESA yang membahas perencanaan timeline event, strategi publikasi visual, dan koordinasi hari-H.",
            category: EventCategory::OrganisasiPelatihan,
            campus_location: CampusLocation::Online,
            faculty: Faculty::LINTAS_FAKULTAS,
            venue_name: "Zoom Meeting & Live Streaming Nesavent",
            audience_type: AudienceType::UnesaOnly,
            days_from_now: 7,
            duration_hours: 3,
            tiers: &[
                SeedTier {
                    name: "Akses Webinar Gratis",
                    description: "Akses penuh sesi daring dan materi presentasi PDF.",
                    price_idr: 0,
                    quota: 300,
                    max_per_order: 1,
                    sort_order: 1,
                },
                SeedTier {
                    name: "Paket E-Modul & Mentoring",
                    description: "Akses rekaman ulang, templat proposal acara, dan sesi klinik.",
                    price_idr: 20_000,
                    quota: 80,
                    max_per_order: 2,
                    sort_order: 2,
                },
            ],
        },
        SeedEvent {
            organizer_id: bem_ft.id,
            title: "Expo Inovasi Ketahanan Pangan & Urban Farming FKP UNESA",
            slug: "expo-inovasi-ketahanan-pangan-fkp-unesa",
            summary: "Pameran riset teknologi pangan, akuakultur, agribisnis digital, dan workshop urban farming di Kampus 3 UNESA Moestopo.",
            description: "Agenda kolaborasi mahasiswa Fakultas Ketahanan Pangan (FKP) UNESA di Kampus 3 Moestopo Surabaya yang menampilkan inovasi pengolahan pangan lokal, akuakultur berkelanjutan, serta pelatihan hidroponik praktis.",
            category: EventCategory::SeminarWorkshop,
            campus_location: CampusLocation::Moestopo,
            faculty: Faculty::FKP,
            venue_name: "Auditorium Kampus 3 UNESA Moestopo, Jl. Prof. Dr. Moestopo No. 4",
            audience_type: AudienceType::Public,
            days_from_now: 12,
            duration_hours: 5,
            tiers: &[
                SeedTier {
                    name: "Pengunjung Umum & Mahasiswa (Gratis)",
                    description: "Akses area pameran inovasi pangan dan sesi diskusi terbuka.",
                    price_idr: 0,
                    quota: 120,
                    max_per_order: 2,
                    sort_order: 1,
                },
                SeedTier {
                    name: "Workshop Hidroponik & Sertifikat",
                    description: "Termasuk kit praktik urban farming dasar dan e-sertifikat.",
                    price_idr: 30_000,
                    quota: 50,
                    max_per_order: 2,
                    sort_order: 2,
                },
            ],
        },
    ];

    for seed in &events {
        upsert_event_with_tiers(seed).await?;
    }

    Ok(())
}

async fn upsert_event_with_tiers(seed: &SeedEvent<'_>) -> laravel::Result<()> {
    let start_at = laravel::now().plus(seed.days_from_now.days()).timestamp();
    let end_at = start_at.plus(seed.duration_hours.hours());

    let event = Event::first_or_create(
        Event::slug.eq(seed.slug),
        create!(Event {
            organizer_id: seed.organizer_id,
            title: seed.title,
            summary: seed.summary,
            description: seed.description,
            category: seed.category,
            campus_location: seed.campus_location,
            faculty: seed.faculty,
            venue_name: seed.venue_name,
            audience_type: seed.audience_type,
            start_at,
            end_at,
            status: EventStatus::Published,
            ..
        }),
    )
    .await?;

    for tier in seed.tiers {
        TicketTier::first_or_create(
            TicketTier::event_id.eq(event.id) & TicketTier::name.eq(tier.name),
            create!(TicketTier {
                description: Some(tier.description.to_string()),
                price_idr: tier.price_idr,
                quota: tier.quota,
                sold_count: 0,
                reserved_count: 0,
                max_per_order: tier.max_per_order,
                is_active: true,
                sort_order: tier.sort_order,
                ..
            }),
        )
        .await?;
    }

    Ok(())
}
