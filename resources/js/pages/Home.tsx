import { Link, router, usePage } from '@inertiajs/react';
import {
    ArrowRight,
    CalendarDays,
    ChevronLeft,
    ChevronRight,
    Gamepad2,
    MapPin,
    Music,
    Palette,
    Pause,
    Play,
    Presentation,
    Search,
    Ticket,
    Trophy,
    Users,
} from 'lucide-react';
import { type ComponentType, type FormEvent, useEffect, useState } from 'react';
import { DomainLink } from '@/components/DomainLink';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import {
    CAMPUS_SHORT_LABELS,
    CATEGORY_LABELS,
    formatCompactDateTimeId,
    formatRupiah,
    getEventDateParts,
    posterUrl,
} from '@/lib/format';
import { cn } from '@/lib/utils';
import type { EventCategory, PublicEventCard, SharedPageProps } from '@/types/nesavent';

interface HomeCategoryItem {
    value: EventCategory;
    label: string;
    event_count: number;
}

const CATEGORY_ICON_MAP: Record<EventCategory, ComponentType<{ className?: string; 'aria-hidden'?: boolean }>> = {
    seminar_workshop: Presentation,
    konser_hiburan: Music,
    kompetisi_lomba: Trophy,
    olahraga_esport: Gamepad2,
    seni_budaya: Palette,
    organisasi_pelatihan: Users,
};

const BANNER_SURFACES = ['bg-unesa-navy', 'bg-[#122D63]', 'bg-[#0B224E]', 'bg-[#15336B]'] as const;

function formatBannerPrice(minPriceIdr: number | null): string {
    if (minPriceIdr === null) return 'Cek pilihan tiket';
    if (minPriceIdr === 0) return 'Gratis';
    return `Mulai ${formatRupiah(minPriceIdr)}`;
}

export default function Home({
    featured_banners,
    recommended_events,
    categories,
}: {
    featured_banners: PublicEventCard[];
    recommended_events: PublicEventCard[];
    categories: HomeCategoryItem[];
}) {
    const page = usePage<SharedPageProps>();
    const organizer = page.props.auth?.organizer ?? null;
    const isPortalOrganizer =
        organizer !== null && (organizer.status === 'approved' || organizer.status === 'suspended');

    const [activeSlide, setActiveSlide] = useState(0);
    const [isPaused, setIsPaused] = useState(false);
    const [isHoverOrFocus, setIsHoverOrFocus] = useState(false);
    const [prefersReducedMotion, setPrefersReducedMotion] = useState(false);
    const [searchQuery, setSearchQuery] = useState('');

    const slideCount = featured_banners.length;
    const safeSlideIndex = slideCount > 0 ? activeSlide % slideCount : 0;
    const activeBanner = slideCount > 0 ? featured_banners[safeSlideIndex] : null;

    useEffect(() => {
        if (typeof window === 'undefined' || !window.matchMedia) return;
        const media = window.matchMedia('(prefers-reduced-motion: reduce)');
        const update = () => setPrefersReducedMotion(media.matches);
        update();
        media.addEventListener('change', update);
        return () => media.removeEventListener('change', update);
    }, []);

    useEffect(() => {
        if (slideCount <= 1 || isPaused || isHoverOrFocus || prefersReducedMotion) return;
        const timer = window.setInterval(() => {
            setActiveSlide((prev) => (prev + 1) % slideCount);
        }, 6500);
        return () => window.clearInterval(timer);
    }, [slideCount, isPaused, isHoverOrFocus, prefersReducedMotion]);

    const handlePrevSlide = () => {
        if (slideCount <= 1) return;
        setActiveSlide((prev) => (prev - 1 + slideCount) % slideCount);
    };

    const handleNextSlide = () => {
        if (slideCount <= 1) return;
        setActiveSlide((prev) => (prev + 1) % slideCount);
    };

    const handleSearchSubmit = (e: FormEvent) => {
        e.preventDefault();
        const trimmed = searchQuery.trim();
        router.get('/events', trimmed ? { q: trimmed } : {});
    };

    const activeBannerImg = activeBanner ? posterUrl(activeBanner.poster_path) : null;
    const activeBannerDate = activeBanner ? getEventDateParts(activeBanner.start_at) : null;
    const fallbackSurface = BANNER_SURFACES[safeSlideIndex % BANNER_SURFACES.length] ?? 'bg-unesa-navy';

    return (
        <AppLayout title="Beranda">
            <div className="flex flex-col gap-10 pb-4">
                <section aria-label="Banner sorotan dan pencarian cepat" className="flex flex-col gap-4">
                    <div
                        onMouseEnter={() => setIsHoverOrFocus(true)}
                        onMouseLeave={() => setIsHoverOrFocus(false)}
                        onFocus={() => setIsHoverOrFocus(true)}
                        onBlur={(e) => {
                            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                                setIsHoverOrFocus(false);
                            }
                        }}
                        className="relative overflow-hidden rounded-2xl border border-border/70 bg-unesa-navy text-white shadow-sm"
                    >
                        {activeBanner ? (
                            activeBannerImg ? (
                                <div className="relative min-h-[280px] sm:min-h-[340px] lg:min-h-[380px]">
                                    <img
                                        src={activeBannerImg}
                                        alt={`Banner ${activeBanner.title}`}
                                        width={1280}
                                        height={480}
                                        loading="eager"
                                        fetchPriority="high"
                                        className="absolute inset-0 size-full object-cover"
                                    />
                                    <div
                                        aria-hidden="true"
                                        className="absolute inset-0 bg-gradient-to-t from-slate-950/90 via-slate-950/45 to-slate-950/15"
                                    />
                                    <div
                                        className={cn(
                                            'relative z-10 flex min-h-[280px] flex-col justify-end gap-3 p-6 sm:min-h-[340px] sm:py-8 lg:min-h-[380px]',
                                            slideCount > 1 ? 'sm:px-18' : 'sm:px-10',
                                        )}
                                    >
                                        <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-amber-300">
                                            <span>{CATEGORY_LABELS[activeBanner.category]}</span>
                                            <span aria-hidden="true">/</span>
                                            <span className="text-slate-200">
                                                {CAMPUS_SHORT_LABELS[activeBanner.campus_location]}
                                            </span>
                                        </div>

                                        <h1 className="max-w-3xl text-2xl leading-tight font-extrabold tracking-tight text-white sm:text-4xl">
                                            {activeBanner.title}
                                        </h1>

                                        <p className="line-clamp-2 max-w-2xl text-sm leading-relaxed text-slate-200">
                                            {activeBanner.summary}
                                        </p>

                                        <div className="flex flex-wrap items-center justify-between gap-4 pt-2">
                                            <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-slate-100">
                                                <span className="inline-flex items-center gap-1.5">
                                                    <CalendarDays
                                                        className="size-4 text-amber-300"
                                                        aria-hidden="true"
                                                    />
                                                    <span>{formatCompactDateTimeId(activeBanner.start_at)}</span>
                                                </span>
                                                <span className="font-extrabold text-amber-300 tabular-nums">
                                                    {formatBannerPrice(activeBanner.min_price_idr)}
                                                </span>
                                            </div>

                                            <Link
                                                href={`/events/${activeBanner.slug}`}
                                                className={cn(
                                                    buttonVariants({ variant: 'gold', size: 'lg' }),
                                                    'min-h-11 px-5',
                                                )}
                                            >
                                                <Ticket className="size-4" aria-hidden="true" />
                                                Pesan Tiket
                                            </Link>
                                        </div>
                                    </div>
                                </div>
                            ) : (
                                <div
                                    className={cn(
                                        'flex min-h-[270px] flex-col justify-between gap-6 p-6 transition-colors duration-300 sm:min-h-[330px] sm:py-9 lg:flex-row lg:items-center lg:gap-10',
                                        slideCount > 1 ? 'sm:px-18' : 'sm:px-10',
                                        fallbackSurface,
                                    )}
                                >
                                    <div className="flex max-w-2xl flex-1 flex-col gap-3">
                                        <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-amber-300">
                                            <span>{CATEGORY_LABELS[activeBanner.category]}</span>
                                            <span aria-hidden="true">/</span>
                                            <span className="text-slate-200">
                                                {CAMPUS_SHORT_LABELS[activeBanner.campus_location]}
                                            </span>
                                            <span aria-hidden="true">/</span>
                                            <span className="text-slate-200">{activeBanner.organizer.name}</span>
                                        </div>

                                        <h1 className="text-2xl leading-tight font-extrabold tracking-tight text-white sm:text-4xl">
                                            {activeBanner.title}
                                        </h1>

                                        <p className="line-clamp-2 text-sm leading-relaxed text-slate-200 sm:text-base">
                                            {activeBanner.summary}
                                        </p>

                                        <div className="flex flex-wrap items-center gap-4 pt-2">
                                            <Link
                                                href={`/events/${activeBanner.slug}`}
                                                className={cn(
                                                    buttonVariants({ variant: 'gold', size: 'lg' }),
                                                    'min-h-11 px-5',
                                                )}
                                            >
                                                <Ticket className="size-4" aria-hidden="true" />
                                                Pesan Tiket
                                            </Link>

                                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-200 sm:text-sm">
                                                <span className="inline-flex items-center gap-1.5">
                                                    <MapPin className="size-4 text-amber-300" aria-hidden="true" />
                                                    <span className="max-w-52 truncate">{activeBanner.venue_name}</span>
                                                </span>
                                            </div>
                                        </div>
                                    </div>

                                    <div className="flex shrink-0 items-center justify-between gap-5 rounded-xl border border-white/15 bg-white/10 p-4 sm:p-5 lg:w-64 lg:flex-col lg:items-start">
                                        {activeBannerDate && (
                                            <div className="flex items-center gap-3.5">
                                                <span className="text-4xl leading-none font-black text-white tabular-nums sm:text-5xl">
                                                    {activeBannerDate.day}
                                                </span>
                                                <div className="h-10 w-1 bg-unesa-gold" aria-hidden="true" />
                                                <div className="flex flex-col text-xs font-bold tracking-wider uppercase">
                                                    <span className="text-white">{activeBannerDate.month}</span>
                                                    <span className="text-amber-300">{activeBannerDate.weekday}</span>
                                                </div>
                                            </div>
                                        )}
                                        <div className="border-white/15 text-right lg:w-full lg:border-t lg:pt-3 lg:text-left">
                                            <p className="text-[11px] font-medium text-slate-300">Harga tiket</p>
                                            <p className="text-base font-extrabold text-amber-300 tabular-nums sm:text-lg">
                                                {formatBannerPrice(activeBanner.min_price_idr)}
                                            </p>
                                        </div>
                                    </div>
                                </div>
                            )
                        ) : (
                            <div className="flex min-h-[250px] flex-col justify-center gap-3 p-6 sm:min-h-[300px] sm:p-10">
                                <h1 className="max-w-2xl text-2xl font-extrabold tracking-tight text-white sm:text-4xl">
                                    Temukan dan Pesan E-Tiket Event Kampus UNESA
                                </h1>
                                <p className="max-w-2xl text-sm leading-relaxed text-slate-200 sm:text-base">
                                    Seminar, konser mahasiswa, kompetisi, hingga pelatihan dari UKM, BEM, dan HIMA
                                    lintas kampus UNESA dalam satu portal tiket.
                                </p>
                                <div className="pt-2">
                                    <Link
                                        href="/events"
                                        className={cn(buttonVariants({ variant: 'gold', size: 'lg' }), 'min-h-11 px-5')}
                                    >
                                        Buka Katalog Event
                                        <ArrowRight className="size-4" aria-hidden="true" />
                                    </Link>
                                </div>
                            </div>
                        )}

                        {slideCount > 1 && (
                            <>
                                <button
                                    type="button"
                                    onClick={handlePrevSlide}
                                    aria-label="Banner sebelumnya"
                                    className="hidden size-11 cursor-pointer items-center justify-center rounded-full border border-border/70 bg-card/95 text-foreground shadow-md transition-colors hover:bg-card focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold sm:absolute sm:top-1/2 sm:left-4 sm:z-20 sm:inline-flex sm:-translate-y-1/2"
                                >
                                    <ChevronLeft className="size-5" aria-hidden="true" />
                                </button>
                                <button
                                    type="button"
                                    onClick={handleNextSlide}
                                    aria-label="Banner berikutnya"
                                    className="hidden size-11 cursor-pointer items-center justify-center rounded-full border border-border/70 bg-card/95 text-foreground shadow-md transition-colors hover:bg-card focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold sm:absolute sm:top-1/2 sm:right-4 sm:z-20 sm:inline-flex sm:-translate-y-1/2"
                                >
                                    <ChevronRight className="size-5" aria-hidden="true" />
                                </button>
                            </>
                        )}
                    </div>

                    {slideCount > 1 && (
                        <div className="flex items-center justify-between gap-3 px-1">
                            <div className="flex items-center gap-1 sm:hidden">
                                <button
                                    type="button"
                                    onClick={handlePrevSlide}
                                    aria-label="Banner sebelumnya"
                                    className="inline-flex size-11 cursor-pointer items-center justify-center rounded-full border border-border bg-card text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <ChevronLeft className="size-4" aria-hidden="true" />
                                </button>
                                <button
                                    type="button"
                                    onClick={handleNextSlide}
                                    aria-label="Banner berikutnya"
                                    className="inline-flex size-11 cursor-pointer items-center justify-center rounded-full border border-border bg-card text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <ChevronRight className="size-4" aria-hidden="true" />
                                </button>
                            </div>

                            <div className="flex items-center gap-1 sm:mx-auto" role="group" aria-label="Pilih banner">
                                {featured_banners.map((banner, idx) => {
                                    const isCurrent = idx === safeSlideIndex;
                                    return (
                                        <button
                                            key={banner.id}
                                            type="button"
                                            aria-label={`Banner ${idx + 1}: ${banner.title}`}
                                            aria-current={isCurrent ? 'true' : undefined}
                                            onClick={() => setActiveSlide(idx)}
                                            className="inline-flex h-11 min-w-8 cursor-pointer items-center justify-center px-1 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                        >
                                            <span
                                                className={cn(
                                                    'block h-2 rounded-full transition-all',
                                                    isCurrent
                                                        ? 'w-7 bg-unesa-navy'
                                                        : 'w-2 bg-border hover:bg-muted-foreground/50',
                                                )}
                                            />
                                        </button>
                                    );
                                })}
                            </div>

                            <div className="flex items-center gap-2">
                                <span className="font-mono text-xs text-muted-foreground tabular-nums">
                                    {safeSlideIndex + 1} / {slideCount}
                                </span>
                                <button
                                    type="button"
                                    onClick={() => setIsPaused((prev) => !prev)}
                                    aria-label={isPaused ? 'Lanjutkan rotasi banner' : 'Jeda rotasi banner'}
                                    className="inline-flex size-11 cursor-pointer items-center justify-center rounded-lg border border-border bg-card text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    {isPaused ? (
                                        <Play className="size-4" aria-hidden="true" />
                                    ) : (
                                        <Pause className="size-4" aria-hidden="true" />
                                    )}
                                </button>
                            </div>
                        </div>
                    )}

                    <form
                        onSubmit={handleSearchSubmit}
                        className="mx-auto flex w-full max-w-3xl flex-col gap-2 rounded-xl border border-border bg-card p-1.5 shadow-sm sm:flex-row sm:items-center"
                    >
                        <label htmlFor="home-search" className="sr-only">
                            Cari judul event, penyelenggara, atau lokasi
                        </label>
                        <div className="relative flex-1">
                            <Search
                                className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-muted-foreground"
                                aria-hidden="true"
                            />
                            <Input
                                id="home-search"
                                value={searchQuery}
                                onChange={(e) => setSearchQuery(e.target.value)}
                                placeholder="Cari seminar, konser, lomba, atau nama penyelenggara..."
                                className="h-11 border-0 bg-transparent pl-10 shadow-none focus-visible:ring-0"
                            />
                        </div>
                        <Button type="submit" size="lg" className="h-11 w-full px-6 sm:w-auto">
                            Cari Event
                        </Button>
                    </form>
                </section>

                <section aria-labelledby="heading-kategori" className="flex flex-col gap-5">
                    <div className="flex items-center justify-between gap-2">
                        <h2
                            id="heading-kategori"
                            className="text-lg font-extrabold tracking-tight text-foreground sm:text-xl"
                        >
                            Kategori Event
                        </h2>
                        <Link
                            href="/events"
                            className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <span>Katalog Lengkap</span>
                            <ArrowRight className="size-4" aria-hidden="true" />
                        </Link>
                    </div>

                    <div className="grid grid-cols-3 gap-x-3 gap-y-5 sm:grid-cols-6 sm:gap-x-4">
                        {categories.map((cat) => {
                            const Icon = CATEGORY_ICON_MAP[cat.value] ?? Presentation;
                            return (
                                <Link
                                    key={cat.value}
                                    href={`/events?category=${cat.value}`}
                                    className="group flex min-h-24 flex-col items-center gap-2.5 rounded-xl px-2 py-2 text-center transition-colors hover:bg-secondary/50 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <span className="flex size-14 items-center justify-center rounded-2xl bg-secondary text-unesa-navy transition-colors group-hover:bg-unesa-navy group-hover:text-white sm:size-16">
                                        <Icon className="size-6" aria-hidden={true} />
                                    </span>
                                    <div>
                                        <p className="text-xs leading-snug font-semibold text-foreground sm:text-[13px]">
                                            {cat.label}
                                        </p>
                                        <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
                                            {cat.event_count} event
                                        </p>
                                    </div>
                                </Link>
                            );
                        })}
                    </div>
                </section>

                <section aria-labelledby="heading-rekomendasi" className="flex flex-col gap-5">
                    <div className="flex flex-wrap items-end justify-between gap-2">
                        <div>
                            <h2
                                id="heading-rekomendasi"
                                className="text-lg font-extrabold tracking-tight text-foreground sm:text-xl"
                            >
                                Rekomendasi Event
                            </h2>
                            <p className="mt-0.5 text-sm text-muted-foreground">
                                Event kampus terdekat yang siap dipesan sekarang.
                            </p>
                        </div>
                        <Link
                            href="/events"
                            className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <span>Lihat Semua</span>
                            <ArrowRight className="size-4" aria-hidden="true" />
                        </Link>
                    </div>

                    {recommended_events.length > 0 ? (
                        <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
                            {recommended_events.map((ev, index) => (
                                <EventCard key={ev.id} event={ev} priority={index < 3} headingLevel="h3" />
                            ))}
                        </div>
                    ) : (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border bg-card px-6 py-10 text-center">
                            <Ticket className="size-8 text-muted-foreground" aria-hidden="true" />
                            <div className="space-y-1">
                                <h3 className="text-base font-bold text-foreground">Belum Ada Event Tayang</h3>
                                <p className="text-sm text-muted-foreground">
                                    Saat ini belum ada acara mahasiswa yang dibuka. Lihat katalog atau ajukan event baru
                                    untuk organisasi kamu.
                                </p>
                            </div>
                            <DomainLink
                                href={isPortalOrganizer ? '/organizer/events/create' : '/organizer/apply'}
                                hostContext="public"
                                className={cn(buttonVariants({ variant: 'outline', size: 'lg' }), 'min-h-11')}
                            >
                                {isPortalOrganizer ? 'Buat Event Baru' : 'Ajukan Akun Penyelenggara'}
                            </DomainLink>
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
