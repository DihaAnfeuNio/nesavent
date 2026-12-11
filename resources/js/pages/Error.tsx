import { ArrowLeft, ShieldAlert } from '@/components/icons';
import { DomainLink } from '@/components/DomainLink';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { AppLayout } from '@/layouts/AppLayout';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const ERROR_COPY: Record<number, { title: string; detail: string }> = {
    403: {
        title: 'Akses Ditolak',
        detail: 'Anda tidak memiliki izin untuk membuka halaman atau melakukan tindakan ini.',
    },
    404: {
        title: 'Halaman Tidak Ditemukan',
        detail: 'Tautan yang Anda buka mungkin sudah berubah, dihapus, atau event belum dipublikasikan.',
    },
    429: {
        title: 'Terlalu Banyak Permintaan',
        detail: 'Anda melakukan terlalu banyak percobaan dalam waktu singkat. Silakan tunggu sebentar lalu coba lagi.',
    },
    500: {
        title: 'Gangguan Server',
        detail: 'Terjadi kesalahan internal saat memproses permintaan Anda. Silakan coba beberapa saat lagi.',
    },
};

export default function Error({ error }: Props) {
    const info = ERROR_COPY[error.status] ?? {
        title: 'Terjadi Kesalahan',
        detail: error.message || 'Permintaan tidak dapat diproses saat ini.',
    };

    return (
        <AppLayout title={`Galat ${error.status}`}>
            <div className="mx-auto flex w-full max-w-lg flex-col items-center justify-center py-10">
                <Card className="w-full border-primary/15 shadow-sm">
                    <CardHeader className="border-b border-border/70 bg-unesa-navy text-white">
                        <div className="flex items-center gap-2.5">
                            <ShieldAlert className="size-5 text-amber-300" />
                            <span className="font-mono text-sm font-bold tracking-wider text-amber-300">
                                HTTP {error.status}
                            </span>
                        </div>
                        <h1 className="mt-1 text-2xl leading-tight font-bold tracking-tight text-white">
                            {info.title}
                        </h1>
                        <CardDescription className="text-slate-200">{info.detail}</CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-4 pt-5">
                        {error.message && (
                            <p className="rounded-lg bg-muted px-3.5 py-2.5 text-xs font-medium text-muted-foreground">
                                Keterangan: {error.message}
                            </p>
                        )}
                        <div>
                            <DomainLink href="/" className={buttonVariants({ variant: 'gold' })}>
                                <ArrowLeft className="size-4" />
                                Kembali ke Beranda
                            </DomainLink>
                        </div>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
