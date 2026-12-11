use std::fmt;
use std::str::FromStr;

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseDomainEnumError;

impl fmt::Display for ParseDomainEnumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("nilai domain UNESA tidak valid")
    }
}

impl std::error::Error for ParseDomainEnumError {}

macro_rules! impl_domain_enum {
    ($ty:ident { $($variant:ident => ($val:literal, $label:literal)),+ $(,)? }) => {
        impl $ty {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $val),+
                }
            }

            pub const fn label(&self) -> &'static str {
                match self {
                    $(Self::$variant => $label),+
                }
            }

            pub const fn to_option(&self) -> SelectOption {
                SelectOption {
                    value: self.as_str(),
                    label: self.label(),
                }
            }
        }

        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $ty {
            type Err = ParseDomainEnumError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|item| item.as_str() == s)
                    .ok_or(ParseDomainEnumError)
            }
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CampusLocation {
    Ketintang,
    LidahWetan,
    Moestopo,
    Magetan,
    Online,
}

impl_domain_enum!(CampusLocation {
    Ketintang => ("ketintang", "Kampus 1 Ketintang (Surabaya)"),
    LidahWetan => ("lidah_wetan", "Kampus 2 Lidah Wetan (Surabaya)"),
    Moestopo => ("moestopo", "Kampus 3 Moestopo (Surabaya)"),
    Magetan => ("magetan", "Kampus 5 Magetan (PSDKU)"),
    Online => ("online", "Online / Hybrid"),
});

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum Faculty {
    FT,
    FEB,
    FMIPA,
    FISIPOL,
    FH,
    FV,
    FIP,
    FBS,
    FIKK,
    FPsi,
    FK,
    FKP,
    PSDKU,
    LINTAS_FAKULTAS,
}

impl_domain_enum!(Faculty {
    FT => ("FT", "Fakultas Teknik"),
    FEB => ("FEB", "Fakultas Ekonomika dan Bisnis"),
    FMIPA => ("FMIPA", "Fakultas Matematika dan Ilmu Pengetahuan Alam"),
    FISIPOL => ("FISIPOL", "Fakultas Ilmu Sosial dan Ilmu Politik"),
    FH => ("FH", "Fakultas Hukum"),
    FV => ("FV", "Fakultas Vokasi"),
    FIP => ("FIP", "Fakultas Ilmu Pendidikan"),
    FBS => ("FBS", "Fakultas Bahasa dan Seni"),
    FIKK => ("FIKK", "Fakultas Ilmu Keolahragaan dan Kesehatan"),
    FPsi => ("FPsi", "Fakultas Psikologi"),
    FK => ("FK", "Fakultas Kedokteran"),
    FKP => ("FKP", "Fakultas Ketahanan Pangan"),
    PSDKU => ("PSDKU", "PSDKU Kampus 5 Magetan"),
    LINTAS_FAKULTAS => ("LINTAS_FAKULTAS", "Lintas Fakultas"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    SeminarWorkshop,
    KonserHiburan,
    KompetisiLomba,
    OlahragaEsport,
    SeniBudaya,
    OrganisasiPelatihan,
}

impl_domain_enum!(EventCategory {
    SeminarWorkshop => ("seminar_workshop", "Seminar & Workshop"),
    KonserHiburan => ("konser_hiburan", "Konser & Hiburan"),
    KompetisiLomba => ("kompetisi_lomba", "Kompetisi & Lomba"),
    OlahragaEsport => ("olahraga_esport", "Olahraga & E-Sport"),
    SeniBudaya => ("seni_budaya", "Seni & Budaya"),
    OrganisasiPelatihan => ("organisasi_pelatihan", "Organisasi & Pelatihan"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AudienceType {
    Public,
    UnesaOnly,
}

impl_domain_enum!(AudienceType {
    Public => ("public", "Terbuka untuk Umum"),
    UnesaOnly => ("unesa_only", "Khusus Civitas UNESA"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrgType {
    Ukm,
    Bem,
    Dpm,
    Hima,
    Fakultas,
    Komunitas,
}

impl_domain_enum!(OrgType {
    Ukm => ("ukm", "UKM (Unit Kegiatan Mahasiswa)"),
    Bem => ("bem", "BEM (Badan Eksekutif Mahasiswa)"),
    Dpm => ("dpm", "DPM (Dewan Perwakilan Mahasiswa)"),
    Hima => ("hima", "HMP (Himpunan Mahasiswa Prodi)"),
    Fakultas => ("fakultas", "Fakultas / Prodi"),
    Komunitas => ("komunitas", "Komunitas Kampus"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Admin,
}

impl_domain_enum!(UserRole {
    User => ("user", "Pengguna"),
    Admin => ("admin", "Admin"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrganizerStatus {
    Pending,
    Approved,
    Rejected,
    Suspended,
}

impl_domain_enum!(OrganizerStatus {
    Pending => ("pending", "Menunggu Persetujuan"),
    Approved => ("approved", "Disetujui"),
    Rejected => ("rejected", "Ditolak"),
    Suspended => ("suspended", "Ditangguhkan"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrganizerMemberRole {
    Owner,
    Manager,
    ScannerStaff,
}

impl_domain_enum!(OrganizerMemberRole {
    Owner => ("owner", "Pemilik / Ketua Panitia"),
    Manager => ("manager", "Manajer Event"),
    ScannerStaff => ("scanner_staff", "Petugas Check-in"),
});

impl OrganizerMemberRole {
    pub const fn can_manage_team(self) -> bool {
        matches!(self, Self::Owner)
    }

    pub const fn can_manage_events(self) -> bool {
        matches!(self, Self::Owner | Self::Manager)
    }

    pub const fn can_scan_checkin(self) -> bool {
        matches!(self, Self::Owner | Self::Manager | Self::ScannerStaff)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventStatus {
    Draft,
    Published,
    Closed,
    Cancelled,
}

impl_domain_enum!(EventStatus {
    Draft => ("draft", "Draf"),
    Published => ("published", "Dipublikasikan"),
    Closed => ("closed", "Penjualan Ditutup"),
    Cancelled => ("cancelled", "Dibatalkan"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Paid,
    Expired,
    Cancelled,
}

impl_domain_enum!(OrderStatus {
    Pending => ("pending", "Menunggu Pembayaran"),
    Paid => ("paid", "Lunas"),
    Expired => ("expired", "Kedaluwarsa"),
    Cancelled => ("cancelled", "Dibatalkan"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TicketStatus {
    Valid,
    Cancelled,
}

impl_domain_enum!(TicketStatus {
    Valid => ("valid", "Aktif"),
    Cancelled => ("cancelled", "Dibatalkan"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    SimulatedQris,
    MidtransQris,
    XenditQris,
    Duitku,
    Free,
}

impl_domain_enum!(PaymentMethod {
    SimulatedQris => ("simulated_qris", "Simulasi QRIS"),
    MidtransQris => ("midtrans_qris", "Midtrans QRIS"),
    XenditQris => ("xendit_qris", "Xendit QRIS"),
    Duitku => ("duitku", "Duitku"),
    Free => ("free", "Tiket Gratis"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PromoDiscountType {
    FixedIdr,
    Percent,
}

impl_domain_enum!(PromoDiscountType {
    FixedIdr => ("fixed_idr", "Potongan Nominal (Rp)"),
    Percent => ("percent", "Persentase (%)"),
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PayoutStatus {
    #[default]
    Pending,
    Approved,
    Paid,
    Rejected,
}

impl_domain_enum!(PayoutStatus {
    Pending => ("pending", "Menunggu Verifikasi"),
    Approved => ("approved", "Disetujui Admin"),
    Paid => ("paid", "Sudah Ditransfer"),
    Rejected => ("rejected", "Ditolak"),
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RefundStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
}

impl_domain_enum!(RefundStatus {
    Pending => ("pending", "Menunggu Persetujuan"),
    Approved => ("approved", "Disetujui"),
    Rejected => ("rejected", "Ditolak"),
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderApprovalStatus {
    #[default]
    Approved,
    PendingApproval,
    Rejected,
}

impl_domain_enum!(OrderApprovalStatus {
    Approved => ("approved", "Disetujui"),
    PendingApproval => ("pending_approval", "Menunggu Persetujuan Panitia"),
    Rejected => ("rejected", "Ditolak Panitia"),
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SelectOption {
    pub value: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnesaReferenceOptions {
    pub campuses: Vec<SelectOption>,
    pub faculties: Vec<SelectOption>,
    pub categories: Vec<SelectOption>,
    pub audiences: Vec<SelectOption>,
    pub org_types: Vec<SelectOption>,
}

/// Validates that a UNESA NIM consists strictly of 10 to 12 ASCII digits.
pub fn is_valid_nim(nim: &str) -> bool {
    (10..=12).contains(&nim.len()) && nim.bytes().all(|b| b.is_ascii_digit())
}

/// Returns true if the email address uses an `@mhs.unesa.ac.id` or `@unesa.ac.id` domain.
pub fn is_unesa_email(email: &str) -> bool {
    let normalized = email.trim().to_ascii_lowercase();
    normalized
        .split_once('@')
        .is_some_and(|(local, domain)| !local.is_empty() && matches!(domain, "mhs.unesa.ac.id" | "unesa.ac.id"))
}

/// Checks whether an account satisfies UNESA civitas eligibility via official email domain
/// or a valid NIM paired with a valid UNESA faculty.
pub fn is_unesa_eligible(email: &str, nim: Option<&str>, faculty: Option<&str>) -> bool {
    is_unesa_eligible_with_verification(email, true, nim, faculty, false)
}

/// Checks UNESA civitas eligibility while optionally requiring verified email ownership
/// when eligibility is claimed solely via `@mhs.unesa.ac.id` or `@unesa.ac.id`.
pub fn is_unesa_eligible_with_verification(
    email: &str,
    email_verified: bool,
    nim: Option<&str>,
    faculty: Option<&str>,
    require_verified_email: bool,
) -> bool {
    let has_valid_nim = nim.is_some_and(is_valid_nim);
    let has_valid_faculty = faculty.is_some_and(|value| value.parse::<Faculty>().is_ok());

    if has_valid_nim && has_valid_faculty {
        return true;
    }

    if is_unesa_email(email) {
        return !require_verified_email || email_verified;
    }

    false
}

/// Returns labeled UNESA domain reference options for Inertia forms and catalog filters.
pub fn unesa_reference_options() -> UnesaReferenceOptions {
    UnesaReferenceOptions {
        campuses: CampusLocation::ALL.iter().map(CampusLocation::to_option).collect(),
        faculties: Faculty::ALL.iter().map(Faculty::to_option).collect(),
        categories: EventCategory::ALL.iter().map(EventCategory::to_option).collect(),
        audiences: AudienceType::ALL.iter().map(AudienceType::to_option).collect(),
        org_types: OrgType::ALL.iter().map(OrgType::to_option).collect(),
    }
}
