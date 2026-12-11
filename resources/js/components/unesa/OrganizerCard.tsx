import { Link } from '@inertiajs/react';
import { CalendarDays } from '@/components/icons';
import { CAMPUS_SHORT_LABELS, FACULTY_LABELS, ORG_TYPE_LABELS, posterUrl } from '@/lib/format';
import type { OrgType, PublicOrganizerDirectoryItem } from '@/types/nesavent';

const CREST_SURFACE_BY_TYPE: Record<OrgType, string> = {
    ukm: 'bg-unesa-navy',
    bem: 'bg-unesa-navy-deep',
    dpm: 'bg-unesa-navy-deep',
    hima: 'bg-[#162F63]',
    fakultas: 'bg-[#162F63]',
    komunitas: 'bg-[#162F63]',
};

function getOrganizerMonogram(name: string): string {
    const words = name
        .trim()
        .split(/\s+/)
        .filter((word) => word.length > 0 && !/^(unesa|hima|hmp|ukm|bem|dpm)$/i.test(word));
    if (words.length >= 2) {
        return `${words[0][0]}${words[1][0]}`.toUpperCase();
    }
    const clean = name.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
    return clean.slice(0, 2) || 'OR';
}

function OrganizerLogoStage({ organizer }: { organizer: PublicOrganizerDirectoryItem }) {
    const logoUrl = posterUrl(organizer.logo_path);
    const surfaceClass = CREST_SURFACE_BY_TYPE[organizer.org_type] ?? 'bg-unesa-navy';
    const typeLabel = ORG_TYPE_LABELS[organizer.org_type] ?? organizer.org_type;
    const campusLabel = CAMPUS_SHORT_LABELS[organizer.campus_location] ?? organizer.campus_location;

    return (
        <div className="relative aspect-[16/10] w-full overflow-hidden rounded-xl ring-1 ring-border/70 transition-all duration-200 group-hover:ring-primary/40">
            {logoUrl ? (
                <div className="flex size-full items-center justify-center border-t-[3px] border-t-unesa-navy bg-white p-6">
                    <img
                        src={logoUrl}
                        alt={`Logo ${organizer.name}`}
                        width={240}
                        height={150}
                        loading="lazy"
                        className="max-h-28 max-w-[72%] object-contain transition-transform duration-300 group-hover:scale-[1.04] motion-reduce:transition-none"
                    />
                </div>
            ) : (
                <div
                    className={`relative flex size-full items-center justify-center overflow-hidden p-6 text-white ${surfaceClass}`}
                >
                    <div
                        className="absolute -right-8 -bottom-8 size-40 rounded-full border border-white/10"
                        aria-hidden="true"
                    />
                    <div className="relative z-10 flex items-center gap-4 transition-transform duration-300 group-hover:scale-[1.03] motion-reduce:transition-none">
                        <span className="text-4xl leading-none font-black tracking-tight text-white tabular-nums sm:text-5xl">
                            {getOrganizerMonogram(organizer.name)}
                        </span>
                        <div className="h-10 w-1 bg-unesa-gold" aria-hidden="true" />
                        <div className="flex flex-col text-xs font-bold tracking-widest uppercase">
                            <span className="text-white">{typeLabel}</span>
                            <span className="text-amber-300">{campusLabel}</span>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}

export function OrganizerCard({
    organizer,
    onFilterOrgType,
    onFilterCampus,
    onFilterFaculty,
}: {
    organizer: PublicOrganizerDirectoryItem;
    onFilterOrgType: (orgType: string) => void;
    onFilterCampus: (campus: string) => void;
    onFilterFaculty: (faculty: string) => void;
}) {
    const typeLabel = ORG_TYPE_LABELS[organizer.org_type] ?? organizer.org_type;
    const campusLabel = CAMPUS_SHORT_LABELS[organizer.campus_location] ?? organizer.campus_location;
    const facultyLabel = organizer.faculty ? (FACULTY_LABELS[organizer.faculty] ?? organizer.faculty) : null;
    const agendaLabel =
        organizer.upcoming_event_count > 0
            ? `${organizer.upcoming_event_count} event aktif`
            : `${organizer.total_event_count} agenda`;

    return (
        <article className="group relative flex h-full flex-col rounded-xl">
            <OrganizerLogoStage organizer={organizer} />

            <div className="mt-3 flex flex-1 flex-col gap-1.5">
                <h2 className="line-clamp-2 text-[15px] leading-snug font-bold tracking-tight text-foreground transition-colors group-hover:text-unesa-navy sm:text-base">
                    <Link
                        href={`/organizers/${organizer.slug}`}
                        className="rounded-sm after:absolute after:inset-0 after:z-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-primary"
                    >
                        {organizer.name}
                    </Link>
                </h2>

                <div className="relative z-10 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-muted-foreground">
                    <button
                        type="button"
                        onClick={() => onFilterOrgType(organizer.org_type)}
                        className="cursor-pointer font-semibold text-unesa-navy hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                    >
                        {typeLabel}
                    </button>
                    <span aria-hidden="true">·</span>
                    <button
                        type="button"
                        onClick={() => onFilterCampus(organizer.campus_location)}
                        className="cursor-pointer hover:text-unesa-navy hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                    >
                        {campusLabel}
                    </button>
                    <span aria-hidden="true">·</span>
                    {organizer.faculty && facultyLabel ? (
                        <button
                            type="button"
                            onClick={() => onFilterFaculty(organizer.faculty ?? '')}
                            className="max-w-44 cursor-pointer truncate hover:text-unesa-navy hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            {facultyLabel}
                        </button>
                    ) : (
                        <span className="truncate">Lintas Fakultas</span>
                    )}
                </div>

                <div className="mt-auto flex items-center justify-between gap-2 pt-2 text-xs">
                    <span
                        className={`inline-flex items-center gap-1.5 font-bold tabular-nums ${
                            organizer.upcoming_event_count > 0 ? 'text-unesa-navy' : 'text-muted-foreground'
                        }`}
                    >
                        <CalendarDays className="size-3.5" aria-hidden="true" />
                        {agendaLabel}
                    </span>
                    <span className="font-semibold text-muted-foreground transition-colors group-hover:text-unesa-navy">
                        Lihat profil
                    </span>
                </div>
            </div>
        </article>
    );
}
