import type {
    CheckInScanResponse,
    OfflineCheckInSnapshot,
    OfflineCheckInSnapshotTicket,
    PendingOfflineCheckInItem,
} from '@/types/nesavent';

function snapshotStorageKey(eventId: number): string {
    return `nesavent_checkin_snapshot_${eventId}`;
}

function queueStorageKey(eventId: number): string {
    return `nesavent_checkin_queue_${eventId}`;
}

export function extractNormalizedTicketCode(input: { qr_payload?: string; ticket_code?: string }): {
    normalizedCode: string | null;
    invalidQrFormat: boolean;
} {
    const rawQr = input.qr_payload?.trim();
    if (rawQr) {
        const parts = rawQr.split('.');
        if (parts.length !== 3 || parts[0] !== 'v1' || !parts[1].trim() || parts[2].length !== 32) {
            return { normalizedCode: null, invalidQrFormat: true };
        }
        return { normalizedCode: parts[1].trim().toUpperCase(), invalidQrFormat: false };
    }

    const rawManual = input.ticket_code?.trim();
    if (!rawManual) {
        return { normalizedCode: null, invalidQrFormat: false };
    }

    if (rawManual.toLowerCase().startsWith('v1.')) {
        const parts = rawManual.split('.');
        if (parts.length !== 3 || parts[0] !== 'v1' || !parts[1].trim() || parts[2].length !== 32) {
            return { normalizedCode: null, invalidQrFormat: true };
        }
        return { normalizedCode: parts[1].trim().toUpperCase(), invalidQrFormat: false };
    }

    return { normalizedCode: rawManual.toUpperCase(), invalidQrFormat: false };
}

export async function hashTicketCodeSha256(normalizedCode: string): Promise<string | null> {
    if (typeof crypto === 'undefined' || !crypto.subtle) {
        return null;
    }
    const bytes = new TextEncoder().encode(normalizedCode.trim().toUpperCase());
    const digest = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(digest))
        .map((byte) => byte.toString(16).padStart(2, '0'))
        .join('');
}

export function loadOfflineSnapshot(eventId: number): OfflineCheckInSnapshot | null {
    if (typeof window === 'undefined') return null;
    try {
        const raw = window.localStorage.getItem(snapshotStorageKey(eventId));
        if (!raw) return null;
        const parsed = JSON.parse(raw) as OfflineCheckInSnapshot;
        if (!parsed || parsed.event_id !== eventId || !Array.isArray(parsed.tickets)) {
            return null;
        }
        return parsed;
    } catch {
        return null;
    }
}

export function saveOfflineSnapshot(snapshot: OfflineCheckInSnapshot): void {
    if (typeof window === 'undefined') return;
    try {
        window.localStorage.setItem(snapshotStorageKey(snapshot.event_id), JSON.stringify(snapshot));
    } catch {
        // Ignore storage quota issues safely.
    }
}

export function markSnapshotTicketCheckedIn(
    eventId: number,
    ticketCodeHash: string,
    checkedInAt: string,
): OfflineCheckInSnapshot | null {
    const current = loadOfflineSnapshot(eventId);
    if (!current) return null;

    const updated: OfflineCheckInSnapshot = {
        ...current,
        tickets: current.tickets.map((ticket) =>
            ticket.ticket_code_hash === ticketCodeHash && !ticket.checked_in_at
                ? { ...ticket, checked_in_at: checkedInAt }
                : ticket,
        ),
    };
    saveOfflineSnapshot(updated);
    return updated;
}

export function loadPendingCheckInQueue(eventId: number): PendingOfflineCheckInItem[] {
    if (typeof window === 'undefined') return [];
    try {
        const raw = window.localStorage.getItem(queueStorageKey(eventId));
        if (!raw) return [];
        const parsed = JSON.parse(raw) as PendingOfflineCheckInItem[];
        return Array.isArray(parsed) ? parsed : [];
    } catch {
        return [];
    }
}

export function savePendingCheckInQueue(eventId: number, queue: PendingOfflineCheckInItem[]): void {
    if (typeof window === 'undefined') return;
    try {
        if (queue.length === 0) {
            window.localStorage.removeItem(queueStorageKey(eventId));
        } else {
            window.localStorage.setItem(queueStorageKey(eventId), JSON.stringify(queue));
        }
    } catch {
        // Ignore storage quota issues safely.
    }
}

export type OfflineVerificationResult =
    | {
          accepted: true;
          ticketCodeHash: string;
          matchedTicket: OfflineCheckInSnapshotTicket;
      }
    | {
          accepted: false;
          outcome: CheckInScanResponse['outcome'];
          message: string;
          matchedTicket: OfflineCheckInSnapshotTicket | null;
      };

export async function verifyOfflineCandidate(
    snapshot: OfflineCheckInSnapshot | null,
    queue: PendingOfflineCheckInItem[],
    input: { qr_payload?: string; ticket_code?: string },
): Promise<OfflineVerificationResult> {
    const { normalizedCode, invalidQrFormat } = extractNormalizedTicketCode(input);
    if (invalidQrFormat || !normalizedCode) {
        return {
            accepted: false,
            outcome: 'invalid_signature',
            message: invalidQrFormat
                ? 'Format payload QR tiket tidak valid untuk verifikasi offline.'
                : 'Masukkan kode tiket atau pindai QR terlebih dahulu.',
            matchedTicket: null,
        };
    }

    if (!snapshot) {
        return {
            accepted: false,
            outcome: 'not_found',
            message:
                'Snapshot offline belum tersedia. Sambungkan internet terlebih dahulu untuk mengunduh daftar tiket.',
            matchedTicket: null,
        };
    }

    const codeHash = await hashTicketCodeSha256(normalizedCode);
    if (!codeHash) {
        return {
            accepted: false,
            outcome: 'invalid_signature',
            message: 'Browser tidak mendukung SHA-256 (Web Crypto) untuk verifikasi snapshot offline.',
            matchedTicket: null,
        };
    }

    const alreadyQueued = queue.find((item) => item.ticket_code_hash === codeHash);
    if (alreadyQueued) {
        return {
            accepted: false,
            outcome: 'already_checked_in',
            message: `Tiket ${alreadyQueued.masked_code} (${alreadyQueued.attendee_name}) sudah masuk antrean sinkronisasi offline.`,
            matchedTicket: snapshot.tickets.find((t) => t.ticket_code_hash === codeHash) ?? null,
        };
    }

    const matched = snapshot.tickets.find((t) => t.ticket_code_hash === codeHash);
    if (!matched) {
        return {
            accepted: false,
            outcome: 'not_found',
            message: 'Kode tiket tidak ditemukan pada snapshot offline event ini.',
            matchedTicket: null,
        };
    }

    if (matched.status === 'cancelled') {
        return {
            accepted: false,
            outcome: 'ticket_cancelled',
            message: `Tiket ${matched.masked_code} (${matched.attendee_name}) berstatus dibatalkan dan ditolak.`,
            matchedTicket: matched,
        };
    }

    if (matched.checked_in_at) {
        return {
            accepted: false,
            outcome: 'already_checked_in',
            message: `Tiket ${matched.masked_code} (${matched.attendee_name}) sudah pernah melakukan check-in pada ${matched.checked_in_at}.`,
            matchedTicket: matched,
        };
    }

    return {
        accepted: true,
        ticketCodeHash: codeHash,
        matchedTicket: matched,
    };
}
