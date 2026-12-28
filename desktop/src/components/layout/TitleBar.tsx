import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isEmbedded } from "../../transport";
import { APP_NAME } from "../../lib/appInfo";
// DESKTOP-40-slice2: aria-labels vía tt() + reactividad de idioma.
import { tt, type DesktopLang } from "../../i18n";
import { connectionPrefs, LANG_EVENT } from "../../store/connections";

/**
 * TitleBar (FIND-19) — custom window chrome so the app doesn't feel like an
 * embedded web page. Rendered only on the Tauri build (isEmbedded guard in
 * App.tsx); web builds keep native browser chrome.
 *
 * Requires capabilities: core:window:allow-{minimize,toggle-maximize,close,
 * start-dragging} (desktop/src-tauri/capabilities/default.json).
 */

// Lazy: getCurrentWindow() a nivel de módulo explota fuera de Tauri (no hay
// window.__TAURI_INTERNALS__) y mataba TODA la build web en blanco.
function win() {
  if (isEmbedded) return null;
  return getCurrentWindow();
}

function ControlButton(props: {
  label: string;
  glyph: string;
  danger?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      aria-label={props.label}
      title={props.label}
      onClick={props.onClick}
      // P1-6a2: the chrome must show keyboard focus — the default outline was
      // invisible against the 2px borders. `:focus-visible` only, so mouse
      // users never see a stuck ring.
      className={`flex h-9 w-10 items-center justify-center text-sm transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--ring)] ${
        props.danger
          ? "text-[var(--foreground)] hover:bg-[#C41E25] hover:text-white"
          : "text-[var(--foreground)] hover:bg-black/10 dark:hover:bg-white/15"
      }`}
    >
      {props.glyph}
    </button>
  );
}

export function TitleBar() {
  const w = win();
  const [lang, setLang] = useState<DesktopLang>(connectionPrefs.get().lang ?? "es");
  // P1-6a2: the maximise glyph must reflect reality (□ windowed, ❐ maximised).
  // Initial state + refresh after every toggle + OS-level changes (snap,
  // double-click) via the resize event. Outside Tauri there is no window to
  // query — stays windowed.
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!w) return;
    let unlisten: (() => void) | undefined;
    void w.isMaximized().then(setMaximized);
    void w.listen("tauri://resize", () => {
      void w.isMaximized().then(setMaximized);
    }).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, [w]);
  useEffect(() => {
    const sync = () => setLang(connectionPrefs.get().lang ?? "es");
    window.addEventListener(LANG_EVENT, sync);
    return () => window.removeEventListener(LANG_EVENT, sync);
  }, []);
  return (
    <div
      data-tauri-drag-region
      onDoubleClick={() => void w?.toggleMaximize()}
      className="flex h-9 shrink-0 select-none items-center justify-between border-b-2 border-black bg-[var(--background)]"
    >
      <span
        data-tauri-drag-region
        className="flex items-center gap-2 pl-3 font-[family-name:var(--font-space-mono)] text-xs uppercase tracking-widest text-[var(--foreground)]"
      >
        <img src="/mark.svg" alt="" aria-hidden="true" className="h-4 w-4" draggable={false} />
        {APP_NAME}
      </span>
      <div className="flex h-9 items-stretch">
        <ControlButton
          label={tt(lang, "titlebar.minimize", "Minimizar")}
          glyph="─"
          onClick={() => void w?.minimize()}
        />
        <ControlButton
          label={tt(lang, "titlebar.maximize", "Maximizar / restaurar")}
          glyph={maximized ? "❐" : "□"}
          onClick={() => void w?.toggleMaximize()}
        />
        <ControlButton
          label={tt(lang, "titlebar.close", "Cerrar")}
          glyph="✕"
          danger
          onClick={() => void w?.close()}
        />
      </div>
    </div>
  );
}
