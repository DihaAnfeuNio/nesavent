import { router } from '@inertiajs/react';
import { CalendarSearch, RotateCcw, Search, SlidersHorizontal, X } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_SHORT_LABELS, FACULTY_LABELS, groupFacultyOptions } from '@/lib/format';
import type { CampusLocation, Faculty, PublicEventCard, SelectOption, UnesaReferenceOptions } from '@/types/nesavent';

interface FiltersProp {
    q?: string | null;
    campus?: string | null;
    faculty?: string | null;
    category?: string | null;
    audience?: string | null;
    price_type?: string | null;
}

type FilterKey = 'q' | 'campus' | 'faculty' | 'category' | 'audience' | 'price_type';

const PRICE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
    { value: '', label: 'Semua' },
    { value: 'free', label: 'Gratis' },
    { value: 'paid', label: 'Berbayar' },
];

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
    const [showMobileFilters, setShowMobileFilters] = useState(false);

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

    const handlePriceSelect = (nextPrice: string) => {
        setPriceType(nextPrice);
        applyFilters({ price_type: nextPrice });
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

    const sidebarFilterCount = [campus, faculty, category, audience, priceType].filter(Boolean).length;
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
    if (campus) {
        activeChips.push({
            key: 'campus',
            label: CAMPUS_SHORT_LABELS[campus as CampusLocation] ?? findOptionLabel(options.campuses, campus),
            onClear: () => {
                setCampus('');
                applyFilters({ campus: '' });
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
            label: FACULTY_LABELS[faculty as Faculty] ?? findOptionLabel(options.faculties, faculty),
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
            label: priceType === 'free' ? 'Gratis' : 'Berbayar',
            onClear: () => {
                setPriceType('');
                applyFilters({ price_type: '' });
            },
        });
    }

    return (
        <AppLayout title="Katalog Event Kampus UNESA">
            <div className="flex flex-col gap-6">
                <section className="flex flex-col gap-4 border-b border-border/80 pb-5 lg:flex-row lg:items-end lg:justify-between">
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Katalog Event
                    </h1>

                    <div className="flex w-full items-center gap-2 lg:max-w-md">
                        <form onSubmit={handleSearch} className="flex min-w-0 flex-1 items-center gap-2">
                            <div className="relative min-w-0 flex-1">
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
                            <Button type="submit" variant="default" className="h-11 shrink-0 px-5">
                                Cari
                            </Button>
                        </form>

                        <Button
                            type="button"
                            variant={sidebarFilterCount > 0 ? 'secondary' : 'outline'}
                            aria-expanded={showMobileFilters}
                            aria-controls="catalog-sidebar-filters"
                            onClick={() => setShowMobileFilters((prev) => !prev)}
                            className="h-11 shrink-0 gap-2 px-3.5 lg:hidden"
                        >
                            <SlidersHorizontal className="size-4" aria-hidden="true" />
                            <span>{sidebarFilterCount > 0 ? `Filter (${sidebarFilterCount})` : 'Filter'}</span>
                        </Button>
                    </div>
                </section>

                <div className="grid grid-cols-1 gap-8 lg:grid-cols-[260px_minmax(0,1fr)] lg:items-start">
                    <aside
                        id="catalog-sidebar-filters"
                        aria-label="Filter katalog event"
                        className={`${showMobileFilters ? 'block' : 'hidden'} lg:sticky lg:top-20 lg:block`}
                    >
                        <div className="flex flex-col gap-5 rounded-xl border border-border bg-card p-5">
                            <div className="flex items-center justify-between border-b border-border/70 pb-3">
                                <h2 className="text-sm font-bold text-foreground">Filter</h2>
                                {hasActiveFilters && (
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="sm"
                                        disabled={isFiltering}
                                        onClick={resetFilters}
                                        className="min-h-9 px-2.5 text-xs"
                                    >
                                        <RotateCcw className="size-3.5" aria-hidden="true" />
                                        Reset
                                    </Button>
                                )}
                            </div>

                            <div className="flex flex-col gap-2">
                                <span className="text-xs font-semibold text-muted-foreground">Kampus</span>
                                <div
                                    role="group"
                                    aria-label="Filter berdasarkan kampus UNESA"
                                    className="flex flex-col gap-1"
                                >
                                    <button
                                        type="button"
                                        aria-pressed={campus === ''}
                                        onClick={() => handleCampusSelect('')}
                                        className={`flex min-h-11 w-full cursor-pointer items-center rounded-lg px-3 text-left text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary lg:min-h-9 ${
                                            campus === ''
                                                ? 'bg-unesa-navy font-semibold text-white'
                                                : 'text-foreground hover:bg-secondary/70'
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
                                                className={`flex min-h-11 w-full cursor-pointer items-center rounded-lg px-3 text-left text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary lg:min-h-9 ${
                                                    active
                                                        ? 'bg-unesa-navy font-semibold text-white'
                                                        : 'text-foreground hover:bg-secondary/70'
                                                }`}
                                            >
                                                {label}
                                            </button>
                                        );
                                    })}
                                </div>
                            </div>

                            <div className="flex flex-col gap-2">
                                <span className="text-xs font-semibold text-muted-foreground">Harga</span>
                                <div
                                    role="group"
                                    aria-label="Filter berdasarkan harga tiket"
                                    className="grid grid-cols-3 gap-1.5"
                                >
                                    {PRICE_OPTIONS.map((opt) => {
                                        const active = priceType === opt.value;
                                        return (
                                            <button
                                                key={opt.label}
                                                type="button"
                                                aria-pressed={active}
                                                onClick={() => handlePriceSelect(opt.value)}
                                                className={`flex min-h-10 cursor-pointer items-center justify-center rounded-lg px-2 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary lg:min-h-9 ${
                                                    active
                                                        ? 'bg-unesa-navy text-white'
                                                        : 'border border-border bg-background text-foreground hover:bg-secondary/70'
                                                }`}
                                            >
                                                {opt.label}
                                            </button>
                                        );
                                    })}
                                </div>
                            </div>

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
                                    {groupFacultyOptions(options.faculties).map((group) => (
                                        <optgroup key={group.label} label={group.label}>
                                            {group.items.map((f) => (
                                                <option key={f.value} value={f.value}>
                                                    {f.label}
                                                </option>
                                            ))}
                                        </optgroup>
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

                            <Button
                                type="button"
                                variant="default"
                                onClick={() => setShowMobileFilters(false)}
                                className="h-11 w-full lg:hidden"
                            >
                                Tampilkan {events.length} Event
                            </Button>
                        </div>
                    </aside>

                    <div className="flex min-w-0 flex-col gap-5">
                        <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                            <span aria-live="polite" className="tabular-nums">
                                {isFiltering ? (
                                    'Memuat...'
                                ) : (
                                    <>
                                        <strong className="font-semibold text-foreground">{events.length}</strong> event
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

                        {events.length === 0 ? (
                            <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                                <CalendarSearch className="size-10 text-muted-foreground" aria-hidden="true" />
                                <div className="max-w-md">
                                    <h2 className="text-lg font-bold text-foreground">
                                        {hasActiveFilters ? 'Tidak ada event yang cocok' : 'Belum ada event'}
                                    </h2>
                                    <p className="mt-1 text-sm text-muted-foreground">
                                        {hasActiveFilters
                                            ? 'Ubah kata kunci atau reset filter untuk melihat event lainnya.'
                                            : 'Agenda kampus UNESA yang dipublikasikan akan tampil di halaman ini.'}
                                    </p>
                                </div>
                                {hasActiveFilters && (
                                    <Button variant="outline" onClick={resetFilters}>
                                        Reset Filter
                                    </Button>
                                )}
                            </div>
                        ) : (
                            <div className={`transition-opacity ${isFiltering ? 'opacity-60' : 'opacity-100'}`}>
                                <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 xl:grid-cols-3">
                                    {events.map((ev, idx) => (
                                        <EventCard key={ev.id} event={ev} priority={idx === 0} />
                                    ))}
                                </div>
                            </div>
                        )}
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
