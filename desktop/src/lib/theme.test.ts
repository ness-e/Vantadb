// theme.ts: preference logic is pure; the controller is tested with fake
// storage, a fake root classList and a fake media query — no DOM needed.
import { describe, expect, it, vi } from "vitest";
import {
  initTheme,
  nextPreference,
  readPreference,
  resolveTheme,
  type ThemePreference,
} from "./theme";

function fakeStorage(initial?: Record<string, string>) {
  const data = new Map<string, string>(Object.entries(initial ?? {}));
  return {
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => void data.set(k, v),
  };
}

function fakeRoot() {
  const classes = new Set<string>();
  return {
    classes,
    classList: { toggle: (cls: string, force?: boolean) => void (force ? classes.add(cls) : classes.delete(cls)) },
  };
}

function fakeMedia(matches: boolean) {
  const listeners = new Set<(e: { matches: boolean }) => void>();
  const media = {
    matches,
    listeners,
    addEventListener: (_t: string, f: (e: { matches: boolean }) => void) => void listeners.add(f),
    removeEventListener: (_t: string, f: (e: { matches: boolean }) => void) =>
      void listeners.delete(f),
    fire(next: boolean) {
      // Like the real MediaQueryList: .matches updates before listeners run.
      media.matches = next;
      for (const f of listeners) f({ matches: next });
    },
  };
  return media;
}

describe("readPreference", () => {
  it("accepts the three values, defaults corrupt/absent to system", () => {
    expect(readPreference(fakeStorage({ "vanta-theme": "dark" }))).toBe("dark");
    expect(readPreference(fakeStorage({ "vanta-theme": "light" }))).toBe("light");
    expect(readPreference(fakeStorage({ "vanta-theme": "system" }))).toBe("system");
    expect(readPreference(fakeStorage({ "vanta-theme": "neon" }))).toBe("system");
    expect(readPreference(fakeStorage())).toBe("system");
  });
});

describe("resolveTheme", () => {
  it("manual wins; system follows the OS flag", () => {
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });
});

describe("nextPreference", () => {
  it("cycles light → dark → system → light", () => {
    const order: ThemePreference[] = ["light", "dark", "system"];
    let p: ThemePreference = "light";
    const seen = [p];
    for (let i = 0; i < 3; i++) {
      p = nextPreference(p);
      seen.push(p);
    }
    expect(seen).toEqual(["light", "dark", "system", "light"]);
    expect(order).toContain(p);
  });
});

describe("initTheme", () => {
  it("applies stored manual choice and ignores OS changes", () => {
    const storage = fakeStorage({ "vanta-theme": "light" });
    const root = fakeRoot();
    const media = fakeMedia(true); // OS dark, manual light wins
    const ctl = initTheme(storage, root, media);
    expect(ctl.effective).toBe("light");
    expect(root.classes.has("dark")).toBe(false);
    media.fire(false);
    expect(ctl.effective).toBe("light");
    ctl.dispose();
  });

  it("system follows the OS live until a manual choice lands", () => {
    const storage = fakeStorage();
    const root = fakeRoot();
    const media = fakeMedia(false);
    const ctl = initTheme(storage, root, media);
    expect(ctl.pref).toBe("system");
    expect(ctl.effective).toBe("light");
    media.fire(true);
    expect(ctl.effective).toBe("dark");
    expect(root.classes.has("dark")).toBe(true);
    ctl.set("light"); // manual choice stops OS-following
    media.fire(false);
    media.fire(true);
    expect(ctl.effective).toBe("light");
    ctl.dispose();
  });

  it("cycle persists and refresh re-reads external edits", () => {
    const storage = fakeStorage({ "vanta-theme": "light" });
    const root = fakeRoot();
    const media = fakeMedia(false);
    const ctl = initTheme(storage, root, media);
    expect(ctl.pref).toBe("light");
    ctl.cycle(); // light → dark
    expect(ctl.pref).toBe("dark");
    expect(storage.getItem("vanta-theme")).toBe("dark");
    expect(ctl.effective).toBe("dark");
    expect(root.classes.has("dark")).toBe(true);
    ctl.cycle(); // dark → system (follows OS = light here)
    expect(ctl.pref).toBe("system");
    expect(ctl.effective).toBe("light");
    // External edit (another tab) is picked up by refresh.
    storage.setItem("vanta-theme", "dark");
    expect(ctl.refresh()).toBe("dark");
    ctl.dispose();
  });

  it("storage failure degrades to session-only without throwing", () => {
    const storage = {
      getItem: (_k: string) => null,
      setItem: (_k: string, _v: string) => {
        throw new Error("denied");
      },
    };
    const ctl = initTheme(storage, fakeRoot(), fakeMedia(false));
    expect(() => ctl.set("dark")).not.toThrow();
    expect(ctl.effective).toBe("dark");
    ctl.dispose();
  });

  it("dispose unsubscribes the OS listener", () => {
    const media = fakeMedia(false);
    const on = vi.spyOn(media, "removeEventListener");
    const ctl = initTheme(fakeStorage(), fakeRoot(), media);
    ctl.dispose();
    expect(on).toHaveBeenCalledTimes(1);
  });

  it("onChange fires only when the effective theme changes", () => {
    const seen: Array<"light" | "dark"> = [];
    const media = fakeMedia(false);
    const ctl = initTheme(fakeStorage(), fakeRoot(), media, (e) => seen.push(e));
    expect(seen).toEqual([]); // initial apply does not notify
    media.fire(true); // system follows → dark
    expect(seen).toEqual(["dark"]);
    media.fire(false); // → light
    expect(seen).toEqual(["dark", "light"]);
    ctl.set("light"); // same effective → no notify
    expect(seen).toEqual(["dark", "light"]);
    ctl.set("dark"); // manual change → notify
    expect(seen).toEqual(["dark", "light", "dark"]);
    media.fire(false); // manual choice ignores the OS
    expect(seen).toEqual(["dark", "light", "dark"]);
    ctl.dispose();
  });
});
