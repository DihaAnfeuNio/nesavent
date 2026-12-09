import type { ButtonHTMLAttributes, HTMLAttributes } from 'react';
import { createContext, useContext } from 'react';
import { cn } from '@/lib/utils';

interface TabsCtx {
    value: string;
    onValueChange: (val: string) => void;
}

const TabsContext = createContext<TabsCtx | null>(null);

export function Tabs({
    value,
    onValueChange,
    className,
    children,
}: {
    value: string;
    onValueChange: (val: string) => void;
    className?: string;
    children: React.ReactNode;
}) {
    return (
        <TabsContext.Provider value={{ value, onValueChange }}>
            <div data-slot="tabs" className={cn('flex flex-col gap-4', className)}>
                {children}
            </div>
        </TabsContext.Provider>
    );
}

export function TabsList({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
    return (
        <div
            role="tablist"
            data-slot="tabs-list"
            className={cn(
                'inline-flex flex-wrap items-center gap-1 rounded-xl border border-border bg-muted p-1',
                className,
            )}
            {...props}
        />
    );
}

export function TabsTrigger({
    value,
    className,
    children,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { value: string }) {
    const ctx = useContext(TabsContext);
    const active = ctx?.value === value;
    return (
        <button
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => ctx?.onValueChange(value)}
            className={cn(
                'inline-flex min-h-11 items-center gap-2 rounded-lg px-3.5 py-2 text-sm font-semibold transition-all cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring active:translate-y-px',
                active ? 'bg-card text-primary shadow-2xs' : 'text-muted-foreground hover:text-foreground',
                className,
            )}
            {...props}
        >
            {children}
        </button>
    );
}

export function TabsContent({
    value,
    className,
    children,
}: {
    value: string;
    className?: string;
    children: React.ReactNode;
}) {
    const ctx = useContext(TabsContext);
    if (ctx?.value !== value) return null;
    return (
        <div role="tabpanel" data-slot="tabs-content" className={cn('flex flex-col gap-4', className)}>
            {children}
        </div>
    );
}
