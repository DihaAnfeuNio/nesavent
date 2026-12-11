import { Link } from '@inertiajs/react';
import { GraduationCap, MapPin } from '@/components/icons';
import { Badge } from '@/components/ui/badge';
import {
    AUDIENCE_LABELS,
    CAMPUS_LABELS,
    EVENT_STATUS_LABELS,
    FACULTY_LABELS,
    ORDER_STATUS_LABELS,
    ORGANIZER_MEMBER_ROLE_LABELS,
    ORGANIZER_STATUS_LABELS,
} from '@/lib/format';
import { cn } from '@/lib/utils';
import type {
    AudienceType,
    CampusLocation,
    EventStatus,
    Faculty,
    OrderStatus,
    OrganizerMemberRole,
    OrganizerStatus,
} from '@/types/nesavent';

const INTERACTIVE_BADGE_CLASS = 'transition-colors hover:border-primary/50 hover:bg-secondary hover:text-unesa-navy';

function wrapIfLink(href: string | undefined, badge: React.ReactNode) {
    if (!href) return badge;
    return (
        <Link
            href={href}
            className="inline-flex rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
        >
            {badge}
        </Link>
    );
}

export function CampusBadge({ campus, href }: { campus: CampusLocation; href?: string }) {
    return wrapIfLink(
        href,
        <Badge variant="secondary" className={cn(href && 'transition-colors hover:bg-unesa-navy hover:text-white')}>
            <MapPin className="size-3" aria-hidden="true" />
            {CAMPUS_LABELS[campus] ?? campus}
        </Badge>,
    );
}

export function FacultyBadge({ faculty, href }: { faculty: Faculty; href?: string }) {
    return wrapIfLink(
        href,
        <Badge variant="outline" className={cn(href && INTERACTIVE_BADGE_CLASS)}>
            {FACULTY_LABELS[faculty] ?? faculty}
        </Badge>,
    );
}

export function AudienceBadge({ audience, href }: { audience: AudienceType; href?: string }) {
    if (audience === 'unesa_only') {
        return wrapIfLink(
            href,
            <Badge
                variant="gold"
                className={cn(href && 'transition-colors hover:border-unesa-gold hover:bg-amber-200/80')}
            >
                <GraduationCap className="size-3" aria-hidden="true" />
                {AUDIENCE_LABELS.unesa_only}
            </Badge>,
        );
    }
    return wrapIfLink(
        href,
        <Badge variant="outline" className={cn(href && INTERACTIVE_BADGE_CLASS)}>
            {AUDIENCE_LABELS.public}
        </Badge>,
    );
}

export function EventStatusBadge({ status }: { status: EventStatus }) {
    const variant =
        status === 'published'
            ? 'success'
            : status === 'closed'
              ? 'warning'
              : status === 'cancelled'
                ? 'destructive'
                : 'secondary';
    return <Badge variant={variant}>{EVENT_STATUS_LABELS[status] ?? status}</Badge>;
}

export function OrganizerStatusBadge({ status }: { status: OrganizerStatus }) {
    const variant = status === 'approved' ? 'success' : status === 'pending' ? 'warning' : 'destructive';
    return <Badge variant={variant}>{ORGANIZER_STATUS_LABELS[status] ?? status}</Badge>;
}

export function OrganizerMemberRoleBadge({ role }: { role: OrganizerMemberRole }) {
    const variant = role === 'owner' ? 'default' : role === 'manager' ? 'secondary' : 'outline';
    return <Badge variant={variant}>{ORGANIZER_MEMBER_ROLE_LABELS[role] ?? role}</Badge>;
}

export function OrderStatusBadge({ status }: { status: OrderStatus }) {
    const variant =
        status === 'paid'
            ? 'success'
            : status === 'pending'
              ? 'warning'
              : status === 'cancelled'
                ? 'destructive'
                : 'outline';
    return <Badge variant={variant}>{ORDER_STATUS_LABELS[status] ?? status}</Badge>;
}
