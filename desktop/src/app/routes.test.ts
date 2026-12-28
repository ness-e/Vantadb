// routes.ts: pure mapping/codec tests (no router instance needed).
import { describe, expect, it } from "vitest";
import {
  cleanSearch,
  deepLinkToRoute,
  formatInspect,
  isSurface,
  parseInspect,
} from "./routes";

describe("isSurface", () => {
  it("accepts the 12 shell surfaces, rejects anything else", () => {
    expect(isSurface("memorias")).toBe(true);
    expect(isSurface("iql")).toBe(true);
    expect(isSurface("overview")).toBe(false);
    expect(isSurface("")).toBe(false);
    expect(isSurface(undefined)).toBe(false);
    expect(isSurface(null)).toBe(false);
  });
});

describe("cleanSearch", () => {
  it("keeps known keys, drops mistyped surfaces and unknown keys", () => {
    expect(
      cleanSearch({ s: "memorias", ns: "docs", inspect: "docs/k", q: "x", evil: 1 }),
    ).toEqual({ s: "memorias", ns: "docs", inspect: "docs/k", q: "x" });
    expect(cleanSearch({ s: "overview" })).toEqual({});
    expect(cleanSearch({ s: 42, ns: "" })).toEqual({});
    expect(cleanSearch({})).toEqual({});
  });

  it("decodes router-serialized values (%2F stays encoded on read)", () => {
    // The router writes `ns/key` as `ns%2Fkey` but does not decode on read —
    // without this, ?inspect= never splits (verified e2e 2026-10-30).
    expect(cleanSearch({ inspect: "docs%2Fa%2Fb" })).toEqual({ inspect: "docs/a/b" });
    expect(cleanSearch({ q: "hola%20mundo" })).toEqual({ q: "hola mundo" });
    expect(cleanSearch({ inspect: "docs%" })).toEqual({});
  });
});

describe("inspect codec", () => {
  it("round-trips ns/key and tolerates slashes inside keys", () => {
    expect(parseInspect("docs/k")).toEqual({ namespace: "docs", key: "k" });
    expect(parseInspect("docs/a/b")).toEqual({ namespace: "docs", key: "a/b" });
    expect(formatInspect("docs", "a/b")).toBe("docs/a/b");
  });

  it("rejects empty/malformed values", () => {
    expect(parseInspect(undefined)).toBeNull();
    expect(parseInspect("")).toBeNull();
    expect(parseInspect("noslash")).toBeNull();
    expect(parseInspect("/key")).toBeNull();
    expect(parseInspect("ns/")).toBeNull();
  });
});

describe("deepLinkToRoute", () => {
  it("ns/key → memorias with scope + inspect", () => {
    expect(deepLinkToRoute({ namespace: "docs", key: "k1", query: null })).toEqual({
      surface: "memorias",
      search: { ns: "docs", inspect: "docs/k1" },
    });
  });

  it("query → retrieval with q", () => {
    expect(deepLinkToRoute({ namespace: null, key: null, query: "hello" })).toEqual({
      surface: "retrieval",
      search: { q: "hello" },
    });
  });

  it("bare namespace → memorias with scope", () => {
    expect(deepLinkToRoute({ namespace: "docs", key: null, query: null })).toEqual({
      surface: "memorias",
      search: { ns: "docs" },
    });
  });
});
