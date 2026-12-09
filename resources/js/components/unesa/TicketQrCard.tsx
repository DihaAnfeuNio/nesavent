import { Link } from '@inertiajs/react';
import { CalendarDays, CheckCircle2, Maximize2, MapPin, User } from 'lucide-react';
import { QRCodeSVG } from 'qrcode.react';
import { useState } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { CAMPUS_LABELS, formatDateTimeId } from '@/lib/format';
import type { MyTicketItem } from '@/types/nesavent';

export function TicketQrCard({ ticket }: { ticket: MyTicketItem }) {
    const [zoomOpen, setZoomOpen] = useState(false);

    const isCancelled = ticket.status === 'cancelled' || ticket.event.status === 'cancelled';
    const isCheckedIn = ticket.checked_in_at !== null;

    return (
        <>
            <Card className="overflow-hidden border-border/90 shadow-xs">
                <CardHeader className="border-b border-border/70 bg-unesa-navy px-5 py-4 text-white">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                        <div className="min-w-0 flex-1">
                            <p className="text-[11px] font-semibold tracking-wider text-amber-300 uppercase">
                                {ticket.tier_name} • {ticket.order_code}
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
                                <CheckCircle2 className="size-3" />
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
                            <Button variant="outline" size="sm" onClick={() => setZoomOpen(true)} className="w-full">
                                <Maximize2 data-icon="inline-start" aria-hidden="true" />
                                Perbesar QR
                            </Button>
                        )}
                    </div>

                    <div className="flex min-w-0 flex-1 flex-col gap-2.5 p-5 text-sm">
                        <div className="flex items-start gap-2">
                            <User className="mt-0.5 size-4 shrink-0 text-primary" />
                            <div>
                                <p className="font-bold text-foreground">{ticket.attendee_name}</p>
                                <p className="text-xs text-muted-foreground">
                                    {ticket.attendee_nim ? `NIM: ${ticket.attendee_nim}` : 'Peserta Umum / Tanpa NIM'}
                                </p>
                            </div>
                        </div>

                        <div className="flex items-start gap-2 text-muted-foreground">
                            <CalendarDays className="mt-0.5 size-4 shrink-0 text-primary" />
                            <span>{formatDateTimeId(ticket.event.start_at)}</span>
                        </div>

                        <div className="flex items-start gap-2 text-muted-foreground">
                            <MapPin className="mt-0.5 size-4 shrink-0 text-primary" />
                            <span>
                                {ticket.event.venue_name} ({CAMPUS_LABELS[ticket.event.campus_location]})
                            </span>
                        </div>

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
        </>
    );
}
