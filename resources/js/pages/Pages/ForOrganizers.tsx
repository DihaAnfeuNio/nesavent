import { Link, usePage } from '@inertiajs/react';
import { ArrowRight, Award, QrCode, Ticket, Users } from 'lucide-react';
import { DomainLink } from '@/components/DomainLink';
import { buttonVariants } from '@/components/ui/button';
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
        step: '01',
        title: 'Masuk Google',
        description: 'Gunakan akun Google pribadi atau akun kampus @mhs.unesa.ac.id.',
    },
    {
        step: '02',
        title: 'Ajukan Organisasi',
        description: 'Lengkapi data UKM, BEM, HIMA, fakultas, atau komunitas dan tunggu tinjauan admin.',
    },
    {
        step: '03',
        title: 'Terbitkan Event',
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
                <section className="grid grid-cols-1 gap-8 lg:grid-cols-12 lg:items-center">
                    <div className="flex flex-col items-start gap-4 lg:col-span-7">
                        <p className="text-xs font-bold tracking-wider text-unesa-navy uppercase">
                            Untuk Panitia Kampus
                        </p>
                        <h1 className="text-3xl leading-tight font-extrabold tracking-tight text-unesa-navy sm:text-4xl">
                            Kelola Agenda dan Tiket Kampus dalam Satu Alur
                        </h1>
                        <p className="max-w-xl text-sm leading-relaxed text-muted-foreground sm:text-base">
                            Dirancang untuk UKM, BEM, HIMA, himpunan prodi, dan komunitas di lingkungan UNESA, mulai
                            dari publikasi acara hingga check-in peserta di lokasi.
                        </p>
                        <div className="flex flex-wrap items-center gap-3 pt-1">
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
                            <Link href="/organizers" className={buttonVariants({ variant: 'outline', size: 'lg' })}>
                                Lihat Penyelenggara Aktif
                            </Link>
                        </div>
                    </div>

                    <aside
                        aria-label="Langkah mulai menjadi organizer"
                        className="rounded-2xl bg-unesa-navy p-6 text-white lg:col-span-5"
                    >
                        <div className="mb-3 h-1 w-12 rounded-xs bg-unesa-gold" aria-hidden="true" />
                        <h2 className="text-base font-extrabold tracking-tight">Alur Mulai Cepat</h2>
                        <ol className="mt-4 divide-y divide-white/10">
                            {STEPS.map((item) => (
                                <li key={item.step} className="flex items-start gap-3.5 py-3.5 first:pt-0 last:pb-0">
                                    <span className="font-mono text-xs font-bold text-unesa-gold">{item.step}</span>
                                    <div>
                                        <p className="text-sm font-bold text-white">{item.title}</p>
                                        <p className="mt-0.5 text-xs leading-relaxed text-slate-300">
                                            {item.description}
                                        </p>
                                    </div>
                                </li>
                            ))}
                        </ol>
                    </aside>
                </section>

                <section aria-label="Fitur utama penyelenggara" className="flex flex-col gap-4">
                    <h2 className="text-lg font-extrabold tracking-tight text-foreground">Fitur Panitia</h2>
                    <div className="grid grid-cols-1 gap-px overflow-hidden rounded-2xl border border-border bg-border sm:grid-cols-2">
                        {FEATURES.map((item) => {
                            const Icon = item.icon;
                            return (
                                <div key={item.title} className="flex items-start gap-4 bg-card p-6">
                                    <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-secondary text-unesa-navy">
                                        <Icon className="size-5" aria-hidden="true" />
                                    </span>
                                    <div>
                                        <h3 className="text-sm font-bold text-foreground">{item.title}</h3>
                                        <p className="mt-1 text-sm leading-relaxed text-muted-foreground">
                                            {item.description}
                                        </p>
                                    </div>
                                </div>
                            );
                        })}
                    </div>
                </section>

                <div className="flex items-center justify-between border-t border-border/80 pt-5">
                    <Link href="/bantuan" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                        Baca FAQ Penyelenggara
                    </Link>
                </div>
            </div>
        </AppLayout>
    );
}
