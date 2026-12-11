import { Link, useForm } from '@inertiajs/react';
import { Bookmark, Clock, Compass, FileText, QrCode, Receipt, RotateCcw, Ticket, WifiOff } from '@/components/icons';
import { useEffect, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { OrderStatusBadge } from '@/components/unesa/CampusBadge';
import { TicketQrCard } from '@/components/unesa/TicketQrCard';
import { AppLayout } from '@/layouts/AppLayout';
import { formatDateTimeId, formatRupiah } from '@/lib/format';
import type { MyTicketItem, OrderHistoryItem, PendingOrderSummary } from '@/types/nesavent';

const OFFLINE_TICKETS_STORAGE_KEY = 'nesavent_offline_tickets_v1';

export default function Index({
    tickets,
    pending_orders,
    order_history = [],
}: {
    tickets: MyTicketItem[];
    pending_orders: PendingOrderSummary[];
    order_history?: OrderHistoryItem[];
}) {
    const [isOnline, setIsOnline] = useState(true);
    const [cachedTickets, setCachedTickets] = useState<MyTicketItem[]>(tickets);
    const [refundTarget, setRefundTarget] = useState<OrderHistoryItem | null>(null);

    const refundForm = useForm({
        reason: '',
        bank_destination: '',
    });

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
                    <section aria-label="Pesanan dan pengajuan tertunda" className="flex flex-col gap-3">
                        <h2 className="flex items-center gap-2 text-base font-bold text-foreground">
                            <Clock className="size-4 text-amber-600" aria-hidden="true" />
                            Menunggu Pembayaran &amp; Persetujuan ({pending_orders.length})
                        </h2>
                        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                            {pending_orders.map((order) => {
                                const needsApproval = order.approval_status === 'pending_approval';
                                return (
                                    <Card key={order.id} className="border-amber-300 bg-amber-50/40">
                                        <CardHeader className="pb-3">
                                            <div className="flex flex-wrap items-start justify-between gap-2">
                                                <CardTitle className="text-base">{order.event_title}</CardTitle>
                                                <Badge variant={needsApproval ? 'secondary' : 'warning'}>
                                                    {needsApproval ? 'Menunggu Persetujuan Panitia' : 'Menunggu Bayar'}
                                                </Badge>
                                            </div>
                                            <CardDescription>
                                                {order.tier_name} · {order.quantity} tiket ·{' '}
                                                <strong className="text-foreground">
                                                    {formatRupiah(order.total_idr)}
                                                </strong>
                                            </CardDescription>
                                        </CardHeader>
                                        <CardContent className="flex flex-wrap items-center justify-between gap-3">
                                            {needsApproval ? (
                                                <p className="text-xs text-muted-foreground">
                                                    Kuota telah ditahan. E-tiket atau tautan bayar aktif setelah panitia
                                                    menyetujui pendaftaran Anda.
                                                </p>
                                            ) : (
                                                <>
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
                                                </>
                                            )}
                                        </CardContent>
                                    </Card>
                                );
                            })}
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

                {order_history.length > 0 && (
                    <section aria-label="Riwayat pesanan dan kuitansi" className="flex flex-col gap-4">
                        <h2 className="flex items-center gap-2 text-base font-bold text-foreground">
                            <Receipt className="size-4 text-primary" aria-hidden="true" />
                            Riwayat Pesanan &amp; Kuitansi ({order_history.length})
                        </h2>
                        <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
                            {order_history.map((ord) => (
                                <Card key={ord.id} className="border-border/90">
                                    <CardHeader className="pb-2.5">
                                        <div className="flex flex-wrap items-start justify-between gap-2">
                                            <div>
                                                <p className="font-mono text-xs font-bold text-primary">
                                                    {ord.order_code}
                                                </p>
                                                <CardTitle className="mt-0.5 text-base">{ord.event_title}</CardTitle>
                                                <CardDescription>
                                                    {ord.tier_name} · {ord.quantity} tiket ·{' '}
                                                    <strong className="text-foreground">
                                                        {formatRupiah(ord.total_idr)}
                                                    </strong>
                                                </CardDescription>
                                            </div>
                                            <div className="flex flex-col items-end gap-1">
                                                <OrderStatusBadge status={ord.status} />
                                                {ord.approval_status === 'rejected' && (
                                                    <Badge variant="destructive">Ditolak Panitia</Badge>
                                                )}
                                            </div>
                                        </div>
                                    </CardHeader>
                                    <CardContent className="flex flex-col gap-3">
                                        <p className="text-xs text-muted-foreground">
                                            Dibuat {formatDateTimeId(ord.created_at)}
                                            {ord.paid_at ? ` · Lunas ${formatDateTimeId(ord.paid_at)}` : ''}
                                        </p>

                                        {ord.approval_status === 'rejected' && ord.approval_note && (
                                            <p className="rounded-lg border border-red-200 bg-red-50/70 px-3 py-2 text-xs text-red-900">
                                                <strong>Catatan penolakan:</strong> {ord.approval_note}
                                            </p>
                                        )}

                                        {ord.refund_status && (
                                            <div className="rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs">
                                                <div className="flex items-center justify-between gap-2">
                                                    <span className="font-semibold text-foreground">Status Refund</span>
                                                    <Badge
                                                        variant={
                                                            ord.refund_status === 'approved'
                                                                ? 'success'
                                                                : ord.refund_status === 'rejected'
                                                                  ? 'destructive'
                                                                  : 'warning'
                                                        }
                                                    >
                                                        {ord.refund_status === 'approved'
                                                            ? 'Disetujui'
                                                            : ord.refund_status === 'rejected'
                                                              ? 'Ditolak'
                                                              : 'Menunggu Persetujuan'}
                                                    </Badge>
                                                </div>
                                                {ord.refund_review_note && (
                                                    <p className="mt-1 text-muted-foreground">
                                                        Catatan panitia: {ord.refund_review_note}
                                                    </p>
                                                )}
                                            </div>
                                        )}

                                        {(ord.can_download_receipt || ord.can_request_refund) && (
                                            <div className="flex flex-wrap gap-2">
                                                {ord.can_download_receipt && (
                                                    <a
                                                        href={`/orders/${ord.order_code}/receipt.pdf`}
                                                        download={`kuitansi-${ord.order_code}.pdf`}
                                                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                                    >
                                                        <FileText data-icon="inline-start" aria-hidden="true" />
                                                        Unduh Kuitansi (PDF)
                                                    </a>
                                                )}
                                                {ord.can_request_refund && (
                                                    <Button
                                                        type="button"
                                                        variant="outline"
                                                        size="sm"
                                                        onClick={() => {
                                                            refundForm.reset();
                                                            refundForm.clearErrors();
                                                            setRefundTarget(ord);
                                                        }}
                                                    >
                                                        <RotateCcw data-icon="inline-start" aria-hidden="true" />
                                                        Ajukan Refund
                                                    </Button>
                                                )}
                                            </div>
                                        )}
                                    </CardContent>
                                </Card>
                            ))}
                        </div>
                    </section>
                )}
            </div>

            <Dialog open={refundTarget !== null} onOpenChange={(open) => !open && setRefundTarget(null)}>
                <DialogHeader>
                    <DialogTitle>Ajukan Refund Pesanan</DialogTitle>
                    <DialogDescription>
                        Permohonan refund untuk pesanan <strong>{refundTarget?.order_code}</strong> sebesar{' '}
                        <strong>{refundTarget ? formatRupiah(refundTarget.total_idr) : ''}</strong> akan ditinjau oleh
                        panitia.
                    </DialogDescription>
                </DialogHeader>
                <form
                    onSubmit={(e) => {
                        e.preventDefault();
                        if (!refundTarget) return;
                        refundForm.post(`/orders/${refundTarget.order_code}/refund`, {
                            preserveScroll: true,
                            onSuccess: () => setRefundTarget(null),
                        });
                    }}
                    className="flex flex-col gap-4"
                >
                    <Field invalid={Boolean(refundForm.errors.bank_destination)}>
                        <FieldLabel htmlFor="refund-bank">Rekening / E-Wallet Tujuan Pengembalian</FieldLabel>
                        <Input
                            id="refund-bank"
                            required
                            minLength={5}
                            maxLength={200}
                            value={refundForm.data.bank_destination}
                            onChange={(e) => refundForm.setData('bank_destination', e.target.value)}
                            placeholder="Contoh: BCA 1234567890 a.n. Nama Anda"
                        />
                        <FieldError message={refundForm.errors.bank_destination} />
                    </Field>
                    <Field invalid={Boolean(refundForm.errors.reason)}>
                        <FieldLabel htmlFor="refund-reason">Alasan Pengajuan Refund</FieldLabel>
                        <Textarea
                            id="refund-reason"
                            required
                            minLength={10}
                            maxLength={1000}
                            rows={3}
                            value={refundForm.data.reason}
                            onChange={(e) => refundForm.setData('reason', e.target.value)}
                            placeholder="Jelaskan alasan pembatalan sebelum acara dimulai..."
                        />
                        <FieldError message={refundForm.errors.reason} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={() => setRefundTarget(null)}>
                            Batal
                        </Button>
                        <Button type="submit" variant="destructive" disabled={refundForm.processing}>
                            Kirim Pengajuan Refund
                        </Button>
                    </div>
                </form>
            </Dialog>
        </AppLayout>
    );
}
