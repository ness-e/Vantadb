// Update banner (Batch B3): renders the updater state machine in the App
// notice area. Checking shows a spinner line, available shows version +
// notes with a Download+Install button, up-to-date stays quiet, error shows
// the message. Idle renders nothing (check runs on mount, Tauri only).
import { useEffect, useReducer, useState } from "react";
import {
  checkForUpdates,
  initialUpdateState,
  installAndRestart,
  updateReducer,
} from "../../lib/updater";
import { tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";

export function UpdateBanner({ lang = connectionPrefs.get().lang ?? "es" }: { lang?: DesktopLang }) {
  const [state, dispatch] = useReducer(updateReducer, initialUpdateState);
  const [installing, setInstalling] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);
  // Errors never auto-dismiss (design system), but the user can always
  // clear the banner — a stuck error bar with no exit is a trap.
  const [dismissed, setDismissed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    dispatch({ type: "check" });
    void checkForUpdates().then(
      (found) => {
        if (cancelled) return;
        if (found) dispatch({ type: "available", version: found.version, notes: found.notes });
        else dispatch({ type: "up-to-date" });
      },
      (err: unknown) => {
        if (cancelled) return;
        dispatch({
          type: "error",
          message: err instanceof Error ? err.message : String(err),
        });
      },
    );
    return () => {
      cancelled = true;
    };
  }, []);

  async function handleInstall() {
    setInstalling(true);
    setInstallError(null);
    dispatch({ type: "downloading" });
    try {
      await installAndRestart();
      dispatch({ type: "downloaded", version: state.status === "available" ? state.version : "" });
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setInstallError(message);
      dispatch({ type: "error", message });
    } finally {
      setInstalling(false);
    }
  }

  if (dismissed || state.status === "idle" || state.status === "up-to-date") return null;

  const bar =
    "flex items-center gap-2 border-b-2 border-foreground bg-card px-3 py-1 text-[11px]";

  if (state.status === "checking") {
    return (
      <div className={bar} role="status" aria-live="polite">
        <span aria-hidden="true">⟳</span>
        <span>{tt(lang, "update.checking", "Buscando actualizaciones…")}</span>
      </div>
    );
  }

  if (state.status === "available" || state.status === "downloading") {
    const busy = installing || state.status === "downloading";
    return (
      <div className={bar} role="status" aria-live="polite">
        <span>
          {tt(lang, "update.available", "Actualización disponible")}:{" "}
          <strong>{state.status === "available" ? state.version : "…"}</strong>
          {state.status === "available" && state.notes ? ` — ${state.notes}` : ""}
        </span>
        <button
          type="button"
          onClick={() => void handleInstall()}
          disabled={busy}
          className="press ml-auto border-2 border-foreground bg-neon px-2 py-0.5 text-[10px] font-bold text-accent-foreground disabled:opacity-50"
        >
          {busy
            ? tt(lang, "update.installing", "Instalando…")
            : tt(lang, "update.downloadInstall", "Descargar e instalar")}
        </button>
      </div>
    );
  }

  if (state.status === "downloaded") {
    return (
      <div className={bar} role="status" aria-live="polite">
        <span>
          {tt(lang, "update.downloaded", "Actualización instalada — reiniciando…")} ({state.version})
        </span>
      </div>
    );
  }

  return (
    <div className={bar} role="alert">
      <span>
        {tt(lang, "update.error", "No se pudo buscar actualizaciones")}: {state.status === "error" ? state.message : installError ?? ""}
      </span>
      <button
        type="button"
        onClick={() => setDismissed(true)}
        className="press ml-auto border-2 border-foreground bg-background px-2 py-0.5 text-xs font-semibold"
        aria-label={tt(lang, "update.dismiss", "Descartar aviso de actualización")}
      >
        ✕
      </button>
    </div>
  );
}
