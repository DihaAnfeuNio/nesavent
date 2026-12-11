import { Link, router, useForm } from '@inertiajs/react';
import { CheckCircle2, GraduationCap, MailCheck, Save, Send, ShieldAlert } from '@/components/icons';
import { type FormEvent, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { AppLayout } from '@/layouts/AppLayout';
import { groupFacultyOptions } from '@/lib/format';
import type { AuthUser, UnesaReferenceOptions } from '@/types/nesavent';

export default function Edit({
    user,
    is_unesa_eligible,
    options,
}: {
    user: AuthUser;
    is_unesa_eligible: boolean;
    options: UnesaReferenceOptions;
}) {
    const [resending, setResending] = useState(false);

    const form = useForm({
        name: user.name,
        nim: user.nim ?? '',
        faculty: user.faculty ?? '',
        study_program: user.study_program ?? '',
        campus: user.campus ?? '',
    });

    const handleResendVerification = () => {
        router.post(
            '/email/verification-notification',
            {},
            {
                preserveScroll: true,
                onStart: () => setResending(true),
                onFinish: () => setResending(false),
            },
        );
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            nim: data.nim.trim() === '' ? null : data.nim.trim(),
            faculty: data.faculty === '' ? null : data.faculty,
            study_program: data.study_program.trim() === '' ? null : data.study_program.trim(),
            campus: data.campus === '' ? null : data.campus,
        }));
        form.patch('/profile/unesa');
    };

    return (
        <AppLayout title="Profil UNESA">
            <div className="mx-auto flex w-full max-w-2xl flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">Identitas Akun</p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">Profil Civitas UNESA</h1>
                    </div>
                    {is_unesa_eligible ? (
                        <Badge variant="success">
                            <CheckCircle2 className="size-3.5" />
                            Terverifikasi UNESA
                        </Badge>
                    ) : (
                        <Badge variant="warning">Belum Lengkap UNESA</Badge>
                    )}
                </div>

                {is_unesa_eligible ? (
                    <Alert variant="success">
                        <GraduationCap />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Akun Memenuhi Syarat Event Khusus UNESA</AlertTitle>
                            <AlertDescription>
                                Anda dapat mendaftar pada seluruh event berlabel <strong>Khusus Civitas UNESA</strong>{' '}
                                serta event terbuka untuk umum.
                            </AlertDescription>
                        </div>
                    </Alert>
                ) : (
                    <Alert variant="warning">
                        <ShieldAlert />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Identitas UNESA Belum Terverifikasi</AlertTitle>
                            <AlertDescription>
                                Untuk mendaftar event <strong>Khusus Civitas UNESA</strong>, isi NIM (10 sampai 12
                                digit) dan pilih Fakultas UNESA Anda di bawah ini, atau verifikasi email{' '}
                                <span className="font-mono">@mhs.unesa.ac.id</span> /{' '}
                                <span className="font-mono">@unesa.ac.id</span> Anda.
                            </AlertDescription>
                        </div>
                    </Alert>
                )}

                <Card>
                    <CardHeader>
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <div>
                                <CardTitle>Status Verifikasi Email</CardTitle>
                                <CardDescription>
                                    Alamat email: <span className="font-mono">{user.email}</span>
                                </CardDescription>
                            </div>
                            {user.email_verified_at ? (
                                <Badge variant="success">
                                    <MailCheck className="size-3.5" />
                                    Email Terverifikasi
                                </Badge>
                            ) : (
                                <Badge variant="warning">Belum Terverifikasi</Badge>
                            )}
                        </div>
                    </CardHeader>
                    {!user.email_verified_at && (
                        <CardContent className="flex flex-wrap items-center justify-between gap-3 pt-0">
                            <p className="text-sm text-muted-foreground">
                                Verifikasi kepemilikan email Anda untuk keamanan akun dan akses event civitas UNESA.
                            </p>
                            <div className="flex flex-wrap items-center gap-2">
                                <Button
                                    type="button"
                                    variant="outline"
                                    disabled={resending}
                                    onClick={handleResendVerification}
                                >
                                    <Send data-icon="inline-start" />
                                    {resending ? 'Mengirim...' : 'Kirim Tautan Verifikasi'}
                                </Button>
                                <Link href="/email/verify" className={buttonVariants({ variant: 'secondary' })}>
                                    Petunjuk Verifikasi
                                </Link>
                            </div>
                        </CardContent>
                    )}
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Data Akademik &amp; Pribadi</CardTitle>
                        <CardDescription>Email terdaftar: {user.email}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                            <FieldGroup>
                                <Field invalid={Boolean(form.errors.name)}>
                                    <FieldLabel htmlFor="prof-name">Nama Lengkap</FieldLabel>
                                    <Input
                                        id="prof-name"
                                        required
                                        value={form.data.name}
                                        onChange={(e) => form.setData('name', e.target.value)}
                                        aria-invalid={Boolean(form.errors.name)}
                                    />
                                    <FieldError message={form.errors.name} />
                                </Field>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.nim)}>
                                        <FieldLabel htmlFor="prof-nim">NIM Mahasiswa UNESA</FieldLabel>
                                        <Input
                                            id="prof-nim"
                                            inputMode="numeric"
                                            value={form.data.nim}
                                            onChange={(e) => form.setData('nim', e.target.value)}
                                            placeholder="10 sampai 12 digit angka"
                                            aria-invalid={Boolean(form.errors.nim)}
                                        />
                                        <FieldDescription>Contoh: 23051204001</FieldDescription>
                                        <FieldError message={form.errors.nim} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.campus)}>
                                        <FieldLabel htmlFor="prof-campus">Kampus Utama</FieldLabel>
                                        <Select
                                            id="prof-campus"
                                            value={form.data.campus}
                                            onChange={(e) => form.setData('campus', e.target.value)}
                                        >
                                            <option value="">Pilih Kampus...</option>
                                            {options.campuses.map((c) => (
                                                <option key={c.value} value={c.value}>
                                                    {c.label}
                                                </option>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.campus} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.faculty)}>
                                        <FieldLabel htmlFor="prof-faculty">Fakultas</FieldLabel>
                                        <Select
                                            id="prof-faculty"
                                            value={form.data.faculty}
                                            onChange={(e) => form.setData('faculty', e.target.value)}
                                        >
                                            <option value="">Pilih Fakultas...</option>
                                            {groupFacultyOptions(options.faculties).map((group) => (
                                                <optgroup key={group.label} label={group.label}>
                                                    {group.items.map((f) => (
                                                        <option key={f.value} value={f.value}>
                                                            {f.label}
                                                        </option>
                                                    ))}
                                                </optgroup>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.faculty} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.study_program)}>
                                        <FieldLabel htmlFor="prof-prodi">Program Studi</FieldLabel>
                                        <Input
                                            id="prof-prodi"
                                            value={form.data.study_program}
                                            onChange={(e) => form.setData('study_program', e.target.value)}
                                            placeholder="Contoh: S1 Sistem Informasi"
                                        />
                                        <FieldError message={form.errors.study_program} />
                                    </Field>
                                </div>
                            </FieldGroup>

                            <Button type="submit" size="lg" disabled={form.processing}>
                                <Save data-icon="inline-start" />
                                {form.processing ? 'Menyimpan...' : 'Simpan Profil UNESA'}
                            </Button>
                        </form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
