import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    CalendarDays,
    CheckCircle2,
    LayoutDashboard,
    LogIn,
    LogOut,
    Menu,
    ShieldCheck,
    Ticket,
    UserCheck,
    X,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { SharedPageProps } from '@/types/nesavent';

export function AppLayout({ title, children }: { title: string; children: React.ReactNode }) {
    const page = usePage<SharedPageProps>();
    const { auth, status } = page.props;
    const flashToast =
        (page as unknown as { flash?: { toast?: string } }).flash?.toast ?? page.props.toast ?? status ?? null;

    const [mobileOpen, setMobileOpen] = useState(false);
    const [visibleToast, setVisibleToast] = useState<string | null>(flashToast);

    useEffect(() => {
        setVisibleToast(flashToast);
    }, [flashToast]);

    const user = auth?.user ?? null;
    const organizer = auth?.organizer ?? null;
    const isPortalOrganizer =
        organizer !== null && (organizer.status === 'approved' || organizer.status === 'suspended');

    const handleLogout = () => {
        setMobileOpen(false);
        router.post('/logout');
    };

    const currentUrl = page.url;

    return (
        <div className="flex min-h-screen flex-col bg-background text-foreground">
            <Head title={title} />

            <header className="sticky top-0 z-30 border-b border-unesa-navy-deep bg-unesa-navy text-white shadow-sm">
                <div className="mx-auto flex h-16 w-full max-w-7xl items-center justify-between gap-4 px-4 sm:px-6 lg:px-8">
                    <div className="flex items-center gap-6">
                        <Link
                            href="/"
                            className="flex items-center gap-2.5 rounded-lg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                        >
                            <span className="flex size-9 items-center justify-center rounded-lg bg-unesa-gold text-base font-black text-slate-950 shadow-xs">
                                N
                            </span>
                            <div className="flex flex-col leading-none">
                                <span className="text-base font-extrabold tracking-tight text-white">Nesavent</span>
                                <span className="text-[11px] font-medium tracking-wider text-amber-300 uppercase">
                                    UNESA Campus Events
                                </span>
                            </div>
                        </Link>

                        <nav aria-label="Navigasi utama" className="hidden items-center gap-1 md:flex">
                            <Link
                                href="/"
                                className={cn(
                                    'inline-flex h-10 items-center gap-1.5 rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold',
                                    currentUrl === '/' || currentUrl.startsWith('/events')
                                        ? 'bg-white/15 text-white'
                                        : 'text-slate-200 hover:bg-white/10 hover:text-white',
                                )}
                            >
                                <CalendarDays className="size-4" aria-hidden="true" />
                                Katalog Event
                            </Link>

                            {user && (
                                <Link
                                    href="/tickets"
                                    className={cn(
                                        'inline-flex h-10 items-center gap-1.5 rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold',
                                        currentUrl.startsWith('/tickets') || currentUrl.startsWith('/orders')
                                            ? 'bg-white/15 text-white'
                                            : 'text-slate-200 hover:bg-white/10 hover:text-white',
                                    )}
                                >
                                    <Ticket className="size-4" aria-hidden="true" />
                                    Tiket Saya
                                </Link>
                            )}

                            {user && isPortalOrganizer && (
                                <Link
                                    href="/organizer"
                                    className={cn(
                                        'inline-flex h-10 items-center gap-1.5 rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold',
                                        currentUrl.startsWith('/organizer')
                                            ? 'bg-white/15 text-white'
                                            : 'text-slate-200 hover:bg-white/10 hover:text-white',
                                    )}
                                >
                                    <LayoutDashboard className="size-4" aria-hidden="true" />
                                    Portal Organizer
                                </Link>
                            )}

                            {user && !isPortalOrganizer && user.role !== 'admin' && (
                                <Link
                                    href="/organizer/apply"
                                    className={cn(
                                        'inline-flex h-10 items-center gap-1.5 rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold',
                                        currentUrl.startsWith('/organizer/apply')
                                            ? 'bg-white/15 text-white'
                                            : 'text-slate-200 hover:bg-white/10 hover:text-white',
                                    )}
                                >
                                    <LayoutDashboard className="size-4" aria-hidden="true" />
                                    Ajukan Organizer
                                </Link>
                            )}

                            {user?.role === 'admin' && (
                                <Link
                                    href="/admin"
                                    className={cn(
                                        'inline-flex h-10 items-center gap-1.5 rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold',
                                        currentUrl.startsWith('/admin')
                                            ? 'bg-white/15 text-white'
                                            : 'text-slate-200 hover:bg-white/10 hover:text-white',
                                    )}
                                >
                                    <ShieldCheck className="size-4" aria-hidden="true" />
                                    Panel Admin
                                </Link>
                            )}
                        </nav>
                    </div>

                    <div className="hidden items-center gap-2.5 md:flex">
                        {user ? (
                            <>
                                <Link
                                    href="/profile/unesa"
                                    className="inline-flex h-9 items-center gap-2 rounded-lg border border-white/15 bg-white/10 px-3 text-sm font-medium text-white transition-colors hover:bg-white/20"
                                >
                                    <UserCheck className="size-4 text-amber-300" />
                                    <span className="max-w-36 truncate">{user.name}</span>
                                    {user.is_unesa_eligible && (
                                        <Badge variant="gold" className="px-1.5 py-0 text-[10px]">
                                            UNESA
                                        </Badge>
                                    )}
                                </Link>
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    onClick={handleLogout}
                                    className="text-slate-200 hover:bg-white/10 hover:text-white"
                                >
                                    <LogOut data-icon="inline-start" />
                                    Keluar
                                </Button>
                            </>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className={cn(
                                        buttonVariants({ variant: 'ghost', size: 'sm' }),
                                        'text-white hover:bg-white/10 hover:text-white',
                                    )}
                                >
                                    <LogIn className="size-4" />
                                    Masuk
                                </Link>
                                <Link href="/register" className={buttonVariants({ variant: 'gold', size: 'sm' })}>
                                    Daftar Akun
                                </Link>
                            </>
                        )}
                    </div>

                    <button
                        type="button"
                        aria-label={mobileOpen ? 'Tutup menu navigasi' : 'Buka menu navigasi'}
                        aria-expanded={mobileOpen}
                        onClick={() => setMobileOpen((prev) => !prev)}
                        className="inline-flex h-11 cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-white/15 bg-white/10 px-3 text-xs font-semibold text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold md:hidden"
                    >
                        {mobileOpen ? (
                            <X className="size-4" aria-hidden="true" />
                        ) : (
                            <Menu className="size-4" aria-hidden="true" />
                        )}
                        <span>{mobileOpen ? 'Tutup' : 'Menu'}</span>
                    </button>
                </div>

                {mobileOpen && (
                    <div className="border-t border-white/10 bg-unesa-navy-deep px-4 py-4 md:hidden">
                        <nav aria-label="Navigasi seluler" className="flex flex-col gap-1.5">
                            <Link
                                href="/"
                                onClick={() => setMobileOpen(false)}
                                className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                            >
                                <CalendarDays className="size-4" />
                                Katalog Event
                            </Link>
                            {user ? (
                                <>
                                    <Link
                                        href="/tickets"
                                        onClick={() => setMobileOpen(false)}
                                        className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                                    >
                                        <Ticket className="size-4" />
                                        Tiket Saya
                                    </Link>
                                    {isPortalOrganizer ? (
                                        <Link
                                            href="/organizer"
                                            onClick={() => setMobileOpen(false)}
                                            className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                                        >
                                            <LayoutDashboard className="size-4" />
                                            Portal Organizer
                                        </Link>
                                    ) : (
                                        user.role !== 'admin' && (
                                            <Link
                                                href="/organizer/apply"
                                                onClick={() => setMobileOpen(false)}
                                                className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                                            >
                                                <LayoutDashboard className="size-4" />
                                                Ajukan Organizer
                                            </Link>
                                        )
                                    )}
                                    {user.role === 'admin' && (
                                        <Link
                                            href="/admin"
                                            onClick={() => setMobileOpen(false)}
                                            className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                                        >
                                            <ShieldCheck className="size-4" />
                                            Panel Admin
                                        </Link>
                                    )}
                                    <Link
                                        href="/profile/unesa"
                                        onClick={() => setMobileOpen(false)}
                                        className="flex h-11 items-center justify-between rounded-lg px-3 text-sm font-medium text-white hover:bg-white/10"
                                    >
                                        <span className="flex items-center gap-2.5">
                                            <UserCheck className="size-4 text-amber-300" />
                                            Profil UNESA ({user.name})
                                        </span>
                                        {user.is_unesa_eligible && <Badge variant="gold">UNESA</Badge>}
                                    </Link>
                                    <button
                                        type="button"
                                        onClick={handleLogout}
                                        className="flex h-11 items-center gap-2.5 rounded-lg px-3 text-left text-sm font-medium text-red-200 hover:bg-white/10"
                                    >
                                        <LogOut className="size-4" />
                                        Keluar
                                    </button>
                                </>
                            ) : (
                                <div className="mt-2 flex flex-col gap-2">
                                    <Link
                                        href="/login"
                                        onClick={() => setMobileOpen(false)}
                                        className={cn(
                                            buttonVariants({ variant: 'outline' }),
                                            'h-11 border-white/20 bg-white/10 text-white',
                                        )}
                                    >
                                        Masuk
                                    </Link>
                                    <Link
                                        href="/register"
                                        onClick={() => setMobileOpen(false)}
                                        className={cn(buttonVariants({ variant: 'gold' }), 'h-11')}
                                    >
                                        Daftar Akun
                                    </Link>
                                </div>
                            )}
                        </nav>
                    </div>
                )}
            </header>

            {visibleToast && (
                <div className="mx-auto mt-4 w-full max-w-7xl px-4 sm:px-6 lg:px-8">
                    <div
                        role="status"
                        className="flex items-center justify-between gap-3 rounded-xl border border-emerald-300 bg-emerald-50 px-4 py-3 text-sm font-medium text-emerald-950 shadow-2xs"
                    >
                        <div className="flex items-center gap-2.5">
                            <CheckCircle2 className="size-5 shrink-0 text-emerald-600" />
                            <span>{visibleToast}</span>
                        </div>
                        <button
                            type="button"
                            aria-label="Tutup notifikasi"
                            onClick={() => setVisibleToast(null)}
                            className="inline-flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-lg text-emerald-800 hover:bg-emerald-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-700"
                        >
                            <X className="size-4" aria-hidden="true" />
                        </button>
                    </div>
                </div>
            )}

            <main className="mx-auto w-full max-w-7xl flex-1 px-4 py-6 sm:px-6 sm:py-8 lg:px-8">{children}</main>

            <footer className="border-t border-border bg-card py-6 text-xs text-muted-foreground">
                <div className="mx-auto flex w-full max-w-7xl flex-col items-start justify-between gap-2 px-4 sm:flex-row sm:items-center sm:px-6 lg:px-8">
                    <p className="font-semibold text-foreground">
                        Nesavent: Platform Tiket &amp; Event Kampus Universitas Negeri Surabaya
                    </p>
                    <p>
                        Kampus 1 Ketintang • Kampus 2 Lidah Wetan • Kampus 3 Moestopo • Kampus 5 Magetan • Hybrid/Online
                    </p>
                </div>
            </footer>
        </div>
    );
}
