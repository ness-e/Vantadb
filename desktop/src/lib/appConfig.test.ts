// appConfig: snapshot strips tokens, apply round-trips, reset clears,
// version gate refuses the future. Real localStorage with per-test keys
// scrubbed before/after (same isolation pattern as persisted-stores.test).
import { beforeEach, describe, expect, it } from "vitest";
import {
  applyConfigSnapshot,
  parseConfigFile,
  resetAllSettings,
  serializeConfig,
  snapshotConfig,
} from "./appConfig";

// appConfig: snapshot strips tokens, apply round-trips, reset clears,
// version gate refuses the future.
//
// FIND-63: stub localStorage en memoria POR ARCHIVO (Node ≥26 sin
// --localstorage-file → undefined; no config global, no toca worker node).
if (typeof (globalThis as { localStorage?: unknown }).localStorage === "undefined") {
  const __appconfigMap = new Map<string, string>();
  (globalThis as Record<string, unknown>).localStorage = {
    getItem: (k: string) => __appconfigMap.get(String(k)) ?? null,
    setItem: (k: string, v: string) => void __appconfigMap.set(String(k), String(v)),
    removeItem: (k: string) => void __appconfigMap.delete(String(k)),
    clear: () => __appconfigMap.clear(),
    key: () => null,
    length: 0,
  } satisfies Storage;
}

const KEYS = ["vanta-theme", "vanta.workspace.v1", "vanta.connections.v1", "vanta.embed.v1"];

beforeEach(() => {
  for (const k of KEYS) localStorage.removeItem(k);
});

describe("snapshotConfig", () => {
  it("strips Bearer tokens and reads the four stores", () => {
    localStorage.setItem("vanta-theme", "dark");
    localStorage.setItem(
      "vanta.connections.v1",
      JSON.stringify({ profiles: [{ id: "p1", token: "s3cr3t", name: "x" }], topK: 8 }),
    );
    const snap = snapshotConfig();
    expect(snap.version).toBe(1);
    expect(snap.theme).toBe("dark");
    const conns = snap.connections as { profiles: Record<string, unknown>[] };
    expect(conns.profiles[0]).not.toHaveProperty("token");
    expect(conns.profiles[0]).toMatchObject({ id: "p1", name: "x" });
    expect(conns.topK).toBe(8);
    // Absent stores read as null, never throw.
    expect(snap.workspace).toBeNull();
    expect(snap.embed).toBeNull();
  });
});

describe("applyConfigSnapshot", () => {
  it("round-trips a snapshot and refuses unknown versions", () => {
    const snap = snapshotConfig();
    (snap as { workspace: unknown }).workspace = { surface: "memorias" };
    const report = applyConfigSnapshot(JSON.parse(serializeConfig(snap)));
    expect(report.applied).toEqual(expect.arrayContaining(["theme", "workspace", "connections", "embed"]));
    expect(JSON.parse(localStorage.getItem("vanta.workspace.v1") ?? "{}")).toEqual({
      surface: "memorias",
    });
    expect(applyConfigSnapshot({ version: 999 }).skipped).toContain("version");
    expect(applyConfigSnapshot(null).skipped).toContain("invalid");
  });
});

describe("resetAllSettings", () => {
  it("clears the four keys and nothing else", () => {
    localStorage.setItem("vanta-theme", "dark");
    localStorage.setItem("other", "keep");
    resetAllSettings();
    for (const k of KEYS) expect(localStorage.getItem(k)).toBeNull();
    expect(localStorage.getItem("other")).toBe("keep");
    localStorage.removeItem("other");
  });
});

describe("parseConfigFile", () => {
  it("accepts JSON, rejects garbage with a code", () => {
    expect(parseConfigFile('{"version":1}')).toEqual({ ok: true, snapshot: { version: 1 } });
    const bad = parseConfigFile("not json{{{");
    expect(bad.ok).toBe(false);
  });
});
