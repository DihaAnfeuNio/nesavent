import { Camera, CameraOff, Keyboard } from '@/components/icons';
import { type FormEvent, useEffect, useId, useRef, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';

interface ScannerInstance {
    stop: () => Promise<void>;
    clear: () => void;
}

export function QrCameraScanner({
    disabled,
    onSubmitQr,
    onSubmitManual,
}: {
    disabled?: boolean;
    onSubmitQr: (payload: string) => Promise<void>;
    onSubmitManual: (ticketCode: string) => Promise<void>;
}) {
    const readerId = useId().replace(/:/g, '_');
    const scannerRef = useRef<ScannerInstance | null>(null);
    const lastScannedRef = useRef<{ value: string; at: number }>({ value: '', at: 0 });

    const [cameraActive, setCameraActive] = useState(false);
    const [cameraError, setCameraError] = useState<string | null>(null);
    const [manualCode, setManualCode] = useState('');
    const [submitting, setSubmitting] = useState(false);

    const stopScanner = async () => {
        const instance = scannerRef.current;
        scannerRef.current = null;
        setCameraActive(false);
        if (instance) {
            try {
                await instance.stop();
                instance.clear();
            } catch {
                // Ignore teardown errors when stream has already stopped
            }
        }
    };

    useEffect(() => {
        return () => {
            void stopScanner();
        };
    }, []);

    const startScanner = async () => {
        setCameraError(null);
        try {
            const { Html5Qrcode } = await import('html5-qrcode');
            const scanner = new Html5Qrcode(readerId);
            scannerRef.current = scanner as unknown as ScannerInstance;
            setCameraActive(true);

            await scanner.start(
                { facingMode: 'environment' },
                { fps: 10, qrbox: { width: 220, height: 220 } },
                (decodedText) => {
                    const now = Date.now();
                    if (decodedText === lastScannedRef.current.value && now - lastScannedRef.current.at < 2500) {
                        return;
                    }
                    lastScannedRef.current = { value: decodedText, at: now };
                    void onSubmitQr(decodedText);
                },
                () => {
                    // Ignore frame-by-frame decode misses
                },
            );
        } catch (err) {
            setCameraActive(false);
            scannerRef.current = null;
            const detail = err instanceof Error ? err.message : '';
            setCameraError(
                detail
                    ? `Kamera tidak dapat diakses (${detail}). Gunakan input kode tiket manual di bawah.`
                    : 'Kamera tidak tersedia atau izin kamera ditolak. Gunakan input kode tiket manual di bawah.',
            );
        }
    };

    const handleManualSubmit = async (e: FormEvent) => {
        e.preventDefault();
        const trimmed = manualCode.trim();
        if (!trimmed || submitting || disabled) return;
        setSubmitting(true);
        try {
            if (trimmed.toLowerCase().startsWith('v1.')) {
                await onSubmitQr(trimmed);
            } else {
                await onSubmitManual(trimmed);
            }
            setManualCode('');
        } finally {
            setSubmitting(false);
        }
    };

    return (
        <div className="flex flex-col gap-5">
            <div className="flex flex-col gap-3 rounded-xl border border-border bg-muted/40 p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <p className="text-sm font-bold text-foreground">Pemindai Kamera QR</p>
                        <p className="text-xs text-muted-foreground">Arahkan kamera ke kode QR pada e-tiket peserta.</p>
                    </div>
                    {cameraActive ? (
                        <Button variant="outline" size="sm" onClick={() => void stopScanner()}>
                            <CameraOff data-icon="inline-start" />
                            Hentikan Kamera
                        </Button>
                    ) : (
                        <Button variant="default" size="sm" disabled={disabled} onClick={() => void startScanner()}>
                            <Camera data-icon="inline-start" />
                            Aktifkan Kamera QR
                        </Button>
                    )}
                </div>

                {cameraError && (
                    <Alert variant="warning">
                        <CameraOff />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Kamera Tidak Tersedia</AlertTitle>
                            <AlertDescription>{cameraError}</AlertDescription>
                        </div>
                    </Alert>
                )}

                <div
                    id={readerId}
                    className={
                        cameraActive
                            ? 'min-h-64 w-full overflow-hidden rounded-lg border border-border bg-slate-950'
                            : 'hidden'
                    }
                />
            </div>

            <form onSubmit={(e) => void handleManualSubmit(e)} className="flex flex-col gap-3">
                <Field>
                    <FieldLabel htmlFor="manual-ticket-code">Input Kode Tiket Manual</FieldLabel>
                    <div className="flex flex-col gap-2 sm:flex-row">
                        <Input
                            id="manual-ticket-code"
                            value={manualCode}
                            onChange={(e) => setManualCode(e.target.value)}
                            placeholder="Contoh: NSV-AB12-CD34 atau payload v1...."
                            className={
                                manualCode.trim().toLowerCase().startsWith('v1.')
                                    ? 'font-mono sm:flex-1'
                                    : 'font-mono uppercase sm:flex-1'
                            }
                            disabled={disabled || submitting}
                        />
                        <Button type="submit" variant="gold" disabled={disabled || submitting || !manualCode.trim()}>
                            <Keyboard data-icon="inline-start" />
                            {submitting ? 'Memverifikasi...' : 'Verifikasi & Check-in'}
                        </Button>
                    </div>
                </Field>
            </form>
        </div>
    );
}
