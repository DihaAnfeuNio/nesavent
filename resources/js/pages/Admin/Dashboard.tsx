import { router, useForm } from '@inertiajs/react';
import { Building2, CheckCircle2, History, ShieldAlert, Ticket, TrendingUp, XCircle } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { CampusBadge, EventStatusBadge, OrganizerStatusBadge } from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { ORG_TYPE_LABELS, formatDateTimeId, formatRupiah } from '@/lib/format';
import type { AuditLogItem, OrganizerEventModel, OrganizerFull } from '@/types/nesavent';

const AUDIT_ACTION_META: Record<
    string,
    { label: string; variant: 'success' | 'destructive' | 'warning' | 'secondary' | 'default' }
> = {
    'organizer.approve': { label: 'Setujui Organizer', variant: 'success' },
    'organizer.reject': { label: 'Tolak Organizer', variant: 'destructive' },
    'organizer.suspend': { label: 'Tangguhkan Organizer', variant: 'warning' },
    'organizer.unsuspend': { label: 'Aktifkan Organizer', variant: 'default' },
    'event.cancel': { label: 'Batalkan Event', variant: 'destructive' },
    'tier.quota_update': { label: 'Ubah Kuota Tier', variant: 'secondary' },
    'organizer_team.invite': { label: 'Tambah Staf Panitia', variant: 'default' },
    'organizer_team.role_update': { label: 'Ubah Peran Staf', variant: 'secondary' },
    'organizer_team.remove': { label: 'Hapus Staf Panitia', variant: 'warning' },
};

const AUDIT_TARGET_LABELS: Record<string, string> = {
    organizer: 'Organizer',
    event: 'Event',
    ticket_tier: 'Tier Tiket',
    organizer_member: 'Anggota Tim',
};

function parseAuditMetadata(raw: string): Array<{ key: string; value: string }> {
    try {
        const parsed: unknown = JSON.parse(raw);
        if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
            return Object.entries(parsed as Record<string, unknown>).map(([key, val]) => ({
                key,
                value: typeof val === 'string' ? val : JSON.stringify(val),
            }));
        }
    } catch {
        // Fallback to raw string when metadata is not a JSON object.
    }
    return raw ? [{ key: 'info', value: raw }] : [];
}

interface AdminStats {
    total_organizers: number;
    pending_organizers: number;
    approved_organizers: number;
    suspended_organizers: number;
    total_events: number;
    published_events: number;
    total_tickets_sold: number;
    total_revenue_idr: number;
}

export default function Dashboard({
    organizers,
    events,
    stats,
    audit_logs,
}: {
    organizers: OrganizerFull[];
    events: OrganizerEventModel[];
    stats: AdminStats;
    audit_logs: AuditLogItem[];
}) {
    const [tab, setTab] = useState('organizers');
    const [rejectTarget, setRejectTarget] = useState<OrganizerFull | null>(null);

    const rejectForm = useForm({
        rejection_reason: '',
    });

    const handleApprove = (id: number) => {
        router.post(`/admin/organizers/${id}/approve`, {}, { preserveScroll: true });
    };

    const handleSuspend = (id: number) => {
        router.post(`/admin/organizers/${id}/suspend`, {}, { preserveScroll: true });
    };

    const handleUnsuspend = (id: number) => {
        router.post(`/admin/organizers/${id}/unsuspend`, {}, { preserveScroll: true });
    };

    const handleRejectSubmit = (e: FormEvent) => {
        e.preventDefault();
        if (!rejectTarget) return;
        rejectForm.post(`/admin/organizers/${rejectTarget.id}/reject`, {
            preserveScroll: true,
            onSuccess: () => {
                setRejectTarget(null);
                rejectForm.reset();
            },
        });
    };

    return (
        <DashboardLayout title="Panel Admin Platform Nesavent" mode="admin">
            <div className="flex flex-col gap-6">
                <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Pengajuan Pending</CardDescription>
                            <CardTitle className="text-2xl text-amber-700">{stats.pending_organizers}</CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Organizer Aktif</CardDescription>
                            <CardTitle className="flex items-center gap-2 text-2xl text-primary">
                                <Building2 className="size-5" />
                                {stats.approved_organizers}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Tiket Terjual</CardDescription>
                            <CardTitle className="flex items-center gap-2 text-2xl text-foreground">
                                <Ticket className="size-5 text-primary" />
                                {stats.total_tickets_sold}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Total Transaksi Lunas</CardDescription>
                            <CardTitle className="flex items-center gap-2 text-xl text-emerald-700 sm:text-2xl">
                                <TrendingUp className="size-5 shrink-0" />
                                {formatRupiah(stats.total_revenue_idr)}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                </div>

                <Tabs value={tab} onValueChange={setTab}>
                    <TabsList>
                        <TabsTrigger value="organizers">Moderasi Organizer ({organizers.length})</TabsTrigger>
                        <TabsTrigger value="events">Monitoring Event ({events.length})</TabsTrigger>
                        <TabsTrigger value="audit">
                            <History className="size-4" aria-hidden="true" />
                            Log Audit ({audit_logs.length})
                        </TabsTrigger>
                    </TabsList>

                    <TabsContent value="organizers">
                        <Card>
                            <CardHeader>
                                <CardTitle>Antrean &amp; Daftar Penyelenggara UNESA</CardTitle>
                                <CardDescription>
                                    Setujui, tolak dengan catatan revisi, atau tangguhkan akun penyelenggara event.
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>Organisasi</TableHead>
                                            <TableHead>Pengaju</TableHead>
                                            <TableHead>Status</TableHead>
                                            <TableHead className="text-right">Tindakan</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {organizers.length === 0 ? (
                                            <TableRow>
                                                <TableCell
                                                    colSpan={4}
                                                    className="py-8 text-center text-muted-foreground"
                                                >
                                                    Belum ada pengajuan atau akun organizer terdaftar.
                                                </TableCell>
                                            </TableRow>
                                        ) : (
                                            organizers.map((org) => (
                                                <TableRow key={org.id}>
                                                    <TableCell>
                                                        <div className="flex flex-col gap-1">
                                                            <span className="font-bold text-foreground">
                                                                {org.name}
                                                            </span>
                                                            <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                                                                <span>{ORG_TYPE_LABELS[org.org_type]}</span>
                                                                <CampusBadge campus={org.campus_location} />
                                                            </div>
                                                        </div>
                                                    </TableCell>
                                                    <TableCell className="text-xs">
                                                        <p className="font-semibold text-foreground">
                                                            {org.user?.name ?? '-'}
                                                        </p>
                                                        <p className="text-muted-foreground">{org.user?.email ?? ''}</p>
                                                    </TableCell>
                                                    <TableCell>
                                                        <div className="flex flex-col gap-1">
                                                            <OrganizerStatusBadge status={org.status} />
                                                            {org.rejection_reason && (
                                                                <span className="max-w-xs truncate text-[11px] text-muted-foreground">
                                                                    {org.rejection_reason}
                                                                </span>
                                                            )}
                                                        </div>
                                                    </TableCell>
                                                    <TableCell className="text-right">
                                                        <div className="inline-flex flex-wrap justify-end gap-2">
                                                            {org.status === 'pending' && (
                                                                <>
                                                                    <Button
                                                                        size="sm"
                                                                        onClick={() => handleApprove(org.id)}
                                                                    >
                                                                        <CheckCircle2 data-icon="inline-start" />
                                                                        Setujui
                                                                    </Button>
                                                                    <Button
                                                                        variant="destructive"
                                                                        size="sm"
                                                                        onClick={() => setRejectTarget(org)}
                                                                    >
                                                                        <XCircle data-icon="inline-start" />
                                                                        Tolak
                                                                    </Button>
                                                                </>
                                                            )}
                                                            {org.status === 'approved' && (
                                                                <Button
                                                                    variant="outline"
                                                                    size="sm"
                                                                    onClick={() => handleSuspend(org.id)}
                                                                    className="text-destructive hover:text-destructive"
                                                                >
                                                                    <ShieldAlert data-icon="inline-start" />
                                                                    Tangguhkan
                                                                </Button>
                                                            )}
                                                            {org.status === 'suspended' && (
                                                                <Button
                                                                    variant="secondary"
                                                                    size="sm"
                                                                    onClick={() => handleUnsuspend(org.id)}
                                                                >
                                                                    Aktifkan Lagi
                                                                </Button>
                                                            )}
                                                        </div>
                                                    </TableCell>
                                                </TableRow>
                                            ))
                                        )}
                                    </TableBody>
                                </Table>
                            </CardContent>
                        </Card>
                    </TabsContent>

                    <TabsContent value="events">
                        <Card>
                            <CardHeader>
                                <CardTitle>Seluruh Event Kampus UNESA</CardTitle>
                                <CardDescription>
                                    Ringkasan status dan penjualan seluruh event terdaftar.
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>Judul Event</TableHead>
                                            <TableHead>Penyelenggara</TableHead>
                                            <TableHead>Jadwal</TableHead>
                                            <TableHead>Status</TableHead>
                                            <TableHead>Terjual</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {events.length === 0 ? (
                                            <TableRow>
                                                <TableCell
                                                    colSpan={5}
                                                    className="py-8 text-center text-muted-foreground"
                                                >
                                                    Belum ada event yang didaftarkan oleh organizer.
                                                </TableCell>
                                            </TableRow>
                                        ) : (
                                            events.map((ev) => {
                                                const sold = (ev.ticket_tiers ?? []).reduce(
                                                    (s, t) => s + t.sold_count,
                                                    0,
                                                );
                                                const quota = (ev.ticket_tiers ?? []).reduce((s, t) => s + t.quota, 0);
                                                return (
                                                    <TableRow key={ev.id}>
                                                        <TableCell className="font-semibold">{ev.title}</TableCell>
                                                        <TableCell className="text-xs text-muted-foreground">
                                                            {ev.organizer?.name ?? '-'}
                                                        </TableCell>
                                                        <TableCell className="whitespace-nowrap text-xs text-muted-foreground">
                                                            {formatDateTimeId(ev.start_at)}
                                                        </TableCell>
                                                        <TableCell>
                                                            <EventStatusBadge status={ev.status} />
                                                        </TableCell>
                                                        <TableCell className="font-mono text-xs">
                                                            {sold} / {quota}
                                                        </TableCell>
                                                    </TableRow>
                                                );
                                            })
                                        )}
                                    </TableBody>
                                </Table>
                            </CardContent>
                        </Card>
                    </TabsContent>

                    <TabsContent value="audit">
                        <Card>
                            <CardHeader>
                                <CardTitle>Log Audit Aktivitas Kritis</CardTitle>
                                <CardDescription>
                                    Catatan permanen moderasi organizer, pembatalan event, dan perubahan kuota tier
                                    event tayang.
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>Waktu</TableHead>
                                            <TableHead>Aktor</TableHead>
                                            <TableHead>Aksi</TableHead>
                                            <TableHead>Target</TableHead>
                                            <TableHead>IP</TableHead>
                                            <TableHead>Metadata</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {audit_logs.length === 0 ? (
                                            <TableRow>
                                                <TableCell
                                                    colSpan={6}
                                                    className="py-8 text-center text-muted-foreground"
                                                >
                                                    Belum ada aktivitas audit yang tercatat.
                                                </TableCell>
                                            </TableRow>
                                        ) : (
                                            audit_logs.map((log) => {
                                                const meta = AUDIT_ACTION_META[log.action];
                                                const entries = parseAuditMetadata(log.metadata_json);
                                                return (
                                                    <TableRow key={log.id}>
                                                        <TableCell className="whitespace-nowrap text-xs text-muted-foreground">
                                                            {formatDateTimeId(log.created_at)}
                                                        </TableCell>
                                                        <TableCell className="text-xs">
                                                            <p className="font-semibold text-foreground">
                                                                {log.actor?.name ?? 'Sistem'}
                                                            </p>
                                                            <p className="text-muted-foreground">
                                                                {log.actor?.email ?? '-'}
                                                            </p>
                                                        </TableCell>
                                                        <TableCell>
                                                            <div className="flex flex-col items-start gap-1">
                                                                <Badge variant={meta?.variant ?? 'secondary'}>
                                                                    {meta?.label ?? log.action}
                                                                </Badge>
                                                                <span className="font-mono text-[11px] text-muted-foreground">
                                                                    {log.action}
                                                                </span>
                                                            </div>
                                                        </TableCell>
                                                        <TableCell className="whitespace-nowrap text-xs">
                                                            <span className="font-semibold text-foreground">
                                                                {AUDIT_TARGET_LABELS[log.target_type] ??
                                                                    log.target_type}
                                                            </span>{' '}
                                                            <span className="font-mono text-muted-foreground">
                                                                #{log.target_id}
                                                            </span>
                                                        </TableCell>
                                                        <TableCell className="whitespace-nowrap font-mono text-xs text-muted-foreground">
                                                            {log.ip_address ?? '-'}
                                                        </TableCell>
                                                        <TableCell className="max-w-xs text-xs">
                                                            {entries.length === 0 ? (
                                                                <span className="text-muted-foreground">-</span>
                                                            ) : (
                                                                <div className="flex flex-wrap gap-1.5">
                                                                    {entries.map((entry) => (
                                                                        <span
                                                                            key={entry.key}
                                                                            className="rounded-md border border-border bg-muted/50 px-1.5 py-0.5 text-[11px] text-foreground"
                                                                        >
                                                                            <span className="font-semibold text-muted-foreground">
                                                                                {entry.key}:
                                                                            </span>{' '}
                                                                            {entry.value}
                                                                        </span>
                                                                    ))}
                                                                </div>
                                                            )}
                                                        </TableCell>
                                                    </TableRow>
                                                );
                                            })
                                        )}
                                    </TableBody>
                                </Table>
                            </CardContent>
                        </Card>
                    </TabsContent>
                </Tabs>
            </div>

            <Dialog
                open={rejectTarget !== null}
                onOpenChange={(open) => !open && setRejectTarget(null)}
                variant="destructive"
            >
                <DialogHeader>
                    <DialogTitle>Tolak Pengajuan Organizer</DialogTitle>
                    <DialogDescription>
                        Berikan catatan revisi yang jelas untuk <strong>{rejectTarget?.name}</strong> agar pengaju dapat
                        memperbaikinya.
                    </DialogDescription>
                </DialogHeader>
                <form onSubmit={handleRejectSubmit} className="flex flex-col gap-4">
                    <Field invalid={Boolean(rejectForm.errors.rejection_reason)}>
                        <FieldLabel htmlFor="reject-reason">Alasan Penolakan</FieldLabel>
                        <Textarea
                            id="reject-reason"
                            required
                            value={rejectForm.data.rejection_reason}
                            onChange={(e) => rejectForm.setData('rejection_reason', e.target.value)}
                            placeholder="Contoh: Mohon cantumkan kontak penanggung jawab organisasi atau panitia."
                        />
                        <FieldError message={rejectForm.errors.rejection_reason} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button variant="outline" onClick={() => setRejectTarget(null)}>
                            Batal
                        </Button>
                        <Button type="submit" variant="destructive" disabled={rejectForm.processing}>
                            {rejectForm.processing ? 'Mengirim...' : 'Kirim Penolakan'}
                        </Button>
                    </div>
                </form>
            </Dialog>
        </DashboardLayout>
    );
}
