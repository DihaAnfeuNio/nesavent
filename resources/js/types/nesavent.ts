export type CampusLocation = 'ketintang' | 'lidah_wetan' | 'moestopo' | 'magetan' | 'online';

export type Faculty =
    | 'FT'
    | 'FEB'
    | 'FMIPA'
    | 'FISIPOL'
    | 'FH'
    | 'FV'
    | 'FIP'
    | 'FBS'
    | 'FIKK'
    | 'FPsi'
    | 'FK'
    | 'FKP'
    | 'PSDKU'
    | 'LINTAS_FAKULTAS';

export type EventCategory =
    | 'seminar_workshop'
    | 'konser_hiburan'
    | 'kompetisi_lomba'
    | 'olahraga_esport'
    | 'seni_budaya'
    | 'organisasi_pelatihan';

export type AudienceType = 'public' | 'unesa_only';
export type OrgType = 'ukm' | 'bem' | 'dpm' | 'hima' | 'fakultas' | 'komunitas';
export type UserRole = 'user' | 'admin';
export type OrganizerStatus = 'pending' | 'approved' | 'rejected' | 'suspended';
export type OrganizerMemberRole = 'owner' | 'manager' | 'scanner_staff';
export type EventStatus = 'draft' | 'published' | 'closed' | 'cancelled';
export type OrderStatus = 'pending' | 'paid' | 'expired' | 'cancelled';
export type OrderApprovalStatus = 'approved' | 'pending_approval' | 'rejected';
export type TicketStatus = 'valid' | 'cancelled';
export type PayoutStatus = 'pending' | 'approved' | 'paid' | 'rejected';
export type RefundStatus = 'pending' | 'approved' | 'rejected';
export type PaymentMethod = 'simulated_qris' | 'midtrans_qris' | 'xendit_qris' | 'duitku' | 'free';
export type PromoDiscountType = 'fixed_idr' | 'percent';

export interface SelectOption {
    value: string;
    label: string;
}

export interface UnesaReferenceOptions {
    campuses: SelectOption[];
    faculties: SelectOption[];
    categories: SelectOption[];
    audiences: SelectOption[];
    org_types: SelectOption[];
}

export interface AuthUser {
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    role: UserRole;
    nim: string | null;
    faculty: Faculty | null;
    study_program: string | null;
    campus: CampusLocation | null;
    is_unesa_eligible: boolean;
}

export interface AuthOrganizer {
    id: number;
    name: string;
    slug: string;
    status: OrganizerStatus;
    rejection_reason: string | null;
    member_role?: OrganizerMemberRole | null;
}

export interface OrganizerMemberItem {
    id: number;
    organizer_id: number;
    user_id: number;
    role: OrganizerMemberRole;
    invited_by: number | null;
    created_at: string;
    updated_at: string;
    user: {
        id: number;
        name: string;
        email: string;
        nim: string | null;
        faculty: Faculty | null;
    };
    inviter?: {
        id: number;
        name: string;
        email: string;
    } | null;
}

export interface SharedDomainsProp {
    public_origin: string;
    dashboard_origin: string;
    is_subdomain_split: boolean;
    is_dashboard_host?: boolean;
}

export interface SharedPageProps {
    [key: string]: unknown;
    name: string;
    auth: {
        user: AuthUser | null;
        organizer: AuthOrganizer | null;
    };
    domains?: SharedDomainsProp;
    status: string | null;
    toast?: string | null;
    errors: Record<string, string>;
}

export interface PublicOrganizerSummary {
    id: number;
    name: string;
    slug: string;
    org_type: OrgType;
    faculty: Faculty | null;
    campus_location: CampusLocation;
    logo_path?: string | null;
    status: OrganizerStatus;
}

export interface PublicOrganizerProfile extends PublicOrganizerSummary {
    description: string;
    contact_info: string;
}

export interface PublicOrganizerDirectoryItem {
    id: number;
    name: string;
    slug: string;
    org_type: OrgType;
    faculty: Faculty | null;
    campus_location: CampusLocation;
    logo_path?: string | null;
    description: string;
    upcoming_event_count: number;
    total_event_count: number;
}

export interface CalendarEventItem {
    id: number;
    title: string;
    slug: string;
    category: EventCategory;
    campus_location: CampusLocation;
    venue_name: string;
    start_at: string;
    end_at: string;
    start_date_iso: string;
    end_date_iso: string;
    start_time_wib: string;
    organizer_name: string;
    min_price_idr: number | null;
    has_free_tier: boolean;
}

export interface PublicTier {
    id: number;
    name: string;
    description: string | null;
    price_idr: number;
    quota: number;
    sold_count: number;
    reserved_count: number;
    available_quota: number;
    max_per_order: number;
    sales_start_at: string | null;
    sales_end_at: string | null;
    is_active: boolean;
    sort_order: number;
}

export interface PublicEventCard {
    id: number;
    title: string;
    slug: string;
    summary: string;
    poster_path: string | null;
    category: EventCategory;
    campus_location: CampusLocation;
    faculty: Faculty;
    venue_name: string;
    audience_type: AudienceType;
    start_at: string;
    end_at: string;
    status: EventStatus;
    organizer: PublicOrganizerSummary;
    min_price_idr: number | null;
    has_free_tier: boolean;
    available_quota: number;
    tiers: PublicTier[];
}

export interface PublicEventDetail {
    id: number;
    organizer_id: number;
    title: string;
    slug: string;
    summary: string;
    description: string;
    poster_path: string | null;
    category: EventCategory;
    campus_location: CampusLocation;
    faculty: Faculty;
    venue_name: string;
    audience_type: AudienceType;
    start_at: string;
    end_at: string;
    status: EventStatus;
    certificate_enabled?: boolean;
    certificate_title_override?: string | null;
    certificate_bg_path?: string | null;
    requires_approval?: boolean;
    custom_fields?: CustomRegistrationField[];
    created_at: string;
    updated_at: string;
    organizer: PublicOrganizerSummary;
}

export interface CustomRegistrationField {
    key: string;
    label: string;
    field_type: 'text' | 'select' | 'checkbox';
    required: boolean;
    options: string[];
}

export interface CatalogPagination {
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
}

export interface EventAnnouncementItem {
    id: number;
    event_id: number;
    sent_by_user_id: number;
    subject: string;
    body: string;
    recipient_count: number;
    sent_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface TierAnalyticsItem {
    id: number;
    name: string;
    price_idr: number;
    quota: number;
    sold_count: number;
    reserved_count: number;
    revenue_idr: number;
}

export interface DailySalesPoint {
    date_iso: string;
    tickets_sold: number;
    revenue_idr: number;
}

export interface EventAnalyticsProp {
    total_quota: number;
    total_sold: number;
    total_reserved: number;
    total_checked_in: number;
    checkin_rate_pct: number;
    total_revenue_idr: number;
    total_discount_idr: number;
    unique_buyers: number;
    tier_breakdown: TierAnalyticsItem[];
    daily_sales: DailySalesPoint[];
}

export interface OrderAttendee {
    name: string;
    nim: string | null;
    custom_answers?: Record<string, string>;
}

export interface OrderModel {
    id: number;
    order_code: string;
    user_id: number;
    event_id: number;
    ticket_tier_id: number;
    quantity: number;
    unit_price_idr: number;
    promo_code_id: number | null;
    discount_idr: number;
    total_idr: number;
    status: OrderStatus;
    approval_status?: OrderApprovalStatus;
    approval_note?: string | null;
    payment_method: PaymentMethod;
    payment_reference: string | null;
    payment_url?: string | null;
    expires_at: string;
    paid_at: string | null;
    attendees_json: string;
    created_at: string;
    updated_at: string;
}

export interface PromoCodeModel {
    id: number;
    event_id: number;
    code: string;
    discount_type: PromoDiscountType;
    discount_value: number;
    max_uses: number;
    used_count: number;
    expires_at: string | null;
    is_active: boolean;
    created_at: string;
    updated_at: string;
}

export interface TicketTierModel {
    id: number;
    event_id: number;
    name: string;
    description: string | null;
    price_idr: number;
    quota: number;
    sold_count: number;
    reserved_count: number;
    max_per_order: number;
    sales_start_at: string | null;
    sales_end_at: string | null;
    is_active: boolean;
    sort_order: number;
    created_at: string;
    updated_at: string;
}

export interface MyTicketItem {
    id: number;
    ticket_code: string;
    attendee_name: string;
    attendee_nim: string | null;
    status: TicketStatus;
    checked_in_at: string | null;
    transferred_at?: string | null;
    created_at: string;
    qr_payload: string;
    tier_name: string;
    price_idr: number;
    order_code: string;
    certificate_eligible: boolean;
    certificate_code: string | null;
    certificate_download_url: string | null;
    has_feedback?: boolean;
    feedback_rating?: number | null;
    feedback_comment?: string | null;
    can_edit_attendee?: boolean;
    can_transfer?: boolean;
    event: {
        id: number;
        title: string;
        slug: string;
        venue_name: string;
        campus_location: CampusLocation;
        faculty: Faculty;
        start_at: string;
        end_at: string;
        status: EventStatus;
        certificate_enabled: boolean;
        require_feedback_for_certificate?: boolean;
        attendee_access_url?: string | null;
        attendee_access_label?: string | null;
    };
}

export interface OrderHistoryItem {
    id: number;
    order_code: string;
    event_title: string;
    event_slug: string;
    tier_name: string;
    quantity: number;
    unit_price_idr: number;
    discount_idr: number;
    total_idr: number;
    status: OrderStatus;
    approval_status?: OrderApprovalStatus;
    approval_note?: string | null;
    payment_method: PaymentMethod;
    paid_at: string | null;
    created_at: string;
    can_download_receipt: boolean;
    can_request_refund: boolean;
    refund_status: RefundStatus | null;
    refund_review_note: string | null;
}

export interface CertificateVerifyData {
    certificate_code: string;
    recipient_name: string;
    issued_at: string;
    ticket_code: string;
    event: {
        title: string;
        certificate_title: string;
        slug: string;
        venue_name: string;
        campus_location: CampusLocation;
        faculty: Faculty;
        start_at: string;
        end_at: string;
    };
    organizer: PublicOrganizerSummary;
}

export interface PendingOrderSummary {
    id: number;
    order_code: string;
    quantity: number;
    total_idr: number;
    approval_status?: OrderApprovalStatus;
    approval_note?: string | null;
    expires_at: string;
    event_title: string;
    event_slug: string;
    tier_name: string;
}

export interface OrganizerFull {
    id: number;
    user_id: number;
    name: string;
    slug: string;
    org_type: OrgType;
    faculty: Faculty | null;
    campus_location: CampusLocation;
    description: string;
    contact_info: string;
    logo_path?: string | null;
    status: OrganizerStatus;
    rejection_reason: string | null;
    reviewed_by: number | null;
    reviewed_at: string | null;
    created_at: string;
    updated_at: string;
    user?: {
        id: number;
        name: string;
        email: string;
        nim: string | null;
        faculty: Faculty | null;
    };
    reviewer?: {
        id: number;
        name: string;
    } | null;
}

export interface OrganizerEventModel {
    id: number;
    organizer_id: number;
    title: string;
    slug: string;
    summary: string;
    description: string;
    poster_path: string | null;
    category: EventCategory;
    campus_location: CampusLocation;
    faculty: Faculty;
    venue_name: string;
    audience_type: AudienceType;
    start_at: string;
    end_at: string;
    status: EventStatus;
    certificate_enabled?: boolean;
    certificate_title_override?: string | null;
    certificate_bg_path?: string | null;
    custom_fields_json?: string | null;
    is_featured?: boolean;
    featured_rank?: number | null;
    attendee_access_url?: string | null;
    attendee_access_label?: string | null;
    require_feedback_for_certificate?: boolean;
    requires_approval?: boolean;
    created_at: string;
    updated_at: string;
    ticket_tiers?: TicketTierModel[];
    promo_codes?: PromoCodeModel[];
    orders?: OrderModel[];
    tickets?: Array<{
        id: number;
        ticket_code: string;
        attendee_name: string;
        attendee_nim: string | null;
        status: TicketStatus;
        checked_in_at: string | null;
    }>;
    organizer?: OrganizerFull;
}

export interface CheckInStats {
    total_valid: number;
    checked_in: number;
    remaining: number;
}

export interface CheckInAttendeeRow {
    id: number;
    ticket_code: string;
    attendee_name: string;
    attendee_nim: string | null;
    tier_name: string;
    status: TicketStatus;
    checked_in_at: string | null;
}

export interface CheckInScanResponse {
    outcome:
        | 'checked_in'
        | 'already_checked_in'
        | 'ticket_cancelled'
        | 'invalid_signature'
        | 'wrong_event'
        | 'not_found'
        | 'event_unavailable';
    message: string;
    ticket: {
        id: number;
        ticket_code: string;
        attendee_name: string;
        attendee_nim: string | null;
        tier_name: string;
        checked_in_at: string;
    } | null;
    stats: CheckInStats;
}

export interface TierQuotaUpdatedPayload {
    event_id: number;
    tier_id: number;
    available_quota: number;
}

export interface TicketCheckedInPayload {
    event_id: number;
    ticket_id: number;
    ticket_code: string;
    attendee_name: string;
    checked_in_at: string;
    total_valid: number;
    checked_in: number;
    remaining: number;
}

export interface OfflineCheckInSnapshotTicket {
    ticket_id: number;
    ticket_code_hash: string;
    masked_code: string;
    attendee_name: string;
    attendee_nim: string | null;
    tier_name: string;
    status: TicketStatus;
    checked_in_at: string | null;
}

export interface OfflineCheckInSnapshot {
    event_id: number;
    generated_at: string;
    tickets: OfflineCheckInSnapshotTicket[];
}

export interface PendingOfflineCheckInItem {
    id: string;
    event_id: number;
    ticket_id: number | null;
    ticket_code_hash: string;
    masked_code: string;
    attendee_name: string;
    tier_name: string;
    qr_payload?: string;
    ticket_code?: string;
    scanned_at: string;
}

export interface OfflineSyncResultItem {
    id: string;
    masked_code: string;
    attendee_name: string;
    outcome: CheckInScanResponse['outcome'];
    message: string;
    scanned_at: string;
}

export interface OrganizerAttendeeRow {
    id: number;
    ticket_code: string;
    attendee_name: string;
    attendee_nim: string | null;
    tier_name: string;
    status: TicketStatus;
    checked_in_at: string | null;
    custom_answers: Record<string, string>;
}

export interface PayoutRequestItem {
    id: number;
    organizer_id: number;
    event_id: number;
    requested_by_user_id: number;
    reviewed_by_user_id: number | null;
    gross_amount_idr: number;
    platform_fee_idr: number;
    net_amount_idr: number;
    bank_name: string;
    account_number: string;
    account_holder: string;
    notes: string | null;
    status: PayoutStatus;
    admin_note: string | null;
    transfer_reference: string | null;
    paid_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface EventPayoutSummary {
    paid_revenue_idr: number;
    committed_payout_idr: number;
    pending_refund_idr: number;
    available_idr: number;
}

export interface RefundRequestRow {
    id: number;
    order_code: string;
    buyer_name: string;
    buyer_email: string;
    amount_idr: number;
    reason: string;
    bank_destination: string;
    status: RefundStatus;
    review_note: string | null;
    created_at: string;
    reviewed_at: string | null;
}

export interface AdminPayoutRow {
    id: number;
    organizer_name: string;
    organizer_slug: string;
    event_title: string;
    event_slug: string;
    requester_name: string;
    gross_amount_idr: number;
    platform_fee_idr: number;
    net_amount_idr: number;
    bank_name: string;
    account_number: string;
    account_holder: string;
    notes: string | null;
    status: PayoutStatus;
    admin_note: string | null;
    transfer_reference: string | null;
    paid_at: string | null;
    created_at: string;
}

export interface AuditLogItem {
    id: number;
    actor_user_id: number | null;
    action: string;
    target_type: string;
    target_id: number;
    metadata_json: string;
    ip_address: string | null;
    created_at: string;
    actor?: {
        id: number;
        name: string;
        email: string;
    } | null;
}

export interface PendingApprovalOrderRow {
    id: number;
    order_code: string;
    buyer_name: string;
    buyer_email: string;
    tier_name: string;
    quantity: number;
    total_idr: number;
    attendees: OrderAttendee[];
    created_at: string;
}

export interface OrganizerFeedbackRow {
    id: number;
    attendee_name: string;
    ticket_code: string;
    rating: number;
    comment: string | null;
    created_at: string;
}

export interface EventFeedbackSummary {
    total_count: number;
    average_rating: number;
    items: OrganizerFeedbackRow[];
}
