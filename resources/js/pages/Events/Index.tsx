import { router } from '@inertiajs/react';
import { CalendarSearch, RotateCcw, Search, Sparkles } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import type { PublicEventCard, UnesaReferenceOptions } from '@/types/nesavent';

interface FiltersProp {
    q?: string | null;
    campus?: string | null;
    faculty?: string | null;
    category?: string | null;
    audience?: string | null;
    price_type?: string | null;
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

    const applyFilters = (
        next: Partial<Record<'q' | 'campus' | 'faculty' | 'category' | 'audience' | 'price_type', string>>,
    ) => {
        const merged = {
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
        router.get('/events', clean, { preserveState: true, preserveScroll: true });
    };

    const handleSearch = (e: FormEvent) => {
        e.preventDefault();
        applyFilters({ q });
    };

    const resetFilters = () => {
        setQ('');
        setCampus('');
        setFaculty('');
        setCategory('');
        setAudience('');
        setPriceType('');
        router.get('/events', {}, { preserveState: true });
    };

    const hasActiveFilters = Boolean(q || campus || faculty || category || audience || priceType);

    return (
        <AppLayout title="Katalog Event Kampus UNESA">
            <div className="flex flex-col gap-6 sm:gap-8">
                <section className="relative overflow-hidden rounded-2xl border border-unesa-navy-deep bg-unesa-navy px-5 py-7 text-white shadow-sm sm:px-8 sm:py-10">
                    <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
                        <div className="max-w-2xl">
                            <span className="inline-flex items-center gap-1.5 rounded-full border border-amber-400/40 bg-amber-400/15 px-3 py-1 text-xs font-bold text-amber-300">
                                <Sparkles className="size-3.5" />
                                Universitas Negeri Surabaya
                            </span>
                            <h1 className="mt-3 text-2xl font-extrabold tracking-tight text-white sm:text-4xl">
                                Temukan Seminar, Festival, &amp; Lomba Resmi Kampus UNESA
                            </h1>
                            <p className="mt-2 text-sm leading-relaxed text-slate-200 sm:text-base">
                                Jelajahi agenda UKM, BEM, HIMA, dan fakultas di Ketintang, Lidah Wetan, Moestopo,
                                Magetan, hingga online — pesan tiket cepat dengan e-tiket QR instan.
                            </p>
                        </div>

                        <form onSubmit={handleSearch} className="flex w-full flex-col gap-2 sm:flex-row lg:max-w-md">
                            <div className="relative flex-1">
                                <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-400" />
                                <Input
                                    value={q}
                                    onChange={(e) => setQ(e.target.value)}
                                    placeholder="Cari judul, tempat, atau organizer..."
                                    aria-label="Cari event UNESA"
                                    className="h-11 border-white/20 bg-white pl-9 text-slate-900"
                                />
                            </div>
                            <Button type="submit" variant="gold" className="h-11 px-5">
                                Cari Event
                            </Button>
                        </form>
                    </div>
                </section>

                <section
                    aria-label="Filter katalog event"
                    className="rounded-xl border border-border bg-card p-4 shadow-2xs"
                >
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
                        <Select
                            aria-label="Filter kampus"
                            value={campus}
                            onChange={(e) => {
                                setCampus(e.target.value);
                                applyFilters({ campus: e.target.value });
                            }}
                        >
                            <option value="">Semua Kampus UNESA</option>
                            {options.campuses.map((c) => (
                                <option key={c.value} value={c.value}>
                                    {c.label}
                                </option>
                            ))}
                        </Select>

                        <Select
                            aria-label="Filter fakultas"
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

                        <Select
                            aria-label="Filter kategori"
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

                        <Select
                            aria-label="Filter audiens"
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

                        <Select
                            aria-label="Filter jenis harga"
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

                    <div className="mt-3 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                        <span>
                            Menampilkan <strong className="text-foreground">{events.length}</strong> event tersedia
                        </span>
                        {hasActiveFilters && (
                            <Button variant="ghost" size="sm" onClick={resetFilters}>
                                <RotateCcw data-icon="inline-start" />
                                Atur Ulang Filter
                            </Button>
                        )}
                    </div>
                </section>

                {events.length === 0 ? (
                    <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                        <CalendarSearch className="size-10 text-muted-foreground" />
                        <div className="max-w-md">
                            <h2 className="text-lg font-bold text-foreground">Belum Ada Event yang Cocok</h2>
                            <p className="mt-1 text-sm text-muted-foreground">
                                Coba ubah kata kunci pencarian atau hapus beberapa filter kampus/fakultas di atas.
                            </p>
                        </div>
                        {hasActiveFilters && (
                            <Button variant="outline" onClick={resetFilters}>
                                Tampilkan Semua Event
                            </Button>
                        )}
                    </div>
                ) : (
                    <div className="grid grid-cols-1 gap-5 sm:grid-cols-2 lg:grid-cols-3">
                        {events.map((ev) => (
                            <EventCard key={ev.id} event={ev} />
                        ))}
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
