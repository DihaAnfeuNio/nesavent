import { Link, useForm } from '@inertiajs/react';
import { ArrowLeft, Award, ImagePlus, Save } from 'lucide-react';
import type { FormEvent } from 'react';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { groupFacultyOptions, posterUrl, toDatetimeLocalValue } from '@/lib/format';
import type { OrganizerEventModel, UnesaReferenceOptions } from '@/types/nesavent';

export default function Form({
    event,
    options,
}: {
    event: OrganizerEventModel | null;
    options: UnesaReferenceOptions;
}) {
    const isEdit = event !== null;

    const form = useForm<{
        title: string;
        summary: string;
        description: string;
        category: string;
        campus_location: string;
        faculty: string;
        venue_name: string;
        audience_type: string;
        start_at: string;
        end_at: string;
        poster: File | null;
        certificate_enabled: boolean;
        certificate_title_override: string;
    }>({
        title: event?.title ?? '',
        summary: event?.summary ?? '',
        description: event?.description ?? '',
        category: event?.category ?? options.categories[0]?.value ?? 'seminar_workshop',
        campus_location: event?.campus_location ?? options.campuses[0]?.value ?? 'ketintang',
        faculty: event?.faculty ?? options.faculties[0]?.value ?? 'FT',
        venue_name: event?.venue_name ?? '',
        audience_type: event?.audience_type ?? options.audiences[0]?.value ?? 'public',
        start_at: toDatetimeLocalValue(event?.start_at),
        end_at: toDatetimeLocalValue(event?.end_at),
        poster: null,
        certificate_enabled: event?.certificate_enabled ?? false,
        certificate_title_override: event?.certificate_title_override ?? '',
    });

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => {
            const trimmedCertTitle = data.certificate_title_override.trim();
            const payload: Record<string, unknown> = {
                ...data,
                start_at: data.start_at ? new Date(data.start_at).toISOString() : '',
                end_at: data.end_at ? new Date(data.end_at).toISOString() : '',
                certificate_enabled: data.certificate_enabled,
                certificate_title_override: trimmedCertTitle === '' ? null : trimmedCertTitle,
            };
            if (!data.poster) {
                delete payload.poster;
            }
            if (trimmedCertTitle === '' && data.poster !== null) {
                delete payload.certificate_title_override;
            }
            return payload;
        });

        const opts = { forceFormData: form.data.poster !== null };
        if (isEdit && event) {
            form.patch(`/organizer/events/${event.slug}`, opts);
        } else {
            form.post('/organizer/events', opts);
        }
    };

    const existingPoster = posterUrl(event?.poster_path);

    return (
        <DashboardLayout title={isEdit ? `Edit: ${event?.title}` : 'Buat Event UNESA Baru'} mode="organizer">
            <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
                <div>
                    <Link
                        href={isEdit && event ? `/organizer/events/${event.slug}` : '/organizer'}
                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                    >
                        <ArrowLeft className="size-4" />
                        Kembali
                    </Link>
                </div>

                <Card>
                    <CardHeader>
                        <CardTitle>{isEdit ? 'Perbarui Informasi Event' : 'Formulir Event Baru (Draf)'}</CardTitle>
                        <CardDescription>
                            {isEdit
                                ? 'Perubahan detail acara langsung tersimpan. Mengunggah poster baru menggantikan poster lama.'
                                : 'Event baru disimpan sebagai draf terlebih dahulu agar Anda bisa mengatur tier tiket sebelum dipublikasikan.'}
                        </CardDescription>
                    </CardHeader>

                    <CardContent>
                        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                            <FieldGroup>
                                <Field invalid={Boolean(form.errors.title)}>
                                    <FieldLabel htmlFor="ev-title">Judul Event</FieldLabel>
                                    <Input
                                        id="ev-title"
                                        required
                                        value={form.data.title}
                                        onChange={(e) => form.setData('title', e.target.value)}
                                        placeholder="Contoh: Seminar Nasional Teknologi Kampus UNESA 2026"
                                        aria-invalid={Boolean(form.errors.title)}
                                    />
                                    <FieldError message={form.errors.title} />
                                </Field>

                                <Field invalid={Boolean(form.errors.summary)}>
                                    <FieldLabel htmlFor="ev-summary">Ringkasan Singkat</FieldLabel>
                                    <Input
                                        id="ev-summary"
                                        required
                                        value={form.data.summary}
                                        onChange={(e) => form.setData('summary', e.target.value)}
                                        placeholder="Ringkasan 1-2 kalimat yang tampil di kartu katalog"
                                        aria-invalid={Boolean(form.errors.summary)}
                                    />
                                    <FieldError message={form.errors.summary} />
                                </Field>

                                <Field invalid={Boolean(form.errors.description)}>
                                    <FieldLabel htmlFor="ev-desc">Deskripsi Lengkap Acara</FieldLabel>
                                    <Textarea
                                        id="ev-desc"
                                        required
                                        className="min-h-36"
                                        value={form.data.description}
                                        onChange={(e) => form.setData('description', e.target.value)}
                                        placeholder="Jelaskan susunan acara, pembicara, syarat peserta, dan fasilitas tiket..."
                                        aria-invalid={Boolean(form.errors.description)}
                                    />
                                    <FieldError message={form.errors.description} />
                                </Field>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.category)}>
                                        <FieldLabel htmlFor="ev-cat">Kategori</FieldLabel>
                                        <Select
                                            id="ev-cat"
                                            value={form.data.category}
                                            onChange={(e) => form.setData('category', e.target.value)}
                                        >
                                            {options.categories.map((opt) => (
                                                <option key={opt.value} value={opt.value}>
                                                    {opt.label}
                                                </option>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.category} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.audience_type)}>
                                        <FieldLabel htmlFor="ev-aud">Target Peserta</FieldLabel>
                                        <Select
                                            id="ev-aud"
                                            value={form.data.audience_type}
                                            onChange={(e) => form.setData('audience_type', e.target.value)}
                                        >
                                            {options.audiences.map((opt) => (
                                                <option key={opt.value} value={opt.value}>
                                                    {opt.label}
                                                </option>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.audience_type} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.campus_location)}>
                                        <FieldLabel htmlFor="ev-campus">Lokasi Kampus UNESA</FieldLabel>
                                        <Select
                                            id="ev-campus"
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

                                    <Field invalid={Boolean(form.errors.faculty)}>
                                        <FieldLabel htmlFor="ev-faculty">Fakultas</FieldLabel>
                                        <Select
                                            id="ev-faculty"
                                            value={form.data.faculty}
                                            onChange={(e) => form.setData('faculty', e.target.value)}
                                        >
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
                                </div>

                                <Field invalid={Boolean(form.errors.venue_name)}>
                                    <FieldLabel htmlFor="ev-venue">Nama Gedung / Tempat / Tautan</FieldLabel>
                                    <Input
                                        id="ev-venue"
                                        required
                                        value={form.data.venue_name}
                                        onChange={(e) => form.setData('venue_name', e.target.value)}
                                        placeholder="Contoh: Auditorium Gedung A10 FT UNESA Ketintang"
                                        aria-invalid={Boolean(form.errors.venue_name)}
                                    />
                                    <FieldError message={form.errors.venue_name} />
                                </Field>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.start_at)}>
                                        <FieldLabel htmlFor="ev-start">Waktu Mulai</FieldLabel>
                                        <Input
                                            id="ev-start"
                                            type="datetime-local"
                                            required
                                            value={form.data.start_at}
                                            onChange={(e) => form.setData('start_at', e.target.value)}
                                            aria-invalid={Boolean(form.errors.start_at)}
                                        />
                                        <FieldError message={form.errors.start_at} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.end_at)}>
                                        <FieldLabel htmlFor="ev-end">Waktu Selesai</FieldLabel>
                                        <Input
                                            id="ev-end"
                                            type="datetime-local"
                                            required
                                            value={form.data.end_at}
                                            onChange={(e) => form.setData('end_at', e.target.value)}
                                            aria-invalid={Boolean(form.errors.end_at)}
                                        />
                                        <FieldError message={form.errors.end_at} />
                                    </Field>
                                </div>

                                <Field invalid={Boolean(form.errors.poster)}>
                                    <FieldLabel htmlFor="ev-poster">
                                        Poster Event (JPG / PNG / WebP, maks. 2 MB)
                                    </FieldLabel>
                                    {existingPoster && (
                                        <img
                                            src={existingPoster}
                                            alt="Poster saat ini"
                                            className="mb-2 h-36 w-64 rounded-lg border border-border object-cover"
                                        />
                                    )}
                                    <div className="flex items-center gap-3 rounded-lg border border-dashed border-input bg-muted/40 p-3">
                                        <ImagePlus className="size-5 shrink-0 text-primary" />
                                        <input
                                            id="ev-poster"
                                            type="file"
                                            accept="image/png,image/jpeg,image/webp"
                                            onChange={(e) => form.setData('poster', e.target.files?.[0] ?? null)}
                                            className="w-full text-sm file:mr-3 file:rounded-md file:border-0 file:bg-primary file:px-3 file:py-1.5 file:text-xs file:font-semibold file:text-white"
                                        />
                                    </div>
                                    <FieldDescription>
                                        Opsional. Jika dikosongkan, kartu memakai poster tipografis UNESA.
                                    </FieldDescription>
                                    <FieldError message={form.errors.poster} />
                                </Field>

                                <div className="flex flex-col gap-3 rounded-xl border border-border bg-muted/30 p-4">
                                    <div className="flex items-center gap-2 text-sm font-bold text-foreground">
                                        <Award className="size-4 text-primary" aria-hidden="true" />
                                        Pengaturan E-Sertifikat Partisipasi
                                    </div>
                                    <label
                                        htmlFor="ev-cert-enabled"
                                        className="flex min-h-11 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                    >
                                        <input
                                            id="ev-cert-enabled"
                                            type="checkbox"
                                            checked={form.data.certificate_enabled}
                                            onChange={(e) => form.setData('certificate_enabled', e.target.checked)}
                                            className="size-4 accent-primary"
                                        />
                                        <span>
                                            Aktifkan e-sertifikat PDF otomatis untuk peserta valid yang sudah check-in
                                        </span>
                                    </label>
                                    <Field invalid={Boolean(form.errors.certificate_title_override)}>
                                        <FieldLabel htmlFor="ev-cert-title">
                                            Judul Khusus di E-Sertifikat (Opsional)
                                        </FieldLabel>
                                        <Input
                                            id="ev-cert-title"
                                            maxLength={180}
                                            value={form.data.certificate_title_override}
                                            onChange={(e) => form.setData('certificate_title_override', e.target.value)}
                                            placeholder="Kosongkan untuk memakai judul event secara otomatis"
                                            aria-invalid={Boolean(form.errors.certificate_title_override)}
                                        />
                                        <FieldDescription>
                                            Dipakai jika teks judul pada e-sertifikat perlu berbeda dari judul katalog.
                                        </FieldDescription>
                                        <FieldError message={form.errors.certificate_title_override} />
                                    </Field>
                                </div>
                            </FieldGroup>

                            <Button type="submit" variant="gold" size="lg" disabled={form.processing}>
                                <Save data-icon="inline-start" />
                                {form.processing
                                    ? 'Menyimpan...'
                                    : isEdit
                                      ? 'Simpan Perubahan Event'
                                      : 'Simpan sebagai Draf'}
                            </Button>
                        </form>
                    </CardContent>
                </Card>
            </div>
        </DashboardLayout>
    );
}
