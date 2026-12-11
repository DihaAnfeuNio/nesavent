import { Link, router } from '@inertiajs/react';
import {
    ArrowRight,
    ChevronLeft,
    ChevronRight,
    Gamepad2,
    Music,
    Palette,
    Presentation,
    Search,
    Ticket,
    Trophy,
    Users,
} from '@/components/icons';
import { type ComponentType, type FormEvent, useEffect, useRef, useState } from 'react';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_SHORT_LABELS, getEventDateParts, posterUrl } from '@/lib/format';
import { cn } from '@/lib/utils';
import type { EventCategory, PublicEventCard } from '@/types/nesavent';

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

const CATEGORY_SHORT_LABELS: Record<EventCategory, string> = {
    seminar_workshop: 'Seminar',
    konser_hiburan: 'Konser',
    kompetisi_lomba: 'Kompetisi',
    olahraga_esport: 'Olahraga',
    seni_budaya: 'Seni',
    organisasi_pelatihan: 'Pelatihan',
};

const BANNER_SURFACES = ['bg-unesa-navy', 'bg-[#122D63]', 'bg-[#0B224E]', 'bg-[#15336B]'] as const;

export default function Home({
    featured_banners,
    recommended_events,
    categories,
    bookmarked_event_ids = [],
}: {
    featured_banners: PublicEventCard[];
    recommended_events: PublicEventCard[];
    categories: HomeCategoryItem[];
    bookmarked_event_ids?: number[];
}) {
    const bookmarkedSet = new Set(bookmarked_event_ids);
    const [activeSlide, setActiveSlide] = useState(0);
    const [isHoverOrFocus, setIsHoverOrFocus] = useState(false);
    const [prefersReducedMotion, setPrefersReducedMotion] = useState(false);
    const [searchQuery, setSearchQuery] = useState('');
    const touchStartX = useRef<number | null>(null);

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
        if (slideCount <= 1 || isHoverOrFocus || prefersReducedMotion) return;
        const timer = window.setInterval(() => {
            setActiveSlide((prev) => (prev + 1) % slideCount);
        }, 6500);
        return () => window.clearInterval(timer);
    }, [slideCount, isHoverOrFocus, prefersReducedMotion]);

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
            <h1 className="sr-only">Beranda Nesavent</h1>

            <div className="flex flex-col gap-10 pb-4">
                <section aria-label="Banner sorotan dan pencarian cepat" className="flex flex-col gap-3">
                    <div
                        onMouseEnter={() => setIsHoverOrFocus(true)}
                        onMouseLeave={() => setIsHoverOrFocus(false)}
                        onFocus={() => setIsHoverOrFocus(true)}
                        onBlur={(e) => {
                            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                                setIsHoverOrFocus(false);
                            }
                        }}
                        onTouchStart={(e) => {
                            touchStartX.current = e.touches[0]?.clientX ?? null;
                        }}
                        onTouchEnd={(e) => {
                            if (touchStartX.current === null || slideCount <= 1) return;
                            const endX = e.changedTouches[0]?.clientX ?? touchStartX.current;
                            const delta = endX - touchStartX.current;
                            touchStartX.current = null;
                            if (Math.abs(delta) >= 40) {
                                if (delta < 0) handleNextSlide();
                                else handlePrevSlide();
                            }
                        }}
                        className="group/banner relative overflow-hidden rounded-2xl border border-border/70 bg-unesa-navy shadow-sm"
                    >
                        {activeBanner ? (
                            <Link
                                href={`/events/${activeBanner.slug}`}
                                aria-label={activeBanner.title}
                                className="group block aspect-[16/8] w-full focus-visible:outline-2 focus-visible:outline-offset-[-4px] focus-visible:outline-unesa-gold sm:aspect-[21/8]"
                            >
                                {activeBannerImg ? (
                                    <img
                                        src={activeBannerImg}
                                        alt={`Banner ${activeBanner.title}`}
                                        width={1280}
                                        height={480}
                                        loading="eager"
                                        fetchPriority="high"
                                        className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.015]"
                                    />
                                ) : (
                                    <div
                                        className={cn(
                                            'relative flex size-full items-center justify-between gap-6 overflow-hidden p-6 text-white sm:px-18 sm:py-8',
                                            fallbackSurface,
                                        )}
                                    >
                                        <div
                                            className="absolute -right-12 -bottom-12 size-64 rounded-full border border-white/10"
                                            aria-hidden="true"
                                        />
                                        <div className="relative z-10 flex max-w-2xl flex-col gap-3">
                                            <div className="h-1 w-14 rounded-xs bg-unesa-gold" aria-hidden="true" />
                                            <p className="line-clamp-2 text-2xl leading-tight font-extrabold tracking-tight text-white sm:text-4xl">
                                                {activeBanner.title}
                                            </p>
                                            <p className="text-xs font-bold tracking-wider text-amber-300 uppercase">
                                                {CAMPUS_SHORT_LABELS[activeBanner.campus_location]}
                                            </p>
                                        </div>

                                        {activeBannerDate && (
                                            <div className="relative z-10 hidden shrink-0 items-center gap-3.5 rounded-xl border border-white/15 bg-white/10 px-5 py-4 sm:flex">
                                                <span className="text-4xl leading-none font-black text-white tabular-nums">
                                                    {activeBannerDate.day}
                                                </span>
                                                <div className="h-9 w-1 bg-unesa-gold" aria-hidden="true" />
                                                <span className="text-xs font-bold tracking-widest text-amber-300 uppercase">
                                                    {activeBannerDate.month}
                                                </span>
                                            </div>
                                        )}
                                    </div>
                                )}
                            </Link>
                        ) : (
                            <div className="flex aspect-[16/8] w-full flex-col items-start justify-center gap-4 p-6 text-white sm:aspect-[21/8] sm:p-10">
                                <div className="h-1 w-14 rounded-xs bg-unesa-gold" aria-hidden="true" />
                                <p className="text-2xl font-extrabold tracking-tight sm:text-4xl">
                                    Agenda Kampus UNESA
                                </p>
                                <Link
                                    href="/events"
                                    className={cn(buttonVariants({ variant: 'gold', size: 'lg' }), 'min-h-11 px-5')}
                                >
                                    Buka Katalog
                                    <ArrowRight className="size-4" aria-hidden="true" />
                                </Link>
                            </div>
                        )}

                        {slideCount > 1 && (
                            <>
                                <button
                                    type="button"
                                    onClick={handlePrevSlide}
                                    aria-label="Banner sebelumnya"
                                    className="pointer-events-none hidden size-11 cursor-pointer items-center justify-center rounded-full border border-border/70 bg-card/95 text-foreground opacity-0 shadow-md transition-opacity duration-200 group-focus-within/banner:pointer-events-auto group-focus-within/banner:opacity-100 group-hover/banner:pointer-events-auto group-hover/banner:opacity-100 hover:bg-card focus-visible:pointer-events-auto focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold sm:absolute sm:top-1/2 sm:left-4 sm:z-20 sm:inline-flex sm:-translate-y-1/2"
                                >
                                    <ChevronLeft className="size-5" aria-hidden="true" />
                                </button>
                                <button
                                    type="button"
                                    onClick={handleNextSlide}
                                    aria-label="Banner berikutnya"
                                    className="pointer-events-none hidden size-11 cursor-pointer items-center justify-center rounded-full border border-border/70 bg-card/95 text-foreground opacity-0 shadow-md transition-opacity duration-200 group-focus-within/banner:pointer-events-auto group-focus-within/banner:opacity-100 group-hover/banner:pointer-events-auto group-hover/banner:opacity-100 hover:bg-card focus-visible:pointer-events-auto focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold sm:absolute sm:top-1/2 sm:right-4 sm:z-20 sm:inline-flex sm:-translate-y-1/2"
                                >
                                    <ChevronRight className="size-5" aria-hidden="true" />
                                </button>
                            </>
                        )}
                    </div>

                    {slideCount > 1 && (
                        <div className="flex items-center justify-center gap-1" role="group" aria-label="Pilih banner">
                            {featured_banners.map((banner, idx) => {
                                const isCurrent = idx === safeSlideIndex;
                                return (
                                    <button
                                        key={banner.id}
                                        type="button"
                                        aria-label={`Banner ${idx + 1}: ${banner.title}`}
                                        aria-current={isCurrent ? 'true' : undefined}
                                        onClick={() => setActiveSlide(idx)}
                                        className="inline-flex h-11 min-w-7 cursor-pointer items-center justify-center px-1 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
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
                    )}

                    <form
                        onSubmit={handleSearchSubmit}
                        className="mx-auto flex w-full max-w-2xl items-center gap-2 rounded-xl border border-border bg-card p-1.5 shadow-sm"
                    >
                        <label htmlFor="home-search" className="sr-only">
                            Cari event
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
                                placeholder="Cari event..."
                                className="h-11 border-0 bg-transparent pl-10 shadow-none focus-visible:ring-0"
                            />
                        </div>
                        <Button type="submit" size="lg" className="h-11 shrink-0 px-6">
                            Cari
                        </Button>
                    </form>
                </section>

                <section aria-labelledby="heading-kategori" className="flex flex-col gap-4">
                    <h2
                        id="heading-kategori"
                        className="text-lg font-extrabold tracking-tight text-foreground sm:text-xl"
                    >
                        Kategori
                    </h2>

                    <div className="grid grid-cols-3 gap-x-3 gap-y-5 sm:grid-cols-6 sm:gap-x-4">
                        {categories.map((cat) => {
                            const Icon = CATEGORY_ICON_MAP[cat.value] ?? Presentation;
                            const label = CATEGORY_SHORT_LABELS[cat.value] ?? cat.label;
                            return (
                                <Link
                                    key={cat.value}
                                    href={`/events?category=${cat.value}`}
                                    className="group flex min-h-24 flex-col items-center gap-2 rounded-xl px-2 py-2 text-center transition-colors hover:bg-secondary/50 active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <span className="flex size-14 items-center justify-center rounded-2xl border border-border/70 bg-secondary text-unesa-navy transition-colors group-hover:border-unesa-navy group-hover:bg-unesa-navy group-hover:text-white sm:size-16">
                                        <Icon className="size-6" aria-hidden={true} />
                                    </span>
                                    <span className="text-xs leading-snug font-semibold text-foreground sm:text-[13px]">
                                        {label}
                                    </span>
                                    {cat.event_count > 0 && (
                                        <span className="text-[11px] font-medium text-muted-foreground tabular-nums">
                                            {cat.event_count} event
                                        </span>
                                    )}
                                </Link>
                            );
                        })}
                    </div>
                </section>

                <section aria-labelledby="heading-rekomendasi" className="flex flex-col gap-5">
                    <div className="flex items-center justify-between gap-2">
                        <h2
                            id="heading-rekomendasi"
                            className="text-lg font-extrabold tracking-tight text-foreground sm:text-xl"
                        >
                            Rekomendasi
                        </h2>
                        <Link
                            href="/events"
                            className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <span>Lihat semua</span>
                            <ArrowRight className="size-4" aria-hidden="true" />
                        </Link>
                    </div>

                    {recommended_events.length > 0 ? (
                        <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
                            {recommended_events.map((ev, index) => (
                                <EventCard
                                    key={ev.id}
                                    event={ev}
                                    priority={index < 3}
                                    headingLevel="h3"
                                    showBookmark
                                    isBookmarked={bookmarkedSet.has(ev.id)}
                                    bookmarkRedirect="/"
                                />
                            ))}
                        </div>
                    ) : (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border bg-card px-6 py-10 text-center">
                            <Ticket className="size-8 text-muted-foreground" aria-hidden="true" />
                            <p className="text-sm font-semibold text-foreground">Belum ada event tayang</p>
                            <Link
                                href="/events"
                                className={cn(buttonVariants({ variant: 'outline', size: 'lg' }), 'min-h-11')}
                            >
                                Katalog Event
                            </Link>
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
