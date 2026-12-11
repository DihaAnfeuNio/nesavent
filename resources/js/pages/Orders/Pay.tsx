import { Link, router, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    CheckCircle2,
    Clock,
    CreditCard,
    ExternalLink,
    QrCode,
    RefreshCw,
    XCircle,
} from '@/components/icons';
import { QRCodeSVG } from 'qrcode.react';
import { useEffect, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Separator } from '@/components/ui/separator';
import { OrderStatusBadge } from '@/components/unesa/CampusBadge';
import { AppLayout } from '@/layouts/AppLayout';
import { formatDateTimeId, formatRupiah } from '@/lib/format';
import type { EventStatus, OrderAttendee, OrderModel, SharedPageProps, TicketTierModel } from '@/types/nesavent';

export default function Pay({
    order,
    event,
    tier,
    attendees,
    qris_payload,
    payment_url,
    payment_provider,
    gateway_error,
    is_expired,
    is_simulation,
    server_now_ts,
}: {
    order: OrderModel;
    event: { id: number; title: string; slug: string; venue_name: string; start_at: string; status: EventStatus };
    tier: TicketTierModel;
    attendees: OrderAttendee[];
    qris_payload: string;
    payment_url?: string | null;
    payment_provider?: string;
    gateway_error?: string | null;
    is_expired: boolean;
    is_simulation: boolean;
    server_now_ts?: number;
}) {
    const [remainingSec, setRemainingSec] = useState<number>(() => {
        const nowSec = server_now_ts ?? Math.floor(Date.now() / 1000);
        const diff = Math.floor(new Date(order.expires_at).getTime() / 1000) - nowSec;
        return Math.max(0, diff);
    });
    const [processing, setProcessing] = useState(false);
    const errors = usePage<SharedPageProps>().props.errors ?? {};
    const actionError = errors.order || errors.status || errors.quantity;

    useEffect(() => {
        if (order.status !== 'pending' || is_expired) return;
        const timer = setInterval(() => {
            const diff = Math.floor((new Date(order.expires_at).getTime() - Date.now()) / 1000);
            setRemainingSec(Math.max(0, diff));
        }, 1000);
        return () => clearInterval(timer);
    }, [order.expires_at, order.status, is_expired]);

    const mins = String(Math.floor(remainingSec / 60)).padStart(2, '0');
    const secs = String(remainingSec % 60).padStart(2, '0');
    const effectiveExpired = is_expired || remainingSec === 0 || order.status === 'expired';
    const canAct = order.status === 'pending' && !effectiveExpired;
    const isDuitku = payment_provider === 'duitku';

    useEffect(() => {
        if (is_simulation || !canAct) return;
        const poll = setInterval(() => {
            router.reload({ only: ['order', 'is_expired'] });
        }, 4000);
        return () => clearInterval(poll);
    }, [is_simulation, canAct]);

    const handleSimulatePay = () => {
        setProcessing(true);
        router.post(
            `/orders/${order.order_code}/pay/simulate`,
            {},
            {
                onFinish: () => setProcessing(false),
            },
        );
    };

    const handleVerifyPayment = () => {
        setProcessing(true);
        router.post(
            `/orders/${order.order_code}/pay/verify`,
            {},
            {
                onFinish: () => setProcessing(false),
            },
        );
    };

    const handleCancel = () => {
        setProcessing(true);
        router.post(
            `/orders/${order.order_code}/cancel`,
            {},
            {
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <AppLayout title={`Pembayaran ${order.order_code}`}>
            <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">
                            Pesanan #{order.order_code}
                        </p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">
                            Pembayaran Tiket Event
                        </h1>
                    </div>
                    <OrderStatusBadge
                        status={effectiveExpired && order.status === 'pending' ? 'expired' : order.status}
                    />
                </div>

                {is_simulation ? (
                    <Alert variant="info">
                        <QrCode />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Mode Simulasi Pembayaran QRIS</AlertTitle>
                            <AlertDescription>
                                Pembayaran ini menggunakan simulator QRIS lokal Nesavent tanpa memotong saldo nyata.
                                Gunakan tombol <strong>Simulasikan Pembayaran Berhasil</strong> untuk menerbitkan
                                e-tiket.
                            </AlertDescription>
                        </div>
                    </Alert>
                ) : canAct && isDuitku ? (
                    <Alert variant="info">
                        <CreditCard />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pembayaran Online via Duitku</AlertTitle>
                            <AlertDescription>
                                Anda dapat membayar menggunakan QRIS, Virtual Account bank, atau E-Wallet melalui
                                halaman aman Duitku. Status pesanan diperbarui otomatis setelah pembayaran berhasil.
                            </AlertDescription>
                        </div>
                    </Alert>
                ) : canAct ? (
                    <Alert variant="info">
                        <QrCode />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pembayaran QRIS Aktif</AlertTitle>
                            <AlertDescription>
                                Buka aplikasi e-wallet atau m-banking yang mendukung QRIS, pindai kode di bawah ini, dan
                                selesaikan pembayaran sesuai nominal. Status pesanan diperbarui otomatis setelah
                                pembayaran terkonfirmasi.
                            </AlertDescription>
                        </div>
                    </Alert>
                ) : null}

                {order.status === 'paid' && (
                    <Alert variant="success">
                        <CheckCircle2 />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pembayaran Berhasil Dikonfirmasi</AlertTitle>
                            <AlertDescription>
                                E-tiket Anda sudah diterbitkan dan siap digunakan di halaman Tiket Saya.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {actionError && (
                    <Alert variant="destructive">
                        <AlertTriangle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pembayaran Tidak Dapat Diproses</AlertTitle>
                            <AlertDescription>{actionError}</AlertDescription>
                        </div>
                    </Alert>
                )}

                {effectiveExpired && order.status === 'pending' && (
                    <Alert variant="destructive">
                        <AlertTriangle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Batas Waktu Pembayaran Habis</AlertTitle>
                            <AlertDescription>
                                Waktu tunggu 15 menit telah berakhir. Kuota tiket akan dilepaskan kembali ke katalog.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                <div className="grid grid-cols-1 gap-6 md:grid-cols-12">
                    <Card className="md:col-span-6">
                        <CardHeader>
                            <CardTitle className="flex items-center justify-between gap-2 text-lg">
                                <span>{isDuitku ? 'Pembayaran Duitku' : 'Kode QRIS'}</span>
                                {canAct && (
                                    <Badge variant="warning" className="font-mono text-xs">
                                        <Clock className="size-3" />
                                        {mins}:{secs}
                                    </Badge>
                                )}
                            </CardTitle>
                            <CardDescription>Berlaku hingga {formatDateTimeId(order.expires_at)}</CardDescription>
                        </CardHeader>

                        <CardContent className="flex flex-col items-center gap-4">
                            {isDuitku ? (
                                <div className="flex w-full flex-col items-center gap-3 rounded-2xl border border-border bg-muted/30 p-5 text-center">
                                    <CreditCard className="size-10 text-unesa-navy" />
                                    <div className="flex flex-col gap-1">
                                        <p className="text-sm font-bold text-foreground">
                                            {canAct
                                                ? payment_url
                                                    ? 'Invoice Duitku Siap Dibayar'
                                                    : 'Tautan Pembayaran Belum Tersedia'
                                                : order.status === 'paid'
                                                  ? 'Pembayaran Selesai'
                                                  : 'Sesi Pembayaran Berakhir'}
                                        </p>
                                        <p className="text-xs text-muted-foreground">
                                            Referensi:{' '}
                                            <code className="font-mono font-semibold">
                                                {order.payment_reference ?? '-'}
                                            </code>
                                        </p>
                                    </div>
                                    {canAct && !payment_url && gateway_error && (
                                        <Alert variant="destructive" className="text-left">
                                            <AlertTriangle />
                                            <AlertDescription>{gateway_error}</AlertDescription>
                                        </Alert>
                                    )}
                                </div>
                            ) : (
                                <>
                                    <div className="rounded-2xl border border-border bg-white p-5 shadow-2xs">
                                        <QRCodeSVG
                                            value={qris_payload}
                                            size={200}
                                            level="M"
                                            includeMargin={false}
                                            className={!canAct ? 'opacity-30 grayscale' : ''}
                                        />
                                    </div>
                                    <p className="text-center text-xs text-muted-foreground">
                                        Referensi:{' '}
                                        <code className="font-mono font-semibold">
                                            {order.payment_reference ?? '-'}
                                        </code>
                                    </p>
                                </>
                            )}

                            {canAct ? (
                                <div className="flex w-full flex-col gap-2.5 pt-2">
                                    {is_simulation ? (
                                        <Button
                                            variant="gold"
                                            size="lg"
                                            disabled={processing}
                                            onClick={handleSimulatePay}
                                            className="w-full"
                                        >
                                            <CheckCircle2 data-icon="inline-start" />
                                            {processing ? 'Memproses...' : 'Simulasikan Pembayaran Berhasil'}
                                        </Button>
                                    ) : isDuitku ? (
                                        payment_url ? (
                                            <>
                                                <a
                                                    href={payment_url}
                                                    target="_blank"
                                                    rel="noopener noreferrer"
                                                    className={buttonVariants({
                                                        variant: 'gold',
                                                        size: 'lg',
                                                        className: 'w-full',
                                                    })}
                                                >
                                                    <ExternalLink data-icon="inline-start" />
                                                    Bayar Sekarang di Duitku
                                                </a>
                                                <Button
                                                    variant="outline"
                                                    disabled={processing}
                                                    onClick={handleVerifyPayment}
                                                    className="w-full"
                                                >
                                                    <RefreshCw data-icon="inline-start" />
                                                    {processing ? 'Memeriksa...' : 'Cek Status Pembayaran'}
                                                </Button>
                                                <p className="rounded-lg border border-border bg-muted/50 px-3 py-2.5 text-center text-xs text-muted-foreground">
                                                    Halaman ini memperbarui status otomatis, atau klik Cek Status
                                                    Pembayaran setelah selesai membayar di Duitku.
                                                </p>
                                            </>
                                        ) : (
                                            <Button
                                                variant="gold"
                                                size="lg"
                                                disabled={processing}
                                                onClick={() => router.reload()}
                                                className="w-full"
                                            >
                                                <RefreshCw data-icon="inline-start" />
                                                Muat Ulang Tautan Pembayaran
                                            </Button>
                                        )
                                    ) : (
                                        <p className="rounded-lg border border-border bg-muted/50 px-3 py-2.5 text-center text-xs text-muted-foreground">
                                            Menunggu konfirmasi pembayaran QRIS otomatis. Jangan tutup halaman ini
                                            hingga status berubah menjadi Lunas.
                                        </p>
                                    )}
                                    <Button
                                        variant="outline"
                                        disabled={processing}
                                        onClick={handleCancel}
                                        className="w-full text-destructive hover:text-destructive"
                                    >
                                        <XCircle data-icon="inline-start" />
                                        Batalkan Pesanan
                                    </Button>
                                </div>
                            ) : (
                                <div className="flex w-full flex-col gap-2 pt-2">
                                    {order.status === 'paid' && (
                                        <Link href="/tickets" className={buttonVariants({ size: 'lg' })}>
                                            Lihat E-Tiket Saya
                                        </Link>
                                    )}
                                    <Link
                                        href={`/events/${event.slug}`}
                                        className={buttonVariants({ variant: 'outline' })}
                                    >
                                        Kembali ke Halaman Event
                                    </Link>
                                </div>
                            )}
                        </CardContent>
                    </Card>

                    <Card className="md:col-span-6">
                        <CardHeader>
                            <CardTitle className="text-lg">Rincian Pesanan</CardTitle>
                            <CardDescription>{event.title}</CardDescription>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-4 text-sm">
                            <div className="flex items-center justify-between">
                                <span className="text-muted-foreground">Tier Tiket</span>
                                <span className="font-semibold text-foreground">{tier.name}</span>
                            </div>
                            <div className="flex items-center justify-between">
                                <span className="text-muted-foreground">Jumlah</span>
                                <span className="font-semibold text-foreground">{order.quantity} tiket</span>
                            </div>
                            <div className="flex items-center justify-between">
                                <span className="text-muted-foreground">Harga Satuan</span>
                                <span className="font-semibold text-foreground">
                                    {formatRupiah(order.unit_price_idr)}
                                </span>
                            </div>
                            {order.discount_idr > 0 && (
                                <div className="flex items-center justify-between text-emerald-700">
                                    <span>Diskon Kode Promo</span>
                                    <span className="font-semibold">- {formatRupiah(order.discount_idr)}</span>
                                </div>
                            )}
                            <Separator />
                            <div className="flex items-center justify-between text-base">
                                <span className="font-bold text-foreground">Total Bayar</span>
                                <span className="font-extrabold text-primary">{formatRupiah(order.total_idr)}</span>
                            </div>
                            <Separator />
                            <div className="flex flex-col gap-2">
                                <p className="text-xs font-bold tracking-wide text-muted-foreground uppercase">
                                    Daftar Peserta ({attendees.length})
                                </p>
                                <ul className="flex flex-col gap-2">
                                    {attendees.map((att, idx) => (
                                        <li
                                            key={idx}
                                            className="flex items-center justify-between rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs"
                                        >
                                            <span className="font-semibold text-foreground">{att.name}</span>
                                            <span className="font-mono text-muted-foreground">{att.nim ?? 'Umum'}</span>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        </CardContent>
                    </Card>
                </div>
            </div>
        </AppLayout>
    );
}
