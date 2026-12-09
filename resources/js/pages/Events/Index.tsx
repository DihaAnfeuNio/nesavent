import { router } from '@inertiajs/react';
import { CalendarSearch, RotateCcw, Search, SlidersHorizontal, X } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { EventCard, FeaturedEventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_SHORT_LABELS } from '@/lib/format';
import type { CampusLocation, PublicEventCard, SelectOption, UnesaReferenceOptions } from '@/types/nesavent';

interface FiltersProp {
    q?: string | null;
    campus?: string | null;
    faculty?: string | null;
    category?: string | null;
    audience?: string | null;
    price_type?: string | null;
}

type FilterKey = 'q' | 'campus' | 'faculty' | 'category' | 'audience' | 'price_type';

function findOptionLabel(list: SelectOption[], value: string): string {
    return list.find((item) => item.value === value)?.label ?? value;
}

export default function Index({
    events,
    filters,
    options,
}: {
    events: PublicEventCard[];
    filters: FiltersProp;
    options: UnesaReferenceOptions;
}) {
    const [q, setQ] = useState(filters.q ?? '');
    const [campus, setCampus] = useState(filters.campus ?? '');
    const [faculty, setFaculty] = useState(filters.faculty ?? '');
    const [category, setCategory] = useState(filters.category ?? '');
    const [audience, setAudience] = useState(filters.audience ?? '');
    const [priceType, setPriceType] = useState(filters.price_type ?? '');
    const [isFiltering, setIsFiltering] = useState(false);
    const [showMoreFilters, setShowMoreFilters] = useState(
        Boolean(filters.faculty || filters.category || filters.audience || filters.price_type),
    );

    const applyFilters = (next: Partial<Record<FilterKey, string>>) => {
        const merged: Record<FilterKey, string> = {
            q,
            campus,
            faculty,
            category,
            audience,
            price_type: priceType,
            ...next,
        };
        const clean: Record<string, string> = {};
        for (const [k, v] of Object.entries(merged)) {
            if (v && v.trim() !== '') {
                clean[k] = v.trim();
            }
        }
        router.get('/events', clean, {
            preserveState: true,
            preserveScroll: true,
            onStart: () => setIsFiltering(true),
            onFinish: () => setIsFiltering(false),
        });
    };

    const handleSearch = (e: FormEvent) => {
        e.preventDefault();
        applyFilters({ q });
    };

    const handleClearSearch = () => {
        setQ('');
        if (filters.q) {
            applyFilters({ q: '' });
        }
    };

    const handleCampusSelect = (nextCampus: string) => {
        setCampus(nextCampus);
        applyFilters({ campus: nextCampus });
    };

    const resetFilters = () => {
        setQ('');
        setCampus('');
        setFaculty('');
        setCategory('');
        setAudience('');
        setPriceType('');
        router.get(
            '/events',
            {},
            {
                preserveState: true,
                onStart: () => setIsFiltering(true),
                onFinish: () => setIsFiltering(false),
            },
        );
    };

    const secondaryFilterCount = [faculty, category, audience, priceType].filter(Boolean).length;
    const hasActiveFilters = Boolean(q || campus || faculty || category || audience || priceType);

    const activeChips: Array<{ key: string; label: string; onClear: () => void }> = [];
    if (q.trim()) {
        activeChips.push({
            key: 'q',
            label: `Cari: "${q.trim()}"`,
            onClear: () => {
                setQ('');
                applyFilters({ q: '' });
            },
        });
    }
    if (category) {
        activeChips.push({
            key: 'category',
            label: findOptionLabel(options.categories, category),
            onClear: () => {
                setCategory('');
                applyFilters({ category: '' });
            },
        });
    }
    if (faculty) {
        activeChips.push({
            key: 'faculty',
            label: findOptionLabel(options.faculties, faculty),
            onClear: () => {
                setFaculty('');
                applyFilters({ faculty: '' });
            },
        });
    }
    if (audience) {
        activeChips.push({
            key: 'audience',
            label: findOptionLabel(options.audiences, audience),
            onClear: () => {
                setAudience('');
                applyFilters({ audience: '' });
            },
        });
    }
    if (priceType) {
        activeChips.push({
            key: 'price_type',
            label: priceType === 'free' ? 'Khusus Tiket Gratis' : 'Tiket Berbayar',
            onClear: () => {
                setPriceType('');
                applyFilters({ price_type: '' });
            },
        });
    }

    const showSpotlight = !hasActiveFilters && events.length >= 2;
    const leadEvent = showSpotlight ? events[0] : null;
    const gridEvents = showSpotlight ? events.slice(1) : events;

    return (
        <AppLayout title="Katalog Event Kampus UNESA">
            <div className="flex flex-col gap-6">
                <section className="flex flex-col gap-4 border-b border-border/80 pb-5 lg:flex-row lg:items-end lg:justify-between">
                    <div className="max-w-xl">
                        <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                            Agenda Kampus UNESA
                        </h1>
                        <p className="mt-1 text-sm text-muted-foreground">
                            Seminar, festival, lomba, dan pelatihan mahasiswa lintas kampus UNESA.
                        </p>
                    </div>

                    <form onSubmit={handleSearch} className="flex w-full items-center gap-2 lg:max-w-md">
                        <div className="relative flex-1">
                            <Search
                                className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                                aria-hidden="true"
                            />
                            <Input
                                value={q}
                                onChange={(e) => setQ(e.target.value)}
                                placeholder="Cari judul, tempat, atau organizer..."
                                aria-label="Cari event UNESA"
                                className="h-11 bg-card pr-10 pl-9"
                            />
                            {q && (
                                <button
                                    type="button"
                                    aria-label="Hapus kata kunci"
                                    onClick={handleClearSearch}
                                    className="absolute top-1/2 right-1 inline-flex size-9 -translate-y-1/2 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary"
                                >
                                    <X className="size-4" aria-hidden="true" />
                                </button>
                            )}
                        </div>
                        <Button type="submit" variant="default" className="h-11 px-5">
                            Cari
                        </Button>
                    </form>
                </section>

                <section aria-label="Filter katalog event" className="flex flex-col gap-3">
                    <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                        <div className="min-w-0 flex-1 overflow-x-auto pb-1">
                            <div
                                role="group"
                                aria-label="Filter berdasarkan kampus UNESA"
                                className="flex snap-x snap-proximity items-center gap-2"
                            >
                                <button
                                    type="button"
                                    aria-pressed={campus === ''}
                                    onClick={() => handleCampusSelect('')}
                                    className={`inline-flex min-h-11 shrink-0 snap-start cursor-pointer items-center rounded-lg px-3.5 text-sm font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-10 ${
                                        campus === ''
                                            ? 'bg-unesa-navy text-white shadow-2xs'
                                            : 'border border-border bg-card text-foreground hover:border-primary/40 hover:bg-secondary/60'
                                    }`}
                                >
                                    Semua Kampus
                                </button>
                                {options.campuses.map((c) => {
                                    const active = campus === c.value;
                                    const label = CAMPUS_SHORT_LABELS[c.value as CampusLocation] ?? c.label;
                                    return (
                                        <button
                                            key={c.value}
                                            type="button"
                                            aria-pressed={active}
                                            onClick={() => handleCampusSelect(c.value)}
                                            className={`inline-flex min-h-11 shrink-0 snap-start cursor-pointer items-center rounded-lg px-3.5 text-sm font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary sm:min-h-10 ${
                                                active
                                                    ? 'bg-unesa-navy text-white shadow-2xs'
                                                    : 'border border-border bg-card text-foreground hover:border-primary/40 hover:bg-secondary/60'
                                            }`}
                                        >
                                            {label}
                                        </button>
                                    );
                                })}
                            </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-2">
                            <Button
                                type="button"
                                variant={secondaryFilterCount > 0 ? 'secondary' : 'outline'}
                                aria-expanded={showMoreFilters}
                                aria-controls="catalog-advanced-filters"
                                onClick={() => setShowMoreFilters((prev) => !prev)}
                                className="h-11 gap-2 px-3.5 sm:h-10"
                            >
                                <SlidersHorizontal className="size-4" aria-hidden="true" />
                                <span>{secondaryFilterCount > 0 ? `Filter (${secondaryFilterCount})` : 'Filter'}</span>
                            </Button>

                            {hasActiveFilters && (
                                <Button
                                    type="button"
                                    variant="ghost"
                                    disabled={isFiltering}
                                    onClick={resetFilters}
                                    className="h-11 px-3 sm:h-10"
                                >
                                    <RotateCcw aria-hidden="true" />
                                    Atur Ulang
                                </Button>
                            )}
                        </div>
                    </div>

                    {showMoreFilters && (
                        <div
                            id="catalog-advanced-filters"
                            className="grid grid-cols-1 gap-3.5 rounded-xl border border-border bg-card p-4 sm:grid-cols-2 lg:grid-cols-4"
                        >
                            <div>
                                <label
                                    htmlFor="filter-category"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Kategori
                                </label>
                                <Select
                                    id="filter-category"
                                    value={category}
                                    onChange={(e) => {
                                        setCategory(e.target.value);
                                        applyFilters({ category: e.target.value });
                                    }}
                                >
                                    <option value="">Semua Kategori</option>
                                    {options.categories.map((cat) => (
                                        <option key={cat.value} value={cat.value}>
                                            {cat.label}
                                        </option>
                                    ))}
                                </Select>
                            </div>

                            <div>
                                <label
                                    htmlFor="filter-faculty"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Fakultas
                                </label>
                                <Select
                                    id="filter-faculty"
                                    value={faculty}
                                    onChange={(e) => {
                                        setFaculty(e.target.value);
                                        applyFilters({ faculty: e.target.value });
                                    }}
                                >
                                    <option value="">Semua Fakultas</option>
                                    {options.faculties.map((f) => (
                                        <option key={f.value} value={f.value}>
                                            {f.label}
                                        </option>
                                    ))}
                                </Select>
                            </div>

                            <div>
                                <label
                                    htmlFor="filter-audience"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Target Peserta
                                </label>
                                <Select
                                    id="filter-audience"
                                    value={audience}
                                    onChange={(e) => {
                                        setAudience(e.target.value);
                                        applyFilters({ audience: e.target.value });
                                    }}
                                >
                                    <option value="">Semua Target Peserta</option>
                                    {options.audiences.map((aud) => (
                                        <option key={aud.value} value={aud.value}>
                                            {aud.label}
                                        </option>
                                    ))}
                                </Select>
                            </div>

                            <div>
                                <label
                                    htmlFor="filter-price"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Harga Tiket
                                </label>
                                <Select
                                    id="filter-price"
                                    value={priceType}
                                    onChange={(e) => {
                                        setPriceType(e.target.value);
                                        applyFilters({ price_type: e.target.value });
                                    }}
                                >
                                    <option value="">Gratis &amp; Berbayar</option>
                                    <option value="free">Khusus Tiket Gratis</option>
                                    <option value="paid">Tiket Berbayar</option>
                                </Select>
                            </div>
                        </div>
                    )}

                    <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                        <span aria-live="polite" className="tabular-nums">
                            {isFiltering ? (
                                'Memuat event yang sesuai...'
                            ) : (
                                <>
                                    Menampilkan{' '}
                                    <strong className="font-semibold text-foreground">{events.length}</strong> event
                                    tersedia
                                </>
                            )}
                        </span>

                        {activeChips.length > 0 && (
                            <div className="flex flex-wrap items-center gap-1.5">
                                {activeChips.map((chip) => (
                                    <button
                                        key={chip.key}
                                        type="button"
                                        onClick={chip.onClear}
                                        className="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-border bg-card px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary"
                                    >
                                        <span>{chip.label}</span>
                                        <X className="size-3.5 text-muted-foreground" aria-hidden="true" />
                                    </button>
                                ))}
                            </div>
                        )}
                    </div>
                </section>

                {events.length === 0 ? (
                    <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                        <CalendarSearch className="size-10 text-muted-foreground" aria-hidden="true" />
                        <div className="max-w-md">
                            <h2 className="text-lg font-bold text-foreground">
                                {hasActiveFilters ? 'Tidak Ada Event yang Cocok' : 'Belum Ada Event yang Tayang'}
                            </h2>
                            <p className="mt-1 text-sm text-muted-foreground">
                                {hasActiveFilters
                                    ? 'Coba ubah kata kunci pencarian, pilih kampus lain, atau atur ulang filter aktif.'
                                    : 'Agenda UKM, BEM, HIMA, fakultas, dan komunitas mahasiswa UNESA yang dipublikasikan akan tampil di halaman ini.'}
                            </p>
                        </div>
                        {hasActiveFilters && (
                            <Button variant="outline" onClick={resetFilters}>
                                Tampilkan Semua Event
                            </Button>
                        )}
                    </div>
                ) : (
                    <div className={`transition-opacity ${isFiltering ? 'opacity-60' : 'opacity-100'}`}>
                        {leadEvent && (
                            <>
                                <FeaturedEventCard event={leadEvent} />
                                <div className="mt-9 mb-4 flex items-center justify-between border-b border-border/70 pb-2.5">
                                    <h2 className="text-xs font-bold tracking-wider text-muted-foreground uppercase">
                                        Agenda Mendatang Lainnya
                                    </h2>
                                    <span className="text-xs text-muted-foreground tabular-nums">
                                        {gridEvents.length} acara
                                    </span>
                                </div>
                            </>
                        )}

                        <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
                            {gridEvents.map((ev, idx) => (
                                <EventCard key={ev.id} event={ev} priority={!leadEvent && idx === 0} />
                            ))}
                        </div>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
