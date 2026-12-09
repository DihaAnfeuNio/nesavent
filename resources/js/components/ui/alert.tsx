import { type VariantProps, cva } from 'class-variance-authority';
import type { HTMLAttributes } from 'react';
import { cn } from '@/lib/utils';

export const alertVariants = cva(
    'relative flex w-full items-start gap-3 rounded-xl border px-4 py-3.5 text-sm [&>svg]:mt-0.5 [&>svg]:size-5 [&>svg]:shrink-0',
    {
        variants: {
            variant: {
                default: 'border-border bg-card text-foreground',
                info: 'border-primary/20 bg-secondary text-primary',
                warning: 'border-amber-300 bg-amber-50 text-amber-950',
                destructive: 'border-red-300 bg-red-50 text-red-900',
                success: 'border-emerald-300 bg-emerald-50 text-emerald-950',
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
