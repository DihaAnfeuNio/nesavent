import { Head, Link, router, usePage } from '@inertiajs/react';
import { CheckCircle2, Menu, X } from '@/components/icons';
import { useEffect, useState } from 'react';
import { DomainLink, type HostSide, inferHostContext } from '@/components/DomainLink';
import { cn } from '@/lib/utils';
import type { SharedPageProps } from '@/types/nesavent';

function getUserInitials(name: string): string {
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) return 'U';
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
}

export function AppLayout({
    title,
    hideStatusToast = false,
    hostContext,
    children,
}: {
    title: string;
    hideStatusToast?: boolean;
    hostContext?: HostSide;
    children: React.ReactNode;
}) {
    const page = usePage<SharedPageProps>();
    const { auth, status } = page.props;
    const effectiveHostContext = hostContext ?? inferHostContext(page.url);
    const flashToast =
        (page as unknown as { flash?: { toast?: string } }).flash?.toast ??
        page.props.toast ??
        (hideStatusToast ? null : status) ??
        null;

    const [mobileOpen, setMobileOpen] = useState(false);
    const [visibleToast, setVisibleToast] = useState<string | null>(flashToast);
    const [toastPaused, setToastPaused] = useState(false);

    const currentUrl = page.url;

    useEffect(() => {
        setVisibleToast(flashToast);
    }, [flashToast]);

    useEffect(() => {
        if (!visibleToast || toastPaused) return;
        const timer = window.setTimeout(() => {
            setVisibleToast(null);
        }, 5000);
        return () => window.clearTimeout(timer);
    }, [visibleToast, toastPaused]);

    useEffect(() => {
        setMobileOpen(false);
    }, [currentUrl]);

    useEffect(() => {
        if (!mobileOpen) return;
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setMobileOpen(false);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [mobileOpen]);

    const user = auth?.user ?? null;
    const organizer = auth?.organizer ?? null;
    const hasPortalRole =
        organizer?.member_role === undefined ||
        organizer?.member_role === null ||
        organizer.member_role === 'owner' ||
        organizer.member_role === 'manager' ||
        organizer.member_role === 'scanner_staff';
    const isPortalOrganizer =
        organizer !== null && (organizer.status === 'approved' || organizer.status === 'suspended') && hasPortalRole;

    const handleLogout = () => {
        setMobileOpen(false);
        router.post('/logout');
    };

    const navItems: Array<{ href: string; label: string; active: boolean }> = [
        {
            href: '/',
            label: 'Beranda',
            active: currentUrl === '/',
        },
        {
            href: '/events',
            label: 'Katalog Event',
            active: currentUrl.startsWith('/events'),
        },
        {
            href: '/calendar',
            label: 'Kalender',
            active: currentUrl.startsWith('/calendar'),
        },
        {
            href: '/organizers',
            label: 'Penyelenggara',
            active: currentUrl.startsWith('/organizers'),
        },
    ];

    if (user) {
        navItems.push({
            href: '/tickets',
            label: 'Tiket Saya',
            active: currentUrl.startsWith('/tickets') || currentUrl.startsWith('/orders'),
        });
        if (isPortalOrganizer) {
            navItems.push({
                href: '/organizer',
                label: 'Portal Organizer',
                active: currentUrl.startsWith('/organizer') && !currentUrl.startsWith('/organizer/apply'),
            });
        } else if (user.role !== 'admin') {
            navItems.push({
                href: '/organizer/apply',
                label: 'Ajukan Organizer',
                active: currentUrl.startsWith('/organizer/apply'),
            });
        }
        if (user.role === 'admin') {
            navItems.push({
                href: '/admin',
                label: 'Panel Admin',
                active: currentUrl.startsWith('/admin'),
            });
        }
    }

    const campusFooterLinks = [
        { href: '/events?campus=ketintang', label: 'Kampus 1 Ketintang' },
        { href: '/events?campus=lidah_wetan', label: 'Kampus 2 Lidah Wetan' },
        { href: '/events?campus=moestopo', label: 'Kampus 3 Moestopo' },
        { href: '/events?campus=magetan', label: 'Kampus 5 Magetan' },
        { href: '/events?campus=online', label: 'Online / Hybrid' },
    ];

    return (
        <div className="flex min-h-screen flex-col bg-background text-foreground">
            <Head title={title} />

            <a
                href="#main-content"
                className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-lg focus:bg-unesa-navy focus:px-4 focus:py-2.5 focus:text-sm focus:font-semibold focus:text-white focus:outline-2 focus:outline-offset-2 focus:outline-unesa-gold"
            >
                Langsung ke konten utama
            </a>

            <header className="sticky top-0 z-30 border-t-[3px] border-t-unesa-navy border-b border-border bg-card/95 backdrop-blur-xs">
                <div className="mx-auto flex h-16 w-full max-w-7xl items-center justify-between gap-6 px-4 sm:px-6 lg:px-8">
                    <div className="flex items-center gap-8">
                        <DomainLink
                            href="/"
                            hostContext={effectiveHostContext}
                            className="flex shrink-0 items-center gap-2.5 rounded-lg focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                        >
                            <img
                                src="/logo.webp"
                                alt=""
                                width={36}
                                height={36}
                                className="size-9 shrink-0 object-contain"
                            />
                            <div className="flex items-baseline gap-2.5">
                                <span className="text-[17px] font-extrabold tracking-tight text-unesa-navy">
                                    Nesavent
                                </span>
                                <span className="hidden border-l border-border pl-2.5 text-xs font-medium text-muted-foreground sm:inline">
                                    Agenda UNESA
                                </span>
                            </div>
                        </DomainLink>

                        <nav aria-label="Navigasi utama" className="hidden h-16 items-center gap-1 lg:flex">
                            {navItems.map((item) => (
                                <DomainLink
                                    key={item.href}
                                    href={item.href}
                                    hostContext={effectiveHostContext}
                                    aria-current={item.active ? 'page' : undefined}
                                    className={cn(
                                        item.active
                                            ? 'relative inline-flex h-16 items-center px-3 text-sm font-bold text-unesa-navy after:absolute after:inset-x-3 after:bottom-0 after:h-0.5 after:bg-unesa-navy focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-primary'
                                            : 'inline-flex h-10 items-center rounded-lg px-3 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted/70 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary',
                                    )}
                                >
                                    {item.label}
                                </DomainLink>
                            ))}
                        </nav>
                    </div>

                    <div className="hidden items-center gap-2 lg:flex">
                        {user ? (
                            <>
                                <Link
                                    href="/profile/unesa"
                                    aria-current={currentUrl.startsWith('/profile') ? 'page' : undefined}
                                    className={cn(
                                        'inline-flex h-10 items-center gap-2 rounded-lg border bg-background px-2.5 text-sm font-semibold text-foreground transition-colors hover:border-primary/40 hover:bg-secondary/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary',
                                        currentUrl.startsWith('/profile')
                                            ? 'border-primary/50 bg-secondary/50'
                                            : 'border-border',
                                    )}
                                >
                                    <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-unesa-navy text-[11px] font-bold text-white">
                                        {getUserInitials(user.name)}
                                    </span>
                                    <span className="max-w-36 truncate">{user.name}</span>
                                    {user.is_unesa_eligible && (
                                        <span className="rounded-sm bg-unesa-gold-soft px-1.5 py-0.5 text-[10px] font-bold text-accent-foreground">
                                            UNESA
                                        </span>
                                    )}
                                </Link>
                                <button
                                    type="button"
                                    onClick={handleLogout}
                                    className="inline-flex h-10 cursor-pointer items-center rounded-lg px-3 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    Keluar
                                </button>
                            </>
                        ) : (
                            <div className="flex items-center gap-2">
                                <DomainLink
                                    href="/buat-event"
                                    hostContext={effectiveHostContext}
                                    aria-current={currentUrl.startsWith('/buat-event') ? 'page' : undefined}
                                    className="inline-flex h-10 items-center rounded-lg border border-border bg-background px-3.5 text-sm font-semibold text-foreground transition-colors hover:border-primary/40 hover:bg-secondary/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    Buat Event
                                </DomainLink>
                                <Link
                                    href="/login"
                                    className="inline-flex h-10 items-center rounded-lg bg-unesa-navy px-4 text-sm font-semibold text-white transition-colors hover:bg-unesa-navy-deep focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                >
                                    Masuk
                                </Link>
                            </div>
                        )}
                    </div>

                    <button
                        type="button"
                        aria-label={mobileOpen ? 'Tutup menu navigasi' : 'Buka menu navigasi'}
                        aria-expanded={mobileOpen}
                        aria-controls="mobile-nav-panel"
                        onClick={() => setMobileOpen((prev) => !prev)}
                        className="inline-flex h-11 cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-border bg-card px-3 text-xs font-semibold text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary lg:hidden"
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
                    <div id="mobile-nav-panel" className="border-t border-border bg-card px-4 py-4 shadow-sm lg:hidden">
                        <nav aria-label="Navigasi seluler">
                            <ul className="flex flex-col gap-1">
                                {navItems.map((item) => (
                                    <li key={item.href}>
                                        <DomainLink
                                            href={item.href}
                                            hostContext={effectiveHostContext}
                                            aria-current={item.active ? 'page' : undefined}
                                            onClick={() => setMobileOpen(false)}
                                            className={cn(
                                                'flex min-h-11 items-center rounded-lg px-3.5 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary',
                                                item.active
                                                    ? 'border-l-2 border-unesa-navy bg-secondary/80 font-bold text-unesa-navy'
                                                    : 'font-medium text-foreground hover:bg-muted',
                                            )}
                                        >
                                            {item.label}
                                        </DomainLink>
                                    </li>
                                ))}
                            </ul>
                        </nav>

                        <div className="mt-3 border-t border-border pt-3">
                            {user ? (
                                <div className="flex flex-col gap-1.5">
                                    <Link
                                        href="/profile/unesa"
                                        aria-current={currentUrl.startsWith('/profile') ? 'page' : undefined}
                                        onClick={() => setMobileOpen(false)}
                                        className="flex min-h-11 items-center justify-between rounded-lg px-3.5 text-sm font-semibold text-foreground hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                    >
                                        <span className="flex items-center gap-2.5">
                                            <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-unesa-navy text-[11px] font-bold text-white">
                                                {getUserInitials(user.name)}
                                            </span>
                                            <span className="truncate">{user.name}</span>
                                        </span>
                                        {user.is_unesa_eligible && (
                                            <span className="rounded-sm bg-unesa-gold-soft px-2 py-0.5 text-[11px] font-bold text-accent-foreground">
                                                UNESA
                                            </span>
                                        )}
                                    </Link>
                                    <button
                                        type="button"
                                        onClick={handleLogout}
                                        className="flex min-h-11 w-full cursor-pointer items-center rounded-lg px-3.5 text-left text-sm font-semibold text-destructive transition-colors hover:bg-red-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-destructive"
                                    >
                                        Keluar
                                    </button>
                                </div>
                            ) : (
                                <div className="flex flex-col gap-2">
                                    <DomainLink
                                        href="/buat-event"
                                        hostContext={effectiveHostContext}
                                        onClick={() => setMobileOpen(false)}
                                        className="inline-flex h-11 w-full items-center justify-center rounded-lg border border-border bg-background text-sm font-semibold text-foreground transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                    >
                                        Buat Event
                                    </DomainLink>
                                    <Link
                                        href="/login"
                                        onClick={() => setMobileOpen(false)}
                                        className="inline-flex h-11 w-full items-center justify-center rounded-lg bg-unesa-navy text-sm font-semibold text-white transition-colors hover:bg-unesa-navy-deep focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                                    >
                                        Masuk
                                    </Link>
                                </div>
                            )}
                        </div>
                    </div>
                )}
            </header>

            {visibleToast && (
                <div
                    role="status"
                    aria-live="polite"
                    onMouseEnter={() => setToastPaused(true)}
                    onMouseLeave={() => setToastPaused(false)}
                    onFocus={() => setToastPaused(true)}
                    onBlur={() => setToastPaused(false)}
                    className="fixed right-4 bottom-4 z-50 w-[calc(100vw-2rem)] max-w-sm sm:right-6 sm:bottom-6"
                >
                    <div className="flex items-start justify-between gap-3 rounded-xl border border-emerald-200 border-l-4 border-l-emerald-600 bg-card px-4 py-3 text-sm font-medium text-foreground shadow-lg ring-1 ring-slate-950/5">
                        <div className="flex items-start gap-2.5">
                            <CheckCircle2 className="mt-0.5 size-5 shrink-0 text-emerald-600" aria-hidden="true" />
                            <span className="leading-snug">{visibleToast}</span>
                        </div>
                        <button
                            type="button"
                            aria-label="Tutup notifikasi"
                            onClick={() => setVisibleToast(null)}
                            className="inline-flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-700"
                        >
                            <X className="size-4" aria-hidden="true" />
                        </button>
                    </div>
                </div>
            )}

            <main id="main-content" className="mx-auto w-full max-w-7xl flex-1 px-4 py-6 sm:px-6 sm:py-8 lg:px-8">
                {children}
            </main>

            <footer className="border-t-2 border-unesa-gold bg-unesa-navy text-slate-200">
                <div className="mx-auto w-full max-w-7xl px-4 py-10 sm:px-6 sm:py-12 lg:px-8">
                    <div className="grid grid-cols-1 gap-8 md:grid-cols-12">
                        <div className="md:col-span-4">
                            <div className="flex items-center gap-2.5">
                                <img
                                    src="/logo.webp"
                                    alt=""
                                    width={32}
                                    height={32}
                                    className="size-8 shrink-0 object-contain"
                                />
                                <span className="text-lg font-extrabold tracking-tight text-white">Nesavent</span>
                            </div>
                            <p className="mt-3 max-w-sm text-sm leading-relaxed text-slate-300">
                                Platform independen untuk menjelajahi agenda dan e-tiket QR kegiatan mahasiswa di
                                lingkungan Universitas Negeri Surabaya.
                            </p>
                            <p className="mt-4 text-xs font-medium text-slate-400">
                                Surabaya &amp; Magetan · Jawa Timur
                            </p>
                        </div>

                        <div className="md:col-span-3">
                            <h2 className="text-xs font-bold tracking-wider text-amber-300 uppercase">Lokasi Kampus</h2>
                            <ul className="mt-3 flex flex-col gap-1.5 text-sm">
                                {campusFooterLinks.map((item) => (
                                    <li key={item.href}>
                                        <DomainLink
                                            href={item.href}
                                            hostContext={effectiveHostContext}
                                            className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                        >
                                            {item.label}
                                        </DomainLink>
                                    </li>
                                ))}
                            </ul>
                        </div>

                        <div className="md:col-span-2">
                            <h2 className="text-xs font-bold tracking-wider text-amber-300 uppercase">Eksplorasi</h2>
                            <ul className="mt-3 flex flex-col gap-1.5 text-sm">
                                <li>
                                    <DomainLink
                                        href="/"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Beranda
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/events"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Katalog Event
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/calendar"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Kalender Event
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/organizers"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Penyelenggara
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/certificates"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Cek Sertifikat
                                    </DomainLink>
                                </li>
                            </ul>
                        </div>

                        <div className="md:col-span-3">
                            <h2 className="text-xs font-bold tracking-wider text-amber-300 uppercase">Informasi</h2>
                            <ul className="mt-3 flex flex-col gap-1.5 text-sm">
                                <li>
                                    <DomainLink
                                        href="/buat-event"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Untuk Panitia
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/bantuan"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Bantuan &amp; FAQ
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/tentang"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Tentang Nesavent
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/privacy"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Kebijakan Privasi
                                    </DomainLink>
                                </li>
                                <li>
                                    <DomainLink
                                        href="/terms"
                                        hostContext={effectiveHostContext}
                                        className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                    >
                                        Syarat &amp; Ketentuan
                                    </DomainLink>
                                </li>
                                {user ? (
                                    <>
                                        <li className="mt-1 border-t border-white/15 pt-2">
                                            <DomainLink
                                                href="/tickets"
                                                hostContext={effectiveHostContext}
                                                className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                            >
                                                Tiket Saya
                                            </DomainLink>
                                        </li>
                                        <li>
                                            <DomainLink
                                                href="/saved"
                                                hostContext={effectiveHostContext}
                                                className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                            >
                                                Event Tersimpan
                                            </DomainLink>
                                        </li>
                                    </>
                                ) : (
                                    <li className="mt-1 border-t border-white/15 pt-2">
                                        <Link
                                            href="/login"
                                            className="inline-block py-1 text-slate-200 transition-colors hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-unesa-gold"
                                        >
                                            Masuk Akun
                                        </Link>
                                    </li>
                                )}
                            </ul>
                        </div>
                    </div>

                    <div className="mt-8 flex flex-col gap-2 border-t border-white/15 pt-6 text-xs text-slate-400 sm:flex-row sm:items-center sm:justify-between">
                        <p>&copy; 2026 Nesavent · Proyek Independen Komunitas Kampus</p>
                        <p>Tidak berafiliasi secara resmi dengan Universitas Negeri Surabaya</p>
                    </div>
                </div>
            </footer>
        </div>
    );
}
