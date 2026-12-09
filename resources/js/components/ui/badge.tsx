import { type VariantProps, cva } from 'class-variance-authority';
import type { HTMLAttributes } from 'react';
import { cn } from '@/lib/utils';

export const badgeVariants = cva(
    'inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-xs font-semibold whitespace-nowrap transition-colors',
    {
        variants: {
            variant: {
                default: 'border-primary/15 bg-primary text-primary-foreground',
                secondary: 'border-border bg-secondary text-secondary-foreground',
                gold: 'border-amber-300 bg-unesa-gold-soft text-amber-900',
                success: 'border-emerald-200 bg-emerald-50 text-emerald-800',
                warning: 'border-amber-200 bg-amber-50 text-amber-900',
                destructive: 'border-red-200 bg-red-50 text-red-800',
                outline: 'border-border bg-card text-muted-foreground',
            },
        },
        defaultVariants: {
            variant: 'secondary',
        },
    },
);

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement>, VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
    return <span data-slot="badge" className={cn(badgeVariants({ variant }), className)} {...props} />;
}
