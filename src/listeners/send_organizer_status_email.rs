use laravel::event::{Event, listener};
use laravel::mail;

use crate::events::OrganizerStatusChanged;
use crate::models::Organizer;
use crate::services::mail_template::build_branded_message;

pub struct SendOrganizerStatusEmail;

#[listener(queued)]
impl SendOrganizerStatusEmail {
    pub async fn handle(event: Event<OrganizerStatusChanged>) -> laravel::Result<()> {
        let Some(organizer) = Organizer::query()
            .with(Organizer::user)
            .find(event.organizer_id)
            .await?
        else {
            return Ok(());
        };

        let reason = event
            .rejection_reason
            .as_deref()
            .or(organizer.rejection_reason.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let (subject, body) = match event.status.as_str() {
            "approved" => (
                format!("[Nesavent] Pengajuan Organizer {} Disetujui", organizer.name),
                format!(
                    "Halo {},\n\n\
                Selamat! Pengajuan akun organizer \"{}\" di Nesavent telah disetujui.\n\
                Anda kini dapat masuk ke dasbor organizer untuk membuat acara, mengatur tier tiket, dan mempublikasikan event ke katalog kampus.\n\n\
                Salam,\n\
                Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
                    organizer.user.name, organizer.name,
                ),
            ),
            "rejected" => {
                let reason_text =
                    reason.unwrap_or("Silakan periksa kembali kelengkapan profil dan kontak penyelenggara.");
                (
                    format!("[Nesavent] Pengajuan Organizer {} Memerlukan Revisi", organizer.name),
                    format!(
                        "Halo {},\n\n\
                    Pengajuan akun organizer \"{}\" belum dapat disetujui saat ini dan memerlukan revisi.\n\n\
                    Catatan Reviewer:\n\
                    {}\n\n\
                    Anda dapat memperbarui data pengajuan melalui halaman Pengajuan Organizer di Nesavent lalu mengirim ulang untuk ditinjau.\n\n\
                    Salam,\n\
                    Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
                        organizer.user.name, organizer.name, reason_text,
                    ),
                )
            }
            "suspended" => (
                format!("[Nesavent] Akun Organizer {} Ditangguhkan", organizer.name),
                format!(
                    "Halo {},\n\n\
                Akun organizer \"{}\" saat ini ditangguhkan sementara oleh tim moderasi Nesavent.\n\
                Selama masa penangguhan, acara Anda tidak tampil di katalog publik dan pendaftaran tiket baru dinonaktifkan.\n\n\
                Jika Anda memerlukan klarifikasi, silakan hubungi pengelola platform Nesavent.\n\n\
                Salam,\n\
                Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
                    organizer.user.name, organizer.name,
                ),
            ),
            _ => (
                format!("[Nesavent] Pembaruan Status Organizer {}", organizer.name),
                format!(
                    "Halo {},\n\n\
                Status akun organizer \"{}\" di Nesavent telah diperbarui menjadi: {}.\n\n\
                Salam,\n\
                Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
                    organizer.user.name, organizer.name, event.status,
                ),
            ),
        };

        let heading = format!("Status Organizer {}", organizer.name);
        mail::to(&organizer.user)
            .send(build_branded_message(subject, heading, body, None))
            .await?;

        Ok(())
    }
}
