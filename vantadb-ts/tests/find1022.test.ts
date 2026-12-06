/**
 * FIND-1022: the `Null` metadata variant is a **unit variant**, so
 * `serde_wasm_bindgen` serializes it wrapper-less — as the bare string
 * `"Null"`, never `{ Null: null }`.
 *
 * Measured against `vantadb-wasm/pkg` (2026-12-06): `put({metadata:{a:null}})`
 * then `get()` yields `metadata.a === "Null"`; a filter with
 * `{Null: null}` matches it too, i.e. the *input* side is tolerant while the
 * *output* side is the bare string. `vantadb-ts/src/types.ts` used to declare
 * `{ Null: null }` as the read shape (a lie: nobody narrowing on it would ever
 * match), and that mismatch made `npx tsc --noEmit` red on four call sites
 * since `c129fa47d` (FIND-945). The napi path already spoke `"Null"`
 * (`src/native.ts` → `normalizeMetadataForNative`).
 *
 * Contract: one shape end to end — `normalizeValue(null)` returns `"Null"`,
 * the legacy tagged `{ Null: null }` input is canonicalized to `"Null"`, the
 * `Value` guard accepts `"Null"`, and a real round-trip through the wasm
 * engine returns `"Null"`.
 */

import { describe, it, expect } from "vitest";
import { Client } from "../src/vantadb.js";
import { Client as WasmClient } from "vantadb-wasm";
import { normalizeValue } from "../src/metadata.js";
import { isValidValue, isMetadata } from "../src/guards.js";
import type { Value } from "../src/types.js";

describe("FIND-1022: the Null variant is the bare string", () => {
  it('normalizeValue maps null and the legacy tagged form to "Null"', () => {
    expect.hasAssertions();
    expect(normalizeValue(null)).toBe("Null");
    expect(normalizeValue({ Null: null })).toBe("Null");
    // Plain strings stay Strings — the tag is the way to ask for the variant.
    expect(normalizeValue("Null")).toEqual({ String: "Null" });
  });

  it("the Value / Metadata guards accept the engine's read shape", () => {
    expect.hasAssertions();
    const v: Value = "Null";
    expect(isValidValue(v)).toBe(true);
    expect(isMetadata({ a: "Null" })).toBe(true);
    expect(isMetadata({ a: { Null: null } })).toBe(true); // legacy input
    expect(isValidValue({ Null: 1 })).toBe(false);
    expect(isValidValue("Nope")).toBe(false);
  });

  it("a real round-trip returns the bare string, not the tagged object", () => {
    expect.hasAssertions();
    const db = Client.create();
    // Two of the three accepted input spellings; both are canonicalized by the
    // SDK before the wasm call, and the engine answers with one shape.
    db.put({ namespace: "f1022", key: "plain", payload: "p", metadata: { n: null } });
    db.put({ namespace: "f1022", key: "tagged", payload: "p", metadata: { n: { Null: null } } });
    // Read back: the engine normalizes every form to one shape.
    const plain = db.get({ namespace: "f1022", key: "plain" });
    const tagged = db.get({ namespace: "f1022", key: "tagged" });
    expect(plain?.metadata?.n).toBe("Null");
    expect(tagged?.metadata?.n).toBe("Null");
    // …and a Null filter still matches both records (Null is `null` on input).
    expect(db.count({ namespace: "f1022", filters: [{ field: "n", op: "Eq", value: null }] })).toBe(
      2n,
    );
  });

  it("graph node fields are a JS Map and a Null field is the bare string", () => {
    // FIND-1024: the published type says `Record<...>` for `NodeRecord.fields`
    // while the wasm boundary emits an ES `Map` (that is why `JSON.stringify`
    // shows `{}`); the *value* shape is the one this task fixes.
    expect.hasAssertions();
    const wasm = new WasmClient(null);
    wasm.insert_node("31", null, null, { n: { Null: null }, s: "x" });
    const node = wasm.get_node("31");
    const fields = node?.fields as unknown as Map<string, unknown>;
    expect(fields).toBeInstanceOf(Map);
    expect(fields.get("n")).toBe("Null");
    expect(fields.get("s")).toEqual({ String: "x" });
  });
});
