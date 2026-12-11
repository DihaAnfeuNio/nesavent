import { Select as BaseSelect } from '@base-ui/react/select';
import { Check, ChevronDown } from '@/components/icons';
import {
    type ChangeEvent,
    Children,
    Fragment,
    type OptgroupHTMLAttributes,
    type OptionHTMLAttributes,
    type ReactElement,
    type ReactNode,
    type SelectHTMLAttributes,
    isValidElement,
    useMemo,
} from 'react';
import { cn } from '@/lib/utils';

const EMPTY_VALUE_SENTINEL = '__nesavent_empty__';

interface ExtractedOption {
    value: string;
    label: string;
    disabled?: boolean;
}

type ExtractedEntry =
    | { kind: 'option'; option: ExtractedOption }
    | { kind: 'group'; label: string; options: ExtractedOption[] };

function extractText(node: ReactNode): string {
    if (node === null || node === undefined || typeof node === 'boolean') return '';
    if (typeof node === 'string' || typeof node === 'number') return String(node);
    if (Array.isArray(node)) return node.map(extractText).join('');
    if (isValidElement<{ children?: ReactNode }>(node)) {
        return extractText(node.props.children);
    }
    return '';
}

function toOption(
    opt: ReactElement<OptionHTMLAttributes<HTMLOptionElement> & { children?: ReactNode }>,
): ExtractedOption {
    const label = extractText(opt.props.children).trim();
    const rawValue = opt.props.value !== undefined ? String(opt.props.value) : label;
    return {
        value: rawValue === '' ? EMPTY_VALUE_SENTINEL : rawValue,
        label: label || rawValue,
        disabled: opt.props.disabled,
    };
}

function extractEntries(children: ReactNode): { entries: ExtractedEntry[]; flatOptions: ExtractedOption[] } {
    const entries: ExtractedEntry[] = [];
    const flatOptions: ExtractedOption[] = [];

    for (const child of Children.toArray(children)) {
        if (!isValidElement(child)) continue;

        if (child.type === Fragment) {
            const frag = child as ReactElement<{ children?: ReactNode }>;
            const nested = extractEntries(frag.props.children);
            entries.push(...nested.entries);
            flatOptions.push(...nested.flatOptions);
            continue;
        }

        if (child.type === 'option') {
            const option = toOption(
                child as ReactElement<OptionHTMLAttributes<HTMLOptionElement> & { children?: ReactNode }>,
            );
            entries.push({ kind: 'option', option });
            flatOptions.push(option);
            continue;
        }

        if (child.type === 'optgroup') {
            const group = child as ReactElement<OptgroupHTMLAttributes<HTMLOptGroupElement> & { children?: ReactNode }>;
            const nested = extractEntries(group.props.children);
            if (nested.flatOptions.length > 0) {
                entries.push({
                    kind: 'group',
                    label: group.props.label ?? '',
                    options: nested.flatOptions,
                });
                flatOptions.push(...nested.flatOptions);
            }
        }
    }

    return { entries, flatOptions };
}

export function Select({
    className,
    children,
    id,
    name,
    value,
    defaultValue,
    onChange,
    disabled,
    required,
    'aria-invalid': ariaInvalid,
    'aria-label': ariaLabel,
}: SelectHTMLAttributes<HTMLSelectElement>) {
    const { entries, flatOptions } = useMemo(() => extractEntries(children), [children]);

    const encodeValue = (raw: string | number | readonly string[] | undefined): string | undefined => {
        if (raw === undefined || raw === null) return undefined;
        const str = Array.isArray(raw) ? String(raw[0] ?? '') : String(raw);
        return str === '' ? EMPTY_VALUE_SENTINEL : str;
    };

    const encodedValue = encodeValue(value);
    const encodedDefault = encodeValue(defaultValue) ?? flatOptions[0]?.value;
    const isEmptySelected = (encodedValue ?? encodedDefault) === EMPTY_VALUE_SENTINEL;

    const handleValueChange = (next: string | null) => {
        if (!onChange) return;
        const decoded = next === null || next === EMPTY_VALUE_SENTINEL ? '' : next;
        const syntheticEvent = {
            target: { value: decoded, name: name ?? '' },
            currentTarget: { value: decoded, name: name ?? '' },
        } as unknown as ChangeEvent<HTMLSelectElement>;
        onChange(syntheticEvent);
    };

    const renderItem = (opt: ExtractedOption) => (
        <BaseSelect.Item
            key={opt.value}
            value={opt.value}
            disabled={opt.disabled}
            className="flex min-h-10 cursor-pointer items-center justify-between gap-2.5 rounded-lg px-2.5 py-2 text-sm leading-snug text-foreground outline-none select-none data-[highlighted]:bg-secondary data-[highlighted]:text-unesa-navy data-[selected]:font-semibold data-[selected]:text-unesa-navy data-[disabled]:pointer-events-none data-[disabled]:opacity-50 sm:min-h-9"
        >
            <BaseSelect.ItemText className="min-w-0 flex-1">{opt.label}</BaseSelect.ItemText>
            <BaseSelect.ItemIndicator>
                <Check className="size-4 shrink-0 text-unesa-navy" aria-hidden="true" />
            </BaseSelect.ItemIndicator>
        </BaseSelect.Item>
    );

    return (
        <BaseSelect.Root
            value={encodedValue}
            defaultValue={encodedValue === undefined ? encodedDefault : undefined}
            onValueChange={handleValueChange}
            disabled={disabled}
            required={required}
            name={name}
            items={flatOptions}
            modal={false}
        >
            <BaseSelect.Trigger
                id={id}
                data-slot="select"
                aria-invalid={ariaInvalid}
                aria-label={ariaLabel}
                className={cn(
                    'group flex h-11 w-full min-w-0 cursor-pointer items-center justify-between gap-2 rounded-lg border border-input bg-card px-3 py-2 text-left text-sm shadow-2xs transition-colors hover:border-primary/50 focus-visible:border-primary focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-primary disabled:cursor-not-allowed disabled:bg-muted disabled:opacity-60 aria-invalid:border-destructive aria-invalid:outline-destructive data-[popup-open]:border-primary',
                    isEmptySelected ? 'text-muted-foreground' : 'font-medium text-foreground',
                    className,
                )}
            >
                <BaseSelect.Value className="min-w-0 flex-1 truncate" />
                <BaseSelect.Icon className="shrink-0 text-muted-foreground transition-transform duration-150 group-data-[popup-open]:rotate-180">
                    <ChevronDown className="size-4" aria-hidden="true" />
                </BaseSelect.Icon>
            </BaseSelect.Trigger>

            <BaseSelect.Portal>
                <BaseSelect.Positioner
                    alignItemWithTrigger={false}
                    align="start"
                    sideOffset={6}
                    collisionPadding={12}
                    className="z-50 outline-none"
                >
                    <BaseSelect.Popup className="max-h-[min(22rem,var(--available-height))] min-w-[var(--anchor-width)] max-w-[min(24rem,calc(100vw-2rem))] overflow-y-auto rounded-xl border border-border bg-card p-1.5 text-sm shadow-lg ring-1 ring-slate-950/5 outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                        <BaseSelect.List className="flex flex-col gap-0.5">
                            {entries.map((entry, idx) =>
                                entry.kind === 'option' ? (
                                    renderItem(entry.option)
                                ) : (
                                    <BaseSelect.Group
                                        key={`${entry.label}-${idx}`}
                                        className={idx > 0 ? 'mt-1 border-t border-border/60 pt-1' : undefined}
                                    >
                                        {entry.label && (
                                            <BaseSelect.GroupLabel className="px-2.5 pt-1.5 pb-1 text-[11px] font-bold tracking-wider text-muted-foreground uppercase">
                                                {entry.label}
                                            </BaseSelect.GroupLabel>
                                        )}
                                        {entry.options.map(renderItem)}
                                    </BaseSelect.Group>
                                ),
                            )}
                        </BaseSelect.List>
                    </BaseSelect.Popup>
                </BaseSelect.Positioner>
            </BaseSelect.Portal>
        </BaseSelect.Root>
    );
}
