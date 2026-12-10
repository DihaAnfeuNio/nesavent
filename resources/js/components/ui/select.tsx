import { Select as BaseSelect } from '@base-ui/react/select';
import { Check, ChevronDown } from 'lucide-react';
import {
    type ChangeEvent,
    Children,
    Fragment,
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

function extractText(node: ReactNode): string {
    if (node === null || node === undefined || typeof node === 'boolean') return '';
    if (typeof node === 'string' || typeof node === 'number') return String(node);
    if (Array.isArray(node)) return node.map(extractText).join('');
    if (isValidElement<{ children?: ReactNode }>(node)) {
        return extractText(node.props.children);
    }
    return '';
}

function extractOptions(children: ReactNode): ExtractedOption[] {
    const items: ExtractedOption[] = [];

    for (const child of Children.toArray(children)) {
        if (!isValidElement(child)) continue;

        if (child.type === Fragment) {
            const frag = child as ReactElement<{ children?: ReactNode }>;
            items.push(...extractOptions(frag.props.children));
            continue;
        }

        if (child.type === 'option') {
            const opt = child as ReactElement<OptionHTMLAttributes<HTMLOptionElement> & { children?: ReactNode }>;
            const label = extractText(opt.props.children).trim();
            const rawValue = opt.props.value !== undefined ? String(opt.props.value) : label;
            items.push({
                value: rawValue === '' ? EMPTY_VALUE_SENTINEL : rawValue,
                label: label || rawValue,
                disabled: opt.props.disabled,
            });
            continue;
        }

        if (child.type === 'optgroup') {
            const group = child as ReactElement<{ children?: ReactNode }>;
            items.push(...extractOptions(group.props.children));
        }
    }

    return items;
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
    const options = useMemo(() => extractOptions(children), [children]);

    const encodeValue = (raw: string | number | readonly string[] | undefined): string | undefined => {
        if (raw === undefined || raw === null) return undefined;
        const str = Array.isArray(raw) ? String(raw[0] ?? '') : String(raw);
        return str === '' ? EMPTY_VALUE_SENTINEL : str;
    };

    const encodedValue = encodeValue(value);
    const encodedDefault = encodeValue(defaultValue) ?? options[0]?.value;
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

    return (
        <BaseSelect.Root
            value={encodedValue}
            defaultValue={encodedValue === undefined ? encodedDefault : undefined}
            onValueChange={handleValueChange}
            disabled={disabled}
            required={required}
            name={name}
            items={options}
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
                <BaseSelect.Value className="truncate" />
                <BaseSelect.Icon className="shrink-0 text-muted-foreground transition-transform duration-150 group-data-[popup-open]:rotate-180">
                    <ChevronDown className="size-4" aria-hidden="true" />
                </BaseSelect.Icon>
            </BaseSelect.Trigger>

            <BaseSelect.Portal>
                <BaseSelect.Positioner alignItemWithTrigger={false} sideOffset={6} className="z-50 outline-none">
                    <BaseSelect.Popup className="max-h-72 w-[var(--anchor-width)] min-w-44 overflow-y-auto rounded-xl border border-border bg-card p-1.5 text-sm shadow-lg ring-1 ring-slate-950/5 outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                        <BaseSelect.List className="flex flex-col gap-0.5">
                            {options.map((opt) => (
                                <BaseSelect.Item
                                    key={opt.value}
                                    value={opt.value}
                                    disabled={opt.disabled}
                                    className="flex min-h-10 cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-sm text-foreground outline-none select-none data-[highlighted]:bg-secondary data-[highlighted]:text-unesa-navy data-[selected]:font-semibold data-[selected]:text-unesa-navy data-[disabled]:pointer-events-none data-[disabled]:opacity-50 sm:min-h-9"
                                >
                                    <BaseSelect.ItemText className="truncate">{opt.label}</BaseSelect.ItemText>
                                    <BaseSelect.ItemIndicator>
                                        <Check className="size-4 shrink-0 text-unesa-navy" aria-hidden="true" />
                                    </BaseSelect.ItemIndicator>
                                </BaseSelect.Item>
                            ))}
                        </BaseSelect.List>
                    </BaseSelect.Popup>
                </BaseSelect.Positioner>
            </BaseSelect.Portal>
        </BaseSelect.Root>
    );
}
