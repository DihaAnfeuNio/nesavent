import { usePage } from '@inertiajs/react';
import { AlertCircle } from 'lucide-react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';
import { cn } from '@/lib/utils';
import type { SharedPageProps } from '@/types/nesavent';

function GoogleIcon() {
    return (
        <svg className="size-5 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
            <path
                fill="#4285F4"
                d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"
            />
            <path
                fill="#34A853"
                d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"
            />
            <path
                fill="#FBBC05"
                d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l2.85-2.22.81-.62z"
            />
            <path
                fill="#EA4335"
                d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"
            />
        </svg>
    );
}

export default function Login({
    google_configured = false,
    is_debug = false,
}: {
    google_configured?: boolean;
    is_debug?: boolean;
}) {
    const page = usePage<SharedPageProps>();
    const status = page.props.status;

    return (
        <AppLayout title="Masuk Akun" hideStatusToast>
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
                        <CardDescription>
                            Masuk satu klik dengan akun Google untuk memesan tiket dan mengelola agenda.
                        </CardDescription>
                    </CardHeader>

                    <CardContent className="flex flex-col gap-5 pt-6">
                        {status && (
                            <Alert variant="warning">
                                <AlertCircle aria-hidden="true" />
                                <div className="flex flex-col gap-1">
                                    <AlertTitle>Tidak Dapat Masuk</AlertTitle>
                                    <AlertDescription>{status}</AlertDescription>
                                </div>
                            </Alert>
                        )}

                        {is_debug && !google_configured && (
                            <Alert variant="warning">
                                <AlertCircle aria-hidden="true" />
                                <div className="flex flex-col gap-1">
                                    <AlertTitle>OAuth Google Belum Dikonfigurasi</AlertTitle>
                                    <AlertDescription>
                                        Atur <code className="font-mono font-semibold">GOOGLE_CLIENT_ID</code> dan{' '}
                                        <code className="font-mono font-semibold">GOOGLE_CLIENT_SECRET</code> pada
                                        berkas <code className="font-mono font-semibold">.env</code> untuk mencoba
                                        aliran Google secara lokal.
                                    </AlertDescription>
                                </div>
                            </Alert>
                        )}

                        <a
                            href="/auth/google/redirect"
                            className={cn(
                                buttonVariants({ variant: 'outline', size: 'lg' }),
                                'min-h-12 w-full border-border bg-card font-bold text-foreground shadow-xs hover:border-primary/40 hover:bg-secondary/50',
                            )}
                        >
                            <GoogleIcon />
                            <span>Lanjutkan dengan Google</span>
                        </a>

                        <div className="rounded-xl border border-border bg-muted/40 p-3.5 text-xs leading-relaxed text-muted-foreground">
                            Akun Google dengan email{' '}
                            <span className="font-mono font-semibold text-foreground">@mhs.unesa.ac.id</span> atau{' '}
                            <span className="font-mono font-semibold text-foreground">@unesa.ac.id</span> otomatis
                            terverifikasi untuk event khusus civitas UNESA. Pengguna akun Gmail pribadi tetap dapat
                            mengikuti event terbuka dan melengkapi profil UNESA kapan saja.
                        </div>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
