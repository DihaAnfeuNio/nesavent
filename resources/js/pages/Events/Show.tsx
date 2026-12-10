import { Link } from '@inertiajs/react';
import { ArrowLeft, Building2, CalendarDays, CalendarPlus, MapPin, Tag, Users } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Separator } from '@/components/ui/separator';
import { AudienceBadge, CampusBadge, FacultyBadge } from '@/components/unesa/CampusBadge';
import { CheckoutDrawer } from '@/components/unesa/CheckoutDrawer';
import { StatusBanner } from '@/components/unesa/StatusBanner';
import { AppLayout } from '@/layouts/AppLayout';
import { CATEGORY_LABELS, ORG_TYPE_LABELS, formatDateRangeId, posterUrl } from '@/lib/format';
import { subscribePublicChannel } from '@/lib/reverbClient';
import type { PublicEventDetail, PublicOrganizerSummary, PublicTier, TierQuotaUpdatedPayload } from '@/types/nesavent';

export default function Show({
    event,
    organizer,
    tiers: initialTiers,
    status_banner,
    can_checkout,
    user_unesa_eligible,
    waitlisted_tier_ids = [],
    server_now_ts,
}: {
    event: PublicEventDetail;
    organizer: PublicOrganizerSummary;
    tiers: PublicTier[];
    status_banner: string | null;
    can_checkout: boolean;
    user_unesa_eligible: boolean;
    waitlisted_tier_ids?: number[];
    server_now_ts?: number;
}) {
    const [tiers, setTiers] = useState<PublicTier[]>(initialTiers);

    useEffect(() => {
        setTiers(initialTiers);
    }, [initialTiers]);

    useEffect(() => {
        return subscribePublicChannel<TierQuotaUpdatedPayload>(`event.${event.id}`, 'TierQuotaUpdated', (payload) => {
            if (payload.event_id !== event.id) return;
            setTiers((prev) =>
                prev.map((tier) =>
                    tier.id === payload.tier_id ? { ...tier, available_quota: payload.available_quota } : tier,
                ),
            );
        });
    }, [event.id]);

    const imgUrl = posterUrl(event.poster_path);
    const canExportCalendar = event.status === 'published' || event.status === 'closed';

    return (
        <AppLayout title={event.title}>
            <div className="flex flex-col gap-6">
                <div>
                    <Link
                        href="/"
                        className="inline-flex items-center gap-1.5 text-sm font-semibold text-primary hover:underline"
                    >
                        <ArrowLeft className="size-4" />
                        Kembali ke Katalog Event
                    </Link>
                </div>

                <StatusBanner statusBanner={status_banner} />

                <div className="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-start">
                    <div className="flex flex-col gap-6 lg:col-span-7">
                        <div className="aspect-[16/10] w-full overflow-hidden rounded-2xl border border-border bg-unesa-navy shadow-xs">
                            {imgUrl ? (
                                <img
                                    src={imgUrl}
                                    alt={`Poster ${event.title}`}
                                    width={1200}
                                    height={750}
                                    fetchPriority="high"
                                    className="size-full object-cover"
                                />
                            ) : (
                                <div className="flex size-full flex-col justify-between bg-gradient-to-br from-unesa-navy via-unesa-navy to-unesa-navy-deep p-6 text-white sm:p-8">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <span className="rounded-md border border-white/20 bg-white/10 px-2.5 py-1 text-xs font-bold tracking-wide uppercase">
                                            {CATEGORY_LABELS[event.category] ?? event.category}
                                        </span>
                                        <span className="text-xs font-semibold text-amber-300">
                                            Universitas Negeri Surabaya
                                        </span>
                                    </div>
                                    <div className="mt-6">
                                        <div className="mb-3 h-1 w-14 rounded-xs bg-unesa-gold" aria-hidden="true" />
                                        <p className="text-xs font-semibold text-amber-300">{organizer.name}</p>
                                        <p className="mt-1 text-2xl font-extrabold tracking-tight text-white sm:text-3xl">
                                            {event.title}
                                        </p>
                                    </div>
                                </div>
                            )}
                        </div>

                        <Card>
                            <CardHeader>
                                <div className="mb-2 flex flex-wrap gap-2">
                                    <CampusBadge campus={event.campus_location} />
                                    <FacultyBadge faculty={event.faculty} />
                                    <AudienceBadge audience={event.audience_type} />
                                    <Badge variant="outline">
                                        <Tag className="size-3" aria-hidden="true" />
                                        {CATEGORY_LABELS[event.category] ?? event.category}
                                    </Badge>
                                </div>
                                <h1 className="text-2xl leading-tight font-bold tracking-tight text-foreground sm:text-3xl">
                                    {event.title}
                                </h1>
                                <p className="mt-1 text-sm leading-relaxed text-muted-foreground sm:text-base">
                                    {event.summary}
                                </p>
                            </CardHeader>

                            <CardContent className="flex flex-col gap-5">
                                <Separator />

                                <div className="grid grid-cols-1 gap-4 rounded-xl border border-border bg-muted/40 p-4 sm:grid-cols-2">
                                    <div className="flex items-start gap-2.5">
                                        <CalendarDays className="mt-0.5 size-4 shrink-0 text-primary" />
                                        <div className="flex flex-col items-start gap-2">
                                            <div>
                                                <p className="text-xs font-semibold text-muted-foreground uppercase">
                                                    Waktu Pelaksanaan
                                                </p>
                                                <p className="mt-0.5 text-sm font-semibold text-foreground">
                                                    {formatDateRangeId(event.start_at, event.end_at)}
                                                </p>
                                            </div>
                                            {canExportCalendar && (
                                                <a
                                                    href={`/events/${event.slug}/calendar.ics`}
                                                    download={`${event.slug}.ics`}
                                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                                >
                                                    <CalendarPlus data-icon="inline-start" aria-hidden="true" />
                                                    Simpan ke Kalender (.ics)
                                                </a>
                                            )}
                                        </div>
                                    </div>

                                    <div className="flex items-start gap-2.5">
                                        <MapPin className="mt-0.5 size-4 shrink-0 text-primary" />
                                        <div>
                                            <p className="text-xs font-semibold text-muted-foreground uppercase">
                                                Lokasi / Ruangan
                                            </p>
                                            <p className="mt-0.5 text-sm font-semibold text-foreground">
                                                {event.venue_name}
                                            </p>
                                        </div>
                                    </div>

                                    <div className="flex items-start gap-2.5 sm:col-span-2">
                                        <Building2 className="mt-0.5 size-4 shrink-0 text-primary" />
                                        <div>
                                            <p className="text-xs font-semibold text-muted-foreground uppercase">
                                                Penyelenggara Terverifikasi
                                            </p>
                                            <div className="mt-0.5 flex flex-wrap items-center gap-2">
                                                <Link
                                                    href={`/organizers/${organizer.slug}`}
                                                    className="inline-flex min-h-11 items-center gap-1.5 rounded-md text-sm font-bold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                                                >
                                                    <Users className="size-3.5 text-primary" aria-hidden="true" />
                                                    {organizer.name}
                                                </Link>
                                                <Badge variant="secondary">
                                                    {ORG_TYPE_LABELS[organizer.org_type] ?? organizer.org_type}
                                                </Badge>
                                            </div>
                                        </div>
                                    </div>
                                </div>

                                <div className="flex flex-col gap-2">
                                    <h2 className="text-base font-bold text-foreground">Tentang Acara Ini</h2>
                                    <p className="whitespace-pre-line text-sm leading-relaxed text-foreground/90">
                                        {event.description}
                                    </p>
                                </div>
                            </CardContent>
                        </Card>
                    </div>

                    <div className="lg:col-span-5">
                        <CheckoutDrawer
                            eventSlug={event.slug}
                            audienceType={event.audience_type}
                            tiers={tiers}
                            canCheckout={can_checkout}
                            userUnesaEligible={user_unesa_eligible}
                            waitlistedTierIds={waitlisted_tier_ids}
                            serverNowTs={server_now_ts}
                        />
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
