/**
 * FIND-243: the direct `vantadb-wasm` surface (no `vantadb` wrapper in front)
 * must reject non-string arguments with a catchable `TypeError`.
 *
 * Before the fix, these parameters were `&str`, so the wasm-bindgen glue
 * decoded the argument in `passStringToWasm0` *before* any Rust code ran: a
 * number, an object or `undefined` was read as a pointer + a bogus length and
 * the module trapped with `RuntimeError: memory access out of bounds`
 * (reproduced 2026-12-05 on HEAD with `db.get("ns", 5)` against a fresh
 * `wasm-pack build --release`). A trap is not a type error: it cannot be
 * caught by type, it names no argument, and it leaves the caller with a
 * WebAssembly `RuntimeError` where a `TypeError` belongs.
 *
 * Contract: every string parameter of the record-addressing / read / graph
 * surface rejects non-strings with a `TypeError` naming the argument (a
 * best-effort API like `generate_snippet` returns "no result" instead). One
 * deliberate tightening: a boxed `String` (`new String("x")`), which the old
 * `&str` glue happened to marshal, is now rejected — it is an object, not a
 * `string`.
 */

import { describe, it, expect, beforeAll } from "vitest";
import { Client } from "vantadb-wasm";

const NON_STRINGS: Array<[string, unknown]> = [
  ["number", 5],
  ["undefined", undefined],
  ["null", null],
  ["object", {}],
  ["array", ["x"]],
  ["boolean", true],
  ["bigint", 10n],
  ["symbol", Symbol("s")],
];

describe("FIND-243: non-string arguments on the direct wasm surface", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
    db.put({ namespace: "find243", key: "k1", payload: "hello" });
  });

  it.each(NON_STRINGS)("get rejects a %s key with TypeError", (_label, bad) => {
    expect.hasAssertions();
    expect(() => db.get("find243", bad as string)).toThrow(TypeError);
    expect(() => db.get("find243", bad as string)).toThrow(/key must be a string/);
  });

  it.each(NON_STRINGS)("delete rejects a %s namespace with TypeError", (_label, bad) => {
    expect.hasAssertions();
    expect(() => db.delete(bad as string, "k1")).toThrow(/namespace must be a string/);
  });

  // One row per hardened method, asserting the ARGUMENT NAME in the message:
  // a swapped conversion (e.g. passing `reason` where `id` belongs) still
  // compiles — both are `String` — and only the message catches it.
  it.each([
    ["list", "namespace", () => (db.list as unknown as (ns: unknown) => unknown)(5)],
    ["count", "namespace", () => (db.count as unknown as (ns: unknown) => unknown)(5)],
    ["get_node", "id", () => (db.get_node as unknown as (id: unknown) => unknown)(5)],
    ["query", "query", () => (db.query as unknown as (q: unknown) => unknown)(5)],
    ["parse", "query", () => (db.parse as unknown as (q: unknown) => unknown)(5)],
    ["supersede", "namespace", () => (db.supersede as unknown as (ns: unknown) => unknown)(5)],
    ["forget", "namespace", () => (db.forget as unknown as (ns: unknown) => unknown)(5)],
    [
      "delete_by_filter",
      "namespace",
      () => (db.delete_by_filter as unknown as (ns: unknown) => unknown)(5),
    ],
    [
      "similar_to_key",
      "namespace",
      () =>
        (db.similar_to_key as unknown as (ns: unknown, k: unknown, topK: unknown) => unknown)(
          5,
          "k",
          10,
        ),
    ],
    ["delete_node", "id", () => (db.delete_node as unknown as (id: unknown) => unknown)(5)],
    [
      "recover_archived_nodes",
      "summary_id",
      () => (db.recover_archived_nodes as unknown as (id: unknown) => unknown)(5),
    ],
    [
      "graphrag_search",
      "namespace",
      () => (db.graphrag_search as unknown as (ns: unknown) => unknown)(5),
    ],
    [
      "reindex_hnsw_from_text",
      "namespace",
      () => (db.reindex_hnsw_from_text as unknown as (ns: unknown) => unknown)(5),
    ],
    ["insert_node", "id", () => (db.insert_node as unknown as (id: unknown) => unknown)(5)],
  ])("%s rejects a non-string argument with a TypeError naming it", (_m, argName, fn) => {
    expect.hasAssertions();
    expect(fn as () => unknown).toThrow(TypeError);
    expect(fn as () => unknown).toThrow(new RegExp(`${argName} must be a string`));
  });

  it("generate_snippet is best-effort: a non-string argument yields no snippet, not a throw", () => {
    expect.hasAssertions();
    const snippet = (
      db.generate_snippet as unknown as (a: unknown, b: unknown, c: unknown) => unknown
    )(5, "x", false);
    expect(snippet ?? null).toBeNull();
  });

  it("rejects a boxed String too (documented tightening vs the old glue)", () => {
    expect.hasAssertions();
    // `new String("x")` is an object, not a string. The old `&str` glue
    // happened to accept it; the guard does not (see js_string_arg).
    expect(() => db.get(new String("find243") as unknown as string, "k1")).toThrow(TypeError);
  });

  it("still round-trips string arguments (the module survives the rejected calls)", () => {
    expect.hasAssertions();
    const rec = db.get("find243", "k1");
    expect(rec?.payload).toBe("hello");
    expect(db.count("find243", [])).toBe(1n);
    expect(db.delete("find243", "k1")).toBe(true);
    expect(db.get("find243", "k1")).toBeNull();
  });
});
