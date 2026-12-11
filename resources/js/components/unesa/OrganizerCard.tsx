import { Link } from '@inertiajs/react';
import { posterUrl } from '@/lib/format';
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

export function OrganizerCard({ organizer }: { organizer: PublicOrganizerDirectoryItem }) {
    const logoUrl = posterUrl(organizer.logo_path);
    const surfaceClass = CREST_SURFACE_BY_TYPE[organizer.org_type] ?? 'bg-unesa-navy';

    return (
        <Link
            href={`/organizers/${organizer.slug}`}
            aria-label={organizer.name}
            title={organizer.name}
            className="group relative block aspect-square w-full overflow-hidden rounded-2xl border border-border/80 bg-white transition-all duration-200 hover:-translate-y-0.5 hover:border-primary/50 hover:shadow-md focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
        >
            {logoUrl ? (
                <>
                    <img
                        src={logoUrl}
                        alt={`Logo ${organizer.name}`}
                        width={320}
                        height={320}
                        loading="lazy"
                        className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.04] motion-reduce:transition-none"
                    />
                    <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-slate-950/80 via-slate-950/45 to-transparent px-3 pt-8 pb-2.5 opacity-0 transition-opacity duration-200 group-hover:opacity-100 group-focus-visible:opacity-100 motion-reduce:transition-none">
                        <p className="line-clamp-2 text-xs leading-snug font-bold text-white">{organizer.name}</p>
                    </div>
                </>
            ) : (
                <div
                    className={`relative flex size-full flex-col items-center justify-center gap-2.5 overflow-hidden p-4 text-center text-white ${surfaceClass}`}
                >
                    <div
                        className="absolute -right-8 -bottom-8 size-36 rounded-full border border-white/10"
                        aria-hidden="true"
                    />
                    <span className="relative z-10 text-5xl leading-none font-black tracking-tight text-white tabular-nums transition-transform duration-300 group-hover:scale-[1.04] motion-reduce:transition-none">
                        {getOrganizerMonogram(organizer.name)}
                    </span>
                    <span className="relative z-10 h-1 w-9 rounded-full bg-unesa-gold" aria-hidden="true" />
                    <p className="relative z-10 line-clamp-2 px-1 text-xs leading-snug font-semibold text-white/90">
                        {organizer.name}
                    </p>
                </div>
            )}
        </Link>
    );
}
