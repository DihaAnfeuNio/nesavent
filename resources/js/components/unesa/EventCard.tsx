import { Link, router, usePage } from '@inertiajs/react';
import { Bookmark, Gamepad2, Music, Palette, Presentation, Trophy, Users } from '@/components/icons';
import type { ComponentType, MouseEvent } from 'react';
import { CAMPUS_SHORT_LABELS, formatCompactDateTimeId, formatRupiah, getEventDateParts, posterUrl } from '@/lib/format';
import type { EventCategory, PublicEventCard, SharedPageProps } from '@/types/nesavent';

function formatPriceLabel(minPriceIdr: number | null): string {
    if (minPriceIdr === null) return 'Cek tiket';
    if (minPriceIdr === 0) return 'Gratis';
    return `Mulai ${formatRupiah(minPriceIdr)}`;
}

function formatTitleCaseMonth(month: string): string {
    if (!month) return month;
    return month.charAt(0).toUpperCase() + month.slice(1).toLowerCase();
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

function EventPoster({ event, priority = false }: { event: PublicEventCard; priority?: boolean }) {
    const imgUrl = posterUrl(event.poster_path);
    const dateParts = getEventDateParts(event.start_at);
    const surfaceClass = POSTER_SURFACE_BY_CATEGORY[event.category] ?? 'bg-unesa-navy';
    const CategoryIcon = POSTER_ICON_BY_CATEGORY[event.category] ?? Presentation;

    return (
        <div className="relative aspect-[16/10] w-full overflow-hidden rounded-xl bg-unesa-navy ring-1 ring-border/70">
            {imgUrl ? (
                <img
                    src={imgUrl}
                    alt={`Poster ${event.title}`}
                    width={640}
                    height={400}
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
    isBookmarked = false,
    showBookmark = false,
    bookmarkRedirect,
}: {
    event: PublicEventCard;
    priority?: boolean;
    headingLevel?: 'h2' | 'h3';
    isBookmarked?: boolean;
    showBookmark?: boolean;
    bookmarkRedirect?: string;
}) {
    const { auth } = usePage<SharedPageProps>().props;
    const priceLabel = formatPriceLabel(event.min_price_idr);
    const specialTag = getSpecialTag(event);
    const dateParts = getEventDateParts(event.start_at);
    const HeadingTag = headingLevel;
    const shortDate = dateParts
        ? `${dateParts.day} ${formatTitleCaseMonth(dateParts.month)}`
        : formatCompactDateTimeId(event.start_at);

    const handleBookmarkClick = (e: MouseEvent) => {
        e.preventDefault();
        e.stopPropagation();
        if (!auth?.user) {
            router.visit('/login');
            return;
        }
        const query = bookmarkRedirect ? `?redirect=${encodeURIComponent(bookmarkRedirect)}` : '';
        router.post(
            `/events/${event.slug}/bookmark${query}`,
            {},
            {
                preserveScroll: true,
            },
        );
    };

    return (
        <article className="group relative flex h-full flex-col rounded-xl">
            <div className="relative">
                <EventPoster event={event} priority={priority} />
                {showBookmark && (
                    <button
                        type="button"
                        onClick={handleBookmarkClick}
                        aria-label={isBookmarked ? `Hapus ${event.title} dari tersimpan` : `Simpan ${event.title}`}
                        aria-pressed={isBookmarked}
                        className={`absolute top-2.5 right-2.5 z-10 inline-flex size-9 cursor-pointer items-center justify-center rounded-full border shadow-sm backdrop-blur-xs transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold ${
                            isBookmarked
                                ? 'border-unesa-gold bg-unesa-gold text-slate-950'
                                : 'border-border/80 bg-card/90 text-foreground hover:bg-card'
                        }`}
                    >
                        <Bookmark className={`size-4 ${isBookmarked ? 'fill-current' : ''}`} aria-hidden="true" />
                    </button>
                )}
            </div>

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
