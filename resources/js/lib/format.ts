import type {
    AudienceType,
    CampusLocation,
    EventCategory,
    EventStatus,
    Faculty,
    OrderStatus,
    OrgType,
    OrganizerMemberRole,
    OrganizerStatus,
    SelectOption,
    TicketStatus,
} from '@/types/nesavent';

export const CAMPUS_LABELS: Record<CampusLocation, string> = {
    ketintang: 'Kampus 1 Ketintang',
    lidah_wetan: 'Kampus 2 Lidah Wetan',
    moestopo: 'Kampus 3 Moestopo',
    magetan: 'Kampus 5 Magetan',
    online: 'Online / Hybrid',
};

export const CAMPUS_SHORT_LABELS: Record<CampusLocation, string> = {
    ketintang: 'Ketintang',
    lidah_wetan: 'Lidah Wetan',
    moestopo: 'Moestopo',
    magetan: 'Magetan',
    online: 'Online / Hybrid',
};

export const FACULTY_LABELS: Record<Faculty, string> = {
    FT: 'Fakultas Teknik',
    FEB: 'Fakultas Ekonomika dan Bisnis',
    FMIPA: 'Fakultas Matematika dan Ilmu Pengetahuan Alam',
    FISIPOL: 'Fakultas Ilmu Sosial dan Ilmu Politik',
    FH: 'Fakultas Hukum',
    FV: 'Fakultas Vokasi',
    FIP: 'Fakultas Ilmu Pendidikan',
    FBS: 'Fakultas Bahasa dan Seni',
    FIKK: 'Fakultas Ilmu Keolahragaan dan Kesehatan',
    FPsi: 'Fakultas Psikologi',
    FK: 'Fakultas Kedokteran',
    FKP: 'Fakultas Ketahanan Pangan',
    PSDKU: 'PSDKU Kampus 5 Magetan',
    LINTAS_FAKULTAS: 'Lintas Fakultas',
};

const FACULTY_CAMPUS_ORDER: ReadonlyArray<{ label: string; codes: ReadonlyArray<string> }> = [
    { label: 'Kampus 1 Ketintang', codes: ['FT', 'FEB', 'FMIPA', 'FISIPOL', 'FH', 'FV'] },
    { label: 'Kampus 2 Lidah Wetan', codes: ['FIP', 'FBS', 'FIKK', 'FPsi', 'FK'] },
    { label: 'Kampus 3 Moestopo', codes: ['FKP'] },
    { label: 'Kampus 5 Magetan', codes: ['PSDKU'] },
    { label: 'Lintas Fakultas', codes: ['LINTAS_FAKULTAS'] },
];

export function groupFacultyOptions(faculties: SelectOption[]): Array<{ label: string; items: SelectOption[] }> {
    const byValue = new Map(faculties.map((f) => [f.value, f]));
    const used = new Set<string>();
    const groups: Array<{ label: string; items: SelectOption[] }> = [];

    for (const def of FACULTY_CAMPUS_ORDER) {
        const items: SelectOption[] = [];
        for (const code of def.codes) {
            const match = byValue.get(code);
            if (match) {
                items.push({
                    value: match.value,
                    label: FACULTY_LABELS[match.value as Faculty] ?? match.label,
                });
                used.add(code);
            }
        }
        if (items.length > 0) {
            groups.push({ label: def.label, items });
        }
    }

    const remaining = faculties.filter((f) => !used.has(f.value));
    if (remaining.length > 0) {
        groups.push({ label: 'Lainnya', items: remaining });
    }

    return groups;
}

export const CATEGORY_LABELS: Record<EventCategory, string> = {
    seminar_workshop: 'Seminar & Workshop',
    konser_hiburan: 'Konser & Hiburan',
    kompetisi_lomba: 'Kompetisi & Lomba',
    olahraga_esport: 'Olahraga & E-Sport',
    seni_budaya: 'Seni & Budaya',
    organisasi_pelatihan: 'Organisasi & Pelatihan',
};

export const AUDIENCE_LABELS: Record<AudienceType, string> = {
    public: 'Terbuka untuk Umum',
    unesa_only: 'Khusus Civitas UNESA',
};

export const ORG_TYPE_LABELS: Record<OrgType, string> = {
    ukm: 'UKM',
    bem: 'BEM',
    dpm: 'DPM',
    hima: 'HMP',
    fakultas: 'Fakultas / Prodi',
    komunitas: 'Komunitas Kampus',
};

export const EVENT_STATUS_LABELS: Record<EventStatus, string> = {
    draft: 'Draf',
    published: 'Dipublikasikan',
    closed: 'Penjualan Ditutup',
    cancelled: 'Dibatalkan',
};

export const ORGANIZER_STATUS_LABELS: Record<OrganizerStatus, string> = {
    pending: 'Menunggu Persetujuan',
    approved: 'Disetujui',
    rejected: 'Ditolak',
    suspended: 'Ditangguhkan',
};

export const ORGANIZER_MEMBER_ROLE_LABELS: Record<OrganizerMemberRole, string> = {
    owner: 'Pemilik / Ketua Panitia',
    manager: 'Manajer Event',
    scanner_staff: 'Petugas Check-in',
};

export const ORDER_STATUS_LABELS: Record<OrderStatus, string> = {
    pending: 'Menunggu Pembayaran',
    paid: 'Lunas',
    expired: 'Kedaluwarsa',
    cancelled: 'Dibatalkan',
};

export const TICKET_STATUS_LABELS: Record<TicketStatus, string> = {
    valid: 'Aktif',
    cancelled: 'Dibatalkan',
};

export function formatRupiah(amount: number): string {
    if (amount <= 0) return 'Gratis';
    return new Intl.NumberFormat('id-ID', {
        style: 'currency',
        currency: 'IDR',
        maximumFractionDigits: 0,
    }).format(amount);
}

export function formatDateTimeId(isoOrTs: string | null | undefined): string {
    if (!isoOrTs) return '-';
    const d = new Date(isoOrTs);
    if (Number.isNaN(d.getTime())) return isoOrTs;
    return new Intl.DateTimeFormat('id-ID', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
        timeZone: 'Asia/Jakarta',
    }).format(d);
}

export function formatCompactDateTimeId(isoOrTs: string | null | undefined): string {
    if (!isoOrTs) return '-';
    const d = new Date(isoOrTs);
    if (Number.isNaN(d.getTime())) return isoOrTs;
    const datePart = new Intl.DateTimeFormat('id-ID', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        timeZone: 'Asia/Jakarta',
    }).format(d);
    const timePart = new Intl.DateTimeFormat('id-ID', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
        timeZone: 'Asia/Jakarta',
    }).format(d);
    return `${datePart} · ${timePart} WIB`;
}

export function getEventDateParts(isoOrTs: string): { day: string; month: string; weekday: string } | null {
    const d = new Date(isoOrTs);
    if (Number.isNaN(d.getTime())) return null;
    const day = new Intl.DateTimeFormat('id-ID', { day: 'numeric', timeZone: 'Asia/Jakarta' }).format(d);
    const month = new Intl.DateTimeFormat('id-ID', { month: 'short', timeZone: 'Asia/Jakarta' })
        .format(d)
        .replace(/\.$/, '')
        .toUpperCase();
    const weekday = new Intl.DateTimeFormat('id-ID', { weekday: 'short', timeZone: 'Asia/Jakarta' })
        .format(d)
        .replace(/\.$/, '')
        .toUpperCase();
    return { day, month, weekday };
}

export function formatDateRangeId(start: string, end: string): string {
    const s = new Date(start);
    const e = new Date(end);
    if (Number.isNaN(s.getTime())) return start;
    const dateStr = new Intl.DateTimeFormat('id-ID', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        year: 'numeric',
        timeZone: 'Asia/Jakarta',
    }).format(s);
    const startTime = new Intl.DateTimeFormat('id-ID', {
        hour: '2-digit',
        minute: '2-digit',
        timeZone: 'Asia/Jakarta',
    }).format(s);
    if (Number.isNaN(e.getTime())) return `${dateStr} · ${startTime}`;
    const endTime = new Intl.DateTimeFormat('id-ID', {
        hour: '2-digit',
        minute: '2-digit',
        timeZone: 'Asia/Jakarta',
    }).format(e);
    return `${dateStr} · ${startTime}-${endTime} WIB`;
}

export function posterUrl(posterPath: string | null | undefined): string | null {
    if (!posterPath) return null;
    if (posterPath.startsWith('http://') || posterPath.startsWith('https://') || posterPath.startsWith('/')) {
        return posterPath;
    }
    return `/storage/${posterPath}`;
}

export function toDatetimeLocalValue(iso: string | null | undefined): string {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function getCookieValue(name: string): string {
    if (typeof document === 'undefined') return '';
    const match = document.cookie.split('; ').find((row) => row.startsWith(`${name}=`));
    return match ? decodeURIComponent(match.slice(name.length + 1)) : '';
}
