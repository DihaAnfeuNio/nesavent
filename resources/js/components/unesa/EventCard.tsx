import { Link } from '@inertiajs/react';
import { CalendarDays, MapPin, Ticket, Users } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardFooter } from '@/components/ui/card';
import { AudienceBadge, CampusBadge } from '@/components/unesa/CampusBadge';
import { CATEGORY_LABELS, formatDateTimeId, formatRupiah, posterUrl } from '@/lib/format';
import type { PublicEventCard } from '@/types/nesavent';

export function EventCard({ event }: { event: PublicEventCard }) {
    const imgUrl = posterUrl(event.poster_path);

    const priceLabel =
        event.min_price_idr === null
            ? 'Belum ada tier'
            : event.min_price_idr === 0
              ? 'Gratis'
              : `Mulai ${formatRupiah(event.min_price_idr)}`;

    return (
        <Link href={`/events/${event.slug}`} className="group block h-full">
            <Card className="h-full overflow-hidden transition-all duration-200 group-hover:-translate-y-0.5 group-hover:border-primary/40 group-hover:shadow-md">
                <div className="relative aspect-[16/10] w-full overflow-hidden bg-unesa-navy">
                    {imgUrl ? (
                        <img
                            src={imgUrl}
                            alt={`Poster ${event.title}`}
                            className="size-full object-cover transition-transform duration-300 group-hover:scale-105"
                            loading="lazy"
                        />
                    ) : (
                        <div className="flex size-full flex-col justify-between bg-gradient-to-br from-unesa-navy via-unesa-navy to-unesa-navy-deep p-4 text-white">
                            <div className="flex items-center justify-between gap-2">
                                <span className="rounded-md border border-white/20 bg-white/10 px-2 py-0.5 text-[11px] font-semibold tracking-wide uppercase">
                                    {event.faculty}
                                </span>
                                <span className="text-[11px] font-medium text-amber-300">UNESA Event</span>
                            </div>
                            <div>
                                <p className="line-clamp-2 text-base font-extrabold leading-snug tracking-tight text-white">
                                    {event.title}
                                </p>
                                <p className="mt-1 truncate text-xs text-slate-200">{event.organizer.name}</p>
                            </div>
                        </div>
                    )}

                    <div className="absolute top-3 left-3 flex flex-wrap gap-1.5">
                        <Badge variant="default" className="bg-slate-950/80 text-white backdrop-blur-xs">
                            {CATEGORY_LABELS[event.category] ?? event.category}
                        </Badge>
                    </div>
                </div>

                <CardContent className="flex flex-1 flex-col gap-3 pt-4">
                    <div className="flex flex-wrap items-center gap-1.5">
                        <CampusBadge campus={event.campus_location} />
                        <AudienceBadge audience={event.audience_type} />
                    </div>

                    <div className="flex flex-col gap-1">
                        <h3 className="line-clamp-2 text-base font-bold leading-snug text-foreground group-hover:text-primary">
                            {event.title}
                        </h3>
                        <p className="line-clamp-2 text-xs leading-relaxed text-muted-foreground">{event.summary}</p>
                    </div>

                    <div className="mt-auto flex flex-col gap-1.5 pt-2 text-xs text-muted-foreground">
                        <div className="flex items-center gap-1.5">
                            <CalendarDays className="size-3.5 shrink-0 text-primary" />
                            <span className="truncate">{formatDateTimeId(event.start_at)}</span>
                        </div>
                        <div className="flex items-center gap-1.5">
                            <MapPin className="size-3.5 shrink-0 text-primary" />
                            <span className="truncate">{event.venue_name}</span>
                        </div>
                        <div className="flex items-center gap-1.5">
                            <Users className="size-3.5 shrink-0 text-primary" />
                            <span className="truncate font-medium text-foreground">{event.organizer.name}</span>
                        </div>
                    </div>
                </CardContent>

                <CardFooter className="justify-between bg-muted/40 py-3">
                    <span className="text-sm font-extrabold text-primary">{priceLabel}</span>
                    <span className="inline-flex items-center gap-1 text-xs font-semibold text-muted-foreground">
                        <Ticket className="size-3.5" />
                        {event.available_quota > 0 ? `Sisa ${event.available_quota} kuota` : 'Kuota habis'}
                    </span>
                </CardFooter>
            </Card>
        </Link>
    );
}
