import { AlertCircle } from '@/components/icons';
import type { HTMLAttributes, LabelHTMLAttributes } from 'react';
import { cn } from '@/lib/utils';

export function FieldGroup({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
    return <div data-slot="field-group" className={cn('flex flex-col gap-4', className)} {...props} />;
}

export function Field({
    className,
    invalid,
    disabled,
    ...props
}: HTMLAttributes<HTMLDivElement> & { invalid?: boolean; disabled?: boolean }) {
    return (
        <div
            data-slot="field"
            data-invalid={invalid ? 'true' : undefined}
            data-disabled={disabled ? 'true' : undefined}
            className={cn('flex flex-col gap-1.5', className)}
            {...props}
        />
    );
}

export function FieldLabel({ className, ...props }: LabelHTMLAttributes<HTMLLabelElement>) {
    return (
        <label
            data-slot="field-label"
            className={cn('text-sm leading-none font-semibold text-foreground', className)}
            {...props}
        />
    );
}

export function FieldDescription({ className, ...props }: HTMLAttributes<HTMLParagraphElement>) {
    return <p data-slot="field-description" className={cn('text-xs text-muted-foreground', className)} {...props} />;
}

export function FieldError({ message, className }: { message?: string | null; className?: string }) {
    if (!message) return null;
    return (
        <p
            role="alert"
            data-slot="field-error"
            className={cn('inline-flex items-start gap-1.5 text-xs font-medium text-destructive', className)}
        >
            <AlertCircle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>{message}</span>
        </p>
    );
}
