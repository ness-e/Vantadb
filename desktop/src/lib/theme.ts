// Theme preference (P3-2): light · dark · system (default).
//
// Three states, not two. `system` follows the OS live for the whole session;
// `light`/`dark` are explicit manual choices. Stored under the same
// `vanta-theme` key the app has always used — a stored "light"/"dark" keeps
// working as a manual choice (daud01-temas.spec.ts sets it pre-mount), absent
// or "system" means follow the OS. Anything else (corrupt value) → system.
//
// The module owns ALL theme side effects (DOM class + storage + media
// subscription) so main.tsx stays a one-liner and components never touch
// `documentElement` directly. Pure preference logic (`resolveTheme`) is
// unit-tested; the DOM applier is thin.
export type ThemePreference = "light" | "dark" | "system";

export const THEME_STORAGE_KEY = "vanta-theme";

/** Read the stored preference. Corrupt/absent → "system". */
export function readPreference(storage: Pick<Storage, "getItem">): ThemePreference {
  try {
    const raw = storage.getItem(THEME_STORAGE_KEY);
    if (raw === "light" || raw === "dark" || raw === "system") return raw;
    return "system";
  } catch {
    return "system";
  }
}

/** Effective theme: manual choice wins, otherwise the OS preference. */
export function resolveTheme(pref: ThemePreference, osDark: boolean): "light" | "dark" {
  if (pref === "light") return "light";
  if (pref === "dark") return "dark";
  return osDark ? "dark" : "light";
}

/** Next preference in the toggle cycle light → dark → system → light. */
export function nextPreference(pref: ThemePreference): ThemePreference {
  if (pref === "light") return "dark";
  if (pref === "dark") return "system";
  return "light";
}

export interface ThemeController {
  /** Current stored preference. */
  pref: ThemePreference;
  /** Effective theme right now. */
  effective: "light" | "dark";
  /** Set a preference (persists + applies). */
  set: (pref: ThemePreference) => void;
  /** Advance the toggle cycle. */
  cycle: () => void;
  /** Unsubscribe the OS listener. */
  dispose: () => void;
  /** Re-read (OS change or external edit) and re-apply; returns effective. */
  refresh: () => "light" | "dark";
}

/**
 * Install theme handling on `root` (default: document.documentElement).
 * Applies the effective theme immediately and subscribes to OS changes while
 * the preference is `system`. `onChange` fires whenever the EFFECTIVE theme
 * changes (manual set/cycle, OS move, refresh) — the shell uses it to
 * re-render the toggle icon. Returns a controller; call `dispose` never
 * (app-lifetime singleton) except in tests.
 */
export function initTheme(
  storage: Pick<Storage, "getItem" | "setItem"> = localStorage,
  root: { classList: { toggle: (cls: string, force?: boolean) => void } } = document.documentElement,
  media: { matches: boolean; addEventListener: (t: string, f: (e: { matches: boolean }) => void) => void; removeEventListener: (t: string, f: (e: { matches: boolean }) => void) => void } | null = typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-color-scheme: dark)")
    : null,
  onChange?: (effective: "light" | "dark") => void,
): ThemeController {
  let pref = readPreference(storage);
  let current: "light" | "dark";

  const apply = (): "light" | "dark" => {
    const osDark = media?.matches ?? false;
    const next = resolveTheme(pref, osDark);
    root.classList.toggle("dark", next === "dark");
    if (next !== current) {
      current = next;
      onChange?.(next);
    }
    return next;
  };

  current = resolveTheme(pref, media?.matches ?? false);
  root.classList.toggle("dark", current === "dark");

  const onOsChange = () => {
    // Only `system` follows the OS; a manual choice never moves.
    if (pref === "system") apply();
  };
  media?.addEventListener("change", onOsChange);

  const persist = (next: ThemePreference) => {
    pref = next;
    try {
      storage.setItem(THEME_STORAGE_KEY, next);
    } catch {
      // Private mode / quota: session-only preference, app keeps working.
    }
  };

  return {
    get pref() {
      return pref;
    },
    get effective() {
      return current;
    },
    set(next: ThemePreference) {
      persist(next);
      apply();
    },
    cycle() {
      persist(nextPreference(pref));
      apply();
    },
    refresh() {
      pref = readPreference(storage);
      return apply();
    },
    dispose() {
      media?.removeEventListener("change", onOsChange);
    },
  };
}

/** App-lifetime singleton — main.tsx paints with it pre-mount, App.tsx
 * subscribes to it. Exactly one OS listener per session. */
let singleton: ThemeController | null = null;
export function appTheme(): ThemeController {
  if (!singleton) singleton = initTheme();
  return singleton;
}
