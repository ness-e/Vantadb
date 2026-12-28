// shared/ui Meter — Ark progress: determinate bar with full ARIA, or an
// indeterminate "working" state when the engine reports no percentage.
// NEVER a fake percentage: pass `value={null}` instead of inventing one.
import {
  ProgressLabel,
  ProgressRange,
  ProgressRoot,
  ProgressTrack,
} from "@ark-ui/react/progress";

export function Meter({
  value,
  label,
  display,
}: {
  /** 0-100, or null when the engine cannot report progress. */
  value: number | null;
  label: string;
  /** Text next to the bar (counts, phase). Defaults to `${value}%`. */
  display?: string;
}) {
  return (
    <ProgressRoot
      value={value ?? undefined}
      min={0}
      max={100}
      className="w-full"
      aria-label={label}
    >
      <div className="flex items-baseline justify-between gap-2">
        <ProgressLabel className="label-tech text-muted-foreground">
          {label}
        </ProgressLabel>
        {/* Plain span, not ValueText: Ark overwrites ValueText children with
            its formatted value (null renders ""), which would eat the honest
            indeterminate "…" and custom count displays. */}
        <span className="font-tech text-[11px] text-muted-foreground">
          {display ?? (value === null ? "…" : `${Math.round(value)}%`)}
        </span>
      </div>
      <ProgressTrack className="mt-1 h-2 border border-foreground bg-background">
        <ProgressRange className="h-full bg-neon transition-[width] duration-150" />
      </ProgressTrack>
    </ProgressRoot>
  );
}
