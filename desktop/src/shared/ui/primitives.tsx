// Design-system seed (P3-6): the two atoms the new chrome is built from.
// Planned rule: `shared/ui` imports NOTHING from features/entities — pure
// props in, accessible markup out. Ark UI adoption lands with the first
// primitive that needs managed focus (Dialog); these two don't.
import type { ReactNode } from "react";

/** Rail navigation button — flat by default (the rail is chrome, not a
 * stack of actions); the active destination carries the 2px ink identity.
 * No press shadow: twelve shadows in a column is noise, not depth. */
export function NavButton({
  icon,
  label,
  hint,
  title,
  active,
  onClick,
}: {
  icon: ReactNode;
  label: string;
  hint?: string;
  title?: string;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      aria-label={title ?? label}
      title={title ?? label}
      className={`flex w-full items-center gap-3 border-2 px-3 py-2 text-left text-sm font-semibold transition-colors ${
        active
          ? "border-foreground bg-foreground text-background"
          : "border-transparent bg-background hover:bg-surface-3"
      }`}
    >
      <span className="text-neon">{icon}</span>
      {label}
      {hint && <span className="ml-auto font-tech text-[11px] text-accent-text">{hint}</span>}
    </button>
  );
}

/** Status dot + text — colour is never the only carrier (dot + words). */
export function StatusDot({
  tone,
  label,
  pulse,
}: {
  tone: "ok" | "warn" | "bad" | "idle";
  label: string;
  pulse?: boolean;
}) {
  const fill =
    tone === "ok"
      ? "bg-neon"
      : tone === "warn"
        ? "bg-amber-500"
        : tone === "bad"
          ? "bg-destructive"
          : "bg-muted-foreground";
  return (
    <span className="inline-flex items-center gap-1.5">
      <span
        aria-hidden="true"
        className={`h-1.5 w-1.5 rounded-full ${fill}${pulse ? " animate-pulse-ring" : ""}`}
      />
      <span>{label}</span>
    </span>
  );
}
