import { describe, it, expect } from "vitest";
import { VantaDb } from "../index.js";

// EGO-13: the napi half of typed vectors. A `Float32Array` crosses the
// boundary as a borrowed f32 slice + one bulk copy; a plain `number[]` keeps
// the per-element serde path.
// Both must produce byte-identical results — the typed path is an encoding, not
// a different semantics.

const NS = "ego13";
const VEC = [0.1, 0.2, 0.3, 0.4];

function approx(a: number[], b: number[]) {
  expect(a.length).toBe(b.length);
  for (let i = 0; i < a.length; i++) expect(a[i]).toBeCloseTo(b[i], 6);
}

describe("vantadb-node typed vectors (EGO-13)", () => {
  it("put accepts a Float32Array and stores the same vector as number[]", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      const plain = await db.put({ namespace: NS, key: "plain", payload: "one", vector: VEC });
      const typed = await db.put(
        { namespace: NS, key: "typed", payload: "two" },
        new Float32Array(VEC),
      );

      expect(typed.vector).toBeDefined();
      approx(typed.vector, plain.vector);
    } finally {
      await db.close();
    }
  });

  it("the typed array wins over record.vector when both are given", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      const rec = await db.put(
        { namespace: NS, key: "both", payload: "x", vector: [9, 9, 9, 9] },
        new Float32Array(VEC),
      );
      approx(rec.vector, VEC);
    } finally {
      await db.close();
    }
  });

  it("putBatch takes one Float32Array per record", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      const recs = await db.putBatch(
        [
          { namespace: NS, key: "b1", payload: "first" },
          { namespace: NS, key: "b2", payload: "second" },
        ],
        [new Float32Array(VEC), new Float32Array([0.5, 0.6, 0.7, 0.8])],
      );
      approx(recs[0].vector, VEC);
      approx(recs[1].vector, [0.5, 0.6, 0.7, 0.8]);
    } finally {
      await db.close();
    }
  });

  it("putBatch rejects a vectors array of the wrong length", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      await expect(
        db.putBatch(
          [{ namespace: NS, key: "solo", payload: "only one" }],
          [new Float32Array(VEC), new Float32Array(VEC)],
        ),
      ).rejects.toThrow(/one Float32Array per record/);
    } finally {
      await db.close();
    }
  });

  it("search accepts a Float32Array query_vector and ranks identically", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      await db.put({ namespace: NS, key: "near", payload: "near", vector: VEC });
      await db.put({
        namespace: NS,
        key: "far",
        payload: "far",
        vector: [5, 5, 5, 5],
      });

      const plain = await db.search({ namespace: NS, query_vector: VEC, top_k: 2 }, undefined);
      const typed = await db.search(
        { namespace: NS, query_vector: [0, 0, 0, 0], top_k: 2 },
        undefined,
        new Float32Array(VEC),
      );

      expect(typed.map((h) => h.record.key)).toEqual(plain.map((h) => h.record.key));
      expect(typed[0].record.key).toBe("near");
      for (let i = 0; i < plain.length; i++) {
        expect(typed[i].score).toBeCloseTo(plain[i].score, 6);
      }
    } finally {
      await db.close();
    }
  });

  it("graphragSearch accepts query_vector as a Float32Array", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      const a = await db.put({ namespace: NS, key: "g1", payload: "graph node", vector: VEC });
      const b = await db.put({
        namespace: NS,
        key: "g2",
        payload: "graph neighbour",
        vector: [0.2, 0.3, 0.4, 0.5],
      });
      await db.addEdge(String(a.node_id), String(b.node_id), "uses", undefined, undefined);

      const plain = await db.graphragSearch(NS, "graph", VEC, undefined);
      const typed = await db.graphragSearch(NS, "graph", new Float32Array(VEC), undefined);

      expect(typed.nodes.length).toBe(plain.nodes.length);
      expect(typed.stats.seeds_found).toBe(plain.stats.seeds_found);
    } finally {
      await db.close();
    }
  });

  it("a non-finite Float32Array element is rejected", async () => {
    const db = await VantaDb.connect(":memory:");
    try {
      await expect(
        db.put({ namespace: NS, key: "nan", payload: "bad" }, new Float32Array([0.1, NaN, 0.3])),
      ).rejects.toThrow(/finite/);
    } finally {
      await db.close();
    }
  });
});
