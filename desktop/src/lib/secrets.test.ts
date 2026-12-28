// Pure-helper tests for keychain token migration (no invoke calls).
import { describe, expect, it } from "vitest";
import { extractTokens, stripTokens, tokenAliasFor } from "./secrets";
import type { ConnectionsPrefs } from "../store/connections";

const PREFS: ConnectionsPrefs = {
  profiles: [
    { id: "a", name: "A", kind: "server", token: "tok-a" },
    { id: "b", name: "B", kind: "native", path: "x" },
    { id: "c", name: "C", kind: "server", url: "http://x", token: "tok-c" },
  ],
};

function clone(): ConnectionsPrefs {
  return JSON.parse(JSON.stringify(PREFS)) as ConnectionsPrefs;
}

describe("tokenAliasFor", () => {
  it("uses the conn-token:<profileId> scheme", () => {
    expect(tokenAliasFor("abc")).toBe("conn-token:abc");
  });
});

describe("extractTokens", () => {
  it("collects only profiles carrying a token", () => {
    expect(extractTokens(clone())).toEqual({ a: "tok-a", c: "tok-c" });
  });

  it("returns {} when no tokens exist", () => {
    expect(extractTokens({ profiles: [] })).toEqual({});
    expect(extractTokens({})).toEqual({});
  });
});

describe("stripTokens", () => {
  it("removes tokens and reports moved pairs with default aliases", () => {
    const { prefs, moved } = stripTokens(clone());
    expect(moved).toEqual([
      { alias: "conn-token:a", token: "tok-a" },
      { alias: "conn-token:c", token: "tok-c" },
    ]);
    expect(prefs.profiles?.map((p) => p.token)).toEqual([undefined, undefined, undefined]);
    // Non-token fields survive.
    expect(prefs.profiles?.[0]).toMatchObject({ id: "a", name: "A", kind: "server" });
    expect(prefs.profiles?.[1]).toMatchObject({ id: "b", path: "x" });
  });

  it("honours a custom alias function", () => {
    const { moved } = stripTokens(clone(), (id) => `custom/${id}`);
    expect(moved.map((m) => m.alias)).toEqual(["custom/a", "custom/c"]);
  });

  it("does not mutate the input", () => {
    const input = clone();
    stripTokens(input);
    expect(extractTokens(input)).toEqual({ a: "tok-a", c: "tok-c" });
  });

  it("round-trips: stripped prefs extract to nothing", () => {
    const { prefs } = stripTokens(clone());
    expect(extractTokens(prefs)).toEqual({});
  });
});
