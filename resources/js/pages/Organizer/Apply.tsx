import { Link, useForm } from '@inertiajs/react';
import { AlertTriangle, Building2, CheckCircle2, Clock, Send, XCircle } from '@/components/icons';
import type { FormEvent } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { OrganizerStatusBadge } from '@/components/unesa/CampusBadge';
import { AppLayout } from '@/layouts/AppLayout';
import { groupFacultyOptions } from '@/lib/format';
import type { OrganizerFull, UnesaReferenceOptions } from '@/types/nesavent';

export default function Apply({
    organizer,
    options,
}: {
    organizer: OrganizerFull | null;
    options: UnesaReferenceOptions;
}) {
    const isRejected = organizer?.status === 'rejected';
    const showForm = organizer === null || isRejected;

    const form = useForm({
        name: organizer?.name ?? '',
        org_type: organizer?.org_type ?? options.org_types[0]?.value ?? 'ukm',
        faculty: organizer?.faculty ?? '',
        campus_location: organizer?.campus_location ?? options.campuses[0]?.value ?? 'ketintang',
        description: organizer?.description ?? '',
        contact_info: organizer?.contact_info ?? '',
    });

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            faculty: data.faculty === '' ? null : data.faculty,
        }));
        if (isRejected) {
            form.patch('/organizer/apply');
        } else {
            form.post('/organizer/apply');
        }
    };

    return (
        <AppLayout title="Ajukan Penyelenggara Event">
            <div className="mx-auto flex w-full max-w-2xl flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">
                            Pendaftaran Organizer
                        </p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">
                            Pengajuan Penyelenggara Event UNESA
                        </h1>
                    </div>
                    {organizer && <OrganizerStatusBadge status={organizer.status} />}
                </div>

                {organizer?.status === 'pending' && (
                    <Alert variant="info">
                        <Clock />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pengajuan Sedang Ditinjau Admin</AlertTitle>
                            <AlertDescription>
                                Pengajuan atas nama <strong>{organizer.name}</strong> sedang menunggu persetujuan admin
                                platform UNESA.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {organizer?.status === 'approved' && (
                    <Alert variant="success">
                        <CheckCircle2 />
                        <div className="flex flex-col gap-2">
                            <AlertTitle>Organisasi Anda Telah Disetujui</AlertTitle>
                            <AlertDescription>
                                Akun <strong>{organizer.name}</strong> aktif dan siap mempublikasikan event UNESA.
                            </AlertDescription>
                            <div>
                                <Link href="/organizer" className={buttonVariants({ size: 'sm' })}>
                                    Buka Portal Organizer
                                </Link>
                            </div>
                        </div>
                    </Alert>
                )}

                {organizer?.status === 'suspended' && (
                    <Alert variant="warning">
                        <AlertTriangle />
                        <div className="flex flex-col gap-2">
                            <AlertTitle>Organisasi Sedang Ditangguhkan</AlertTitle>
                            <AlertDescription>
                                Anda masih dapat melihat riwayat event secara read-only di Portal Organizer.
                            </AlertDescription>
                            <div>
                                <Link href="/organizer" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                                    Lihat Portal Organizer
                                </Link>
                            </div>
                        </div>
                    </Alert>
                )}

                {isRejected && (
                    <Alert variant="destructive">
                        <XCircle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Pengajuan Sebelumnya Ditolak</AlertTitle>
                            <AlertDescription>
                                Catatan revisi dari admin:{' '}
                                <strong>{organizer.rejection_reason ?? 'Lengkapi informasi organisasi.'}</strong>
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                {showForm && (
                    <Card>
                        <CardHeader>
                            <CardTitle className="flex items-center gap-2">
                                <Building2 className="size-5 text-primary" />
                                {isRejected ? 'Perbarui & Ajukan Ulang Organisasi' : 'Formulir Penyelenggara Kampus'}
                            </CardTitle>
                            <CardDescription>
                                Diperuntukkan bagi UKM, BEM, DPM, HMP, Fakultas/Prodi, atau komunitas mahasiswa aktif di
                                UNESA.
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                                <FieldGroup>
                                    <Field invalid={Boolean(form.errors.name)}>
                                        <FieldLabel htmlFor="org-name">Nama Organisasi / Lembaga</FieldLabel>
                                        <Input
                                            id="org-name"
                                            required
                                            value={form.data.name}
                                            onChange={(e) => form.setData('name', e.target.value)}
                                            placeholder="Contoh: BEM Fakultas Teknik UNESA"
                                            aria-invalid={Boolean(form.errors.name)}
                                        />
                                        <FieldError message={form.errors.name} />
                                    </Field>

                                    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                        <Field invalid={Boolean(form.errors.org_type)}>
                                            <FieldLabel htmlFor="org-type">Jenis Organisasi</FieldLabel>
                                            <Select
                                                id="org-type"
                                                value={form.data.org_type}
                                                onChange={(e) => form.setData('org_type', e.target.value)}
                                            >
                                                {options.org_types.map((opt) => (
                                                    <option key={opt.value} value={opt.value}>
                                                        {opt.label}
                                                    </option>
                                                ))}
                                            </Select>
                                            <FieldError message={form.errors.org_type} />
                                        </Field>

                                        <Field invalid={Boolean(form.errors.campus_location)}>
                                            <FieldLabel htmlFor="org-campus">Basis Kampus</FieldLabel>
                                            <Select
                                                id="org-campus"
                                                value={form.data.campus_location}
                                                onChange={(e) => form.setData('campus_location', e.target.value)}
                                            >
                                                {options.campuses.map((opt) => (
                                                    <option key={opt.value} value={opt.value}>
                                                        {opt.label}
                                                    </option>
                                                ))}
                                            </Select>
                                            <FieldError message={form.errors.campus_location} />
                                        </Field>
                                    </div>

                                    <Field invalid={Boolean(form.errors.faculty)}>
                                        <FieldLabel htmlFor="org-faculty">Fakultas Naungan (Opsional)</FieldLabel>
                                        <Select
                                            id="org-faculty"
                                            value={form.data.faculty}
                                            onChange={(e) => form.setData('faculty', e.target.value)}
                                        >
                                            <option value="">Lintas Universitas / Tidak Terikat Fakultas</option>
                                            {groupFacultyOptions(options.faculties).map((group) => (
                                                <optgroup key={group.label} label={group.label}>
                                                    {group.items.map((opt) => (
                                                        <option key={opt.value} value={opt.value}>
                                                            {opt.label}
                                                        </option>
                                                    ))}
                                                </optgroup>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.faculty} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.contact_info)}>
                                        <FieldLabel htmlFor="org-contact">
                                            Kontak Penyelenggara (WhatsApp / Email / IG)
                                        </FieldLabel>
                                        <Input
                                            id="org-contact"
                                            required
                                            value={form.data.contact_info}
                                            onChange={(e) => form.setData('contact_info', e.target.value)}
                                            placeholder="WA: 0812xxxx / IG: @bemft_unesa"
                                            aria-invalid={Boolean(form.errors.contact_info)}
                                        />
                                        <FieldError message={form.errors.contact_info} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.description)}>
                                        <FieldLabel htmlFor="org-desc">Deskripsi &amp; Profil Singkat</FieldLabel>
                                        <Textarea
                                            id="org-desc"
                                            required
                                            value={form.data.description}
                                            onChange={(e) => form.setData('description', e.target.value)}
                                            placeholder="Jelaskan profil organisasi dan jenis kegiatan yang akan diselenggarakan..."
                                            aria-invalid={Boolean(form.errors.description)}
                                        />
                                        <FieldError message={form.errors.description} />
                                    </Field>
                                </FieldGroup>

                                <Button type="submit" variant="gold" size="lg" disabled={form.processing}>
                                    <Send data-icon="inline-start" />
                                    {form.processing
                                        ? 'Mengirim Pengajuan...'
                                        : isRejected
                                          ? 'Kirim Ulang Pengajuan'
                                          : 'Kirim Pengajuan Organizer'}
                                </Button>
                            </form>
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}
