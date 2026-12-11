import { Link } from '@inertiajs/react';
import { Shield } from '@/components/icons';
import { AppLayout } from '@/layouts/AppLayout';

export default function Privacy() {
    return (
        <AppLayout title="Kebijakan Privasi">
            <article className="mx-auto flex w-full max-w-3xl flex-col gap-6 py-2">
                <header className="flex flex-col gap-2 border-b border-border/80 pb-5">
                    <div className="inline-flex items-center gap-2 text-xs font-bold tracking-wider text-unesa-navy uppercase">
                        <Shield className="size-4" aria-hidden="true" />
                        <span>Dokumen Privasi</span>
                    </div>
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Kebijakan Privasi Nesavent
                    </h1>
                    <p className="text-xs text-muted-foreground">Terakhir diperbarui: Desember 2026</p>
                </header>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">1. Data yang Kami Kumpulkan</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Saat Anda masuk menggunakan Google, Nesavent menerima nama tampilan, alamat email, dan pengenal
                        akun Google untuk membuat serta mengautentikasi akun Anda. Jika Anda melengkapi profil civitas
                        UNESA, kami juga menyimpan NIM, fakultas, program studi, dan lokasi kampus pilihan Anda.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">
                        2. Penggunaan Data Transaksi &amp; Sertifikat
                    </h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Data nama peserta dan NIM (bila disyaratkan pada tier tiket tertentu) digunakan untuk
                        menerbitkan e-tiket QR, pencatatan check-in oleh panitia penyelenggara event terkait, serta
                        penerbitan e-sertifikat partisipasi. Halaman verifikasi publik (`/certificates/KODE`) hanya
                        menampilkan nama penerima, kode sertifikat, dan rincian acara terkait.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">3. Cookie Sesi &amp; Keamanan</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Nesavent menggunakan cookie sesi terenkripsi dan token proteksi formulir (CSRF) semata-mata
                        untuk menjaga status login dan keamanan transaksi Anda. Kami tidak menjual atau membagikan data
                        pribadi pengguna kepada pihak ketiga di luar penyelenggara acara yang Anda ikuti.
                    </p>
                </section>

                <section className="flex flex-col gap-2">
                    <h2 className="text-base font-bold text-foreground">4. Penyimpanan &amp; Penghapusan Data</h2>
                    <p className="text-sm leading-relaxed text-muted-foreground">
                        Anda dapat memperbarui informasi profil UNESA kapan saja melalui halaman{' '}
                        <Link href="/profile/unesa" className="font-semibold text-primary hover:underline">
                            Profil UNESA
                        </Link>
                        . Permintaan penghapusan akun atau koreksi data penyelenggara dapat diajukan melalui kontak
                        pengelola platform.
                    </p>
                </section>

                <footer className="border-t border-border pt-4 text-xs text-muted-foreground">
                    <Link href="/terms" className="font-semibold text-primary hover:underline">
                        Lihat Syarat &amp; Ketentuan
                    </Link>
                </footer>
            </article>
        </AppLayout>
    );
}
