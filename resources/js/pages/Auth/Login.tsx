import { Head, usePage } from '@inertiajs/react';
import { AlertCircle, ArrowLeft, GraduationCap, QrCode, Ticket } from 'lucide-react';
import { DomainLink } from '@/components/DomainLink';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { buttonVariants } from '@/components/ui/button';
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

const HIGHLIGHTS = [
    {
        icon: Ticket,
        title: 'E-Tiket QR & Unduh PNG',
        description: 'Tiket terbit otomatis setelah konfirmasi pembayaran QRIS dan dapat disimpan sebagai gambar.',
    },
    {
        icon: GraduationCap,
        title: 'Verifikasi Civitas UNESA Otomatis',
        description: 'Email Google @mhs.unesa.ac.id dan @unesa.ac.id langsung memenuhi syarat acara khusus kampus.',
    },
    {
        icon: QrCode,
        title: 'Portal Panitia & Check-In Gerbang',
        description: 'Kelola kuota tier, tim panitia, dan pemindaian tiket cepat dari satu akun Google yang sama.',
    },
] as const;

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
        <div className="flex min-h-screen flex-col bg-background text-foreground lg:flex-row">
            <Head title="Masuk" />

            <aside className="hidden bg-unesa-navy p-10 text-white lg:flex lg:w-[46%] lg:flex-col lg:justify-between xl:p-14">
                <div>
                    <DomainLink
                        href="/"
                        className="inline-flex items-center gap-2.5 rounded-lg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                    >
                        <span className="relative flex size-9 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-white text-base font-black text-unesa-navy">
                            N
                            <span className="absolute inset-x-0 bottom-0 h-1 bg-unesa-gold" aria-hidden="true" />
                        </span>
                        <span className="text-lg font-extrabold tracking-tight text-white">Nesavent</span>
                    </DomainLink>
                </div>

                <div className="my-auto max-w-md space-y-8 py-10">
                    <div className="space-y-3">
                        <div className="h-1 w-12 rounded-xs bg-unesa-gold" aria-hidden="true" />
                        <p className="text-3xl leading-snug font-extrabold tracking-tight text-white">
                            Satu akun Google untuk tiket dan agenda kampus UNESA.
                        </p>
                    </div>

                    <ul className="space-y-5">
                        {HIGHLIGHTS.map((item) => {
                            const Icon = item.icon;
                            return (
                                <li key={item.title} className="flex items-start gap-3.5">
                                    <span className="mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-lg border border-white/15 bg-white/10 text-amber-300">
                                        <Icon className="size-4" aria-hidden="true" />
                                    </span>
                                    <div className="space-y-0.5">
                                        <p className="text-sm font-bold text-white">{item.title}</p>
                                        <p className="text-xs leading-relaxed text-slate-300">{item.description}</p>
                                    </div>
                                </li>
                            );
                        })}
                    </ul>
                </div>

                <p className="text-xs text-slate-300">
                    Proyek independen komunitas kampus. Tidak berafiliasi secara resmi dengan Universitas Negeri
                    Surabaya.
                </p>
            </aside>

            <div className="flex flex-1 flex-col justify-between p-6 sm:p-10">
                <header className="flex items-center justify-between gap-4">
                    <DomainLink
                        href="/"
                        className="inline-flex min-h-11 items-center gap-2 rounded-lg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary lg:hidden"
                    >
                        <span className="relative flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-unesa-navy text-sm font-black text-white">
                            N
                            <span className="absolute inset-x-0 bottom-0 h-1 bg-unesa-gold" aria-hidden="true" />
                        </span>
                        <span className="text-base font-extrabold tracking-tight text-unesa-navy">Nesavent</span>
                    </DomainLink>

                    <DomainLink
                        href="/"
                        className="ml-auto inline-flex min-h-11 items-center gap-2 rounded-lg px-3 text-sm font-semibold text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                    >
                        <ArrowLeft className="size-4" aria-hidden="true" />
                        <span>Kembali ke Beranda</span>
                    </DomainLink>
                </header>

                <main className="mx-auto my-auto flex w-full max-w-sm flex-col gap-6 py-8">
                    <div className="space-y-2">
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground sm:text-3xl">
                            Masuk ke Nesavent
                        </h1>
                        <p className="text-sm leading-relaxed text-muted-foreground">
                            Gunakan akun Google untuk memesan tiket event atau mengelola acara organisasi.
                        </p>
                    </div>

                    {status && (
                        <Alert variant="warning">
                            <AlertCircle aria-hidden="true" />
                            <div className="flex flex-col gap-1">
                                <AlertTitle>Tidak Dapat Masuk</AlertTitle>
                                <AlertDescription>{status}</AlertDescription>
                            </div>
                        </Alert>
                    )}

                    <a
                        href="/auth/google/redirect"
                        className={cn(
                            buttonVariants({ variant: 'outline', size: 'lg' }),
                            'min-h-12 w-full rounded-xl border-border bg-card px-5 text-sm font-bold text-foreground shadow-xs transition-colors hover:border-unesa-navy/40 hover:bg-secondary/50 active:scale-[0.99]',
                        )}
                    >
                        <GoogleIcon />
                        <span>Lanjutkan dengan Google</span>
                    </a>

                    <div className="space-y-3 border-t border-border pt-5 text-xs leading-relaxed text-muted-foreground">
                        <div>
                            <p className="font-bold text-foreground">Akun Civitas UNESA</p>
                            <p className="mt-0.5">
                                Email Google{' '}
                                <span className="font-mono font-semibold text-foreground">@mhs.unesa.ac.id</span> atau{' '}
                                <span className="font-mono font-semibold text-foreground">@unesa.ac.id</span> otomatis
                                terverifikasi untuk event khusus civitas.
                            </p>
                        </div>
                        <div>
                            <p className="font-bold text-foreground">Akun Google Pribadi</p>
                            <p className="mt-0.5">
                                Tetap dapat memesan event terbuka dan melengkapi NIM serta Fakultas di Profil UNESA
                                kapan saja.
                            </p>
                        </div>
                    </div>

                    {is_debug && !google_configured && (
                        <p className="rounded-lg border border-border bg-muted/60 px-3.5 py-2.5 text-xs leading-relaxed text-muted-foreground">
                            Mode dev: isi{' '}
                            <code className="font-mono font-semibold text-foreground">GOOGLE_CLIENT_ID</code> dan{' '}
                            <code className="font-mono font-semibold text-foreground">GOOGLE_CLIENT_SECRET</code> pada
                            berkas <code className="font-mono font-semibold text-foreground">.env</code> untuk uji OAuth
                            Google secara langsung.
                        </p>
                    )}
                </main>

                <footer className="text-center text-xs text-muted-foreground lg:hidden">
                    Proyek independen komunitas kampus. Tidak berafiliasi secara resmi dengan Universitas Negeri
                    Surabaya.
                </footer>
                <div className="hidden h-6 lg:block" aria-hidden="true" />
            </div>
        </div>
    );
}
