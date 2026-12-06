/**
 * FIND-326 / FIND-310: TS SDK surfaces that depend on a native primitive.
 *
 * `Client` wraps the **WASM** binding, which ships no embedding provider
 * (FIND-255) and never writes an export sidecar — so its `embedTexts` /
 * `embeddingHealth` / `verifyExportIntegrity` fail closed with
 * `VANTADB_NOT_SUPPORTED` and point at `vantadb/native`.
 *
 * `NativeVantaDB` (the `vantadb-node` adapter, in-zone `native.ts`) is where
 * the primitives actually land; it also fails closed with the exact missing
 * symbol until the addon forwards it.
 */
import { describe, expect, it } from "vitest";

import { Client } from "../vantadb.js";
import { DbError, ERROR_CODES } from "../errors.js";

function client(): Client {
  return Client.create({ storagePath: ":memory:", backend: "memory" });
}

function expectDbError(fn: () => unknown, code: string, fragment: string): void {
  let error: unknown;
  try {
    fn();
  } catch (e) {
    error = e;
  }
  expect(error).toBeInstanceOf(DbError);
  expect((error as DbError).code).toBe(code);
  expect((error as DbError).message).toContain(fragment);
}

describe("Client.embedTexts (FIND-326, WASM-backed)", () => {
  it("rejects an empty batch", () => {
    const db = client();
    try {
      expectDbError(() => db.embedTexts([]), ERROR_CODES.VALIDATION_ERROR, "non-empty array");
    } finally {
      db.close();
    }
  });

  it("rejects more than 128 texts", () => {
    const db = client();
    try {
      expectDbError(
        () => db.embedTexts(Array.from({ length: 129 }, () => "x")),
        ERROR_CODES.VALIDATION_ERROR,
        "128",
      );
    } finally {
      db.close();
    }
  });

  it("rejects an empty item", () => {
    const db = client();
    try {
      expectDbError(() => db.embedTexts(["hola", "  "]), ERROR_CODES.VALIDATION_ERROR, "texts[1]");
    } finally {
      db.close();
    }
  });

  it("fails closed and points at the native binding", () => {
    const db = client();
    try {
      expectDbError(() => db.embedTexts(["hola"]), ERROR_CODES.NOT_SUPPORTED, "vantadb/native");
    } finally {
      db.close();
    }
  });

  it("throws on a closed client before validating", () => {
    const db = client();
    db.close();
    expect(() => db.embedTexts(["hola"])).toThrowError(/closed/);
  });
});

describe("Client.embeddingHealth / verifyExportIntegrity (fail-closed)", () => {
  it("embeddingHealth points at the native binding", () => {
    const db = client();
    try {
      expectDbError(() => db.embeddingHealth(), ERROR_CODES.NOT_SUPPORTED, "vantadb/native");
    } finally {
      db.close();
    }
  });

  it("verifyExportIntegrity points at the native binding", () => {
    const db = client();
    try {
      expectDbError(
        () => db.verifyExportIntegrity("./missing.jsonl"),
        ERROR_CODES.NOT_SUPPORTED,
        "vantadb/native",
      );
    } finally {
      db.close();
    }
  });

  it("exposes the three methods on the system sub-client", () => {
    const db = client();
    try {
      expect(typeof db.system.verifyExportIntegrity).toBe("function");
      expect(typeof db.system.embedTexts).toBe("function");
      expect(typeof db.system.embeddingHealth).toBe("function");
    } finally {
      db.close();
    }
  });
});
