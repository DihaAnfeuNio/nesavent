import { Link, useForm } from '@inertiajs/react';
import { ArrowLeft, Award, FileQuestion, ImagePlus, Lock, Plus, Save, Trash2 } from '@/components/icons';
import { type ChangeEvent, type FormEvent, useState } from 'react';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { DashboardLayout } from '@/layouts/DashboardLayout';
import { groupFacultyOptions, posterUrl, toDatetimeLocalValue } from '@/lib/format';
import { optimizeCertificateBgFile, optimizePosterFile } from '@/lib/imageOptimize';
import type { CustomRegistrationField, OrganizerEventModel, UnesaReferenceOptions } from '@/types/nesavent';

interface EditableCustomField {
    key: string;
    label: string;
    field_type: 'text' | 'select' | 'checkbox';
    required: boolean;
    optionsText: string;
}

function parseInitialCustomFields(rawJson: string | null | undefined): EditableCustomField[] {
    if (!rawJson) return [];
    try {
        const parsed = JSON.parse(rawJson) as CustomRegistrationField[];
        if (!Array.isArray(parsed)) return [];
        return parsed.slice(0, 8).map((item, idx) => ({
            key: item.key || `pertanyaan_${idx + 1}`,
            label: item.label ?? '',
            field_type: item.field_type === 'select' || item.field_type === 'checkbox' ? item.field_type : 'text',
            required: Boolean(item.required),
            optionsText: Array.isArray(item.options) ? item.options.join(', ') : '',
        }));
    } catch {
        return [];
    }
}

export default function Form({
    event,
    options,
}: {
    event: OrganizerEventModel | null;
    options: UnesaReferenceOptions;
}) {
    const isEdit = event !== null;
    const [customFields, setCustomFields] = useState<EditableCustomField[]>(() =>
        parseInitialCustomFields(event?.custom_fields_json),
    );
    const [posterNote, setPosterNote] = useState<string | null>(null);
    const [certBgNote, setCertBgNote] = useState<string | null>(null);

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
        certificate_bg: File | null;
        remove_certificate_bg: boolean;
        custom_fields_json: string;
        attendee_access_url: string;
        attendee_access_label: string;
        require_feedback_for_certificate: boolean;
        requires_approval: boolean;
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
        certificate_bg: null,
        remove_certificate_bg: false,
        custom_fields_json: event?.custom_fields_json ?? '',
        attendee_access_url: event?.attendee_access_url ?? '',
        attendee_access_label: event?.attendee_access_label ?? '',
        require_feedback_for_certificate: event?.require_feedback_for_certificate ?? false,
        requires_approval: event?.requires_approval ?? false,
    });

    const handlePosterChange = async (e: ChangeEvent<HTMLInputElement>) => {
        const raw = e.target.files?.[0];
        if (!raw) {
            form.setData('poster', null);
            setPosterNote(null);
            return;
        }
        const { file, savedBytes } = await optimizePosterFile(raw);
        form.setData('poster', file);
        setPosterNote(
            savedBytes > 0
                ? `Dioptimalkan otomatis ke WebP (hemat ${Math.max(1, Math.round(savedBytes / 1024))} KB).`
                : `Siap diunggah (${Math.max(1, Math.round(file.size / 1024))} KB).`,
        );
    };

    const handleCertBgChange = async (e: ChangeEvent<HTMLInputElement>) => {
        const raw = e.target.files?.[0];
        if (!raw) {
            form.setData('certificate_bg', null);
            setCertBgNote(null);
            return;
        }
        const optimized = await optimizeCertificateBgFile(raw);
        form.setData((prev) => ({
            ...prev,
            certificate_bg: optimized,
            remove_certificate_bg: false,
        }));
        setCertBgNote(`Dikonversi ke JPEG A4 lanskap (${Math.max(1, Math.round(optimized.size / 1024))} KB).`);
    };

    const addCustomField = () => {
        if (customFields.length >= 8) return;
        setCustomFields((prev) => [
            ...prev,
            {
                key: `pertanyaan_${prev.length + 1}`,
                label: '',
                field_type: 'text',
                required: false,
                optionsText: '',
            },
        ]);
    };

    const updateCustomField = (index: number, patch: Partial<EditableCustomField>) => {
        setCustomFields((prev) => prev.map((item, idx) => (idx === index ? { ...item, ...patch } : item)));
    };

    const removeCustomField = (index: number) => {
        setCustomFields((prev) => prev.filter((_, idx) => idx !== index));
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        const serializedCustomFields = customFields.map((item, idx) => ({
            key: item.key || `pertanyaan_${idx + 1}`,
            label: item.label.trim(),
            field_type: item.field_type,
            required: item.required,
            options:
                item.field_type === 'select'
                    ? item.optionsText
                          .split(',')
                          .map((opt) => opt.trim())
                          .filter((opt) => opt !== '')
                    : [],
        }));
        const customFieldsJson = serializedCustomFields.length > 0 ? JSON.stringify(serializedCustomFields) : null;
        const hasFileUpload = form.data.poster !== null || form.data.certificate_bg !== null;

        form.transform((data) => {
            const trimmedCertTitle = data.certificate_title_override.trim();
            const trimmedAccessUrl = data.attendee_access_url.trim();
            const trimmedAccessLabel = data.attendee_access_label.trim();
            const payload: Record<string, unknown> = {
                ...data,
                start_at: data.start_at ? new Date(data.start_at).toISOString() : '',
                end_at: data.end_at ? new Date(data.end_at).toISOString() : '',
                certificate_enabled: data.certificate_enabled,
                certificate_title_override: trimmedCertTitle === '' ? null : trimmedCertTitle,
                remove_certificate_bg: data.remove_certificate_bg,
                custom_fields_json: customFieldsJson,
                attendee_access_url: trimmedAccessUrl === '' ? null : trimmedAccessUrl,
                attendee_access_label: trimmedAccessLabel === '' ? null : trimmedAccessLabel,
                require_feedback_for_certificate: data.require_feedback_for_certificate,
                requires_approval: data.requires_approval,
            };
            if (!data.poster) {
                delete payload.poster;
            }
            if (!data.certificate_bg) {
                delete payload.certificate_bg;
            }
            if (trimmedCertTitle === '' && hasFileUpload) {
                delete payload.certificate_title_override;
            }
            if (trimmedAccessUrl === '' && hasFileUpload) {
                delete payload.attendee_access_url;
            }
            if (trimmedAccessLabel === '' && hasFileUpload) {
                delete payload.attendee_access_label;
            }
            if (customFieldsJson === null && hasFileUpload) {
                delete payload.custom_fields_json;
            }
            return payload;
        });

        const opts = { forceFormData: hasFileUpload };
        if (isEdit && event) {
            form.patch(`/organizer/events/${event.slug}`, opts);
        } else {
            form.post('/organizer/events', opts);
        }
    };

    const existingPoster = posterUrl(event?.poster_path);
    const existingCertBg = posterUrl(event?.certificate_bg_path);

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
                                            onChange={handlePosterChange}
                                            className="w-full text-sm file:mr-3 file:rounded-md file:border-0 file:bg-primary file:px-3 file:py-1.5 file:text-xs file:font-semibold file:text-white"
                                        />
                                    </div>
                                    <FieldDescription>
                                        {posterNote ??
                                            'Opsional. Jika dikosongkan, kartu memakai poster tipografis UNESA. Gambar besar dioptimalkan otomatis ke WebP.'}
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
                                    <label
                                        htmlFor="ev-require-feedback"
                                        className="flex min-h-10 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                    >
                                        <input
                                            id="ev-require-feedback"
                                            type="checkbox"
                                            checked={form.data.require_feedback_for_certificate}
                                            onChange={(e) =>
                                                form.setData('require_feedback_for_certificate', e.target.checked)
                                            }
                                            className="size-4 accent-primary"
                                        />
                                        <span>
                                            Wajibkan peserta mengisi rating &amp; ulasan sebelum mengunduh e-sertifikat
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

                                    <Field invalid={Boolean(form.errors.certificate_bg)}>
                                        <FieldLabel htmlFor="ev-cert-bg">
                                            Latar E-Sertifikat Kustom (JPEG A4 Lanskap, Opsional)
                                        </FieldLabel>
                                        {existingCertBg && !form.data.remove_certificate_bg && (
                                            <div className="mb-2 flex items-center gap-3">
                                                <img
                                                    src={existingCertBg}
                                                    alt="Latar e-sertifikat saat ini"
                                                    className="h-16 w-24 rounded-md border object-cover"
                                                />
                                                <span className="text-xs text-muted-foreground">
                                                    Latar kustom aktif terpasang pada PDF sertifikat.
                                                </span>
                                            </div>
                                        )}
                                        <input
                                            id="ev-cert-bg"
                                            type="file"
                                            accept="image/jpeg,image/png,image/webp"
                                            onChange={handleCertBgChange}
                                            className="w-full text-sm file:mr-3 file:rounded-md file:border-0 file:bg-primary file:px-3 file:py-1.5 file:text-xs file:font-semibold file:text-white"
                                        />
                                        <FieldDescription>
                                            {certBgNote ??
                                                'Opsional. Gambar dipotong proporsional ke JPEG A4 lanskap (1684x1190) sebagai latar PDF.'}
                                        </FieldDescription>
                                        <FieldError message={form.errors.certificate_bg} />
                                    </Field>

                                    {existingCertBg && form.data.certificate_bg === null && (
                                        <label
                                            htmlFor="ev-remove-cert-bg"
                                            className="flex min-h-10 cursor-pointer items-center gap-2.5 text-xs font-medium text-destructive"
                                        >
                                            <input
                                                id="ev-remove-cert-bg"
                                                type="checkbox"
                                                checked={form.data.remove_certificate_bg}
                                                onChange={(e) =>
                                                    form.setData('remove_certificate_bg', e.target.checked)
                                                }
                                                className="size-4 accent-destructive"
                                            />
                                            <span>Hapus latar kustom dan kembali ke template default</span>
                                        </label>
                                    )}
                                </div>

                                <div className="flex flex-col gap-3 rounded-xl border border-border bg-muted/30 p-4">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex items-center gap-2 text-sm font-bold text-foreground">
                                            <FileQuestion className="size-4 text-primary" aria-hidden="true" />
                                            Pertanyaan Tambahan saat Checkout (Opsional)
                                        </div>
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="sm"
                                            disabled={customFields.length >= 8}
                                            onClick={addCustomField}
                                        >
                                            <Plus className="size-3.5" aria-hidden="true" />
                                            Tambah Pertanyaan ({customFields.length}/8)
                                        </Button>
                                    </div>
                                    <p className="text-xs text-muted-foreground">
                                        Contoh: ukuran kaus, asal institusi, atau persetujuan tata tertib. Jawaban
                                        tercatat per peserta dan otomatis masuk ke ekspor CSV.
                                    </p>

                                    {customFields.map((fieldItem, idx) => (
                                        <div
                                            key={idx}
                                            className="flex flex-col gap-3 rounded-lg border border-border bg-card p-3"
                                        >
                                            <div className="flex items-center justify-between gap-2">
                                                <span className="text-xs font-bold tracking-wide text-primary uppercase">
                                                    Pertanyaan #{idx + 1}
                                                </span>
                                                <Button
                                                    type="button"
                                                    variant="ghost"
                                                    size="sm"
                                                    onClick={() => removeCustomField(idx)}
                                                    className="h-8 text-destructive hover:text-destructive"
                                                >
                                                    <Trash2 className="size-3.5" aria-hidden="true" />
                                                    Hapus
                                                </Button>
                                            </div>
                                            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                                <Field>
                                                    <FieldLabel htmlFor={`cf-label-${idx}`}>
                                                        Label Pertanyaan
                                                    </FieldLabel>
                                                    <Input
                                                        id={`cf-label-${idx}`}
                                                        required
                                                        minLength={2}
                                                        maxLength={100}
                                                        value={fieldItem.label}
                                                        onChange={(e) =>
                                                            updateCustomField(idx, { label: e.target.value })
                                                        }
                                                        placeholder="Contoh: Ukuran Kaus Panitia"
                                                    />
                                                </Field>
                                                <Field>
                                                    <FieldLabel htmlFor={`cf-type-${idx}`}>Tipe Jawaban</FieldLabel>
                                                    <Select
                                                        id={`cf-type-${idx}`}
                                                        value={fieldItem.field_type}
                                                        onChange={(e) =>
                                                            updateCustomField(idx, {
                                                                field_type: e.target.value as
                                                                    | 'text'
                                                                    | 'select'
                                                                    | 'checkbox',
                                                            })
                                                        }
                                                    >
                                                        <option value="text">Teks Singkat</option>
                                                        <option value="select">Pilihan Ganda</option>
                                                        <option value="checkbox">Persetujuan / Centang</option>
                                                    </Select>
                                                </Field>
                                            </div>
                                            {fieldItem.field_type === 'select' && (
                                                <Field>
                                                    <FieldLabel htmlFor={`cf-options-${idx}`}>
                                                        Opsi Jawaban (pisahkan dengan koma)
                                                    </FieldLabel>
                                                    <Input
                                                        id={`cf-options-${idx}`}
                                                        required
                                                        value={fieldItem.optionsText}
                                                        onChange={(e) =>
                                                            updateCustomField(idx, { optionsText: e.target.value })
                                                        }
                                                        placeholder="Contoh: S, M, L, XL"
                                                    />
                                                </Field>
                                            )}
                                            <label
                                                htmlFor={`cf-req-${idx}`}
                                                className="flex min-h-9 cursor-pointer items-center gap-2 text-xs font-medium text-foreground"
                                            >
                                                <input
                                                    id={`cf-req-${idx}`}
                                                    type="checkbox"
                                                    checked={fieldItem.required}
                                                    onChange={(e) =>
                                                        updateCustomField(idx, { required: e.target.checked })
                                                    }
                                                    className="size-4 accent-primary"
                                                />
                                                <span>Wajib diisi oleh pembeli saat checkout</span>
                                            </label>
                                        </div>
                                    ))}
                                    <FieldError message={form.errors.custom_fields_json} />
                                </div>

                                <div className="flex flex-col gap-3 rounded-xl border border-border bg-muted/30 p-4">
                                    <div className="flex items-center gap-2 text-sm font-bold text-foreground">
                                        <Lock className="size-4 text-primary" aria-hidden="true" />
                                        Akses Khusus Peserta &amp; Persetujuan Pendaftaran
                                    </div>
                                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                                        <Field invalid={Boolean(form.errors.attendee_access_url)}>
                                            <FieldLabel htmlFor="ev-access-url">
                                                Tautan Khusus Peserta (WhatsApp / Zoom, Opsional)
                                            </FieldLabel>
                                            <Input
                                                id="ev-access-url"
                                                type="url"
                                                maxLength={500}
                                                value={form.data.attendee_access_url}
                                                onChange={(e) => form.setData('attendee_access_url', e.target.value)}
                                                placeholder="https://chat.whatsapp.com/..."
                                            />
                                            <FieldDescription>
                                                Hanya tampil di halaman Tiket Saya untuk pemilik tiket aktif. Tidak
                                                ditampilkan di halaman publik acara.
                                            </FieldDescription>
                                            <FieldError message={form.errors.attendee_access_url} />
                                        </Field>
                                        <Field invalid={Boolean(form.errors.attendee_access_label)}>
                                            <FieldLabel htmlFor="ev-access-label">
                                                Label Tombol Tautan (Opsional)
                                            </FieldLabel>
                                            <Input
                                                id="ev-access-label"
                                                maxLength={120}
                                                value={form.data.attendee_access_label}
                                                onChange={(e) => form.setData('attendee_access_label', e.target.value)}
                                                placeholder="Contoh: Gabung Grup WhatsApp Peserta"
                                            />
                                            <FieldError message={form.errors.attendee_access_label} />
                                        </Field>
                                    </div>
                                    <label
                                        htmlFor="ev-requires-approval"
                                        className="flex min-h-10 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                    >
                                        <input
                                            id="ev-requires-approval"
                                            type="checkbox"
                                            checked={form.data.requires_approval}
                                            onChange={(e) => form.setData('requires_approval', e.target.checked)}
                                            className="size-4 accent-primary"
                                        />
                                        <span>
                                            Wajibkan persetujuan panitia sebelum pembayaran dibuka atau e-tiket
                                            diterbitkan
                                        </span>
                                    </label>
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
