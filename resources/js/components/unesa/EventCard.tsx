import { Link } from '@inertiajs/react';
import { ArrowRight } from 'lucide-react';
import {
    CAMPUS_LABELS,
    CAMPUS_SHORT_LABELS,
    CATEGORY_LABELS,
    formatCompactDateTimeId,
    formatRupiah,
    getEventDateParts,
    posterUrl,
} from '@/lib/format';
import type { EventCategory, Faculty, PublicEventCard } from '@/types/nesavent';

function formatPriceLabel(minPriceIdr: number | null): string {
    if (minPriceIdr === null) return 'Belum ada tier';
    if (minPriceIdr === 0) return 'Gratis';
    return `Mulai ${formatRupiah(minPriceIdr)}`;
}

function formatQuotaInfo(event: PublicEventCard): { label: string; className: string } {
    if (event.status === 'closed') {
        return { label: 'Penjualan ditutup', className: 'font-semibold text-amber-800' };
    }
    if (event.available_quota <= 0) {
        return { label: 'Kuota habis', className: 'font-semibold text-destructive' };
    }
    if (event.available_quota <= 20) {
        return { label: `Sisa ${event.available_quota} tiket`, className: 'font-semibold text-amber-800' };
    }
    return { label: `Sisa ${event.available_quota} kuota`, className: 'font-medium text-muted-foreground' };
}

function formatFacultyCode(faculty: Faculty): string {
    return faculty === 'LINTAS_FAKULTAS' ? 'LINTAS FAKULTAS' : faculty;
}

const POSTER_SURFACE_BY_CATEGORY: Record<EventCategory, string> = {
    seminar_workshop: 'bg-unesa-navy',
    organisasi_pelatihan: 'bg-unesa-navy',
    konser_hiburan: 'bg-unesa-navy-deep',
    seni_budaya: 'bg-unesa-navy-deep',
    kompetisi_lomba: 'bg-[#162F63]',
    olahraga_esport: 'bg-[#162F63]',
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

    return (
        <div
            className={
                featured
                    ? 'relative aspect-[16/10] w-full overflow-hidden bg-unesa-navy lg:aspect-auto lg:h-full lg:min-h-[300px]'
                    : 'relative aspect-[16/10] w-full overflow-hidden rounded-xl bg-unesa-navy ring-1 ring-border/80'
            }
        >
            {imgUrl ? (
                <>
                    <img
                        src={imgUrl}
                        alt={`Poster ${event.title}`}
                        width={featured ? 800 : 640}
                        height={featured ? 500 : 400}
                        className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                        loading={priority ? 'eager' : 'lazy'}
                        fetchPriority={priority ? 'high' : undefined}
                    />
                    {dateParts && (
                        <div className="absolute top-3 left-3 rounded-md bg-card/95 px-2.5 py-1 text-xs font-bold tracking-wide text-foreground shadow-xs tabular-nums">
                            {dateParts.day} {dateParts.month}
                        </div>
                    )}
                </>
            ) : (
                <div className={`flex size-full flex-col justify-between p-5 text-white ${surfaceClass}`}>
                    <div className="flex items-center justify-between gap-2 border-b border-white/15 pb-3 text-[11px] font-semibold tracking-wider uppercase">
                        <span className="text-amber-300">{formatFacultyCode(event.faculty)}</span>
                        <span className="text-slate-200">{CAMPUS_SHORT_LABELS[event.campus_location]}</span>
                    </div>

                    <div className="my-auto flex items-center gap-4 py-3">
                        {dateParts ? (
                            <div className="flex items-center gap-3.5">
                                <span className="text-4xl leading-none font-black tracking-tight text-white tabular-nums sm:text-5xl">
                                    {dateParts.day}
                                </span>
                                <div className="h-9 w-0.5 bg-unesa-gold" aria-hidden="true" />
                                <div className="flex flex-col text-xs font-bold tracking-widest text-slate-100 uppercase">
                                    <span>{dateParts.month}</span>
                                    <span className="text-amber-300">{dateParts.weekday}</span>
                                </div>
                            </div>
                        ) : (
                            <div className="h-1 w-10 bg-unesa-gold" aria-hidden="true" />
                        )}
                    </div>

                    <div className="flex items-center justify-between gap-2 border-t border-white/15 pt-2.5 text-[11px] font-semibold tracking-wide text-slate-200 uppercase">
                        <span>{CATEGORY_LABELS[event.category] ?? event.category}</span>
                        <span className="text-white/75">UNESA</span>
                    </div>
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
    const quota = formatQuotaInfo(event);
    const HeadingTag = headingLevel;

    return (
        <article className="group relative flex h-full flex-col rounded-xl">
            <EventPoster event={event} priority={priority} />

            <div className="mt-3.5 flex flex-1 flex-col">
                <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-unesa-navy tabular-nums">
                        {formatCompactDateTimeId(event.start_at)}
                    </span>
                    {event.audience_type === 'unesa_only' && (
                        <span className="shrink-0 rounded-sm bg-unesa-gold-soft px-2 py-0.5 text-[11px] font-bold text-accent-foreground">
                            Civitas UNESA
                        </span>
                    )}
                </div>

                <HeadingTag className="mt-1.5 line-clamp-2 text-[17px] leading-snug font-bold tracking-tight text-foreground transition-colors group-hover:text-primary">
                    <Link
                        href={`/events/${event.slug}`}
                        className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                    >
                        {event.title}
                    </Link>
                </HeadingTag>

                <p className="mt-1.5 truncate text-xs text-muted-foreground">
                    {CAMPUS_SHORT_LABELS[event.campus_location]} · {event.venue_name}
                </p>
                <p className="relative z-10 mt-1 truncate text-xs text-muted-foreground">
                    Oleh{' '}
                    <Link
                        href={`/organizers/${event.organizer.slug}`}
                        className="inline-flex min-h-11 items-center rounded-sm font-medium text-foreground/85 hover:text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                    >
                        {event.organizer.name}
                    </Link>
                </p>

                <div className="mt-auto pt-4">
                    <div className="flex items-baseline justify-between gap-3 border-t border-border/80 pt-3">
                        <span className="text-sm font-extrabold text-unesa-navy tabular-nums">{priceLabel}</span>
                        <span className={`text-xs tabular-nums ${quota.className}`}>{quota.label}</span>
                    </div>
                </div>
            </div>
        </article>
    );
}

export function FeaturedEventCard({ event }: { event: PublicEventCard }) {
    const priceLabel = formatPriceLabel(event.min_price_idr);
    const quota = formatQuotaInfo(event);

    return (
        <article className="group relative grid grid-cols-1 overflow-hidden rounded-2xl border border-border bg-card shadow-2xs transition-[border-color,box-shadow] duration-200 hover:border-primary/40 hover:shadow-sm lg:grid-cols-12">
            <div className="lg:col-span-6 xl:col-span-7">
                <EventPoster event={event} priority featured />
            </div>

            <div className="flex flex-col justify-between p-5 sm:p-7 lg:col-span-6 xl:col-span-5">
                <div>
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="text-xs font-bold tracking-wider text-unesa-navy uppercase">
                            Agenda Terdekat · {CATEGORY_LABELS[event.category] ?? event.category}
                        </span>
                        {event.audience_type === 'unesa_only' && (
                            <span className="shrink-0 rounded-sm bg-unesa-gold-soft px-2 py-0.5 text-[11px] font-bold text-accent-foreground">
                                Civitas UNESA
                            </span>
                        )}
                    </div>

                    <h2 className="mt-2.5 text-xl leading-snug font-extrabold tracking-tight text-foreground transition-colors group-hover:text-primary sm:text-2xl">
                        <Link
                            href={`/events/${event.slug}`}
                            className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                        >
                            {event.title}
                        </Link>
                    </h2>

                    <p className="mt-2.5 line-clamp-2 text-sm leading-relaxed text-muted-foreground">{event.summary}</p>

                    <dl className="mt-4 flex flex-col gap-1 text-xs text-muted-foreground">
                        <div className="flex gap-1.5">
                            <dt className="sr-only">Jadwal</dt>
                            <dd className="text-sm font-semibold text-foreground tabular-nums">
                                {formatCompactDateTimeId(event.start_at)}
                            </dd>
                        </div>
                        <div className="flex gap-1.5">
                            <dt className="sr-only">Lokasi</dt>
                            <dd className="truncate">
                                {CAMPUS_LABELS[event.campus_location]} · {event.venue_name}
                            </dd>
                        </div>
                        <div className="relative z-10 flex gap-1.5">
                            <dt className="sr-only">Penyelenggara</dt>
                            <dd className="truncate">
                                Penyelenggara:{' '}
                                <Link
                                    href={`/organizers/${event.organizer.slug}`}
                                    className="inline-flex min-h-11 items-center rounded-sm font-semibold text-foreground hover:text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-0"
                                >
                                    {event.organizer.name}
                                </Link>
                            </dd>
                        </div>
                    </dl>
                </div>

                <div className="mt-6 flex flex-wrap items-center justify-between gap-4 border-t border-border pt-4">
                    <div className="flex flex-col">
                        <span className="text-base font-extrabold text-unesa-navy tabular-nums">{priceLabel}</span>
                        <span className={`text-xs tabular-nums ${quota.className}`}>{quota.label}</span>
                    </div>
                    <span className="inline-flex h-10 items-center gap-1.5 rounded-lg bg-unesa-gold px-4 text-sm font-semibold text-slate-950 transition-colors group-hover:bg-amber-500">
                        Lihat Tiket
                        <ArrowRight
                            className="size-4 transition-transform group-hover:translate-x-0.5"
                            aria-hidden="true"
                        />
                    </span>
                </div>
            </div>
        </article>
    );
}
