import { Link, usePage } from '@inertiajs/react';
import type { MouseEvent, ReactNode } from 'react';
import type { SharedDomainsProp, SharedPageProps } from '@/types/nesavent';

export type HostSide = 'public' | 'dashboard';

export function inferHostContext(currentUrl: string): HostSide {
    const pathname = currentUrl.split(/[?#]/, 1)[0] ?? '/';
    if (
        pathname === '/organizer' ||
        pathname.startsWith('/organizer/') ||
        pathname === '/admin' ||
        pathname.startsWith('/admin/')
    ) {
        return 'dashboard';
    }
    return 'public';
}

export function getTargetSide(href: string): HostSide | 'shared' {
    const pathname = href.split(/[?#]/, 1)[0] ?? '/';
    if (
        pathname === '/organizer' ||
        pathname.startsWith('/organizer/') ||
        pathname === '/admin' ||
        pathname.startsWith('/admin/')
    ) {
        return 'dashboard';
    }
    if (
        pathname === '/' ||
        pathname === '/events' ||
        pathname.startsWith('/events/') ||
        pathname === '/calendar' ||
        pathname.startsWith('/calendar/') ||
        pathname === '/tickets' ||
        pathname.startsWith('/tickets/') ||
        pathname === '/orders' ||
        pathname.startsWith('/orders/') ||
        pathname === '/organizers' ||
        pathname.startsWith('/organizers/') ||
        pathname === '/certificates' ||
        pathname.startsWith('/certificates/') ||
        pathname === '/saved' ||
        pathname.startsWith('/saved/') ||
        pathname === '/buat-event' ||
        pathname.startsWith('/buat-event/') ||
        pathname === '/bantuan' ||
        pathname.startsWith('/bantuan/') ||
        pathname === '/tentang' ||
        pathname.startsWith('/tentang/') ||
        pathname === '/privacy' ||
        pathname.startsWith('/privacy/') ||
        pathname === '/terms' ||
        pathname.startsWith('/terms/')
    ) {
        return 'public';
    }
    return 'shared';
}

export function resolveCrossHostHref(
    href: string,
    domains: SharedDomainsProp | undefined,
    hostContext: HostSide,
): { url: string; external: boolean } {
    if (!domains?.is_subdomain_split) {
        return { url: href, external: false };
    }
    const target = getTargetSide(href);
    if (target === 'shared' || target === hostContext) {
        return { url: href, external: false };
    }
    const origin = target === 'dashboard' ? domains.dashboard_origin : domains.public_origin;
    return { url: `${origin}${href}`, external: true };
}

type DomainLinkProps = {
    href: string;
    hostContext?: HostSide;
    className?: string;
    'aria-current'?: 'page' | 'step' | 'location' | 'date' | 'time' | boolean;
    onClick?: (event: MouseEvent<Element>) => void;
    children: ReactNode;
};

export function DomainLink({ href, hostContext, children, ...props }: DomainLinkProps) {
    const page = usePage<SharedPageProps>();
    const domains = page.props.domains;
    const effectiveContext: HostSide =
        domains?.is_dashboard_host !== undefined
            ? domains.is_dashboard_host
                ? 'dashboard'
                : 'public'
            : (hostContext ?? inferHostContext(page.url));
    const { url, external } = resolveCrossHostHref(href, domains, effectiveContext);

    if (external) {
        return (
            <a href={url} {...props}>
                {children}
            </a>
        );
    }

    return (
        <Link href={url} {...props}>
            {children}
        </Link>
    );
}
