import { GraduationCap, MapPin } from 'lucide-react';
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
import type {
    AudienceType,
    CampusLocation,
    EventStatus,
    Faculty,
    OrderStatus,
    OrganizerMemberRole,
    OrganizerStatus,
} from '@/types/nesavent';

export function CampusBadge({ campus }: { campus: CampusLocation }) {
    return (
        <Badge variant="secondary">
            <MapPin className="size-3" />
            {CAMPUS_LABELS[campus] ?? campus}
        </Badge>
    );
}

export function FacultyBadge({ faculty }: { faculty: Faculty }) {
    return <Badge variant="outline">{FACULTY_LABELS[faculty] ?? faculty}</Badge>;
}

export function AudienceBadge({ audience }: { audience: AudienceType }) {
    if (audience === 'unesa_only') {
        return (
            <Badge variant="gold">
                <GraduationCap className="size-3" />
                {AUDIENCE_LABELS.unesa_only}
            </Badge>
        );
    }
    return <Badge variant="outline">{AUDIENCE_LABELS.public}</Badge>;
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
