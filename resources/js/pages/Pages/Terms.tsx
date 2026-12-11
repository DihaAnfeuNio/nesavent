import { Link } from '@inertiajs/react';
import { FileText } from '@/components/icons';
import { AppLayout } from '@/layouts/AppLayout';

export default function Terms() {
    return (
        <AppLayout title="Syarat & Ketentuan">
            <article className="mx-auto flex w-full max-w-3xl flex-col gap-6 py-2">
                <header className="flex flex-col gap-2 border-b border-border/80 pb-5">
                    <div className="inline-flex items-center gap-2 text-xs font-bold tracking-wider text-unesa-navy uppercase">
                        <FileText className="size-4" aria-hidden="true" />
                        <span>Ketentuan Layanan</span>
                    </div>
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Syarat &amp; Ketentuan Nesavent
                    </h1>
                    <p className="text-xs text-muted-foreground">Terakhir diperbarui: Desember 2026</p>
                </header>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">1. Posisi Platform Independen</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Nesavent merupakan platform independen komunitas untuk agenda dan e-tiket kegiatan di lingkungan
                        UNESA. Nesavent bukan proyek resmi dan tidak mewakili lembaga Universitas Negeri Surabaya.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">2. Akun &amp; Kelayakan Civitas UNESA</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Pengguna masuk menggunakan akun Google yang sah. Pengisian NIM dan identitas akademik pada acara
                        khusus civitas UNESA harus sesuai data asli peserta; panitia berhak memverifikasi identitas saat
                        check-in di lokasi.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">3. Pemesanan, Pembayaran &amp; Pembatalan</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Pesanan berbayar menahan kuota sementara hingga batas waktu pembayaran berakhir. Jika tidak
                        diselesaikan tepat waktu atau dibatalkan oleh pengguna, kuota dikembalikan ke sistem secara
                        otomatis. Penyelenggara bertanggung jawab penuh atas pelaksanaan acara dan kebijakan
                        pengembalian dana masing-masing kegiatan.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">4. Tanggung Jawab Penyelenggara</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Penyelenggara wajib menyajikan informasi jadwal, lokasi, harga tiket, dan izin kegiatan yang
                        benar. Admin platform berhak menolak pengajuan atau menangguhkan organizer beserta acara terkait
                        apabila ditemukan penyalahgunaan data atau pelanggaran ketentuan.
                    </p>
                </section>

                <footer className="border-t border-border pt-4 text-xs text-muted-foreground">
                    <Link href="/privacy" className="font-semibold text-primary hover:underline">
                        Lihat Kebijakan Privasi
                    </Link>
                </footer>
            </article>
        </AppLayout>
    );
}
