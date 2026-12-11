import { router, useForm, usePage } from '@inertiajs/react';
import { AlertTriangle, ShieldCheck, Trash2, UserPlus, Users } from '@/components/icons';
import { type FormEvent, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { CampusBadge, OrganizerMemberRoleBadge, OrganizerStatusBadge } from '@/components/unesa/CampusBadge';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { ORGANIZER_MEMBER_ROLE_LABELS } from '@/lib/format';
import type {
    OrganizerFull,
    OrganizerMemberItem,
    OrganizerMemberRole,
    SelectOption,
    SharedPageProps,
} from '@/types/nesavent';

export default function Team({
    organizer,
    members,
    is_suspended,
    assignable_roles,
}: {
    organizer: OrganizerFull;
    members: OrganizerMemberItem[];
    is_suspended: boolean;
    assignable_roles: SelectOption[];
}) {
    const page = usePage<SharedPageProps>();
    const pageErrors = page.props.errors ?? {};

    const defaultRole = (assignable_roles[1]?.value ?? assignable_roles[0]?.value ?? 'scanner_staff') as
        | 'manager'
        | 'scanner_staff';

    const inviteForm = useForm<{
        email: string;
        role: 'manager' | 'scanner_staff';
    }>({
        email: '',
        role: defaultRole,
    });

    const [busyMemberId, setBusyMemberId] = useState<number | null>(null);
    const [removeTarget, setRemoveTarget] = useState<OrganizerMemberItem | null>(null);
    const [actionError, setActionError] = useState<string | null>(null);

    const handleInvite = (e: FormEvent) => {
        e.preventDefault();
        setActionError(null);
        inviteForm.post('/organizer/team', {
            preserveScroll: true,
            onSuccess: () => {
                inviteForm.reset('email');
                inviteForm.setData('role', defaultRole);
            },
        });
    };

    const handleRoleChange = (member: OrganizerMemberItem, nextRole: string) => {
        if (nextRole === member.role) return;
        setActionError(null);
        setBusyMemberId(member.id);
        router.patch(
            `/organizer/team/${member.id}`,
            { role: nextRole },
            {
                preserveScroll: true,
                onError: (errs) => {
                    setActionError(errs.role ?? errs.member ?? 'Gagal memperbarui peran anggota tim.');
                },
                onFinish: () => setBusyMemberId(null),
            },
        );
    };

    const handleConfirmRemove = () => {
        if (!removeTarget) return;
        const targetId = removeTarget.id;
        setActionError(null);
        setBusyMemberId(targetId);
        router.delete(`/organizer/team/${targetId}`, {
            preserveScroll: true,
            onSuccess: () => setRemoveTarget(null),
            onError: (errs) => {
                setActionError(errs.member ?? errs.role ?? 'Gagal menghapus anggota tim.');
                setRemoveTarget(null);
            },
            onFinish: () => setBusyMemberId(null),
        });
    };

    const bannerError = actionError ?? pageErrors.member ?? null;

    return (
        <DashboardLayout title={`Tim Panitia: ${organizer.name}`} mode="organizer">
            <div className="flex flex-col gap-6">
                {is_suspended && (
                    <Alert variant="destructive">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Akun Organizer Sedang Ditangguhkan (Mode Baca-Saja)</AlertTitle>
                            <AlertDescription>
                                Penambahan anggota, perubahan peran, dan penghapusan staf panitia dinonaktifkan
                                sementara selama akun ditangguhkan.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {bannerError && (
                    <Alert variant="destructive">
                        <AlertTriangle aria-hidden="true" />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Perubahan Tim Tidak Dapat Diproses</AlertTitle>
                            <AlertDescription>{bannerError}</AlertDescription>
                        </div>
                    </Alert>
                )}

                <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border bg-card p-4 shadow-2xs">
                    <div className="flex flex-wrap items-center gap-2.5">
                        <span className="text-sm font-bold text-foreground">{organizer.name}</span>
                        <OrganizerStatusBadge status={organizer.status} />
                        <CampusBadge campus={organizer.campus_location} />
                    </div>
                    <div className="inline-flex items-center gap-2 rounded-lg border border-border bg-muted/50 px-3 py-1.5 text-xs font-semibold text-foreground">
                        <Users className="size-4 text-primary" aria-hidden="true" />
                        <span>{members.length} Anggota Terdaftar</span>
                    </div>
                </div>

                <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
                    {!is_suspended && (
                        <Card className="lg:col-span-5">
                            <CardHeader>
                                <CardTitle className="flex items-center gap-2">
                                    <UserPlus className="size-5 text-primary" aria-hidden="true" />
                                    Tambah Anggota Panitia
                                </CardTitle>
                                <CardDescription>
                                    Undang mahasiswa atau panitia yang sudah memiliki akun Nesavent untuk membantu
                                    pengelolaan event atau check-in gerbang.
                                </CardDescription>
                            </CardHeader>
                            <CardContent>
                                <form onSubmit={handleInvite} className="flex flex-col gap-5">
                                    <FieldGroup>
                                        <Field invalid={Boolean(inviteForm.errors.email)}>
                                            <FieldLabel htmlFor="invite-email">Email Akun Nesavent</FieldLabel>
                                            <Input
                                                id="invite-email"
                                                type="email"
                                                required
                                                value={inviteForm.data.email}
                                                onChange={(e) => inviteForm.setData('email', e.target.value)}
                                                placeholder="nama@mhs.unesa.ac.id"
                                                aria-invalid={Boolean(inviteForm.errors.email)}
                                            />
                                            <FieldDescription>
                                                Masukkan alamat email akun yang sudah terdaftar di Nesavent.
                                            </FieldDescription>
                                            <FieldError message={inviteForm.errors.email} />
                                        </Field>

                                        <Field invalid={Boolean(inviteForm.errors.role)}>
                                            <FieldLabel htmlFor="invite-role">Peran Panitia</FieldLabel>
                                            <Select
                                                id="invite-role"
                                                value={inviteForm.data.role}
                                                onChange={(e) =>
                                                    inviteForm.setData(
                                                        'role',
                                                        e.target.value as 'manager' | 'scanner_staff',
                                                    )
                                                }
                                                aria-invalid={Boolean(inviteForm.errors.role)}
                                            >
                                                {assignable_roles.map((opt) => (
                                                    <option key={opt.value} value={opt.value}>
                                                        {opt.label}
                                                    </option>
                                                ))}
                                            </Select>
                                            <FieldDescription>
                                                Manajer Event dapat membuat dan mengubah event serta check-in. Petugas
                                                Check-in hanya dapat melihat daftar event dan memindai tiket.
                                            </FieldDescription>
                                            <FieldError message={inviteForm.errors.role} />
                                        </Field>
                                    </FieldGroup>

                                    <Button
                                        type="submit"
                                        variant="gold"
                                        size="lg"
                                        className="w-full sm:w-auto"
                                        disabled={inviteForm.processing}
                                    >
                                        <UserPlus data-icon="inline-start" aria-hidden="true" />
                                        {inviteForm.processing ? 'Menambahkan Anggota...' : 'Tambah ke Tim Panitia'}
                                    </Button>
                                </form>
                            </CardContent>
                        </Card>
                    )}

                    <Card className={is_suspended ? 'lg:col-span-12' : 'lg:col-span-7'}>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <ShieldCheck className="size-5 text-primary" aria-hidden="true" />
                                Daftar Anggota Tim ({members.length})
                            </CardTitle>
                            <CardDescription>
                                Kelola pembagian peran panitia. Pemilik utama organisasi tidak dapat diubah atau
                                dihapus.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            {members.length === 0 ? (
                                <div className="rounded-xl border border-dashed border-border bg-muted/30 p-8 text-center">
                                    <p className="text-sm font-semibold text-foreground">
                                        Belum ada anggota tim yang tercatat.
                                    </p>
                                    <p className="mt-1 text-xs text-muted-foreground">
                                        Tambahkan Manajer Event atau Petugas Check-in melalui formulir di samping.
                                    </p>
                                </div>
                            ) : (
                                <>
                                    {/* Mobile stacked cards (< 640px) to avoid table squeeze and keep >=44px tap targets */}
                                    <div className="flex flex-col gap-3 sm:hidden">
                                        {members.map((member) => {
                                            const isOwner = member.role === 'owner';
                                            const isBusy = busyMemberId === member.id;
                                            return (
                                                <div
                                                    key={member.id}
                                                    className="flex flex-col gap-3 rounded-xl border border-border bg-background p-4"
                                                >
                                                    <div className="flex items-start justify-between gap-2">
                                                        <div className="min-w-0">
                                                            <p className="truncate font-bold text-foreground">
                                                                {member.user.name}
                                                            </p>
                                                            <p className="truncate text-xs text-muted-foreground">
                                                                {member.user.email}
                                                            </p>
                                                            {member.user.nim && (
                                                                <p className="mt-0.5 font-mono text-[11px] text-muted-foreground">
                                                                    NIM: {member.user.nim}
                                                                </p>
                                                            )}
                                                        </div>
                                                        <OrganizerMemberRoleBadge role={member.role} />
                                                    </div>

                                                    {isOwner ? (
                                                        <p className="text-xs font-medium text-muted-foreground">
                                                            Pemilik Utama Organisasi
                                                        </p>
                                                    ) : (
                                                        !is_suspended && (
                                                            <div className="flex flex-col gap-2.5 border-t border-border pt-3">
                                                                <div>
                                                                    <label
                                                                        htmlFor={`mobile-role-${member.id}`}
                                                                        className="mb-1 block text-xs font-semibold text-foreground"
                                                                    >
                                                                        Ubah Peran
                                                                    </label>
                                                                    <Select
                                                                        id={`mobile-role-${member.id}`}
                                                                        value={member.role}
                                                                        disabled={isBusy}
                                                                        onChange={(e) =>
                                                                            handleRoleChange(member, e.target.value)
                                                                        }
                                                                    >
                                                                        {assignable_roles.map((opt) => (
                                                                            <option key={opt.value} value={opt.value}>
                                                                                {opt.label}
                                                                            </option>
                                                                        ))}
                                                                    </Select>
                                                                </div>
                                                                <Button
                                                                    variant="outline"
                                                                    className="h-11 w-full text-destructive hover:text-destructive"
                                                                    disabled={isBusy}
                                                                    onClick={() => setRemoveTarget(member)}
                                                                >
                                                                    <Trash2
                                                                        data-icon="inline-start"
                                                                        aria-hidden="true"
                                                                    />
                                                                    Hapus dari Tim
                                                                </Button>
                                                            </div>
                                                        )
                                                    )}
                                                </div>
                                            );
                                        })}
                                    </div>

                                    {/* Tablet & desktop table (>= 640px) */}
                                    <div className="hidden sm:block">
                                        <Table>
                                            <TableHeader>
                                                <TableRow>
                                                    <TableHead>Anggota</TableHead>
                                                    <TableHead>Peran</TableHead>
                                                    <TableHead className="text-right">Aksi</TableHead>
                                                </TableRow>
                                            </TableHeader>
                                            <TableBody>
                                                {members.map((member) => {
                                                    const isOwner = member.role === 'owner';
                                                    const isBusy = busyMemberId === member.id;
                                                    return (
                                                        <TableRow key={member.id}>
                                                            <TableCell>
                                                                <div className="min-w-0 max-w-56">
                                                                    <div className="flex flex-col gap-0.5">
                                                                        <span className="truncate font-bold text-foreground">
                                                                            {member.user.name}
                                                                        </span>
                                                                        <span className="truncate text-xs text-muted-foreground">
                                                                            {member.user.email}
                                                                        </span>
                                                                        {member.user.nim && (
                                                                            <span className="font-mono text-[11px] text-muted-foreground">
                                                                                NIM: {member.user.nim}
                                                                            </span>
                                                                        )}
                                                                    </div>
                                                                </div>
                                                            </TableCell>
                                                            <TableCell>
                                                                {isOwner || is_suspended ? (
                                                                    <OrganizerMemberRoleBadge role={member.role} />
                                                                ) : (
                                                                    <div className="min-w-40">
                                                                        <label
                                                                            htmlFor={`role-${member.id}`}
                                                                            className="sr-only"
                                                                        >
                                                                            Ubah peran untuk {member.user.name}
                                                                        </label>
                                                                        <Select
                                                                            id={`role-${member.id}`}
                                                                            value={member.role}
                                                                            disabled={isBusy}
                                                                            onChange={(e) =>
                                                                                handleRoleChange(member, e.target.value)
                                                                            }
                                                                        >
                                                                            {assignable_roles.map((opt) => (
                                                                                <option
                                                                                    key={opt.value}
                                                                                    value={opt.value}
                                                                                >
                                                                                    {opt.label}
                                                                                </option>
                                                                            ))}
                                                                        </Select>
                                                                    </div>
                                                                )}
                                                            </TableCell>
                                                            <TableCell className="text-right">
                                                                {isOwner ? (
                                                                    <span className="text-xs font-medium text-muted-foreground">
                                                                        Pemilik Utama
                                                                    </span>
                                                                ) : (
                                                                    !is_suspended && (
                                                                        <Button
                                                                            variant="outline"
                                                                            className="h-11 text-destructive hover:text-destructive"
                                                                            disabled={isBusy}
                                                                            onClick={() => setRemoveTarget(member)}
                                                                        >
                                                                            <Trash2
                                                                                data-icon="inline-start"
                                                                                aria-hidden="true"
                                                                            />
                                                                            Hapus
                                                                        </Button>
                                                                    )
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
                        </CardContent>
                    </Card>
                </div>
            </div>

            <Dialog
                open={removeTarget !== null}
                onOpenChange={(open) => !open && busyMemberId === null && setRemoveTarget(null)}
                variant="destructive"
            >
                <DialogHeader>
                    <DialogTitle>Hapus Anggota dari Tim Panitia</DialogTitle>
                    <DialogDescription>
                        Akses portal organizer untuk <strong>{removeTarget?.user.name}</strong> (
                        {removeTarget?.user.email},{' '}
                        {removeTarget
                            ? (ORGANIZER_MEMBER_ROLE_LABELS[removeTarget.role as OrganizerMemberRole] ??
                              removeTarget.role)
                            : ''}
                        ) akan dicabut seketika.
                    </DialogDescription>
                </DialogHeader>
                <div className="flex flex-wrap justify-end gap-2 pt-2">
                    <Button variant="outline" onClick={() => setRemoveTarget(null)} disabled={busyMemberId !== null}>
                        Batal
                    </Button>
                    <Button variant="destructive" onClick={handleConfirmRemove} disabled={busyMemberId !== null}>
                        {busyMemberId !== null ? 'Menghapus...' : 'Ya, Hapus Anggota'}
                    </Button>
                </div>
            </Dialog>
        </DashboardLayout>
    );
}
