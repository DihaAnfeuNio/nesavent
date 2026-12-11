import { Link, useForm } from '@inertiajs/react';
import {
    ArrowLeftRight,
    Award,
    CalendarDays,
    CalendarPlus,
    CheckCircle2,
    Download,
    ExternalLink,
    Maximize2,
    MapPin,
    Pencil,
    ShieldCheck,
    Star,
    User,
} from '@/components/icons';
import { QRCodeSVG } from 'qrcode.react';
import { useRef, useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { CAMPUS_LABELS, formatDateTimeId } from '@/lib/format';
import type { MyTicketItem } from '@/types/nesavent';

function wrapCanvasLines(ctx: CanvasRenderingContext2D, text: string, maxWidth: number, maxLines: number): string[] {
    const words = text.trim().split(/\s+/).filter(Boolean);
    if (words.length === 0 || maxLines <= 0) return [];

    const truncateWithEllipsis = (raw: string): string => {
        if (ctx.measureText(raw).width <= maxWidth) return raw;
        let trimmed = raw;
        while (trimmed.length > 1 && ctx.measureText(`${trimmed}...`).width > maxWidth) {
            trimmed = trimmed.slice(0, -1).trimEnd();
        }
        return `${trimmed}...`;
    };

    const lines: string[] = [];
    let current = words[0];

    for (let i = 1; i < words.length; i++) {
        const candidate = `${current} ${words[i]}`;
        if (ctx.measureText(candidate).width <= maxWidth) {
            current = candidate;
        } else {
            if (lines.length >= maxLines - 1) {
                const rest = [current, ...words.slice(i)].join(' ');
                lines.push(truncateWithEllipsis(rest));
                return lines;
            }
            lines.push(current);
            current = words[i];
        }
    }

    lines.push(truncateWithEllipsis(current));
    return lines;
}

async function renderTicketPng(svgElement: SVGSVGElement, ticket: MyTicketItem): Promise<Blob> {
    const serializer = new XMLSerializer();
    let svgString = serializer.serializeToString(svgElement);
    if (!svgString.includes('xmlns="http://www.w3.org/2000/svg"')) {
        svgString = svgString.replace('<svg', '<svg xmlns="http://www.w3.org/2000/svg"');
    }

    const svgDataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgString)}`;
    const qrImage = await new Promise<HTMLImageElement>((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve(img);
        img.onerror = () => reject(new Error('Gagal memuat gambar QR Code.'));
        img.src = svgDataUrl;
    });

    const width = 800;
    const height = 450;
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;

    const ctx = canvas.getContext('2d');
    if (!ctx) {
        throw new Error('Konteks kanvas 2D tidak tersedia.');
    }

    // Crisp white ticket card background
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(0, 0, width, height);

    // Outer card border
    ctx.strokeStyle = '#CBD5E1';
    ctx.lineWidth = 2;
    ctx.strokeRect(1, 1, width - 2, height - 2);

    // UNESA Navy top stub header + warm gold bottom divider
    const headerHeight = 112;
    ctx.fillStyle = '#0F2A5F';
    ctx.fillRect(0, 0, width, headerHeight);
    ctx.fillStyle = '#D99B16';
    ctx.fillRect(0, headerHeight - 4, width, 4);

    // Header label
    ctx.fillStyle = '#FCD34D';
    ctx.font = '700 13px "Plus Jakarta Sans Variable", "Plus Jakarta Sans", system-ui, sans-serif';
    ctx.fillText(`NESAVENT · E-TIKET · ${ticket.tier_name.toUpperCase()}`, 32, 34);

    // Order code right-aligned in header
    ctx.textAlign = 'right';
    ctx.fillStyle = '#E2E8F0';
    ctx.font = '600 13px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
    ctx.fillText(ticket.order_code, width - 32, 34);
    ctx.textAlign = 'left';

    // Event title (up to 2 lines)
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 22px "Plus Jakarta Sans Variable", "Plus Jakarta Sans", system-ui, sans-serif';
    const titleLines = wrapCanvasLines(ctx, ticket.event.title, width - 64, 2);
    titleLines.forEach((line, index) => {
        ctx.fillText(line, 32, 66 + index * 28);
    });

    // Left column metadata
    const leftX = 32;
    const leftMaxWidth = 440;
    let cursorY = 152;

    const drawField = (label: string, value: string, maxLines = 2) => {
        ctx.fillStyle = '#64748B';
        ctx.font = '700 11px "Plus Jakarta Sans Variable", "Plus Jakarta Sans", system-ui, sans-serif';
        ctx.fillText(label, leftX, cursorY);
        cursorY += 20;

        ctx.fillStyle = '#0F172A';
        ctx.font = '600 16px "Plus Jakarta Sans Variable", "Plus Jakarta Sans", system-ui, sans-serif';
        const lines = wrapCanvasLines(ctx, value, leftMaxWidth, maxLines);
        lines.forEach((line) => {
            ctx.fillText(line, leftX, cursorY);
            cursorY += 22;
        });
        cursorY += 12;
    };

    const attendeeText = ticket.attendee_nim
        ? `${ticket.attendee_name} (NIM: ${ticket.attendee_nim})`
        : ticket.attendee_name;
    drawField('PESERTA', attendeeText, 2);
    drawField('WAKTU PELAKSANAAN', formatDateTimeId(ticket.event.start_at), 1);
    drawField(
        'LOKASI ACARA',
        `${ticket.event.venue_name} (${CAMPUS_LABELS[ticket.event.campus_location] ?? ticket.event.campus_location})`,
        2,
    );

    // Ticket code badge at bottom-left
    ctx.fillStyle = '#F1F5F9';
    ctx.fillRect(leftX, height - 74, 300, 44);
    ctx.strokeStyle = '#CBD5E1';
    ctx.lineWidth = 1;
    ctx.strokeRect(leftX, height - 74, 300, 44);
    ctx.fillStyle = '#0F2A5F';
    ctx.font = '700 18px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
    ctx.fillText(ticket.ticket_code, leftX + 16, height - 46);

    // Dashed vertical stub divider
    ctx.save();
    ctx.setLineDash([6, 6]);
    ctx.strokeStyle = '#CBD5E1';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(506, headerHeight + 16);
    ctx.lineTo(506, height - 16);
    ctx.stroke();
    ctx.restore();

    // Right QR white box with generous quiet zone
    const qrBoxSize = 232;
    const qrBoxX = 538;
    const qrBoxY = 144;
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(qrBoxX, qrBoxY, qrBoxSize, qrBoxSize);
    ctx.strokeStyle = '#E2E8F0';
    ctx.lineWidth = 1.5;
    ctx.strokeRect(qrBoxX, qrBoxY, qrBoxSize, qrBoxSize);

    const qrPadding = 16;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(
        qrImage,
        qrBoxX + qrPadding,
        qrBoxY + qrPadding,
        qrBoxSize - qrPadding * 2,
        qrBoxSize - qrPadding * 2,
    );

    ctx.textAlign = 'center';
    ctx.fillStyle = '#475569';
    ctx.font = '600 12px "Plus Jakarta Sans Variable", "Plus Jakarta Sans", system-ui, sans-serif';
    ctx.fillText('Pindai QR saat check-in', qrBoxX + qrBoxSize / 2, qrBoxY + qrBoxSize + 24);
    ctx.textAlign = 'left';

    return await new Promise<Blob>((resolve, reject) => {
        canvas.toBlob((blob) => {
            if (blob) {
                resolve(blob);
            } else {
                reject(new Error('Gagal mengekspor gambar PNG dari kanvas.'));
            }
        }, 'image/png');
    });
}

export function TicketQrCard({ ticket }: { ticket: MyTicketItem }) {
    const [zoomOpen, setZoomOpen] = useState(false);
    const [editOpen, setEditOpen] = useState(false);
    const [transferOpen, setTransferOpen] = useState(false);
    const [downloading, setDownloading] = useState(false);
    const [downloadError, setDownloadError] = useState<string | null>(null);
    const qrSvgRef = useRef<SVGSVGElement | null>(null);

    const editForm = useForm({
        attendee_name: ticket.attendee_name,
        attendee_nim: ticket.attendee_nim ?? '',
    });

    const transferForm = useForm({
        recipient_email: '',
        attendee_name: '',
        attendee_nim: '',
    });

    const feedbackForm = useForm({
        rating: ticket.feedback_rating ?? 5,
        comment: ticket.feedback_comment ?? '',
    });

    const isCancelled = ticket.status === 'cancelled' || ticket.event.status === 'cancelled';
    const isCheckedIn = ticket.checked_in_at !== null;
    const canExportCalendar = !isCancelled && (ticket.event.status === 'published' || ticket.event.status === 'closed');
    const canDownloadCertificate =
        !isCancelled && ticket.event.certificate_enabled && ticket.status === 'valid' && isCheckedIn;
    const feedbackRequiredBeforeCert =
        canDownloadCertificate && Boolean(ticket.event.require_feedback_for_certificate) && !ticket.has_feedback;
    const attendeeAccessUrl = !isCancelled ? ticket.event.attendee_access_url : null;

    const handleDownloadPng = async () => {
        if (typeof window === 'undefined' || !qrSvgRef.current || isCancelled) return;
        setDownloadError(null);
        setDownloading(true);
        try {
            const blob = await renderTicketPng(qrSvgRef.current, ticket);
            const url = URL.createObjectURL(blob);
            const link = document.createElement('a');
            link.href = url;
            link.download = `${ticket.ticket_code}.png`;
            document.body.appendChild(link);
            link.click();
            document.body.removeChild(link);
            setTimeout(() => URL.revokeObjectURL(url), 1000);
        } catch {
            setDownloadError('Gagal mengunduh e-tiket PNG. Silakan coba lagi atau perbesar QR.');
        } finally {
            setDownloading(false);
        }
    };

    return (
        <>
            <Card className="overflow-hidden border-border/90 shadow-xs">
                <CardHeader className="border-b border-border/70 bg-unesa-navy px-5 py-4 text-white">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                        <div className="min-w-0 flex-1">
                            <p className="text-[11px] font-semibold tracking-wider text-amber-300 uppercase">
                                {ticket.tier_name} · {ticket.order_code}
                            </p>
                            <Link
                                href={`/events/${ticket.event.slug}`}
                                className="mt-0.5 block truncate text-base font-bold text-white hover:underline"
                            >
                                {ticket.event.title}
                            </Link>
                        </div>

                        {isCancelled ? (
                            <Badge variant="destructive">Dibatalkan</Badge>
                        ) : isCheckedIn ? (
                            <Badge variant="success">
                                <CheckCircle2 className="size-3" aria-hidden="true" />
                                Sudah Check-in
                            </Badge>
                        ) : (
                            <Badge variant="gold">Siap Check-in</Badge>
                        )}
                    </div>
                </CardHeader>

                <CardContent className="flex flex-col gap-0 p-0 sm:flex-row sm:items-stretch">
                    <div className="flex flex-col items-center gap-2 border-b border-dashed border-border bg-muted/20 p-5 sm:border-r sm:border-b-0">
                        <div className="rounded-xl border border-border bg-white p-3 shadow-xs">
                            <QRCodeSVG
                                ref={qrSvgRef}
                                value={ticket.qr_payload}
                                size={136}
                                level="M"
                                includeMargin={false}
                                className={isCancelled ? 'opacity-30 grayscale' : ''}
                            />
                        </div>
                        <code className="rounded-md bg-muted px-2 py-0.5 font-mono text-xs font-bold tracking-wider text-foreground">
                            {ticket.ticket_code}
                        </code>
                        {!isCancelled && (
                            <div className="flex w-full flex-col gap-2">
                                <Button
                                    variant="outline"
                                    size="sm"
                                    onClick={() => setZoomOpen(true)}
                                    className="w-full"
                                >
                                    <Maximize2 data-icon="inline-start" aria-hidden="true" />
                                    Perbesar QR
                                </Button>
                                <Button
                                    variant="default"
                                    size="sm"
                                    disabled={downloading}
                                    onClick={handleDownloadPng}
                                    className="w-full"
                                >
                                    <Download data-icon="inline-start" aria-hidden="true" />
                                    {downloading ? 'Menyiapkan PNG...' : 'Unduh E-Tiket (PNG)'}
                                </Button>
                            </div>
                        )}
                    </div>

                    <div className="flex min-w-0 flex-1 flex-col gap-2.5 p-5 text-sm">
                        <div className="flex items-start gap-2">
                            <User className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                            <div>
                                <p className="font-bold text-foreground">{ticket.attendee_name}</p>
                                <p className="text-xs text-muted-foreground">
                                    {ticket.attendee_nim ? `NIM: ${ticket.attendee_nim}` : 'Peserta Umum / Tanpa NIM'}
                                </p>
                            </div>
                        </div>

                        <div className="flex items-start gap-2 text-muted-foreground">
                            <CalendarDays className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                            <span>{formatDateTimeId(ticket.event.start_at)}</span>
                        </div>

                        <div className="flex items-start gap-2 text-muted-foreground">
                            <MapPin className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                            <span>
                                {ticket.event.venue_name} ({CAMPUS_LABELS[ticket.event.campus_location]})
                            </span>
                        </div>

                        {(canExportCalendar ||
                            canDownloadCertificate ||
                            attendeeAccessUrl ||
                            ticket.can_edit_attendee ||
                            ticket.can_transfer) && (
                            <div className="flex flex-wrap gap-2 pt-1">
                                {attendeeAccessUrl && (
                                    <a
                                        href={attendeeAccessUrl}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        className={buttonVariants({ variant: 'default', size: 'sm' })}
                                    >
                                        <ExternalLink data-icon="inline-start" aria-hidden="true" />
                                        {ticket.event.attendee_access_label?.trim() || 'Buka Tautan Peserta'}
                                    </a>
                                )}
                                {canExportCalendar && (
                                    <a
                                        href={`/events/${ticket.event.slug}/calendar.ics`}
                                        download={`${ticket.event.slug}.ics`}
                                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                    >
                                        <CalendarPlus data-icon="inline-start" aria-hidden="true" />
                                        Simpan ke Kalender (.ics)
                                    </a>
                                )}
                                {ticket.can_edit_attendee && (
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        onClick={() => {
                                            editForm.setData({
                                                attendee_name: ticket.attendee_name,
                                                attendee_nim: ticket.attendee_nim ?? '',
                                            });
                                            editForm.clearErrors();
                                            setEditOpen(true);
                                        }}
                                    >
                                        <Pencil data-icon="inline-start" aria-hidden="true" />
                                        Ubah Data
                                    </Button>
                                )}
                                {ticket.can_transfer && (
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        onClick={() => {
                                            transferForm.reset();
                                            transferForm.clearErrors();
                                            setTransferOpen(true);
                                        }}
                                    >
                                        <ArrowLeftRight data-icon="inline-start" aria-hidden="true" />
                                        Transfer Tiket
                                    </Button>
                                )}
                                {canDownloadCertificate && !feedbackRequiredBeforeCert && (
                                    <a
                                        href={
                                            ticket.certificate_download_url ?? `/tickets/${ticket.id}/certificate.pdf`
                                        }
                                        download={`sertifikat-${ticket.ticket_code}.pdf`}
                                        className={buttonVariants({ variant: 'gold', size: 'sm' })}
                                    >
                                        <Award data-icon="inline-start" aria-hidden="true" />
                                        Unduh E-Sertifikat (PDF)
                                    </a>
                                )}
                                {canDownloadCertificate && !feedbackRequiredBeforeCert && ticket.certificate_code && (
                                    <Link
                                        href={`/certificates/${ticket.certificate_code}`}
                                        className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                    >
                                        <ShieldCheck data-icon="inline-start" aria-hidden="true" />
                                        Verifikasi Sertifikat
                                    </Link>
                                )}
                            </div>
                        )}

                        {feedbackRequiredBeforeCert && (
                            <form
                                onSubmit={(e) => {
                                    e.preventDefault();
                                    feedbackForm.post(`/tickets/${ticket.id}/feedback`, {
                                        preserveScroll: true,
                                    });
                                }}
                                className="flex flex-col gap-2.5 rounded-xl border border-amber-300 bg-amber-50/50 p-3.5"
                            >
                                <p className="text-xs font-bold text-foreground">
                                    Isi Rating &amp; Ulasan Singkat untuk Membuka E-Sertifikat PDF
                                </p>
                                <div className="flex items-center gap-1" role="radiogroup" aria-label="Rating acara">
                                    {[1, 2, 3, 4, 5].map((value) => (
                                        <button
                                            key={value}
                                            type="button"
                                            onClick={() => feedbackForm.setData('rating', value)}
                                            aria-label={`${value} bintang`}
                                            aria-pressed={feedbackForm.data.rating === value}
                                            className="inline-flex size-9 items-center justify-center rounded-lg border border-transparent hover:bg-amber-100"
                                        >
                                            <Star
                                                className={`size-5 ${
                                                    feedbackForm.data.rating >= value
                                                        ? 'fill-current text-amber-500'
                                                        : 'text-muted-foreground'
                                                }`}
                                                aria-hidden="true"
                                            />
                                        </button>
                                    ))}
                                </div>
                                <Textarea
                                    rows={2}
                                    maxLength={1000}
                                    value={feedbackForm.data.comment}
                                    onChange={(e) => feedbackForm.setData('comment', e.target.value)}
                                    placeholder="Tulis kesan atau masukan singkat untuk panitia (opsional)"
                                />
                                <FieldError message={feedbackForm.errors.rating || feedbackForm.errors.comment} />
                                <div className="flex justify-end">
                                    <Button type="submit" variant="gold" size="sm" disabled={feedbackForm.processing}>
                                        <Award data-icon="inline-start" aria-hidden="true" />
                                        {feedbackForm.processing ? 'Mengirim...' : 'Kirim Ulasan & Buka Sertifikat'}
                                    </Button>
                                </div>
                            </form>
                        )}

                        {ticket.has_feedback && ticket.feedback_rating && (
                            <p className="rounded-lg bg-secondary/60 px-3 py-1.5 text-xs font-medium text-foreground">
                                Ulasan terkirim ({ticket.feedback_rating}/5 bintang). Terima kasih atas masukan Anda.
                            </p>
                        )}

                        {ticket.transferred_at && (
                            <p className="rounded-lg bg-secondary px-3 py-1.5 text-xs font-medium text-unesa-navy">
                                Tiket hasil pengalihan pada {formatDateTimeId(ticket.transferred_at)}.
                            </p>
                        )}

                        {downloadError && (
                            <p role="alert" className="rounded-lg bg-red-50 px-3 py-2 text-xs font-medium text-red-900">
                                {downloadError}
                            </p>
                        )}

                        {isCheckedIn && ticket.checked_in_at && (
                            <p className="mt-1 rounded-lg bg-emerald-50 px-3 py-2 text-xs font-medium text-emerald-900">
                                Check-in tercatat pada {formatDateTimeId(ticket.checked_in_at)}.
                            </p>
                        )}
                    </div>
                </CardContent>
            </Card>

            <Dialog open={zoomOpen} onOpenChange={setZoomOpen}>
                <DialogHeader>
                    <DialogTitle>QR E-Tiket Nesavent</DialogTitle>
                    <DialogDescription>
                        Tunjukkan QR ini kepada panitia di pintu masuk {ticket.event.title}.
                    </DialogDescription>
                </DialogHeader>
                <div className="flex flex-col items-center gap-3 py-2">
                    <div className="rounded-2xl border border-border bg-white p-5 shadow-xs">
                        <QRCodeSVG value={ticket.qr_payload} size={240} level="M" includeMargin={false} />
                    </div>
                    <code className="rounded-lg bg-muted px-3 py-1 font-mono text-sm font-bold text-foreground">
                        {ticket.ticket_code}
                    </code>
                    <p className="text-sm font-semibold text-foreground">{ticket.attendee_name}</p>
                </div>
            </Dialog>

            <Dialog open={editOpen} onOpenChange={setEditOpen}>
                <DialogHeader>
                    <DialogTitle>Ubah Data Peserta</DialogTitle>
                    <DialogDescription>
                        Perbaiki nama atau NIM pada tiket <strong>{ticket.ticket_code}</strong> sebelum check-in atau
                        penerbitan e-sertifikat.
                    </DialogDescription>
                </DialogHeader>
                <form
                    onSubmit={(e) => {
                        e.preventDefault();
                        editForm.transform((d) => ({
                            attendee_name: d.attendee_name.trim(),
                            attendee_nim: d.attendee_nim.trim() === '' ? null : d.attendee_nim.trim(),
                        }));
                        editForm.patch(`/tickets/${ticket.id}/attendee`, {
                            preserveScroll: true,
                            onSuccess: () => setEditOpen(false),
                        });
                    }}
                    className="flex flex-col gap-4"
                >
                    <Field invalid={Boolean(editForm.errors.attendee_name)}>
                        <FieldLabel htmlFor={`edit-name-${ticket.id}`}>Nama Lengkap Peserta</FieldLabel>
                        <Input
                            id={`edit-name-${ticket.id}`}
                            required
                            minLength={2}
                            maxLength={120}
                            value={editForm.data.attendee_name}
                            onChange={(e) => editForm.setData('attendee_name', e.target.value)}
                        />
                        <FieldError message={editForm.errors.attendee_name} />
                    </Field>
                    <Field invalid={Boolean(editForm.errors.attendee_nim)}>
                        <FieldLabel htmlFor={`edit-nim-${ticket.id}`}>NIM UNESA (Opsional)</FieldLabel>
                        <Input
                            id={`edit-nim-${ticket.id}`}
                            value={editForm.data.attendee_nim}
                            onChange={(e) => editForm.setData('attendee_nim', e.target.value)}
                            placeholder="Kosongkan jika bukan mahasiswa UNESA"
                        />
                        <FieldError message={editForm.errors.attendee_nim} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={() => setEditOpen(false)}>
                            Batal
                        </Button>
                        <Button type="submit" disabled={editForm.processing}>
                            Simpan Perubahan
                        </Button>
                    </div>
                </form>
            </Dialog>

            <Dialog open={transferOpen} onOpenChange={setTransferOpen}>
                <DialogHeader>
                    <DialogTitle>Transfer Kepemilikan Tiket</DialogTitle>
                    <DialogDescription>
                        Alihkan tiket <strong>{ticket.ticket_code}</strong> ke akun Nesavent milik teman Anda. Aksi ini
                        memindahkan tiket langsung dari dompet Anda.
                    </DialogDescription>
                </DialogHeader>
                <form
                    onSubmit={(e) => {
                        e.preventDefault();
                        transferForm.transform((d) => ({
                            recipient_email: d.recipient_email.trim(),
                            attendee_name: d.attendee_name.trim(),
                            attendee_nim: d.attendee_nim.trim() === '' ? null : d.attendee_nim.trim(),
                        }));
                        transferForm.post(`/tickets/${ticket.id}/transfer`, {
                            preserveScroll: true,
                            onSuccess: () => setTransferOpen(false),
                        });
                    }}
                    className="flex flex-col gap-4"
                >
                    <Field invalid={Boolean(transferForm.errors.recipient_email)}>
                        <FieldLabel htmlFor={`tr-email-${ticket.id}`}>Email Akun Penerima</FieldLabel>
                        <Input
                            id={`tr-email-${ticket.id}`}
                            type="email"
                            required
                            value={transferForm.data.recipient_email}
                            onChange={(e) => transferForm.setData('recipient_email', e.target.value)}
                            placeholder="teman@mhs.unesa.ac.id"
                        />
                        <FieldDescription>Akun penerima harus sudah terdaftar di Nesavent.</FieldDescription>
                        <FieldError message={transferForm.errors.recipient_email} />
                    </Field>
                    <Field invalid={Boolean(transferForm.errors.attendee_name)}>
                        <FieldLabel htmlFor={`tr-name-${ticket.id}`}>Nama Peserta Baru</FieldLabel>
                        <Input
                            id={`tr-name-${ticket.id}`}
                            required
                            minLength={2}
                            maxLength={120}
                            value={transferForm.data.attendee_name}
                            onChange={(e) => transferForm.setData('attendee_name', e.target.value)}
                        />
                        <FieldError message={transferForm.errors.attendee_name} />
                    </Field>
                    <Field invalid={Boolean(transferForm.errors.attendee_nim)}>
                        <FieldLabel htmlFor={`tr-nim-${ticket.id}`}>NIM Peserta Baru (Opsional)</FieldLabel>
                        <Input
                            id={`tr-nim-${ticket.id}`}
                            value={transferForm.data.attendee_nim}
                            onChange={(e) => transferForm.setData('attendee_nim', e.target.value)}
                            placeholder="Contoh: 23051204001"
                        />
                        <FieldError message={transferForm.errors.attendee_nim} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={() => setTransferOpen(false)}>
                            Batal
                        </Button>
                        <Button type="submit" variant="gold" disabled={transferForm.processing}>
                            Alihkan Tiket Sekarang
                        </Button>
                    </div>
                </form>
            </Dialog>
        </>
    );
}
