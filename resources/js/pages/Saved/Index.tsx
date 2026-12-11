import { Link } from '@inertiajs/react';
import { Bookmark, Compass } from '@/components/icons';
import { buttonVariants } from '@/components/ui/button';
import { EventCard } from '@/components/unesa/EventCard';
import { AppLayout } from '@/layouts/AppLayout';
import type { PublicEventCard } from '@/types/nesavent';

export default function Index({
    events,
    bookmarked_event_ids = [],
}: {
    events: PublicEventCard[];
    bookmarked_event_ids?: number[];
}) {
    const bookmarkedSet = new Set(bookmarked_event_ids);

    return (
        <AppLayout title="Event Tersimpan">
            <div className="flex flex-col gap-6 sm:gap-8">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">Koleksi Pribadi</p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">Event Tersimpan</h1>
                    </div>
                    <Link href="/events" className={buttonVariants({ variant: 'outline' })}>
                        <Compass className="size-4" aria-hidden="true" />
                        Jelajahi Katalog
                    </Link>
                </div>

                {events.length === 0 ? (
                    <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                        <Bookmark className="size-10 text-muted-foreground" aria-hidden="true" />
                        <div className="max-w-md">
                            <h2 className="text-lg font-bold text-foreground">Belum Ada Event Tersimpan</h2>
                            <p className="mt-1 text-sm text-muted-foreground">
                                Tekan ikon simpan pada poster event untuk menandai acara yang ingin Anda ikuti nanti.
                            </p>
                        </div>
                        <Link href="/events" className={buttonVariants({ variant: 'default' })}>
                            Lihat Katalog Event
                        </Link>
                    </div>
                ) : (
                    <div className="grid grid-cols-1 gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
                        {events.map((ev, idx) => (
                            <EventCard
                                key={ev.id}
                                event={ev}
                                priority={idx < 3}
                                showBookmark
                                isBookmarked={bookmarkedSet.has(ev.id)}
                                bookmarkRedirect="/saved"
                            />
                        ))}
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
