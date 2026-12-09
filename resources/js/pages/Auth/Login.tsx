import { Link, useForm } from '@inertiajs/react';
import { LogIn } from 'lucide-react';
import type { FormEvent } from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { AppLayout } from '@/layouts/AppLayout';

export default function Login() {
    const form = useForm({
        email: '',
        password: '',
        remember: false,
    });

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.post('/login');
    };

    return (
        <AppLayout title="Masuk Akun">
            <div className="mx-auto flex w-full max-w-md flex-col gap-6 py-4 sm:py-8">
                <Card className="border-primary/15 shadow-sm">
                    <CardHeader className="border-b border-border/70 bg-secondary/40">
                        <div className="mb-1 flex items-center gap-2">
                            <span className="h-1 w-8 rounded-xs bg-unesa-gold" aria-hidden="true" />
                            <span className="text-xs font-bold tracking-wider text-primary uppercase">
                                Portal Tiket Kampus UNESA
                            </span>
                        </div>
                        <h1 className="text-2xl leading-tight font-bold tracking-tight text-foreground">
                            Masuk ke Nesavent
                        </h1>
                        <CardDescription>Gunakan email mahasiswa/staf UNESA atau akun terdaftar Anda.</CardDescription>
                    </CardHeader>

                    <CardContent className="pt-6">
                        <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                            <FieldGroup>
                                <Field invalid={Boolean(form.errors.email)}>
                                    <FieldLabel htmlFor="login-email">Alamat Email</FieldLabel>
                                    <Input
                                        id="login-email"
                                        type="email"
                                        required
                                        autoComplete="email"
                                        aria-invalid={Boolean(form.errors.email)}
                                        value={form.data.email}
                                        onChange={(e) => form.setData('email', e.target.value)}
                                        placeholder="nama@mhs.unesa.ac.id"
                                    />
                                    <FieldError message={form.errors.email} />
                                </Field>

                                <Field invalid={Boolean(form.errors.password)}>
                                    <FieldLabel htmlFor="login-password">Kata Sandi</FieldLabel>
                                    <Input
                                        id="login-password"
                                        type="password"
                                        required
                                        autoComplete="current-password"
                                        aria-invalid={Boolean(form.errors.password)}
                                        value={form.data.password}
                                        onChange={(e) => form.setData('password', e.target.value)}
                                        placeholder="Masukkan kata sandi"
                                    />
                                    <FieldError message={form.errors.password} />
                                </Field>

                                <label className="flex cursor-pointer items-center gap-2.5 text-sm text-foreground">
                                    <input
                                        type="checkbox"
                                        checked={form.data.remember}
                                        onChange={(e) => form.setData('remember', e.target.checked)}
                                        className="size-4 rounded border-input accent-primary"
                                    />
                                    <span>Ingat sesi masuk saya di perangkat ini</span>
                                </label>
                            </FieldGroup>

                            <Button type="submit" size="lg" disabled={form.processing} className="w-full">
                                <LogIn data-icon="inline-start" />
                                {form.processing ? 'Memverifikasi...' : 'Masuk Sekarang'}
                            </Button>

                            <p className="text-center text-sm text-muted-foreground">
                                Belum punya akun Nesavent?{' '}
                                <Link href="/register" className="font-semibold text-primary hover:underline">
                                    Daftar di sini
                                </Link>
                            </p>
                        </form>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
