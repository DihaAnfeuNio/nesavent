import { Link, router } from '@inertiajs/react';
import { CalendarDays, ChevronLeft, ChevronRight, Clock, MapPin } from '@/components/icons';
import { useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_SHORT_LABELS, CATEGORY_LABELS, formatRupiah } from '@/lib/format';
import type { CalendarEventItem, CampusLocation, UnesaReferenceOptions } from '@/types/nesavent';

const INDONESIAN_MONTHS = [
    'Januari',
    'Februari',
    'Maret',
    'April',
    'Mei',
    'Juni',
    'Juli',
    'Agustus',
    'September',
    'Oktober',
    'November',
    'Desember',
];

const WEEKDAY_HEADERS = ['Sen', 'Sel', 'Rab', 'Kam', 'Jum', 'Sab', 'Min'];

function toIsoDate(year: number, month: number, day: number): string {
    return `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
}

function formatDayHeading(isoDate: string): string {
    const parts = isoDate.split('-');
    if (parts.length !== 3) return isoDate;
    const year = Number(parts[0]);
    const monthIdx = Number(parts[1]) - 1;
    const day = Number(parts[2]);
    const monthName = INDONESIAN_MONTHS[monthIdx] ?? parts[1];
    return `${day} ${monthName} ${year}`;
}

export default function Calendar({
    events,
    current_month,
    prev_month,
    next_month,
    today_iso,
    year,
    month,
    days_in_month,
    first_weekday,
    filters,
    options,
}: {
    events: CalendarEventItem[];
    current_month: string;
    prev_month: string;
    next_month: string;
    today_iso: string;
    year: number;
    month: number;
    days_in_month: number;
    first_weekday: number;
    filters: { month?: string | null; campus?: string | null };
    options: UnesaReferenceOptions;
}) {
    const [selectedDate, setSelectedDate] = useState<string | null>(null);

    const activeCampus = filters.campus ?? '';
    const monthLabel = `${INDONESIAN_MONTHS[month - 1] ?? String(month)} ${year}`;
    const todayMonth = today_iso.slice(0, 7);
    const isCurrentMonth = current_month === todayMonth;

    const navigateCalendar = (nextMonth: string, nextCampus: string) => {
        setSelectedDate(null);
        const query: Record<string, string> = { month: nextMonth };
        if (nextCampus) {
            query.campus = nextCampus;
        }
        router.get('/calendar', query, {
            preserveState: false,
            preserveScroll: true,
        });
    };

    const eventsByDay = new Map<string, CalendarEventItem[]>();
    for (let day = 1; day <= days_in_month; day++) {
        const iso = toIsoDate(year, month, day);
        const matching = events.filter((ev) => ev.start_date_iso <= iso && ev.end_date_iso >= iso);
        if (matching.length > 0) {
            eventsByDay.set(iso, matching);
        }
    }

    const leadingCells = Array.from({ length: first_weekday }, (_, idx) => idx);
    const dayNumbers = Array.from({ length: days_in_month }, (_, idx) => idx + 1);
    const totalCells = first_weekday + days_in_month;
    const trailingCount = (7 - (totalCells % 7)) % 7;
    const trailingCells = Array.from({ length: trailingCount }, (_, idx) => idx);

    const displayedEvents = selectedDate ? (eventsByDay.get(selectedDate) ?? []) : events;

    return (
        <AppLayout title={`Kalender Event ${monthLabel}`}>
            <div className="flex flex-col gap-6">
                <section className="flex flex-col gap-4 border-b border-border/80 pb-5 sm:flex-row sm:items-center sm:justify-between">
                    <h1 className="text-2xl font-extrabold tracking-tight text-unesa-navy sm:text-3xl">
                        Kalender Event
                    </h1>

                    <div className="flex flex-wrap items-center gap-2">
                        <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            disabled={isCurrentMonth}
                            onClick={() => navigateCalendar(todayMonth, activeCampus)}
                            className={`min-h-10 px-3 text-xs font-semibold ${isCurrentMonth ? 'opacity-50' : ''}`}
                        >
                            Bulan Ini
                        </Button>

                        <div className="flex items-center gap-1.5">
                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                aria-label="Bulan sebelumnya"
                                onClick={() => navigateCalendar(prev_month, activeCampus)}
                                className="min-h-10 min-w-10 px-2.5"
                            >
                                <ChevronLeft className="size-4" aria-hidden="true" />
                            </Button>

                            <span className="w-40 shrink-0 text-center text-sm font-bold text-foreground sm:text-base">
                                {monthLabel}
                            </span>

                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                aria-label="Bulan berikutnya"
                                onClick={() => navigateCalendar(next_month, activeCampus)}
                                className="min-h-10 min-w-10 px-2.5"
                            >
                                <ChevronRight className="size-4" aria-hidden="true" />
                            </Button>
                        </div>
                    </div>
                </section>

                <div
                    role="group"
                    aria-label="Filter kalender berdasarkan kampus"
                    className="flex flex-wrap items-center gap-2"
                >
                    <button
                        type="button"
                        aria-pressed={activeCampus === ''}
                        onClick={() => navigateCalendar(current_month, '')}
                        className={`inline-flex min-h-10 cursor-pointer items-center rounded-lg px-3 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary ${
                            activeCampus === ''
                                ? 'bg-unesa-navy text-white'
                                : 'border border-border bg-card text-foreground hover:bg-secondary/70'
                        }`}
                    >
                        Semua Kampus
                    </button>
                    {options.campuses.map((c) => {
                        const active = activeCampus === c.value;
                        const label = CAMPUS_SHORT_LABELS[c.value as CampusLocation] ?? c.label;
                        return (
                            <button
                                key={c.value}
                                type="button"
                                aria-pressed={active}
                                onClick={() => navigateCalendar(current_month, c.value)}
                                className={`inline-flex min-h-10 cursor-pointer items-center rounded-lg px-3 text-xs font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary ${
                                    active
                                        ? 'bg-unesa-navy text-white'
                                        : 'border border-border bg-card text-foreground hover:bg-secondary/70'
                                }`}
                            >
                                {label}
                            </button>
                        );
                    })}
                </div>

                {/* Desktop 7-column calendar grid */}
                <section
                    aria-label={`Kalender ${monthLabel}`}
                    className="hidden overflow-hidden rounded-xl border border-border bg-card md:block"
                >
                    <div className="grid grid-cols-7 border-b border-border bg-muted/50">
                        {WEEKDAY_HEADERS.map((dayName) => (
                            <div
                                key={dayName}
                                className="px-3 py-2.5 text-center text-xs font-bold tracking-wider text-muted-foreground uppercase"
                            >
                                {dayName}
                            </div>
                        ))}
                    </div>

                    <div className="grid grid-cols-7 divide-x divide-y divide-border/80">
                        {leadingCells.map((idx) => (
                            <div key={`lead-${idx}`} className="min-h-28 bg-muted/20 p-2" aria-hidden="true" />
                        ))}

                        {dayNumbers.map((day) => {
                            const iso = toIsoDate(year, month, day);
                            const dayEvents = eventsByDay.get(iso) ?? [];
                            const isToday = iso === today_iso;
                            const isSelected = iso === selectedDate;

                            return (
                                <div
                                    key={iso}
                                    className={`flex min-h-28 flex-col gap-1.5 p-2 transition-colors ${
                                        isSelected ? 'bg-secondary/50' : 'bg-card'
                                    }`}
                                >
                                    <button
                                        type="button"
                                        onClick={() => setSelectedDate(isSelected ? null : iso)}
                                        aria-pressed={isSelected}
                                        className="flex min-h-9 w-full cursor-pointer items-center justify-between rounded-md px-1 transition-colors hover:bg-muted/70 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary"
                                    >
                                        <span
                                            className={`inline-flex size-7 items-center justify-center rounded-full text-xs font-bold tabular-nums transition-colors ${
                                                isToday
                                                    ? 'bg-unesa-gold text-slate-950'
                                                    : isSelected
                                                      ? 'bg-unesa-navy text-white'
                                                      : 'text-foreground'
                                            }`}
                                        >
                                            {day}
                                        </span>
                                        {dayEvents.length > 0 && (
                                            <span className="text-[11px] font-semibold text-muted-foreground tabular-nums">
                                                {dayEvents.length}
                                            </span>
                                        )}
                                    </button>

                                    <div className="flex flex-col gap-1">
                                        {dayEvents.slice(0, 2).map((ev) => (
                                            <Link
                                                key={ev.id}
                                                href={`/events/${ev.slug}`}
                                                title={ev.title}
                                                className="truncate rounded-md bg-secondary/80 px-1.5 py-1 text-[11px] font-semibold text-unesa-navy transition-colors hover:bg-unesa-navy hover:text-white"
                                            >
                                                {ev.start_time_wib} {ev.title}
                                            </Link>
                                        ))}
                                        {dayEvents.length > 2 && (
                                            <button
                                                type="button"
                                                onClick={() => setSelectedDate(iso)}
                                                className="cursor-pointer px-1 text-left text-[11px] font-semibold text-primary hover:underline"
                                            >
                                                +{dayEvents.length - 2} lainnya
                                            </button>
                                        )}
                                    </div>
                                </div>
                            );
                        })}

                        {trailingCells.map((idx) => (
                            <div key={`trail-${idx}`} className="min-h-28 bg-muted/20 p-2" aria-hidden="true" />
                        ))}
                    </div>
                </section>

                {/* Mobile compact date picker grid */}
                <section
                    aria-label={`Pilih tanggal ${monthLabel}`}
                    className="rounded-xl border border-border bg-card p-3 md:hidden"
                >
                    <div className="mb-2 grid grid-cols-7 gap-1 text-center text-[11px] font-bold text-muted-foreground uppercase">
                        {WEEKDAY_HEADERS.map((d) => (
                            <span key={d}>{d}</span>
                        ))}
                    </div>
                    <div className="grid grid-cols-7 gap-1">
                        {leadingCells.map((idx) => (
                            <span key={`m-lead-${idx}`} aria-hidden="true" />
                        ))}
                        {dayNumbers.map((day) => {
                            const iso = toIsoDate(year, month, day);
                            const count = eventsByDay.get(iso)?.length ?? 0;
                            const isToday = iso === today_iso;
                            const isSelected = iso === selectedDate;
                            return (
                                <button
                                    key={iso}
                                    type="button"
                                    aria-pressed={isSelected}
                                    onClick={() => setSelectedDate(isSelected ? null : iso)}
                                    className={`relative flex min-h-11 cursor-pointer flex-col items-center justify-center rounded-lg text-xs font-bold tabular-nums transition-colors focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary ${
                                        isSelected
                                            ? 'bg-unesa-navy text-white'
                                            : isToday
                                              ? 'bg-unesa-gold-soft text-accent-foreground'
                                              : 'text-foreground hover:bg-muted'
                                    }`}
                                >
                                    <span>{day}</span>
                                    {count > 0 && (
                                        <span
                                            className={`mt-0.5 size-1.5 rounded-full ${
                                                isSelected ? 'bg-unesa-gold' : 'bg-unesa-navy'
                                            }`}
                                            aria-hidden="true"
                                        />
                                    )}
                                </button>
                            );
                        })}
                    </div>
                </section>

                {/* Chronological agenda list for selected day or full month */}
                <section aria-label="Daftar agenda" className="flex flex-col gap-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <h2 className="text-base font-bold text-foreground">
                            {selectedDate ? `Agenda ${formatDayHeading(selectedDate)}` : `Semua Agenda ${monthLabel}`}
                        </h2>
                        <div className="flex items-center gap-2">
                            {selectedDate && (
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => setSelectedDate(null)}
                                    className="text-xs"
                                >
                                    Lihat Sebulan Penuh
                                </Button>
                            )}
                            <span className="text-xs text-muted-foreground tabular-nums">
                                {displayedEvents.length} event
                            </span>
                        </div>
                    </div>

                    {displayedEvents.length === 0 ? (
                        <div className="flex flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-border bg-card px-6 py-12 text-center">
                            <CalendarDays className="size-9 text-muted-foreground" aria-hidden="true" />
                            <p className="text-sm font-semibold text-foreground">
                                {selectedDate ? 'Tidak ada event pada tanggal ini' : `Belum ada event di ${monthLabel}`}
                            </p>
                            <Link href="/events" className="text-xs font-semibold text-primary hover:underline">
                                Jelajahi Katalog Event
                            </Link>
                        </div>
                    ) : (
                        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                            {displayedEvents.map((ev) => {
                                const priceLabel =
                                    ev.min_price_idr === null
                                        ? 'Lihat Detail'
                                        : ev.has_free_tier
                                          ? 'Gratis'
                                          : formatRupiah(ev.min_price_idr);
                                return (
                                    <article
                                        key={ev.id}
                                        className="group relative flex items-start justify-between gap-4 rounded-xl border border-border bg-card p-4 transition-all hover:border-primary/40 hover:shadow-sm"
                                    >
                                        <div className="min-w-0 flex-1">
                                            <div className="relative z-10 flex flex-wrap items-center gap-1.5">
                                                <Link
                                                    href={`/events?category=${ev.category}`}
                                                    className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                                >
                                                    <Badge
                                                        variant="secondary"
                                                        className="text-[11px] transition-colors hover:bg-unesa-navy hover:text-white"
                                                    >
                                                        {CATEGORY_LABELS[ev.category] ?? ev.category}
                                                    </Badge>
                                                </Link>
                                                <button
                                                    type="button"
                                                    onClick={() => navigateCalendar(current_month, ev.campus_location)}
                                                    className="cursor-pointer rounded-md px-1.5 py-0.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-unesa-navy focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                                >
                                                    {CAMPUS_SHORT_LABELS[ev.campus_location] ?? ev.campus_location}
                                                </button>
                                            </div>
                                            <h3 className="mt-1.5 line-clamp-1 text-base font-bold text-foreground transition-colors group-hover:text-unesa-navy">
                                                <Link
                                                    href={`/events/${ev.slug}`}
                                                    className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                                                >
                                                    {ev.title}
                                                </Link>
                                            </h3>
                                            <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                                                <span className="inline-flex items-center gap-1 tabular-nums">
                                                    <Clock className="size-3.5" aria-hidden="true" />
                                                    {formatDayHeading(ev.start_date_iso)} · {ev.start_time_wib} WIB
                                                </span>
                                                <span className="inline-flex items-center gap-1 truncate">
                                                    <MapPin className="size-3.5 shrink-0" aria-hidden="true" />
                                                    <span className="truncate">{ev.venue_name}</span>
                                                </span>
                                            </div>
                                        </div>
                                        <span className="shrink-0 rounded-md bg-muted px-2.5 py-1 text-xs font-bold text-unesa-navy tabular-nums">
                                            {priceLabel}
                                        </span>
                                    </article>
                                );
                            })}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
