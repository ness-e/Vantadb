// StatusBar (P3-5): the job home + connection identity, always visible.
//
// Left: connection dot + name (or "sin backend"), active job count.
// Right: app version. Errors never auto-dismiss and never replace content —
// a failed poll keeps the last good state plus a muted error word.
// Everything here is glanceable text, never colour-only (StatusDot).
import { useJobsPoll, refreshJobs } from "../../lib/jobs-poll";
import { APP_VERSION } from "../../lib/appInfo";
import { tp, tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";
import { StatusDot } from "../../shared/ui/primitives";
import { JobChip } from "./JobChip";
import type { VantaState } from "../../hooks/useConnectionState";

export function StatusBar({
  state,
  lang = connectionPrefs.get().lang ?? "es",
}: {
  state: VantaState;
  lang?: DesktopLang;
}) {
  const jobs = useJobsPoll();
  const activeName = state.active ? state.active.name : null;

  return (
    <footer
      aria-label={tt(lang, "shell.statusBar", "Barra de estado")}
      className="flex shrink-0 items-center gap-3 border-t-2 border-foreground bg-card px-3 py-1 font-tech text-[11px] text-muted-foreground"
    >
      {state.healthStatus === "ok" && activeName ? (
        <StatusDot
          tone="ok"
          pulse
          label={tp(lang, "shell.statusConn", "{name} · conectado", { name: activeName })}
        />
      ) : (
        <StatusDot
          tone="idle"
          label={tt(lang, "shell.noBackendShort", "sin backend")}
        />
      )}
      {jobs.active.length > 0 ? (
        <JobChip jobs={jobs.active} lang={lang} onChanged={refreshJobs} />
      ) : null}
      {jobs.error && (
        <span title={jobs.error}>{tt(lang, "shell.statusJobsErr", "jobs: error")}</span>
      )}
      <span className="ml-auto">
        {tp(lang, "shell.statusVersion", "v{version}", { version: APP_VERSION })}
      </span>
    </footer>
  );
}
