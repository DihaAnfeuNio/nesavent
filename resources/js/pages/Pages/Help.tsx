import { Link } from '@inertiajs/react';
import { Award, ChevronDown, HelpCircle, Users } from '@/components/icons';
import { AppLayout } from '@/layouts/AppLayout';

interface FaqGroup {
    title: string;
    items: Array<{ q: string; a: string }>;
}

const FAQ_GROUPS: FaqGroup[] = [
    {
        title: 'Peserta & Tiket',
        items: [
            {
                q: 'Bagaimana cara memesan tiket acara di Nesavent?',
                a: 'Masuk menggunakan akun Google, pilih event di halaman beranda atau katalog, tentukan tier tiket dan jumlah peserta, lalu selesaikan klaim gratis atau pembayaran QRIS sebelum batas waktu habis.',
            },
            {
                q: 'Di mana saya bisa menemukan kode QR tiket setelah membayar?',
                a: 'Semua tiket aktif tersimpan di halaman Tiket Saya (/tickets). Buka detail tiket untuk memperbesar QR Code saat berada di gerbang masuk.',
            },
            {
                q: 'Bagaimana jika kuota tier tiket yang saya incar habis?',
                a: 'Jika panitia membuka daftar tunggu, Anda dapat menekan tombol Masuk Waitlist pada halaman event untuk mendapatkan pemberitahuan otomatis ketika kuota kembali tersedia.',
            },
            {
                q: 'Bagaimana cara mendapatkan e-sertifikat kegiatan?',
                a: 'Untuk event yang mengaktifkan e-sertifikat, unduh file PDF langsung dari halaman Tiket Saya setelah tiket Anda dipindai check-in oleh panitia.',
            },
        ],
    },
    {
        title: 'Civitas UNESA & Login',
        items: [
            {
                q: 'Apakah harus memakai email @mhs.unesa.ac.id untuk masuk?',
                a: 'Tidak wajib untuk event terbuka bagi umum. Anda bisa masuk dengan akun Google apa saja. Namun, untuk event bertanda Khusus Civitas UNESA, akun perlu terverifikasi sebagai civitas UNESA atau melengkapi data NIM pada Profil UNESA.',
            },
            {
                q: 'Bagaimana cara melengkapi NIM, fakultas, dan kampus asal?',
                a: 'Setelah masuk, buka menu Profil UNESA (/profile/unesa) dari nama akun Anda di pojok kanan atas untuk menyimpan data NIM, prodi, fakultas, dan kampus.',
            },
        ],
    },
    {
        title: 'Panitia & Organizer',
        items: [
            {
                q: 'Siapa saja yang bisa mengajukan diri sebagai penyelenggara?',
                a: 'UKM, BEM, DPM, HMP, fakultas/prodi, maupun komunitas mahasiswa di lingkungan kampus Ketintang, Lidah Wetan, Moestopo, dan PSDKU Magetan.',
            },
            {
                q: 'Apakah Nesavent merupakan sistem resmi dari pihak rektorat UNESA?',
                a: 'Bukan. Nesavent adalah proyek independen komunitas mahasiswa untuk membantu publikasi dan pengelolaan tiket acara di lingkungan UNESA, dan tidak berafiliasi secara resmi dengan Universitas Negeri Surabaya.',
            },
        ],
    },
];

export default function Help() {
    return (
        <AppLayout title="Bantuan & FAQ">
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8 py-2">
                <header className="flex flex-col gap-2 border-b border-border/80 pb-5">
                    <div className="inline-flex items-center gap-2 text-xs font-bold tracking-wider text-unesa-navy uppercase">
                        <HelpCircle className="size-4" aria-hidden="true" />
                        <span>Pusat Bantuan</span>
                    </div>
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Pertanyaan yang Sering Diajukan
                    </h1>
                </header>

                <div className="flex flex-col gap-8">
                    {FAQ_GROUPS.map((group) => (
                        <section key={group.title} aria-label={group.title} className="flex flex-col gap-3">
                            <h2 className="text-base font-extrabold text-foreground">{group.title}</h2>
                            <div className="flex flex-col gap-2">
                                {group.items.map((item) => (
                                    <details
                                        key={item.q}
                                        className="group rounded-xl border border-border bg-card px-4 py-3 open:border-primary/40"
                                    >
                                        <summary className="flex min-h-9 cursor-pointer list-none items-center justify-between gap-3 text-sm font-semibold text-foreground">
                                            <span>{item.q}</span>
                                            <ChevronDown
                                                className="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-180"
                                                aria-hidden="true"
                                            />
                                        </summary>
                                        <p className="mt-2.5 border-t border-border/60 pt-2.5 text-sm leading-relaxed text-muted-foreground">
                                            {item.a}
                                        </p>
                                    </details>
                                ))}
                            </div>
                        </section>
                    ))}
                </div>

                <section aria-label="Tautan terkait" className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <Link
                        href="/certificates"
                        className="flex items-center gap-3 rounded-xl border border-border bg-card p-4 transition-colors hover:border-primary/40 hover:bg-secondary/40"
                    >
                        <Award className="size-5 shrink-0 text-unesa-navy" aria-hidden="true" />
                        <div>
                            <p className="text-sm font-bold text-foreground">Cek Keaslian Sertifikat</p>
                            <p className="text-xs text-muted-foreground">Verifikasi kode NSV-CERT secara publik.</p>
                        </div>
                    </Link>
                    <Link
                        href="/buat-event"
                        className="flex items-center gap-3 rounded-xl border border-border bg-card p-4 transition-colors hover:border-primary/40 hover:bg-secondary/40"
                    >
                        <Users className="size-5 shrink-0 text-unesa-navy" aria-hidden="true" />
                        <div>
                            <p className="text-sm font-bold text-foreground">Daftar Jadi Organizer</p>
                            <p className="text-xs text-muted-foreground">
                                Alur pengajuan untuk UKM, BEM, DPM, dan HMP.
                            </p>
                        </div>
                    </Link>
                </section>
            </div>
        </AppLayout>
    );
}
