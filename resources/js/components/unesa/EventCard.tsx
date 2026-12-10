import { Link } from '@inertiajs/react';
import { ArrowRight, Gamepad2, Music, Palette, Presentation, Trophy, Users } from 'lucide-react';
import type { ComponentType } from 'react';
import {
    CAMPUS_SHORT_LABELS,
    CATEGORY_LABELS,
    formatCompactDateTimeId,
    formatRupiah,
    getEventDateParts,
    posterUrl,
} from '@/lib/format';
import type { EventCategory, PublicEventCard } from '@/types/nesavent';

function formatPriceLabel(minPriceIdr: number | null): string {
    if (minPriceIdr === null) return 'Cek tiket';
    if (minPriceIdr === 0) return 'Gratis';
    return `Mulai ${formatRupiah(minPriceIdr)}`;
}

function getSpecialTag(event: PublicEventCard): { label: string; className: string } | null {
    if (event.status === 'closed') {
        return { label: 'Ditutup', className: 'text-amber-700' };
    }
    if (event.available_quota <= 0) {
        return { label: 'Habis', className: 'text-destructive' };
    }
    if (event.available_quota <= 20) {
        return { label: `Sisa ${event.available_quota}`, className: 'text-amber-700' };
    }
    if (event.audience_type === 'unesa_only') {
        return {
            label: 'Civitas UNESA',
            className: 'rounded-sm bg-unesa-gold-soft px-1.5 py-0.5 text-[11px] text-accent-foreground',
        };
    }
    return null;
}

const POSTER_SURFACE_BY_CATEGORY: Record<EventCategory, string> = {
    seminar_workshop: 'bg-unesa-navy',
    organisasi_pelatihan: 'bg-unesa-navy',
    konser_hiburan: 'bg-unesa-navy-deep',
    seni_budaya: 'bg-unesa-navy-deep',
    kompetisi_lomba: 'bg-[#162F63]',
    olahraga_esport: 'bg-[#162F63]',
};

const POSTER_ICON_BY_CATEGORY: Record<EventCategory, ComponentType<{ className?: string; 'aria-hidden'?: boolean }>> = {
    seminar_workshop: Presentation,
    konser_hiburan: Music,
    kompetisi_lomba: Trophy,
    olahraga_esport: Gamepad2,
    seni_budaya: Palette,
    organisasi_pelatihan: Users,
};

function EventPoster({
    event,
    priority = false,
    featured = false,
}: {
    event: PublicEventCard;
    priority?: boolean;
    featured?: boolean;
}) {
    const imgUrl = posterUrl(event.poster_path);
    const dateParts = getEventDateParts(event.start_at);
    const surfaceClass = POSTER_SURFACE_BY_CATEGORY[event.category] ?? 'bg-unesa-navy';
    const CategoryIcon = POSTER_ICON_BY_CATEGORY[event.category] ?? Presentation;

    return (
        <div
            className={
                featured
                    ? 'relative aspect-[16/10] w-full overflow-hidden bg-unesa-navy lg:aspect-auto lg:h-full lg:min-h-[280px]'
                    : 'relative aspect-[16/10] w-full overflow-hidden rounded-xl bg-unesa-navy ring-1 ring-border/70'
            }
        >
            {imgUrl ? (
                <img
                    src={imgUrl}
                    alt={`Poster ${event.title}`}
                    width={featured ? 800 : 640}
                    height={featured ? 500 : 400}
                    className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                    loading={priority ? 'eager' : 'lazy'}
                    fetchPriority={priority ? 'high' : undefined}
                />
            ) : (
                <div
                    className={`relative flex size-full items-center justify-between overflow-hidden p-6 text-white ${surfaceClass}`}
                >
                    <div
                        className="absolute -right-8 -bottom-8 size-40 rounded-full border border-white/10"
                        aria-hidden="true"
                    />
                    <div className="relative z-10 flex items-center gap-4">
                        {dateParts ? (
                            <div className="flex items-center gap-3.5">
                                <span className="text-4xl leading-none font-black tracking-tight text-white tabular-nums sm:text-5xl">
                                    {dateParts.day}
                                </span>
                                <div className="h-10 w-1 bg-unesa-gold" aria-hidden="true" />
                                <div className="flex flex-col text-xs font-bold tracking-widest uppercase">
                                    <span className="text-white">{dateParts.month}</span>
                                    <span className="text-amber-300">{CAMPUS_SHORT_LABELS[event.campus_location]}</span>
                                </div>
                            </div>
                        ) : (
                            <div className="h-1 w-12 bg-unesa-gold" aria-hidden="true" />
                        )}
                    </div>
                    <span className="relative z-10 flex size-12 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-white/10 text-amber-300">
                        <CategoryIcon className="size-6" aria-hidden={true} />
                    </span>
                </div>
            )}
        </div>
    );
}

export function EventCard({
    event,
    priority = false,
    headingLevel = 'h2',
}: {
    event: PublicEventCard;
    priority?: boolean;
    headingLevel?: 'h2' | 'h3';
}) {
    const priceLabel = formatPriceLabel(event.min_price_idr);
    const specialTag = getSpecialTag(event);
    const dateParts = getEventDateParts(event.start_at);
    const HeadingTag = headingLevel;
    const shortDate = dateParts ? `${dateParts.day} ${dateParts.month}` : formatCompactDateTimeId(event.start_at);

    return (
        <article className="group relative flex h-full flex-col rounded-xl">
            <EventPoster event={event} priority={priority} />

            <div className="mt-3 flex flex-1 flex-col gap-1.5">
                <HeadingTag className="line-clamp-2 text-[15px] leading-snug font-bold tracking-tight text-foreground transition-colors group-hover:text-primary sm:text-base">
                    <Link
                        href={`/events/${event.slug}`}
                        className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                    >
                        {event.title}
                    </Link>
                </HeadingTag>

                <p className="truncate text-xs text-muted-foreground tabular-nums">
                    {shortDate} · {CAMPUS_SHORT_LABELS[event.campus_location]}
                </p>

                <div className="mt-auto flex items-center justify-between gap-2 pt-2">
                    <span className="text-sm font-extrabold text-unesa-navy tabular-nums">{priceLabel}</span>
                    {specialTag && (
                        <span className={`text-xs font-bold tabular-nums ${specialTag.className}`}>
                            {specialTag.label}
                        </span>
                    )}
                </div>
            </div>
        </article>
    );
}

export function FeaturedEventCard({ event }: { event: PublicEventCard }) {
    const priceLabel = formatPriceLabel(event.min_price_idr);
    const specialTag = getSpecialTag(event);
    const dateParts = getEventDateParts(event.start_at);
    const shortDate = dateParts ? `${dateParts.day} ${dateParts.month}` : formatCompactDateTimeId(event.start_at);

    return (
        <article className="group relative grid grid-cols-1 overflow-hidden rounded-2xl border border-border bg-card shadow-2xs transition-[border-color,box-shadow] duration-200 hover:border-primary/40 hover:shadow-sm lg:grid-cols-12">
            <div className="lg:col-span-6 xl:col-span-7">
                <EventPoster event={event} priority featured />
            </div>

            <div className="flex flex-col justify-between gap-5 p-5 sm:p-7 lg:col-span-6 xl:col-span-5">
                <div className="space-y-2.5">
                    <span className="inline-block text-xs font-bold tracking-wider text-unesa-navy uppercase">
                        {CATEGORY_LABELS[event.category] ?? event.category} ·{' '}
                        {CAMPUS_SHORT_LABELS[event.campus_location]}
                    </span>

                    <h2 className="line-clamp-2 text-xl leading-snug font-extrabold tracking-tight text-foreground transition-colors group-hover:text-primary sm:text-2xl">
                        <Link
                            href={`/events/${event.slug}`}
                            className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                        >
                            {event.title}
                        </Link>
                    </h2>

                    <p className="text-sm font-medium text-muted-foreground tabular-nums">{shortDate}</p>
                </div>

                <div className="flex items-center justify-between gap-4 border-t border-border pt-4">
                    <div className="flex items-center gap-2.5">
                        <span className="text-base font-extrabold text-unesa-navy tabular-nums">{priceLabel}</span>
                        {specialTag && (
                            <span className={`text-xs font-bold tabular-nums ${specialTag.className}`}>
                                {specialTag.label}
                            </span>
                        )}
                    </div>
                    <span className="inline-flex h-10 items-center gap-1.5 rounded-lg bg-unesa-gold px-4 text-sm font-semibold text-slate-950 transition-colors group-hover:bg-amber-500">
                        Tiket
                        <ArrowRight className="size-4" aria-hidden="true" />
                    </span>
                </div>
            </div>
        </article>
    );
}
