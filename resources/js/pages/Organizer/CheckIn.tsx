import { Link, router, usePage } from '@inertiajs/react';
import { AlertTriangle, ArrowLeft, CheckCircle2, Download, Search, XCircle } from 'lucide-react';
import { useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { QrCameraScanner } from '@/components/unesa/QrCameraScanner';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatDateTimeId, getCookieValue } from '@/lib/format';
import type {
    CheckInAttendeeRow,
    CheckInScanResponse,
    CheckInStats,
    OrganizerEventModel,
    OrganizerMemberRole,
    SharedPageProps,
} from '@/types/nesavent';

export default function CheckIn({
    event,
    member_role,
    stats: initialStats,
    attendees,
}: {
    event: OrganizerEventModel;
    member_role?: OrganizerMemberRole;
    stats: CheckInStats;
    attendees: CheckInAttendeeRow[];
}) {
    const page = usePage<SharedPageProps>();
    const activeRole = member_role ?? page.props.auth?.organizer?.member_role;
    const canExportCsv = activeRole === 'owner' || activeRole === 'manager';
    const [stats, setStats] = useState<CheckInStats>(initialStats);
    const [scanResult, setScanResult] = useState<CheckInScanResponse | null>(null);
    const [search, setSearch] = useState('');

    const sendScanRequest = async (body: { qr_payload?: string; ticket_code?: string }) => {
        const xsrf = getCookieValue('XSRF-TOKEN');
        try {
            const res = await fetch(`/organizer/events/${event.slug}/check-in`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
                },
                body: JSON.stringify(body),
            });

            const isJson = res.headers.get('content-type')?.includes('application/json') ?? false;
            if (!isJson) {
                setScanResult({
                    outcome: 'invalid_signature',
                    message:
                        res.status === 419
                            ? 'Sesi keamanan kedaluwarsa (HTTP 419). Muat ulang halaman lalu coba kembali.'
                            : `Gagal memproses verifikasi (HTTP ${res.status}). Muat ulang halaman lalu coba kembali.`,
                    ticket: null,
                    stats,
                });
                return;
            }

            const data = (await res.json()) as CheckInScanResponse & { message?: string };
            if (!res.ok) {
                setScanResult({
                    outcome: 'invalid_signature',
                    message: data.message ?? 'Verifikasi gagal. Pastikan izin event aktif.',
                    ticket: null,
                    stats,
                });
                return;
            }

            setScanResult(data);
            setStats(data.stats);
            router.reload({ only: ['attendees', 'stats'] });
        } catch {
            setScanResult({
                outcome: 'invalid_signature',
                message: 'Gagal terhubung ke server check-in. Periksa koneksi lalu coba lagi.',
                ticket: null,
                stats,
            });
        }
    };

    const filteredAttendees = attendees.filter((row) => {
        const q = search.trim().toLowerCase();
        if (!q) return true;
        return (
            row.attendee_name.toLowerCase().includes(q) ||
            row.ticket_code.toLowerCase().includes(q) ||
            (row.attendee_nim ?? '').toLowerCase().includes(q) ||
            row.tier_name.toLowerCase().includes(q)
        );
    });

    return (
        <DashboardLayout title={`Check-in: ${event.title}`} mode="organizer">
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <Link
                        href={`/organizer/events/${event.slug}`}
                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                    >
                        <ArrowLeft className="size-4" />
                        Kembali ke Detail Event
                    </Link>

                    {canExportCsv && (
                        <a
                            href={`/organizer/events/${event.slug}/attendees/export`}
                            download={`peserta-${event.slug}.csv`}
                            className={buttonVariants({ variant: 'outline', size: 'sm' })}
                        >
                            <Download className="size-4" aria-hidden="true" />
                            Ekspor CSV Peserta
                        </a>
                    )}
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 sm:gap-4">
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Total Tiket Sah</CardDescription>
                            <CardTitle className="text-2xl text-primary">{stats.total_valid}</CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Sudah Check-in</CardDescription>
                            <CardTitle className="text-2xl text-emerald-700">{stats.checked_in}</CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Belum Hadir</CardDescription>
                            <CardTitle className="text-2xl text-foreground">{stats.remaining}</CardTitle>
                        </CardHeader>
                    </Card>
                </div>

                {scanResult && (
                    <Alert
                        variant={
                            scanResult.outcome === 'checked_in'
                                ? 'success'
                                : scanResult.outcome === 'already_checked_in'
                                  ? 'warning'
                                  : 'destructive'
                        }
                    >
                        {scanResult.outcome === 'checked_in' ? (
                            <CheckCircle2 />
                        ) : scanResult.outcome === 'already_checked_in' ? (
                            <AlertTriangle />
                        ) : (
                            <XCircle />
                        )}
                        <div className="flex flex-col gap-1">
                            <AlertTitle>
                                {scanResult.outcome === 'checked_in'
                                    ? 'Peserta Diterima (Valid)'
                                    : scanResult.outcome === 'already_checked_in'
                                      ? 'Tiket Sudah Pernah Check-in'
                                      : 'Tiket Ditolak'}
                            </AlertTitle>
                            <AlertDescription>{scanResult.message}</AlertDescription>
                            {scanResult.ticket && (
                                <p className="mt-1 text-xs font-semibold">
                                    {scanResult.ticket.attendee_name}
                                    {scanResult.ticket.attendee_nim ? ` (${scanResult.ticket.attendee_nim})` : ''} •
                                    Tier: {scanResult.ticket.tier_name}
                                </p>
                            )}
                        </div>
                    </Alert>
                )}

                <Card>
                    <CardHeader>
                        <CardTitle>Pemindai QR &amp; Kode Manual</CardTitle>
                        <CardDescription>
                            Pindai kode QR pada e-tiket peserta atau masukkan kode tiket `NSV-...` secara manual.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <QrCameraScanner
                            onSubmitQr={(payload) => sendScanRequest({ qr_payload: payload })}
                            onSubmitManual={(code) => sendScanRequest({ ticket_code: code })}
                        />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                        <div>
                            <CardTitle>Daftar Peserta ({attendees.length})</CardTitle>
                            <CardDescription>Pantau status check-in peserta secara real-time.</CardDescription>
                        </div>
                        <div className="relative w-full sm:max-w-xs">
                            <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
                            <Input
                                value={search}
                                onChange={(e) => setSearch(e.target.value)}
                                placeholder="Cari nama, NIM, atau kode..."
                                aria-label="Cari peserta check-in"
                                className="pl-9"
                            />
                        </div>
                    </CardHeader>
                    <CardContent>
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>Kode Tiket</TableHead>
                                    <TableHead>Nama Peserta</TableHead>
                                    <TableHead>Tier</TableHead>
                                    <TableHead>Status Kehadiran</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {filteredAttendees.length === 0 ? (
                                    <TableRow>
                                        <TableCell colSpan={4} className="py-8 text-center text-muted-foreground">
                                            {attendees.length === 0 ? (
                                                'Belum ada tiket yang diterbitkan untuk event ini.'
                                            ) : (
                                                <div className="flex flex-col items-center gap-2">
                                                    <span>Tidak ada peserta yang cocok dengan pencarian Anda.</span>
                                                    <Button variant="outline" size="sm" onClick={() => setSearch('')}>
                                                        Hapus Pencarian
                                                    </Button>
                                                </div>
                                            )}
                                        </TableCell>
                                    </TableRow>
                                ) : (
                                    filteredAttendees.map((row) => (
                                        <TableRow key={row.id}>
                                            <TableCell className="font-mono text-xs font-bold">
                                                {row.ticket_code}
                                            </TableCell>
                                            <TableCell>
                                                <div className="flex flex-col">
                                                    <span className="font-semibold">{row.attendee_name}</span>
                                                    {row.attendee_nim && (
                                                        <span className="font-mono text-xs text-muted-foreground">
                                                            NIM: {row.attendee_nim}
                                                        </span>
                                                    )}
                                                </div>
                                            </TableCell>
                                            <TableCell>{row.tier_name}</TableCell>
                                            <TableCell>
                                                {row.status === 'cancelled' ? (
                                                    <Badge variant="destructive">Dibatalkan</Badge>
                                                ) : row.checked_in_at ? (
                                                    <Badge variant="success">
                                                        Hadir ({formatDateTimeId(row.checked_in_at)})
                                                    </Badge>
                                                ) : (
                                                    <Badge variant="outline">Belum Hadir</Badge>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))
                                )}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>
            </div>
        </DashboardLayout>
    );
}
