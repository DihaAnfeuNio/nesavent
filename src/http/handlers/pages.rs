use laravel::head::{self, Head, OgType};
use laravel::inertia::{self, Page};
use serde_json::json;

/// Renders the organizer onboarding overview page (`GET /buat-event`).
pub async fn for_organizers() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .title("Untuk Panitia & Penyelenggara")
            .description("Publikasikan agenda UKM, BEM, DPM, HMP, fakultas, dan komunitas kampus UNESA dengan e-tiket QR dan check-in di Nesavent.")
            .og_type(OgType::Website),
    );
    Ok(inertia::render("Pages/ForOrganizers", json!({})))
}

/// Renders the public FAQ and help center page (`GET /bantuan`).
pub async fn help() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .title("Bantuan & FAQ")
            .description("Jawaban atas pertanyaan seputar pemesanan e-tiket, QRIS, status civitas UNESA, e-sertifikat, dan pengajuan penyelenggara di Nesavent.")
            .og_type(OgType::Website),
    );
    Ok(inertia::render("Pages/Help", json!({})))
}

/// Renders the public about page (`GET /tentang`).
pub async fn about() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .title("Tentang Nesavent")
            .description("Mengenal Nesavent, proyek independen komunitas kampus untuk agenda dan e-tiket kegiatan di lingkungan UNESA.")
            .og_type(OgType::Website),
    );
    Ok(inertia::render("Pages/About", json!({})))
}

/// Renders the public privacy policy page (`GET /privacy`).
pub async fn privacy() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .title("Kebijakan Privasi")
            .description("Kebijakan privasi Nesavent terkait penggunaan akun Google, data profil UNESA, transaksi tiket, dan verifikasi e-sertifikat.")
            .og_type(OgType::Website),
    );
    Ok(inertia::render("Pages/Privacy", json!({})))
}

/// Renders the public terms of service page (`GET /terms`).
pub async fn terms() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .title("Syarat & Ketentuan")
            .description("Syarat dan ketentuan penggunaan platform independen Nesavent bagi peserta, panitia penyelenggara, dan pengunjung.")
            .og_type(OgType::Website),
    );
    Ok(inertia::render("Pages/Terms", json!({})))
}
