import { Link, router } from '@inertiajs/react';
import { Building2, CalendarDays, MapPin, RotateCcw, Search, SlidersHorizontal, X } from '@/components/icons';
import { type FormEvent, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_SHORT_LABELS, FACULTY_LABELS, ORG_TYPE_LABELS, groupFacultyOptions, posterUrl } from '@/lib/format';
import type {
    CampusLocation,
    Faculty,
    PublicOrganizerDirectoryItem,
    SelectOption,
    UnesaReferenceOptions,
} from '@/types/nesavent';

interface FiltersProp {
    q?: string | null;
    campus?: string | null;
    org_type?: string | null;
    faculty?: string | null;
}

type FilterKey = 'q' | 'campus' | 'org_type' | 'faculty';

function findOptionLabel(list: SelectOption[], value: string): string {
    return list.find((item) => item.value === value)?.label ?? value;
}

function getOrganizerMonogram(name: string): string {
    const words = name
        .trim()
        .split(/\s+/)
        .filter((w) => w.length > 0);
    if (words.length === 0) return 'OR';
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return `${words[0][0]}${words[1][0]}`.toUpperCase();
}

export default function Index({
    organizers,
    filters,
    options,
}: {
    organizers: PublicOrganizerDirectoryItem[];
    filters: FiltersProp;
    options: UnesaReferenceOptions;
}) {
    const [q, setQ] = useState(filters.q ?? '');
    const [campus, setCampus] = useState(filters.campus ?? '');
    const [orgType, setOrgType] = useState(filters.org_type ?? '');
    const [faculty, setFaculty] = useState(filters.faculty ?? '');
    const [isFiltering, setIsFiltering] = useState(false);
    const [showMobileFilters, setShowMobileFilters] = useState(false);

    const applyFilters = (next: Partial<Record<FilterKey, string>>) => {
        const merged: Record<FilterKey, string> = {
            q,
            campus,
            org_type: orgType,
            faculty,
            ...next,
        };
        const clean: Record<string, string> = {};
        for (const [k, v] of Object.entries(merged)) {
            if (v && v.trim() !== '') {
                clean[k] = v.trim();
            }
        }
        router.get('/organizers', clean, {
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

    const resetFilters = () => {
        setQ('');
        setCampus('');
        setOrgType('');
        setFaculty('');
        router.get(
            '/organizers',
            {},
            {
                preserveState: true,
                onStart: () => setIsFiltering(true),
                onFinish: () => setIsFiltering(false),
            },
        );
    };

    const sidebarFilterCount = [campus, orgType, faculty].filter(Boolean).length;
    const hasActiveFilters = Boolean(q || campus || orgType || faculty);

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
    if (orgType) {
        activeChips.push({
            key: 'org_type',
            label: findOptionLabel(options.org_types, orgType),
            onClear: () => {
                setOrgType('');
                applyFilters({ org_type: '' });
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

    return (
        <AppLayout title="Direktori Penyelenggara UNESA">
            <div className="flex flex-col gap-6">
                <section className="flex flex-col gap-4 border-b border-border/80 pb-5 lg:flex-row lg:items-end lg:justify-between">
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Penyelenggara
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
                                    placeholder="Cari UKM, BEM, DPM, HMP, atau komunitas..."
                                    aria-label="Cari penyelenggara UNESA"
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
                            aria-controls="organizer-sidebar-filters"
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
                        id="organizer-sidebar-filters"
                        aria-label="Filter penyelenggara"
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
                                    aria-label="Filter berdasarkan kampus"
                                    className="flex flex-col gap-1"
                                >
                                    <button
                                        type="button"
                                        aria-pressed={campus === ''}
                                        onClick={() => {
                                            setCampus('');
                                            applyFilters({ campus: '' });
                                        }}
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
                                                onClick={() => {
                                                    setCampus(c.value);
                                                    applyFilters({ campus: c.value });
                                                }}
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

                            <div>
                                <label
                                    htmlFor="filter-org-type"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Jenis Organisasi
                                </label>
                                <Select
                                    id="filter-org-type"
                                    value={orgType}
                                    onChange={(e) => {
                                        setOrgType(e.target.value);
                                        applyFilters({ org_type: e.target.value });
                                    }}
                                >
                                    <option value="">Semua Jenis</option>
                                    {options.org_types.map((t) => (
                                        <option key={t.value} value={t.value}>
                                            {t.label}
                                        </option>
                                    ))}
                                </Select>
                            </div>

                            <div>
                                <label
                                    htmlFor="filter-org-faculty"
                                    className="mb-1.5 block text-xs font-semibold text-muted-foreground"
                                >
                                    Fakultas
                                </label>
                                <Select
                                    id="filter-org-faculty"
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

                            <Button
                                type="button"
                                variant="default"
                                onClick={() => setShowMobileFilters(false)}
                                className="h-11 w-full lg:hidden"
                            >
                                Tampilkan {organizers.length} Penyelenggara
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
                                        <strong className="font-semibold text-foreground">{organizers.length}</strong>{' '}
                                        penyelenggara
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

                        {organizers.length === 0 ? (
                            <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                                <Building2 className="size-10 text-muted-foreground" aria-hidden="true" />
                                <div className="max-w-md">
                                    <h2 className="text-lg font-bold text-foreground">
                                        {hasActiveFilters
                                            ? 'Tidak ada penyelenggara yang cocok'
                                            : 'Belum ada penyelenggara'}
                                    </h2>
                                    <p className="mt-1 text-sm text-muted-foreground">
                                        {hasActiveFilters
                                            ? 'Ubah kata kunci atau reset filter untuk melihat penyelenggara lainnya.'
                                            : 'Organisasi mahasiswa yang terverifikasi akan tampil di halaman ini.'}
                                    </p>
                                </div>
                                {hasActiveFilters && (
                                    <Button variant="outline" onClick={resetFilters}>
                                        Reset Filter
                                    </Button>
                                )}
                            </div>
                        ) : (
                            <div
                                className={`grid grid-cols-1 gap-4 transition-opacity sm:grid-cols-2 xl:grid-cols-3 ${
                                    isFiltering ? 'opacity-60' : 'opacity-100'
                                }`}
                            >
                                {organizers.map((org) => (
                                    <article key={org.id} className="group relative h-full rounded-xl">
                                        <Card className="flex h-full flex-col gap-0 overflow-hidden border-border/90 p-0 transition-all duration-150 group-hover:-translate-y-0.5 group-hover:border-primary/40 group-hover:shadow-md">
                                            <div className="relative flex flex-col items-center justify-center border-b border-border/60 bg-secondary/45 px-5 pt-11 pb-5">
                                                <button
                                                    type="button"
                                                    onClick={() => {
                                                        setOrgType(org.org_type);
                                                        applyFilters({ org_type: org.org_type });
                                                    }}
                                                    className="absolute top-3 left-3 z-10 cursor-pointer rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                                >
                                                    <Badge
                                                        variant="secondary"
                                                        className="border border-border/70 bg-white/95 text-[11px] font-semibold text-unesa-navy transition-colors hover:bg-unesa-navy hover:text-white"
                                                    >
                                                        {ORG_TYPE_LABELS[org.org_type] ?? org.org_type}
                                                    </Badge>
                                                </button>

                                                <span className="absolute top-3 right-3 inline-flex items-center gap-1 rounded-full border border-border/70 bg-white/95 px-2.5 py-0.5 text-[11px] font-semibold text-unesa-navy tabular-nums">
                                                    <CalendarDays className="size-3" aria-hidden="true" />
                                                    {org.upcoming_event_count > 0
                                                        ? `${org.upcoming_event_count} aktif`
                                                        : `${org.total_event_count} agenda`}
                                                </span>

                                                {posterUrl(org.logo_path) ? (
                                                    <div className="flex size-24 items-center justify-center overflow-hidden rounded-2xl border border-border bg-white p-2 shadow-xs transition-transform duration-150 group-hover:scale-[1.03]">
                                                        <img
                                                            src={posterUrl(org.logo_path) ?? undefined}
                                                            alt={`Logo ${org.name}`}
                                                            width={96}
                                                            height={96}
                                                            className="size-full object-contain"
                                                        />
                                                    </div>
                                                ) : (
                                                    <div
                                                        aria-hidden="true"
                                                        className="flex size-24 flex-col items-center justify-center gap-1.5 rounded-2xl bg-unesa-navy text-2xl font-extrabold tracking-tight text-white shadow-xs transition-transform duration-150 group-hover:scale-[1.03]"
                                                    >
                                                        <span>{getOrganizerMonogram(org.name)}</span>
                                                        <span className="h-1 w-7 rounded-full bg-unesa-gold" />
                                                    </div>
                                                )}
                                            </div>

                                            <CardContent className="flex flex-1 flex-col items-center gap-3 p-4 text-center">
                                                <h2 className="line-clamp-2 text-base font-bold text-foreground transition-colors group-hover:text-unesa-navy">
                                                    <Link
                                                        href={`/organizers/${org.slug}`}
                                                        className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                                                    >
                                                        {org.name}
                                                    </Link>
                                                </h2>

                                                <div className="relative z-10 mt-auto flex flex-wrap items-center justify-center gap-1.5 pt-1">
                                                    <button
                                                        type="button"
                                                        onClick={() => {
                                                            setCampus(org.campus_location);
                                                            applyFilters({ campus: org.campus_location });
                                                        }}
                                                        className="cursor-pointer rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                                    >
                                                        <Badge
                                                            variant="outline"
                                                            className="text-[11px] transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy"
                                                        >
                                                            <MapPin className="size-3" aria-hidden="true" />
                                                            {CAMPUS_SHORT_LABELS[org.campus_location] ??
                                                                org.campus_location}
                                                        </Badge>
                                                    </button>

                                                    {org.faculty ? (
                                                        <button
                                                            type="button"
                                                            onClick={() => {
                                                                const fac = org.faculty ?? '';
                                                                setFaculty(fac);
                                                                applyFilters({ faculty: fac });
                                                            }}
                                                            className="cursor-pointer rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                                        >
                                                            <Badge
                                                                variant="outline"
                                                                className="max-w-44 truncate text-[11px] font-medium text-muted-foreground transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy"
                                                            >
                                                                {FACULTY_LABELS[org.faculty] ?? org.faculty}
                                                            </Badge>
                                                        </button>
                                                    ) : (
                                                        <Badge
                                                            variant="outline"
                                                            className="text-[11px] font-medium text-muted-foreground"
                                                        >
                                                            Lintas Fakultas
                                                        </Badge>
                                                    )}
                                                </div>
                                            </CardContent>
                                        </Card>
                                    </article>
                                ))}
                            </div>
                        )}
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
