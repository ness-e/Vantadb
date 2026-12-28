// shared/ui Check + Toggle — Ark checkbox/switch for managed state,
// keyboard and screen-reader semantics. Linocut styling on top.
import {
  CheckboxControl,
  CheckboxHiddenInput,
  CheckboxIndicator,
  CheckboxLabel,
  CheckboxRoot,
} from "@ark-ui/react/checkbox";
import {
  SwitchControl,
  SwitchHiddenInput,
  SwitchLabel,
  SwitchRoot,
  SwitchThumb,
} from "@ark-ui/react/switch";

export function Check({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
}) {
  return (
    <CheckboxRoot
      checked={checked}
      onCheckedChange={(d) => onChange(d.checked === true)}
      className="flex cursor-pointer items-center gap-2"
    >
      <CheckboxControl className="flex h-5 w-5 items-center justify-center border-2 border-control bg-background data-[state=checked]:bg-neon">
        <CheckboxIndicator className="text-sm leading-none text-background">
          ✓
        </CheckboxIndicator>
      </CheckboxControl>
      <CheckboxLabel className="text-sm">{label}</CheckboxLabel>
      <CheckboxHiddenInput />
    </CheckboxRoot>
  );
}

export function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
}) {
  return (
    <SwitchRoot
      checked={checked}
      onCheckedChange={(d) => onChange(d.checked === true)}
      className="flex cursor-pointer items-center gap-2"
    >
      <SwitchControl className="flex h-5 w-9 items-center border-2 border-control bg-background px-0.5 data-[state=checked]:justify-end">
        <SwitchThumb className="h-3 w-3 bg-foreground" />
      </SwitchControl>
      <SwitchLabel className="text-sm">{label}</SwitchLabel>
      <SwitchHiddenInput />
    </SwitchRoot>
  );
}
