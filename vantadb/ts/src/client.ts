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

import type {
  ConsolidateOptions,
  ContextAssembleOptions,
  ContextAssembleResult,
  DreamRun,
  MemoryRecallOptions,
  MemoryRecallResult,
  NativeConnectOptions,
  RecalledMemory,
  ReinforceOutcome,
  VacuumReport,
} from "./native.js";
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
  ForgetOptions,
  GetInput,
  GraphDegreeEntry,
  GraphRagResult,
  ImportReport,
  IndexRebuildReport,
  ListInput,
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
  TextIndexAuditReport,
  TextIndexRepairReport,
} from "./types.js";
import type { AbortHandle, GraphEdgeRecord, SearchExplanation } from "../vendor/native/index.js";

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

  // Memory remainder (FIND-1102)
  forget(options: ForgetOptions): Promise<PurgeCertificate | boolean>;
  deleteByFilter(input: DeleteByFilterInput): Promise<bigint>;
  supersede(input: SupersedeInput): Promise<void>;
  searchMulti(request: BatchSearchRequest): Promise<SearchHit[]>;
  similarToKey(input: SimilarToKeyInput): Promise<SearchHit[]>;
  explainSearch(request: SearchRequest): Promise<SearchExplanation>;
  searchVector(input: SearchVectorInput): Promise<{ node_id: string; distance: number }[]>;

  // Graph (basic)
  insertNode(
    id: NodeId,
    content?: string,
    vector?: number[],
    fields?: Record<string, unknown>,
  ): Promise<void>;
  deleteNode(id: NodeId, reason?: string): Promise<void>;
  addEdge(
    source: NodeId,
    target: NodeId,
    label?: string,
    weight?: number,
    createdAtMs?: number,
  ): Promise<void>;
  removeEdge(source: NodeId, target: NodeId, label?: string): Promise<void>;
  graphDegree(roots: NodeId[]): Promise<GraphDegreeEntry[]>;
  graphIsDag(roots: NodeId[]): Promise<boolean>;
  graphragSearch(
    namespace: string,
    query?: string,
    queryVector?: number[],
  ): Promise<GraphRagResult>;

  // System / maintenance
  flush(): Promise<void>;
  compactLayout(): Promise<bigint>;
  compactWal(): Promise<void>;
  purgeExpired(): Promise<bigint>;
  rebuildIndex(): Promise<IndexRebuildReport>;
  reindexHnswFromText(namespace: string, pageSize?: number): Promise<IndexRebuildReport>;
  auditTextIndex(namespace?: string): Promise<TextIndexAuditReport>;
  auditTextIndexDeep(namespace?: string): Promise<TextIndexAuditReport>;
  repairTextIndex(): Promise<TextIndexRepairReport>;
  exportAll(path: string): Promise<ExportReport>;
  exportNamespace(path: string, namespace: string, filter?: FilterSpec): Promise<ExportReport>;
  importFile(path: string): Promise<ImportReport>;
  verifyExportIntegrity(path: string): Promise<ExportIntegrityVerification>;
  embedTexts(texts: string[]): Promise<EmbedTextsResult>;
  embeddingHealth(): Promise<EmbeddingHealth>;

  // Native-only (rejected on WASM)
  vacuum(): Promise<VacuumReport>;
  reopen(path?: string): Promise<void>;
  versions(namespace: string, key: string): Promise<MemoryRecord[]>;
  listRecordVersions(namespace: string, key: string): Promise<MemoryRecord[]>;
  getVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null>;
  getRecordAtVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null>;
  findNodesByLabel(label: string): Promise<string[]>;
  getEdges(nodeId: NodeId): Promise<GraphEdgeRecord[]>;
  graphShortestPath(
    source: NodeId,
    target: NodeId,
    maxDepth?: number,
    direction?: string,
  ): Promise<string[]>;
  searchWithMethod(request: SearchRequest, method?: string | null): Promise<SearchHit[]>;
  metricsPrometheus(): Promise<string>;
  memoryRecall(options: MemoryRecallOptions): Promise<MemoryRecallResult | null>;
  contextAssemble(
    options: ContextAssembleOptions,
    abort?: AbortHandle,
  ): Promise<ContextAssembleResult>;
  memoryConsolidate(options: ConsolidateOptions): Promise<DreamRun>;
  memoryReinforce(hit: RecalledMemory, outcome: ReinforceOutcome): Promise<MemoryRecord>;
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

  // ── Memory remainder (common surface, FIND-1102) ─────────────────────

  async forget(options: ForgetOptions): Promise<PurgeCertificate | boolean> {
    return this._native ? this._native.forget(options) : this._wasm!.forget(options);
  }

  async deleteByFilter(input: DeleteByFilterInput): Promise<bigint> {
    return this._native ? this._native.deleteByFilter(input) : this._wasm!.deleteByFilter(input);
  }

  async supersede(input: SupersedeInput): Promise<void> {
    return this._native ? this._native.supersede(input) : this._wasm!.supersede(input);
  }

  async searchMulti(request: BatchSearchRequest): Promise<SearchHit[]> {
    return this._native ? this._native.searchMulti(request) : this._wasm!.searchMulti(request);
  }

  async similarToKey(input: SimilarToKeyInput): Promise<SearchHit[]> {
    return this._native ? this._native.similarToKey(input) : this._wasm!.similarToKey(input);
  }

  /**
   * Explain a search. The WASM binding reports `Record<string, unknown>`;
   * the facade declares the typed native shape and casts the WASM value.
   */
  async explainSearch(request: SearchRequest): Promise<SearchExplanation> {
    return this._native
      ? this._native.explainSearch(request)
      : (this._wasm!.explainSearch(request) as unknown as SearchExplanation);
  }

  async searchVector(input: SearchVectorInput): Promise<{ node_id: string; distance: number }[]> {
    return this._native ? this._native.searchVector(input) : this._wasm!.searchVector(input);
  }

  // ── Graph (basic common surface) ─────────────────────────────────────
  // `graphBfs`/`graphDfs`/`graphFilteredTraversal`/`graphTopologicalSort`
  // and `getNode` are NOT here: their return shapes diverge between
  // backends (native ids-only / GraphNodeRecord vs WASM rich results).
  // They stay on the escape hatches (`db.wasm` / `db.native`).

  async insertNode(
    id: NodeId,
    content?: string,
    vector?: number[],
    fields?: Record<string, unknown>,
  ): Promise<void> {
    return this._native
      ? this._native.insertNode(id, content, vector, fields)
      : this._wasm!.insertNode(id, content, vector, fields as never);
  }

  async deleteNode(id: NodeId, reason: string = "deleted"): Promise<void> {
    return this._native ? this._native.deleteNode(id, reason) : this._wasm!.deleteNode(id, reason);
  }

  async addEdge(
    source: NodeId,
    target: NodeId,
    label: string = "",
    weight?: number,
    createdAtMs?: number,
  ): Promise<void> {
    return this._native
      ? this._native.addEdge(source, target, label, weight, createdAtMs)
      : this._wasm!.addEdge(source, target, label, weight, createdAtMs);
  }

  async removeEdge(source: NodeId, target: NodeId, label: string = ""): Promise<void> {
    return this._native
      ? this._native.removeEdge(source, target, label)
      : this._wasm!.removeEdge(source, target, label);
  }

  async graphDegree(roots: NodeId[]): Promise<GraphDegreeEntry[]> {
    return this._native ? this._native.graphDegree(roots) : this._wasm!.graphDegree(roots);
  }

  async graphIsDag(roots: NodeId[]): Promise<boolean> {
    return this._native ? this._native.graphIsDag(roots) : this._wasm!.graphIsDag(roots);
  }

  async graphragSearch(
    namespace: string,
    query?: string,
    queryVector?: number[],
  ): Promise<GraphRagResult> {
    return this._native
      ? this._native.graphragSearch(namespace, query, queryVector)
      : this._wasm!.graphragSearch(namespace, query, queryVector);
  }

  // ── System / maintenance (common surface) ────────────────────────────

  async flush(): Promise<void> {
    return this._native ? this._native.flush() : this._wasm!.flush();
  }

  async compactLayout(): Promise<bigint> {
    return this._native ? this._native.compactLayout() : this._wasm!.compactLayout();
  }

  async compactWal(): Promise<void> {
    return this._native ? this._native.compactWal() : this._wasm!.compactWal();
  }

  async purgeExpired(): Promise<bigint> {
    return this._native ? this._native.purgeExpired() : this._wasm!.purgeExpired();
  }

  /** The WASM binding reports `unknown`; the facade declares the typed shape. */
  async rebuildIndex(): Promise<IndexRebuildReport> {
    return this._native
      ? this._native.rebuildIndex()
      : (this._wasm!.rebuildIndex() as unknown as IndexRebuildReport);
  }

  async reindexHnswFromText(namespace: string, pageSize?: number): Promise<IndexRebuildReport> {
    return this._native
      ? this._native.reindexHnswFromText(namespace, pageSize)
      : (this._wasm!.reindexHnswFromText(namespace, pageSize) as unknown as IndexRebuildReport);
  }

  async auditTextIndex(namespace?: string): Promise<TextIndexAuditReport> {
    return this._native
      ? this._native.auditTextIndex(namespace)
      : (this._wasm!.auditTextIndex(namespace) as unknown as TextIndexAuditReport);
  }

  async auditTextIndexDeep(namespace?: string): Promise<TextIndexAuditReport> {
    return this._native
      ? this._native.auditTextIndexDeep(namespace)
      : (this._wasm!.auditTextIndexDeep(namespace) as unknown as TextIndexAuditReport);
  }

  async repairTextIndex(): Promise<TextIndexRepairReport> {
    return this._native
      ? this._native.repairTextIndex()
      : (this._wasm!.repairTextIndex() as unknown as TextIndexRepairReport);
  }

  async exportAll(path: string): Promise<ExportReport> {
    return this._native ? this._native.exportAll(path) : this._wasm!.exportAll(path);
  }

  async exportNamespace(
    path: string,
    namespace: string,
    filter?: FilterSpec,
  ): Promise<ExportReport> {
    return this._native
      ? this._native.exportNamespace(path, namespace, filter)
      : this._wasm!.exportNamespace(path, namespace, filter);
  }

  async importFile(path: string): Promise<ImportReport> {
    return this._native ? this._native.importFile(path) : this._wasm!.importFile(path);
  }

  async verifyExportIntegrity(path: string): Promise<ExportIntegrityVerification> {
    return this._native
      ? this._native.verifyExportIntegrity(path)
      : this._wasm!.verifyExportIntegrity(path);
  }

  async embedTexts(texts: string[]): Promise<EmbedTextsResult> {
    return this._native ? this._native.embedTexts(texts) : this._wasm!.embedTexts(texts);
  }

  async embeddingHealth(): Promise<EmbeddingHealth> {
    return this._native ? this._native.embeddingHealth() : this._wasm!.embeddingHealth();
  }

  // ── Native-only surface (rejects on WASM) ────────────────────────────

  private _requireNative(method: string): NativeRuntime {
    if (!this._native) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        `${method}: native backend only (this Client runs WASM). Use db.native via Client.open({ backend: "native" }) or stay on the WASM surface.`,
      );
    }
    return this._native;
  }

  async vacuum(): Promise<VacuumReport> {
    return this._requireNative("vacuum").vacuum();
  }

  async reopen(path?: string): Promise<void> {
    return this._requireNative("reopen").reopen(path);
  }

  async versions(namespace: string, key: string): Promise<MemoryRecord[]> {
    return this._requireNative("versions").versions(namespace, key);
  }

  async listRecordVersions(namespace: string, key: string): Promise<MemoryRecord[]> {
    return this._requireNative("listRecordVersions").listRecordVersions(namespace, key);
  }

  async getVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null> {
    return this._requireNative("getVersion").getVersion(namespace, key, version);
  }

  async getRecordAtVersion(
    namespace: string,
    key: string,
    version: number,
  ): Promise<MemoryRecord | null> {
    return this._requireNative("getRecordAtVersion").getRecordAtVersion(namespace, key, version);
  }

  async findNodesByLabel(label: string): Promise<string[]> {
    return this._requireNative("findNodesByLabel").findNodesByLabel(label);
  }

  async getEdges(nodeId: NodeId): Promise<GraphEdgeRecord[]> {
    return this._requireNative("getEdges").getEdges(nodeId);
  }

  async graphShortestPath(
    source: NodeId,
    target: NodeId,
    maxDepth?: number,
    direction?: string,
  ): Promise<string[]> {
    return this._requireNative("graphShortestPath").graphShortestPath(
      source,
      target,
      maxDepth,
      direction,
    );
  }

  async searchWithMethod(request: SearchRequest, method?: string | null): Promise<SearchHit[]> {
    return this._requireNative("searchWithMethod").searchWithMethod(request, method);
  }

  async metricsPrometheus(): Promise<string> {
    return this._requireNative("metricsPrometheus").metricsPrometheus();
  }

  async memoryRecall(options: MemoryRecallOptions): Promise<MemoryRecallResult | null> {
    return this._requireNative("memoryRecall").memoryRecall(options);
  }

  async contextAssemble(
    options: ContextAssembleOptions,
    abort?: AbortHandle,
  ): Promise<ContextAssembleResult> {
    return this._requireNative("contextAssemble").contextAssemble(options, abort);
  }

  async memoryConsolidate(options: ConsolidateOptions): Promise<DreamRun> {
    return this._requireNative("memoryConsolidate").memoryConsolidate(options);
  }

  async memoryReinforce(hit: RecalledMemory, outcome: ReinforceOutcome): Promise<MemoryRecord> {
    return this._requireNative("memoryReinforce").memoryReinforce(hit, outcome);
  }

  // ── WASM-only surface (rejects on native) ────────────────────────────

  private _requireWasm(method: string): WasmClient {
    if (!this._wasm) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        `${method}: WASM backend only (this Client runs native). Use db.wasm via Client.open({ backend: "wasm" }) or stay on the common surface.`,
      );
    }
    return this._wasm;
  }

  async operationalMetrics(): Promise<OperationalMetrics> {
    return this._requireWasm("operationalMetrics").operationalMetrics();
  }

  async generateSnippet(
    payload: string,
    query: string,
    withHighlighting: boolean = false,
  ): Promise<string | undefined> {
    return this._requireWasm("generateSnippet").generateSnippet(payload, query, withHighlighting);
  }

  async parse(query: string): Promise<AstJson> {
    return this._requireWasm("parse").parse(query);
  }

  async recoverArchivedNodes(summaryId: NodeId): Promise<NodeRecord[]> {
    return this._requireWasm("recoverArchivedNodes").recoverArchivedNodes(summaryId);
  }
}
