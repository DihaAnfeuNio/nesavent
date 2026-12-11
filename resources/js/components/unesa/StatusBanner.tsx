import { AlertTriangle, Ban, FileEdit, Info } from '@/components/icons';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';

export function StatusBanner({ statusBanner }: { statusBanner: string | null }) {
    if (!statusBanner) return null;

    if (statusBanner === 'cancelled') {
        return (
            <Alert variant="destructive">
                <Ban aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <AlertTitle>Event Dibatalkan</AlertTitle>
                    <AlertDescription>
                        Acara ini telah dibatalkan oleh penyelenggara. Pendaftaran baru ditutup dan seluruh tiket aktif
                        dinyatakan tidak berlaku.
                    </AlertDescription>
                </div>
            </Alert>
        );
    }

    if (statusBanner === 'organizer_suspended') {
        return (
            <Alert variant="warning">
                <AlertTriangle aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <AlertTitle>Penyelenggara Sedang Ditangguhkan</AlertTitle>
                    <AlertDescription>
                        Akun organizer sedang ditangguhkan oleh admin platform. Pembelian tiket baru ditutup sementara.
                    </AlertDescription>
                </div>
            </Alert>
        );
    }

    if (statusBanner === 'closed') {
        return (
            <Alert variant="info">
                <Info aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <AlertTitle>Penjualan Tiket Ditutup</AlertTitle>
                    <AlertDescription>
                        Penyelenggara telah menutup pendaftaran tiket baru. Pemegang e-tiket sah tetap dapat melakukan
                        check-in di lokasi acara.
                    </AlertDescription>
                </div>
            </Alert>
        );
    }

    if (statusBanner === 'draft') {
        return (
            <Alert variant="warning">
                <FileEdit aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <AlertTitle>Pratinjau Draf Organizer</AlertTitle>
                    <AlertDescription>
                        Event ini masih berstatus draf dan belum terlihat di katalog publik. Publikasikan melalui Portal
                        Organizer saat siap dibuka.
                    </AlertDescription>
                </div>
            </Alert>
        );
    }

    return null;
}
