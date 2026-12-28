// Matrix pinning: every row must match the mapping tables
// (vanta-http-map.ts, vanta-wasm-map.ts) and their coverage tests. If a
// transport gains a command, the matrix AND the test change together.
import { describe, expect, it } from "vitest";
import { capabilitiesFor } from "./capabilities";

describe("capabilitiesFor", () => {
  it("tauri exposes everything", () => {
    const c = capabilitiesFor("tauri");
    expect(Object.values(c).every(Boolean)).toBe(true);
  });

  it("http loses multi-connection, keychain, native pickers and audit log", () => {
    expect(capabilitiesFor("http")).toEqual({
      iql: true,
      graphTraversal: true,
      namespaceStats: true,
      auditLog: false,
      versionHistory: true,
      multiConnection: false,
      serverExport: true,
      keychain: false,
      nativePickers: false,
    });
  });

  it("wasm keeps only the record store + search + metrics surface", () => {
    expect(capabilitiesFor("wasm")).toEqual({
      iql: false,
      graphTraversal: false,
      namespaceStats: false,
      auditLog: false,
      versionHistory: false,
      multiConnection: false,
      serverExport: false,
      keychain: false,
      nativePickers: false,
    });
  });
});
