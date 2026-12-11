import { Link, router, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    CheckCircle2,
    CloudOff,
    Download,
    RefreshCw,
    Search,
    Wifi,
    XCircle,
} from '@/components/icons';
import { useCallback, useEffect, useRef, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { QrCameraScanner } from '@/components/unesa/QrCameraScanner';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatDateTimeId, getCookieValue } from '@/lib/format';
import {
    loadOfflineSnapshot,
    loadPendingCheckInQueue,
    markSnapshotTicketCheckedIn,
    saveOfflineSnapshot,
    savePendingCheckInQueue,
    verifyOfflineCandidate,
} from '@/lib/offlineCheckin';
import { subscribePrivateChannel } from '@/lib/reverbClient';
import type {
    CheckInAttendeeRow,
    CheckInScanResponse,
    CheckInStats,
    OfflineCheckInSnapshot,
    OfflineSyncResultItem,
    OrganizerEventModel,
    OrganizerMemberRole,
    PendingOfflineCheckInItem,
    SharedPageProps,
    TicketCheckedInPayload,
} from '@/types/nesavent';

export default function CheckIn({
    event,
    member_role,
    stats: initialStats,
    attendees: initialAttendees,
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
    const [attendees, setAttendees] = useState<CheckInAttendeeRow[]>(initialAttendees);
    const [scanResult, setScanResult] = useState<CheckInScanResponse | null>(null);
    const [search, setSearch] = useState('');

    const [isOnline, setIsOnline] = useState<boolean>(() =>
        typeof navigator === 'undefined' ? true : navigator.onLine,
    );
    const [snapshot, setSnapshot] = useState<OfflineCheckInSnapshot | null>(() => loadOfflineSnapshot(event.id));
    const [pendingQueue, setPendingQueue] = useState<PendingOfflineCheckInItem[]>(() =>
        loadPendingCheckInQueue(event.id),
    );
    const [syncingSnapshot, setSyncingSnapshot] = useState(false);
    const [isSyncingQueue, setIsSyncingQueue] = useState(false);
    const [syncResults, setSyncResults] = useState<OfflineSyncResultItem[]>([]);
    const [syncNotice, setSyncNotice] = useState<string | null>(null);
    const syncingQueueRef = useRef(false);

    useEffect(() => {
        setStats(initialStats);
    }, [initialStats]);

    useEffect(() => {
        setAttendees(initialAttendees);
    }, [initialAttendees]);

    useEffect(() => {
        setSnapshot(loadOfflineSnapshot(event.id));
        setPendingQueue(loadPendingCheckInQueue(event.id));
    }, [event.id]);

    const refreshOfflineSnapshot = useCallback(async () => {
        if (typeof navigator !== 'undefined' && !navigator.onLine) {
            return;
        }
        setSyncingSnapshot(true);
        try {
            const res = await fetch(`/organizer/events/${event.slug}/check-in/snapshot`, {
                headers: { Accept: 'application/json' },
            });
            if (!res.ok) return;
            const data = (await res.json()) as OfflineCheckInSnapshot;
            if (data && data.event_id === event.id && Array.isArray(data.tickets)) {
                saveOfflineSnapshot(data);
                setSnapshot(data);
                setIsOnline(true);
            }
        } catch {
            // Keep previously cached snapshot intact when offline.
        } finally {
            setSyncingSnapshot(false);
        }
    }, [event.id, event.slug]);

    useEffect(() => {
        void refreshOfflineSnapshot();
    }, [refreshOfflineSnapshot]);

    useEffect(() => {
        return subscribePrivateChannel<TicketCheckedInPayload>(
            `organizer.event.${event.id}.checkin`,
            'TicketCheckedIn',
            (payload) => {
                if (payload.event_id !== event.id) return;
                setStats({
                    total_valid: payload.total_valid,
                    checked_in: payload.checked_in,
                    remaining: payload.remaining,
                });
                setAttendees((prev) =>
                    prev.map((row) =>
                        row.id === payload.ticket_id || row.ticket_code === payload.ticket_code
                            ? { ...row, checked_in_at: row.checked_in_at ?? payload.checked_in_at }
                            : row,
                    ),
                );
            },
        );
    }, [event.id]);

    const syncPendingQueue = useCallback(async () => {
        if (syncingQueueRef.current) return;
        const currentQueue = loadPendingCheckInQueue(event.id);
        if (currentQueue.length === 0) return;
        if (typeof navigator !== 'undefined' && !navigator.onLine) {
            setSyncNotice('Perangkat masih offline. Antrean akan disinkronkan saat koneksi kembali.');
            return;
        }

        syncingQueueRef.current = true;
        setIsSyncingQueue(true);
        setSyncNotice(null);

        const xsrf = getCookieValue('XSRF-TOKEN');
        let workingQueue = [...currentQueue];
        const collectedResults: OfflineSyncResultItem[] = [];
        let latestStats: CheckInStats | null = null;
        let syncedAny = false;

        try {
            for (const item of currentQueue) {
                try {
                    const res = await fetch(`/organizer/events/${event.slug}/check-in`, {
                        method: 'POST',
                        headers: {
                            'Content-Type': 'application/json',
                            Accept: 'application/json',
                            ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
                        },
                        body: JSON.stringify({
                            ...(item.qr_payload ? { qr_payload: item.qr_payload } : {}),
                            ...(item.ticket_code ? { ticket_code: item.ticket_code } : {}),
                            scanned_at: item.scanned_at,
                        }),
                    });

                    if (res.status === 429) {
                        setSyncNotice('Terlalu banyak permintaan sinkronisasi. Tunggu sebentar lalu coba lagi.');
                        break;
                    }

                    const isJson = res.headers.get('content-type')?.includes('application/json') ?? false;
                    if (!isJson || res.status === 419 || res.status >= 500) {
                        setSyncNotice(
                            res.status === 419
                                ? 'Sesi keamanan kedaluwarsa (HTTP 419). Muat ulang halaman lalu klik Sinkronkan Antrean.'
                                : `Sinkronisasi berhenti sementara (HTTP ${res.status}). Item tersisa tetap aman di antrean.`,
                        );
                        break;
                    }

                    const data = (await res.json()) as CheckInScanResponse & {
                        message?: string;
                        errors?: Record<string, string | string[]>;
                    };

                    if (res.status === 422) {
                        const firstError = data.errors
                            ? Object.values(data.errors)
                                  .flat()
                                  .find((msg) => typeof msg === 'string' && msg.trim())
                            : undefined;
                        collectedResults.push({
                            id: item.id,
                            masked_code: item.masked_code,
                            attendee_name: item.attendee_name,
                            outcome: 'invalid_signature',
                            message:
                                firstError ??
                                data.message ??
                                'Data pindaian offline tidak valid dan dilewati dari antrean.',
                            scanned_at: item.scanned_at,
                        });
                        workingQueue = workingQueue.filter((queued) => queued.id !== item.id);
                        savePendingCheckInQueue(event.id, workingQueue);
                        setPendingQueue(workingQueue);
                        setIsOnline(true);
                        continue;
                    }

                    if (!res.ok) {
                        setSyncNotice(data.message ?? 'Sinkronisasi antrean ditolak server. Periksa izin akun.');
                        break;
                    }

                    setIsOnline(true);
                    syncedAny = true;
                    latestStats = data.stats;
                    collectedResults.push({
                        id: item.id,
                        masked_code: item.masked_code,
                        attendee_name: item.attendee_name,
                        outcome: data.outcome,
                        message: data.message,
                        scanned_at: item.scanned_at,
                    });

                    workingQueue = workingQueue.filter((queued) => queued.id !== item.id);
                    savePendingCheckInQueue(event.id, workingQueue);
                    setPendingQueue(workingQueue);
                } catch {
                    setSyncNotice('Koneksi terputus saat sinkronisasi. Item tersisa tetap disimpan di antrean.');
                    break;
                }
            }
        } finally {
            syncingQueueRef.current = false;
            setIsSyncingQueue(false);
        }

        if (collectedResults.length > 0) {
            setSyncResults((prev) => [...collectedResults, ...prev].slice(0, 25));
        }
        if (latestStats) {
            setStats(latestStats);
        }
        if (syncedAny) {
            router.reload({ only: ['attendees', 'stats'] });
            void refreshOfflineSnapshot();
        }
    }, [event.id, event.slug, refreshOfflineSnapshot]);

    useEffect(() => {
        if (typeof window === 'undefined') return;

        const handleOnline = () => {
            setIsOnline(true);
            if (loadPendingCheckInQueue(event.id).length > 0) {
                void syncPendingQueue();
            } else {
                void refreshOfflineSnapshot();
            }
        };

        const handleOffline = () => {
            setIsOnline(false);
        };

        window.addEventListener('online', handleOnline);
        window.addEventListener('offline', handleOffline);
        return () => {
            window.removeEventListener('online', handleOnline);
            window.removeEventListener('offline', handleOffline);
        };
    }, [event.id, refreshOfflineSnapshot, syncPendingQueue]);

    const handleOfflineScan = async (body: { qr_payload?: string; ticket_code?: string }) => {
        const currentQueue = loadPendingCheckInQueue(event.id);
        const currentSnapshot = snapshot ?? loadOfflineSnapshot(event.id);
        const verification = await verifyOfflineCandidate(currentSnapshot, currentQueue, body);

        if (!verification.accepted) {
            setScanResult({
                outcome: verification.outcome,
                message: verification.message,
                ticket: verification.matchedTicket
                    ? {
                          id: verification.matchedTicket.ticket_id,
                          ticket_code: verification.matchedTicket.masked_code,
                          attendee_name: verification.matchedTicket.attendee_name,
                          attendee_nim: verification.matchedTicket.attendee_nim,
                          tier_name: verification.matchedTicket.tier_name,
                          checked_in_at: verification.matchedTicket.checked_in_at ?? '',
                      }
                    : null,
                stats,
            });
            return;
        }

        const scannedAt = new Date().toISOString();
        const { matchedTicket, ticketCodeHash } = verification;
        const queuedItem: PendingOfflineCheckInItem = {
            id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
            event_id: event.id,
            ticket_id: matchedTicket.ticket_id,
            ticket_code_hash: ticketCodeHash,
            masked_code: matchedTicket.masked_code,
            attendee_name: matchedTicket.attendee_name,
            tier_name: matchedTicket.tier_name,
            ...(body.qr_payload ? { qr_payload: body.qr_payload } : {}),
            ...(body.ticket_code ? { ticket_code: body.ticket_code } : {}),
            scanned_at: scannedAt,
        };

        const nextQueue = [...currentQueue, queuedItem];
        savePendingCheckInQueue(event.id, nextQueue);
        setPendingQueue(nextQueue);

        const updatedSnapshot = markSnapshotTicketCheckedIn(event.id, ticketCodeHash, scannedAt);
        if (updatedSnapshot) {
            setSnapshot(updatedSnapshot);
        }

        let nextStats = stats;
        const targetRow = attendees.find((row) => row.id === matchedTicket.ticket_id);
        if (targetRow && !targetRow.checked_in_at && targetRow.status === 'valid') {
            nextStats = {
                total_valid: stats.total_valid,
                checked_in: stats.checked_in + 1,
                remaining: Math.max(0, stats.remaining - 1),
            };
            setStats(nextStats);
            setAttendees((prev) =>
                prev.map((row) => (row.id === matchedTicket.ticket_id ? { ...row, checked_in_at: scannedAt } : row)),
            );
        }

        setScanResult({
            outcome: 'checked_in',
            message: `Check-in offline dicatat untuk ${matchedTicket.attendee_name} (${matchedTicket.masked_code}). Menunggu sinkronisasi ke server.`,
            ticket: {
                id: matchedTicket.ticket_id,
                ticket_code: matchedTicket.masked_code,
                attendee_name: matchedTicket.attendee_name,
                attendee_nim: matchedTicket.attendee_nim,
                tier_name: matchedTicket.tier_name,
                checked_in_at: scannedAt,
            },
            stats: nextStats,
        });
    };

    const sendScanRequest = async (body: { qr_payload?: string; ticket_code?: string }) => {
        if (typeof navigator !== 'undefined' && !navigator.onLine) {
            await handleOfflineScan(body);
            return;
        }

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

            setIsOnline(true);
            setScanResult(data);
            setStats(data.stats);
            router.reload({ only: ['attendees', 'stats'] });
        } catch {
            setIsOnline(false);
            await handleOfflineScan(body);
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

                <div className="flex flex-col gap-3 rounded-xl border border-border bg-card p-4 sm:flex-row sm:items-center sm:justify-between">
                    <div className="flex flex-wrap items-center gap-2">
                        {isOnline ? (
                            <Badge variant="success">
                                <Wifi className="size-3" aria-hidden="true" />
                                Terhubung Online
                            </Badge>
                        ) : (
                            <Badge variant="warning">
                                <CloudOff className="size-3" aria-hidden="true" />
                                Mode Offline Aktif
                            </Badge>
                        )}
                        {pendingQueue.length > 0 && (
                            <Badge variant="gold">Antrean Sinkronisasi: {pendingQueue.length} tiket</Badge>
                        )}
                        <span className="text-xs text-muted-foreground">
                            {snapshot
                                ? `Snapshot offline: ${snapshot.tickets.length} tiket (${formatDateTimeId(snapshot.generated_at)})`
                                : 'Snapshot offline belum dimuat.'}
                        </span>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        <Button
                            variant="outline"
                            size="sm"
                            disabled={syncingSnapshot}
                            onClick={() => void refreshOfflineSnapshot()}
                        >
                            <RefreshCw className="size-4" aria-hidden="true" />
                            {syncingSnapshot ? 'Memuat Snapshot...' : 'Perbarui Snapshot'}
                        </Button>
                        {pendingQueue.length > 0 && (
                            <Button
                                variant="gold"
                                size="sm"
                                disabled={isSyncingQueue}
                                onClick={() => void syncPendingQueue()}
                            >
                                <RefreshCw className="size-4" aria-hidden="true" />
                                {isSyncingQueue ? 'Menyinkronkan...' : `Sinkronkan Antrean (${pendingQueue.length})`}
                            </Button>
                        )}
                    </div>
                </div>

                {syncNotice && (
                    <Alert variant="warning">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Status Sinkronisasi Antrean</AlertTitle>
                            <AlertDescription>{syncNotice}</AlertDescription>
                        </div>
                    </Alert>
                )}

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

                {syncResults.length > 0 && (
                    <Card>
                        <CardHeader className="flex flex-row items-center justify-between gap-2">
                            <div>
                                <CardTitle className="text-base">Hasil Sinkronisasi Offline</CardTitle>
                                <CardDescription>
                                    Ringkasan verifikasi server untuk pindaian yang sebelumnya tertunda.
                                </CardDescription>
                            </div>
                            <Button variant="outline" size="sm" onClick={() => setSyncResults([])}>
                                Tutup Ringkasan
                            </Button>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-2">
                            {syncResults.map((item) => (
                                <div
                                    key={item.id}
                                    className="flex flex-col justify-between gap-2 rounded-lg border border-border bg-muted/30 p-3 sm:flex-row sm:items-center"
                                >
                                    <div className="flex flex-col gap-0.5">
                                        <span className="text-sm font-semibold text-foreground">
                                            {item.attendee_name}{' '}
                                            <span className="font-mono text-xs text-muted-foreground">
                                                ({item.masked_code})
                                            </span>
                                        </span>
                                        <span className="text-xs text-muted-foreground">{item.message}</span>
                                    </div>
                                    <Badge
                                        variant={
                                            item.outcome === 'checked_in'
                                                ? 'success'
                                                : item.outcome === 'already_checked_in'
                                                  ? 'warning'
                                                  : 'destructive'
                                        }
                                    >
                                        {item.outcome === 'checked_in'
                                            ? 'Berhasil Check-in'
                                            : item.outcome === 'already_checked_in'
                                              ? 'Konflik Duplikat'
                                              : 'Ditolak Server'}
                                    </Badge>
                                </div>
                            ))}
                        </CardContent>
                    </Card>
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
                            <CardDescription>Pantau status check-in peserta secara langsung.</CardDescription>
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
