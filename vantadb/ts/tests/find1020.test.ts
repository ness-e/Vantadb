/**
 * FIND-1020: the second half of the FIND-243 sweep — the *opening*, *connection*,
 * *worker*, *export/import* and *edge* routes of the direct `vantadb-wasm`
 * surface.
 *
 * FIND-243 hardened the record-addressing / IQL / graph-node parameters to
 * `JsValue` + `js_string_arg`. These 14 functions (`open`, `connect_*`,
 * `worker_*`, `export_*`, `import_file`, `bulk_import`, `add_edge`,
 * `remove_edge`) kept `&str`, so the wasm-bindgen glue decoded the argument in
 * `passStringToWasm0` *before* any Rust code ran: a number, an object or
 * `undefined` was read as a pointer + a bogus length and the module trapped
 * with `RuntimeError: memory access out of bounds`.
 *
 * Contract: a non-string argument on any of these routes is a catchable
 * `TypeError` naming the argument — never a trap. The published `.d.ts` is
 * unchanged (`string`); only the ABI moved.
 *
 * The four `worker_*` methods are compiled only with the `opfs` feature
 * (`wasm-pack build --features opfs`); when absent the worker cases are
 * skipped explicitly instead of silently passing.
 */

import { describe, it, expect, beforeAll } from "vitest";
import { Client } from "vantadb-wasm";

/** Values a real caller can produce that are not a `string`. */
const NON_STRINGS: Array<[string, unknown]> = [
  ["number", 5],
  ["undefined", undefined],
  ["null", null],
  ["object", {}],
  ["boolean", true],
];

/** Assert a `TypeError` that names `arg` — not a WebAssembly trap. */
function expectArgTypeError(fn: () => unknown, arg: string): void {
  expect.hasAssertions();
  // Call once: a route that mutated state before throwing must not run twice.
  let caught: unknown;
  try {
    fn();
  } catch (e) {
    caught = e;
  }
  expect(caught).toBeInstanceOf(TypeError);
  expect(caught).toHaveProperty(
    "message",
    expect.stringMatching(new RegExp(`${arg} must be a string`)),
  );
}

/** Whether this build compiled the `opfs` feature in. */
const hasWorker =
  typeof (Client as unknown as { connect_worker?: unknown }).connect_worker === "function";

type AnyFn = (...args: unknown[]) => unknown;

describe("FIND-1020: non-string arguments on the opening routes", () => {
  it.each(NON_STRINGS)("open rejects a %s path with TypeError", (_label, bad) => {
    expectArgTypeError(() => (Client.open as unknown as AnyFn)(bad), "path");
  });
});

describe("FIND-1020: non-string arguments on the connection routes", () => {
  it.each(NON_STRINGS)("connect_persistent rejects a %s path with TypeError", async (_l, bad) => {
    expect.hasAssertions();
    await expect(
      (Client.connect_persistent as unknown as AnyFn)(bad) as Promise<unknown>,
    ).rejects.toThrow(TypeError);
    await expect(
      (Client.connect_persistent as unknown as AnyFn)(bad) as Promise<unknown>,
    ).rejects.toThrow(/path must be a string/);
  });

  it.each(NON_STRINGS)("connect_idb rejects a %s path with TypeError", async (_l, bad) => {
    expect.hasAssertions();
    await expect((Client.connect_idb as unknown as AnyFn)(bad) as Promise<unknown>).rejects.toThrow(
      TypeError,
    );
    await expect((Client.connect_idb as unknown as AnyFn)(bad) as Promise<unknown>).rejects.toThrow(
      /path must be a string/,
    );
  });
});

describe("FIND-1020: non-string arguments on the worker routes (opfs build only)", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it.skipIf(!hasWorker)("connect_worker rejects a non-string path with TypeError", async () => {
    expect.hasAssertions();
    await expect(
      (Client as unknown as { connect_worker: AnyFn }).connect_worker(5),
    ).rejects.toThrow(/path must be a string/);
  });

  it.skipIf(!hasWorker)("worker_read/write/delete reject a non-string path with TypeError", () => {
    // `inner.x(5)` keeps `this = inner` (a member call); detaching the method
    // would throw `Cannot read properties of undefined` instead.
    const inner = db as unknown as Record<string, AnyFn>;
    expectArgTypeError(() => inner.worker_read!(5), "path");
    expectArgTypeError(() => inner.worker_write!(5, new Uint8Array()), "path");
    expectArgTypeError(() => inner.worker_delete!(5), "path");
  });
});

describe("FIND-1020: non-string arguments on the export routes", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it.each(NON_STRINGS)("export_namespace rejects a %s path with TypeError", (_l, bad) => {
    expectArgTypeError(() => (db.export_namespace as unknown as AnyFn)(bad, "ns"), "path");
  });

  it("export_namespace rejects a non-string namespace with TypeError", () => {
    expectArgTypeError(() => (db.export_namespace as unknown as AnyFn)("p", 5), "namespace");
  });

  it("export_namespace_filtered rejects a non-string path and namespace", () => {
    const fn = (...a: unknown[]) => (db.export_namespace_filtered as unknown as AnyFn)(...a);
    expectArgTypeError(() => fn(5, "ns", []), "path");
    expectArgTypeError(() => fn("p", 5, []), "namespace");
  });

  it.each(NON_STRINGS)("export_all rejects a %s path with TypeError", (_l, bad) => {
    expectArgTypeError(() => (db.export_all as unknown as AnyFn)(bad), "path");
  });
});

describe("FIND-1020: non-string arguments on the import routes", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it.each(NON_STRINGS)("import_file rejects a %s path with TypeError", (_l, bad) => {
    expectArgTypeError(() => (db.import_file as unknown as AnyFn)(bad), "path");
  });

  it.each(NON_STRINGS)("bulk_import rejects a %s path with TypeError", (_l, bad) => {
    expectArgTypeError(() => (db.bulk_import as unknown as AnyFn)(bad), "path");
  });
});

describe("FIND-1020: non-string arguments on the graph-edge routes", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it("add_edge rejects non-string source_id/target_id/label", () => {
    const fn = (...a: unknown[]) => (db.add_edge as unknown as AnyFn)(...a);
    expectArgTypeError(() => fn(5, "2", "uses"), "source_id");
    expectArgTypeError(() => fn("1", 5, "uses"), "target_id");
    expectArgTypeError(() => fn("1", "2", 5), "label");
  });

  it("remove_edge rejects non-string source_id/target_id/label", () => {
    const fn = (...a: unknown[]) => (db.remove_edge as unknown as AnyFn)(...a);
    expectArgTypeError(() => fn(5, "2", "uses"), "source_id");
    expectArgTypeError(() => fn("1", 5, "uses"), "target_id");
    expectArgTypeError(() => fn("1", "2", 5), "label");
  });

  it("a valid edge still round-trips (the module survives the rejected calls)", () => {
    expect.hasAssertions();
    db.insert_node("1", "a", null, null);
    db.insert_node("2", "b", null, null);
    expect(db.add_edge("1", "2", "uses", 1.0, null)).toBeUndefined();
    expect(db.remove_edge("1", "2", "uses")).toBeUndefined();
  });
});

/**
 * The same contract for the three parameter shapes that are *not* `&str` but
 * shared its failure modes (measured 2026-12-06, wasm-bindgen 0.2.126):
 * `Option<String>` → trap; `String` → trap; `Vec<String>` → **silently empty**
 * (`graph_degree(5)` answered over the whole graph instead of failing).
 */
describe("FIND-1020: non-string arguments behind String / Vec<String> / Option<String>", () => {
  let db: Client;

  beforeAll(() => {
    db = new Client(null);
  });

  it("audit_text_index rejects a non-string namespace and accepts null/undefined", () => {
    // `.bind(db)` keeps the receiver: a detached method throws
    // "Cannot read properties of undefined" before reaching any validation.
    const fn = (db.audit_text_index as unknown as AnyFn).bind(db);
    const deep = (db.audit_text_index_deep as unknown as AnyFn).bind(db);
    expectArgTypeError(() => fn(5), "namespace");
    expectArgTypeError(() => deep(5), "namespace");
    expect(() => fn(null)).not.toThrow();
    expect(() => fn(undefined)).not.toThrow();
  });

  it("the other Option<String> params reject a non-string with the argument name", () => {
    // `Option<String>` traps exactly like `&str` (measured with 0.2.126).
    expectArgTypeError(() => (db.forget as unknown as AnyFn)("ns", "k", 5), "mode");
    expectArgTypeError(() => (db.graphrag_search as unknown as AnyFn)("ns", 5), "query");
    expectArgTypeError(() => (db.insert_node as unknown as AnyFn)("1", 5), "content");
  });

  it("vector params reject a non-array instead of dropping it silently", () => {
    // `Option<Vec<f32>>` used to be ignored for a non-array: the node was
    // stored with `vector_dimensions: 0` and the search ran with no vector.
    expect.hasAssertions();
    expect(() => (db.insert_node as unknown as AnyFn)("9", null, 5)).toThrow(
      /vector must be a Float32Array or a number\[\] \(got number\)/,
    );
    expect(() => (db.graphrag_search as unknown as AnyFn)("ns", null, 5)).toThrow(
      /query_vector must be a Float32Array or a number\[\] \(got number\)/,
    );
    // A real number[] still reaches the engine.
    expect(() => (db.insert_node as unknown as AnyFn)("10", null, [0.1, 0.2], null)).not.toThrow(
      TypeError,
    );
  });

  it.each(["graph_degree", "graph_topological_sort", "graph_is_dag"] as const)(
    "%s rejects a non-array roots (used to answer silently)",
    (method) => {
      expect.hasAssertions();
      const fn = (db as unknown as Record<string, AnyFn>)[method]!.bind(db);
      // `expect(fn)` would call it with NO arguments — wrap so the bad value is
      // actually passed.
      expect(() => fn(5)).toThrow(TypeError);
      expect(() => fn(5)).toThrow(/roots must be an array of strings \(got number\)/);
      expect(() => fn(["1", 5])).toThrow(/roots\[1\] must be a string \(got number\)/);
    },
  );

  it.each(["graph_bfs", "graph_dfs", "graph_filtered_traversal"] as const)(
    "%s rejects a non-array roots and a non-string direction",
    (method) => {
      expect.hasAssertions();
      const fn = (db as unknown as Record<string, AnyFn>)[method]!.bind(db);
      expect(() => fn(5, 1, "Forward")).toThrow(/roots must be an array of strings/);
      expect(() => fn(["1"], 1, 5)).toThrow(/direction must be a string \(got number\)/);
      // A valid call still reaches the engine (unknown node id, not a type error).
      expect(() => fn(["1"], 1, "Forward")).not.toThrow(TypeError);
    },
  );
});
