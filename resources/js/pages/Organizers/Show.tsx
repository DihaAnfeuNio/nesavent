import { Link, router, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    CalendarCheck2,
    CalendarClock,
    CalendarSearch,
    Check,
    Mail,
    MapPin,
    UserPlus,
    Users,
} from '@/components/icons';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_LABELS, FACULTY_LABELS, ORG_TYPE_LABELS, posterUrl } from '@/lib/format';
import type { PublicEventCard, PublicOrganizerProfile, SharedPageProps } from '@/types/nesavent';

function getOrganizerMonogram(name: string): string {
    const words = name
        .trim()
        .split(/\s+/)
        .filter((w) => w.length > 0);
    if (words.length === 0) return 'OR';
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return `${words[0][0]}${words[1][0]}`.toUpperCase();
}

export default function Show({
    organizer,
    is_suspended,
    follower_count = 0,
    is_following = false,
    upcoming_events,
    past_events,
}: {
    organizer: PublicOrganizerProfile;
    is_suspended: boolean;
    follower_count?: number;
    is_following?: boolean;
    upcoming_events: PublicEventCard[];
    past_events: PublicEventCard[];
}) {
    const authUser = usePage<SharedPageProps>().props.auth?.user ?? null;
    const totalVisible = upcoming_events.length + past_events.length;

    const handleToggleFollow = () => {
        if (!authUser) {
            router.visit('/login');
            return;
        }
        router.post(`/organizers/${organizer.slug}/follow`, {}, { preserveScroll: true });
    };

    return (
        <AppLayout title={`${organizer.name} · Profil Penyelenggara`}>
            <div className="flex flex-col gap-6 sm:gap-8">
                <div>
                    <Link
                        href="/organizers"
                        className="inline-flex min-h-11 items-center gap-1.5 rounded-md text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                    >
                        <ArrowLeft className="size-4" aria-hidden="true" />
                        Semua Penyelenggara
                    </Link>
                </div>

                {is_suspended && (
                    <Alert variant="warning">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Penyelenggara Sedang Ditangguhkan</AlertTitle>
                            <AlertDescription>
                                Akun penyelenggara ini sedang ditangguhkan oleh admin platform. Pemesanan tiket baru
                                ditutup sementara hingga status dipulihkan.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                <section
                    aria-label="Profil penyelenggara"
                    className="grid grid-cols-1 gap-5 lg:grid-cols-12 lg:items-start"
                >
                    <Card className="border-t-4 border-t-unesa-navy shadow-xs lg:col-span-8">
                        <CardHeader className="gap-4">
                            <div className="flex flex-col gap-4 sm:flex-row sm:items-start">
                                {posterUrl(organizer.logo_path) ? (
                                    <div className="flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-2xl border border-border bg-white p-2 shadow-xs sm:size-24">
                                        <img
                                            src={posterUrl(organizer.logo_path) ?? undefined}
                                            alt={`Logo ${organizer.name}`}
                                            width={96}
                                            height={96}
                                            className="size-full object-contain"
                                        />
                                    </div>
                                ) : (
                                    <div
                                        aria-hidden="true"
                                        className="flex size-20 shrink-0 flex-col items-center justify-center gap-1.5 rounded-2xl bg-unesa-navy text-xl font-extrabold tracking-tight text-white shadow-xs sm:size-24 sm:text-2xl"
                                    >
                                        <span>{getOrganizerMonogram(organizer.name)}</span>
                                        <span className="h-1 w-7 rounded-full bg-unesa-gold" aria-hidden="true" />
                                    </div>
                                )}
                                <div className="min-w-0 flex-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <Link
                                            href={`/organizers?org_type=${organizer.org_type}`}
                                            className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                        >
                                            <Badge
                                                variant="secondary"
                                                className="transition-colors hover:bg-unesa-navy hover:text-white"
                                            >
                                                {ORG_TYPE_LABELS[organizer.org_type] ?? organizer.org_type}
                                            </Badge>
                                        </Link>
                                        <Link
                                            href={`/organizers?campus=${organizer.campus_location}`}
                                            className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                        >
                                            <Badge
                                                variant="outline"
                                                className="transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy"
                                            >
                                                <MapPin className="size-3" aria-hidden="true" />
                                                {CAMPUS_LABELS[organizer.campus_location] ?? organizer.campus_location}
                                            </Badge>
                                        </Link>
                                        {organizer.faculty && (
                                            <Link
                                                href={`/organizers?faculty=${organizer.faculty}`}
                                                className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                            >
                                                <Badge
                                                    variant="outline"
                                                    className="transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy"
                                                >
                                                    {FACULTY_LABELS[organizer.faculty] ?? organizer.faculty}
                                                </Badge>
                                            </Link>
                                        )}
                                        {is_suspended ? (
                                            <Badge variant="destructive">Ditangguhkan</Badge>
                                        ) : (
                                            <Badge variant="success">Terverifikasi Platform</Badge>
                                        )}
                                    </div>

                                    <div className="mt-2.5 flex flex-wrap items-center justify-between gap-3">
                                        <h1 className="text-2xl leading-tight font-extrabold tracking-tight text-foreground sm:text-3xl">
                                            {organizer.name}
                                        </h1>
                                        {!is_suspended && (
                                            <Button
                                                type="button"
                                                variant={is_following ? 'outline' : 'gold'}
                                                size="sm"
                                                aria-pressed={is_following}
                                                onClick={handleToggleFollow}
                                                className="min-h-10 gap-1.5 px-3.5"
                                            >
                                                {is_following ? (
                                                    <Check data-icon="inline-start" aria-hidden="true" />
                                                ) : (
                                                    <UserPlus data-icon="inline-start" aria-hidden="true" />
                                                )}
                                                {is_following ? 'Mengikuti' : 'Ikuti Penyelenggara'}
                                            </Button>
                                        )}
                                    </div>
                                </div>
                            </div>
                        </CardHeader>

                        <CardContent className="flex flex-col gap-3">
                            <h2 className="text-sm font-bold text-foreground">Tentang Penyelenggara</h2>
                            <p className="whitespace-pre-line text-sm leading-relaxed text-foreground/90">
                                {organizer.description}
                            </p>
                        </CardContent>
                    </Card>

                    <Card className="overflow-hidden shadow-xs lg:col-span-4">
                        <CardHeader className="border-b border-border/70 bg-secondary/45 py-4">
                            <CardTitle className="text-base">Informasi &amp; Kontak</CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-4 pt-5 text-sm">
                            <div className="flex items-start gap-2.5">
                                <Mail className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                <div className="min-w-0">
                                    <p className="text-xs font-semibold text-muted-foreground uppercase">
                                        Kontak Panitia
                                    </p>
                                    <p className="mt-0.5 break-words font-semibold text-foreground">
                                        {organizer.contact_info}
                                    </p>
                                </div>
                            </div>

                            <div className="grid grid-cols-3 gap-2.5 border-t border-border pt-4">
                                <div className="rounded-lg bg-muted/50 p-3">
                                    <p className="text-xs font-medium text-muted-foreground">Pengikut</p>
                                    <p className="mt-0.5 flex items-center gap-1 text-xl font-extrabold text-unesa-navy tabular-nums">
                                        <Users className="size-4 text-primary" aria-hidden="true" />
                                        {follower_count}
                                    </p>
                                </div>
                                <div className="rounded-lg bg-muted/50 p-3">
                                    <p className="text-xs font-medium text-muted-foreground">Mendatang</p>
                                    <p className="mt-0.5 text-xl font-extrabold text-unesa-navy tabular-nums">
                                        {upcoming_events.length}
                                    </p>
                                </div>
                                <div className="rounded-lg bg-muted/50 p-3">
                                    <p className="text-xs font-medium text-muted-foreground">Total Agenda</p>
                                    <p className="mt-0.5 text-xl font-extrabold text-foreground tabular-nums">
                                        {totalVisible}
                                    </p>
                                </div>
                            </div>
                        </CardContent>
                    </Card>
                </section>

                <section aria-label="Agenda mendatang penyelenggara" className="flex flex-col gap-4">
                    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
                        <h2 className="flex items-center gap-2 text-lg font-extrabold tracking-tight text-foreground">
                            <CalendarClock className="size-5 text-primary" aria-hidden="true" />
                            Agenda Mendatang ({upcoming_events.length})
                        </h2>
                    </div>

                    {upcoming_events.length === 0 ? (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-12 text-center">
                            <CalendarSearch className="size-9 text-muted-foreground" aria-hidden="true" />
                            <div className="max-w-md">
                                <h3 className="text-base font-bold text-foreground">Belum Ada Agenda Mendatang</h3>
                                <p className="mt-1 text-sm text-muted-foreground">
                                    {organizer.name} belum memiliki jadwal kegiatan aktif yang sedang dibuka saat ini.
                                </p>
                            </div>
                            <Link href="/events" className={buttonVariants({ variant: 'outline' })}>
                                Jelajahi Katalog Event
                            </Link>
                        </div>
                    ) : (
                        <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
                            {upcoming_events.map((ev, idx) => (
                                <EventCard key={ev.id} event={ev} priority={idx === 0} />
                            ))}
                        </div>
                    )}
                </section>

                {past_events.length > 0 && (
                    <section aria-label="Agenda sebelumnya penyelenggara" className="flex flex-col gap-4">
                        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
                            <h2 className="flex items-center gap-2 text-lg font-extrabold tracking-tight text-foreground">
                                <CalendarCheck2 className="size-5 text-muted-foreground" aria-hidden="true" />
                                Agenda Sebelumnya ({past_events.length})
                            </h2>
                        </div>

                        <div className="grid grid-cols-1 gap-x-6 gap-y-8 opacity-90 sm:grid-cols-2 lg:grid-cols-3">
                            {past_events.map((ev) => (
                                <EventCard key={ev.id} event={ev} />
                            ))}
                        </div>
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
