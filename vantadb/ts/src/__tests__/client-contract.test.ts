import { afterAll, describe, expect, it } from "vitest";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { Client } from "../index.js";
import { DbError } from "../errors.js";

// JS-02 contract: the SAME user code must be correct on both backends. Each
// block below runs once per backend (ADR-0069).
const dir = mkdtempSync(join(tmpdir(), "vantadb-contract-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const backends = [
  ["wasm", { backend: "wasm" } as const],
  ["native", { backend: "native", path: join(dir, "native-db") } as const],
] as const;

describe.each(backends)("Client contract (%s backend)", (name, options) => {
  it("opens, reports its backend and round-trips a record", async () => {
    const db = await Client.open(options);
    try {
      expect(db.backend).toBe(name);
      const rec = await db.put({ namespace: "contract", key: "k", payload: "hello" });
      expect(rec.payload).toBe("hello");
      const got = await db.get({ namespace: "contract", key: "k" });
      expect(got?.payload).toBe("hello");
      const page = await db.list({ namespace: "contract" });
      expect(page.records.map((r) => r.key)).toContain("k");
      expect(await db.count({ namespace: "contract" })).toBe(1n);
      expect(await db.listNamespaces()).toContain("contract");
      const hits = await db.search({
        namespace: "contract",
        query_vector: [1, 0, 0],
        top_k: 3,
      });
      expect(Array.isArray(hits)).toBe(true);
      await db.delete({ namespace: "contract", key: "k" });
      expect(await db.get({ namespace: "contract", key: "k" })).toBeNull();
    } finally {
      await db.close();
    }
  });

  it("always rejects with DbError, never throws synchronously", async () => {
    const db = await Client.open(options);
    try {
      const call = db.get({ namespace: "", key: "k" });
      expect(call).toBeInstanceOf(Promise);
      await expect(call).rejects.toBeInstanceOf(DbError);
    } finally {
      await db.close();
    }
  });

  it("is idempotent on close", async () => {
    const db = await Client.open(options);
    await db.close();
    await db.close();
  });

  it("exercises the graph + explain + searchVector common surface", async () => {
    const db = await Client.open(options);
    try {
      await db.insertNode("1", "node one", [1, 0, 0]);
      await db.insertNode("2", "node two", [0, 1, 0]);
      await db.addEdge("1", "2", "links");
      const degrees = await db.graphDegree(["1", "2"]);
      expect(degrees.map((d) => d.id).sort()).toEqual(["1", "2"]);
      expect(await db.graphIsDag(["1", "2"])).toBe(true);

      const explanation = await db.explainSearch({
        namespace: "contract",
        query_vector: [1, 0, 0],
        top_k: 1,
        explain: true,
      });
      expect(explanation).toBeTypeOf("object");

      const hits = await db.searchVector({ vector: [1, 0, 0], topK: 2 });
      expect(hits.map((h) => h.node_id)).toContain("1");
      expect(typeof hits[0].distance).toBe("number");

      await db.removeEdge("1", "2", "links");
      await db.deleteNode("1");
      await db.deleteNode("2");
    } finally {
      await db.close();
    }
  });

  it("keeps system surface async and fail-closed where a backend lacks it", async () => {
    const db = await Client.open(options);
    try {
      const vacuum = db.vacuum();
      expect(vacuum).toBeInstanceOf(Promise);
      if (name === "wasm") {
        await expect(vacuum).rejects.toMatchObject({ code: "VANTADB_NOT_SUPPORTED" });
      } else {
        const report = await vacuum;
        expect(typeof report.scanned_nodes).toBe("number");
      }
      await expect(db.purgeExpired()).resolves.toBeTypeOf("bigint");
      await expect(db.compactWal()).resolves.toBeUndefined();
      await expect(db.flush()).resolves.toBeUndefined();
      // No embedding provider is compiled in either facade backend: both
      // reject (wasm NOT_SUPPORTED, native provider error), never fabricate.
      await expect(db.embedTexts(["hola"])).rejects.toBeInstanceOf(DbError);
    } finally {
      await db.close();
    }
  });
});

describe("Client backend selection", () => {
  it("auto picks the native backend in Node", async () => {
    const db = await Client.open();
    try {
      expect(db.backend).toBe("native");
    } finally {
      await db.close();
    }
  });

  it("rejects a path on the WASM backend with NOT_SUPPORTED", async () => {
    await expect(Client.open({ backend: "wasm", path: join(dir, "nope") })).rejects.toMatchObject({
      code: "VANTADB_NOT_SUPPORTED",
    });
  });

  it("keeps create() and connect() as working deprecated aliases", async () => {
    const wasmDb = Client.create();
    expect(wasmDb.backend).toBe("wasm");
    await wasmDb.close();
    const nativeDb = await Client.connect(":memory:");
    expect(nativeDb.backend).toBe("native");
    await nativeDb.close();
  });

  it("exposes only the active backend's escape hatch", async () => {
    const db = await Client.open({ backend: "wasm" });
    try {
      expect(db.wasm).toBeDefined();
      expect(() => db.native).toThrowError(DbError);
    } finally {
      await db.close();
    }
  });

  it("rejects wasm-only surface on the native backend", async () => {
    const db = await Client.open({ backend: "native", path: ":memory:" });
    try {
      await expect(db.operationalMetrics()).rejects.toMatchObject({
        code: "VANTADB_NOT_SUPPORTED",
      });
      await expect(db.parse("SELECT 1")).rejects.toMatchObject({
        code: "VANTADB_NOT_SUPPORTED",
      });
    } finally {
      await db.close();
    }
  });

  it("rejects native-only surface on the wasm backend", async () => {
    const db = await Client.open({ backend: "wasm" });
    try {
      await expect(db.memoryRecall({ user_text: "hola", session_key: "s" })).rejects.toMatchObject({
        code: "VANTADB_NOT_SUPPORTED",
      });
      await expect(db.reopen()).rejects.toMatchObject({ code: "VANTADB_NOT_SUPPORTED" });
    } finally {
      await db.close();
    }
  });
});
