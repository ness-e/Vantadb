import { Client as WasmClient } from "../vendor/wasm/vantadb_wasm.js";

import type {
  ListOptionsInput,
  MemoryRecordInput,
  SearchRequestInput,
} from "../vendor/wasm/vantadb_wasm.js";

import { DbError, ERROR_CODES, wrapWasmError } from "./errors.js";
import { _mapRecord, buildSearchRequestBase } from "./guards.js";
import { fieldsToRecord, normalizeMetadata, normalizeValue, toFilterItems } from "./metadata.js";

import type {
  AstJson,
  BatchSearchRequest,
  Capabilities,
  Config,
  CountInput,
  DeleteByFilterInput,
  DeleteInput,
  EmbeddingHealth,
  EmbedTextsResult,
  ExportIntegrityVerification,
  ExportReport,
  FilterSpec,
  FlatValue,
  ForgetOptions,
  GetInput,
  GraphBfsResult,
  GraphDegreeEntry,
  GraphDfsResult,
  GraphRagResult,
  GraphTopologicalSortResult,
  GraphTraversalFilter,
  ImportReport,
  ListInput,
  ListOptions,
  MemoryInput,
  MemoryListPage,
  MemoryRecord,
  NodeId,
  NodeRecord,
  OperationalMetrics,
  PurgeCertificate,
  QueryResult,
  ScanInput,
  SearchHit,
  SearchRequest,
  SearchVectorInput,
  SimilarToKeyInput,
  SupersedeInput,
  Value,
} from "./types.js";

// ---------------------------------------------------------------------------
// Sub-client interfaces (SDKB-02) — domain-grouped views over VantaDB's flat
// methods. Pure delegation only (D43); signatures mirror the flat methods
// exactly and reuse types.ts (no duplicates). Domain map:
// docs/api/BINDINGS_NAMESPACES.md.
// ---------------------------------------------------------------------------

export interface MemoryClient {
  put(input: MemoryInput): MemoryRecord;
  putBatch(inputs: MemoryInput[]): MemoryRecord[];
  get(input: GetInput): MemoryRecord | null;
  delete(input: DeleteInput): boolean;
  forget(options: ForgetOptions): PurgeCertificate | boolean;
  deleteByFilter(input: DeleteByFilterInput): bigint;
  list(input: ListInput): MemoryListPage;
  scan(input: ScanInput): MemoryListPage;
  listNamespaces(): string[];
  count(input: CountInput): bigint;
  supersede(input: SupersedeInput): void;
  search(request: SearchRequest): SearchHit[];
  searchMulti(request: BatchSearchRequest): SearchHit[];
  searchVector(input: SearchVectorInput): { node_id: string; distance: number }[];
  similarToKey(input: SimilarToKeyInput): SearchHit[];
  explainSearch(request: SearchRequest): Record<string, unknown>;
  generateSnippet(payload: string, query: string, withHighlighting?: boolean): string | undefined;
  purgeExpired(): bigint;
}

export interface GraphClient {
  insertNode(
    id: NodeId,
    content?: string,
    vector?: number[],
    fields?: Record<string, FlatValue | Value>,
  ): void;
  getNode(id: NodeId): NodeRecord | null;
  deleteNode(id: NodeId, reason?: string): void;
  addEdge(
    source: NodeId,
    target: NodeId,
    label?: string,
    weight?: number,
    createdAtMs?: number,
  ): void;
  removeEdge(source: NodeId, target: NodeId, label?: string): void;
  bfs(
    roots: NodeId[],
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both",
  ): GraphBfsResult;
  dfs(
    roots: NodeId[],
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both",
  ): GraphDfsResult;
  topologicalSort(roots: NodeId[]): GraphTopologicalSortResult;
  isDag(roots: NodeId[]): boolean;
  filteredTraversal(
    roots: NodeId[],
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both",
    filter?: GraphTraversalFilter | null,
  ): GraphBfsResult;
  degree(roots: NodeId[]): GraphDegreeEntry[];
}

/**
 * Wiki domain — summary/archive lifecycle over nodes.
 *
 * `recoverArchivedNodes` (TS-11 slice 1) is exposed via the WASM binding;
 * the remaining wiki capabilities (pages/TDAM) stay core-only per D43 —
 * roadmap: docs/api/BINDINGS_NAMESPACES.md §Sub-Client Roadmap.
 */
export interface WikiClient {
  recoverArchivedNodes(summaryId: NodeId): NodeRecord[];
}

export interface SystemClient {
  close(): void;
  closeAsync(): Promise<void>;
  capabilities(): Capabilities;
  operationalMetrics(): OperationalMetrics;
  query(query: string): QueryResult;
  flush(): void;
  compactWal(): void;
  compactLayout(): bigint;
  rebuildIndex(): unknown;
  reindexHnswFromText(namespace: string, pageSize?: number): unknown;
  repairTextIndex(): unknown;
  auditTextIndex(namespace?: string): unknown;
  auditTextIndexDeep(namespace?: string): unknown;
  exportAll(path: string): ExportReport;
  exportNamespace(path: string, namespace: string, filter?: FilterSpec): ExportReport;
  importRecords(records: MemoryInput[]): ImportReport;
  importFile(path: string): ImportReport;
  verifyExportIntegrity(path: string): ExportIntegrityVerification;
  embedTexts(texts: string[]): EmbedTextsResult;
  embeddingHealth(): EmbeddingHealth;
}

/**
 * Normalize a value bound for a wasm `&str` parameter (DX-01 / H-009).
 *
 * The wasm-bindgen glue marshals `&str` args through `passStringToWasm0`,
 * which does not validate types: a non-string makes it call
 * `__wbindgen_realloc` with an invalid pointer and the instance traps with
 * `RuntimeError: memory access out of bounds` (H-009; reproduced on Node 22
 * and 26 with the published `vantadb@0.8.0`). Normalize at this boundary:
 *
 *  - `string` → unchanged;
 *  - `number` (safe integer only) / `bigint` → decimal string, same
 *    convention as `_rootsToWire` / `insertNode(String(id))`;
 *  - anything else → `DbError` with `VANTADB_INVALID_ARGUMENT`.
 */
function toWireString(value: unknown, field: string): string {
  if (typeof value === "string") return value;
  if (typeof value === "number") {
    if (!Number.isSafeInteger(value)) {
      throw new DbError(
        ERROR_CODES.INVALID_ARGUMENT,
        `${field} ${value} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large values.`,
      );
    }
    return String(value);
  }
  if (typeof value === "bigint") return String(value);
  const got = value === null ? "null" : Array.isArray(value) ? "array" : typeof value;
  throw new DbError(ERROR_CODES.INVALID_ARGUMENT, `${field} must be a string (got ${got})`);
}

/** Same batch ceiling the MCP `embed_texts` tool enforces (FIND-326). */
const MAX_EMBED_BATCH = 128;

export class Client {
  private inner: WasmClient;
  private _closed: boolean = false;

  private constructor(inner: WasmClient) {
    this.inner = inner;
  }

  /** Wraps a WASM call with a uniform error boundary. */
  private _wasm<T>(method: string, fn: () => T): T {
    try {
      return fn();
    } catch (e) {
      throw wrapWasmError(e, method);
    }
  }

  /**
   * Connect to a VantaDB database with persistent storage.
   *
   * @param path - Filesystem path for persistent storage. Omit or pass `":memory:"` for in-memory.
   * @returns A new Client instance.
   * @throws {DbError} If the WASM engine fails to initialise.
   *
   * @example
   * ```ts
   * // In-memory
   * const db = Client.connect();
   * // Persistent
   * const db = Client.connect("./my_brain");
   * ```
   */
  static connect(path?: string): Client {
    try {
      // Preserve the pre-DX-01 falsy semantics (`connect(null)`/`connect("")`/
      // `connect(0)` → in-memory); only truthy values hit the string guard.
      const target = path ? toWireString(path, "connect: path") : undefined;
      const inner =
        target && target !== ":memory:" ? WasmClient.open(target) : new WasmClient(null);
      return new Client(inner);
    } catch (e) {
      throw wrapWasmError(e, "connect");
    }
  }

  // NOTE: static factory methods (connect/create/open) cannot use _wasm() since
  // the instance does not yet exist. They keep their own try-catch.

  /**
   * Create a new VantaDB instance with the given config.
   *
   * Note: In WASM mode, `storage_path` is accepted but ignored (CODE-089) — the
   * default `create()` opens an in-memory WASM engine. For persistent storage,
   * use `connect()` / `open()` (Node on-disk), or in browsers use `connect_persistent()`
   * (OPFS), `connect_idb()` (IndexedDB), or `connect_worker()`.
   *
   * @param config - Optional configuration.
   * @returns A new Client instance.
   * @throws {DbError} If the WASM engine fails to initialise.
   *
   * @example
   * ```ts
   * const db = Client.create({ memory_limit: 1073741824 });
   * ```
   */
  static create(config?: Config): Client {
    if (config?.storage_path) {
      console.warn(
        "Client.create(): storage_path is ignored unless a persistent backend is connected via connect_persistent(), connect_idb(), or connect_worker().",
      );
    }
    try {
      const inner = new WasmClient(config ?? null);
      return new Client(inner);
    } catch (e) {
      throw wrapWasmError(e, "create");
    }
  }

  /**
   * Open a persistent VantaDB database at the given path.
   *
   * @param path - Filesystem path to the database.
   * @returns A new Client instance.
   * @throws {DbError} If the WASM engine fails to open the database.
   *
   * @example
   * ```ts
   * const db = Client.open("./my_brain");
   * ```
   */
  static open(path: string): Client {
    try {
      const inner = WasmClient.open(toWireString(path, "open: path"));
      return new Client(inner);
    } catch (e) {
      throw wrapWasmError(e, "open");
    }
  }

  private _assertOpen(): void {
    if (this._closed) {
      throw new DbError(ERROR_CODES.CLOSED, "Client instance is closed");
    }
  }

  /**
   * Resolve an OPTIONAL primitive on the active binding (FIND-326): the WASM
   * and Node surfaces do not all expose the same methods yet, and a missing
   * primitive must fail loudly instead of silently returning nothing.
   * Returns `null` when the binding does not implement it.
   */
  private _optionalPrimitive<A extends unknown[], R>(
    name: string,
  ): ((this: WasmClient, ...args: A) => R) | null {
    const candidate = (this.inner as unknown as Record<string, unknown>)[name];
    return typeof candidate === "function"
      ? (candidate as (this: WasmClient, ...args: A) => R)
      : null;
  }

  /**
   * Normalize traversal roots to the decimal-string wire form. Numbers must
   * be safe integers — JavaScript numbers lose precision above 2^53, so large
   * ids must be passed as `bigint` (W1/API-02).
   */
  private _rootsToWire(roots: NodeId[]): string[] {
    return roots.map((id) => {
      if (typeof id === "number" && !Number.isSafeInteger(id)) {
        throw new DbError(
          "INVALID_ARGUMENT",
          `traversal root id ${id} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
        );
      }
      return String(id);
    });
  }

  // ---------------------------------------------------------------------------
  // Sub-clients (SDKB-02) — domain-grouped views over the flat methods.
  //
  // Pure delegation only (D43): every arrow forwards to the identical flat
  // method on `this`, so results and signatures match exactly. Arrows capture
  // `this` lexically — no bind drift. Getters are lazy and memoized; each
  // client is frozen (read-only surface). Domain map:
  // docs/api/BINDINGS_NAMESPACES.md.
  // ---------------------------------------------------------------------------

  /** Grouped memory-record operations (namespace+key records, search, TTL). */
  get memory(): Readonly<MemoryClient> {
    return (this._memory ??= Object.freeze({
      put: (input: MemoryInput) => this.put(input),
      putBatch: (inputs: MemoryInput[]) => this.putBatch(inputs),
      get: (input: GetInput) => this.get(input),
      delete: (input: DeleteInput) => this.delete(input),
      forget: (options: ForgetOptions) => this.forget(options),
      deleteByFilter: (input: DeleteByFilterInput) => this.deleteByFilter(input),
      list: (input: ListInput) => this.list(input),
      scan: (input: ScanInput) => this.scan(input),
      listNamespaces: () => this.listNamespaces(),
      count: (input: CountInput) => this.count(input),
      supersede: (input: SupersedeInput) => this.supersede(input),
      search: (request: SearchRequest) => this.search(request),
      searchMulti: (request: BatchSearchRequest) => this.searchMulti(request),
      searchVector: (input: SearchVectorInput) => this.searchVector(input),
      similarToKey: (input: SimilarToKeyInput) => this.similarToKey(input),
      explainSearch: (request: SearchRequest) => this.explainSearch(request),
      generateSnippet: (payload: string, query: string, withHighlighting?: boolean) =>
        this.generateSnippet(payload, query, withHighlighting),
      purgeExpired: () => this.purgeExpired(),
    }));
  }
  private _memory?: Readonly<MemoryClient>;

  /** Grouped graph operations (node/edge CRUD and traversals). */
  get graph(): Readonly<GraphClient> {
    return (this._graph ??= Object.freeze({
      insertNode: (
        id: NodeId,
        content?: string,
        vector?: number[],
        fields?: Record<string, Value>,
      ) => this.insertNode(id, content, vector, fields),
      getNode: (id: NodeId) => this.getNode(id),
      deleteNode: (id: NodeId, reason?: string) => this.deleteNode(id, reason),
      addEdge: (
        source: NodeId,
        target: NodeId,
        label?: string,
        weight?: number,
        createdAtMs?: number,
      ) => this.addEdge(source, target, label, weight, createdAtMs),
      removeEdge: (source: NodeId, target: NodeId, label?: string) =>
        this.removeEdge(source, target, label),
      bfs: (roots: NodeId[], maxDepth?: number, direction?: "Forward" | "Reverse" | "Both") =>
        this.graphBfs(roots, maxDepth, direction),
      dfs: (roots: NodeId[], maxDepth?: number, direction?: "Forward" | "Reverse" | "Both") =>
        this.graphDfs(roots, maxDepth, direction),
      topologicalSort: (roots: NodeId[]) => this.graphTopologicalSort(roots),
      isDag: (roots: NodeId[]) => this.graphIsDag(roots),
      filteredTraversal: (
        roots: NodeId[],
        maxDepth?: number,
        direction?: "Forward" | "Reverse" | "Both",
        filter?: GraphTraversalFilter | null,
      ) => this.graphFilteredTraversal(roots, maxDepth, direction, filter),
      degree: (roots: NodeId[]) => this.graphDegree(roots),
    }));
  }
  private _graph?: Readonly<GraphClient>;

  /**
   * Wiki domain — summary/archive lifecycle over nodes. Exposes
   * `recoverArchivedNodes` (TS-11 slice 1 — WASM binding of the core
   * `recover_archived_nodes`); the remaining wiki capabilities (pages/TDAM)
   * stay core-only per D43 — roadmap: docs/api/BINDINGS_NAMESPACES.md.
   */
  get wiki(): Readonly<WikiClient> {
    return (this._wiki ??= Object.freeze({
      recoverArchivedNodes: (summaryId: NodeId) => this.recoverArchivedNodes(summaryId),
    }));
  }
  private _wiki?: Readonly<WikiClient>;

  /** Catch-all system domain (lifecycle, metrics, IQL, maintenance, portability). */
  get system(): Readonly<SystemClient> {
    return (this._system ??= Object.freeze({
      close: () => this.close(),
      closeAsync: () => this.closeAsync(),
      capabilities: () => this.capabilities(),
      operationalMetrics: () => this.operationalMetrics(),
      query: (query: string) => this.query(query),
      flush: () => this.flush(),
      compactWal: () => this.compactWal(),
      compactLayout: () => this.compactLayout(),
      rebuildIndex: () => this.rebuildIndex(),
      reindexHnswFromText: (namespace: string, pageSize?: number) =>
        this.reindexHnswFromText(namespace, pageSize),
      repairTextIndex: () => this.repairTextIndex(),
      auditTextIndex: (namespace?: string) => this.auditTextIndex(namespace),
      auditTextIndexDeep: (namespace?: string) => this.auditTextIndexDeep(namespace),
      exportAll: (path: string) => this.exportAll(path),
      exportNamespace: (path: string, namespace: string, filter?: FilterSpec) =>
        this.exportNamespace(path, namespace, filter),
      importRecords: (records: MemoryInput[]) => this.importRecords(records),
      importFile: (path: string) => this.importFile(path),
      verifyExportIntegrity: (path: string) => this.verifyExportIntegrity(path),
      embedTexts: (texts: string[]) => this.embedTexts(texts),
      embeddingHealth: () => this.embeddingHealth(),
    }));
  }
  private _system?: Readonly<SystemClient>;

  /**
   * Close the database and release underlying WASM engine resources.
   *
   * After close(), every method that touches the engine throws DbError with code
   * "VANTADB_CLOSED". The pure `parse()` is the exception: it never touches the
   * engine, so it keeps working on a closed handle.
   * Calling close() multiple times is safe (no-op on subsequent calls).
   *
   * @throws {DbError} If the WASM engine fails during close.
   *
   * @example
   * ```ts
   * db.close();
   * ```
   */
  close(): void {
    if (this._closed) return;
    try {
      this.inner.close();
    } catch (e) {
      throw wrapWasmError(e, "close");
    } finally {
      this._closed = true;
    }
  }

  /**
   * Asynchronously close the database, flushing any pending state to OPFS / IndexedDB
   * and draining in-flight operations before releasing the engine.
   *
   * Calling closeAsync() multiple times is safe (no-op on subsequent calls).
   *
   * @throws {DbError} If the WASM engine fails during close.
   */
  async closeAsync(): Promise<void> {
    if (this._closed) return;
    try {
      // The guard stays for an older `vantadb-wasm` pkg, which shipped
      // without `closeAsync`; the declared type has it (vantadb_wasm.d.ts).
      if (typeof this.inner.closeAsync === "function") {
        await this.inner.closeAsync();
      } else {
        this.inner.close();
      }
    } catch (e) {
      throw wrapWasmError(e, "closeAsync");
    } finally {
      this._closed = true;
    }
  }

  /**
   * Get the capabilities of the underlying WASM engine.
   *
   * @returns The engine capabilities.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const caps = db.capabilities();
   * console.log(caps.vector_search); // true
   * ```
   */
  capabilities(): Capabilities {
    this._assertOpen();
    return this._wasm("capabilities", () => {
      // FIND-125: the hand-written wasm `.d.ts` omits `runtime_profile`
      // (present at runtime from the core `Capabilities` struct,
      // `src/sdk/types.rs:234`). Erased cast: zero runtime change.
      const raw = this.inner.capabilities() as unknown as Capabilities;
      return {
        runtime_profile: raw.runtime_profile,
        persistence: raw.persistence,
        vector_search: raw.vector_search,
        iql_queries: raw.iql_queries,
        read_only: raw.read_only,
      };
    });
  }

  /**
   * Store a memory record.
   *
   * @param input - The memory record to store.
   * @returns The stored record with system-generated fields populated.
   * @throws {DbError} If the namespace or key is empty, or if the instance is closed.
   *
   * @example
   * ```ts
   * // Plain JS values (preferred) — normalized internally to the wire form.
   * const record = db.put({
   *   namespace: "docs",
   *   key: "welcome",
   *   payload: "Hello, world!",
   *   metadata: { source: "manual" },
   *   vector: [0.1, 0.2, 0.3],
   * });
   * console.log(record.version); // "1"
   * ```
   */
  put(input: MemoryInput): MemoryRecord {
    this._assertOpen();
    return this._wasm("put", () => {
      const wire = { ...input } as MemoryInput;
      // Only set the key when present: an explicit `metadata: undefined`
      // breaks the WASM deserializer (it is not the same as an absent field).
      if (input.metadata !== undefined) {
        wire.metadata = normalizeMetadata(input.metadata);
      }
      // R1: `metadata` is normalized here (`Date` → tagged `DateTime`), so the
      // runtime value always matches the wire shape; the input type is wider
      // than the wasm `.d.ts` (FIND-125 pattern). Erased cast: zero runtime change.
      return _mapRecord(this.inner.put(wire as unknown as MemoryRecordInput));
    });
  }

  /**
   * Store multiple memory records in a single batch operation.
   *
   * @param inputs - Array of memory records to store.
   * @returns Array of stored records in the same order as the input.
   * @throws {DbError} If any input is invalid, or if the instance is closed.
   *
   * @example
   * ```ts
   * const records = db.putBatch([
   *   { namespace: "docs", key: "a", payload: "first" },
   *   { namespace: "docs", key: "b", payload: "second" },
   * ]);
   * ```
   */
  putBatch(inputs: MemoryInput[]): MemoryRecord[] {
    this._assertOpen();
    return this._wasm("putBatch", () => {
      const normalized = inputs.map((i) => {
        const wire = { ...i } as MemoryInput;
        if (i.metadata !== undefined) {
          wire.metadata = normalizeMetadata(i.metadata);
        }
        return wire;
      });
      // R1: metadata is normalized in-place above; wider input type vs the
      // hand-written wasm d.ts (FIND-125 pattern). Erased cast: zero runtime change.
      const records = this.inner.put_batch(
        normalized as unknown as MemoryRecordInput[],
      ) as unknown[];
      for (let i = 0; i < records.length; i++) {
        records[i] = _mapRecord(records[i]);
      }
      return records as MemoryRecord[];
    });
  }

  /**
   * Retrieve a memory record by namespace and key.
   *
   * @param input - `{namespace, key}` of the record.
   * @returns The record if found, or null if it does not exist.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const record = db.get({ namespace: "docs", key: "welcome" });
   * if (record) console.log(record.payload);
   * ```
   */
  get(input: GetInput): MemoryRecord | null {
    this._assertOpen();
    return this._wasm("get", () => {
      const raw = this.inner.get(
        toWireString(input.namespace, "get: namespace"),
        toWireString(input.key, "get: key"),
      );
      return raw != null ? _mapRecord(raw) : null;
    });
  }

  /**
   * Delete a memory record by namespace and key.
   *
   * @param input - `{namespace, key}` of the record.
   * @returns true if the record was deleted, false if it did not exist.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const deleted = db.delete({ namespace: "docs", key: "welcome" });
   * ```
   */
  delete(input: DeleteInput): boolean {
    this._assertOpen();
    return this._wasm("delete", () =>
      this.inner.delete(
        toWireString(input.namespace, "delete: namespace"),
        toWireString(input.key, "delete: key"),
      ),
    );
  }

  /**
   * Unified memory forgetting API (TEC-03).
   *
   * Supports:
   * - `"soft"` (default): marks `invalid_at_ms = now`. Returns `true` if modified, `false` if not found.
   * - `"hard"`: physical deletion. Returns `true` if deleted, `false` if not found.
   * - `"certified"`: deletion with cryptographic purge certificate. Returns `PurgeCertificate`.
   *
   * @param options - `{ namespace, key, mode }`.
   * @returns `PurgeCertificate` if mode is `"certified"`, or `boolean` for `"soft"` / `"hard"`.
   * @throws {DbError} If closed or on invalid arguments.
   *
   * @example
   * ```ts
   * const cert = db.forget({ namespace: "docs", key: "old_policy", mode: "certified" });
   * ```
   */
  forget(options: ForgetOptions): PurgeCertificate | boolean {
    this._assertOpen();
    if (!options || typeof options !== "object") {
      throw new DbError(ERROR_CODES.VALIDATION_ERROR, "forget: options must be an object");
    }
    const namespace = toWireString(options.namespace, "forget: namespace");
    const key = toWireString(options.key, "forget: key");
    const mode = options.mode ?? "soft";
    if (mode !== "soft" && mode !== "hard" && mode !== "certified") {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        `forget: unknown mode '${mode}', expected 'soft', 'hard', or 'certified'`,
      );
    }
    return this._wasm(
      "forget",
      () => this.inner.forget(namespace, key, mode) as PurgeCertificate | boolean,
    );
  }

  /**
   * List all namespaces in the database.
   *
   * @returns Array of namespace strings.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const namespaces = db.listNamespaces();
   * ```
   */
  listNamespaces(): string[] {
    this._assertOpen();
    return this._wasm("listNamespaces", () => this.inner.list_namespaces());
  }

  /**
   * List memory records in a namespace with pagination.
   *
   * @param input - `{namespace}` plus pagination options (limit, cursor, filters).
   * @returns A page of records with an optional cursor for continuation.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const page = db.list({ namespace: "docs", limit: 10 });
   * while (page.records.length) {
   *   for (const r of page.records) console.log(r.key);
   *   if (!page.next_cursor) break;
   *   page = db.list({ namespace: "docs", limit: 10, cursor: page.next_cursor });
   * }
   * ```
   */
  list(input: ListInput): MemoryListPage {
    this._assertOpen();
    return this._wasm("list", () => {
      const { namespace, ...options } = input;
      const wire = { ...options } as ListOptions;
      if (options.filters !== undefined) {
        // Only set the key when present: an explicit `filters: undefined`
        // breaks the WASM deserializer (not the same as an absent field).
        wire.filters = normalizeMetadata(options.filters);
      }
      const raw = this.inner.list(
        toWireString(namespace, "list: namespace"),
        wire as unknown as ListOptionsInput,
      );
      const items: unknown[] = raw.records ?? [];
      for (let i = 0; i < items.length; i++) {
        items[i] = _mapRecord(items[i]);
      }
      return {
        records: items as MemoryRecord[],
        next_cursor: raw.next_cursor,
      };
    });
  }

  /**
   * Sweep every record in a namespace with cursor pagination (EGO-11).
   *
   * This is the explicit full-scan entry point: unlike `search`/`searchMulti`
   * (relevance-ranked, require a query signal), `scan()` walks the namespace
   * without filters. Filtered pages stay on `list()`.
   *
   * @param input - `{namespace}` plus pagination options (limit, cursor).
   *   A `filters` key is rejected with `VALIDATION_ERROR` — sweeps are
   *   unfiltered by contract.
   * @returns A page of records with an optional cursor for continuation.
   * @throws {DbError} If the instance is closed or `filters` is present.
   *
   * @example
   * ```ts
   * let cursor = undefined;
   * do {
   *   const page = db.scan({ namespace: "docs", limit: 100, cursor });
   *   for (const r of page.records) console.log(r.key);
   *   cursor = page.next_cursor;
   * } while (cursor !== undefined);
   * ```
   */
  scan(input: ScanInput): MemoryListPage {
    this._assertOpen();
    return this._wasm("scan", () => {
      if ((input as { filters?: unknown }).filters !== undefined) {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          "scan: sweeps are unfiltered — use list() with filters",
        );
      }
      return this.list({ namespace: input.namespace, limit: input.limit, cursor: input.cursor });
    });
  }

  private _buildSearchRequest(request: SearchRequest, explain?: boolean): SearchRequestInput {
    // ERR-028 (AUDREP-55): a zero-norm cosine query vector is undefined
    // (cosine = 0/0). The core rejects it with Error::InvalidInput
    // (src/sdk/search/mod.rs) and that error surfaces here via the WASM
    // binding — this layer is glue and must NOT make search decisions
    // (api-contract.md R-8). Pass the request through untouched, like
    // native.ts, so both backends behave identically.
    // FIND-125: the emitted shape is what the engine deserializes
    // (`SearchRequest` in `vantadb/wasm/src/lib.rs:152-168` — tagged
    // filters, `text_query: null` = None); the hand-written `.d.ts` input
    // type is narrower/drifted. Erased cast: zero runtime change.
    // WIRE-03: sparse search is NOT wired in the WASM binding — passing it
    // through would be silently dropped by serde (no error, wrong results).
    // Fail loudly instead; `vantadb/native` supports `query_sparse`. An empty
    // `{}` is "skip" (same invariant as `hasSparse` in `buildSearchRequestBase`).
    const hasSparse =
      request.query_sparse !== undefined &&
      request.query_sparse !== null &&
      Object.keys(request.query_sparse).length > 0;
    if (hasSparse) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        "search: query_sparse is not supported by the WASM backend; use the native backend ('vantadb/native') for sparse queries",
      );
    }
    return {
      ...buildSearchRequestBase(request, explain),
      filters: normalizeMetadata(request.filters) ?? {},
      text_query: request.text_query ?? null,
      exclude_superseded: request.exclude_superseded ?? false,
      // SCH-04: opt-in confidence filter (ADR-046 §D2) — the WASM `SearchRequest`
      // struct carries it natively (no serde drop).
      min_confidence: request.min_confidence ?? null,
      // SCH-07: temporal + quarantine-view params (ADR-046 §D3/§D5) — carried
      // natively by the WASM `SearchRequest` struct.
      as_of_ms: request.as_of_ms ?? null,
      valid_window: request.valid_window ?? null,
      include_quarantined: request.include_quarantined ?? false,
    } as unknown as SearchRequestInput;
  }

  /**
   * Search for memory records by vector similarity, with optional text + hybrid search.
   *
   * @param request - The search request parameters.
   * @returns Array of search hits ordered by relevance (highest score first).
   *   Each hit carries the engine relevance `score` (higher is better, W1/API-02).
   * @throws {DbError} If the instance is closed or the search fails.
   *
   * @example
   * ```ts
   * const hits = db.search({
   *   namespace: "docs",
   *   query_vector: [0.1, 0.2, 0.3],
   *   top_k: 5,
   * });
   * for (const hit of hits) {
   *   console.log(hit.record.payload, hit.score);
   * }
   * ```
   */
  search(request: SearchRequest): SearchHit[] {
    this._assertOpen();
    return this._wasm("search", () => {
      const raw = this.inner.search(this._buildSearchRequest(request)) as unknown[];
      return raw.map((hit: unknown) => {
        const h = hit as Record<string, unknown>;
        return {
          record: _mapRecord(h.record),
          score: h.score as number,
          explanation: (h.explanation ?? undefined) as SearchHit["explanation"],
        };
      });
    });
  }

  /**
   * Run the GraphRAG pipeline: seed → expand → retrieve → generate context.
   *
   * Uses the default pipeline configuration (seed_k=10, expansion_hops=2,
   * max_expansion_nodes=100, retrieval_top_k=20). At least one of `query` /
   * `queryVector` should be provided; both may be combined (hybrid seeds).
   *
   * @param namespace - Namespace whose records seed the pipeline.
   * @param query - Optional text query for lexical (BM25) seeds.
   * @param queryVector - Optional dense vector for ANN seeds.
   * @returns The canonical `GraphRagResult` wire shape (shared with the
   *   Python/Node bindings): nodes, edges, `context_text` and stats. u128 ids
   *   travel as decimal strings.
   * @throws {DbError} If the instance is closed or the pipeline fails.
   *
   * @example
   * ```ts
   * const result = db.graphragSearch("docs", "vector database");
   * console.log(result.context_text);
   * ```
   */
  graphragSearch(namespace: string, query?: string, queryVector?: number[]): GraphRagResult {
    this._assertOpen();
    return this._wasm("graphragSearch", () => {
      const raw = this.inner.graphrag_search(
        toWireString(namespace, "graphragSearch: namespace"),
        query,
        queryVector !== undefined ? new Float32Array(queryVector) : undefined,
      ) as unknown as GraphRagResult;
      return raw;
    });
  }

  /**
   * Search across multiple namespaces in a single call. Results from each
   * namespace are merged by descending score and capped at `request.top_k`
   * globally.
   *
   * `searchMulti` ranks by relevance and requires a query signal — it never
   * sweeps. Walk every record with `scan()`/`list()` instead.
   *
   * @param request - Search parameters with `namespaces` instead of `namespace`.
   * @returns Array of search hits ordered by relevance (highest score first).
   *   Each hit carries the engine relevance `score` (higher is better, W1/API-02).
   * @throws {DbError} If the instance is closed or any namespace fails.
   *
   * @example
   * ```ts
   * const hits = db.searchMulti({
   *   namespaces: ["docs", "kb"],
   *   query_vector: [0.1, 0.2, 0.3],
   *   top_k: 5,
   * });
   * for (const hit of hits) {
   *   console.log(hit.record.namespace, hit.record.key);
   * }
   * ```
   */
  searchMulti(request: BatchSearchRequest): SearchHit[] {
    this._assertOpen();
    return this._wasm("searchMulti", () => {
      // The wire shape mirrors `search()`; reuse the same builder but ignore
      // any `namespace` field on the request (we route via `namespaces` arg).
      // D5a: the base now rejects empty namespaces, so the synthetic field
      // carries the first routed namespace (ignored downstream) instead of "".
      // `namespaces` itself is validated here — an empty route list is a
      // caller error, not an engine query.
      const { namespaces, ...rest } = request;
      if (!Array.isArray(namespaces) || namespaces.length === 0) {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          "searchMulti: namespaces must be a non-empty array",
        );
      }
      const wire = this._buildSearchRequest({
        ...rest,
        namespace: namespaces[0],
      });
      const raw = this.inner.search_multi(namespaces, wire) as unknown[];
      return raw.map((hit: unknown) => {
        const h = hit as Record<string, unknown>;
        return {
          record: _mapRecord(h.record),
          score: h.score as number,
          explanation: (h.explanation ?? undefined) as SearchHit["explanation"],
        };
      });
    });
  }

  /**
   * Count records in a namespace, optionally matching an AND-combined
   * metadata filter. Pass an empty array / `undefined` filters to count every
   * record in the namespace.
   *
   * WASM wire method: `count()` (TS-04 parity with Python / core SDK).
   *
   * @param input - `{namespace}` plus optional `filters`: the native
   *   `{field, op, value}` items or the canonical `$op` DSL
   *   (`{field: {"$gte": v}}`, interchangeable with Python/MCP/CLI).
   * @returns Number of matching records (bigint).
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const total = db.count({ namespace: "docs" });
   * const redHot = db.count({ namespace: "docs", filters: [
   *   { field: "tier", op: "Eq", value: "hot" },
   * ] });
   * ```
   */
  count(input: CountInput): bigint {
    this._assertOpen();
    return this._wasm("count", () =>
      this.inner.count(
        toWireString(input.namespace, "count: namespace"),
        toFilterItems(input.filters),
      ),
    );
  }

  /**
   * Mark an existing record as superseded by another existing record
   * (ADR-028). Supersession is durable: the old record keeps its data
   * (soft-dead, recoverable) but gains `superseded_by`/`superseded_at_ms`,
   * and can be hidden from search/list with `exclude_superseded: true`.
   *
   * @param input - `{namespace, oldKey, newKey}`.
   * @throws {DbError} If either key is missing, `oldKey == newKey`, or
   *   the old record is already superseded.
   *
   * @example
   * ```ts
   * db.supersede({ namespace: "docs", oldKey: "old-welcome", newKey: "welcome-v2" });
   * ```
   */
  supersede(input: SupersedeInput): void {
    this._assertOpen();
    this._wasm("supersede", () =>
      this.inner.supersede(
        toWireString(input.namespace, "supersede: namespace"),
        toWireString(input.oldKey, "supersede: oldKey"),
        toWireString(input.newKey, "supersede: newKey"),
      ),
    );
  }

  /**
   * Search for memory records similar to an existing record by key, without
   * supplying a query vector. The source record is excluded from results.
   *
   * @param input - `{namespace, key}` of the source record plus `topK`.
   * @returns Array of search hits ordered by descending similarity.
   *   Each hit carries the engine relevance `score` (higher is better, W1/API-02).
   * @throws {DbError} If the source `key` does not exist or has no vector.
   *
   * @example
   * ```ts
   * const hits = db.similarToKey({ namespace: "docs", key: "welcome-v2", topK: 5 });
   * ```
   */
  similarToKey(input: SimilarToKeyInput): SearchHit[] {
    this._assertOpen();
    return this._wasm("similarToKey", () => {
      const { namespace, key, topK = 10 } = input;
      const raw = this.inner.similar_to_key(
        toWireString(namespace, "similarToKey: namespace"),
        toWireString(key, "similarToKey: key"),
        topK,
      ) as unknown[];
      return raw.map((hit: unknown) => {
        const h = hit as Record<string, unknown>;
        return {
          record: _mapRecord(h.record),
          score: h.score as number,
          explanation: (h.explanation ?? undefined) as SearchHit["explanation"],
        };
      });
    });
  }

  /**
   * Search for graph nodes by vector similarity (low-level API).
   *
   * @param input - `{vector, topK}` (topK default: 10).
   * @returns Array of results with node IDs and distances.
   * @throws {DbError} If the instance is closed or the vector is invalid.
   *
   * @example
   * ```ts
   * const results = db.searchVector({ vector: [0.1, 0.2, 0.3, 0.4], topK: 5 });
   * for (const r of results) {
   *   console.log(r.node_id, r.distance);
   * }
   * ```
   */
  searchVector(input: SearchVectorInput): { node_id: string; distance: number }[] {
    this._assertOpen();
    return this._wasm("searchVector", () => {
      const { vector, topK = 10 } = input;
      const raw: unknown[] = this.inner.search_vector(new Float32Array(vector), topK);
      return raw.map((hit: unknown) => {
        const h = hit as Record<string, unknown>;
        return {
          node_id: h.node_id as string,
          distance: h.distance as number,
        };
      });
    });
  }

  /**
   * Execute a search and return detailed explanation metadata.
   *
   * @param request - The search request parameters.
   * @returns Raw explanation object from the engine.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const explanation = db.explainSearch({
   *   namespace: "docs",
   *   query_vector: [0.1, 0.2, 0.3],
   *   text_query: "hello",
   * });
   * console.log(explanation.route);
   * ```
   */
  explainSearch(request: SearchRequest): Record<string, unknown> {
    this._assertOpen();
    return this._wasm(
      "explainSearch",
      () =>
        this.inner.explain_memory_search(
          this._buildSearchRequest(request, true),
        ) as unknown as Record<string, unknown>,
    );
  }

  /**
   * Export all records in a namespace to a file.
   *
   * @param path - Output file path.
   * @param namespace - Namespace to export.
   * @param filter - Optional AND-combined metadata filter: the native
   *   `{field, op, value}` items or the canonical `$op` DSL. Omitting it
   *   exports the full namespace.
   * @returns Export report with counts and timing.
   * @throws {DbError} If the instance is closed or the export fails.
   *
   * @example
   * ```ts
   * const report = db.exportNamespace("./export.jsonl", "docs");
   * const filtered = db.exportNamespace("./red.jsonl", "docs", [
   *   { field: "color", op: "Eq", value: "red" },
   * ]);
   * ```
   */
  exportNamespace(path: string, namespace: string, filter?: FilterSpec): ExportReport {
    this._assertOpen();
    return this._wasm("exportNamespace", () => {
      // WIRE-03: accept the canonical `$op` DSL at the boundary too; an
      // empty/absent filter exports the full namespace (unchanged semantics).
      const items = toFilterItems(filter);
      // FIND-125: runtime is the core `ExportReport`
      // (`src/sdk/types/record.rs:179-188`); the wasm `.d.ts` shape is
      // drifted. Erased cast: zero runtime change.
      const wirePath = toWireString(path, "exportNamespace: path");
      const wireNamespace = toWireString(namespace, "exportNamespace: namespace");
      return (items.length > 0
        ? this.inner.export_namespace_filtered(wirePath, wireNamespace, items)
        : this.inner.export_namespace(wirePath, wireNamespace)) as unknown as ExportReport;
    });
  }

  /**
   * Delete all records in a namespace matching an AND-combined metadata filter.
   *
   * Returns the number of deleted records. The core rejects an empty filter to
   * prevent accidental full-namespace deletion — that error propagates.
   *
   * ```ts
   * const deleted = db.deleteByFilter({ namespace: "docs", filter: [
   *   { field: "tier", op: "Eq", value: "hot" },
   * ] });
   * console.log(deleted); // 3n
   * ```
   */
  deleteByFilter(input: DeleteByFilterInput): bigint {
    this._assertOpen();
    return this._wasm("deleteByFilter", () =>
      this.inner.delete_by_filter(
        toWireString(input.namespace, "deleteByFilter: namespace"),
        toFilterItems(input.filter),
      ),
    );
  }

  /**
   * Export all records across all namespaces to a file.
   *
   * @param path - Output file path.
   * @returns Export report with counts and timing.
   * @throws {DbError} If the instance is closed or the export fails.
   *
   * @example
   * ```ts
   * const report = db.exportAll("./backup.jsonl");
   * ```
   */
  exportAll(path: string): ExportReport {
    this._assertOpen();
    return this._wasm(
      "exportAll",
      () => this.inner.export_all(toWireString(path, "exportAll: path")) as unknown as ExportReport,
    );
  }

  /**
   * Import records from an array.
   *
   * Implemented over the `put` path — not the WASM `import_records`
   * binding, which deserializes `Vec<MemoryRecord>` with numeric `u64`
   * timestamps and rejects both `MemoryInput` (missing `created_at_ms`)
   * and the stringified-`u64` shape returned by `get()` (FIND-79).
   * Semantics mirror the core `import_records`: pre-existing keys count
   * as `updated`, new keys as `inserted`, per-record failures as `errors`
   * (counted, never thrown).
   *
   * @param records - Array of memory record inputs to import.
   * @returns Import report with counts and timing.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const report = db.importRecords([
   *   { namespace: "docs", key: "a", payload: "hello" },
   * ]);
   * console.log(report.inserted);
   * ```
   */
  importRecords(records: MemoryInput[]): ImportReport {
    this._assertOpen();
    return this._wasm("importRecords", () => {
      const started = Date.now();
      let inserted = 0;
      let updated = 0;
      let errors = 0;
      for (const r of records) {
        try {
          const existed =
            this.inner.get(
              toWireString(r.namespace, "importRecords: namespace"),
              toWireString(r.key, "importRecords: key"),
            ) != null;
          const wire = { ...r } as MemoryInput;
          if (r.metadata !== undefined) {
            wire.metadata = normalizeMetadata(r.metadata);
          }
          // R1: see put() — normalized metadata vs the wider input type.
          this.inner.put(wire as unknown as MemoryRecordInput);
          if (existed) {
            updated += 1;
          } else {
            inserted += 1;
          }
        } catch {
          errors += 1;
        }
      }
      return { inserted, updated, skipped: 0, errors, duration_ms: Date.now() - started };
    });
  }

  /**
   * Import records from a JSONL file.
   *
   * @param path - Path to the JSONL file.
   * @returns Import report with counts and timing.
   * @throws {DbError} If the instance is closed or the file cannot be read.
   *
   * @example
   * ```ts
   * const report = db.importFile("./backup.jsonl");
   * ```
   */
  importFile(path: string): ImportReport {
    this._assertOpen();
    return this._wasm(
      "importFile",
      () =>
        this.inner.import_file(toWireString(path, "importFile: path")) as unknown as ImportReport,
    );
  }

  /**
   * Verify a JSONL export against its `<path>.manifest.json` sidecar (MEMG-15).
   *
   * @param path - Path to the JSONL export file (its sidecar is read next to it).
   * @returns `{status: "ok" | "mismatch" | "no_manifest", ...}` — integrity,
   *   not authenticity (see `limits`); `no_manifest` is never reported as `ok`.
   * @throws {DbError} `VANTADB_NOT_SUPPORTED` when the active binding has no
   *   `verify_export_integrity` primitive, or if it fails.
   *
   * @example
   * ```ts
   * db.verifyExportIntegrity("./backup.jsonl").status; // "ok"
   * ```
   */
  verifyExportIntegrity(path: string): ExportIntegrityVerification {
    this._assertOpen();
    const wirePath = toWireString(path, "verifyExportIntegrity: path");
    const impl = this._optionalPrimitive<[string], unknown>("verify_export_integrity");
    if (impl == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "verifyExportIntegrity: this Client wraps the WASM backend, which exposes no export-integrity " +
          "primitive (it never writes a sidecar). Use the native backend (`NativeVantaDB` from " +
          "`vantadb/native`) for verifiable file exports (FIND-310, FIND-1093).",
      );
    }
    return this._wasm("verifyExportIntegrity", () => {
      const out = impl.call(this.inner, wirePath) as ExportIntegrityVerification | null;
      if (out == null || typeof out.status !== "string") {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "verifyExportIntegrity: the binding returned no verification report ({status})",
        );
      }
      return out;
    });
  }

  /**
   * Embed a batch of texts with the active embedding provider (FIND-326).
   *
   * Returns the same envelope as the MCP `embed_texts` tool (EMB-13):
   * `{embeddings, model, dim, dimensions, count, fallback}` plus `warning`
   * when `fallback` is true. Deterministic dummy vectors are never served
   * silently (FIND-681).
   *
   * @param texts - Batch of non-empty strings (max 128 per call).
   * @returns Embedding envelope.
   * @throws {DbError} `VANTADB_VALIDATION_ERROR` for an empty/oversized batch
   *   or an empty item; `VANTADB_NOT_SUPPORTED` when the binding has no
   *   embedding primitive.
   *
   * @example
   * ```ts
   * const { embeddings, dim, fallback } = db.embedTexts(["hola"]);
   * ```
   */
  embedTexts(texts: string[]): EmbedTextsResult {
    this._assertOpen();
    if (!Array.isArray(texts) || texts.length === 0) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        "embedTexts: texts must be a non-empty array",
      );
    }
    if (texts.length > MAX_EMBED_BATCH) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        `embedTexts: texts exceeds the maximum of ${MAX_EMBED_BATCH} items per call`,
      );
    }
    texts.forEach((text, index) => {
      if (typeof text !== "string" || text.trim() === "") {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          `embedTexts: texts[${index}] must be a non-empty string`,
        );
      }
      if (text.includes("\u0000")) {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          `embedTexts: texts[${index}] contains a NUL byte`,
        );
      }
    });
    const impl = this._optionalPrimitive<[string[]], unknown>("embed_texts");
    if (impl == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "embedTexts: this Client wraps the WASM backend, which ships no embedding provider " +
          "(FIND-255). Use the native backend (`NativeVantaDB` from `vantadb/native`) for " +
          "embeddings (FIND-326, FIND-1093); deterministic dummy vectors are never served.",
      );
    }
    return this._wasm("embedTexts", () => {
      const out = impl.call(this.inner, texts) as EmbedTextsResult | null;
      if (out == null || !Array.isArray(out.embeddings)) {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "embedTexts: the binding returned no EMB-13 envelope ({embeddings, model, dim, fallback})",
        );
      }
      return out;
    });
  }

  /**
   * Probe the embedding setup (DEF-08 visible-fallback probe, FIND-326).
   *
   * @returns `{provider, fallback, reason, detail, model_dir, model_present,
   *   notice, status, ready}` — the same snapshot the MCP `capabilities` tool
   *   exposes under `embedding`.
   * @throws {DbError} `VANTADB_NOT_SUPPORTED` when the binding has no
   *   `embedding_health` primitive.
   */
  embeddingHealth(): EmbeddingHealth {
    this._assertOpen();
    const impl = this._optionalPrimitive<[], unknown>("embedding_health");
    if (impl == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "embeddingHealth: this Client wraps the WASM binding, which exposes no embedding probe " +
          "(FIND-255). Use `vantadb/native` (NativeVantaDB over vantadb-node) for the DEF-08 " +
          "probe (FIND-326).",
      );
    }
    return this._wasm("embeddingHealth", () => {
      const out = impl.call(this.inner) as EmbeddingHealth | null;
      if (out == null || typeof out.provider !== "string") {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "embeddingHealth: the binding returned no {provider} probe",
        );
      }
      return out;
    });
  }

  /**
   * Rebuild the ANN index from scratch.
   *
   * @returns Engine-specific rebuild result.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const result = db.rebuildIndex();
   * ```
   */
  rebuildIndex(): unknown {
    this._assertOpen();
    return this._wasm("rebuildIndex", () => this.inner.rebuild_index());
  }

  /**
   * Rebuild the HNSW vector index from stored vectors with pagination.
   *
   * Paginates through memory records in batches (max 1000) using the
   * cursor-based `list()` API to prevent OOM on large namespaces.
   *
   * @param namespace - The namespace to rebuild.
   * @param pageSize - Batch size (default 1000, max 1000).
   * @returns A rebuild report with scanned and indexed counts.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const report = db.reindexHnswFromText("docs");
   * console.log(report.scanned_nodes, "nodes reindexed");
   * ```
   */
  reindexHnswFromText(namespace: string, pageSize: number = 1000): unknown {
    this._assertOpen();
    return this._wasm("reindexHnswFromText", () =>
      this.inner.reindex_hnsw_from_text(
        toWireString(namespace, "reindexHnswFromText: namespace"),
        pageSize,
      ),
    );
  }

  /**
   * Compact the internal storage layout to reclaim space.
   *
   * @returns Number of bytes reclaimed (bigint).
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const reclaimed = db.compactLayout();
   * ```
   */
  compactLayout(): bigint {
    this._assertOpen();
    return this._wasm("compactLayout", () => this.inner.compact_layout());
  }

  /**
   * Audit the text index for consistency.
   *
   * @param namespace - Optional namespace to scope the audit.
   * @returns Audit report.
   * @throws {DbError} If the instance is closed.
   */
  auditTextIndex(namespace?: string): unknown {
    this._assertOpen();
    return this._wasm("auditTextIndex", () =>
      this.inner.audit_text_index(
        namespace == null ? null : toWireString(namespace, "auditTextIndex: namespace"),
      ),
    );
  }

  /**
   * Deep audit of the text index with detailed diagnostics.
   *
   * @param namespace - Optional namespace to scope the audit.
   * @returns Detailed audit report.
   * @throws {DbError} If the instance is closed.
   */
  auditTextIndexDeep(namespace?: string): unknown {
    this._assertOpen();
    return this._wasm("auditTextIndexDeep", () =>
      this.inner.audit_text_index_deep(
        namespace == null ? null : toWireString(namespace, "auditTextIndexDeep: namespace"),
      ),
    );
  }

  /**
   * Repair the text index if inconsistencies are detected.
   *
   * @returns Repair report.
   * @throws {DbError} If the instance is closed.
   */
  repairTextIndex(): unknown {
    this._assertOpen();
    return this._wasm("repairTextIndex", () => this.inner.repair_text_index());
  }

  /**
   * Flush all pending writes to storage.
   *
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * db.flush();
   * ```
   */
  flush(): void {
    this._assertOpen();
    this._wasm("flush", () => this.inner.flush());
  }

  /**
   * Compact the write-ahead log (WAL) to reclaim space.
   *
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * db.compactWal();
   * ```
   */
  compactWal(): void {
    this._assertOpen();
    this._wasm("compactWal", () => this.inner.compact_wal());
  }

  /**
   * Purge expired records (those past their TTL).
   *
   * A record re-written between the expiry scan and the delete is skipped and
   * deferred to a later sweep, so the returned count can be lower than the
   * number of expired records.
   *
   * @returns Number of records actually purged (bigint).
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const purged = db.purgeExpired();
   * ```
   */
  purgeExpired(): bigint {
    this._assertOpen();
    return this._wasm("purgeExpired", () => this.inner.purge_expired());
  }

  /**
   * Get operational metrics from the engine.
   *
   * @returns Current operational metrics.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const m = db.operationalMetrics();
   * console.log(m.hnsw_nodes_count);
   * ```
   */
  operationalMetrics(): OperationalMetrics {
    this._assertOpen();
    return this._wasm("operationalMetrics", () => this.inner.operational_metrics());
  }

  /**
   * Execute an IQL (Intelligence Query Language) query against the graph.
   *
   * @param query - IQL query string (LISP-like syntax).
   * @returns Query result containing nodes or write confirmation.
   * @throws {DbError} If the instance is closed or the query is invalid.
   *
   * @example
   * ```ts
   * const result = db.query("(entity :id 1)");
   * if (result.Read) console.log(result.Read.length, "nodes found");
   * ```
   */
  query(query: string): QueryResult {
    this._assertOpen();
    return this._wasm("query", () => {
      const result = this.inner.query(toWireString(query, "query: iql")) as QueryResult;
      // FIND-1024: WASM `Read` nodes carry `fields` as a Map; the contract
      // is a plain Record on both backends (see fieldsToRecord).
      if (result.Read) {
        result.Read = result.Read.map((n) => ({ ...n, fields: fieldsToRecord(n.fields) }));
      }
      return result;
    });
  }

  /**
   * Parse an IQL statement into its canonical AST JSON, without executing it.
   *
   * The projection is the Rust core's own (docs/api/IQL.md §AST JSON, pinned
   * by `test_ast_json_projection_shape`): externally tagged enums
   * (`{ Query: { ... } }`), tuple variants as arrays
   * (`{ Relational: ["edad", "Eq", { Int: 28 }] }`), and additive `null`
   * fields (`limit`, `offset`, `as_of_ms`, ...) when absent.
   *
   * Parsing never touches the engine or the graph, so it cannot consume a
   * write or affect durability, and it is safe on a closed client (it does not
   * go through the WASM op-gate, unlike `query()`).
   *
   * @param query - IQL statement to parse.
   * @returns The AST as JSON-compatible data.
   * @throws {DbError} If the statement is invalid. `details.line` and
   * `details.col` carry the 1-based position of the rejected token (FIND-722),
   * and the message is the same positioned text `query()` produces.
   *
   * @example
   * ```ts
   * const ast = db.parse("FROM Person p WHERE edad == 28 FETCH name");
   * console.log((ast.Query as Record<string, unknown>).from_entity); // "Person"
   * ```
   */
  parse(query: string): AstJson {
    return this._wasm("parse", () => this.inner.parse(toWireString(query, "parse: iql")));
  }

  /**
   * Insert a graph node.
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param id - Node ID (number or bigint).
   * @param content - Optional content string.
   * @param vector - Optional embedding vector.
   * @param fields - Optional typed metadata fields.
   * @throws {DbError} If the ID is not a safe integer, or if the instance is closed.
   *
   * @example
   * ```ts
   * db.insertNode(1, "root", [0.1, 0.2], { tag: "important" });
   * ```
   */
  insertNode(
    id: NodeId,
    content?: string,
    vector?: number[],
    fields: Record<string, FlatValue | Value> = {},
  ): void {
    this._assertOpen();
    if (typeof id === "number" && !Number.isSafeInteger(id)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `insertNode: id ${id} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    const normalizedFields = Object.fromEntries(
      Object.entries(fields).map(([k, v]) => [k, normalizeValue(v)]),
    );
    this._wasm("insertNode", () =>
      this.inner.insert_node(
        String(id),
        content == null ? null : toWireString(content, "insertNode: content"),
        vector ? new Float32Array(vector) : null,
        normalizedFields,
      ),
    );
  }

  /**
   * Retrieve a graph node by ID.
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param id - Node ID (number or bigint).
   * @returns The node record if found, or null if it does not exist.
   * @throws {DbError} If the ID is not a safe integer, or if the instance is closed.
   *
   * @example
   * ```ts
   * const node = db.getNode(1);
   * if (node) console.log(node.edges.length, "edges");
   * ```
   */
  getNode(id: NodeId): NodeRecord | null {
    this._assertOpen();
    if (typeof id === "number" && !Number.isSafeInteger(id)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `getNode: id ${id} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    return this._wasm("getNode", () => {
      const raw = this.inner.get_node(String(id));
      if (raw == null) return null;
      // FIND-125: runtime is `JsNodeRecord` (`vantadb/wasm/src/lib.rs:293-325`
      // — tagged `Value` fields, `target` edges, `Hot|Cold` only, string `last_accessed`).
      // Normalize `last_accessed` to number and edge targets to bigint to match `NodeRecord`.
      const node = raw as unknown as NodeRecord;
      // FIND-1024: WASM serializes `fields` as a Map; expose the plain
      // Record the type promises (native already returns one).
      node.fields = fieldsToRecord(node.fields);
      node.last_accessed =
        typeof (node as { last_accessed: unknown }).last_accessed === "string"
          ? Number(node.last_accessed)
          : node.last_accessed;
      // WASM serializes u128 edge targets as strings; expose them as bigint
      // (the SDK contract — see integration.test.ts "graph operations").
      node.edges = node.edges.map((e) => ({
        ...e,
        target: typeof e.target === "string" ? BigInt(e.target) : e.target,
      }));
      return node;
    });
  }

  /**
   * Delete a graph node.
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param id - Node ID (number or bigint).
   * @param reason - Deletion reason (default: "deleted").
   * @throws {DbError} If the ID is not a safe integer, or if the instance is closed.
   *
   * @example
   * ```ts
   * db.deleteNode(1, "no longer needed");
   * ```
   */
  deleteNode(id: NodeId, reason: string = "deleted"): void {
    this._assertOpen();
    if (typeof id === "number" && !Number.isSafeInteger(id)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `deleteNode: id ${id} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    this._wasm("deleteNode", () =>
      this.inner.delete_node(String(id), toWireString(reason, "deleteNode: reason")),
    );
  }

  /**
   * Recover nodes shadow-archived by a summary node (wiki summary lifecycle).
   *
   * Scans the tombstone partition for nodes with a `belonged_to` edge
   * targeting `summaryId`, re-activates them, and returns the recovered
   * records (empty array when none match).
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param summaryId - Summary node ID (number or bigint).
   * @returns The recovered node records.
   * @throws {DbError} If the ID is not a safe integer, or if the instance is closed.
   *
   * @example
   * ```ts
   * const recovered = db.recoverArchivedNodes(42);
   * ```
   */
  recoverArchivedNodes(summaryId: NodeId): NodeRecord[] {
    this._assertOpen();
    if (typeof summaryId === "number" && !Number.isSafeInteger(summaryId)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `recoverArchivedNodes: summaryId ${summaryId} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    return this._wasm("recoverArchivedNodes", () => {
      const raw = this.inner.recover_archived_nodes(String(summaryId)) as unknown as NodeRecord[];
      // WASM serializes u128 edge targets as strings; expose them as bigint
      // (same SDK contract as getNode).
      return raw.map((node) => ({
        ...node,
        fields: fieldsToRecord(node.fields),
        last_accessed:
          typeof (node as { last_accessed: unknown }).last_accessed === "string"
            ? Number(node.last_accessed)
            : node.last_accessed,
        edges: node.edges.map((e) => ({
          ...e,
          target: typeof e.target === "string" ? BigInt(e.target) : e.target,
        })),
      }));
    });
  }

  /**
   * Add a directed edge between two graph nodes.
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param source - Source node ID (number or bigint).
   * @param target - Target node ID (number or bigint).
   * @param label - Edge label (default: "").
   * @param weight - Optional edge weight.
   * @throws {DbError} If an ID is not a safe integer, or if the instance is closed.
   *
   * @example
   * ```ts
   * db.addEdge(1, 2, "knows", 0.8);
   * ```
   */
  addEdge(
    source: NodeId,
    target: NodeId,
    label: string = "",
    weight?: number,
    createdAtMs?: number,
  ): void {
    this._assertOpen();
    if (typeof source === "number" && !Number.isSafeInteger(source)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `addEdge: source id ${source} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    if (typeof target === "number" && !Number.isSafeInteger(target)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `addEdge: target id ${target} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    this._wasm("addEdge", () =>
      this.inner.add_edge(
        String(source),
        String(target),
        toWireString(label, "addEdge: label"),
        weight ?? null,
        createdAtMs != null ? BigInt(createdAtMs) : null,
      ),
    );
  }

  /**
   * Remove all edges between two graph nodes with the given label
   * (both forward and reverse directions).
   *
   * For IDs > 2^53, use bigint — JavaScript Numbers lose integer precision
   * above 2^53.
   *
   * @param source - Source node ID (number or bigint).
   * @param target - Target node ID (number or bigint).
   * @param label - Edge label to remove (default: "").
   * @throws {DbError} If an ID is not a safe integer, or if the instance is closed or a node is missing.
   *
   * @example
   * ```ts
   * db.removeEdge(1, 2, "knows");
   * ```
   */
  removeEdge(source: NodeId, target: NodeId, label: string = ""): void {
    this._assertOpen();
    if (typeof source === "number" && !Number.isSafeInteger(source)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `removeEdge: source id ${source} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    if (typeof target === "number" && !Number.isSafeInteger(target)) {
      throw new DbError(
        "INVALID_ARGUMENT",
        `removeEdge: target id ${target} is not a safe integer — JavaScript numbers lose precision above 2^53. Use bigint for large IDs.`,
      );
    }
    this._wasm("removeEdge", () =>
      this.inner.remove_edge(
        String(source),
        String(target),
        toWireString(label, "removeEdge: label"),
      ),
    );
  }

  /**
   * Perform a breadth-first search (BFS) traversal of the graph.
   *
   * @param roots - Array of root node IDs to start from.
   * @param maxDepth - Maximum traversal depth (default: 10).
   * @returns BFS result with visited nodes and levels.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const result = db.graphBfs([1, 2], 3);
   * console.log(result.visited);
   * ```
   */
  graphBfs(
    roots: NodeId[],
    maxDepth: number = 10,
    direction: "Forward" | "Reverse" | "Both" = "Forward",
  ): GraphBfsResult {
    this._assertOpen();
    return this._wasm(
      "graphBfs",
      () =>
        this.inner.graph_bfs(
          this._rootsToWire(roots),
          maxDepth,
          toWireString(direction, "graphBfs: direction") as typeof direction,
        ) as unknown as GraphBfsResult,
    );
  }

  /**
   * Perform a depth-first search (DFS) traversal of the graph.
   *
   * @param roots - Array of root node IDs to start from.
   * @param maxDepth - Maximum traversal depth (default: 10).
   * @returns DFS result with visited nodes and order.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const result = db.graphDfs([1], 5);
   * ```
   */
  graphDfs(
    roots: NodeId[],
    maxDepth: number = 10,
    direction: "Forward" | "Reverse" | "Both" = "Forward",
  ): GraphDfsResult {
    this._assertOpen();
    return this._wasm(
      "graphDfs",
      () =>
        this.inner.graph_dfs(
          this._rootsToWire(roots),
          maxDepth,
          toWireString(direction, "graphDfs: direction") as typeof direction,
        ) as unknown as GraphDfsResult,
    );
  }

  /**
   * Perform a topological sort on the graph starting from the given roots.
   *
   * @param roots - Array of root node IDs.
   * @returns Topological sort result.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const result = db.graphTopologicalSort([1]);
   * if (result.has_cycle) console.warn("Graph has a cycle!");
   * ```
   */
  graphTopologicalSort(roots: NodeId[]): GraphTopologicalSortResult {
    this._assertOpen();
    return this._wasm(
      "graphTopologicalSort",
      () =>
        this.inner.graph_topological_sort(
          this._rootsToWire(roots),
        ) as unknown as GraphTopologicalSortResult,
    );
  }

  /**
   * Check if the subgraph reachable from the given roots is a DAG (acyclic).
   *
   * @param roots - Array of root node IDs.
   * @returns true if the graph is a DAG (no cycles detected).
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const isDag = db.graphIsDag([1]);
   * ```
   */
  graphIsDag(roots: NodeId[]): boolean {
    this._assertOpen();
    return this._wasm("graphIsDag", () => this.inner.graph_is_dag(this._rootsToWire(roots)));
  }

  /**
   * Breadth-first traversal with optional edge label/time filtering (GRAFO-01).
   *
   * @param roots - Array of root node IDs to start from.
   * @param maxDepth - Maximum traversal depth (default: 10).
   * @param direction - "Forward" | "Reverse" | "Both" (default: "Forward").
   * @param filter - Optional `{labels?: number[], time_range?: [number, number]}`
   *   to follow only matching edges. `null`/`undefined` disables filtering.
   * @returns Visited node ids (same shape as `graphBfs`).
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const result = db.graphFilteredTraversal([1], 5, "Forward", { labels: [42] });
   * ```
   */
  graphFilteredTraversal(
    roots: NodeId[],
    maxDepth: number = 10,
    direction: "Forward" | "Reverse" | "Both" = "Forward",
    filter?: GraphTraversalFilter | null,
  ): GraphBfsResult {
    this._assertOpen();
    return this._wasm(
      "graphFilteredTraversal",
      () =>
        // FIND-125 (graph ×4): the wire is `Vec<u128>` → `bigint[]`
        // (`to_js`, proven by `tests/graph.test.ts` TS-01); the wasm `.d.ts`
        // `string[]` is drifted. Erased casts: zero runtime change.
        this.inner.graph_filtered_traversal(
          this._rootsToWire(roots),
          maxDepth,
          toWireString(direction, "graphFilteredTraversal: direction") as typeof direction,
          // Public input allows `time_range: null`; the wasm binding models
          // absence as `undefined`. Normalize at the boundary.
          filter === null || filter === undefined
            ? null
            : { ...filter, time_range: filter.time_range ?? undefined },
        ) as unknown as GraphBfsResult,
    );
  }

  /**
   * Degree centrality (in/out counts) for the subgraph reachable from the
   * given roots (GRAFO-01).
   *
   * @param roots - Array of root node IDs.
   * @returns Array of `{id, in_degree, out_degree}` entries.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const degrees = db.graphDegree([1]);
   * ```
   */
  graphDegree(roots: NodeId[]): GraphDegreeEntry[] {
    this._assertOpen();
    return this._wasm(
      "graphDegree",
      () => this.inner.graph_degree(this._rootsToWire(roots)) as GraphDegreeEntry[],
    );
  }

  /**
   * Generate a text snippet with highlighting around query terms.
   *
   * @param payload - The source text to generate a snippet from.
   * @param query - The query string to highlight.
   * @param withHighlighting - If true, wrap matching terms in highlighting markers.
   * @returns The generated snippet, or undefined if snippet generation is not available.
   * @throws {DbError} If the instance is closed.
   *
   * @example
   * ```ts
   * const snippet = db.generateSnippet(
   *   "VantaDB is a vector database for AI agents",
   *   "vector database",
   *   true
   * );
   * ```
   */
  generateSnippet(
    payload: string,
    query: string,
    withHighlighting: boolean = false,
  ): string | undefined {
    this._assertOpen();
    return this._wasm(
      "generateSnippet",
      () =>
        this.inner.generate_snippet(
          toWireString(payload, "generateSnippet: payload"),
          toWireString(query, "generateSnippet: query"),
          withHighlighting,
        ) ?? undefined,
    );
  }
}

export { DbError, ERROR_CODES, VantaErrorCode, fromNativeError, wrapWasmError } from "./errors.js";
export {
  isMemoryRecord,
  isSearchHit,
  isNodeRecord,
  isValidValue,
  isMetadata,
  isValidVector,
  validateVector,
} from "./guards.js";
export type {
  AstJson,
  EmbeddingHealth,
  EmbedTextsResult,
  ExportIntegrityVerification,
  ForgetMode,
  ForgetOptions,
  PurgeCertificate,
  SurfaceReport,
  ChainEvidence,
  CertificateIntegrity,
} from "./types.js";
