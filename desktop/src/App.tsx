import { useEffect, useMemo, useState } from "react";
import "./App.css";
import { isEmbedded } from "./transport";
import { useConnectionState } from "./hooks/useConnectionState";
// DESKTOP-40-slice2: fallback de reportError vía tt() (lee idioma al momento del error).
import { tt } from "./i18n";
import { connectionPrefs } from "./store/connections";
// P3-2: theme singleton (painted pre-mount by main.tsx); the toggle cycles
// light → dark → system and the icon follows OS moves while in system mode.
import { appTheme, type ThemePreference } from "./lib/theme";
import WorkspaceShell from "./components/layout/WorkspaceShell";
import { TitleBar } from "./components/layout/TitleBar";
import { SplashScreen } from "./components/layout/SplashScreen";
import { UpdateBanner } from "./components/layout/UpdateBanner";
import { CrashNotice } from "./components/layout/CrashNotice";
import { StatusBar } from "./components/layout/StatusBar";

// App es un contenedor fino: estado del backend (useConnectionState), tema y
// notice/error. Toda la estructura de workspace (sidebar/topbar/superficies/
// inspector) vive en WorkspaceShell (VS-03). App.css se conserva: los paneles
// legacy reubicados como superficies dependen de .panel/.metrics-grid/.kpi-grid/
// .conn-list/.explorer-table, etc.
function App() {
  const [state, actions] = useConnectionState();
  const [notice, setNotice] = useState<string | null>(null);
  // P3-2: single theme controller (main.tsx already painted with it).
  // `dark` mirrors the EFFECTIVE theme for the toggle icon; the preference
  // itself (light/dark/system) lives in the controller.
  const theme = useMemo(() => appTheme(), []);
  const [dark, setDark] = useState(() => theme.effective === "dark");
  const [themePref, setThemePref] = useState<ThemePreference>(() => theme.pref);

  function toggleTheme() {
    theme.cycle();
    setDark(theme.effective === "dark");
    setThemePref(theme.pref);
  }

  // While the preference is `system`, OS moves must flip the toggle icon.
  // (The controller applies the class itself; this only re-renders us.)
  useEffect(() => {
    const media =
      typeof window !== "undefined" && typeof window.matchMedia === "function"
        ? window.matchMedia("(prefers-color-scheme: dark)")
        : null;
    const sync = () => setDark(theme.effective === "dark");
    media?.addEventListener("change", sync);
    return () => media?.removeEventListener("change", sync);
  }, [theme]);

  function reportError(msg: string) {
    actions.clearError();
    setNotice(msg ?? tt(connectionPrefs.get().lang ?? "es", "app.opFailed", "La operación falló."));
  }

  // FIND-23: cold-start splash, once per app session. Connection init runs in
  // parallel — the splash never blocks it.
  const [splash, setSplash] = useState(true);

  return (
    // FIND-19: custom window chrome only on the Tauri build; web builds keep
    // native browser chrome.
    <div className="flex h-screen flex-col overflow-hidden">
      {splash && <SplashScreen onDismiss={() => setSplash(false)} />}
      {!isEmbedded && <TitleBar />}
      <CrashNotice />
      <UpdateBanner />
      <WorkspaceShell
        // WEB-05: web build hides the Tauri-only connection selector; the
        // embedded HTTP connection is active by default (useConnectionState).
        embedded={isEmbedded}
        state={state}
        actions={actions}
        notice={notice}
        onNotice={setNotice}
        onDismissNotice={() => setNotice(null)}
        onError={reportError}
        dark={dark}
        onToggleTheme={toggleTheme}
        themePref={themePref}
      />
      {/* P3-5: the job home + connection identity — always visible. */}
      <StatusBar state={state} />
    </div>
  );
}

export default App;
