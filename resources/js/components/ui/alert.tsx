import { type VariantProps, cva } from 'class-variance-authority';
import type { HTMLAttributes } from 'react';
import { cn } from '@/lib/utils';

export const alertVariants = cva(
    'relative flex w-full items-start gap-3 rounded-xl border border-l-4 px-4 py-3.5 text-sm shadow-2xs [&>svg]:mt-0.5 [&>svg]:size-5 [&>svg]:shrink-0',
    {
        variants: {
            variant: {
                default: 'border-border border-l-unesa-navy bg-card text-foreground [&>svg]:text-unesa-navy',
                info: 'border-primary/20 border-l-unesa-navy bg-secondary/75 text-unesa-navy [&>svg]:text-unesa-navy',
                warning:
                    'border-amber-300/90 border-l-unesa-gold bg-unesa-gold-soft/80 text-amber-950 [&>svg]:text-amber-700',
                destructive: 'border-red-200 border-l-destructive bg-red-50/90 text-red-950 [&>svg]:text-destructive',
                success:
                    'border-emerald-200 border-l-emerald-600 bg-emerald-50/90 text-emerald-950 [&>svg]:text-emerald-700',
            },
        },
        defaultVariants: {
            variant: 'default',
        },
    },
);

export interface AlertProps extends HTMLAttributes<HTMLDivElement>, VariantProps<typeof alertVariants> {}

export function Alert({ className, variant, ...props }: AlertProps) {
    return <div role="alert" data-slot="alert" className={cn(alertVariants({ variant }), className)} {...props} />;
}

export function AlertTitle({ className, ...props }: HTMLAttributes<HTMLHeadingElement>) {
    return <h5 data-slot="alert-title" className={cn('leading-snug font-bold tracking-tight', className)} {...props} />;
}

export function AlertDescription({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
    return (
        <div data-slot="alert-description" className={cn('text-sm leading-relaxed opacity-90', className)} {...props} />
    );
}
