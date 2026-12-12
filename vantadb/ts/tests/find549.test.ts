/**
 * FIND-549: the vector that `memory_record_to_js` emits is a **copy**, not a
 * zero-copy view over the wasm linear memory.
 *
 * The code is `Float32Array::new_with_length(...)` + `copy_from(&sanitized)`:
 * a fresh ArrayBuffer and one memcpy per record. The claim was wrong twice: the
 * comments described a zero-copy path, and `Float32Array::view` (the only real
 * view API) is `unsafe` and would dangle on the next `memory.grow`.
 *
 * This test pins the behaviour the corrected comments now describe, so a future
 * "real zero-copy" change has to update both the docs and this contract.
 * Behavioural check, not a performance claim: the pass/fail signal is the
 * backing buffer being exactly `length * 4` bytes (a view over wasm memory
 * would report the whole heap), not a timing number.
 */

import { describe, it, expect, beforeAll } from "vitest";
import { Client } from "vantadb-wasm";

describe("FIND-549: record vectors are ordinary Float32Array copies", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it("get returns a standalone Float32Array, not a view of the wasm heap", () => {
    expect.hasAssertions();
    db.put({
      namespace: "find549",
      key: "v1",
      payload: "p",
      vector: [0.5, 0.25, -0.75],
    });

    const vector = db.get("find549", "v1")?.vector;
    expect(vector).toBeInstanceOf(Float32Array);
    const arr = vector as Float32Array;
    expect(arr.length).toBe(3);
    // A copy owns an ArrayBuffer of exactly len*4 bytes; a view over the wasm
    // heap would expose the whole (multi-MB) memory as its buffer.
    expect(arr.buffer.byteLength).toBe(arr.length * 4);
    expect(Array.from(arr)).toEqual([0.5, 0.25, -0.75]);
  });
});
