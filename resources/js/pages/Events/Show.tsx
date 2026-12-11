import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    ArrowLeft,
    Bookmark,
    Building2,
    CalendarDays,
    CalendarPlus,
    Check,
    MapPin,
    Share2,
    Tag,
    Users,
} from '@/components/icons';
import { useEffect, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { AudienceBadge, CampusBadge, FacultyBadge } from '@/components/unesa/CampusBadge';
import { CheckoutDrawer } from '@/components/unesa/CheckoutDrawer';
import { StatusBanner } from '@/components/unesa/StatusBanner';
import { AppLayout } from '@/layouts/AppLayout';
import {
    CAMPUS_LABELS,
    CAMPUS_SHORT_LABELS,
    CATEGORY_LABELS,
    ORG_TYPE_LABELS,
    formatDateRangeId,
    posterUrl,
} from '@/lib/format';
import { subscribePublicChannel } from '@/lib/reverbClient';
import type {
    PublicEventDetail,
    PublicOrganizerSummary,
    PublicTier,
    SharedPageProps,
    TierQuotaUpdatedPayload,
} from '@/types/nesavent';

export default function Show({
    event,
    organizer,
    tiers: initialTiers,
    status_banner,
    can_checkout,
    user_unesa_eligible,
    is_bookmarked = false,
    waitlisted_tier_ids = [],
    server_now_ts,
}: {
    event: PublicEventDetail;
    organizer: PublicOrganizerSummary;
    tiers: PublicTier[];
    status_banner: string | null;
    can_checkout: boolean;
    user_unesa_eligible: boolean;
    is_bookmarked?: boolean;
    waitlisted_tier_ids?: number[];
    server_now_ts?: number;
}) {
    const { auth } = usePage<SharedPageProps>().props;
    const [tiers, setTiers] = useState<PublicTier[]>(initialTiers);
    const [copied, setCopied] = useState(false);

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

    const handleShare = async () => {
        if (typeof window === 'undefined') return;
        const shareUrl = window.location.href;
        try {
            if (navigator.clipboard?.writeText) {
                await navigator.clipboard.writeText(shareUrl);
                setCopied(true);
                window.setTimeout(() => setCopied(false), 2000);
                return;
            }
        } catch {
            // Fall through to execCommand fallback
        }
        const textarea = document.createElement('textarea');
        textarea.value = shareUrl;
        textarea.setAttribute('readonly', '');
        textarea.style.position = 'absolute';
        textarea.style.left = '-9999px';
        document.body.appendChild(textarea);
        textarea.select();
        document.execCommand('copy');
        document.body.removeChild(textarea);
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
    };

    const handleBookmark = () => {
        if (!auth?.user) {
            router.visit('/login');
            return;
        }
        router.post(`/events/${event.slug}/bookmark`, {}, { preserveScroll: true });
    };

    const imgUrl = posterUrl(event.poster_path);
    const canExportCalendar = event.status === 'published' || event.status === 'closed';
    const minPrice = tiers.length > 0 ? Math.min(...tiers.map((t) => t.price_idr)) : undefined;

    const jsonLd = {
        '@context': 'https://schema.org',
        '@type': 'Event',
        name: event.title,
        description: event.summary,
        startDate: event.start_at,
        endDate: event.end_at,
        eventAttendanceMode:
            event.campus_location === 'online'
                ? 'https://schema.org/OnlineEventAttendanceMode'
                : 'https://schema.org/OfflineEventAttendanceMode',
        eventStatus:
            event.status === 'cancelled' ? 'https://schema.org/EventCancelled' : 'https://schema.org/EventScheduled',
        location: {
            '@type': 'Place',
            name: `${event.venue_name}, ${CAMPUS_LABELS[event.campus_location] ?? event.campus_location}`,
        },
        organizer: {
            '@type': 'Organization',
            name: organizer.name,
        },
        ...(imgUrl ? { image: [imgUrl] } : {}),
        ...(minPrice !== undefined
            ? {
                  offers: {
                      '@type': 'Offer',
                      price: minPrice,
                      priceCurrency: 'IDR',
                  },
              }
            : {}),
    };

    return (
        <AppLayout title={event.title}>
            {event.status !== 'draft' && (
                <Head>
                    <script type="application/ld+json">{JSON.stringify(jsonLd).replace(/</g, '\\u003c')}</script>
                </Head>
            )}
            <div className="flex flex-col gap-6">
                <div className="flex items-center justify-between gap-4">
                    <Link
                        href="/events"
                        className="inline-flex min-h-11 items-center gap-1.5 rounded-md text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                    >
                        <ArrowLeft className="size-4" aria-hidden="true" />
                        Katalog Event
                    </Link>

                    <div className="flex items-center gap-2">
                        <Button
                            type="button"
                            variant={is_bookmarked ? 'gold' : 'outline'}
                            size="sm"
                            aria-pressed={is_bookmarked}
                            onClick={handleBookmark}
                            className="min-h-10 gap-1.5 px-3"
                        >
                            <Bookmark className={`size-4 ${is_bookmarked ? 'fill-current' : ''}`} aria-hidden="true" />
                            <span>{is_bookmarked ? 'Tersimpan' : 'Simpan'}</span>
                        </Button>

                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={handleShare}
                            aria-live="polite"
                            className="min-h-10 gap-1.5 px-3"
                        >
                            {copied ? (
                                <Check className="size-4 text-emerald-700" aria-hidden="true" />
                            ) : (
                                <Share2 className="size-4" aria-hidden="true" />
                            )}
                            <span>{copied ? 'Tautan disalin' : 'Bagikan'}</span>
                        </Button>
                    </div>
                </div>

                <StatusBanner statusBanner={status_banner} />

                <div className="grid grid-cols-1 gap-8 lg:grid-cols-12 lg:items-start">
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
                                <div className="relative flex size-full flex-col justify-between overflow-hidden bg-unesa-navy p-6 text-white sm:p-8">
                                    <div
                                        className="absolute -right-12 -bottom-12 size-64 rounded-full border border-white/10"
                                        aria-hidden="true"
                                    />
                                    <div className="relative z-10 flex flex-wrap items-center justify-between gap-2">
                                        <span className="rounded-md border border-white/20 bg-white/10 px-2.5 py-1 text-xs font-bold tracking-wide uppercase">
                                            {CATEGORY_LABELS[event.category] ?? event.category}
                                        </span>
                                        <span className="text-xs font-bold tracking-wider text-amber-300 uppercase">
                                            {CAMPUS_SHORT_LABELS[event.campus_location] ?? event.campus_location}
                                        </span>
                                    </div>
                                    <div className="relative z-10 mt-6">
                                        <div className="mb-3 h-1 w-14 rounded-xs bg-unesa-gold" aria-hidden="true" />
                                        <p className="text-xs font-semibold text-amber-300">{organizer.name}</p>
                                        <p className="mt-1 text-2xl font-extrabold tracking-tight text-white sm:text-3xl">
                                            {event.title}
                                        </p>
                                    </div>
                                </div>
                            )}
                        </div>

                        <div className="flex flex-col gap-6">
                            <header className="flex flex-col gap-3">
                                <div className="flex flex-wrap gap-2">
                                    <CampusBadge
                                        campus={event.campus_location}
                                        href={`/events?campus=${event.campus_location}`}
                                    />
                                    <FacultyBadge faculty={event.faculty} href={`/events?faculty=${event.faculty}`} />
                                    <AudienceBadge
                                        audience={event.audience_type}
                                        href={`/events?audience=${event.audience_type}`}
                                    />
                                    <Link
                                        href={`/events?category=${event.category}`}
                                        className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                    >
                                        <Badge
                                            variant="outline"
                                            className="transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy"
                                        >
                                            <Tag className="size-3" aria-hidden="true" />
                                            {CATEGORY_LABELS[event.category] ?? event.category}
                                        </Badge>
                                    </Link>
                                    {event.requires_approval && (
                                        <Badge variant="warning">Perlu Persetujuan Panitia</Badge>
                                    )}
                                </div>
                                <h1 className="text-2xl leading-tight font-extrabold tracking-tight text-foreground sm:text-3xl">
                                    {event.title}
                                </h1>
                                <p className="text-sm leading-relaxed text-muted-foreground sm:text-base">
                                    {event.summary}
                                </p>
                            </header>

                            <div className="grid grid-cols-1 gap-4 rounded-xl border border-border bg-card p-5 sm:grid-cols-2">
                                <div className="flex items-start gap-2.5">
                                    <CalendarDays className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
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
                                    <MapPin className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                    <div>
                                        <p className="text-xs font-semibold text-muted-foreground uppercase">
                                            Lokasi / Ruangan
                                        </p>
                                        <p className="mt-0.5 text-sm font-semibold text-foreground">
                                            {event.venue_name}
                                        </p>
                                    </div>
                                </div>

                                <div className="flex items-start gap-2.5 border-t border-border/70 pt-4 sm:col-span-2">
                                    <Building2 className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                    <div>
                                        <p className="text-xs font-semibold text-muted-foreground uppercase">
                                            Penyelenggara
                                        </p>
                                        <div className="mt-0.5 flex flex-wrap items-center gap-2">
                                            <Link
                                                href={`/organizers/${organizer.slug}`}
                                                className="inline-flex min-h-11 items-center gap-1.5 rounded-md text-sm font-bold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                                            >
                                                <Users className="size-3.5 text-primary" aria-hidden="true" />
                                                {organizer.name}
                                            </Link>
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
                                        </div>
                                    </div>
                                </div>
                            </div>

                            <section className="flex flex-col gap-2.5 border-t border-border/80 pt-5">
                                <h2 className="text-base font-extrabold text-foreground">Tentang Acara</h2>
                                <p className="whitespace-pre-line text-sm leading-relaxed text-foreground/90">
                                    {event.description}
                                </p>
                            </section>
                        </div>
                    </div>

                    <div className="lg:col-span-5">
                        <CheckoutDrawer
                            eventSlug={event.slug}
                            audienceType={event.audience_type}
                            tiers={tiers}
                            canCheckout={can_checkout}
                            userUnesaEligible={user_unesa_eligible}
                            waitlistedTierIds={waitlisted_tier_ids}
                            customFields={event.custom_fields ?? []}
                            requiresApproval={Boolean(event.requires_approval)}
                            serverNowTs={server_now_ts}
                        />
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
