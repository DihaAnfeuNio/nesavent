import { Link, useForm } from '@inertiajs/react';
import { ArrowLeft, MailCheck, Send, ShieldCheck } from '@/components/icons';
import type { FormEvent } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';

export default function VerifyEmail({ email, is_unesa_email }: { email: string; is_unesa_email: boolean }) {
    const form = useForm({});

    const handleResend = (e: FormEvent) => {
        e.preventDefault();
        form.post('/email/verification-notification', {
            preserveScroll: true,
        });
    };

    return (
        <AppLayout title="Verifikasi Email">
            <div className="mx-auto flex w-full max-w-lg flex-col gap-6 py-4 sm:py-8">
                <Card className="border-primary/15 shadow-sm">
                    <CardHeader className="border-b border-border/70 bg-secondary/40">
                        <div className="mb-1 flex items-center gap-2">
                            <span className="h-1 w-8 rounded-xs bg-unesa-gold" aria-hidden="true" />
                            <span className="text-xs font-bold tracking-wider text-primary uppercase">
                                Verifikasi Email Akun
                            </span>
                        </div>
                        <h1 className="text-2xl leading-tight font-bold tracking-tight text-foreground">
                            Periksa Kotak Masuk Email Anda
                        </h1>
                        <CardDescription>
                            Kami mengirimkan tautan verifikasi yang berlaku selama 60 menit ke alamat email berikut.
                        </CardDescription>
                    </CardHeader>

                    <CardContent className="flex flex-col gap-5 pt-6">
                        <div className="flex items-center gap-3 rounded-xl border border-border bg-muted/50 px-4 py-3.5">
                            <MailCheck className="size-5 shrink-0 text-primary" aria-hidden="true" />
                            <div className="min-w-0">
                                <p className="text-xs font-medium text-muted-foreground">Email Terdaftar</p>
                                <p className="truncate font-mono text-sm font-semibold text-foreground">{email}</p>
                            </div>
                        </div>

                        {is_unesa_email && (
                            <Alert variant="info">
                                <ShieldCheck />
                                <div className="flex flex-col gap-1">
                                    <AlertTitle>Aktivasi Status Civitas UNESA</AlertTitle>
                                    <AlertDescription>
                                        Setelah Anda membuka tautan verifikasi untuk alamat{' '}
                                        <span className="font-mono font-semibold">{email}</span>, akun Anda dapat
                                        mengikuti event berlabel <strong>Khusus Civitas UNESA</strong>.
                                    </AlertDescription>
                                </div>
                            </Alert>
                        )}

                        <p className="text-sm leading-relaxed text-muted-foreground">
                            Jika email belum masuk dalam beberapa menit, periksa folder spam atau minta tautan
                            verifikasi baru di bawah ini.
                        </p>

                        <form onSubmit={handleResend} className="flex flex-col gap-3">
                            <Button
                                type="submit"
                                variant="gold"
                                size="lg"
                                disabled={form.processing}
                                className="w-full"
                            >
                                <Send data-icon="inline-start" />
                                {form.processing ? 'Mengirim Tautan...' : 'Kirim Ulang Email Verifikasi'}
                            </Button>
                        </form>

                        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-4">
                            <Link href="/" className={buttonVariants({ variant: 'ghost', size: 'default' })}>
                                <ArrowLeft className="size-4" />
                                Kembali ke Katalog
                            </Link>
                            <Link
                                href="/profile/unesa"
                                className={buttonVariants({ variant: 'outline', size: 'default' })}
                            >
                                Buka Profil UNESA
                            </Link>
                        </div>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
