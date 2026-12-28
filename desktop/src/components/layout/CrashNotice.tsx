// CrashNotice (P1-1c): when the previous session died (the Rust panic hook
// wrote a record), show it once with Copy diagnostics + Dismiss. Renders
// nothing on a clean start. The record is already drained server-side
// (`vanta_crash_take` deletes on read), so dismissing only hides the banner.
import { useEffect, useState } from "react";
import { crashTake, type CrashReport } from "../../lib/crash";
import { tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";

export function CrashNotice({ lang = connectionPrefs.get().lang ?? "es" }: { lang?: DesktopLang }) {
  const [reports, setReports] = useState<CrashReport[] | null>(null);
  const [copied, setCopied] = useState(false);
  const [dismissed, setDismissed] = useState(false);

  useEffect(() => {
    let live = true;
    void crashTake().then((r) => {
      if (live) setReports(r);
    });
    return () => {
      live = false;
    };
  }, []);

  if (dismissed || !reports || reports.length === 0) return null;

  const body = reports.map((r) => `--- ${r.name} ---\n${r.content}`).join("\n");

  async function copyAll(): Promise<void> {
    try {
      await navigator.clipboard.writeText(body);
      setCopied(true);
    } catch {
      // Clipboard denied — the <pre> below stays selectable.
    }
  }

  return (
    <div
      role="alert"
      className="flex items-start gap-3 border-b-2 border-[#C41E25] bg-card px-4 py-2 text-sm"
    >
      <div className="min-w-0 flex-1">
        <div className="font-semibold">
          {tt(lang, "crash.title", "La sesión anterior se cerró inesperadamente")}
        </div>
        <div className="text-xs text-muted-foreground">
          {tt(lang, "crash.body", "Tus datos están a salvo. Copiá el diagnóstico si vas a reportarlo.")}
        </div>
        <pre className="mt-1 max-h-24 overflow-auto border border-foreground bg-background p-2 font-mono text-[11px]">
          {body}
        </pre>
      </div>
      <div className="flex shrink-0 gap-2">
        <button
          type="button"
          onClick={() => void copyAll()}
          className="press border-2 border-foreground bg-background px-2 py-1 text-[11px] font-semibold"
        >
          {copied
            ? tt(lang, "crash.copied", "¡Copiado!")
            : tt(lang, "crash.copy", "Copiar diagnóstico")}
        </button>
        <button
          type="button"
          onClick={() => setDismissed(true)}
          className="press border-2 border-foreground bg-background px-2 py-1 text-[11px] font-semibold"
          aria-label={tt(lang, "crash.dismiss", "Descartar aviso de cierre inesperado")}
        >
          ✕
        </button>
      </div>
    </div>
  );
}
