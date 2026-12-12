// Unified async runtime contract for the `vantadb` package (ADR-0069, JS-02).
//
// One `Client` class for both runtimes: the WASM backend (works everywhere) and
// the native napi backend (Node only). Every public method is async, so the
// same `await`-based user code is correct on both, and errors always arrive as
// rejections (`DbError` with a stable code), never as synchronous throws.
//
// Runtime neutrality: this module never imports the native loader. The Node
// entry point (`index.ts`) registers the native opener with
// `_registerNativeBackend`; the browser entry (`browser.ts`) does not, so
// `Client.open({ backend: "native" })` rejects there with an actionable
// `NOT_SUPPORTED` instead of pulling `.node` into a browser bundle.
import { DbError, ERROR_CODES } from "./errors.js";
import { Client as WasmClient } from "./vantadb.js";

import type { NativeConnectOptions } from "./native.js";
import type {
  Capabilities,
  Config,
  CountInput,
  DeleteInput,
  GetInput,
  ListInput,
  MemoryInput,
  MemoryListPage,
  MemoryRecord,
  QueryResult,
  ScanInput,
  SearchHit,
  SearchRequest,
} from "./types.js";

/**
 * Options of `Client.open` (ADR-0069).
 *
 * `backend: "auto"` (default) uses the native backend when this runtime
 * provides one (Node with the platform `.node`), and the WASM backend
 * otherwise (browser, edge, Windows ARM).
 */
export interface OpenOptions {
  /** Explicit backend, or `"auto"` to let the runtime decide. */
  backend?: "auto" | "wasm" | "native";
  /**
   * Filesystem path for a persistent database. Requires the native backend:
   * the WASM backend rejects it with `NOT_SUPPORTED` (browser storage goes
   * through the WASM persistence helpers instead, e.g. `save()`/OPFS).
   */
  path?: string;
  /** Options forwarded to the native `connect` (read_only, memory_limit, ...). */
  native?: NativeConnectOptions;
  /** Config forwarded to the WASM constructor. */
  wasm?: Config;
}

/**
 * Structural subset of the native backend the unified facade delegates to.
 *
 * `NativeVantaDB` satisfies it; declaring it here keeps `client.ts` free of a
 * runtime dependency on the native module (only `import type`, erased).
 */
export interface NativeRuntime {
  put(input: MemoryInput): Promise<MemoryRecord>;
  putBatch(inputs: MemoryInput[]): Promise<MemoryRecord[]>;
  get(input: GetInput): Promise<MemoryRecord | null>;
  delete(input: DeleteInput): Promise<boolean>;
  list(input: ListInput): Promise<MemoryListPage>;
  scan(input: ScanInput): Promise<MemoryListPage>;
  listNamespaces(): Promise<string[]>;
  count(input: CountInput): Promise<bigint>;
  search(request: SearchRequest): Promise<SearchHit[]>;
  query(iql: string): Promise<QueryResult>;
  capabilities(): Promise<Capabilities>;
  close(): Promise<void>;
}

type NativeOpener = (path: string, options?: NativeConnectOptions) => Promise<NativeRuntime>;

let openNative: NativeOpener | null = null;

/**
 * Wire the native backend into the unified facade.
 *
 * @internal Called by the Node entry point only; browser builds never
 *   register it, which is what keeps the native loader out of the bundle.
 */
export function _registerNativeBackend(opener: NativeOpener): void {
  openNative = opener;
}

/**
 * One client for both VantaDB runtimes (ADR-0069).
 *
 * ```ts
 * const db = await Client.open();          // native in Node, WASM elsewhere
 * await db.put({ namespace: "n", key: "k", payload: "hello" });
 * await db.close();
 * ```
 */
export class Client {
  /** Backend actually in use (after `"auto"` resolves). */
  readonly backend: "wasm" | "native";

  private readonly _wasm: WasmClient | null;
  private readonly _native: NativeRuntime | null;

  private constructor(
    wasm: WasmClient | null,
    native: NativeRuntime | null,
    backend: "wasm" | "native",
  ) {
    this._wasm = wasm;
    this._native = native;
    this.backend = backend;
  }

  /**
   * Open a database with an explicit or auto-detected backend.
   *
   * @param options - Backend choice, optional path and per-backend options.
   * @returns A connected client.
   * @throws {DbError} `NOT_SUPPORTED` when the requested backend is not
   *   available in this runtime (native in a browser, or `path` with WASM).
   */
  static async open(options: OpenOptions = {}): Promise<Client> {
    const wanted = options.backend ?? "auto";
    if (wanted === "wasm") {
      if (options.path) {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "Client.open: `path` requires the native backend; the WASM backend has no filesystem. " +
            'Use `Client.open({ backend: "wasm" })` for in-memory storage or the WASM persistence helpers.',
        );
      }
      return Client._wasmOnly(options.wasm);
    }
    if (openNative == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "Client.open: the native backend is not available in this runtime (browser build). " +
          'Use `Client.open({ backend: "wasm" })` or the WASM Client.',
      );
    }
    if (wanted === "native" || options.path) {
      const native = await openNative(options.path ?? ":memory:", options.native);
      return new Client(null, native, "native");
    }
    // auto without a path: native when it loads, WASM otherwise (e.g. a
    // platform without a prebuilt .node such as Windows ARM, ADR-0068 D7).
    try {
      const native = await openNative(":memory:", options.native);
      return new Client(null, native, "native");
    } catch {
      return Client._wasmOnly(options.wasm);
    }
  }

  /**
   * @deprecated use `Client.open({ backend: "wasm", wasm })`; kept for the
   *   synchronous WASM constructor during the migration window (ADR-0069).
   */
  static create(config?: Config): Client {
    return Client._wasmOnly(config);
  }

  /**
   * @deprecated use `Client.open({ path })`; kept for the native constructor
   *   during the migration window (ADR-0069).
   */
  static async connect(path: string = ":memory:", options?: NativeConnectOptions): Promise<Client> {
    return Client.open({ backend: "native", path, native: options });
  }

  private static _wasmOnly(config?: Config): Client {
    return new Client(WasmClient.create(config), null, "wasm");
  }

  /** The WASM-backed client, when the active backend is WASM. */
  get wasm(): WasmClient {
    if (this._wasm == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "this Client runs the native backend: the WASM-only surface is not available",
      );
    }
    return this._wasm;
  }

  /** The native-backed client, when the active backend is native. */
  get native(): NativeRuntime {
    if (this._native == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "this Client runs the WASM backend: the native-only surface is not available",
      );
    }
    return this._native;
  }

  // ── Lifecycle ────────────────────────────────────────────────────────

  /** Stable runtime capabilities of the active backend. */
  async capabilities(): Promise<Capabilities> {
    return this._native ? this._native.capabilities() : this._wasm!.capabilities();
  }

  /** Flush and close the database. Safe to call more than once. */
  async close(): Promise<void> {
    if (this._native) {
      await this._native.close();
      return;
    }
    this._wasm!.close();
  }

  /** `using` support: `await using db = await Client.open()`. */
  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  // ── Memory surface (common to both backends) ────────────────────────

  async put(input: MemoryInput): Promise<MemoryRecord> {
    return this._native ? this._native.put(input) : this._wasm!.put(input);
  }

  async putBatch(inputs: MemoryInput[]): Promise<MemoryRecord[]> {
    return this._native ? this._native.putBatch(inputs) : this._wasm!.putBatch(inputs);
  }

  async get(input: GetInput): Promise<MemoryRecord | null> {
    return this._native ? this._native.get(input) : this._wasm!.get(input);
  }

  async delete(input: DeleteInput): Promise<boolean> {
    return this._native ? this._native.delete(input) : this._wasm!.delete(input);
  }

  async list(input: ListInput): Promise<MemoryListPage> {
    return this._native ? this._native.list(input) : this._wasm!.list(input);
  }

  async scan(input: ScanInput): Promise<MemoryListPage> {
    return this._native ? this._native.scan(input) : this._wasm!.scan(input);
  }

  async listNamespaces(): Promise<string[]> {
    return this._native ? this._native.listNamespaces() : this._wasm!.listNamespaces();
  }

  async count(input: CountInput): Promise<bigint> {
    return this._native ? this._native.count(input) : this._wasm!.count(input);
  }

  async search(request: SearchRequest): Promise<SearchHit[]> {
    return this._native ? this._native.search(request) : this._wasm!.search(request);
  }

  async query(iql: string): Promise<QueryResult> {
    return this._native ? this._native.query(iql) : this._wasm!.query(iql);
  }
}
