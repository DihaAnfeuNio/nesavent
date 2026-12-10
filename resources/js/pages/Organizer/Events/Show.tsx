import { Link, router, useForm, usePage } from '@inertiajs/react';
import {
    AlertTriangle,
    ArrowLeft,
    Award,
    Ban,
    CheckCircle2,
    Download,
    Edit3,
    Lock,
    Plus,
    QrCode,
    Rocket,
    Save,
    Tag,
    Trash2,
} from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { AudienceBadge, CampusBadge, EventStatusBadge } from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatCompactDateTimeId, formatDateRangeId, formatRupiah, toDatetimeLocalValue } from '@/lib/format';
import type {
    OrganizerEventModel,
    OrganizerMemberRole,
    PromoCodeModel,
    PromoDiscountType,
    SharedPageProps,
    TicketTierModel,
} from '@/types/nesavent';

function formatPromoDiscount(promo: PromoCodeModel): string {
    if (promo.discount_type === 'percent') {
        return `${promo.discount_value}%`;
    }
    return formatRupiah(promo.discount_value);
}

export default function Show({
    event,
    member_role,
    is_suspended,
}: {
    event: OrganizerEventModel;
    member_role?: OrganizerMemberRole;
    is_suspended: boolean;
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
        }));
        certForm.patch(`/organizer/events/${event.slug}`, {
            preserveScroll: true,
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
                                <div>
                                    <Button type="submit" variant="outline" size="sm" disabled={certForm.processing}>
                                        <Save data-icon="inline-start" aria-hidden="true" />
                                        {certForm.processing ? 'Menyimpan...' : 'Simpan Pengaturan E-Sertifikat'}
                                    </Button>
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
        </DashboardLayout>
    );
}
