// shared/ui Picker — Ark select: typeahead, keyboard, listbox semantics.
// Controlled (value + onChange); options are plain data.
import { useMemo } from "react";
import {
  createListCollection,
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectLabel,
  SelectPositioner,
  SelectRoot,
  SelectTrigger,
  SelectValueText,
} from "@ark-ui/react/select";

export interface PickerOption {
  value: string;
  label: string;
}

export function Picker({
  label,
  value,
  onChange,
  options,
  error,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: PickerOption[];
  error?: string | null;
  placeholder?: string;
}) {
  const collection = useMemo(() => createListCollection({ items: options }), [options]);
  return (
    <div>
      <SelectRoot
        collection={collection}
        value={value ? [value] : []}
        onValueChange={(d) => {
          const next = d.value[0];
          if (typeof next === "string") onChange(next);
        }}
      >
        <SelectLabel className="label-tech mb-1 block">{label}</SelectLabel>
        <SelectTrigger
          className={`flex w-full items-center justify-between gap-2 border bg-surface-inset px-2.5 py-1.5 text-sm ${
            error ? "border-destructive" : "border-control"
          }`}
        >
          <SelectValueText placeholder={placeholder ?? label} />
          <span aria-hidden="true" className="font-tech text-xs">
            ▾
          </span>
        </SelectTrigger>
        <SelectPositioner>
          <SelectContent className="z-50 max-h-64 overflow-y-auto border-2 border-foreground bg-card p-1 shadow-ink">
            {options.map((o) => (
              <SelectItem
                key={o.value}
                item={o}
                className="flex cursor-pointer items-center justify-between gap-2 px-2 py-1 text-sm data-[highlighted]:bg-neon data-[highlighted]:text-background"
              >
                <SelectItemText>{o.label}</SelectItemText>
                <SelectItemIndicator aria-hidden="true">✓</SelectItemIndicator>
              </SelectItem>
            ))}
          </SelectContent>
        </SelectPositioner>
      </SelectRoot>
      {error && (
        <p role="alert" className="mt-1 text-xs text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
