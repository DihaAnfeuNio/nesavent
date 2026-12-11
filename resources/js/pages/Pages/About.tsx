import { Link } from '@inertiajs/react';
import { CalendarDays, CheckCircle2, Info, MapPin } from '@/components/icons';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';

const CAMPUSES = [
    { name: 'Kampus 1 Ketintang', area: 'Surabaya Selatan (FT, FEB, FMIPA, FISIPOL, FH, FV)' },
    { name: 'Kampus 2 Lidah Wetan', area: 'Surabaya Barat (FIP, FBS, FIKK, FPsi, FK, Pascasarjana)' },
    { name: 'Kampus 3 Moestopo', area: 'Surabaya Pusat (FKP)' },
    { name: 'Kampus 5 Magetan', area: 'Magetan (PSDKU UNESA)' },
    { name: 'Online / Hybrid', area: 'Webinar, kelas daring, dan kegiatan lintas kota' },
];

export default function About() {
    return (
        <AppLayout title="Tentang Nesavent">
            <div className="mx-auto flex w-full max-w-4xl flex-col gap-8 py-2">
                <header className="flex flex-col gap-3 border-b border-border/80 pb-6">
                    <div className="inline-flex items-center gap-2 text-xs font-bold tracking-wider text-unesa-navy uppercase">
                        <Info className="size-4" aria-hidden="true" />
                        <span>Tentang Platform</span>
                    </div>
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Tentang Nesavent
                    </h1>
                    <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground sm:text-base">
                        Nesavent adalah proyek independen komunitas untuk memudahkan mahasiswa dan publik menemukan
                        agenda kampus, memesan e-tiket QR, serta memverifikasi sertifikat kegiatan di lingkungan
                        Universitas Negeri Surabaya.
                    </p>
                </header>

                <Card className="border-amber-300 bg-amber-50/70">
                    <CardHeader className="pb-2">
                        <CardTitle className="text-base text-amber-950">Status Independen</CardTitle>
                    </CardHeader>
                    <CardContent className="text-sm leading-relaxed text-amber-950/90">
                        Nesavent bukan situs resmi dan tidak berafiliasi secara kelembagaan dengan Universitas Negeri
                        Surabaya (UNESA). Seluruh kegiatan dipublikasikan oleh masing-masing UKM, BEM, DPM, HMP,
                        fakultas, atau komunitas penyelenggara yang terdaftar.
                    </CardContent>
                </Card>

                <section aria-label="Cakupan wilayah kampus" className="flex flex-col gap-4">
                    <h2 className="text-lg font-extrabold text-foreground">Cakupan Kampus</h2>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        {CAMPUSES.map((c) => (
                            <div
                                key={c.name}
                                className="flex items-start gap-3 rounded-xl border border-border bg-card p-4"
                            >
                                <MapPin className="mt-0.5 size-4 shrink-0 text-unesa-navy" aria-hidden="true" />
                                <div>
                                    <h3 className="text-sm font-bold text-foreground">{c.name}</h3>
                                    <p className="mt-0.5 text-xs text-muted-foreground">{c.area}</p>
                                </div>
                            </div>
                        ))}
                    </div>
                </section>

                <section
                    aria-label="Kapabilitas inti"
                    className="grid grid-cols-1 gap-4 rounded-2xl border border-border bg-card p-6 sm:grid-cols-2"
                >
                    <div className="flex items-start gap-3">
                        <CalendarDays className="mt-0.5 size-5 shrink-0 text-unesa-navy" aria-hidden="true" />
                        <div>
                            <h3 className="text-sm font-bold text-foreground">Katalog &amp; Kalender Terstruktur</h3>
                            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                                Filter berdasarkan kampus, fakultas, kategori, target peserta, dan ekspor jadwal `.ics`.
                            </p>
                        </div>
                    </div>
                    <div className="flex items-start gap-3">
                        <CheckCircle2 className="mt-0.5 size-5 shrink-0 text-emerald-700" aria-hidden="true" />
                        <div>
                            <h3 className="text-sm font-bold text-foreground">Tiket QR &amp; E-Sertifikat</h3>
                            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                                Check-in cepat dengan tanda tangan digital tiket serta tautan verifikasi sertifikat
                                publik.
                            </p>
                        </div>
                    </div>
                </section>

                <div className="flex flex-wrap items-center gap-4 text-sm font-semibold text-primary">
                    <Link href="/events" className="hover:underline">
                        Jelajahi Katalog Event
                    </Link>
                    <Link href="/privacy" className="hover:underline">
                        Kebijakan Privasi
                    </Link>
                    <Link href="/terms" className="hover:underline">
                        Syarat &amp; Ketentuan
                    </Link>
                </div>
            </div>
        </AppLayout>
    );
}
