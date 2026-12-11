import { Link, usePage } from '@inertiajs/react';
import { Building2, CalendarPlus, LayoutDashboard, ShieldCheck, Users } from '@/components/icons';
import { AppLayout } from '@/layouts/AppLayout';
import { cn } from '@/lib/utils';
import type { SharedPageProps } from '@/types/nesavent';

export function DashboardLayout({
    title,
    mode,
    children,
}: {
    title: string;
    mode: 'organizer' | 'admin';
    children: React.ReactNode;
}) {
    const page = usePage<SharedPageProps>();
    const currentUrl = page.url;
    const organizer = page.props.auth?.organizer;
    const memberRole = organizer?.member_role ?? 'scanner_staff';
    const canManageEvents = memberRole === 'owner' || memberRole === 'manager';
    const canManageTeam = memberRole === 'owner';

    const links =
        mode === 'admin'
            ? [
                  {
                      href: '/admin',
                      label: 'Dashboard Moderasi',
                      icon: ShieldCheck,
                      active: currentUrl === '/admin',
                  },
              ]
            : [
                  {
                      href: '/organizer',
                      label: 'Semua Event',
                      icon: LayoutDashboard,
                      active: currentUrl === '/organizer',
                  },
                  ...(organizer?.status === 'approved' && canManageEvents
                      ? [
                            {
                                href: '/organizer/events/create',
                                label: 'Buat Event Baru',
                                icon: CalendarPlus,
                                active: currentUrl === '/organizer/events/create',
                            },
                        ]
                      : []),
                  ...(canManageTeam && (organizer?.status === 'approved' || organizer?.status === 'suspended')
                      ? [
                            {
                                href: '/organizer/team',
                                label: 'Tim Panitia',
                                icon: Users,
                                active: currentUrl.startsWith('/organizer/team'),
                            },
                        ]
                      : []),
                  ...(canManageTeam && organizer?.status === 'approved'
                      ? [
                            {
                                href: '/organizer/profile',
                                label: 'Profil Organisasi',
                                icon: Building2,
                                active: currentUrl.startsWith('/organizer/profile'),
                            },
                        ]
                      : []),
              ];

    return (
        <AppLayout title={title} hostContext="dashboard">
            <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
                    <div>
                        <p className="text-xs font-semibold tracking-wider text-primary uppercase">
                            {mode === 'admin' ? 'Administrasi Platform UNESA' : 'Portal Penyelenggara Event UNESA'}
                        </p>
                        <h1 className="text-2xl font-extrabold tracking-tight text-foreground">{title}</h1>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        {links.map((item) => {
                            const Icon = item.icon;
                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={item.active ? 'page' : undefined}
                                    className={cn(
                                        'inline-flex h-11 items-center gap-2 rounded-lg border px-3.5 text-sm font-semibold transition-colors',
                                        item.active
                                            ? 'border-primary bg-primary text-primary-foreground'
                                            : 'border-border bg-card text-foreground hover:bg-muted',
                                    )}
                                >
                                    <Icon className="size-4" aria-hidden="true" />
                                    {item.label}
                                </Link>
                            );
                        })}
                    </div>
                </div>

                {children}
            </div>
        </AppLayout>
    );
}
