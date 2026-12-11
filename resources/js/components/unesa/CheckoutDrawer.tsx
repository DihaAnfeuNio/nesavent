import { Link, router, usePage } from '@inertiajs/react';
import { AlertCircle, BellRing, CheckCircle2, Clock, GraduationCap, Minus, Plus, Ticket } from '@/components/icons';
import { type FormEvent, useEffect, useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import { formatCompactDateTimeId, formatRupiah } from '@/lib/format';
import { cn } from '@/lib/utils';
import type {
    AudienceType,
    CustomRegistrationField,
    OrderAttendee,
    PublicTier,
    SharedPageProps,
} from '@/types/nesavent';

function getTierWindowState(tier: PublicTier, nowMs: number) {
    const startsAtMs = tier.sales_start_at ? new Date(tier.sales_start_at).getTime() : null;
    const endsAtMs = tier.sales_end_at ? new Date(tier.sales_end_at).getTime() : null;
    const notStarted = startsAtMs !== null && !Number.isNaN(startsAtMs) && nowMs < startsAtMs;
    const salesEnded = endsAtMs !== null && !Number.isNaN(endsAtMs) && nowMs > endsAtMs;
    const soldOut = tier.available_quota <= 0;
    return { notStarted, salesEnded, soldOut };
}

export function CheckoutDrawer({
    eventSlug,
    audienceType,
    tiers,
    canCheckout,
    userUnesaEligible,
    waitlistedTierIds = [],
    customFields = [],
    requiresApproval = false,
    serverNowTs,
}: {
    eventSlug: string;
    audienceType: AudienceType;
    tiers: PublicTier[];
    canCheckout: boolean;
    userUnesaEligible: boolean;
    waitlistedTierIds?: number[];
    customFields?: CustomRegistrationField[];
    requiresApproval?: boolean;
    serverNowTs?: number;
}) {
    const page = usePage<SharedPageProps>();
    const user = page.props.auth?.user ?? null;
    const errors = page.props.errors ?? {};

    const [nowMs, setNowMs] = useState<number>(() => (serverNowTs !== undefined ? serverNowTs * 1000 : Date.now()));
    useEffect(() => {
        if (serverNowTs !== undefined) {
            setNowMs(serverNowTs * 1000);
        }
    }, [serverNowTs]);
    useEffect(() => {
        const id = setInterval(() => setNowMs(Date.now()), 30_000);
        return () => clearInterval(id);
    }, []);

    const firstSelectableTier =
        tiers.find((t) => {
            const state = getTierWindowState(t, nowMs);
            return !state.notStarted && !state.salesEnded && !state.soldOut;
        }) ??
        tiers.find((t) => {
            const state = getTierWindowState(t, nowMs);
            return !state.notStarted && !state.salesEnded;
        }) ??
        tiers[0] ??
        null;

    const [selectedTierId, setSelectedTierId] = useState<number>(firstSelectableTier?.id ?? 0);
    const [quantity, setQuantity] = useState<number>(1);
    const [attendees, setAttendees] = useState<OrderAttendee[]>([
        { name: user?.name ?? '', nim: user?.nim ?? null, custom_answers: {} },
    ]);
    const [promoCode, setPromoCode] = useState<string>('');
    const [submitting, setSubmitting] = useState(false);
    const [waitlistSubmitting, setWaitlistSubmitting] = useState(false);

    const selectedTier = tiers.find((t) => t.id === selectedTierId) ?? firstSelectableTier;
    const selectedState = selectedTier
        ? getTierWindowState(selectedTier, nowMs)
        : { notStarted: false, salesEnded: false, soldOut: false };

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
                    next.push({ name: user.name, nim: user.nim, custom_answers: {} });
                } else {
                    next.push({ name: '', nim: null, custom_answers: {} });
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

    const updateAttendeeCustomAnswer = (idx: number, key: string, val: string) => {
        setAttendees((prev) =>
            prev.map((item, i) =>
                i === idx
                    ? {
                          ...item,
                          custom_answers: {
                              ...item.custom_answers,
                              [key]: val,
                          },
                      }
                    : item,
            ),
        );
    };

    const unesaBlocked = audienceType === 'unesa_only' && Boolean(user) && !userUnesaEligible;
    const totalIdr = selectedTier ? selectedTier.price_idr * quantity : 0;
    const canBuySelected =
        Boolean(selectedTier) &&
        canCheckout &&
        !selectedState.notStarted &&
        !selectedState.salesEnded &&
        !selectedState.soldOut &&
        !unesaBlocked;

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        if (!selectedTier || !canBuySelected) return;

        const trimmedPromo = promoCode.trim().toUpperCase();
        setSubmitting(true);
        router.post(
            `/events/${eventSlug}/checkout`,
            {
                ticket_tier_id: selectedTier.id,
                quantity,
                attendees,
                promo_code: selectedTier.price_idr > 0 && trimmedPromo !== '' ? trimmedPromo : null,
            } as unknown as Record<string, never>,
            {
                preserveScroll: true,
                onFinish: () => setSubmitting(false),
            },
        );
    };

    const handleJoinWaitlist = () => {
        if (!selectedTier || !user || unesaBlocked || waitlistSubmitting) return;
        setWaitlistSubmitting(true);
        router.post(
            `/events/${eventSlug}/tiers/${selectedTier.id}/waitlist`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setWaitlistSubmitting(false),
            },
        );
    };

    const generalError = errors.order || errors.quantity || errors.attendees || errors.ticket_tier_id;
    const isWaitlisted = selectedTier ? waitlistedTierIds.includes(selectedTier.id) : false;

    return (
        <Card className="sticky top-22 border-primary/20 shadow-sm">
            <CardHeader className="border-b border-border/70 bg-secondary/40">
                <CardTitle className="flex items-center gap-2 text-lg">
                    <Ticket className="size-5 text-primary" aria-hidden="true" />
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
                        <AlertCircle aria-hidden="true" />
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
                                const { notStarted, salesEnded, soldOut } = getTierWindowState(tier, nowMs);
                                const isWindowClosed = notStarted || salesEnded;
                                return (
                                    <button
                                        key={tier.id}
                                        type="button"
                                        role="radio"
                                        aria-checked={isSelected}
                                        disabled={!canCheckout || isWindowClosed}
                                        onClick={() => setSelectedTierId(tier.id)}
                                        className={cn(
                                            'flex w-full cursor-pointer flex-col gap-1.5 rounded-xl border p-3.5 text-left transition-all disabled:cursor-not-allowed disabled:opacity-60',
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
                                        <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                                            <span>Maks. {tier.max_per_order} tiket/akun</span>
                                            {notStarted ? (
                                                <Badge variant="warning">
                                                    Penjualan dibuka {formatCompactDateTimeId(tier.sales_start_at)}
                                                </Badge>
                                            ) : salesEnded ? (
                                                <Badge variant="secondary">Masa penjualan berakhir</Badge>
                                            ) : soldOut ? (
                                                <Badge variant="destructive">Habis</Badge>
                                            ) : (
                                                <span className="font-semibold text-emerald-700">
                                                    Tersisa {tier.available_quota} kuota
                                                </span>
                                            )}
                                        </div>
                                        {tier.sales_end_at && !notStarted && !salesEnded && !soldOut && (
                                            <p className="text-[11px] text-muted-foreground">
                                                Penjualan hingga {formatCompactDateTimeId(tier.sales_end_at)}
                                            </p>
                                        )}
                                    </button>
                                );
                            })}
                        </div>

                        {!user && canCheckout && (
                            <Alert variant="info">
                                <GraduationCap aria-hidden="true" />
                                <div className="flex flex-col gap-2">
                                    <AlertTitle>Masuk untuk Memesan Tiket</AlertTitle>
                                    <AlertDescription>
                                        Silakan masuk dengan akun Google terlebih dahulu untuk memesan tiket atau
                                        bergabung ke waitlist.
                                    </AlertDescription>
                                    <div className="pt-1">
                                        <Link href="/login" className={buttonVariants({ size: 'sm' })}>
                                            Masuk dengan Google
                                        </Link>
                                    </div>
                                </div>
                            </Alert>
                        )}

                        {unesaBlocked && (
                            <Alert variant="warning">
                                <GraduationCap aria-hidden="true" />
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

                        {canCheckout && selectedTier && selectedState.notStarted && (
                            <Alert variant="warning">
                                <Clock aria-hidden="true" />
                                <div className="flex flex-col gap-1">
                                    <AlertTitle>Penjualan Belum Dibuka</AlertTitle>
                                    <AlertDescription>
                                        Penjualan dibuka {formatCompactDateTimeId(selectedTier.sales_start_at)}.
                                    </AlertDescription>
                                </div>
                            </Alert>
                        )}

                        {canCheckout && selectedTier && selectedState.salesEnded && (
                            <Alert variant="warning">
                                <Clock aria-hidden="true" />
                                <div className="flex flex-col gap-1">
                                    <AlertTitle>Masa Penjualan Berakhir</AlertTitle>
                                    <AlertDescription>
                                        Masa penjualan untuk tier {selectedTier.name} telah berakhir pada{' '}
                                        {formatCompactDateTimeId(selectedTier.sales_end_at)}.
                                    </AlertDescription>
                                </div>
                            </Alert>
                        )}

                        {canCheckout &&
                            selectedTier &&
                            !selectedState.notStarted &&
                            !selectedState.salesEnded &&
                            selectedState.soldOut && (
                                <div className="flex flex-col gap-3 rounded-xl border border-border bg-muted/40 p-4">
                                    <div className="flex items-start gap-2.5">
                                        <BellRing className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                                        <div className="flex flex-col gap-1">
                                            <p className="text-sm font-bold text-foreground">
                                                Kuota {selectedTier.name} Habis
                                            </p>
                                            <p className="text-xs text-muted-foreground">
                                                Gabung waitlist untuk menerima email otomatis jika kuota kembali
                                                tersedia dari pembatalan atau reservasi kedaluwarsa.
                                            </p>
                                        </div>
                                    </div>

                                    {errors.waitlist && <FieldError message={errors.waitlist} />}

                                    {user &&
                                        !unesaBlocked &&
                                        (isWaitlisted ? (
                                            <Alert variant="success">
                                                <CheckCircle2 aria-hidden="true" />
                                                <div className="flex flex-col gap-0.5">
                                                    <AlertTitle>Terdaftar di Waitlist</AlertTitle>
                                                    <AlertDescription>
                                                        Kami akan mengirim email ke {user.email} jika tiket tersedia
                                                        kembali.
                                                    </AlertDescription>
                                                </div>
                                            </Alert>
                                        ) : (
                                            <Button
                                                type="button"
                                                variant="gold"
                                                size="lg"
                                                disabled={waitlistSubmitting}
                                                onClick={handleJoinWaitlist}
                                                className="w-full"
                                            >
                                                <BellRing data-icon="inline-start" aria-hidden="true" />
                                                {waitlistSubmitting ? 'Mendaftarkan...' : 'Gabung Waitlist'}
                                            </Button>
                                        ))}
                                </div>
                            )}

                        {user && canBuySelected && selectedTier && (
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
                                            <Minus aria-hidden="true" />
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
                                            <Plus aria-hidden="true" />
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
                                            {customFields.map((cf) => {
                                                const val = att.custom_answers?.[cf.key] ?? '';
                                                const inputId = `att-cf-${idx}-${cf.key}`;
                                                if (cf.field_type === 'select') {
                                                    return (
                                                        <Field key={cf.key}>
                                                            <FieldLabel htmlFor={inputId}>
                                                                {cf.label}
                                                                {!cf.required && ' (Opsional)'}
                                                            </FieldLabel>
                                                            <Select
                                                                id={inputId}
                                                                required={cf.required}
                                                                value={val}
                                                                onChange={(e) =>
                                                                    updateAttendeeCustomAnswer(
                                                                        idx,
                                                                        cf.key,
                                                                        e.target.value,
                                                                    )
                                                                }
                                                            >
                                                                <option value="">Pilih jawaban...</option>
                                                                {cf.options.map((opt) => (
                                                                    <option key={opt} value={opt}>
                                                                        {opt}
                                                                    </option>
                                                                ))}
                                                            </Select>
                                                        </Field>
                                                    );
                                                }
                                                if (cf.field_type === 'checkbox') {
                                                    return (
                                                        <label
                                                            key={cf.key}
                                                            htmlFor={inputId}
                                                            className="flex min-h-11 cursor-pointer items-center gap-2.5 text-sm font-medium text-foreground"
                                                        >
                                                            <input
                                                                id={inputId}
                                                                type="checkbox"
                                                                required={cf.required}
                                                                checked={val === 'Ya'}
                                                                onChange={(e) =>
                                                                    updateAttendeeCustomAnswer(
                                                                        idx,
                                                                        cf.key,
                                                                        e.target.checked ? 'Ya' : 'Tidak',
                                                                    )
                                                                }
                                                                className="size-4 accent-primary"
                                                            />
                                                            <span>
                                                                {cf.label}
                                                                {cf.required ? ' *' : ' (Opsional)'}
                                                            </span>
                                                        </label>
                                                    );
                                                }
                                                return (
                                                    <Field key={cf.key}>
                                                        <FieldLabel htmlFor={inputId}>
                                                            {cf.label}
                                                            {!cf.required && ' (Opsional)'}
                                                        </FieldLabel>
                                                        <Input
                                                            id={inputId}
                                                            required={cf.required}
                                                            maxLength={300}
                                                            value={val}
                                                            onChange={(e) =>
                                                                updateAttendeeCustomAnswer(idx, cf.key, e.target.value)
                                                            }
                                                            placeholder={`Masukkan ${cf.label.toLowerCase()}`}
                                                        />
                                                    </Field>
                                                );
                                            })}
                                        </div>
                                    ))}
                                </FieldGroup>

                                {selectedTier.price_idr > 0 && (
                                    <Field invalid={Boolean(errors.promo_code)}>
                                        <FieldLabel htmlFor="checkout-promo-code">
                                            Kode Promo / Voucher (Opsional)
                                        </FieldLabel>
                                        <Input
                                            id="checkout-promo-code"
                                            value={promoCode}
                                            onChange={(e) => setPromoCode(e.target.value.toUpperCase())}
                                            placeholder="Contoh: EARLYBIRD25"
                                            maxLength={40}
                                            className="font-mono uppercase"
                                            aria-invalid={Boolean(errors.promo_code)}
                                        />
                                        <FieldDescription>
                                            Potongan diverifikasi otomatis saat pesanan diproses.
                                        </FieldDescription>
                                        <FieldError message={errors.promo_code} />
                                    </Field>
                                )}

                                {generalError && <FieldError message={generalError} />}

                                <div className="flex flex-col gap-3 rounded-xl bg-unesa-navy p-4 text-white">
                                    <div className="flex items-center justify-between text-sm">
                                        <span className="text-slate-200">Total Awal</span>
                                        <span className="text-lg font-extrabold text-amber-300">
                                            {formatRupiah(totalIdr)}
                                        </span>
                                    </div>
                                    {selectedTier.price_idr > 0 && promoCode.trim() !== '' && (
                                        <p className="text-xs text-slate-200">
                                            Kode promo <span className="font-mono font-bold">{promoCode.trim()}</span>{' '}
                                            akan dihitung pada tagihan akhir.
                                        </p>
                                    )}
                                    {requiresApproval && (
                                        <p className="text-xs text-amber-200">
                                            Pendaftaran memerlukan persetujuan panitia terlebih dahulu sebelum tiket
                                            diterbitkan atau pembayaran dibuka.
                                        </p>
                                    )}
                                    <Button
                                        type="submit"
                                        variant="gold"
                                        size="lg"
                                        disabled={submitting}
                                        className="w-full"
                                    >
                                        <CheckCircle2 data-icon="inline-start" aria-hidden="true" />
                                        {submitting
                                            ? 'Memproses Pesanan...'
                                            : requiresApproval
                                              ? 'Ajukan Pendaftaran'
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
