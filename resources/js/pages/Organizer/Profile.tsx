import { Link, useForm } from '@inertiajs/react';
import { ArrowLeft, Building2, ExternalLink, ImagePlus, Save } from '@/components/icons';
import { type ChangeEvent, type FormEvent } from 'react';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { groupFacultyOptions, posterUrl } from '@/lib/format';
import { optimizePosterFile } from '@/lib/imageOptimize';
import type { OrganizerFull, UnesaReferenceOptions } from '@/types/nesavent';

export default function Profile({ organizer, options }: { organizer: OrganizerFull; options: UnesaReferenceOptions }) {
    const form = useForm<{
        name: string;
        org_type: string;
        faculty: string;
        campus_location: string;
        description: string;
        contact_info: string;
        logo: File | null;
        remove_logo: boolean;
    }>({
        name: organizer.name,
        org_type: organizer.org_type,
        faculty: organizer.faculty ?? '',
        campus_location: organizer.campus_location,
        description: organizer.description,
        contact_info: organizer.contact_info,
        logo: null,
        remove_logo: false,
    });

    const existingLogo = posterUrl(organizer.logo_path);

    const handleLogoChange = async (e: ChangeEvent<HTMLInputElement>) => {
        const raw = e.target.files?.[0];
        if (!raw) {
            form.setData('logo', null);
            return;
        }
        const { file } = await optimizePosterFile(raw);
        form.setData((prev) => ({
            ...prev,
            logo: file,
            remove_logo: false,
        }));
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        const hasLogoFile = form.data.logo !== null;
        form.transform((data) => {
            const payload: Record<string, unknown> = {
                ...data,
                faculty: data.faculty === '' ? null : data.faculty,
                remove_logo: data.remove_logo,
            };
            if (!data.logo) {
                delete payload.logo;
            }
            if (data.faculty === '' && hasLogoFile) {
                delete payload.faculty;
            }
            return payload;
        });

        form.patch('/organizer/profile', {
            forceFormData: hasLogoFile,
            preserveScroll: true,
        });
    };

    return (
        <DashboardLayout title="Profil Organisasi" mode="organizer">
            <div className="mx-auto flex w-full max-w-2xl flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <Link href="/organizer" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                        <ArrowLeft className="size-4" aria-hidden="true" />
                        Kembali ke Dashboard
                    </Link>
                    <a
                        href={`/organizers/${organizer.slug}`}
                        target="_blank"
                        rel="noreferrer"
                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                    >
                        <ExternalLink className="size-4" aria-hidden="true" />
                        Lihat Profil Publik
                    </a>
                </div>

                <Card>
                    <CardHeader>
                        <CardTitle className="flex items-center gap-2">
                            <Building2 className="size-5 text-primary" aria-hidden="true" />
                            Identitas &amp; Logo Organisasi
                        </CardTitle>
                        <CardDescription>
                            Perubahan di sini langsung tampil pada direktori penyelenggara dan halaman profil publik
                            organisasi Anda.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                            <FieldGroup>
                                <Field invalid={Boolean(form.errors.name)}>
                                    <FieldLabel htmlFor="org-name">Nama Organisasi</FieldLabel>
                                    <Input
                                        id="org-name"
                                        required
                                        minLength={3}
                                        maxLength={150}
                                        value={form.data.name}
                                        onChange={(e) => form.setData('name', e.target.value)}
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
                                        <FieldLabel htmlFor="org-campus">Lokasi Kampus Utama</FieldLabel>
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
                                        <option value="">Lintas Fakultas / Universitas</option>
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

                                <Field invalid={Boolean(form.errors.description)}>
                                    <FieldLabel htmlFor="org-desc">Deskripsi Singkat</FieldLabel>
                                    <Textarea
                                        id="org-desc"
                                        required
                                        minLength={10}
                                        maxLength={2000}
                                        rows={4}
                                        value={form.data.description}
                                        onChange={(e) => form.setData('description', e.target.value)}
                                    />
                                    <FieldError message={form.errors.description} />
                                </Field>

                                <Field invalid={Boolean(form.errors.contact_info)}>
                                    <FieldLabel htmlFor="org-contact">
                                        Kontak Publik (Instagram / WhatsApp / Email)
                                    </FieldLabel>
                                    <Input
                                        id="org-contact"
                                        required
                                        minLength={3}
                                        maxLength={255}
                                        value={form.data.contact_info}
                                        onChange={(e) => form.setData('contact_info', e.target.value)}
                                    />
                                    <FieldError message={form.errors.contact_info} />
                                </Field>

                                <Field invalid={Boolean(form.errors.logo)}>
                                    <FieldLabel htmlFor="org-logo">
                                        Logo Organisasi (PNG/JPG/WebP, maks. 2 MB)
                                    </FieldLabel>
                                    {existingLogo && !form.data.remove_logo && (
                                        <div className="mb-2 flex items-center gap-3">
                                            <img
                                                src={existingLogo}
                                                alt={`Logo ${organizer.name}`}
                                                width={56}
                                                height={56}
                                                className="size-14 rounded-xl border bg-card object-cover"
                                            />
                                            <span className="text-xs text-muted-foreground">Logo aktif saat ini.</span>
                                        </div>
                                    )}
                                    <div className="flex items-center gap-3 rounded-lg border border-dashed border-input bg-muted/40 p-3">
                                        <ImagePlus className="size-5 shrink-0 text-primary" aria-hidden="true" />
                                        <input
                                            id="org-logo"
                                            type="file"
                                            accept="image/png,image/jpeg,image/webp"
                                            onChange={handleLogoChange}
                                            className="w-full text-sm file:mr-3 file:rounded-md file:border-0 file:bg-primary file:px-3 file:py-1.5 file:text-xs file:font-semibold file:text-white"
                                        />
                                    </div>
                                    <FieldDescription>
                                        Disarankan gambar rasio persegi 1:1 agar tampil rapi pada kartu direktori.
                                    </FieldDescription>
                                    <FieldError message={form.errors.logo} />
                                </Field>

                                {existingLogo && form.data.logo === null && (
                                    <label
                                        htmlFor="org-remove-logo"
                                        className="flex min-h-10 cursor-pointer items-center gap-2.5 text-xs font-medium text-destructive"
                                    >
                                        <input
                                            id="org-remove-logo"
                                            type="checkbox"
                                            checked={form.data.remove_logo}
                                            onChange={(e) => form.setData('remove_logo', e.target.checked)}
                                            className="size-4 accent-destructive"
                                        />
                                        <span>Hapus logo kustom dan gunakan monogram inisial</span>
                                    </label>
                                )}
                            </FieldGroup>

                            <Button type="submit" variant="gold" size="lg" disabled={form.processing}>
                                <Save data-icon="inline-start" aria-hidden="true" />
                                {form.processing ? 'Menyimpan...' : 'Simpan Profil Organisasi'}
                            </Button>
                        </form>
                    </CardContent>
                </Card>
            </div>
        </DashboardLayout>
    );
}
