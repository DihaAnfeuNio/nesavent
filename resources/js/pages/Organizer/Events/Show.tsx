import { Link, router, useForm, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    Award,
    Ban,
    Banknote,
    BarChart3,
    CheckCircle2,
    Download,
    Edit3,
    Lock,
    Megaphone,
    Plus,
    QrCode,
    RotateCcw,
    Rocket,
    Save,
    Search,
    Send,
    ShieldCheck,
    Star,
    Tag,
    Trash2,
    Users,
    XCircle,
} from '@/components/icons';
import { type FormEvent, useMemo, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { AudienceBadge, CampusBadge, EventStatusBadge } from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatCompactDateTimeId, formatDateRangeId, formatRupiah, toDatetimeLocalValue } from '@/lib/format';
import type {
    CustomRegistrationField,
    EventAnalyticsProp,
    EventAnnouncementItem,
    EventFeedbackSummary,
    EventPayoutSummary,
    OrganizerAttendeeRow,
    OrganizerEventModel,
    OrganizerMemberRole,
    PayoutRequestItem,
    PendingApprovalOrderRow,
    PromoCodeModel,
    PromoDiscountType,
    RefundRequestRow,
    SharedPageProps,
    TicketTierModel,
} from '@/types/nesavent';

function formatPromoDiscount(promo: PromoCodeModel): string {
    if (promo.discount_type === 'percent') {
        return `${promo.discount_value}%`;
    }
    return formatRupiah(promo.discount_value);
}

const PAYOUT_STATUS_META: Record<
    string,
    { label: string; variant: 'warning' | 'secondary' | 'success' | 'destructive' }
> = {
    pending: { label: 'Menunggu Verifikasi', variant: 'warning' },
    approved: { label: 'Disetujui Admin', variant: 'secondary' },
    paid: { label: 'Sudah Ditransfer', variant: 'success' },
    rejected: { label: 'Ditolak', variant: 'destructive' },
};

const REFUND_STATUS_META: Record<string, { label: string; variant: 'warning' | 'success' | 'destructive' }> = {
    pending: { label: 'Menunggu Persetujuan', variant: 'warning' },
    approved: { label: 'Disetujui', variant: 'success' },
    rejected: { label: 'Ditolak', variant: 'destructive' },
};

export default function Show({
    event,
    member_role,
    is_suspended,
    announcements = [],
    analytics,
    attendee_rows = [],
    payout_requests = [],
    payout_summary,
    refund_requests = [],
    pending_approval_orders = [],
    feedback_summary,
}: {
    event: OrganizerEventModel;
    member_role?: OrganizerMemberRole;
    is_suspended: boolean;
    announcements?: EventAnnouncementItem[];
    analytics?: EventAnalyticsProp;
    attendee_rows?: OrganizerAttendeeRow[];
    payout_requests?: PayoutRequestItem[];
    payout_summary?: EventPayoutSummary;
    refund_requests?: RefundRequestRow[];
    pending_approval_orders?: PendingApprovalOrderRow[];
    feedback_summary?: EventFeedbackSummary;
}) {
    const page = usePage<SharedPageProps>();
    const pageErrors = page.props.errors ?? {};
    const activeRole = member_role ?? page.props.auth?.organizer?.member_role ?? 'owner';
    const canManageEvents = activeRole === 'owner' || activeRole === 'manager';
    const canMutate = !is_suspended && canManageEvents && event.status !== 'cancelled';

    const [cancelOpen, setCancelOpen] = useState(false);
    const [editingTier, setEditingTier] = useState<TicketTierModel | null>(null);
    const [editingPromo, setEditingPromo] = useState<PromoCodeModel | null>(null);
    const [busyPromoId, setBusyPromoId] = useState<number | null>(null);
    const [attendeeSearch, setAttendeeSearch] = useState('');
    const [rejectingRefund, setRejectingRefund] = useState<RefundRequestRow | null>(null);
    const [rejectingApproval, setRejectingApproval] = useState<PendingApprovalOrderRow | null>(null);

    const customFields: CustomRegistrationField[] = useMemo(() => {
        if (!event.custom_fields_json) return [];
        try {
            const parsed = JSON.parse(event.custom_fields_json);
            return Array.isArray(parsed) ? parsed : [];
        } catch {
            return [];
        }
    }, [event.custom_fields_json]);

    const filteredAttendees = useMemo(() => {
        const q = attendeeSearch.trim().toLowerCase();
        if (!q) return attendee_rows;
        return attendee_rows.filter(
            (row) =>
                row.attendee_name.toLowerCase().includes(q) ||
                row.ticket_code.toLowerCase().includes(q) ||
                (row.attendee_nim ?? '').toLowerCase().includes(q),
        );
    }, [attendee_rows, attendeeSearch]);

    const payoutForm = useForm({
        amount_idr: payout_summary?.available_idr ?? 0,
        bank_name: '',
        account_number: '',
        account_holder: '',
        notes: '',
    });

    const rejectRefundForm = useForm({
        review_note: '',
    });

    const rejectApprovalForm = useForm({
        approval_note: '',
    });

    const tierForm = useForm({
        name: '',
        description: '',
        price_idr: 0,
        quota: 50,
        max_per_order: 4,
        sales_start_at: '',
        sales_end_at: '',
        is_active: true,
    });

    const editTierForm = useForm({
        name: '',
        description: '',
        price_idr: 0,
        quota: 50,
        max_per_order: 4,
        sales_start_at: '',
        sales_end_at: '',
        is_active: true,
    });

    const promoForm = useForm<{
        code: string;
        discount_type: PromoDiscountType;
        discount_value: number;
        max_uses: number;
        expires_at: string;
        is_active: boolean;
    }>({
        code: '',
        discount_type: 'fixed_idr',
        discount_value: 10000,
        max_uses: 50,
        expires_at: '',
        is_active: true,
    });

    const editPromoForm = useForm({
        max_uses: 50,
        expires_at: '',
        is_active: true,
    });

    const certForm = useForm({
        certificate_enabled: event.certificate_enabled ?? false,
        certificate_title_override: event.certificate_title_override ?? '',
        require_feedback_for_certificate: event.require_feedback_for_certificate ?? false,
    });

    const announcementForm = useForm({
        subject: '',
        body: '',
    });

    const tiers = event.ticket_tiers ?? [];
    const promos = event.promo_codes ?? [];
    const ordersCount = event.orders?.length ?? 0;

    const handleCreateTier = (e: FormEvent) => {
        e.preventDefault();
        tierForm.transform((d) => ({
            ...d,
            description: d.description.trim() === '' ? null : d.description.trim(),
            price_idr: Number(d.price_idr),
            quota: Number(d.quota),
            max_per_order: Number(d.max_per_order),
            sales_start_at: d.sales_start_at.trim() === '' ? null : new Date(d.sales_start_at).toISOString(),
            sales_end_at: d.sales_end_at.trim() === '' ? null : new Date(d.sales_end_at).toISOString(),
        }));
        tierForm.post(`/organizer/events/${event.slug}/tiers`, {
            preserveScroll: true,
            onSuccess: () => tierForm.reset(),
        });
    };

    const openEditTier = (tier: TicketTierModel) => {
        setEditingTier(tier);
        editTierForm.setData({
            name: tier.name,
            description: tier.description ?? '',
            price_idr: tier.price_idr,
            quota: tier.quota,
            max_per_order: tier.max_per_order,
            sales_start_at: toDatetimeLocalValue(tier.sales_start_at),
            sales_end_at: toDatetimeLocalValue(tier.sales_end_at),
            is_active: tier.is_active,
        });
    };

    const handleUpdateTier = (e: FormEvent) => {
        e.preventDefault();
        if (!editingTier) return;
        editTierForm.transform((d) => ({
            ...d,
            description: d.description.trim() === '' ? null : d.description.trim(),
            price_idr: Number(d.price_idr),
            quota: Number(d.quota),
            max_per_order: Number(d.max_per_order),
            sales_start_at: d.sales_start_at.trim() === '' ? null : new Date(d.sales_start_at).toISOString(),
            sales_end_at: d.sales_end_at.trim() === '' ? null : new Date(d.sales_end_at).toISOString(),
        }));
        editTierForm.patch(`/organizer/events/${event.slug}/tiers/${editingTier.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditingTier(null),
        });
    };

    const handleDeleteTier = (tier: TicketTierModel) => {
        router.delete(`/organizer/events/${event.slug}/tiers/${tier.id}`, { preserveScroll: true });
    };

    const handleCreatePromo = (e: FormEvent) => {
        e.preventDefault();
        promoForm.transform((d) => ({
            ...d,
            code: d.code.trim().toUpperCase(),
            discount_value: Number(d.discount_value),
            max_uses: Number(d.max_uses),
            expires_at: d.expires_at.trim() === '' ? null : new Date(d.expires_at).toISOString(),
        }));
        promoForm.post(`/organizer/events/${event.slug}/promos`, {
            preserveScroll: true,
            onSuccess: () => promoForm.reset(),
        });
    };

    const openEditPromo = (promo: PromoCodeModel) => {
        editPromoForm.clearErrors();
        setEditingPromo(promo);
        editPromoForm.setData({
            max_uses: promo.max_uses,
            expires_at: toDatetimeLocalValue(promo.expires_at),
            is_active: promo.is_active,
        });
    };

    const handleUpdatePromo = (e: FormEvent) => {
        e.preventDefault();
        if (!editingPromo) return;
        editPromoForm.transform((d) => ({
            ...d,
            max_uses: Number(d.max_uses),
            expires_at: d.expires_at.trim() === '' ? null : new Date(d.expires_at).toISOString(),
        }));
        editPromoForm.patch(`/organizer/events/${event.slug}/promos/${editingPromo.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditingPromo(null),
        });
    };

    const handleTogglePromo = (promo: PromoCodeModel) => {
        setBusyPromoId(promo.id);
        router.patch(
            `/organizer/events/${event.slug}/promos/${promo.id}`,
            { is_active: !promo.is_active },
            {
                preserveScroll: true,
                onFinish: () => setBusyPromoId(null),
            },
        );
    };

    const handleDeletePromo = (promo: PromoCodeModel) => {
        setBusyPromoId(promo.id);
        router.delete(`/organizer/events/${event.slug}/promos/${promo.id}`, {
            preserveScroll: true,
            onFinish: () => setBusyPromoId(null),
        });
    };

    const transitionStatus = (status: 'published' | 'closed' | 'cancelled') => {
        router.post(
            `/organizer/events/${event.slug}/status`,
            { status },
            {
                preserveScroll: true,
                onSuccess: () => setCancelOpen(false),
            },
        );
    };

    const handleDestroyDraft = () => {
        router.delete(`/organizer/events/${event.slug}`);
    };

    const handleUpdateCertificateSettings = (e: FormEvent) => {
        e.preventDefault();
        const trimmedTitle = certForm.data.certificate_title_override.trim();
        certForm.transform((d) => ({
            title: event.title,
            summary: event.summary,
            description: event.description,
            category: event.category,
            campus_location: event.campus_location,
            faculty: event.faculty,
            venue_name: event.venue_name,
            audience_type: event.audience_type,
            start_at: event.start_at,
            end_at: event.end_at,
            certificate_enabled: d.certificate_enabled,
            certificate_title_override: trimmedTitle === '' ? null : trimmedTitle,
            custom_fields_json: event.custom_fields_json ?? null,
            attendee_access_url: event.attendee_access_url ?? null,
            attendee_access_label: event.attendee_access_label ?? null,
            require_feedback_for_certificate: d.require_feedback_for_certificate,
            requires_approval: event.requires_approval ?? false,
        }));
        certForm.patch(`/organizer/events/${event.slug}`, {
            preserveScroll: true,
        });
    };

    const handleSendAnnouncement = (e: FormEvent) => {
        e.preventDefault();
        announcementForm.post(`/organizer/events/${event.slug}/announcements`, {
            preserveScroll: true,
            onSuccess: () => announcementForm.reset(),
        });
    };

    const statusError = pageErrors.status || pageErrors.tier || pageErrors.quota || pageErrors.promo;

    return (
        <DashboardLayout title={event.title} mode="organizer">
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <Link href="/organizer" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                        <ArrowLeft className="size-4" aria-hidden="true" />
                        Semua Event
                    </Link>

                    <div className="flex flex-wrap items-center gap-2">
                        {canManageEvents && (
                            <a
                                href={`/organizer/events/${event.slug}/attendees/export`}
                                download={`peserta-${event.slug}.csv`}
                                className={buttonVariants({ variant: 'outline', size: 'sm' })}
                            >
                                <Download className="size-4" aria-hidden="true" />
                                Ekspor CSV Peserta
                            </a>
                        )}
                        {!is_suspended && canManageEvents && event.status !== 'cancelled' && (
                            <Link
                                href={`/organizer/events/${event.slug}/edit`}
                                className={buttonVariants({ variant: 'outline', size: 'sm' })}
                            >
                                <Edit3 className="size-4" aria-hidden="true" />
                                Edit Info Event
                            </Link>
                        )}
                        {!is_suspended && (event.status === 'published' || event.status === 'closed') && (
                            <Link
                                href={`/organizer/events/${event.slug}/check-in`}
                                className={buttonVariants({ variant: 'gold', size: 'sm' })}
                            >
                                <QrCode className="size-4" aria-hidden="true" />
                                Scanner Check-in
                            </Link>
                        )}
                    </div>
                </div>

                {!is_suspended && !canManageEvents && (
                    <Alert variant="info">
                        <QrCode aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Mode Petugas Check-in (Baca-Saja)</AlertTitle>
                            <AlertDescription>
                                Anda dapat meninjau detail acara dan membuka Scanner Check-in. Perubahan info event,
                                status publikasi, tier tiket, dan kode promo hanya dapat dilakukan oleh Ketua Panitia
                                atau Manajer Event.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {is_suspended && (
                    <Alert variant="destructive">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Akun Organizer Ditangguhkan</AlertTitle>
                            <AlertDescription>
                                Pengelolaan status, tier tiket, dan kode promo dinonaktifkan sementara dalam mode
                                baca-saja.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {statusError && (
                    <Alert variant="destructive">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Aksi Tidak Dapat Diproses</AlertTitle>
                            <AlertDescription>{statusError}</AlertDescription>
                        </div>
                    </Alert>
                )}

                <Card>
                    <CardHeader className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
                        <div>
                            <div className="mb-2 flex flex-wrap items-center gap-2">
                                <EventStatusBadge status={event.status} />
                                <CampusBadge campus={event.campus_location} />
                                <AudienceBadge audience={event.audience_type} />
                            </div>
                            <CardTitle>{event.title}</CardTitle>
                            <CardDescription className="mt-1">
                                {formatDateRangeId(event.start_at, event.end_at)} · {event.venue_name}
                            </CardDescription>
                        </div>

                        {!is_suspended && canManageEvents && (
                            <div className="flex flex-wrap gap-2">
                                {(event.status === 'draft' || event.status === 'closed') && (
                                    <Button variant="default" size="sm" onClick={() => transitionStatus('published')}>
                                        <Rocket data-icon="inline-start" aria-hidden="true" />
                                        {event.status === 'closed' ? 'Buka Kembali Penjualan' : 'Publikasikan Event'}
                                    </Button>
                                )}
                                {event.status === 'published' && (
                                    <Button variant="secondary" size="sm" onClick={() => transitionStatus('closed')}>
                                        <Lock data-icon="inline-start" aria-hidden="true" />
                                        Tutup Penjualan
                                    </Button>
                                )}
                                {(event.status === 'published' || event.status === 'closed') && (
                                    <Button variant="destructive" size="sm" onClick={() => setCancelOpen(true)}>
                                        <Ban data-icon="inline-start" aria-hidden="true" />
                                        Batalkan Event
                                    </Button>
                                )}
                                {event.status === 'draft' && ordersCount === 0 && (
                                    <Button variant="outline" size="sm" onClick={handleDestroyDraft}>
                                        <Trash2 data-icon="inline-start" aria-hidden="true" />
                                        Hapus Draf
                                    </Button>
                                )}
                            </div>
                        )}
                    </CardHeader>
                </Card>

                {analytics && (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <BarChart3 className="size-5 text-primary" aria-hidden="true" />
                                Statistik &amp; LPJ Event
                            </CardTitle>
                            <CardDescription>
                                Ringkasan penjualan tiket, pendapatan bersih, dan tingkat kehadiran check-in secara
                                langsung.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-5">
                            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs font-semibold text-muted-foreground">Tiket Terjual</p>
                                    <p className="mt-1 font-mono text-xl font-extrabold text-foreground">
                                        {analytics.total_sold} / {analytics.total_quota}
                                    </p>
                                    <p className="mt-0.5 text-xs text-muted-foreground">
                                        {analytics.total_reserved} sedang menunggu bayar
                                    </p>
                                </div>
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs font-semibold text-muted-foreground">Pendapatan Bersih</p>
                                    <p className="mt-1 text-xl font-extrabold text-primary">
                                        {formatRupiah(analytics.total_revenue_idr)}
                                    </p>
                                    <p className="mt-0.5 text-xs text-muted-foreground">
                                        {analytics.total_discount_idr > 0
                                            ? `Diskon promo: ${formatRupiah(analytics.total_discount_idr)}`
                                            : 'Tanpa potongan promo'}
                                    </p>
                                </div>
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs font-semibold text-muted-foreground">Pembeli Unik</p>
                                    <p className="mt-1 font-mono text-xl font-extrabold text-foreground">
                                        {analytics.unique_buyers}
                                    </p>
                                    <p className="mt-0.5 text-xs text-muted-foreground">Akun dengan pesanan lunas</p>
                                </div>
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs font-semibold text-muted-foreground">Tingkat Check-in</p>
                                    <p className="mt-1 font-mono text-xl font-extrabold text-emerald-700">
                                        {analytics.checkin_rate_pct}%
                                    </p>
                                    <p className="mt-0.5 text-xs text-muted-foreground">
                                        {analytics.total_checked_in} peserta sudah hadir
                                    </p>
                                </div>
                            </div>

                            {analytics.tier_breakdown.length > 0 && (
                                <div className="flex flex-col gap-2.5">
                                    <p className="text-xs font-bold tracking-wide text-muted-foreground uppercase">
                                        Performa Per Tier
                                    </p>
                                    <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                                        {analytics.tier_breakdown.map((tierRow) => {
                                            const pct =
                                                tierRow.quota > 0
                                                    ? Math.min(
                                                          100,
                                                          Math.round((tierRow.sold_count / tierRow.quota) * 100),
                                                      )
                                                    : 0;
                                            return (
                                                <div
                                                    key={tierRow.id}
                                                    className="flex flex-col gap-1.5 rounded-lg border border-border bg-card p-3"
                                                >
                                                    <div className="flex items-center justify-between gap-2 text-sm">
                                                        <span className="font-bold text-foreground">
                                                            {tierRow.name}
                                                        </span>
                                                        <span className="font-semibold text-primary">
                                                            {formatRupiah(tierRow.revenue_idr)}
                                                        </span>
                                                    </div>
                                                    <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                                                        <div
                                                            className="h-full rounded-full bg-primary transition-all"
                                                            style={{ width: `${pct}%` }}
                                                        />
                                                    </div>
                                                    <div className="flex items-center justify-between text-xs text-muted-foreground">
                                                        <span>
                                                            {tierRow.sold_count} / {tierRow.quota} terjual ({pct}%)
                                                        </span>
                                                        <span>Harga {formatRupiah(tierRow.price_idr)}</span>
                                                    </div>
                                                </div>
                                            );
                                        })}
                                    </div>
                                </div>
                            )}

                            <div className="flex flex-col gap-2.5">
                                <p className="text-xs font-bold tracking-wide text-muted-foreground uppercase">
                                    Tren Penjualan Harian (14 Hari Terakhir)
                                </p>
                                {analytics.daily_sales.length === 0 ? (
                                    <p className="text-xs text-muted-foreground">
                                        Belum ada transaksi lunas untuk ditampilkan pada grafik harian.
                                    </p>
                                ) : (
                                    (() => {
                                        const maxSold = Math.max(
                                            1,
                                            ...analytics.daily_sales.map((pt) => pt.tickets_sold),
                                        );
                                        return (
                                            <div className="flex items-end gap-2 overflow-x-auto rounded-xl border border-border bg-muted/25 p-3">
                                                {analytics.daily_sales.map((pt) => {
                                                    const barPct = Math.max(
                                                        10,
                                                        Math.round((pt.tickets_sold / maxSold) * 100),
                                                    );
                                                    return (
                                                        <div
                                                            key={pt.date_iso}
                                                            title={`${pt.date_iso}: ${pt.tickets_sold} tiket (${formatRupiah(pt.revenue_idr)})`}
                                                            className="flex min-w-11 flex-1 flex-col items-center gap-1.5"
                                                        >
                                                            <span className="font-mono text-[11px] font-bold text-foreground">
                                                                {pt.tickets_sold}
                                                            </span>
                                                            <div className="flex h-20 w-full items-end justify-center">
                                                                <div
                                                                    className="w-6 rounded-t-md bg-primary/85 transition-all"
                                                                    style={{ height: `${barPct}%` }}
                                                                />
                                                            </div>
                                                            <span className="font-mono text-[10px] text-muted-foreground">
                                                                {pt.date_iso.slice(5)}
                                                            </span>
                                                        </div>
                                                    );
                                                })}
                                            </div>
                                        );
                                    })()
                                )}
                            </div>
                        </CardContent>
                    </Card>
                )}

                <Card>
                    <CardHeader className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                        <div>
                            <CardTitle className="flex items-center gap-2">
                                <Award className="size-5 text-primary" aria-hidden="true" />
                                E-Sertifikat Partisipasi
                            </CardTitle>
                            <CardDescription>
                                Hanya peserta dengan tiket aktif yang sudah melakukan check-in yang dapat mengunduh
                                e-sertifikat PDF.
                            </CardDescription>
                        </div>
                        <Badge variant={event.certificate_enabled ? 'success' : 'outline'}>
                            {event.certificate_enabled ? 'Aktif' : 'Nonaktif'}
                        </Badge>
                    </CardHeader>
                    <CardContent>
                        {canMutate ? (
                            <form onSubmit={handleUpdateCertificateSettings} className="flex flex-col gap-4">
                                <label
                                    htmlFor="show-cert-enabled"
                                    className="flex min-h-11 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                >
                                    <input
                                        id="show-cert-enabled"
                                        type="checkbox"
                                        checked={certForm.data.certificate_enabled}
                                        onChange={(e) => certForm.setData('certificate_enabled', e.target.checked)}
                                        className="size-4 accent-primary"
                                    />
                                    <span>Aktifkan penerbitan e-sertifikat otomatis untuk peserta yang hadir</span>
                                </label>
                                <label
                                    htmlFor="show-cert-require-feedback"
                                    className="flex min-h-10 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                >
                                    <input
                                        id="show-cert-require-feedback"
                                        type="checkbox"
                                        checked={certForm.data.require_feedback_for_certificate}
                                        onChange={(e) =>
                                            certForm.setData('require_feedback_for_certificate', e.target.checked)
                                        }
                                        className="size-4 accent-primary"
                                    />
                                    <span>
                                        Wajibkan peserta mengisi rating &amp; ulasan sebelum mengunduh sertifikat
                                    </span>
                                </label>
                                <Field
                                    invalid={Boolean(
                                        certForm.errors.certificate_title_override ??
                                        pageErrors.certificate_title_override,
                                    )}
                                >
                                    <FieldLabel htmlFor="show-cert-title">
                                        Judul Khusus E-Sertifikat (Opsional)
                                    </FieldLabel>
                                    <Input
                                        id="show-cert-title"
                                        maxLength={180}
                                        value={certForm.data.certificate_title_override}
                                        onChange={(e) => certForm.setData('certificate_title_override', e.target.value)}
                                        placeholder={event.title}
                                    />
                                    <FieldDescription>
                                        Kosongkan untuk menggunakan judul event ({event.title}).
                                    </FieldDescription>
                                    <FieldError
                                        message={
                                            certForm.errors.certificate_title_override ??
                                            pageErrors.certificate_title_override
                                        }
                                    />
                                </Field>
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <Button type="submit" variant="outline" size="sm" disabled={certForm.processing}>
                                        <Save data-icon="inline-start" aria-hidden="true" />
                                        {certForm.processing ? 'Menyimpan...' : 'Simpan Pengaturan E-Sertifikat'}
                                    </Button>
                                    <span className="text-xs text-muted-foreground">
                                        {event.certificate_bg_path
                                            ? 'Latar JPEG kustom aktif.'
                                            : 'Menggunakan template default Nesavent.'}{' '}
                                        {canManageEvents && (
                                            <Link
                                                href={`/organizer/events/${event.slug}/edit`}
                                                className="font-semibold text-primary hover:underline"
                                            >
                                                Atur latar kustom
                                            </Link>
                                        )}
                                    </span>
                                </div>
                            </form>
                        ) : (
                            <div className="flex flex-col gap-1 text-sm text-muted-foreground">
                                <p>
                                    Status:{' '}
                                    <strong className="text-foreground">
                                        {event.certificate_enabled ? 'Diaktifkan' : 'Belum diaktifkan'}
                                    </strong>
                                </p>
                                {event.certificate_title_override && (
                                    <p>
                                        Judul di sertifikat:{' '}
                                        <strong className="text-foreground">{event.certificate_title_override}</strong>
                                    </p>
                                )}
                            </div>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Tier Tiket &amp; Kuota</CardTitle>
                        <CardDescription>
                            Atur kategori tiket gratis atau berbayar beserta jadwal penjualan (opsional), kuota, dan
                            batas maksimal per akun.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-6">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>Nama Tier</TableHead>
                                    <TableHead>Harga</TableHead>
                                    <TableHead>Kuota</TableHead>
                                    <TableHead>Terjual / Ditahan</TableHead>
                                    <TableHead>Status</TableHead>
                                    <TableHead className="text-right">Aksi</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {tiers.length === 0 ? (
                                    <TableRow>
                                        <TableCell colSpan={6} className="text-center text-muted-foreground">
                                            {canManageEvents
                                                ? 'Belum ada tier tiket. Tambahkan tier di bawah sebelum mempublikasikan event.'
                                                : 'Belum ada tier tiket untuk event ini.'}
                                        </TableCell>
                                    </TableRow>
                                ) : (
                                    tiers.map((tier) => (
                                        <TableRow key={tier.id}>
                                            <TableCell>
                                                <div className="flex flex-col gap-0.5">
                                                    <span className="font-bold text-foreground">{tier.name}</span>
                                                    {(tier.sales_start_at || tier.sales_end_at) && (
                                                        <span className="text-xs text-muted-foreground">
                                                            Jadwal:{' '}
                                                            {tier.sales_start_at
                                                                ? formatCompactDateTimeId(tier.sales_start_at)
                                                                : 'Segera'}{' '}
                                                            s.d.{' '}
                                                            {tier.sales_end_at
                                                                ? formatCompactDateTimeId(tier.sales_end_at)
                                                                : 'Selesai acara'}
                                                        </span>
                                                    )}
                                                </div>
                                            </TableCell>
                                            <TableCell className="font-semibold text-primary">
                                                {formatRupiah(tier.price_idr)}
                                            </TableCell>
                                            <TableCell>{tier.quota}</TableCell>
                                            <TableCell className="font-mono text-xs">
                                                {tier.sold_count} terjual / {tier.reserved_count} ditahan
                                            </TableCell>
                                            <TableCell>
                                                {tier.is_active ? (
                                                    <span className="inline-flex items-center gap-1 text-xs font-semibold text-emerald-700">
                                                        <CheckCircle2 className="size-3.5" aria-hidden="true" /> Aktif
                                                    </span>
                                                ) : (
                                                    <span className="text-xs text-muted-foreground">Nonaktif</span>
                                                )}
                                            </TableCell>
                                            <TableCell className="text-right">
                                                {canMutate && (
                                                    <div className="inline-flex gap-2">
                                                        <Button
                                                            variant="outline"
                                                            size="sm"
                                                            onClick={() => openEditTier(tier)}
                                                        >
                                                            Ubah
                                                        </Button>
                                                        {tier.sold_count === 0 && tier.reserved_count === 0 && (
                                                            <Button
                                                                variant="ghost"
                                                                size="sm"
                                                                onClick={() => handleDeleteTier(tier)}
                                                                className="text-destructive hover:text-destructive"
                                                            >
                                                                Hapus
                                                            </Button>
                                                        )}
                                                    </div>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))
                                )}
                            </TableBody>
                        </Table>

                        {canMutate && (
                            <form
                                onSubmit={handleCreateTier}
                                className="flex flex-col gap-4 rounded-xl border border-border bg-muted/40 p-4"
                            >
                                <p className="text-sm font-bold text-foreground">Tambah Tier Tiket Baru</p>
                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
                                    <Field invalid={Boolean(tierForm.errors.name)} className="sm:col-span-2">
                                        <FieldLabel htmlFor="tier-name">Nama Tier</FieldLabel>
                                        <Input
                                            id="tier-name"
                                            required
                                            value={tierForm.data.name}
                                            onChange={(e) => tierForm.setData('name', e.target.value)}
                                            placeholder="Gratis UNESA / Early Bird / VIP"
                                        />
                                        <FieldError message={tierForm.errors.name} />
                                    </Field>
                                    <Field invalid={Boolean(tierForm.errors.price_idr)}>
                                        <FieldLabel htmlFor="tier-price">Harga (Rp)</FieldLabel>
                                        <Input
                                            id="tier-price"
                                            type="number"
                                            min={0}
                                            required
                                            value={tierForm.data.price_idr}
                                            onChange={(e) => tierForm.setData('price_idr', Number(e.target.value))}
                                        />
                                        <FieldError message={tierForm.errors.price_idr} />
                                    </Field>
                                    <Field invalid={Boolean(tierForm.errors.quota)}>
                                        <FieldLabel htmlFor="tier-quota">Kuota</FieldLabel>
                                        <Input
                                            id="tier-quota"
                                            type="number"
                                            min={1}
                                            required
                                            value={tierForm.data.quota}
                                            onChange={(e) => tierForm.setData('quota', Number(e.target.value))}
                                        />
                                        <FieldError message={tierForm.errors.quota} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
                                    <Field className="sm:col-span-2">
                                        <FieldLabel htmlFor="tier-desc">Keterangan (Opsional)</FieldLabel>
                                        <Input
                                            id="tier-desc"
                                            value={tierForm.data.description}
                                            onChange={(e) => tierForm.setData('description', e.target.value)}
                                            placeholder="Termasuk sertifikat & konsumsi"
                                        />
                                    </Field>
                                    <Field invalid={Boolean(tierForm.errors.max_per_order)}>
                                        <FieldLabel htmlFor="tier-max">Maks. per Akun</FieldLabel>
                                        <Input
                                            id="tier-max"
                                            type="number"
                                            min={1}
                                            required
                                            value={tierForm.data.max_per_order}
                                            onChange={(e) => tierForm.setData('max_per_order', Number(e.target.value))}
                                        />
                                        <FieldError message={tierForm.errors.max_per_order} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(tierForm.errors.sales_start_at)}>
                                        <FieldLabel htmlFor="tier-sales-start">Mulai Penjualan (Opsional)</FieldLabel>
                                        <Input
                                            id="tier-sales-start"
                                            type="datetime-local"
                                            value={tierForm.data.sales_start_at}
                                            onChange={(e) => tierForm.setData('sales_start_at', e.target.value)}
                                        />
                                        <FieldDescription>
                                            Kosongkan jika tier langsung dibuka saat event tayang.
                                        </FieldDescription>
                                        <FieldError message={tierForm.errors.sales_start_at} />
                                    </Field>
                                    <Field invalid={Boolean(tierForm.errors.sales_end_at)}>
                                        <FieldLabel htmlFor="tier-sales-end">Akhir Penjualan (Opsional)</FieldLabel>
                                        <Input
                                            id="tier-sales-end"
                                            type="datetime-local"
                                            value={tierForm.data.sales_end_at}
                                            onChange={(e) => tierForm.setData('sales_end_at', e.target.value)}
                                        />
                                        <FieldDescription>
                                            Cocok untuk membatasi periode tiket Early Bird atau Presale.
                                        </FieldDescription>
                                        <FieldError message={tierForm.errors.sales_end_at} />
                                    </Field>
                                </div>

                                <div>
                                    <Button type="submit" variant="default" disabled={tierForm.processing}>
                                        <Plus data-icon="inline-start" aria-hidden="true" />
                                        {tierForm.processing ? 'Menambahkan...' : 'Tambah Tier Tiket'}
                                    </Button>
                                </div>
                            </form>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            <Tag className="size-5 text-primary" aria-hidden="true" />
                            Kode Voucher &amp; Promo
                        </CardTitle>
                        <CardDescription>
                            Kelola kode diskon nominal (Rp) atau persentase (%) dengan batas pemakaian otomatis untuk
                            tier berbayar.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-6">
                        {promos.length === 0 ? (
                            <div className="rounded-xl border border-dashed border-border bg-muted/30 p-6 text-center">
                                <p className="text-sm font-semibold text-foreground">
                                    Belum ada kode promo untuk event ini.
                                </p>
                                <p className="mt-1 text-xs text-muted-foreground">
                                    {canMutate
                                        ? 'Buat kode promo di bawah untuk memberikan potongan harga bagi peserta.'
                                        : 'Panitia pengelola belum menambahkan kode promo.'}
                                </p>
                            </div>
                        ) : (
                            <>
                                {/* Mobile stacked promo cards (< 640px) */}
                                <div className="flex flex-col gap-3 sm:hidden">
                                    {promos.map((promo) => {
                                        const isBusy = busyPromoId === promo.id;
                                        return (
                                            <div
                                                key={promo.id}
                                                className="flex flex-col gap-3 rounded-xl border border-border bg-background p-4"
                                            >
                                                <div className="flex items-start justify-between gap-2">
                                                    <div className="flex flex-col gap-1">
                                                        <span className="font-mono text-sm font-bold text-foreground">
                                                            {promo.code}
                                                        </span>
                                                        <span className="text-sm font-semibold text-primary">
                                                            Potongan {formatPromoDiscount(promo)}
                                                        </span>
                                                    </div>
                                                    <Badge variant={promo.is_active ? 'success' : 'outline'}>
                                                        {promo.is_active ? 'Aktif' : 'Nonaktif'}
                                                    </Badge>
                                                </div>
                                                <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                                                    <span className="font-mono">
                                                        Terpakai {promo.used_count} / {promo.max_uses}
                                                    </span>
                                                    <span>
                                                        {promo.expires_at
                                                            ? `Hingga ${formatCompactDateTimeId(promo.expires_at)}`
                                                            : 'Tanpa batas waktu'}
                                                    </span>
                                                </div>
                                                {canMutate && (
                                                    <div className="flex flex-col gap-2 border-t border-border pt-3">
                                                        <div className="grid grid-cols-2 gap-2">
                                                            <Button
                                                                variant="outline"
                                                                className="h-11"
                                                                disabled={isBusy}
                                                                onClick={() => handleTogglePromo(promo)}
                                                            >
                                                                {promo.is_active ? 'Nonaktifkan' : 'Aktifkan'}
                                                            </Button>
                                                            <Button
                                                                variant="outline"
                                                                className="h-11"
                                                                disabled={isBusy}
                                                                onClick={() => openEditPromo(promo)}
                                                            >
                                                                Ubah
                                                            </Button>
                                                        </div>
                                                        {promo.used_count === 0 && (
                                                            <Button
                                                                variant="ghost"
                                                                className="h-11 text-destructive hover:text-destructive"
                                                                disabled={isBusy}
                                                                onClick={() => handleDeletePromo(promo)}
                                                            >
                                                                <Trash2 data-icon="inline-start" aria-hidden="true" />
                                                                Hapus Kode Promo
                                                            </Button>
                                                        )}
                                                    </div>
                                                )}
                                            </div>
                                        );
                                    })}
                                </div>

                                {/* Tablet & desktop promo table (>= 640px) */}
                                <div className="hidden sm:block">
                                    <Table>
                                        <TableHeader>
                                            <TableRow>
                                                <TableHead>Kode</TableHead>
                                                <TableHead>Potongan</TableHead>
                                                <TableHead>Kuota Terpakai</TableHead>
                                                <TableHead>Kedaluwarsa</TableHead>
                                                <TableHead>Status</TableHead>
                                                <TableHead className="text-right">Aksi</TableHead>
                                            </TableRow>
                                        </TableHeader>
                                        <TableBody>
                                            {promos.map((promo) => {
                                                const isBusy = busyPromoId === promo.id;
                                                return (
                                                    <TableRow key={promo.id}>
                                                        <TableCell className="font-mono font-bold text-foreground">
                                                            {promo.code}
                                                        </TableCell>
                                                        <TableCell className="font-semibold text-primary">
                                                            {formatPromoDiscount(promo)}
                                                        </TableCell>
                                                        <TableCell className="font-mono text-xs">
                                                            {promo.used_count} / {promo.max_uses}
                                                        </TableCell>
                                                        <TableCell className="text-xs text-muted-foreground">
                                                            {promo.expires_at
                                                                ? formatCompactDateTimeId(promo.expires_at)
                                                                : 'Tanpa batas waktu'}
                                                        </TableCell>
                                                        <TableCell>
                                                            <Badge variant={promo.is_active ? 'success' : 'outline'}>
                                                                {promo.is_active ? 'Aktif' : 'Nonaktif'}
                                                            </Badge>
                                                        </TableCell>
                                                        <TableCell className="text-right">
                                                            {canMutate && (
                                                                <div className="inline-flex gap-2">
                                                                    <Button
                                                                        variant="outline"
                                                                        size="sm"
                                                                        disabled={isBusy}
                                                                        onClick={() => handleTogglePromo(promo)}
                                                                    >
                                                                        {promo.is_active ? 'Nonaktifkan' : 'Aktifkan'}
                                                                    </Button>
                                                                    <Button
                                                                        variant="outline"
                                                                        size="sm"
                                                                        disabled={isBusy}
                                                                        onClick={() => openEditPromo(promo)}
                                                                    >
                                                                        Ubah
                                                                    </Button>
                                                                    {promo.used_count === 0 && (
                                                                        <Button
                                                                            variant="ghost"
                                                                            size="sm"
                                                                            disabled={isBusy}
                                                                            onClick={() => handleDeletePromo(promo)}
                                                                            className="text-destructive hover:text-destructive"
                                                                        >
                                                                            Hapus
                                                                        </Button>
                                                                    )}
                                                                </div>
                                                            )}
                                                        </TableCell>
                                                    </TableRow>
                                                );
                                            })}
                                        </TableBody>
                                    </Table>
                                </div>
                            </>
                        )}

                        {canMutate && (
                            <form
                                onSubmit={handleCreatePromo}
                                className="flex flex-col gap-4 rounded-xl border border-border bg-muted/40 p-4"
                            >
                                <p className="text-sm font-bold text-foreground">Buat Kode Promo Baru</p>
                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
                                    <Field invalid={Boolean(promoForm.errors.code)}>
                                        <FieldLabel htmlFor="promo-code">Kode Promo</FieldLabel>
                                        <Input
                                            id="promo-code"
                                            required
                                            value={promoForm.data.code}
                                            onChange={(e) => promoForm.setData('code', e.target.value.toUpperCase())}
                                            placeholder="EARLYBIRD25"
                                            className="font-mono uppercase"
                                            maxLength={40}
                                        />
                                        <FieldError message={promoForm.errors.code} />
                                    </Field>
                                    <Field invalid={Boolean(promoForm.errors.discount_type)}>
                                        <FieldLabel htmlFor="promo-type">Tipe Potongan</FieldLabel>
                                        <Select
                                            id="promo-type"
                                            value={promoForm.data.discount_type}
                                            onChange={(e) =>
                                                promoForm.setData('discount_type', e.target.value as PromoDiscountType)
                                            }
                                        >
                                            <option value="fixed_idr">Potongan Nominal (Rp)</option>
                                            <option value="percent">Persentase (%)</option>
                                        </Select>
                                        <FieldError message={promoForm.errors.discount_type} />
                                    </Field>
                                    <Field invalid={Boolean(promoForm.errors.discount_value)}>
                                        <FieldLabel htmlFor="promo-value">
                                            {promoForm.data.discount_type === 'percent'
                                                ? 'Persentase (1-100%)'
                                                : 'Nominal Potongan (Rp)'}
                                        </FieldLabel>
                                        <Input
                                            id="promo-value"
                                            type="number"
                                            min={1}
                                            max={promoForm.data.discount_type === 'percent' ? 100 : undefined}
                                            required
                                            value={promoForm.data.discount_value}
                                            onChange={(e) =>
                                                promoForm.setData('discount_value', Number(e.target.value))
                                            }
                                        />
                                        <FieldError message={promoForm.errors.discount_value} />
                                    </Field>
                                    <Field invalid={Boolean(promoForm.errors.max_uses)}>
                                        <FieldLabel htmlFor="promo-max-uses">Batas Pemakaian</FieldLabel>
                                        <Input
                                            id="promo-max-uses"
                                            type="number"
                                            min={1}
                                            required
                                            value={promoForm.data.max_uses}
                                            onChange={(e) => promoForm.setData('max_uses', Number(e.target.value))}
                                        />
                                        <FieldError message={promoForm.errors.max_uses} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(promoForm.errors.expires_at)}>
                                        <FieldLabel htmlFor="promo-expires-at">Berlaku Hingga (Opsional)</FieldLabel>
                                        <Input
                                            id="promo-expires-at"
                                            type="datetime-local"
                                            value={promoForm.data.expires_at}
                                            onChange={(e) => promoForm.setData('expires_at', e.target.value)}
                                        />
                                        <FieldDescription>
                                            Kosongkan jika kode promo berlaku selama kuota masih tersedia.
                                        </FieldDescription>
                                        <FieldError message={promoForm.errors.expires_at} />
                                    </Field>
                                </div>

                                <div>
                                    <Button type="submit" variant="gold" disabled={promoForm.processing}>
                                        <Plus data-icon="inline-start" aria-hidden="true" />
                                        {promoForm.processing ? 'Menyimpan...' : 'Tambah Kode Promo'}
                                    </Button>
                                </div>
                            </form>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            <Megaphone className="size-5 text-primary" aria-hidden="true" />
                            Pengumuman Peserta
                        </CardTitle>
                        <CardDescription>
                            Kirim pembaruan acara lewat email ke seluruh pemegang tiket aktif (batas 5 siaran per
                            menit).
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-5">
                        {canMutate && (
                            <form
                                onSubmit={handleSendAnnouncement}
                                className="flex flex-col gap-4 rounded-xl border border-border bg-muted/40 p-4"
                            >
                                <Field invalid={Boolean(announcementForm.errors.subject)}>
                                    <FieldLabel htmlFor="ann-subject">Judul Pengumuman</FieldLabel>
                                    <Input
                                        id="ann-subject"
                                        required
                                        minLength={3}
                                        maxLength={150}
                                        value={announcementForm.data.subject}
                                        onChange={(e) => announcementForm.setData('subject', e.target.value)}
                                        placeholder="Contoh: Perubahan Lokasi Registrasi Ulang"
                                    />
                                    <FieldError message={announcementForm.errors.subject} />
                                </Field>

                                <Field invalid={Boolean(announcementForm.errors.body)}>
                                    <FieldLabel htmlFor="ann-body">Isi Pengumuman</FieldLabel>
                                    <Textarea
                                        id="ann-body"
                                        required
                                        minLength={5}
                                        maxLength={5000}
                                        rows={4}
                                        value={announcementForm.data.body}
                                        onChange={(e) => announcementForm.setData('body', e.target.value)}
                                        placeholder="Tulis informasi penting untuk seluruh peserta..."
                                    />
                                    <FieldError message={announcementForm.errors.body} />
                                </Field>

                                <div>
                                    <Button type="submit" variant="gold" disabled={announcementForm.processing}>
                                        <Send data-icon="inline-start" aria-hidden="true" />
                                        {announcementForm.processing
                                            ? 'Mengirim Siaran...'
                                            : 'Kirim Pengumuman ke Peserta'}
                                    </Button>
                                </div>
                            </form>
                        )}

                        {announcements.length === 0 ? (
                            <p className="text-sm text-muted-foreground">
                                Belum ada pengumuman yang dikirim untuk event ini.
                            </p>
                        ) : (
                            <div className="flex flex-col gap-3">
                                {announcements.map((item) => (
                                    <div
                                        key={item.id}
                                        className="flex flex-col gap-1.5 rounded-xl border border-border bg-card p-3.5"
                                    >
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <p className="text-sm font-bold text-foreground">{item.subject}</p>
                                            <Badge variant="outline">{item.recipient_count} penerima</Badge>
                                        </div>
                                        <p className="whitespace-pre-line text-xs leading-relaxed text-muted-foreground">
                                            {item.body}
                                        </p>
                                        <p className="text-[11px] text-muted-foreground">
                                            Dikirim {formatCompactDateTimeId(item.sent_at ?? item.created_at)}
                                        </p>
                                    </div>
                                ))}
                            </div>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                        <div>
                            <CardTitle className="flex items-center gap-2">
                                <Users className="size-5 text-primary" aria-hidden="true" />
                                Daftar Peserta &amp; Jawaban Kustom ({attendee_rows.length})
                            </CardTitle>
                            <CardDescription>
                                Pantau seluruh peserta terdaftar beserta status check-in dan jawaban pertanyaan kustom
                                saat checkout.
                            </CardDescription>
                        </div>
                        <div className="relative w-full sm:w-64">
                            <Search
                                className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                                aria-hidden="true"
                            />
                            <Input
                                value={attendeeSearch}
                                onChange={(e) => setAttendeeSearch(e.target.value)}
                                placeholder="Cari nama, kode, NIM..."
                                className="pl-9"
                                aria-label="Cari peserta"
                            />
                        </div>
                    </CardHeader>
                    <CardContent>
                        {filteredAttendees.length === 0 ? (
                            <p className="text-sm text-muted-foreground">
                                {attendee_rows.length === 0
                                    ? 'Belum ada peserta terdaftar untuk event ini.'
                                    : 'Tidak ada peserta yang cocok dengan kata kunci pencarian.'}
                            </p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>Kode Tiket</TableHead>
                                        <TableHead>Peserta</TableHead>
                                        <TableHead>Tier</TableHead>
                                        <TableHead>Status</TableHead>
                                        {customFields.length > 0 && <TableHead>Jawaban Tambahan</TableHead>}
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {filteredAttendees.map((row) => (
                                        <TableRow key={row.id}>
                                            <TableCell className="font-mono text-xs font-bold">
                                                {row.ticket_code}
                                            </TableCell>
                                            <TableCell className="text-xs">
                                                <p className="font-semibold text-foreground">{row.attendee_name}</p>
                                                <p className="text-muted-foreground">
                                                    {row.attendee_nim ? `NIM: ${row.attendee_nim}` : 'Umum / Tanpa NIM'}
                                                </p>
                                            </TableCell>
                                            <TableCell className="text-xs">{row.tier_name}</TableCell>
                                            <TableCell className="text-xs">
                                                {row.status === 'cancelled' ? (
                                                    <Badge variant="destructive">Dibatalkan</Badge>
                                                ) : row.checked_in_at ? (
                                                    <Badge variant="success">
                                                        Hadir ({formatCompactDateTimeId(row.checked_in_at)})
                                                    </Badge>
                                                ) : (
                                                    <Badge variant="outline">Belum Check-in</Badge>
                                                )}
                                            </TableCell>
                                            {customFields.length > 0 && (
                                                <TableCell className="text-xs">
                                                    <div className="flex flex-col gap-1">
                                                        {customFields.map((cf) => (
                                                            <div key={cf.key}>
                                                                <span className="font-semibold text-muted-foreground">
                                                                    {cf.label}:
                                                                </span>{' '}
                                                                <span className="text-foreground">
                                                                    {row.custom_answers[cf.key] || '-'}
                                                                </span>
                                                            </div>
                                                        ))}
                                                    </div>
                                                </TableCell>
                                            )}
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>

                {canManageEvents && (event.requires_approval || pending_approval_orders.length > 0) && (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <ShieldCheck className="size-5 text-primary" aria-hidden="true" />
                                Persetujuan Pendaftaran Peserta ({pending_approval_orders.length})
                            </CardTitle>
                            <CardDescription>
                                Tinju pendaftaran baru sebelum peserta melanjutkan pembayaran atau menerima e-tiket.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            {pending_approval_orders.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    Tidak ada pengajuan pendaftaran yang menunggu persetujuan panitia saat ini.
                                </p>
                            ) : (
                                <div className="flex flex-col gap-3">
                                    {pending_approval_orders.map((ord) => (
                                        <div
                                            key={ord.id}
                                            className="flex flex-col gap-2 rounded-xl border border-border bg-card p-4"
                                        >
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                <div>
                                                    <span className="font-mono text-xs font-bold text-primary">
                                                        {ord.order_code}
                                                    </span>
                                                    <p className="text-sm font-bold text-foreground">
                                                        {ord.buyer_name} ({ord.buyer_email})
                                                    </p>
                                                    <p className="text-xs text-muted-foreground">
                                                        {ord.tier_name} · {ord.quantity} tiket ·{' '}
                                                        {formatRupiah(ord.total_idr)} · Diajukan{' '}
                                                        {formatCompactDateTimeId(ord.created_at)}
                                                    </p>
                                                </div>
                                                <Badge variant="warning">Menunggu Persetujuan</Badge>
                                            </div>
                                            {ord.attendees.length > 0 && (
                                                <div className="rounded-lg bg-muted/40 px-3 py-2 text-xs text-foreground">
                                                    <strong>Peserta:</strong>{' '}
                                                    {ord.attendees
                                                        .map((a) => (a.nim ? `${a.name} (${a.nim})` : a.name))
                                                        .join(', ')}
                                                </div>
                                            )}
                                            {canMutate && (
                                                <div className="flex flex-wrap gap-2 pt-1">
                                                    <Button
                                                        type="button"
                                                        size="sm"
                                                        onClick={() =>
                                                            router.post(
                                                                `/organizer/events/${event.slug}/registrations/${ord.order_code}/approve`,
                                                                {},
                                                                { preserveScroll: true },
                                                            )
                                                        }
                                                    >
                                                        <CheckCircle2 data-icon="inline-start" aria-hidden="true" />
                                                        Setujui Pendaftaran
                                                    </Button>
                                                    <Button
                                                        type="button"
                                                        variant="outline"
                                                        size="sm"
                                                        className="text-destructive hover:text-destructive"
                                                        onClick={() => {
                                                            rejectApprovalForm.reset();
                                                            setRejectingApproval(ord);
                                                        }}
                                                    >
                                                        <XCircle data-icon="inline-start" aria-hidden="true" />
                                                        Tolak
                                                    </Button>
                                                </div>
                                            )}
                                        </div>
                                    ))}
                                </div>
                            )}
                        </CardContent>
                    </Card>
                )}

                {canManageEvents && feedback_summary && (
                    <Card>
                        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3">
                            <div>
                                <CardTitle className="flex items-center gap-2">
                                    <Star className="size-5 fill-current text-amber-500" aria-hidden="true" />
                                    Ringkasan Ulasan &amp; Rating Peserta ({feedback_summary.total_count})
                                </CardTitle>
                                <CardDescription>
                                    Rata-rata rating:{' '}
                                    <strong className="text-foreground">
                                        {feedback_summary.total_count > 0
                                            ? `${feedback_summary.average_rating.toFixed(1)} / 5.0`
                                            : 'Belum ada ulasan'}
                                    </strong>
                                </CardDescription>
                            </div>
                            {feedback_summary.total_count > 0 && (
                                <a
                                    href={`/organizer/events/${event.slug}/feedbacks/export`}
                                    download={`ulasan-${event.slug}.csv`}
                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    <Download data-icon="inline-start" aria-hidden="true" />
                                    Unduh Ulasan (CSV)
                                </a>
                            )}
                        </CardHeader>
                        <CardContent>
                            {feedback_summary.items.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    Ulasan peserta yang sudah check-in akan tampil di sini.
                                </p>
                            ) : (
                                <div className="flex flex-col gap-3">
                                    {feedback_summary.items.map((fb) => (
                                        <div
                                            key={fb.id}
                                            className="flex flex-col gap-1.5 rounded-xl border border-border bg-card p-3.5"
                                        >
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                <p className="text-sm font-bold text-foreground">
                                                    {fb.attendee_name}{' '}
                                                    <span className="font-mono text-xs font-normal text-muted-foreground">
                                                        ({fb.ticket_code})
                                                    </span>
                                                </p>
                                                <Badge variant="secondary">{fb.rating} / 5 Bintang</Badge>
                                            </div>
                                            {fb.comment && <p className="text-xs text-foreground">{fb.comment}</p>}
                                            <p className="text-[11px] text-muted-foreground">
                                                Dikirim {formatCompactDateTimeId(fb.created_at)}
                                            </p>
                                        </div>
                                    ))}
                                </div>
                            )}
                        </CardContent>
                    </Card>
                )}

                {canManageEvents && (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <RotateCcw className="size-5 text-primary" aria-hidden="true" />
                                Permintaan Refund Peserta ({refund_requests.length})
                            </CardTitle>
                            <CardDescription>
                                Tinjau permohonan pembatalan pesanan berbayar dari pembeli sebelum acara berlangsung.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            {refund_requests.length === 0 ? (
                                <p className="text-sm text-muted-foreground">
                                    Belum ada pengajuan refund untuk event ini.
                                </p>
                            ) : (
                                <div className="flex flex-col gap-3">
                                    {refund_requests.map((rr) => {
                                        const meta = REFUND_STATUS_META[rr.status];
                                        return (
                                            <div
                                                key={rr.id}
                                                className="flex flex-col gap-2 rounded-xl border border-border bg-card p-4"
                                            >
                                                <div className="flex flex-wrap items-center justify-between gap-2">
                                                    <div>
                                                        <span className="font-mono text-xs font-bold text-primary">
                                                            {rr.order_code}
                                                        </span>
                                                        <p className="text-sm font-bold text-foreground">
                                                            {rr.buyer_name} ({rr.buyer_email})
                                                        </p>
                                                    </div>
                                                    <div className="flex items-center gap-2">
                                                        <span className="font-bold text-foreground">
                                                            {formatRupiah(rr.amount_idr)}
                                                        </span>
                                                        <Badge variant={meta?.variant ?? 'outline'}>
                                                            {meta?.label ?? rr.status}
                                                        </Badge>
                                                    </div>
                                                </div>
                                                <p className="text-xs text-muted-foreground">
                                                    <strong>Rekening tujuan:</strong> {rr.bank_destination}
                                                </p>
                                                <p className="text-xs text-foreground">
                                                    <strong>Alasan:</strong> {rr.reason}
                                                </p>
                                                {rr.review_note && (
                                                    <p className="text-xs text-muted-foreground">
                                                        <strong>Catatan panitia:</strong> {rr.review_note}
                                                    </p>
                                                )}
                                                {canMutate && rr.status === 'pending' && (
                                                    <div className="flex flex-wrap gap-2 pt-1">
                                                        <Button
                                                            type="button"
                                                            size="sm"
                                                            onClick={() =>
                                                                router.post(
                                                                    `/organizer/events/${event.slug}/refunds/${rr.id}/approve`,
                                                                    {},
                                                                    { preserveScroll: true },
                                                                )
                                                            }
                                                        >
                                                            Setujui Refund &amp; Batalkan Tiket
                                                        </Button>
                                                        <Button
                                                            type="button"
                                                            variant="outline"
                                                            size="sm"
                                                            className="text-destructive hover:text-destructive"
                                                            onClick={() => {
                                                                rejectRefundForm.reset();
                                                                setRejectingRefund(rr);
                                                            }}
                                                        >
                                                            Tolak Refund
                                                        </Button>
                                                    </div>
                                                )}
                                            </div>
                                        );
                                    })}
                                </div>
                            )}
                        </CardContent>
                    </Card>
                )}

                {canManageEvents && payout_summary && (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <Banknote className="size-5 text-primary" aria-hidden="true" />
                                Pencairan Dana Penjualan (Payout)
                            </CardTitle>
                            <CardDescription>
                                Ajukan pencairan dana dari pesanan lunas ke rekening bendahara organisasi Anda.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-5">
                            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs text-muted-foreground">Total Lunas</p>
                                    <p className="mt-1 text-lg font-extrabold text-foreground">
                                        {formatRupiah(payout_summary.paid_revenue_idr)}
                                    </p>
                                </div>
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs text-muted-foreground">Sudah / Sedang Dicairkan</p>
                                    <p className="mt-1 text-lg font-extrabold text-foreground">
                                        {formatRupiah(payout_summary.committed_payout_idr)}
                                    </p>
                                </div>
                                <div className="rounded-xl border border-border bg-muted/35 p-3.5">
                                    <p className="text-xs text-muted-foreground">Tertahan Refund Pending</p>
                                    <p className="mt-1 text-lg font-extrabold text-amber-700">
                                        {formatRupiah(payout_summary.pending_refund_idr)}
                                    </p>
                                </div>
                                <div className="rounded-xl border border-emerald-200 bg-emerald-50/60 p-3.5">
                                    <p className="text-xs font-semibold text-emerald-800">Saldo Siap Cair</p>
                                    <p className="mt-1 text-lg font-extrabold text-emerald-700">
                                        {formatRupiah(payout_summary.available_idr)}
                                    </p>
                                </div>
                            </div>

                            {canMutate && payout_summary.available_idr > 0 && (
                                <form
                                    onSubmit={(e) => {
                                        e.preventDefault();
                                        payoutForm.transform((d) => ({
                                            ...d,
                                            amount_idr: Number(d.amount_idr),
                                            notes: d.notes.trim() === '' ? null : d.notes.trim(),
                                        }));
                                        payoutForm.post(`/organizer/events/${event.slug}/payouts`, {
                                            preserveScroll: true,
                                            onSuccess: () => payoutForm.reset(),
                                        });
                                    }}
                                    className="flex flex-col gap-4 rounded-xl border border-border bg-muted/40 p-4"
                                >
                                    <p className="text-sm font-bold text-foreground">Ajukan Pencairan Dana</p>
                                    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                        <Field invalid={Boolean(payoutForm.errors.amount_idr)}>
                                            <FieldLabel htmlFor="payout-amount">Nominal (Rp)</FieldLabel>
                                            <Input
                                                id="payout-amount"
                                                type="number"
                                                min={1}
                                                max={payout_summary.available_idr}
                                                required
                                                value={payoutForm.data.amount_idr}
                                                onChange={(e) =>
                                                    payoutForm.setData('amount_idr', Number(e.target.value))
                                                }
                                            />
                                            <FieldError message={payoutForm.errors.amount_idr} />
                                        </Field>
                                        <Field invalid={Boolean(payoutForm.errors.bank_name)}>
                                            <FieldLabel htmlFor="payout-bank">Nama Bank / E-Wallet</FieldLabel>
                                            <Input
                                                id="payout-bank"
                                                required
                                                value={payoutForm.data.bank_name}
                                                onChange={(e) => payoutForm.setData('bank_name', e.target.value)}
                                                placeholder="Contoh: Bank Jatim / BRI / BCA"
                                            />
                                            <FieldError message={payoutForm.errors.bank_name} />
                                        </Field>
                                        <Field invalid={Boolean(payoutForm.errors.account_number)}>
                                            <FieldLabel htmlFor="payout-acc-num">Nomor Rekening</FieldLabel>
                                            <Input
                                                id="payout-acc-num"
                                                required
                                                value={payoutForm.data.account_number}
                                                onChange={(e) => payoutForm.setData('account_number', e.target.value)}
                                                placeholder="Nomor rekening organisasi/bendahara"
                                            />
                                            <FieldError message={payoutForm.errors.account_number} />
                                        </Field>
                                        <Field invalid={Boolean(payoutForm.errors.account_holder)}>
                                            <FieldLabel htmlFor="payout-holder">Nama Pemilik Rekening</FieldLabel>
                                            <Input
                                                id="payout-holder"
                                                required
                                                value={payoutForm.data.account_holder}
                                                onChange={(e) => payoutForm.setData('account_holder', e.target.value)}
                                                placeholder="Atas nama di buku tabungan"
                                            />
                                            <FieldError message={payoutForm.errors.account_holder} />
                                        </Field>
                                    </div>
                                    <Field invalid={Boolean(payoutForm.errors.notes)}>
                                        <FieldLabel htmlFor="payout-notes">Catatan (Opsional)</FieldLabel>
                                        <Input
                                            id="payout-notes"
                                            value={payoutForm.data.notes}
                                            onChange={(e) => payoutForm.setData('notes', e.target.value)}
                                            placeholder="Keterangan tambahan untuk admin"
                                        />
                                        <FieldError message={payoutForm.errors.notes} />
                                    </Field>
                                    <div>
                                        <Button type="submit" variant="gold" disabled={payoutForm.processing}>
                                            <Banknote data-icon="inline-start" aria-hidden="true" />
                                            {payoutForm.processing ? 'Mengirim Pengajuan...' : 'Ajukan Pencairan Dana'}
                                        </Button>
                                    </div>
                                </form>
                            )}

                            {payout_requests.length > 0 && (
                                <div className="flex flex-col gap-2.5">
                                    <p className="text-xs font-bold tracking-wide text-muted-foreground uppercase">
                                        Riwayat Pengajuan Pencairan
                                    </p>
                                    {payout_requests.map((pr) => {
                                        const meta = PAYOUT_STATUS_META[pr.status];
                                        return (
                                            <div
                                                key={pr.id}
                                                className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-card p-3.5 text-xs"
                                            >
                                                <div>
                                                    <p className="font-bold text-foreground">
                                                        {formatRupiah(pr.net_amount_idr)} · {pr.bank_name}{' '}
                                                        {pr.account_number} (a.n. {pr.account_holder})
                                                    </p>
                                                    <p className="text-muted-foreground">
                                                        Diajukan {formatCompactDateTimeId(pr.created_at)}
                                                        {pr.transfer_reference
                                                            ? ` · Ref transfer: ${pr.transfer_reference}`
                                                            : ''}
                                                        {pr.admin_note ? ` · Catatan: ${pr.admin_note}` : ''}
                                                    </p>
                                                </div>
                                                <Badge variant={meta?.variant ?? 'outline'}>
                                                    {meta?.label ?? pr.status}
                                                </Badge>
                                            </div>
                                        );
                                    })}
                                </div>
                            )}
                        </CardContent>
                    </Card>
                )}
            </div>

            <Dialog open={cancelOpen} onOpenChange={setCancelOpen} variant="destructive">
                <DialogHeader>
                    <DialogTitle>Konfirmasi Pembatalan Event</DialogTitle>
                    <DialogDescription>
                        Pembatalan bersifat permanen. Semua pesanan tertunda dan tiket aktif akan dibatalkan otomatis.
                    </DialogDescription>
                </DialogHeader>
                <div className="flex justify-end gap-2 pt-2">
                    <Button variant="outline" onClick={() => setCancelOpen(false)}>
                        Kembali
                    </Button>
                    <Button variant="destructive" onClick={() => transitionStatus('cancelled')}>
                        Ya, Batalkan Event Ini
                    </Button>
                </div>
            </Dialog>

            <Dialog open={editingTier !== null} onOpenChange={(open) => !open && setEditingTier(null)}>
                <DialogHeader>
                    <DialogTitle>Ubah Tier Tiket</DialogTitle>
                    <DialogDescription>
                        Kuota baru tidak boleh lebih kecil dari jumlah terjual + ditahan.
                    </DialogDescription>
                </DialogHeader>
                <form onSubmit={handleUpdateTier} className="flex flex-col gap-4">
                    <FieldGroup>
                        <Field invalid={Boolean(editTierForm.errors.name)}>
                            <FieldLabel htmlFor="edit-tier-name">Nama Tier</FieldLabel>
                            <Input
                                id="edit-tier-name"
                                required
                                value={editTierForm.data.name}
                                onChange={(e) => editTierForm.setData('name', e.target.value)}
                            />
                            <FieldError message={editTierForm.errors.name} />
                        </Field>
                        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                            <Field invalid={Boolean(editTierForm.errors.price_idr)}>
                                <FieldLabel htmlFor="edit-tier-price">Harga (Rp)</FieldLabel>
                                <Input
                                    id="edit-tier-price"
                                    type="number"
                                    min={0}
                                    value={editTierForm.data.price_idr}
                                    onChange={(e) => editTierForm.setData('price_idr', Number(e.target.value))}
                                />
                            </Field>
                            <Field invalid={Boolean(editTierForm.errors.quota)}>
                                <FieldLabel htmlFor="edit-tier-quota">Kuota</FieldLabel>
                                <Input
                                    id="edit-tier-quota"
                                    type="number"
                                    min={1}
                                    value={editTierForm.data.quota}
                                    onChange={(e) => editTierForm.setData('quota', Number(e.target.value))}
                                />
                                <FieldError message={editTierForm.errors.quota} />
                            </Field>
                        </div>
                        <Field>
                            <FieldLabel htmlFor="edit-tier-max">Maks. per Akun</FieldLabel>
                            <Input
                                id="edit-tier-max"
                                type="number"
                                min={1}
                                value={editTierForm.data.max_per_order}
                                onChange={(e) => editTierForm.setData('max_per_order', Number(e.target.value))}
                            />
                        </Field>
                        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                            <Field invalid={Boolean(editTierForm.errors.sales_start_at)}>
                                <FieldLabel htmlFor="edit-tier-sales-start">Mulai Penjualan (Opsional)</FieldLabel>
                                <Input
                                    id="edit-tier-sales-start"
                                    type="datetime-local"
                                    value={editTierForm.data.sales_start_at}
                                    onChange={(e) => editTierForm.setData('sales_start_at', e.target.value)}
                                />
                                <FieldError message={editTierForm.errors.sales_start_at} />
                            </Field>
                            <Field invalid={Boolean(editTierForm.errors.sales_end_at)}>
                                <FieldLabel htmlFor="edit-tier-sales-end">Akhir Penjualan (Opsional)</FieldLabel>
                                <Input
                                    id="edit-tier-sales-end"
                                    type="datetime-local"
                                    value={editTierForm.data.sales_end_at}
                                    onChange={(e) => editTierForm.setData('sales_end_at', e.target.value)}
                                />
                                <FieldError message={editTierForm.errors.sales_end_at} />
                            </Field>
                        </div>
                        {(editTierForm.data.sales_start_at || editTierForm.data.sales_end_at) && (
                            <div>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => {
                                        editTierForm.setData('sales_start_at', '');
                                        editTierForm.setData('sales_end_at', '');
                                    }}
                                >
                                    Kosongkan Jadwal Penjualan
                                </Button>
                            </div>
                        )}
                        <label className="flex cursor-pointer items-center gap-2 text-sm">
                            <input
                                type="checkbox"
                                checked={editTierForm.data.is_active}
                                onChange={(e) => editTierForm.setData('is_active', e.target.checked)}
                                className="size-4 accent-primary"
                            />
                            <span>Tier aktif ditampilkan untuk pembeli</span>
                        </label>
                    </FieldGroup>
                    <div className="flex justify-end gap-2">
                        <Button variant="outline" onClick={() => setEditingTier(null)}>
                            Batal
                        </Button>
                        <Button type="submit" disabled={editTierForm.processing}>
                            Simpan Perubahan
                        </Button>
                    </div>
                </form>
            </Dialog>

            <Dialog
                open={editingPromo !== null}
                onOpenChange={(open) => !open && !editPromoForm.processing && setEditingPromo(null)}
            >
                <DialogHeader>
                    <DialogTitle>Ubah Kode Promo {editingPromo?.code}</DialogTitle>
                    <DialogDescription>
                        Batas pemakaian baru tidak boleh lebih kecil dari jumlah yang sudah digunakan (
                        {editingPromo?.used_count ?? 0}).
                    </DialogDescription>
                </DialogHeader>
                <form onSubmit={handleUpdatePromo} className="flex flex-col gap-4">
                    <FieldGroup>
                        <Field invalid={Boolean(editPromoForm.errors.max_uses)}>
                            <FieldLabel htmlFor="edit-promo-max-uses">Batas Pemakaian</FieldLabel>
                            <Input
                                id="edit-promo-max-uses"
                                type="number"
                                min={Math.max(1, editingPromo?.used_count ?? 1)}
                                required
                                value={editPromoForm.data.max_uses}
                                onChange={(e) => editPromoForm.setData('max_uses', Number(e.target.value))}
                            />
                            <FieldError message={editPromoForm.errors.max_uses} />
                        </Field>
                        <Field invalid={Boolean(editPromoForm.errors.expires_at)}>
                            <FieldLabel htmlFor="edit-promo-expires">Berlaku Hingga (Opsional)</FieldLabel>
                            <Input
                                id="edit-promo-expires"
                                type="datetime-local"
                                value={editPromoForm.data.expires_at}
                                onChange={(e) => editPromoForm.setData('expires_at', e.target.value)}
                            />
                            <FieldError message={editPromoForm.errors.expires_at} />
                        </Field>
                        {editPromoForm.data.expires_at && (
                            <div>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => editPromoForm.setData('expires_at', '')}
                                >
                                    Hapus Batas Waktu
                                </Button>
                            </div>
                        )}
                        <label className="flex cursor-pointer items-center gap-2 text-sm">
                            <input
                                type="checkbox"
                                checked={editPromoForm.data.is_active}
                                onChange={(e) => editPromoForm.setData('is_active', e.target.checked)}
                                className="size-4 accent-primary"
                            />
                            <span>Kode promo aktif dapat dipakai saat checkout</span>
                        </label>
                    </FieldGroup>
                    <div className="flex justify-end gap-2">
                        <Button
                            variant="outline"
                            disabled={editPromoForm.processing}
                            onClick={() => setEditingPromo(null)}
                        >
                            Batal
                        </Button>
                        <Button type="submit" disabled={editPromoForm.processing}>
                            Simpan Perubahan
                        </Button>
                    </div>
                </form>
            </Dialog>
            <Dialog open={rejectingRefund !== null} onOpenChange={(open) => !open && setRejectingRefund(null)}>
                <DialogHeader>
                    <DialogTitle>Tolak Pengajuan Refund</DialogTitle>
                    <DialogDescription>
                        Berikan alasan yang jelas untuk pesanan <strong>{rejectingRefund?.order_code}</strong>.
                    </DialogDescription>
                </DialogHeader>
                <form
                    onSubmit={(e) => {
                        e.preventDefault();
                        if (!rejectingRefund) return;
                        rejectRefundForm.post(`/organizer/events/${event.slug}/refunds/${rejectingRefund.id}/reject`, {
                            preserveScroll: true,
                            onSuccess: () => setRejectingRefund(null),
                        });
                    }}
                    className="flex flex-col gap-4"
                >
                    <Field invalid={Boolean(rejectRefundForm.errors.review_note)}>
                        <FieldLabel htmlFor="reject-refund-note">Catatan Panitia</FieldLabel>
                        <Textarea
                            id="reject-refund-note"
                            required
                            minLength={5}
                            value={rejectRefundForm.data.review_note}
                            onChange={(e) => rejectRefundForm.setData('review_note', e.target.value)}
                            placeholder="Contoh: Tiket sudah melewati batas waktu pembatalan H-1 acara."
                        />
                        <FieldError message={rejectRefundForm.errors.review_note} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={() => setRejectingRefund(null)}>
                            Batal
                        </Button>
                        <Button type="submit" variant="destructive" disabled={rejectRefundForm.processing}>
                            Kirim Penolakan
                        </Button>
                    </div>
                </form>
            </Dialog>
            <Dialog open={rejectingApproval !== null} onOpenChange={(open) => !open && setRejectingApproval(null)}>
                <DialogHeader>
                    <DialogTitle>Tolak Pengajuan Pendaftaran</DialogTitle>
                    <DialogDescription>
                        Kuota tiket untuk <strong>{rejectingApproval?.order_code}</strong> akan langsung dikembalikan.
                    </DialogDescription>
                </DialogHeader>
                <form
                    onSubmit={(e) => {
                        e.preventDefault();
                        if (!rejectingApproval) return;
                        rejectApprovalForm.post(
                            `/organizer/events/${event.slug}/registrations/${rejectingApproval.order_code}/reject`,
                            {
                                preserveScroll: true,
                                onSuccess: () => setRejectingApproval(null),
                            },
                        );
                    }}
                    className="flex flex-col gap-4"
                >
                    <Field invalid={Boolean(rejectApprovalForm.errors.approval_note)}>
                        <FieldLabel htmlFor="reject-approval-note">Catatan Panitia (Opsional)</FieldLabel>
                        <Textarea
                            id="reject-approval-note"
                            maxLength={500}
                            value={rejectApprovalForm.data.approval_note}
                            onChange={(e) => rejectApprovalForm.setData('approval_note', e.target.value)}
                            placeholder="Contoh: Peserta belum memenuhi syarat administratif program studi."
                        />
                        <FieldError message={rejectApprovalForm.errors.approval_note} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={() => setRejectingApproval(null)}>
                            Batal
                        </Button>
                        <Button type="submit" variant="destructive" disabled={rejectApprovalForm.processing}>
                            Tolak Pendaftaran
                        </Button>
                    </div>
                </form>
            </Dialog>
        </DashboardLayout>
    );
}
