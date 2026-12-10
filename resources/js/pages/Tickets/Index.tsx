import { Link } from '@inertiajs/react';
import { Bookmark, Clock, Compass, QrCode, Ticket, WifiOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { TicketQrCard } from '@/components/unesa/TicketQrCard';
import { AppLayout } from '@/layouts/AppLayout';
import { formatDateTimeId, formatRupiah } from '@/lib/format';
import type { MyTicketItem, PendingOrderSummary } from '@/types/nesavent';

const OFFLINE_TICKETS_STORAGE_KEY = 'nesavent_offline_tickets_v1';

export default function Index({
    tickets,
    pending_orders,
}: {
    tickets: MyTicketItem[];
    pending_orders: PendingOrderSummary[];
}) {
    const [isOnline, setIsOnline] = useState(true);
    const [cachedTickets, setCachedTickets] = useState<MyTicketItem[]>(tickets);

    useEffect(() => {
        if (typeof window === 'undefined') return;
        const updateStatus = () => setIsOnline(window.navigator.onLine);
        updateStatus();
        window.addEventListener('online', updateStatus);
        window.addEventListener('offline', updateStatus);
        return () => {
            window.removeEventListener('online', updateStatus);
            window.removeEventListener('offline', updateStatus);
        };
    }, []);

    useEffect(() => {
        if (typeof window === 'undefined') return;
        try {
            if (tickets.length > 0 || window.navigator.onLine) {
                window.localStorage.setItem(OFFLINE_TICKETS_STORAGE_KEY, JSON.stringify(tickets));
                setCachedTickets(tickets);
            } else {
                const raw = window.localStorage.getItem(OFFLINE_TICKETS_STORAGE_KEY);
                if (raw) {
                    const parsed = JSON.parse(raw) as MyTicketItem[];
                    if (Array.isArray(parsed)) {
                        setCachedTickets(parsed);
                    }
                }
            }
        } catch {
            setCachedTickets(tickets);
        }
    }, [tickets]);

    const displayTickets = tickets.length > 0 || isOnline ? tickets : cachedTickets;

    return (
        <AppLayout title="Tiket Saya">
            <div className="flex flex-col gap-6 sm:gap-8">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">Dompet E-Tiket</p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">Tiket Saya</h1>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        <Link href="/saved" className={buttonVariants({ variant: 'outline' })}>
                            <Bookmark className="size-4" aria-hidden="true" />
                            Event Tersimpan
                        </Link>
                        <Link href="/events" className={buttonVariants({ variant: 'outline' })}>
                            <Compass className="size-4" aria-hidden="true" />
                            Jelajahi Event Lainnya
                        </Link>
                    </div>
                </div>

                {!isOnline && (
                    <Alert variant="warning">
                        <WifiOff aria-hidden="true" />
                        <div>
                            <AlertTitle>Mode Offline Aktif</AlertTitle>
                            <AlertDescription>
                                Koneksi internet terputus. Menampilkan salinan e-tiket QR terakhir yang tersimpan di
                                perangkat Anda agar tetap bisa dipindai di gerbang masuk.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {pending_orders.length > 0 && (
                    <section aria-label="Pesanan menunggu pembayaran" className="flex flex-col gap-3">
                        <h2 className="flex items-center gap-2 text-base font-bold text-foreground">
                            <Clock className="size-4 text-amber-600" aria-hidden="true" />
                            Menunggu Pembayaran ({pending_orders.length})
                        </h2>
                        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                            {pending_orders.map((order) => (
                                <Card key={order.id} className="border-amber-300 bg-amber-50/40">
                                    <CardHeader className="pb-3">
                                        <CardTitle className="text-base">{order.event_title}</CardTitle>
                                        <CardDescription>
                                            {order.tier_name} · {order.quantity} tiket ·{' '}
                                            <strong className="text-foreground">{formatRupiah(order.total_idr)}</strong>
                                        </CardDescription>
                                    </CardHeader>
                                    <CardContent className="flex flex-wrap items-center justify-between gap-3">
                                        <span className="text-xs text-muted-foreground">
                                            Kedaluwarsa: {formatDateTimeId(order.expires_at)}
                                        </span>
                                        <Link
                                            href={`/orders/${order.order_code}/pay`}
                                            className={buttonVariants({ variant: 'gold', size: 'sm' })}
                                        >
                                            <QrCode className="size-4" aria-hidden="true" />
                                            Selesaikan Pembayaran
                                        </Link>
                                    </CardContent>
                                </Card>
                            ))}
                        </div>
                    </section>
                )}

                <section aria-label="Daftar e-tiket aktif" className="flex flex-col gap-4">
                    <h2 className="flex items-center gap-2 text-base font-bold text-foreground">
                        <Ticket className="size-4 text-primary" aria-hidden="true" />
                        Daftar E-Tiket ({displayTickets.length})
                    </h2>

                    {displayTickets.length === 0 ? (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                            <Ticket className="size-10 text-muted-foreground" aria-hidden="true" />
                            <div className="max-w-md">
                                <h3 className="text-lg font-bold text-foreground">Belum Ada E-Tiket</h3>
                                <p className="mt-1 text-sm text-muted-foreground">
                                    E-tiket dengan QR check-in akan muncul otomatis di halaman ini setelah pendaftaran
                                    atau pembayaran Anda selesai.
                                </p>
                            </div>
                            <Link href="/events" className={buttonVariants({ variant: 'default' })}>
                                Lihat Katalog Event
                            </Link>
                        </div>
                    ) : (
                        <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
                            {displayTickets.map((ticket) => (
                                <TicketQrCard key={ticket.id} ticket={ticket} />
                            ))}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
