import { Link, router, usePage } from '@inertiajs/react';
import {
    ArrowRight,
    CalendarDays,
    ChevronLeft,
    ChevronRight,
    Gamepad2,
    Globe,
    MapPin,
    Music,
    Pause,
    Play,
    Presentation,
    Search,
    Ticket,
    Trophy,
    Palette,
    Users,
} from 'lucide-react';
import { type ComponentType, type FormEvent, useEffect, useState } from 'react';
import { DomainLink } from '@/components/DomainLink';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import {
    CAMPUS_LABELS,
    CAMPUS_SHORT_LABELS,
    CATEGORY_LABELS,
    formatCompactDateTimeId,
    formatRupiah,
    getEventDateParts,
    posterUrl,
} from '@/lib/format';
import { cn } from '@/lib/utils';
import type { CampusLocation, EventCategory, PublicEventCard, SharedPageProps } from '@/types/nesavent';

interface HomeCategoryItem {
    value: EventCategory;
    label: string;
    event_count: number;
}

interface HomeCampusItem {
    value: CampusLocation;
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

function formatBannerPrice(minPriceIdr: number | null): string {
    if (minPriceIdr === null) return 'Cek pilihan tiket';
    if (minPriceIdr === 0) return 'Gratis';
    return `Mulai ${formatRupiah(minPriceIdr)}`;
}

export default function Home({
    featured_banners,
    recommended_events,
    free_events,
    categories,
    campuses,
    total_published_events,
}: {
    featured_banners: PublicEventCard[];
    recommended_events: PublicEventCard[];
    free_events: PublicEventCard[];
    categories: HomeCategoryItem[];
    campuses: HomeCampusItem[];
    total_published_events: number;
}) {
    const page = usePage<SharedPageProps>();
    const user = page.props.auth?.user ?? null;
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

    return (
        <AppLayout title="Beranda">
            <div className="flex flex-col gap-10">
                <section aria-label="Sorotan banner acara" className="flex flex-col gap-4">
                    {activeBanner ? (
                        <div
                            onMouseEnter={() => setIsHoverOrFocus(true)}
                            onMouseLeave={() => setIsHoverOrFocus(false)}
                            onFocus={() => setIsHoverOrFocus(true)}
                            onBlur={(e) => {
                                if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                                    setIsHoverOrFocus(false);
                                }
                            }}
                            className="overflow-hidden rounded-2xl border border-border bg-unesa-navy text-white shadow-sm"
                        >
                            <div className="grid grid-cols-1 lg:grid-cols-12">
                                <div className="relative aspect-[16/9] w-full overflow-hidden bg-unesa-navy-deep lg:col-span-7 lg:aspect-auto lg:min-h-[340px]">
                                    {activeBannerImg ? (
                                        <img
                                            src={activeBannerImg}
                                            alt={`Banner ${activeBanner.title}`}
                                            width={960}
                                            height={540}
                                            loading="eager"
                                            fetchPriority="high"
                                            className="size-full object-cover"
                                        />
                                    ) : (
                                        <div className="flex size-full flex-col justify-between p-6 sm:p-8">
                                            <div className="flex items-center justify-between gap-2 border-b border-white/15 pb-3 text-xs font-bold tracking-wider uppercase">
                                                <span className="text-amber-300">
                                                    {CATEGORY_LABELS[activeBanner.category]}
                                                </span>
                                                <span className="text-slate-200">
                                                    {CAMPUS_SHORT_LABELS[activeBanner.campus_location]}
                                                </span>
                                            </div>
                                            <div className="my-auto flex items-center gap-5 py-4">
                                                {activeBannerDate && (
                                                    <div className="flex items-center gap-4">
                                                        <span className="text-5xl leading-none font-black text-white tabular-nums sm:text-6xl">
                                                            {activeBannerDate.day}
                                                        </span>
                                                        <div className="h-12 w-1 bg-unesa-gold" aria-hidden="true" />
                                                        <div className="flex flex-col text-sm font-bold tracking-widest uppercase">
                                                            <span>{activeBannerDate.month}</span>
                                                            <span className="text-amber-300">
                                                                {activeBannerDate.weekday}
                                                            </span>
                                                        </div>
                                                    </div>
                                                )}
                                            </div>
                                            <div className="flex items-center justify-between gap-2 border-t border-white/15 pt-3 text-xs text-slate-200">
                                                <span className="truncate font-semibold">
                                                    {activeBanner.organizer.name}
                                                </span>
                                                <span className="shrink-0 font-bold text-amber-300">
                                                    {formatBannerPrice(activeBanner.min_price_idr)}
                                                </span>
                                            </div>
                                        </div>
                                    )}
                                </div>

                                <div className="flex flex-col justify-between gap-5 p-6 sm:p-8 lg:col-span-5">
                                    <div className="flex flex-col gap-3">
                                        <div className="flex flex-wrap items-center gap-2 text-xs font-semibold text-amber-300">
                                            <span>{CATEGORY_LABELS[activeBanner.category]}</span>
                                            <span aria-hidden="true">/</span>
                                            <span className="text-slate-200">
                                                {CAMPUS_SHORT_LABELS[activeBanner.campus_location]}
                                            </span>
                                        </div>

                                        <h1 className="text-2xl leading-tight font-extrabold tracking-tight text-white sm:text-3xl">
                                            {activeBanner.title}
                                        </h1>

                                        <p className="line-clamp-3 text-sm leading-relaxed text-slate-200">
                                            {activeBanner.summary}
                                        </p>
                                    </div>

                                    <div className="flex flex-col gap-4 border-t border-white/15 pt-4">
                                        <div className="flex flex-wrap items-center justify-between gap-3 text-sm">
                                            <div className="flex items-center gap-2 text-slate-200">
                                                <CalendarDays
                                                    className="size-4 shrink-0 text-amber-300"
                                                    aria-hidden="true"
                                                />
                                                <span>{formatCompactDateTimeId(activeBanner.start_at)}</span>
                                            </div>
                                            <span className="font-extrabold text-amber-300">
                                                {formatBannerPrice(activeBanner.min_price_idr)}
                                            </span>
                                        </div>

                                        <div className="flex flex-wrap items-center justify-between gap-3">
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

                                            {slideCount > 1 && (
                                                <div className="flex items-center gap-1.5">
                                                    <button
                                                        type="button"
                                                        onClick={handlePrevSlide}
                                                        aria-label="Banner sebelumnya"
                                                        className="inline-flex size-11 cursor-pointer items-center justify-center rounded-lg border border-white/20 bg-white/10 text-white transition-colors hover:bg-white/20 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                                    >
                                                        <ChevronLeft className="size-4" aria-hidden="true" />
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={() => setIsPaused((prev) => !prev)}
                                                        aria-label={
                                                            isPaused ? 'Lanjutkan rotasi banner' : 'Jeda rotasi banner'
                                                        }
                                                        className="inline-flex size-11 cursor-pointer items-center justify-center rounded-lg border border-white/20 bg-white/10 text-white transition-colors hover:bg-white/20 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                                    >
                                                        {isPaused ? (
                                                            <Play className="size-4" aria-hidden="true" />
                                                        ) : (
                                                            <Pause className="size-4" aria-hidden="true" />
                                                        )}
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={handleNextSlide}
                                                        aria-label="Banner berikutnya"
                                                        className="inline-flex size-11 cursor-pointer items-center justify-center rounded-lg border border-white/20 bg-white/10 text-white transition-colors hover:bg-white/20 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                                    >
                                                        <ChevronRight className="size-4" aria-hidden="true" />
                                                    </button>
                                                </div>
                                            )}
                                        </div>

                                        {slideCount > 1 && (
                                            <div className="flex items-center justify-between gap-3">
                                                <div
                                                    className="flex items-center gap-1"
                                                    role="group"
                                                    aria-label="Pilih banner"
                                                >
                                                    {featured_banners.map((banner, idx) => {
                                                        const isCurrent = idx === safeSlideIndex;
                                                        return (
                                                            <button
                                                                key={banner.id}
                                                                type="button"
                                                                aria-label={`Banner ${idx + 1}: ${banner.title}`}
                                                                aria-current={isCurrent ? 'true' : undefined}
                                                                onClick={() => setActiveSlide(idx)}
                                                                className="inline-flex h-11 min-w-8 cursor-pointer items-center justify-center px-1 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                                            >
                                                                <span
                                                                    className={cn(
                                                                        'block h-1.5 rounded-full transition-all',
                                                                        isCurrent
                                                                            ? 'w-7 bg-unesa-gold'
                                                                            : 'w-2.5 bg-white/35 hover:bg-white/60',
                                                                    )}
                                                                />
                                                            </button>
                                                        );
                                                    })}
                                                </div>
                                                <span className="font-mono text-xs text-slate-300 tabular-nums">
                                                    {safeSlideIndex + 1} / {slideCount}
                                                </span>
                                            </div>
                                        )}
                                    </div>
                                </div>
                            </div>
                        </div>
                    ) : (
                        <div className="rounded-2xl border border-border bg-unesa-navy p-6 text-white sm:p-10">
                            <div className="max-w-2xl space-y-3">
                                <h1 className="text-2xl font-extrabold tracking-tight sm:text-3xl">
                                    Agenda dan E-Tiket Event Kampus UNESA
                                </h1>
                                <p className="text-sm leading-relaxed text-slate-200 sm:text-base">
                                    Temukan seminar, konser mahasiswa, kompetisi, hingga pelatihan dari UKM, BEM, dan
                                    HIMA lintas kampus UNESA di satu portal.
                                </p>
                                <div className="pt-2">
                                    <Link
                                        href="/events"
                                        className={cn(buttonVariants({ variant: 'gold', size: 'lg' }), 'min-h-11')}
                                    >
                                        Buka Katalog Event
                                        <ArrowRight className="size-4" aria-hidden="true" />
                                    </Link>
                                </div>
                            </div>
                        </div>
                    )}

                    <form
                        onSubmit={handleSearchSubmit}
                        className="flex flex-col gap-2.5 rounded-xl border border-border bg-card p-3 shadow-2xs sm:flex-row sm:items-center"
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
                                placeholder="Cari judul seminar, konser, lomba, atau nama UKM/BEM..."
                                className="h-11 border-border/70 pl-10"
                            />
                        </div>
                        <div className="flex items-center gap-2">
                            <Button type="submit" size="lg" className="h-11 flex-1 px-5 sm:flex-initial">
                                Cari Event
                            </Button>
                            <Link
                                href="/events"
                                className={cn(buttonVariants({ variant: 'outline', size: 'lg' }), 'h-11 shrink-0 px-4')}
                            >
                                Katalog Lengkap
                            </Link>
                        </div>
                    </form>
                </section>

                <section aria-labelledby="heading-kategori" className="flex flex-col gap-4">
                    <div className="flex flex-wrap items-end justify-between gap-2">
                        <div>
                            <h2 id="heading-kategori" className="text-xl font-extrabold tracking-tight text-foreground">
                                Jelajahi Kategori
                            </h2>
                            <p className="mt-0.5 text-sm text-muted-foreground">
                                Pilih topik kegiatan mahasiswa yang ingin kamu ikuti.
                            </p>
                        </div>
                        <Link
                            href="/events"
                            className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <span>Lihat Semua ({total_published_events})</span>
                            <ArrowRight className="size-4" aria-hidden="true" />
                        </Link>
                    </div>

                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                        {categories.map((cat) => {
                            const Icon = CATEGORY_ICON_MAP[cat.value] ?? Presentation;
                            return (
                                <Link
                                    key={cat.value}
                                    href={`/events?category=${cat.value}`}
                                    className="group flex min-h-28 flex-col justify-between gap-3 rounded-xl border border-border bg-card p-4 transition-colors hover:border-primary/50 hover:bg-secondary/50 active:scale-[0.99] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <span className="inline-flex size-11 items-center justify-center rounded-lg bg-secondary text-unesa-navy transition-colors group-hover:bg-unesa-navy group-hover:text-white">
                                        <Icon className="size-5" aria-hidden={true} />
                                    </span>
                                    <div>
                                        <p className="text-sm leading-snug font-bold text-foreground">{cat.label}</p>
                                        <p className="mt-1 text-xs font-medium text-muted-foreground tabular-nums">
                                            {cat.event_count} event aktif
                                        </p>
                                    </div>
                                </Link>
                            );
                        })}
                    </div>
                </section>

                <section aria-labelledby="heading-rekomendasi" className="flex flex-col gap-4">
                    <div className="flex flex-wrap items-end justify-between gap-2">
                        <div>
                            <h2
                                id="heading-rekomendasi"
                                className="text-xl font-extrabold tracking-tight text-foreground"
                            >
                                Rekomendasi Event
                            </h2>
                            <p className="mt-0.5 text-sm text-muted-foreground">
                                Agenda terdekat dengan kuota tiket yang siap dipesan sekarang.
                            </p>
                        </div>
                        <Link
                            href="/events"
                            className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <span>Lihat Semua Event</span>
                            <ArrowRight className="size-4" aria-hidden="true" />
                        </Link>
                    </div>

                    {recommended_events.length > 0 ? (
                        <div className="grid grid-cols-1 gap-6 sm:grid-cols-2 lg:grid-cols-3">
                            {recommended_events.map((ev, index) => (
                                <EventCard key={ev.id} event={ev} priority={index < 3} />
                            ))}
                        </div>
                    ) : (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border bg-card px-6 py-10 text-center">
                            <Ticket className="size-8 text-muted-foreground" aria-hidden="true" />
                            <div className="space-y-1">
                                <h3 className="text-base font-bold text-foreground">Belum Ada Event Tayang</h3>
                                <p className="text-sm text-muted-foreground">
                                    Saat ini belum ada acara mahasiswa yang sedang dibuka. Cek katalog atau ajukan event
                                    baru dari UKM/HIMA kamu.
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

                <section aria-labelledby="heading-kampus" className="flex flex-col gap-3">
                    <div>
                        <h2 id="heading-kampus" className="text-lg font-extrabold tracking-tight text-foreground">
                            Cari Berdasarkan Kampus UNESA
                        </h2>
                        <p className="mt-0.5 text-sm text-muted-foreground">
                            Pilih lokasi kampus dari Surabaya hingga Kampus 5 Magetan atau acara daring.
                        </p>
                    </div>

                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                        {campuses.map((campus) => {
                            const CampusIcon = campus.value === 'online' ? Globe : MapPin;
                            return (
                                <Link
                                    key={campus.value}
                                    href={`/events?campus=${campus.value}`}
                                    className="flex min-h-14 items-center gap-3 rounded-xl border border-border bg-card px-3.5 py-3 transition-colors hover:border-primary/50 hover:bg-secondary/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    <CampusIcon className="size-4 shrink-0 text-primary" aria-hidden="true" />
                                    <div className="min-w-0">
                                        <p className="truncate text-sm font-bold text-foreground">
                                            {CAMPUS_LABELS[campus.value] ?? campus.label}
                                        </p>
                                        <p className="text-xs text-muted-foreground tabular-nums">
                                            {campus.event_count} event
                                        </p>
                                    </div>
                                </Link>
                            );
                        })}
                    </div>
                </section>

                {free_events.length > 0 && (
                    <section aria-labelledby="heading-gratis" className="flex flex-col gap-4">
                        <div className="flex flex-wrap items-end justify-between gap-2">
                            <div>
                                <h2
                                    id="heading-gratis"
                                    className="text-xl font-extrabold tracking-tight text-foreground"
                                >
                                    Tiket Gratis Pilihan
                                </h2>
                                <p className="mt-0.5 text-sm text-muted-foreground">
                                    Klaim e-tiket gratis langsung tanpa proses pembayaran QRIS.
                                </p>
                            </div>
                            <Link
                                href="/events?price_type=free"
                                className="inline-flex min-h-11 items-center gap-1.5 text-sm font-semibold text-primary hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                            >
                                <span>Semua Tiket Gratis</span>
                                <ArrowRight className="size-4" aria-hidden="true" />
                            </Link>
                        </div>

                        <div className="grid grid-cols-1 gap-6 sm:grid-cols-2 lg:grid-cols-3">
                            {free_events.map((ev) => (
                                <EventCard key={ev.id} event={ev} />
                            ))}
                        </div>
                    </section>
                )}

                <section
                    aria-labelledby="heading-organizer"
                    className="flex flex-col justify-between gap-5 rounded-2xl border border-border bg-unesa-navy p-6 text-white sm:flex-row sm:items-center sm:p-8"
                >
                    <div className="max-w-2xl space-y-1.5">
                        <h2 id="heading-organizer" className="text-xl font-extrabold tracking-tight text-white">
                            Kelola Tiket dan Check-In Acara Organisasi Mahasiswa
                        </h2>
                        <p className="text-sm leading-relaxed text-slate-200">
                            Publikasikan acara UKM, BEM, HIMA, atau fakultas dengan kuota multi-tier, kode promo,
                            pemindaian QR gerbang, serta e-sertifikat peserta.
                        </p>
                    </div>
                    <div className="shrink-0">
                        <DomainLink
                            href={isPortalOrganizer ? '/organizer' : user ? '/organizer/apply' : '/login'}
                            hostContext="public"
                            className={cn(buttonVariants({ variant: 'gold', size: 'lg' }), 'min-h-11 px-5')}
                        >
                            {isPortalOrganizer
                                ? 'Buka Portal Organizer'
                                : user
                                  ? 'Ajukan Penyelenggara'
                                  : 'Masuk untuk Mengajukan'}
                        </DomainLink>
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
