import { Link, router, useForm, usePage } from '@inertiajs/react';
import { AlertTriangle, ArrowLeft, Ban, CheckCircle2, Edit3, Lock, Plus, QrCode, Rocket, Trash2 } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { AudienceBadge, CampusBadge, EventStatusBadge } from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { formatDateRangeId, formatRupiah } from '@/lib/format';
import type { OrganizerEventModel, OrganizerMemberRole, SharedPageProps, TicketTierModel } from '@/types/nesavent';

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

    const [cancelOpen, setCancelOpen] = useState(false);
    const [editingTier, setEditingTier] = useState<TicketTierModel | null>(null);

    const tierForm = useForm({
        name: '',
        description: '',
        price_idr: 0,
        quota: 50,
        max_per_order: 4,
        is_active: true,
    });

    const editTierForm = useForm({
        name: '',
        description: '',
        price_idr: 0,
        quota: 50,
        max_per_order: 4,
        is_active: true,
    });

    const tiers = event.ticket_tiers ?? [];
    const ordersCount = event.orders?.length ?? 0;

    const handleCreateTier = (e: FormEvent) => {
        e.preventDefault();
        tierForm.transform((d) => ({
            ...d,
            description: d.description.trim() === '' ? null : d.description.trim(),
            price_idr: Number(d.price_idr),
            quota: Number(d.quota),
            max_per_order: Number(d.max_per_order),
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
        }));
        editTierForm.patch(`/organizer/events/${event.slug}/tiers/${editingTier.id}`, {
            preserveScroll: true,
            onSuccess: () => setEditingTier(null),
        });
    };

    const handleDeleteTier = (tier: TicketTierModel) => {
        router.delete(`/organizer/events/${event.slug}/tiers/${tier.id}`, { preserveScroll: true });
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

    const statusError = pageErrors.status || pageErrors.tier || pageErrors.quota;

    return (
        <DashboardLayout title={event.title} mode="organizer">
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <Link href="/organizer" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                        <ArrowLeft className="size-4" />
                        Semua Event
                    </Link>

                    {!is_suspended && (
                        <div className="flex flex-wrap items-center gap-2">
                            {canManageEvents && event.status !== 'cancelled' && (
                                <Link
                                    href={`/organizer/events/${event.slug}/edit`}
                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    <Edit3 className="size-4" />
                                    Edit Info Event
                                </Link>
                            )}
                            {(event.status === 'published' || event.status === 'closed') && (
                                <Link
                                    href={`/organizer/events/${event.slug}/check-in`}
                                    className={buttonVariants({ variant: 'gold', size: 'sm' })}
                                >
                                    <QrCode className="size-4" />
                                    Scanner Check-in
                                </Link>
                            )}
                        </div>
                    )}
                </div>

                {!is_suspended && !canManageEvents && (
                    <Alert variant="info">
                        <QrCode aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Mode Petugas Check-in (Baca-Saja)</AlertTitle>
                            <AlertDescription>
                                Anda dapat meninjau detail acara dan membuka Scanner Check-in. Perubahan info event,
                                status publikasi, dan tier tiket hanya dapat dilakukan oleh Ketua Panitia atau Manajer
                                Event.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {is_suspended && (
                    <Alert variant="destructive">
                        <AlertTriangle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Akun Organizer Ditangguhkan</AlertTitle>
                            <AlertDescription>
                                Pengelolaan status dan tier tiket dinonaktifkan sementara dalam mode baca-saja.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {statusError && (
                    <Alert variant="destructive">
                        <AlertTriangle />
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
                                {formatDateRangeId(event.start_at, event.end_at)} • {event.venue_name}
                            </CardDescription>
                        </div>

                        {!is_suspended && canManageEvents && (
                            <div className="flex flex-wrap gap-2">
                                {(event.status === 'draft' || event.status === 'closed') && (
                                    <Button variant="default" size="sm" onClick={() => transitionStatus('published')}>
                                        <Rocket data-icon="inline-start" />
                                        {event.status === 'closed' ? 'Buka Kembali Penjualan' : 'Publikasikan Event'}
                                    </Button>
                                )}
                                {event.status === 'published' && (
                                    <Button variant="secondary" size="sm" onClick={() => transitionStatus('closed')}>
                                        <Lock data-icon="inline-start" />
                                        Tutup Penjualan
                                    </Button>
                                )}
                                {(event.status === 'published' || event.status === 'closed') && (
                                    <Button variant="destructive" size="sm" onClick={() => setCancelOpen(true)}>
                                        <Ban data-icon="inline-start" />
                                        Batalkan Event
                                    </Button>
                                )}
                                {event.status === 'draft' && ordersCount === 0 && (
                                    <Button variant="outline" size="sm" onClick={handleDestroyDraft}>
                                        <Trash2 data-icon="inline-start" />
                                        Hapus Draf
                                    </Button>
                                )}
                            </div>
                        )}
                    </CardHeader>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Tier Tiket &amp; Kuota</CardTitle>
                        <CardDescription>
                            Atur kategori tiket gratis atau berbayar beserta kuota dan batas maksimal per akun.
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
                                            <TableCell className="font-bold text-foreground">{tier.name}</TableCell>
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
                                                        <CheckCircle2 className="size-3.5" /> Aktif
                                                    </span>
                                                ) : (
                                                    <span className="text-xs text-muted-foreground">Nonaktif</span>
                                                )}
                                            </TableCell>
                                            <TableCell className="text-right">
                                                {!is_suspended && canManageEvents && event.status !== 'cancelled' && (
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

                        {!is_suspended && canManageEvents && event.status !== 'cancelled' && (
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
                                            placeholder="Gratis UNESA / Presale / VIP"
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
                                    <Field>
                                        <FieldLabel htmlFor="tier-max">Maks. per Akun</FieldLabel>
                                        <Input
                                            id="tier-max"
                                            type="number"
                                            min={1}
                                            required
                                            value={tierForm.data.max_per_order}
                                            onChange={(e) => tierForm.setData('max_per_order', Number(e.target.value))}
                                        />
                                    </Field>
                                </div>

                                <div>
                                    <Button type="submit" variant="default" disabled={tierForm.processing}>
                                        <Plus data-icon="inline-start" />
                                        {tierForm.processing ? 'Menambahkan...' : 'Tambah Tier Tiket'}
                                    </Button>
                                </div>
                            </form>
                        )}
                    </CardContent>
                </Card>
            </div>

            <Dialog open={cancelOpen} onOpenChange={setCancelOpen}>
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
        </DashboardLayout>
    );
}
