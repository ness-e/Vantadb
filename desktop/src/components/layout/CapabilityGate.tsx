// CapabilityGate (P2-6): the UI rule for transport-gated features.
//
// Inline mode wraps an action control: satisfied → children untouched;
// unsatisfied → muted, click/Enter swallowed, reason exposed via title AND a
// screen-reader-only label (title alone is not reliably announced), plus
// `aria-disabled` on the wrapper.
//
// Note mode replaces a whole surface section with an explanatory panel
// (title + body + what-to-do-instead) when the transport cannot serve it at
// all — e.g. the graph lens in a WASM build.
import type { ReactNode } from "react";

interface GateProps {
  /** Capability satisfied on the active transport. */
  met: boolean;
  /** Why not — shown on hover/focus and announced to screen readers. */
  reason: string;
  children: ReactNode;
}

export function CapabilityGate({ met, reason, children }: GateProps): ReactNode {
  if (met) return <>{children}</>;
  return (
    <span
      className="inline-flex cursor-not-allowed opacity-50"
      title={reason}
      aria-disabled="true"
      data-capability-gated="true"
      onClickCapture={(e) => {
        // Swallow mouse AND keyboard activation (Enter/Space on a button
        // fires click) so a gated control can never dispatch.
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <span className="sr-only">{reason}</span>
      {children}
    </span>
  );
}

interface NoteProps {
  title: string;
  body: string;
  action?: string;
}

/** Full-panel explanation for a lens the transport cannot serve. */
export function CapabilityNote({ title, body, action }: NoteProps): ReactNode {
  return (
    <section
      className="mx-auto mt-6 max-w-2xl border-2 border-foreground bg-card p-8"
      aria-label={title}
    >
      <div className="font-display text-2xl text-stencil">{title}</div>
      <p className="mt-2 text-sm text-muted-foreground">{body}</p>
      {action && <p className="mt-3 text-sm font-semibold text-accent-text">{action}</p>}
    </section>
  );
}
