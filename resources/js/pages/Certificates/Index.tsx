import { router } from '@inertiajs/react';
import { AlertCircle, Award, Search, ShieldCheck } from '@/components/icons';
import { type FormEvent, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { AppLayout } from '@/layouts/AppLayout';

export default function Index({ searched_code, not_found }: { searched_code: string; not_found: boolean }) {
    const [code, setCode] = useState(searched_code ?? '');
    const [submitting, setSubmitting] = useState(false);

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        const trimmed = code.trim();
        if (!trimmed) return;
        router.get(
            '/certificates',
            { code: trimmed },
            {
                preserveState: false,
                onStart: () => setSubmitting(true),
                onFinish: () => setSubmitting(false),
            },
        );
    };

    return (
        <AppLayout title="Cek & Verifikasi E-Sertifikat">
            <div className="mx-auto flex w-full max-w-xl flex-col gap-6 py-4">
                <Card className="overflow-hidden border-border shadow-xs">
                    <div className="border-b-4 border-unesa-gold bg-unesa-navy px-6 py-6 text-white">
                        <div className="flex items-center gap-3">
                            <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-unesa-gold text-slate-950">
                                <Award className="size-5" aria-hidden="true" />
                            </span>
                            <div>
                                <p className="text-xs font-bold tracking-wider text-amber-300 uppercase">
                                    Verifikasi E-Sertifikat
                                </p>
                                <h1 className="text-xl font-extrabold tracking-tight sm:text-2xl">
                                    Cek Keaslian Sertifikat
                                </h1>
                            </div>
                        </div>
                    </div>

                    <CardHeader className="px-6 pt-6 pb-2">
                        <CardTitle className="text-base">Masukkan Kode Sertifikat</CardTitle>
                        <CardDescription>
                            Kode tercetak di pojok PDF sertifikat dengan format NSV-CERT-XXXX-XXXX.
                        </CardDescription>
                    </CardHeader>

                    <CardContent className="flex flex-col gap-4 px-6 pb-6">
                        {not_found && (
                            <Alert variant="destructive">
                                <AlertCircle aria-hidden="true" />
                                <div>
                                    <AlertTitle>Sertifikat Tidak Ditemukan</AlertTitle>
                                    <AlertDescription>
                                        Kode <span className="font-mono font-bold">{searched_code}</span> belum
                                        terdaftar di sistem Nesavent. Periksa kembali penulisan kode atau tanda hubung.
                                    </AlertDescription>
                                </div>
                            </Alert>
                        )}

                        <form onSubmit={handleSubmit} className="flex flex-col gap-3 sm:flex-row">
                            <div className="relative flex-1">
                                <label htmlFor="certificate-code-input" className="sr-only">
                                    Kode Sertifikat
                                </label>
                                <Search
                                    className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                                    aria-hidden="true"
                                />
                                <Input
                                    id="certificate-code-input"
                                    value={code}
                                    onChange={(e) => setCode(e.target.value)}
                                    placeholder="NSV-CERT-XXXX-XXXX"
                                    autoComplete="off"
                                    spellCheck={false}
                                    className="h-11 bg-card pl-9 font-mono uppercase"
                                />
                            </div>
                            <Button
                                type="submit"
                                disabled={submitting || code.trim().length === 0}
                                className="h-11 px-5"
                            >
                                {submitting ? 'Memeriksa...' : 'Verifikasi'}
                            </Button>
                        </form>

                        <div className="flex items-start gap-2.5 rounded-xl border border-border bg-muted/40 p-4 text-xs leading-relaxed text-muted-foreground">
                            <ShieldCheck className="mt-0.5 size-4 shrink-0 text-emerald-700" aria-hidden="true" />
                            <span>
                                Data penerima, nama kegiatan, penyelenggara, dan nomor tiket referensi ditampilkan
                                sesuai catatan check-in panitia di Nesavent.
                            </span>
                        </div>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
