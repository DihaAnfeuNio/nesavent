import { X } from '@/components/icons';
import { type HTMLAttributes, useEffect } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

type DialogVariant = 'default' | 'warning' | 'destructive';

const DIALOG_TOP_ACCENT: Record<DialogVariant, string> = {
    default: 'border-t-4 border-t-unesa-navy',
    warning: 'border-t-4 border-t-unesa-gold',
    destructive: 'border-t-4 border-t-destructive',
};

export function Dialog({
    open,
    onOpenChange,
    variant = 'default',
    children,
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    variant?: DialogVariant;
    children: React.ReactNode;
}) {
    useEffect(() => {
        if (!open) return;
        const prevOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') onOpenChange(false);
        };
        document.addEventListener('keydown', onKey);
        return () => {
            document.body.style.overflow = prevOverflow;
            document.removeEventListener('keydown', onKey);
        };
    }, [open, onOpenChange]);

    if (!open) return null;

    return (
        <div
            role="dialog"
            aria-modal="true"
            className="fixed inset-0 z-50 flex items-end justify-center bg-slate-950/60 p-0 backdrop-blur-xs sm:items-center sm:p-4"
            onClick={() => onOpenChange(false)}
        >
            <div
                tabIndex={-1}
                autoFocus
                className={cn(
                    'relative max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-t-2xl border border-border bg-card p-6 shadow-xl focus:outline-none sm:rounded-2xl',
                    DIALOG_TOP_ACCENT[variant],
                )}
                onClick={(e) => e.stopPropagation()}
            >
                <Button
                    variant="ghost"
                    size="icon"
                    aria-label="Tutup dialog"
                    className="absolute top-3 right-3 size-11"
                    onClick={() => onOpenChange(false)}
                >
                    <X aria-hidden="true" />
                </Button>
                {children}
            </div>
        </div>
    );
}

export function DialogHeader({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
    return <div className={cn('mb-4 flex flex-col gap-1.5 pr-8', className)} {...props} />;
}

export function DialogTitle({ className, ...props }: HTMLAttributes<HTMLHeadingElement>) {
    return <h2 className={cn('text-lg font-bold tracking-tight text-foreground', className)} {...props} />;
}

export function DialogDescription({ className, ...props }: HTMLAttributes<HTMLParagraphElement>) {
    return <p className={cn('text-sm text-muted-foreground', className)} {...props} />;
}

export function DialogFooter({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
    return (
        <div
            className={cn(
                'mt-5 flex flex-col-reverse gap-2 border-t border-border/70 pt-4 sm:flex-row sm:justify-end',
                className,
            )}
            {...props}
        />
    );
}
