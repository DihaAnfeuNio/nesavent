import { Link, usePage } from '@inertiajs/react';
import { AlertTriangle, CalendarPlus, CheckCircle2, Eye, QrCode, Settings2, Ticket } from '@/components/icons';
import { DomainLink } from '@/components/DomainLink';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import {
    AudienceBadge,
    CampusBadge,
    EventStatusBadge,
    OrganizerMemberRoleBadge,
    OrganizerStatusBadge,
} from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatDateTimeId } from '@/lib/format';
import type { OrganizerEventModel, OrganizerFull, OrganizerMemberRole, SharedPageProps } from '@/types/nesavent';

interface OrganizerStats {
    total_events: number;
    published_events: number;
    total_tickets_sold: number;
    total_tickets_checked_in: number;
}

export default function Dashboard({
    organizer,
    member_role,
    events,
    is_suspended,
    stats,
}: {
    organizer: OrganizerFull;
    member_role?: OrganizerMemberRole;
    events: OrganizerEventModel[];
    is_suspended: boolean;
    stats: OrganizerStats;
}) {
    const page = usePage<SharedPageProps>();
    const activeRole = member_role ?? page.props.auth?.organizer?.member_role ?? 'owner';
    const canManageEvents = activeRole === 'owner' || activeRole === 'manager';

    return (
        <DashboardLayout title={`Portal ${organizer.name}`} mode="organizer">
            <div className="flex flex-col gap-6">
                {is_suspended && (
                    <Alert variant="destructive">
                        <AlertTriangle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Akun Organizer Sedang Ditangguhkan (Mode Baca-Saja)</AlertTitle>
                            <AlertDescription>
                                Anda dapat meninjau data event dan peserta yang sudah ada, namun pembuatan event, edit
                                tiket, publikasi, dan check-in dinonaktifkan sementara oleh admin UNESA.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border bg-card p-4 shadow-2xs">
                    <div className="flex flex-wrap items-center gap-2.5">
                        <span className="text-sm font-bold text-foreground">{organizer.name}</span>
                        <OrganizerStatusBadge status={organizer.status} />
                        <OrganizerMemberRoleBadge role={activeRole} />
                        <CampusBadge campus={organizer.campus_location} />
                    </div>
                    {!is_suspended && canManageEvents && (
                        <Link href="/organizer/events/create" className={buttonVariants({ variant: 'gold' })}>
                            <CalendarPlus className="size-4" />
                            Buat Event Baru
                        </Link>
                    )}
                </div>

                <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Total Event</CardDescription>
                            <CardTitle className="text-2xl text-primary">{stats.total_events}</CardTitle>
                        </CardHeader>
                    </Card>
                    <Card>
                        <CardHeader className="pb-2">
                            <CardDescription>Sedang Tayang</CardDescription>
                            <CardTitle className="text-2xl text-emerald-700">{stats.published_events}</CardTitle>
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
                            <CardDescription>Sudah Check-in</CardDescription>
                            <CardTitle className="flex items-center gap-2 text-2xl text-foreground">
                                <CheckCircle2 className="size-5 text-emerald-600" />
                                {stats.total_tickets_checked_in}
                            </CardTitle>
                        </CardHeader>
                    </Card>
                </div>

                <Card>
                    <CardHeader>
                        <CardTitle>Daftar Event Organisasi</CardTitle>
                        <CardDescription>
                            {canManageEvents
                                ? 'Kelola tier tiket, publikasi status, dan pemindaian QR check-in peserta.'
                                : 'Lihat jadwal event aktif dan buka pemindai QR check-in di gerbang acara.'}
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        {events.length === 0 ? (
                            <div className="flex flex-col items-center gap-3 py-10 text-center">
                                <p className="text-sm text-muted-foreground">
                                    Belum ada event yang dibuat untuk {organizer.name}.
                                </p>
                                {!is_suspended && canManageEvents && (
                                    <Link href="/organizer/events/create" className={buttonVariants()}>
                                        Buat Event Pertama
                                    </Link>
                                )}
                            </div>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>Event</TableHead>
                                        <TableHead>Jadwal</TableHead>
                                        <TableHead>Status</TableHead>
                                        <TableHead>Terjual</TableHead>
                                        <TableHead className="text-right">Aksi</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {events.map((ev) => {
                                        const sold = (ev.ticket_tiers ?? []).reduce((sum, t) => sum + t.sold_count, 0);
                                        const quota = (ev.ticket_tiers ?? []).reduce((sum, t) => sum + t.quota, 0);
                                        return (
                                            <TableRow key={ev.id}>
                                                <TableCell>
                                                    <div className="flex flex-col gap-1">
                                                        <span className="font-bold text-foreground">{ev.title}</span>
                                                        <div className="flex flex-wrap gap-1.5">
                                                            <CampusBadge campus={ev.campus_location} />
                                                            <AudienceBadge audience={ev.audience_type} />
                                                        </div>
                                                    </div>
                                                </TableCell>
                                                <TableCell className="whitespace-nowrap text-xs text-muted-foreground">
                                                    {formatDateTimeId(ev.start_at)}
                                                </TableCell>
                                                <TableCell>
                                                    <EventStatusBadge status={ev.status} />
                                                </TableCell>
                                                <TableCell className="font-mono text-xs font-semibold">
                                                    {sold} / {quota}
                                                </TableCell>
                                                <TableCell className="text-right">
                                                    <div className="inline-flex flex-wrap justify-end gap-2">
                                                        <Link
                                                            href={`/organizer/events/${ev.slug}`}
                                                            className={buttonVariants({
                                                                variant: 'outline',
                                                                size: 'sm',
                                                            })}
                                                        >
                                                            <Settings2 className="size-3.5" />
                                                            {canManageEvents ? 'Kelola' : 'Detail'}
                                                        </Link>
                                                        {!is_suspended &&
                                                            (ev.status === 'published' || ev.status === 'closed') && (
                                                                <Link
                                                                    href={`/organizer/events/${ev.slug}/check-in`}
                                                                    className={buttonVariants({
                                                                        variant: 'gold',
                                                                        size: 'sm',
                                                                    })}
                                                                >
                                                                    <QrCode className="size-3.5" />
                                                                    Check-in
                                                                </Link>
                                                            )}
                                                        {ev.status === 'published' && (
                                                            <DomainLink
                                                                href={`/events/${ev.slug}`}
                                                                hostContext="dashboard"
                                                                className={buttonVariants({
                                                                    variant: 'ghost',
                                                                    size: 'sm',
                                                                })}
                                                            >
                                                                <Eye className="size-3.5" />
                                                                Publik
                                                            </DomainLink>
                                                        )}
                                                    </div>
                                                </TableCell>
                                            </TableRow>
                                        );
                                    })}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
            </div>
        </DashboardLayout>
    );
}
