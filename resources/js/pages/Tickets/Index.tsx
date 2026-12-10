import { Link } from '@inertiajs/react';
import { Clock, Compass, QrCode, Ticket } from 'lucide-react';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { TicketQrCard } from '@/components/unesa/TicketQrCard';
import { AppLayout } from '@/layouts/AppLayout';
import { formatDateTimeId, formatRupiah } from '@/lib/format';
import type { MyTicketItem, PendingOrderSummary } from '@/types/nesavent';

export default function Index({
    tickets,
    pending_orders,
}: {
    tickets: MyTicketItem[];
    pending_orders: PendingOrderSummary[];
}) {
    return (
        <AppLayout title="Tiket Saya">
            <div className="flex flex-col gap-6 sm:gap-8">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">Dompet E-Tiket</p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">Tiket Saya</h1>
                    </div>
                    <Link href="/events" className={buttonVariants({ variant: 'outline' })}>
                        <Compass className="size-4" />
                        Jelajahi Event Lainnya
                    </Link>
                </div>

                {pending_orders.length > 0 && (
                    <section aria-label="Pesanan menunggu pembayaran" className="flex flex-col gap-3">
                        <h2 className="flex items-center gap-2 text-base font-bold text-foreground">
                            <Clock className="size-4 text-amber-600" />
                            Menunggu Pembayaran ({pending_orders.length})
                        </h2>
                        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                            {pending_orders.map((order) => (
                                <Card key={order.id} className="border-amber-300 bg-amber-50/40">
                                    <CardHeader className="pb-3">
                                        <CardTitle className="text-base">{order.event_title}</CardTitle>
                                        <CardDescription>
                                            {order.tier_name} • {order.quantity} tiket •{' '}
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
                                            <QrCode className="size-4" />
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
                        <Ticket className="size-4 text-primary" />
                        Daftar E-Tiket ({tickets.length})
                    </h2>

                    {tickets.length === 0 ? (
                        <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-card px-6 py-14 text-center">
                            <Ticket className="size-10 text-muted-foreground" />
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
                            {tickets.map((ticket) => (
                                <TicketQrCard key={ticket.id} ticket={ticket} />
                            ))}
                        </div>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}
