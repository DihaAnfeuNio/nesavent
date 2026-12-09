import { Link, router, usePage } from '@inertiajs/react';
import { AlertCircle, CheckCircle2, GraduationCap, Minus, Plus, Ticket } from 'lucide-react';
import { type FormEvent, useEffect, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Separator } from '@/components/ui/separator';
import { formatRupiah } from '@/lib/format';
import { cn } from '@/lib/utils';
import type { AudienceType, OrderAttendee, PublicTier, SharedPageProps } from '@/types/nesavent';

export function CheckoutDrawer({
    eventSlug,
    audienceType,
    tiers,
    canCheckout,
    userUnesaEligible,
}: {
    eventSlug: string;
    audienceType: AudienceType;
    tiers: PublicTier[];
    canCheckout: boolean;
    userUnesaEligible: boolean;
}) {
    const page = usePage<SharedPageProps>();
    const user = page.props.auth?.user ?? null;
    const errors = page.props.errors ?? {};

    const firstAvailableTier = tiers.find((t) => t.available_quota > 0) ?? tiers[0] ?? null;
    const [selectedTierId, setSelectedTierId] = useState<number>(firstAvailableTier?.id ?? 0);
    const [quantity, setQuantity] = useState<number>(1);
    const [attendees, setAttendees] = useState<OrderAttendee[]>([{ name: user?.name ?? '', nim: user?.nim ?? null }]);
    const [submitting, setSubmitting] = useState(false);

    const selectedTier = tiers.find((t) => t.id === selectedTierId) ?? firstAvailableTier;
    const maxAllowed = selectedTier
        ? Math.max(1, Math.min(selectedTier.max_per_order, selectedTier.available_quota))
        : 1;

    useEffect(() => {
        setAttendees((prev) => {
            const next: OrderAttendee[] = [];
            for (let i = 0; i < quantity; i++) {
                if (prev[i]) {
                    next.push(prev[i]);
                } else if (i === 0 && user) {
                    next.push({ name: user.name, nim: user.nim });
                } else {
                    next.push({ name: '', nim: null });
                }
            }
            return next;
        });
    }, [quantity, user]);

    useEffect(() => {
        if (quantity > maxAllowed) {
            setQuantity(maxAllowed);
        }
    }, [maxAllowed, quantity]);

    const updateAttendee = (idx: number, field: keyof OrderAttendee, val: string) => {
        setAttendees((prev) =>
            prev.map((item, i) =>
                i === idx
                    ? {
                          ...item,
                          [field]: field === 'nim' ? (val.trim() === '' ? null : val) : val,
                      }
                    : item,
            ),
        );
    };

    const unesaBlocked = audienceType === 'unesa_only' && Boolean(user) && !userUnesaEligible;
    const totalIdr = selectedTier ? selectedTier.price_idr * quantity : 0;

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        if (!selectedTier || !canCheckout || selectedTier.available_quota <= 0 || unesaBlocked) return;

        setSubmitting(true);
        router.post(
            `/events/${eventSlug}/checkout`,
            {
                ticket_tier_id: selectedTier.id,
                quantity,
                attendees,
            } as unknown as Record<string, never>,
            {
                preserveScroll: true,
                onFinish: () => setSubmitting(false),
            },
        );
    };

    const generalError = errors.order || errors.quantity || errors.attendees || errors.ticket_tier_id;

    return (
        <Card className="sticky top-22 border-primary/20 shadow-sm">
            <CardHeader className="border-b border-border/70 bg-secondary/40">
                <CardTitle className="flex items-center gap-2 text-lg">
                    <Ticket className="size-5 text-primary" />
                    Pilih & Pesan Tiket
                </CardTitle>
                <CardDescription>
                    {canCheckout
                        ? 'Pilih tier tiket dan lengkapi data peserta untuk reservasi instan.'
                        : 'Pembelian tiket saat ini ditutup.'}
                </CardDescription>
            </CardHeader>

            <CardContent className="flex flex-col gap-5 pt-5">
                {tiers.length === 0 ? (
                    <Alert>
                        <AlertCircle />
                        <div className="flex flex-col gap-1">
                            <AlertTitle>Belum Ada Tier Tiket</AlertTitle>
                            <AlertDescription>
                                Penyelenggara belum mengaktifkan tier tiket untuk event ini.
                            </AlertDescription>
                        </div>
                    </Alert>
                ) : (
                    <form onSubmit={handleSubmit} className="flex flex-col gap-5">
                        <div className="flex flex-col gap-2.5" role="radiogroup" aria-label="Pilih tier tiket">
                            {tiers.map((tier) => {
                                const isSelected = selectedTier?.id === tier.id;
                                const soldOut = tier.available_quota <= 0;
                                return (
                                    <button
                                        key={tier.id}
                                        type="button"
                                        disabled={!canCheckout || soldOut}
                                        onClick={() => setSelectedTierId(tier.id)}
                                        className={cn(
                                            'flex w-full flex-col gap-1.5 rounded-xl border p-3.5 text-left transition-all cursor-pointer disabled:cursor-not-allowed disabled:opacity-60',
                                            isSelected
                                                ? 'border-primary bg-secondary/60 ring-2 ring-primary/15'
                                                : 'border-border bg-card hover:border-primary/40',
                                        )}
                                    >
                                        <div className="flex items-start justify-between gap-2">
                                            <span className="font-bold text-foreground">{tier.name}</span>
                                            <span className="text-sm font-extrabold text-primary">
                                                {formatRupiah(tier.price_idr)}
                                            </span>
                                        </div>
                                        {tier.description && (
                                            <p className="text-xs text-muted-foreground">{tier.description}</p>
                                        )}
                                        <div className="flex items-center justify-between text-xs text-muted-foreground">
                                            <span>Maks. {tier.max_per_order} tiket/akun</span>
                                            {soldOut ? (
                                                <Badge variant="destructive">Habis</Badge>
                                            ) : (
                                                <span className="font-semibold text-emerald-700">
                                                    Tersisa {tier.available_quota} kuota
                                                </span>
                                            )}
                                        </div>
                                    </button>
                                );
                            })}
                        </div>

                        {!user && canCheckout && (
                            <Alert variant="info">
                                <GraduationCap />
                                <div className="flex flex-col gap-2">
                                    <AlertTitle>Masuk untuk Memesan Tiket</AlertTitle>
                                    <AlertDescription>
                                        Silakan masuk atau daftar akun Nesavent terlebih dahulu untuk mendapatkan
                                        e-tiket QR Anda.
                                    </AlertDescription>
                                    <div className="flex flex-wrap gap-2 pt-1">
                                        <Link href="/login" className={buttonVariants({ size: 'sm' })}>
                                            Masuk
                                        </Link>
                                        <Link
                                            href="/register"
                                            className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                        >
                                            Daftar Akun
                                        </Link>
                                    </div>
                                </div>
                            </Alert>
                        )}

                        {unesaBlocked && (
                            <Alert variant="warning">
                                <GraduationCap />
                                <div className="flex flex-col gap-2">
                                    <AlertTitle>Khusus Civitas UNESA</AlertTitle>
                                    <AlertDescription>
                                        Event ini mewajibkan email `@mhs.unesa.ac.id` / `@unesa.ac.id`, atau lengkapi
                                        NIM & Fakultas UNESA pada profil Anda.
                                    </AlertDescription>
                                    <div>
                                        <Link
                                            href="/profile/unesa"
                                            className={buttonVariants({ variant: 'gold', size: 'sm' })}
                                        >
                                            Lengkapi Profil UNESA
                                        </Link>
                                    </div>
                                </div>
                            </Alert>
                        )}

                        {user && canCheckout && selectedTier && selectedTier.available_quota > 0 && !unesaBlocked && (
                            <>
                                <Separator />

                                <div className="flex items-center justify-between gap-4">
                                    <div>
                                        <p className="text-sm font-bold text-foreground">Jumlah Tiket</p>
                                        <p className="text-xs text-muted-foreground">Maksimal {maxAllowed} tiket</p>
                                    </div>
                                    <div className="flex items-center gap-2">
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="icon"
                                            aria-label="Kurangi jumlah tiket"
                                            disabled={quantity <= 1}
                                            onClick={() => setQuantity((q) => Math.max(1, q - 1))}
                                        >
                                            <Minus />
                                        </Button>
                                        <span className="w-8 text-center text-base font-extrabold">{quantity}</span>
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="icon"
                                            aria-label="Tambah jumlah tiket"
                                            disabled={quantity >= maxAllowed}
                                            onClick={() => setQuantity((q) => Math.min(maxAllowed, q + 1))}
                                        >
                                            <Plus />
                                        </Button>
                                    </div>
                                </div>

                                <FieldGroup>
                                    {attendees.map((att, idx) => (
                                        <div
                                            key={idx}
                                            className="flex flex-col gap-3 rounded-xl border border-border bg-muted/40 p-3.5"
                                        >
                                            <p className="text-xs font-bold tracking-wide text-primary uppercase">
                                                Data Peserta #{idx + 1}
                                            </p>
                                            <Field>
                                                <FieldLabel htmlFor={`att-name-${idx}`}>Nama Lengkap</FieldLabel>
                                                <Input
                                                    id={`att-name-${idx}`}
                                                    required
                                                    value={att.name}
                                                    onChange={(e) => updateAttendee(idx, 'name', e.target.value)}
                                                    placeholder="Nama sesuai KTM / KTP"
                                                />
                                            </Field>
                                            <Field>
                                                <FieldLabel htmlFor={`att-nim-${idx}`}>NIM UNESA (Opsional)</FieldLabel>
                                                <Input
                                                    id={`att-nim-${idx}`}
                                                    value={att.nim ?? ''}
                                                    onChange={(e) => updateAttendee(idx, 'nim', e.target.value)}
                                                    placeholder="Contoh: 23051204001"
                                                    inputMode="numeric"
                                                />
                                            </Field>
                                        </div>
                                    ))}
                                </FieldGroup>

                                {generalError && <FieldError message={generalError} />}

                                <div className="flex flex-col gap-3 rounded-xl bg-unesa-navy p-4 text-white">
                                    <div className="flex items-center justify-between text-sm">
                                        <span className="text-slate-200">Total Pembayaran</span>
                                        <span className="text-lg font-extrabold text-amber-300">
                                            {formatRupiah(totalIdr)}
                                        </span>
                                    </div>
                                    <Button
                                        type="submit"
                                        variant="gold"
                                        size="lg"
                                        disabled={submitting}
                                        className="w-full"
                                    >
                                        <CheckCircle2 data-icon="inline-start" />
                                        {submitting
                                            ? 'Memproses Pesanan...'
                                            : selectedTier.price_idr === 0
                                              ? 'Klaim E-Tiket Gratis'
                                              : 'Lanjut ke Pembayaran QRIS'}
                                    </Button>
                                </div>
                            </>
                        )}
                    </form>
                )}
            </CardContent>
        </Card>
    );
}
