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
});
