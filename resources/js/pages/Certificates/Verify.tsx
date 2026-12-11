import { Link } from '@inertiajs/react';
import {
    Award,
    Building2,
    CalendarDays,
    CheckCircle2,
    ExternalLink,
    MapPin,
    ShieldCheck,
    Ticket,
} from '@/components/icons';
import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';
import { CAMPUS_LABELS, FACULTY_LABELS, formatDateRangeId, formatDateTimeId } from '@/lib/format';
import type { CertificateVerifyData } from '@/types/nesavent';

export default function Verify({ certificate }: { certificate: CertificateVerifyData }) {
    const hasCustomCertTitle = certificate.event.certificate_title !== certificate.event.title;

    return (
        <AppLayout title={`Verifikasi E-Sertifikat ${certificate.certificate_code}`}>
            <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
                <Card className="overflow-hidden border-border shadow-xs">
                    <div className="border-b-4 border-unesa-gold bg-unesa-navy px-6 py-6 text-white">
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <div className="flex items-center gap-2.5">
                                <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-unesa-gold text-slate-950">
                                    <Award className="size-5" aria-hidden="true" />
                                </span>
                                <div>
                                    <p className="text-xs font-bold tracking-wider text-amber-300 uppercase">
                                        Verifikasi E-Sertifikat Nesavent
                                    </p>
                                    <h1 className="text-xl font-extrabold tracking-tight sm:text-2xl">
                                        Sertifikat Partisipasi Terverifikasi
                                    </h1>
                                </div>
                            </div>

                            <Badge variant="success" className="px-3 py-1 text-xs">
                                <CheckCircle2 className="size-3.5" aria-hidden="true" />
                                Terverifikasi
                            </Badge>
                        </div>
                    </div>

                    <CardHeader className="border-b border-border/80 bg-secondary/35 px-6 py-5">
                        <CardDescription className="text-xs font-semibold tracking-wider uppercase">
                            Nama Penerima
                        </CardDescription>
                        <CardTitle className="text-2xl font-extrabold text-unesa-navy sm:text-3xl">
                            {certificate.recipient_name}
                        </CardTitle>
                        <div className="mt-2 flex flex-wrap items-center gap-2 text-xs">
                            <span className="text-muted-foreground">Kode Sertifikat:</span>
                            <code className="rounded-md border border-border bg-card px-2.5 py-1 font-mono font-bold text-foreground">
                                {certificate.certificate_code}
                            </code>
                        </div>
                    </CardHeader>

                    <CardContent className="flex flex-col gap-5 px-6 py-6">
                        <div className="flex flex-col gap-1.5 rounded-xl border border-border bg-muted/30 p-4">
                            <p className="text-xs font-semibold tracking-wider text-muted-foreground uppercase">
                                Kegiatan
                            </p>
                            <p className="text-lg font-bold text-foreground">{certificate.event.certificate_title}</p>
                            {hasCustomCertTitle && (
                                <p className="text-xs text-muted-foreground">
                                    Nama agenda di katalog: {certificate.event.title}
                                </p>
                            )}
                        </div>

                        <dl className="grid grid-cols-1 gap-4 text-sm sm:grid-cols-2">
                            <div className="flex items-start gap-2.5">
                                <Building2 className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                <div>
                                    <dt className="text-xs font-semibold text-muted-foreground uppercase">
                                        Penyelenggara
                                    </dt>
                                    <dd className="mt-0.5 font-semibold text-foreground">
                                        <Link
                                            href={`/organizers/${certificate.organizer.slug}`}
                                            className="hover:text-primary hover:underline"
                                        >
                                            {certificate.organizer.name}
                                        </Link>
                                    </dd>
                                </div>
                            </div>

                            <div className="flex items-start gap-2.5">
                                <MapPin className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                <div>
                                    <dt className="text-xs font-semibold text-muted-foreground uppercase">
                                        Lokasi Kampus &amp; Fakultas
                                    </dt>
                                    <dd className="mt-0.5 font-medium text-foreground">
                                        {certificate.event.venue_name} (
                                        {CAMPUS_LABELS[certificate.event.campus_location]})
                                    </dd>
                                    <dd className="text-xs text-muted-foreground">
                                        {FACULTY_LABELS[certificate.event.faculty]}
                                    </dd>
                                </div>
                            </div>

                            <div className="flex items-start gap-2.5">
                                <CalendarDays className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                <div>
                                    <dt className="text-xs font-semibold text-muted-foreground uppercase">
                                        Waktu Pelaksanaan
                                    </dt>
                                    <dd className="mt-0.5 font-medium text-foreground">
                                        {formatDateRangeId(certificate.event.start_at, certificate.event.end_at)}
                                    </dd>
                                </div>
                            </div>

                            <div className="flex items-start gap-2.5">
                                <Ticket className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                <div>
                                    <dt className="text-xs font-semibold text-muted-foreground uppercase">
                                        Diterbitkan &amp; Referensi Tiket
                                    </dt>
                                    <dd className="mt-0.5 font-medium text-foreground">
                                        {formatDateTimeId(certificate.issued_at)}
                                    </dd>
                                    <dd className="font-mono text-xs text-muted-foreground">
                                        Tiket: {certificate.ticket_code}
                                    </dd>
                                </div>
                            </div>
                        </dl>

                        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
                            <p className="flex items-center gap-2 text-xs text-muted-foreground">
                                <ShieldCheck className="size-4 shrink-0 text-emerald-700" aria-hidden="true" />
                                Diterbitkan melalui Nesavent, platform independen komunitas kampus di lingkungan UNESA.
                            </p>
                            <div className="flex items-center gap-2">
                                <Link href="/certificates" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                                    Cek Kode Lain
                                </Link>
                                <Link
                                    href={`/events/${certificate.event.slug}`}
                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                >
                                    Lihat Detail Event
                                    <ExternalLink className="size-3.5" aria-hidden="true" />
                                </Link>
                            </div>
                        </div>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
