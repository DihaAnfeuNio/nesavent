import { Link, usePage } from '@inertiajs/react';
import { ArrowRight, Award, QrCode, Ticket, Users } from 'lucide-react';
import { DomainLink } from '@/components/DomainLink';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';
import type { SharedPageProps } from '@/types/nesavent';

const FEATURES = [
    {
        icon: Ticket,
        title: 'Multi-Tier & Kode Promo',
        description:
            'Atur tiket gratis, berbayar, kuota per tier, batas pembelian, waitlist, dan diskon khusus peserta.',
    },
    {
        icon: QrCode,
        title: 'QR Check-in & Mode Offline',
        description:
            'Pindai tiket QR di gerbang masuk dengan antrean offline otomatis saat koneksi aula sedang lambat.',
    },
    {
        icon: Award,
        title: 'E-Sertifikat Otomatis',
        description: 'Peserta yang sudah check-in dapat mengunduh PDF sertifikat dan memverifikasi kode keasliannya.',
    },
    {
        icon: Users,
        title: 'Tim Panitia Multi-Peran',
        description: 'Undang pengurus inti sebagai manajer event atau petugas pemindai khusus untuk gerbang masuk.',
    },
];

const STEPS = [
    {
        step: '1',
        title: 'Masuk dengan Google',
        description: 'Gunakan akun Google pribadi atau akun kampus @mhs.unesa.ac.id.',
    },
    {
        step: '2',
        title: 'Ajukan Profil Organisasi',
        description: 'Lengkapi data UKM, BEM, HIMA, fakultas, atau komunitas dan tunggu tinjauan admin.',
    },
    {
        step: '3',
        title: 'Terbitkan Event & Pindai Tiket',
        description: 'Buat agenda, pasang poster, buka penjualan tiket, dan kelola kehadiran peserta.',
    },
];

export default function ForOrganizers() {
    const { auth } = usePage<SharedPageProps>().props;
    const user = auth?.user ?? null;
    const organizer = auth?.organizer ?? null;
    const isPortalOrganizer =
        organizer !== null && (organizer.status === 'approved' || organizer.status === 'suspended');

    const ctaHref = !user ? '/login' : isPortalOrganizer ? '/organizer' : '/organizer/apply';
    const ctaLabel = !user
        ? 'Masuk untuk Ajukan Organizer'
        : isPortalOrganizer
          ? 'Buka Portal Organizer'
          : 'Ajukan Profil Organizer';

    return (
        <AppLayout title="Untuk Panitia & Penyelenggara">
            <div className="flex flex-col gap-10 py-2">
                <section className="overflow-hidden rounded-2xl border border-border bg-unesa-navy px-6 py-10 text-white sm:px-10 sm:py-12">
                    <div className="max-w-2xl">
                        <p className="text-xs font-bold tracking-wider text-unesa-gold uppercase">
                            Untuk Panitia &amp; Organisasi Mahasiswa
                        </p>
                        <h1 className="mt-2 text-2xl font-extrabold tracking-tight sm:text-4xl">
                            Kelola Agenda dan Tiket Kampus dalam Satu Alur
                        </h1>
                        <p className="mt-3 text-sm leading-relaxed text-slate-200 sm:text-base">
                            Dirancang untuk UKM, BEM, HIMA, himpunan prodi, dan komunitas di lingkungan UNESA, mulai
                            dari publikasi acara hingga check-in peserta di lokasi.
                        </p>
                        <div className="mt-6 flex flex-wrap items-center gap-3">
                            {isPortalOrganizer ? (
                                <DomainLink
                                    href={ctaHref}
                                    className="inline-flex min-h-11 items-center gap-2 rounded-lg bg-unesa-gold px-5 text-sm font-bold text-slate-950 transition-colors hover:bg-amber-400"
                                >
                                    {ctaLabel}
                                    <ArrowRight className="size-4" aria-hidden="true" />
                                </DomainLink>
                            ) : (
                                <Link
                                    href={ctaHref}
                                    className="inline-flex min-h-11 items-center gap-2 rounded-lg bg-unesa-gold px-5 text-sm font-bold text-slate-950 transition-colors hover:bg-amber-400"
                                >
                                    {ctaLabel}
                                    <ArrowRight className="size-4" aria-hidden="true" />
                                </Link>
                            )}
                            <Link
                                href="/organizers"
                                className="inline-flex min-h-11 items-center rounded-lg border border-white/25 px-4 text-sm font-semibold text-white transition-colors hover:bg-white/10"
                            >
                                Lihat Penyelenggara Aktif
                            </Link>
                        </div>
                    </div>
                </section>

                <section
                    aria-label="Fitur utama penyelenggara"
                    className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4"
                >
                    {FEATURES.map((item) => {
                        const Icon = item.icon;
                        return (
                            <Card key={item.title} className="border-border/90">
                                <CardHeader className="gap-3 pb-2">
                                    <span className="flex size-10 items-center justify-center rounded-lg bg-secondary text-unesa-navy">
                                        <Icon className="size-5" aria-hidden="true" />
                                    </span>
                                    <CardTitle className="text-base">{item.title}</CardTitle>
                                </CardHeader>
                                <CardContent className="text-sm leading-relaxed text-muted-foreground">
                                    {item.description}
                                </CardContent>
                            </Card>
                        );
                    })}
                </section>

                <section
                    aria-label="Langkah mulai menjadi organizer"
                    className="rounded-2xl border border-border bg-card p-6 sm:p-8"
                >
                    <h2 className="text-lg font-extrabold tracking-tight text-unesa-navy">Cara Mulai</h2>
                    <div className="mt-5 grid grid-cols-1 gap-6 md:grid-cols-3">
                        {STEPS.map((item) => (
                            <div key={item.step} className="flex items-start gap-3">
                                <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-unesa-navy text-xs font-extrabold text-white">
                                    {item.step}
                                </span>
                                <div>
                                    <h3 className="text-sm font-bold text-foreground">{item.title}</h3>
                                    <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                                        {item.description}
                                    </p>
                                </div>
                            </div>
                        ))}
                    </div>
                    <div className="mt-6 border-t border-border pt-5">
                        <Link href="/bantuan" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                            Baca FAQ Penyelenggara
                        </Link>
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
