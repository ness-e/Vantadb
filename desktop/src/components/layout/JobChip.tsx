// JobChip (P3-8): the StatusBar job count expands into a popover listing
// active jobs with live progress and per-job cancel. Finished jobs are not
// listed (they report inline where they ran); errors surface here muted with
// the engine message on title-hover. Dismisses on Escape / outside click /
// selection — never traps focus, never auto-dismisses.
import { useEffect, useRef, useState } from "react";
import { jobCancel, type JobState } from "../../lib/jobs";
import { tp, tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";

function pct(done: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(100, Math.round((done / total) * 100));
}

export function JobChip({
  jobs,
  lang = connectionPrefs.get().lang ?? "es",
  onChanged,
}: {
  /** Active (running) jobs to list. */
  jobs: JobState[];
  lang?: DesktopLang;
  /** Refresh signal after a cancel lands (parent re-polls). */
  onChanged?: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState<number | null>(null);
  const boxRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const onDown = (e: MouseEvent) => {
      if (boxRef.current && !boxRef.current.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onDown);
    };
  }, [open ]);

  async function cancel(id: number) {
    setBusy(id);
    try {
      await jobCancel(id);
      onChanged?.();
    } catch {
      // Best-effort: the next poll reconciles (job finished meanwhile).
    } finally {
      setBusy(null);
    }
  }

  if (jobs.length === 0) return null;

  return (
    <div ref={boxRef} className="relative">
      <button
        type="button"
        aria-expanded={open}
        aria-label={tt(lang, "jobchip.title", "Trabajos en curso")}
        title={tt(lang, "jobchip.title", "Trabajos en curso")}
        onClick={() => setOpen((v) => !v)}
        className="press border-2 border-foreground bg-background px-2 py-0.5 text-[11px] font-semibold"
      >
        {tp(lang, "shell.statusJobs", "{n} jobs", { n: String(jobs.length) })}
      </button>
      {open && (
        <div
          role="dialog"
          aria-label={tt(lang, "jobchip.title", "Trabajos en curso")}
          className="absolute bottom-full left-0 z-50 mb-2 w-72 border-2 border-foreground bg-card p-2 shadow-ink"
        >
          <ul className="space-y-2">
            {jobs.map((j) => (
              <li key={j.id} className="border border-foreground bg-background p-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-tech text-[11px] font-bold">{j.kind}</span>
                  <button
                    type="button"
                    disabled={busy === j.id}
                    onClick={() => void cancel(j.id)}
                    className="press shrink-0 border border-foreground px-1.5 py-0.5 text-xs font-semibold disabled:opacity-50"
                    aria-label={`${tt(lang, "jobchip.cancel", "Cancelar")} ${j.kind}`}
                  >
                    {busy === j.id
                      ? tt(lang, "jobchip.cancelling", "Cancelando…")
                      : tt(lang, "jobchip.cancel", "Cancelar")}
                  </button>
                </div>
                <div
                  className="mt-1 h-2 border border-foreground bg-card"
                  role="progressbar"
                  aria-valuemin={0}
                  aria-valuemax={j.total}
                  aria-valuenow={j.done}
                  aria-label={`${j.kind} ${pct(j.done, j.total)}%`}
                >
                  <div className="h-full bg-neon" style={{ width: `${pct(j.done, j.total)}%` }} />
                </div>
                <div className="mt-0.5 font-tech text-xs text-muted-foreground">
                  {j.done}/{j.total}
                  {j.phase ? ` · ${j.phase}` : ""}
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
