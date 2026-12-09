import { Link, useForm } from '@inertiajs/react';
import { UserPlus } from 'lucide-react';
import type { FormEvent } from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import { AppLayout } from '@/layouts/AppLayout';
import type { UnesaReferenceOptions } from '@/types/nesavent';

export default function Register({ options }: { options: UnesaReferenceOptions }) {
    const form = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
        nim: '',
        faculty: '',
        study_program: '',
        campus: '',
    });

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            nim: data.nim.trim() === '' ? null : data.nim.trim(),
            faculty: data.faculty === '' ? null : data.faculty,
            study_program: data.study_program.trim() === '' ? null : data.study_program.trim(),
            campus: data.campus === '' ? null : data.campus,
        }));
        form.post('/register');
    };

    return (
        <AppLayout title="Daftar Akun">
            <div className="mx-auto flex w-full max-w-xl flex-col gap-6 py-4 sm:py-6">
                <Card className="border-primary/15 shadow-sm">
                    <CardHeader className="border-b border-border/70 bg-secondary/40">
                        <div className="mb-1 flex items-center gap-2">
                            <span className="h-1 w-8 rounded-xs bg-unesa-gold" aria-hidden="true" />
                            <span className="text-xs font-bold tracking-wider text-primary uppercase">
                                Akun Mahasiswa, Civitas &amp; Umum
                            </span>
                        </div>
                        <h1 className="text-2xl leading-tight font-bold tracking-tight text-foreground">
                            Daftar Akun Nesavent
                        </h1>
                        <CardDescription>
                            Lengkapi identitas UNESA Anda agar langsung memenuhi syarat event khusus civitas UNESA.
                        </CardDescription>
                    </CardHeader>

                    <CardContent className="pt-6">
                        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                            <FieldGroup>
                                <Field invalid={Boolean(form.errors.name)}>
                                    <FieldLabel htmlFor="reg-name">Nama Lengkap</FieldLabel>
                                    <Input
                                        id="reg-name"
                                        required
                                        value={form.data.name}
                                        onChange={(e) => form.setData('name', e.target.value)}
                                        placeholder="Nama lengkap sesuai KTM atau KTP"
                                        aria-invalid={Boolean(form.errors.name)}
                                    />
                                    <FieldError message={form.errors.name} />
                                </Field>

                                <Field invalid={Boolean(form.errors.email)}>
                                    <FieldLabel htmlFor="reg-email">Email</FieldLabel>
                                    <Input
                                        id="reg-email"
                                        type="email"
                                        required
                                        value={form.data.email}
                                        onChange={(e) => form.setData('email', e.target.value)}
                                        placeholder="nama@mhs.unesa.ac.id atau email pribadi"
                                        aria-invalid={Boolean(form.errors.email)}
                                    />
                                    <FieldDescription>
                                        Email berakhiran @mhs.unesa.ac.id atau @unesa.ac.id otomatis terverifikasi
                                        UNESA.
                                    </FieldDescription>
                                    <FieldError message={form.errors.email} />
                                </Field>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.password)}>
                                        <FieldLabel htmlFor="reg-pass">Kata Sandi</FieldLabel>
                                        <Input
                                            id="reg-pass"
                                            type="password"
                                            required
                                            value={form.data.password}
                                            onChange={(e) => form.setData('password', e.target.value)}
                                            placeholder="Minimal 8 karakter"
                                            aria-invalid={Boolean(form.errors.password)}
                                        />
                                        <FieldError message={form.errors.password} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.password_confirmation)}>
                                        <FieldLabel htmlFor="reg-pass-confirm">Konfirmasi Sandi</FieldLabel>
                                        <Input
                                            id="reg-pass-confirm"
                                            type="password"
                                            required
                                            value={form.data.password_confirmation}
                                            onChange={(e) => form.setData('password_confirmation', e.target.value)}
                                            placeholder="Ulangi kata sandi"
                                        />
                                        <FieldError message={form.errors.password_confirmation} />
                                    </Field>
                                </div>

                                <Separator className="my-1" />

                                <p className="text-xs font-bold tracking-wider text-primary uppercase">
                                    Identitas Kampus UNESA (Opsional, bisa diisi nanti)
                                </p>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.nim)}>
                                        <FieldLabel htmlFor="reg-nim">NIM (10–12 Digit)</FieldLabel>
                                        <Input
                                            id="reg-nim"
                                            inputMode="numeric"
                                            value={form.data.nim}
                                            onChange={(e) => form.setData('nim', e.target.value)}
                                            placeholder="23051204001"
                                            aria-invalid={Boolean(form.errors.nim)}
                                        />
                                        <FieldError message={form.errors.nim} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.campus)}>
                                        <FieldLabel htmlFor="reg-campus">Kampus Utama</FieldLabel>
                                        <Select
                                            id="reg-campus"
                                            value={form.data.campus}
                                            onChange={(e) => form.setData('campus', e.target.value)}
                                        >
                                            <option value="">Pilih Kampus...</option>
                                            {options.campuses.map((opt) => (
                                                <option key={opt.value} value={opt.value}>
                                                    {opt.label}
                                                </option>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.campus} />
                                    </Field>
                                </div>

                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <Field invalid={Boolean(form.errors.faculty)}>
                                        <FieldLabel htmlFor="reg-faculty">Fakultas</FieldLabel>
                                        <Select
                                            id="reg-faculty"
                                            value={form.data.faculty}
                                            onChange={(e) => form.setData('faculty', e.target.value)}
                                        >
                                            <option value="">Pilih Fakultas...</option>
                                            {options.faculties.map((opt) => (
                                                <option key={opt.value} value={opt.value}>
                                                    {opt.label}
                                                </option>
                                            ))}
                                        </Select>
                                        <FieldError message={form.errors.faculty} />
                                    </Field>

                                    <Field invalid={Boolean(form.errors.study_program)}>
                                        <FieldLabel htmlFor="reg-prodi">Program Studi</FieldLabel>
                                        <Input
                                            id="reg-prodi"
                                            value={form.data.study_program}
                                            onChange={(e) => form.setData('study_program', e.target.value)}
                                            placeholder="S1 Teknik Informatika"
                                        />
                                        <FieldError message={form.errors.study_program} />
                                    </Field>
                                </div>
                            </FieldGroup>

                            <Button
                                type="submit"
                                variant="gold"
                                size="lg"
                                disabled={form.processing}
                                className="w-full"
                            >
                                <UserPlus data-icon="inline-start" />
                                {form.processing ? 'Mendaftarkan Akun...' : 'Buat Akun Sekarang'}
                            </Button>

                            <p className="text-center text-sm text-muted-foreground">
                                Sudah punya akun?{' '}
                                <Link href="/login" className="font-semibold text-primary hover:underline">
                                    Masuk di sini
                                </Link>
                            </p>
                        </form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
