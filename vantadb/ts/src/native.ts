import { DbError, ERROR_CODES, fromNativeError } from "./errors.js";
import { _mapRecord, buildSearchRequestBase } from "./guards.js";
import { toFilterItems } from "./metadata.js";

import type {
  BatchSearchRequest,
  Capabilities,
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
  GraphRagResult,
  ImportReport,
  IndexRebuildReport,
  ListInput,
  MemoryInput,
  MemoryListPage,
  MemoryRecord,
  MetadataInput,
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

import type {
  AbortHandle,
  DegreeEntry,
  FilterItem as NativeFilterItem,
  GraphEdgeRecord,
  GraphFilterOptions,
  GraphNodeInput,
  GraphNodeRecord,
  MemoryRecord as NativeMemoryRecord,
  RebuildReport,
  SearchExplanation,
  SearchRequest as NativeSearchRequest,
} from "../vendor/native/index.js";

/** Same batch ceiling the MCP `embed_texts` tool enforces (FIND-326). */
const MAX_EMBED_BATCH = 128;

/**
 * Validate the EMB-13 envelope before handing it to the caller: a binding that
 * returns some other shape must fail here, not produce `undefined.dim` three
 * frames later (review M4).
 */
function assertEmbeddingEnvelope(out: unknown, method: string): unknown {
  const envelope = out as Partial<EmbedTextsResult> | null;
  if (!envelope || !Array.isArray(envelope.embeddings)) {
    throw new DbError(
      ERROR_CODES.NOT_SUPPORTED,
      `${method}: the native binding returned no EMB-13 envelope ({embeddings, model, dim, fallback})`,
    );
  }
  return envelope;
}

/**
 * Options accepted by `NativeVantaDB.connect()`.
 *
 * Mirrors the subset of `VantaConfig` that matters for the native backend:
 * `read_only` opens the database without write access, `memory_limit` caps the
 * engine memory budget (bytes), and `reserve_bytes` sets the pre-reserved
 * size of ONE LSM segment (a store owns 4, so the store reserves
 * `4 * reserve_bytes` up front; default 1 MiB per segment). The reserve is
 * clamped so it never exceeds `memory_limit`.
 */
export interface NativeConnectOptions {
  read_only?: boolean;
  memory_limit?: number;
  reserve_bytes?: number;
}

/**
 * Report returned by `NativeVantaDB.vacuum()` (EGO-14). Mirrors the napi
 * `VacuumReport` wire shape (`vantadb/native/index.d.ts`, built explicitly
 * because the core `VacuumReport` does not derive `Serialize`).
 *
 * Note: `delete()` already detaches the node from HNSW, so `removed_nodes`
 * is usually 0 — vacuum reaps orphaned tombstones (crash windows), not
 * every deleted record.
 */
export interface VacuumReport {
  scanned_nodes: number;
  removed_nodes: number;
  reclaimed_bytes: number;
  duration_ms: number;
  success: boolean;
}

// ── Cognitive layer (FIND-1092) ─────────────────────────────────────────
// Typed wrappers over the native `VantaCognitiveAPI` facade. The wire shapes
// mirror `vanta-memory`: `AutoRecallParams`/`RecallResult`
// (`core/hooks/auto_recall.rs`), `ChatMessage`/`AssembleOutput`
// (`context_engine/`), `DreamRun` (`core/dream/mod.rs`) and `ReinforceOutcome`.

/** Cross-session reach of the L1 recall pool (D22). */
export type RecallScope = "session" | "agent" | "team";

/** Search strategy executed (after resource degradation). */
export type RecallMode = "keyword" | "embedding" | "hybrid";

/** One recalled L1 memory with its keyword-overlap score. */
export interface RecalledMemory {
  content: string;
  score: number;
  /** Serialized `MemoryType` tag (`persona`, `episodic`, ...). */
  type: string;
  /** Source namespace the memory was read from (VER-04 audit). */
  source_namespace?: string;
  /** Source record key inside `source_namespace` (VER-04 audit). */
  source_key?: string;
}

/** Governance summary of one recall pass (VER-04): fed vs denied namespaces. */
export interface RecallGovernance {
  sources: string[];
  denied: string[];
}

/** Options of `NativeVantaDB.memoryRecall` (`AutoRecallParams` + config subset). */
export interface MemoryRecallOptions {
  /** Text of the turn to recall against. */
  user_text: string;
  /** Session whose L1 records seed the pool. */
  session_key: string;
  scope?: RecallScope;
  max_results?: number;
  min_overlap?: number;
  team_id?: string;
  agent_id?: string;
  /** Namespace prefixes allowed to feed the injection (empty = all). */
  allow_prefixes?: string[];
  /** Opt into the composite re-rank (S8/FIND-320). */
  trust_aware?: boolean;
  /** Epoch ms (default: wall clock); only feeds the opt-in path. */
  now_ms?: number;
}

/** Result of one auto-recall pass; `null` means "nothing to inject". */
export interface MemoryRecallResult {
  /** L1 context to prepend to the user prompt. */
  prepend_context: string | null;
  /** Stable context to append to the system prompt (cacheable). */
  append_system_context: string | null;
  recalled_memories: RecalledMemory[];
  persona: string | null;
  effective_mode: RecallMode;
  governance: RecallGovernance;
}

/** Role of a chat message (`ChatRole` wire enum). */
export type ChatRole = "system" | "user" | "assistant" | "tool_call" | "tool_result";

/** One message of a chat history (`ChatMessage`). */
export interface ChatMessage {
  role: ChatRole;
  content: string;
  /** Optional wire id (e.g. a tool-call id) for the offload cursor. */
  id?: string;
}

/** Aggressiveness of the last compaction pass (native `Debug` name of `CompactionMode`). */
export type CompactionMode = "None" | "Mild" | "Aggressive" | "Emergency";

/** Options of `NativeVantaDB.contextAssemble` (pure function, no engine state). */
export interface ContextAssembleOptions {
  messages: ChatMessage[];
  /** Positive token budget for the compacted history. */
  token_budget: number;
  /** Leading messages never compacted. */
  protected_prefix?: number;
  /** Compaction ratio override (> 0). */
  compaction_ratio?: number;
  /** Minimum messages kept. */
  min_keep?: number;
}

/** Result of one compaction pass. */
export interface ContextAssembleResult {
  messages: ChatMessage[];
  report: {
    mode: CompactionMode;
    msgs_conserved: number;
    msgs_before: number;
    tokens_before: number;
    tokens_after: number;
  };
  /** True iff the aggressive pass ran (feed back with `apply_boundary`). */
  has_boundary: boolean;
}

/** Options of `NativeVantaDB.memoryConsolidate` (dream primitives). */
export interface ConsolidateOptions {
  session_id: string;
  /** Epoch ms of the run. */
  now_ms: number;
  /** Last activity of the session (default: `now_ms`). */
  last_active_at_ms?: number;
  /** Idle threshold before consolidating. */
  idle_threshold_ms?: number;
}

/** Provenance of a resolved contradiction. */
export interface ContradictionProvenance {
  [key: string]: unknown;
}

/** One LLM-free consolidation run (`DreamRun`). */
export interface DreamRun {
  run_id: string;
  session_id: string;
  started_at_ms: number;
  ended_at_ms: number;
  inputs_scanned: number;
  input_ids: string[];
  merged_ids: string[];
  contradicted_ids: ContradictionProvenance[];
  normalized_count: number;
  runner_label: string;
  /** Consolidated records written to `dream/<session>/<run_id>`. */
  consolidated: MemoryRecord[];
}

/** Wire names of `ReinforceOutcome` (unknown tokens are rejected). */
export type ReinforceOutcome = "used" | "corrected" | "unused";

/**
 * Interface representing the complete contractual surface of the native VantaDB
 * client (`NativeVantaDB`). Ensures parity between the TypeScript SDK wrapper
 * and the underlying `vantadb-node` engine (FIND-359).
 */
export interface NativeClientBinding {
  close(): Promise<void>;
  flush(): Promise<void>;
  capabilities(): Promise<Capabilities>;
  put(input: MemoryInput): Promise<MemoryRecord>;
  putBatch(inputs: MemoryInput[]): Promise<MemoryRecord[]>;
  get(input: GetInput): Promise<MemoryRecord | null>;
  delete(input: DeleteInput): Promise<boolean>;
  forget(options: ForgetOptions): Promise<PurgeCertificate | boolean>;
  listNamespaces(): Promise<string[]>;
  list(input: ListInput): Promise<MemoryListPage>;
  scan(input: ScanInput): Promise<MemoryListPage>;
  search(request: SearchRequest): Promise<SearchHit[]>;
  query(iql: string, abort?: AbortHandle | undefined | null): Promise<QueryResult>;
  graphragSearch(
    namespace: string,
    query?: string,
    queryVector?: number[],
    abort?: AbortHandle | undefined | null,
  ): Promise<GraphRagResult>;
  vacuum(): Promise<VacuumReport>;
  reopen(path?: string): Promise<void>;

  // Export / import / text index (FIND-1094)
  exportAll(path: string): Promise<ExportReport>;
  exportNamespace(path: string, namespace: string, filter?: FilterSpec): Promise<ExportReport>;
  importRecords(records: MemoryRecord[]): Promise<ImportReport>;
  importFile(path: string): Promise<ImportReport>;
  reindexHnswFromText(namespace: string, pageSize?: number): Promise<IndexRebuildReport>;
  auditTextIndex(namespace?: string): Promise<TextIndexAuditReport>;
  auditTextIndexDeep(namespace?: string): Promise<TextIndexAuditReport>;
  repairTextIndex(): Promise<TextIndexRepairReport>;

  // Cognitive layer (FIND-1092)
  memoryRecall(options: MemoryRecallOptions): Promise<MemoryRecallResult | null>;
  contextAssemble(
    options: ContextAssembleOptions,
    abort?: AbortHandle | undefined | null,
  ): Promise<ContextAssembleResult>;
  memoryConsolidate(options: ConsolidateOptions): Promise<DreamRun>;
  memoryReinforce(hit: RecalledMemory, outcome: ReinforceOutcome): Promise<MemoryRecord>;

  // Versions (FIND-359)
  versions(namespace: string, key: string): Promise<MemoryRecord[]>;
  listRecordVersions(namespace: string, key: string): Promise<MemoryRecord[]>;
  getVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null>;
  getRecordAtVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null>;

  // Graph operations & traversals (FIND-359)
  insertNode(
    idOrInput: string | number | bigint | GraphNodeInput,
    content?: string,
    vector?: number[],
    fields?: Record<string, unknown>,
  ): Promise<void>;
  getNode(id: string | number | bigint): Promise<GraphNodeRecord | null>;
  deleteNode(id: string | number | bigint, reason?: string): Promise<void>;
  addEdge(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    label: string,
    weight?: number | null,
    createdAtMs?: number | null,
  ): Promise<void>;
  removeEdge(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    label: string,
  ): Promise<void>;
  getEdges(nodeId: string | number | bigint): Promise<GraphEdgeRecord[]>;
  findNodesByLabel(label: string): Promise<string[]>;
  graphBfs(
    roots: (string | number | bigint)[],
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both" | string,
  ): Promise<string[]>;
  graphDfs(
    roots: (string | number | bigint)[],
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both" | string,
  ): Promise<string[]>;
  graphTopologicalSort(roots: (string | number | bigint)[]): Promise<string[]>;
  graphIsDag(roots: (string | number | bigint)[]): Promise<boolean>;
  graphFilteredTraversal(
    roots: (string | number | bigint)[],
    maxDepth: number,
    direction: "Forward" | "Reverse" | "Both" | string,
    filter?: GraphFilterOptions | null,
  ): Promise<string[]>;
  graphDegree(roots: (string | number | bigint)[]): Promise<DegreeEntry[]>;
  graphShortestPath(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    maxDepth?: number,
    direction?: "Forward" | "Reverse" | "Both" | string,
  ): Promise<string[]>;

  // Advanced memory and search operations (FIND-359)
  supersede(
    namespaceOrInput: string | SupersedeInput,
    oldKey?: string,
    newKey?: string,
  ): Promise<void>;
  explainSearch(request: SearchRequest): Promise<SearchExplanation>;
  similarToKey(
    inputOrNamespace: SimilarToKeyInput | string,
    key?: string,
    topK?: number,
  ): Promise<SearchHit[]>;
  searchMulti(
    namespacesOrRequest: string[] | BatchSearchRequest,
    request?: SearchRequest,
  ): Promise<SearchHit[]>;
  searchWithMethod(request: SearchRequest, method?: string | null): Promise<SearchHit[]>;
  searchVector(input: SearchVectorInput): Promise<{ node_id: string; distance: number }[]>;
  deleteByFilter(
    inputOrNamespace: DeleteByFilterInput | string,
    filter?: FilterSpec,
  ): Promise<bigint>;
  count(inputOrNamespace?: CountInput | string, filters?: FilterSpec | null): Promise<bigint>;

  // Maintenance & Metrics (FIND-359)
  compactLayout(): Promise<bigint>;
  compactWal(): Promise<void>;
  purgeExpired(): Promise<bigint>;
  rebuildIndex(): Promise<RebuildReport>;
  metricsPrometheus(): Promise<string>;
}

/**
 * Wrap an error thrown by the native binding in a uniform `DbError`, the
 * same way `wrapWasmError` does for the WASM backend. Errors that already are
 * `DbError` pass through untouched.
 *
 * `vantadb-node` prefixes engine errors with the canonical stable code
 * (`"VANTADB_NOT_FOUND: Node not found: 7"`, ERR-TS-01); when the prefix is
 * present and belongs to the 10-code contract it becomes `err.code` and is
 * stripped from the human message. Otherwise we fall back to the same
 * message-prefix classifier the WASM path uses — there is no separate
 * `NATIVE_ERROR` code.
 */
export function wrapNativeError(e: unknown, context: string): DbError {
  return fromNativeError(e, context);
}

/**
 * Convert caller-provided metadata (plain values or tagged) to the strict
 * tagged form expected by the native binding (`VantaMetadata` in vantadb-node).
 * Accepts `MetadataInput` where values can be plain JS primitives
 * (string, number, boolean, null) or already-tagged `Value`.
 * The native binding uses `'Null'` string literal for null values.
 */
function normalizeMetadataForNative(
  input: MetadataInput | undefined,
): import("../vendor/native/index.js").VantaMetadata | undefined {
  if (input === undefined) return undefined;
  const out: import("../vendor/native/index.js").VantaMetadata = {};
  for (const [k, v] of Object.entries(input)) {
    if (v === null) {
      out[k] = "Null";
    } else if (v instanceof Date) {
      // WIRE-03 (review R1): `MetadataInput` accepts `Date` (py↔js parity with
      // `datetime`); normalize to the tagged DateTime wire form.
      if (Number.isNaN(v.getTime())) {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          `normalizeMetadataForNative: invalid Date for key "${k}"`,
        );
      }
      out[k] = { DateTime: v.toISOString() };
    } else if (typeof v === "string") {
      out[k] = { String: v };
    } else if (typeof v === "number") {
      // Detect integer vs float
      if (Number.isInteger(v)) out[k] = { Int: v };
      else out[k] = { Float: v };
    } else if (typeof v === "boolean") {
      out[k] = { Bool: v };
    } else if (typeof v === "object" && v !== null) {
      // Assume already a tagged Value (e.g., { String: "..." })
      // Check if it matches native VantaValue variants
      const vv = v as Record<string, unknown>;
      if ("String" in vv && typeof vv.String === "string") out[k] = { String: vv.String };
      else if ("Int" in vv && typeof vv.Int === "number") out[k] = { Int: vv.Int };
      else if ("Float" in vv && typeof vv.Float === "number") out[k] = { Float: vv.Float };
      else if ("Bool" in vv && typeof vv.Bool === "boolean") out[k] = { Bool: vv.Bool };
      else if ("DateTime" in vv && typeof vv.DateTime === "string")
        out[k] = { DateTime: vv.DateTime };
      else if ("ListString" in vv && Array.isArray(vv.ListString))
        out[k] = { ListString: vv.ListString };
      else if ("ListInt" in vv && Array.isArray(vv.ListInt)) out[k] = { ListInt: vv.ListInt };
      else if ("ListFloat" in vv && Array.isArray(vv.ListFloat))
        out[k] = { ListFloat: vv.ListFloat };
      else if ("ListBool" in vv && Array.isArray(vv.ListBool)) out[k] = { ListBool: vv.ListBool };
      else if ("ListDateTime" in vv && Array.isArray(vv.ListDateTime))
        out[k] = { ListDateTime: vv.ListDateTime };
      else if ("Null" in vv) out[k] = "Null";
      else {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          `normalizeMetadataForNative: unrecognized tagged value for key "${k}"`,
        );
      }
    } else {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        `normalizeMetadataForNative: unsupported value type for key "${k}": ${typeof v}`,
      );
    }
  }
  return out;
}

/**
 * Node.js native backend for VantaDB, powered by the `vantadb-node` napi-rs
 * binding. This is the **additional** backend to the browser WASM wrapper
 * (`vantadb.ts`): it provides real filesystem persistence (fjall/WAL/fsync)
 * which WASM cannot.
 *
 * API notes (isomorphic with `Client` in `vantadb.ts`):
 * - Same method names, input shapes and output shapes for the exposed subset
 *   (connect/close/flush/capabilities/put/putBatch/get/delete/list/
 *   listNamespaces/search).
 * - Methods are **async**: the native engine runs on background threads
 *   (`spawn_blocking`), so the JS thread is never blocked.
 * - `connect` is an async factory; the WASM wrapper's sync `connect` has no
 *   native equivalent.
 *
 * Platform fallback: the native `.node` binary is platform-specific. If it is
 * not present for the current platform (e.g. a browser bundle), calling any
 * method throws a `DbError` with a canonical `VANTADB_*` code and a clear
 * message — browsers should use the WASM wrapper (`vantadb.ts`) instead.
 */
export class NativeVantaDB implements NativeClientBinding {
  private inner: import("../vendor/native/index.js").VantaDb;
  private _closed: boolean = false;

  private constructor(inner: import("../vendor/native/index.js").VantaDb) {
    this.inner = inner;
  }

  // async + await so that ASYNC rejections of the inner promise are caught
  // and wrapped too — a bare try/catch around a returned promise only sees
  // synchronous throws (TS-02).
  private async _native<T>(method: string, fn: () => Promise<T> | T): Promise<T> {
    try {
      return await fn();
    } catch (e) {
      throw wrapNativeError(e, method);
    }
  }

  /**
   * Connect to a VantaDB database.
   *
   * Unlike the WASM wrapper, `path` defaults to `":memory:"` (in-memory engine)
   * and any real filesystem path opens a **persistent** database (fjall backend
   * with WAL/fsync) — the key differential vs WASM.
   *
   * @param path - Filesystem path for persistent storage, or `":memory:"` for
   *   in-memory. Defaults to `":memory:"`.
   * @param options - Optional `{ read_only?, memory_limit?, reserve_bytes? }`.
   * @returns A new NativeVantaDB instance.
   * @throws {DbError} If the native binding is unavailable for this platform
   *   or the engine fails to open.
   */
  static async connect(
    path: string = ":memory:",
    options?: NativeConnectOptions,
  ): Promise<NativeVantaDB> {
    try {
      const { VantaDb } = await import("../vendor/native/index.js");
      const inner = await VantaDb.connect(path, options ?? undefined);
      return new NativeVantaDB(inner);
    } catch (e) {
      throw wrapNativeError(
        e,
        "connect (is the native binding built? run `npm run vendor:native` in vantadb-ts)",
      );
    }
  }

  private _assertOpen(): void {
    if (this._closed) {
      throw new DbError(ERROR_CODES.CLOSED, "NativeVantaDB instance is closed");
    }
  }

  private ensureOpen(): void {
    this._assertOpen();
  }

  /**
   * Resolve an OPTIONAL primitive on the Node addon (FIND-326): the addon does
   * not expose every method yet, and a missing one must fail loudly instead of
   * returning a fabricated result. Returns `null` when it is not exposed.
   */
  private _optionalNode<A extends unknown[], R>(
    name: string,
  ): ((...args: A) => Promise<R> | R) | null {
    const candidate = (this.inner as unknown as Record<string, unknown>)[name];
    return typeof candidate === "function"
      ? (candidate as (...args: A) => Promise<R> | R).bind(this.inner)
      : null;
  }

  /**
   * Verify a JSONL export against its `<path>.manifest.json` sidecar
   * (MEMG-15, FIND-310/FIND-1093), through the vendored native binding's
   * `verify_export_integrity`.
   *
   * `no_manifest` is a status, never an invented `ok`.
   *
   * @param path - Path to the JSONL export file.
   * @throws {DbError} If the instance is closed or the engine fails.
   */
  async verifyExportIntegrity(path: string): Promise<ExportIntegrityVerification> {
    this._assertOpen();
    return this._native("verifyExportIntegrity", async () => {
      const out = await this.inner.verifyExportIntegrity(path);
      const report = out as Partial<ExportIntegrityVerification> | null;
      if (!report || typeof report.status !== "string") {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "verifyExportIntegrity: the native binding returned no verification report ({status})",
        );
      }
      return report as ExportIntegrityVerification;
    });
  }

  /**
   * Embed a batch of texts with the active provider (FIND-326/FIND-1093).
   *
   * Forwards to the vendored native binding's `embed_texts`, which returns the
   * EMB-13 envelope `{embeddings, model, dim, dimensions, count, fallback,
   * warning?}` (same contract as the MCP tool and the Python SDK). Embeddings
   * are never fabricated: without a compiled provider the call fails with the
   * rebuild hint.
   *
   * @param texts - Batch of 1-128 non-empty strings.
   * @throws {DbError} `VANTADB_VALIDATION_ERROR` for a bad batch, or the
   *   provider error (never a silent dummy vector).
   */
  async embedTexts(texts: string[]): Promise<EmbedTextsResult> {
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
    });
    return this._native("embedTexts", async () => {
      const out = await this.inner.embedTexts(texts);
      return assertEmbeddingEnvelope(out, "embedTexts") as EmbedTextsResult;
    });
  }

  /**
   * Probe the embedding setup (DEF-08) through `vantadb-node`'s
   * `embedding_health` (FIND-326). Fails closed with `VANTADB_NOT_SUPPORTED`
   * while the addon does not expose the probe.
   */
  async embeddingHealth(): Promise<EmbeddingHealth> {
    this._assertOpen();
    const impl = this._optionalNode<[], unknown>("embedding_health");
    if (impl == null) {
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "embeddingHealth: vantadb-node does not expose `embedding_health()` yet (EGO-07 / FIND-326); " +
          "it must forward `vantadb::embedding_health`.",
      );
    }
    return this._native("embeddingHealth", async () => {
      const out = await impl();
      if (
        out == null ||
        typeof out !== "object" ||
        typeof (out as EmbeddingHealth).provider !== "string"
      ) {
        throw new DbError(
          ERROR_CODES.NOT_SUPPORTED,
          "embeddingHealth: the native probe returned no {provider} envelope",
        );
      }
      return out as EmbeddingHealth;
    });
  }

  /**
   * Close the database. Pending writes are flushed first. Awaits the native
   * `close()`, which sets the durability barrier: new operations are rejected
   * and every in-flight operation (including fire-and-forget `put`s whose
   * background task had not yet run) is drained before the engine is flushed.
   * Safe to call multiple times (no-op on subsequent calls).
   */
  async close(): Promise<void> {
    if (this._closed) return;
    try {
      await this.inner.close();
    } catch (e) {
      throw wrapNativeError(e, "close");
    } finally {
      this._closed = true;
    }
  }

  /** Flush the WAL and memory-mapped files to disk. */
  async flush(): Promise<void> {
    this._assertOpen();
    await this._native("flush", () => this.inner.flush());
  }

  /** Get the capabilities of the native engine. */
  async capabilities(): Promise<Capabilities> {
    this._assertOpen();
    return this._native("capabilities", () => {
      const raw = this.inner.capabilities();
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
   */
  async put(input: MemoryInput): Promise<MemoryRecord> {
    this._assertOpen();
    return this._native("put", async () => {
      const wire = {
        namespace: input.namespace,
        key: input.key,
        payload: input.payload,
        vector: input.vector,
        ttl_ms: input.ttl_ms,
        // WIRE-03: forward sparse vectors (previously dropped silently on the
        // native path). Erased cast: `Record<number, number>` public shape vs
        // the node `.d.ts` string-key wire — zero runtime change.
        sparse_vector:
          (input.sparse_vector as unknown as Record<string, number> | null | undefined) ??
          undefined,
        metadata:
          input.metadata !== undefined ? normalizeMetadataForNative(input.metadata) : undefined,
      };
      return _mapRecord(await this.inner.put(wire));
    });
  }

  /**
   * Store multiple memory records in a single batch operation.
   *
   * @param inputs - Array of memory records to store.
   * @returns Array of stored records in the same order as the input.
   */
  async putBatch(inputs: MemoryInput[]): Promise<MemoryRecord[]> {
    this._assertOpen();
    return this._native("putBatch", async () => {
      const normalized = inputs.map((i) => ({
        namespace: i.namespace,
        key: i.key,
        payload: i.payload,
        vector: i.vector,
        ttl_ms: i.ttl_ms,
        // WIRE-03: forward sparse vectors (see put()).
        sparse_vector:
          (i.sparse_vector as unknown as Record<string, number> | null | undefined) ?? undefined,
        metadata: i.metadata !== undefined ? normalizeMetadataForNative(i.metadata) : undefined,
      }));
      const records: unknown[] = await this.inner.putBatch(normalized);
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
   */
  async get(input: GetInput): Promise<MemoryRecord | null> {
    this._assertOpen();
    return this._native("get", async () => {
      const raw = await this.inner.get(input.namespace, input.key);
      return raw != null ? _mapRecord(raw) : null;
    });
  }

  /**
   * Delete a memory record by namespace and key.
   *
   * @param input - `{namespace, key}` of the record.
   * @returns true if the record was deleted, false if it did not exist.
   */
  async delete(input: DeleteInput): Promise<boolean> {
    this._assertOpen();
    return this._native("delete", () => this.inner.delete(input.namespace, input.key));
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
   */
  async forget(options: ForgetOptions): Promise<PurgeCertificate | boolean> {
    this._assertOpen();
    if (!options || typeof options !== "object") {
      throw new DbError(ERROR_CODES.VALIDATION_ERROR, "forget: options must be an object");
    }
    if (typeof options.namespace !== "string" || options.namespace.length === 0) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        "forget: namespace must be a non-empty string",
      );
    }
    if (typeof options.key !== "string" || options.key.length === 0) {
      throw new DbError(ERROR_CODES.VALIDATION_ERROR, "forget: key must be a non-empty string");
    }
    const mode = options.mode ?? "soft";
    if (mode !== "soft" && mode !== "hard" && mode !== "certified") {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        `forget: unknown mode '${mode}', expected 'soft', 'hard', or 'certified'`,
      );
    }
    return this._native("forget", () => this.inner.forget(options.namespace, options.key, mode));
  }

  /** List all namespaces that contain at least one memory record. */
  async listNamespaces(): Promise<string[]> {
    this._assertOpen();
    return this._native("listNamespaces", () => this.inner.listNamespaces());
  }

  /**
   * List memory records in a namespace with optional filters and cursor
   * pagination.
   *
   * @param input - `{namespace}` plus pagination options (limit, cursor, filters).
   * @returns A page of records with an optional cursor for continuation.
   */
  async list(input: ListInput): Promise<MemoryListPage> {
    this._assertOpen();
    return this._native("list", async () => {
      const { namespace, ...options } = input;
      const wire = {
        filters:
          options.filters !== undefined ? normalizeMetadataForNative(options.filters) : undefined,
        limit: options.limit,
        // FIND-125 (updated EGO-01): `ListOptions.cursor` is `string | number`
        // (union of both backends — WASM emits decimal strings); napi accepts
        // both since EGO-01, so pass through untouched. Erased cast kept for
        // the `ListInput` union type.
        cursor: options.cursor as number | undefined,
        // SCH-07: temporal + quarantine-view + confidence passthrough.
        as_of_ms: options.as_of_ms,
        valid_window: options.valid_window,
        include_quarantined: options.include_quarantined,
        min_confidence: options.min_confidence,
        // FIND-412: ADR-028 flag — hide records replaced by a newer one.
        // Default false, same as WASM/Python (absent ⇒ false).
        exclude_superseded: options.exclude_superseded ?? false,
      };
      const raw = await this.inner.list(namespace, wire);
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

  private _buildSearchRequest(request: SearchRequest, explain?: boolean): NativeSearchRequest {
    // Pass the request through untouched. A zero-norm cosine query is rejected
    // by the core with ERR-028 (src/sdk/search/mod.rs) and surfaces as
    // DbError — this layer is glue, not a place for search decisions
    // (api-contract.md R-8). vantadb.ts (WASM) does the same, so both backends
    // are aligned.
    // O2 (review WIRE-03): fail fast on non-finite sparse weights with a clear
    // message (napi would reject later with a generic boundary error).
    for (const [dim, w] of Object.entries(request.query_sparse ?? {})) {
      if (!Number.isFinite(w)) {
        throw new DbError(
          ERROR_CODES.VALIDATION_ERROR,
          `search: query_sparse[${dim}] must be a finite number`,
        );
      }
    }
    return {
      ...buildSearchRequestBase(request, explain),
      filters:
        request.filters !== undefined ? normalizeMetadataForNative(request.filters) : undefined,
      text_query: request.text_query ?? undefined,
      // WIRE-03: sparse query passthrough. The node `.d.ts` types the wire as
      // `Record<string, number>` (JS object keys are strings); the public SDK
      // type is `Record<number, number>` (same shape MemoryInput.sparse_vector
      // documents). Erased cast: zero runtime change.
      query_sparse:
        (request.query_sparse as unknown as Record<string, number> | null | undefined) ?? undefined,
      // SCH-04: opt-in confidence filter passthrough (ADR-046 §D2).
      min_confidence: request.min_confidence ?? undefined,
      // FIND-412: ADR-028 flag — hide records replaced by a newer one.
      // Default false, same as WASM/Python (absent ⇒ false).
      exclude_superseded: request.exclude_superseded ?? false,
      // SCH-07: temporal + quarantine-view passthrough (ADR-046 §D3/§D5).
      as_of_ms: request.as_of_ms ?? undefined,
      valid_window: request.valid_window ?? undefined,
      include_quarantined: request.include_quarantined ?? undefined,
    };
  }

  /**
   * Sweep every record in a namespace with cursor pagination (EGO-11).
   *
   * The explicit full-scan entry point, mirroring `Client.scan()` on the
   * WASM backend: unfiltered pages via `list()`; a `filters` key is rejected
   * with `VALIDATION_ERROR`. `search` ranks by relevance and requires a
   * query signal — it never sweeps.
   *
   * @param input - `{namespace}` plus pagination options (limit, cursor).
   */
  async scan(input: ScanInput): Promise<MemoryListPage> {
    this._assertOpen();
    if ((input as { filters?: unknown }).filters !== undefined) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        "scan: sweeps are unfiltered — use list() with filters",
      );
    }
    return this.list({ namespace: input.namespace, limit: input.limit, cursor: input.cursor });
  }

  /**
   * Search for memory records by vector similarity, with optional text +
   * hybrid search.
   *
   * Requires a query signal (dense vector, `text_query` or `query_sparse`):
   * `search` ranks by relevance and never sweeps — walk every record with
   * `scan()`/`list()` instead.
   *
   * @param request - The search request parameters.
   * @returns Array of search hits ordered by relevance (closest first).
   *   Each hit carries the engine relevance `score` (higher is better, W1/API-02).
   */
  async search(request: SearchRequest): Promise<SearchHit[]> {
    this._assertOpen();
    return this._native("search", async () => {
      const raw: unknown[] = await this.inner.search(this._buildSearchRequest(request));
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
   * @param namespace - Namespace whose records seed the pipeline.
   * @param query - Optional text query for lexical (BM25) seeds.
   * @param queryVector - Optional dense vector for ANN seeds.
   * @param abort - Optional cooperative `AbortHandle` (same detach semantics as `query`).
   * @returns The canonical `GraphRagResult` wire shape (shared with the
   *   Python/WASM/TS surfaces). u128 ids travel as decimal strings.
   * @throws {DbError} If the instance is closed or the pipeline fails.
   */
  async graphragSearch(
    namespace: string,
    query?: string,
    queryVector?: number[],
    abort?: AbortHandle | undefined | null,
  ): Promise<GraphRagResult> {
    this._assertOpen();
    return this._native("graphragSearch", () =>
      this.inner.graphragSearch(
        namespace,
        query ?? undefined,
        queryVector ?? undefined,
        abort ?? undefined,
      ),
    );
  }

  /**
   * One auto-recall pass over L1/session/agent/team memory (MEMG-24,
   * FIND-1092): keyword/embedding/hybrid recall with governance.
   *
   * @param options - Turn text, session key and the optional scope/config
   *   subset (`scope`, `max_results`, `min_overlap`, `team_id`, `agent_id`,
   *   `allow_prefixes`, `trust_aware`, `now_ms`).
   * @returns The recall result, or `null` when there is nothing to inject
   *   (never an empty block).
   * @throws {DbError} If the instance is closed or the recall fails.
   */
  async memoryRecall(options: MemoryRecallOptions): Promise<MemoryRecallResult | null> {
    this._assertOpen();
    return this._native("memoryRecall", () => this.inner.memoryRecall(options));
  }

  /**
   * Compact a chat history under a token budget (FIND-1092). Pure function:
   * no engine state, so it works even while the database is closing.
   *
   * @param options - History, positive token budget and optional compaction
   *   knobs (`protected_prefix`, `compaction_ratio`, `min_keep`).
   * @param abort - Optional cooperative `AbortHandle` (same detach semantics
   *   as `query`).
   * @returns The compacted history plus its report.
   * @throws {DbError} If `token_budget` is not a positive integer or the
   *   compaction fails.
   */
  async contextAssemble(
    options: ContextAssembleOptions,
    abort?: AbortHandle | undefined | null,
  ): Promise<ContextAssembleResult> {
    return this._native("contextAssemble", () =>
      this.inner.contextAssemble(options, abort ?? undefined),
    );
  }

  /**
   * LLM-free consolidation pass over one session (FIND-1092; dream
   * primitives: dedup, contradiction provenance, date normalization).
   *
   * @param options - Session id, `now_ms` and the optional idle knobs.
   * @returns The consolidation run (consolidated records live under
   *   `dream/<session>/<run_id>`, never replacing the originals).
   * @throws {DbError} If the instance is closed, the session is not idle
   *   (fail-closed) or the run fails.
   */
  async memoryConsolidate(options: ConsolidateOptions): Promise<DreamRun> {
    this._assertOpen();
    return this._native("memoryConsolidate", () => this.inner.memoryConsolidate(options));
  }

  /**
   * Reinforce one recalled memory (FIND-1092).
   *
   * @param hit - A `recalled_memories[]` item from {@link memoryRecall}.
   * @param outcome - `used` | `corrected` | `unused` (unknown tokens are
   *   rejected by the binding, never inferred).
   * @returns The updated record.
   * @throws {DbError} If the instance is closed, the hit is malformed or the
   *   outcome token is unknown.
   */
  async memoryReinforce(hit: RecalledMemory, outcome: ReinforceOutcome): Promise<MemoryRecord> {
    this._assertOpen();
    return this._native("memoryReinforce", () => this.inner.memoryReinforce(hit, outcome));
  }

  /**
   * Export every namespace to a JSONL file (FIND-1094). Same engine call as
   * {@link checkpointSave} (`export_all`), exposed under the WASM parity name.
   *
   * @param path - Destination JSONL path (a `.manifest.json` sidecar is
   *   written next to it).
   * @returns The export report.
   * @throws {DbError} If the instance is closed or the export fails.
   */
  async exportAll(path: string): Promise<ExportReport> {
    this._assertOpen();
    return this._native(
      "exportAll",
      async () => (await this.inner.checkpointSave(path)) as ExportReport,
    );
  }

  /**
   * Export one namespace to a JSONL file (FIND-1094).
   *
   * @param path - Destination JSONL path.
   * @param namespace - Namespace to export.
   * @param filter - Optional AND-combined metadata filter.
   * @returns The export report.
   * @throws {DbError} If the instance is closed, the filter is invalid or the
   *   export fails.
   */
  async exportNamespace(
    path: string,
    namespace: string,
    filter?: FilterSpec,
  ): Promise<ExportReport> {
    this._assertOpen();
    return this._native(
      "exportNamespace",
      async () =>
        (await this.inner.exportNamespace(path, namespace, filter as unknown)) as ExportReport,
    );
  }

  /**
   * Import memory records from an array (FIND-1094). Existing keys are not
   * overwritten; the report counts inserted/skipped/errors.
   *
   * @param records - Full memory records (as returned by the query surface).
   * @returns The import report.
   * @throws {DbError} If the instance is closed, a record is malformed or the
   *   import fails.
   */
  async importRecords(records: MemoryRecord[]): Promise<ImportReport> {
    this._assertOpen();
    return this._native(
      "importRecords",
      async () =>
        // The native d.ts types u128 fields as number; this SDK keeps the
        // string|number wire fidelity (AST-010). Same JSON at runtime.
        (await this.inner.importRecords(
          records as unknown as NativeMemoryRecord[],
        )) as ImportReport,
    );
  }

  /**
   * Import records from a JSONL file (FIND-1094). Unlike {@link checkpointLoad}
   * (which quarantines by default), this is the WASM-parity import: content is
   * trusted as-is (`quarantine: false`).
   *
   * @param path - JSONL file to import.
   * @returns The import report.
   * @throws {DbError} If the instance is closed or the import fails.
   */
  async importFile(path: string): Promise<ImportReport> {
    this._assertOpen();
    return this._native(
      "importFile",
      async () => (await this.inner.checkpointLoad(path, false)) as ImportReport,
    );
  }

  /**
   * Rebuild the HNSW index from the text records of a namespace, paged to
   * bound memory (FIND-1094).
   *
   * @param namespace - Namespace whose records carry the vectors.
   * @param pageSize - Records per page (the core caps it).
   * @returns The rebuild report.
   * @throws {DbError} If the instance is closed or the rebuild fails.
   */
  async reindexHnswFromText(namespace: string, pageSize?: number): Promise<IndexRebuildReport> {
    this._assertOpen();
    return this._native(
      "reindexHnswFromText",
      async () => (await this.inner.reindexHnswFromText(namespace, pageSize)) as IndexRebuildReport,
    );
  }

  /**
   * Read-only text-index consistency audit (FIND-1094).
   *
   * @param namespace - Optional namespace filter.
   * @returns The audit report (`status` is `ok` or `repair_recommended`).
   * @throws {DbError} If the instance is closed or the audit fails.
   */
  async auditTextIndex(namespace?: string): Promise<TextIndexAuditReport> {
    this._assertOpen();
    return this._native(
      "auditTextIndex",
      async () => (await this.inner.auditTextIndex(namespace)) as TextIndexAuditReport,
    );
  }

  /**
   * Deep text-index audit: also verifies values, positions, term frequencies
   * and document lengths (FIND-1094).
   *
   * @param namespace - Optional namespace filter.
   * @returns The audit report with `deep_audit: true`.
   * @throws {DbError} If the instance is closed or the audit fails.
   */
  async auditTextIndexDeep(namespace?: string): Promise<TextIndexAuditReport> {
    this._assertOpen();
    return this._native(
      "auditTextIndexDeep",
      async () => (await this.inner.auditTextIndexDeep(namespace)) as TextIndexAuditReport,
    );
  }

  /**
   * Repair the text index from canonical records (FIND-1094).
   *
   * @returns The repair report.
   * @throws {DbError} If the instance is closed or the repair fails.
   */
  async repairTextIndex(): Promise<TextIndexRepairReport> {
    this._assertOpen();
    return this._native(
      "repairTextIndex",
      async () => (await this.inner.repairTextIndex()) as TextIndexRepairReport,
    );
  }

  /**
   * Purge tombstoned nodes from the HNSW index (EGO-14).
   *
   * Long-lived agents accumulate ghost nodes/edges that degrade size and
   * recall — call periodically. See `VacuumReport` for the
   * `removed_nodes`-is-usually-0 contract.
   *
   * @returns Counts, reclaimed-bytes estimate and timing.
   * @throws {DbError} If the instance is closed or the engine fails.
   */
  async vacuum(): Promise<VacuumReport> {
    this._assertOpen();
    return this._native("vacuum", () => this.inner.vacuum() as Promise<VacuumReport>);
  }

  /**
   * Reopen the database on this same handle without rebinding consumers
   * (EGO-12). Same path by default, or `path` to switch directories.
   *
   * In-flight ops drain before the swap; on open failure the handle is left
   * cleanly closed rather than half-open (re-`connect` instead).
   *
   * @param path - Optional new filesystem path (defaults to the current one).
   * @throws {DbError} If the instance is closed or the open fails.
   *
   * @example
   * ```ts
   * await db.close();
   * await db.reopen(); // mismo objeto, sin re-vincular servicios
   * ```
   */
  async reopen(path?: string): Promise<void> {
    // Sin `_assertOpen`: reopen existe precisamente para revivir un handle
    // cerrado. `_closed` se resetea solo en éxito; si el core falla, el
    // handle sigue cerrado.
    await this._native("reopen", () => this.inner.reopen(path ?? undefined));
    this._closed = false;
  }

  // -------------------------------------------------------------------------
  // Record Versioning (FIND-359 parity with vantadb-node)
  // -------------------------------------------------------------------------

  /**
   * List every retained version of a memory record, ascending (v1..vN).
   * Empty if the key does not exist or has no history.
   *
   * @param namespace - Namespace containing the record.
   * @param key - Record key.
   * @returns Array of historical versions.
   */
  async versions(namespace: string, key: string): Promise<MemoryRecord[]> {
    this.ensureOpen();
    return this._native("versions", async () => {
      const records = await this.inner.versions(namespace, key);
      return records.map((r) => _mapRecord(r));
    });
  }

  /**
   * Alias for `versions()` matching SDK naming conventions.
   */
  async listRecordVersions(namespace: string, key: string): Promise<MemoryRecord[]> {
    return this.versions(namespace, key);
  }

  /**
   * Retrieve a specific historical version of a memory record.
   * Returns `null` if the version does not exist.
   *
   * @param namespace - Namespace containing the record.
   * @param key - Record key.
   * @param version - Version number (1-based).
   */
  async getVersion(namespace: string, key: string, version: number): Promise<MemoryRecord | null> {
    this.ensureOpen();
    return this._native("getVersion", async () => {
      const raw = await this.inner.getVersion(namespace, key, version);
      return raw != null ? _mapRecord(raw) : null;
    });
  }

  /**
   * Alias for `getVersion()` matching SDK naming conventions.
   */
  async getRecordAtVersion(
    namespace: string,
    key: string,
    version: number,
  ): Promise<MemoryRecord | null> {
    return this.getVersion(namespace, key, version);
  }

  // -------------------------------------------------------------------------
  // Graph Operations & Traversals (FIND-359 parity with vantadb-node)
  // -------------------------------------------------------------------------

  /**
   * Insert or update a graph node directly.
   */
  async insertNode(
    idOrInput: string | number | bigint | GraphNodeInput,
    content?: string,
    vector?: number[],
    fields?: Record<string, unknown>,
  ): Promise<void> {
    this.ensureOpen();
    let wireInput: GraphNodeInput;
    if (typeof idOrInput === "object" && idOrInput !== null) {
      wireInput = {
        id: String(idOrInput.id),
        content: idOrInput.content,
        vector: idOrInput.vector,
        fields: idOrInput.fields,
      };
    } else {
      wireInput = {
        id: String(idOrInput),
        content,
        vector,
        fields: fields
          ? (normalizeMetadataForNative(fields as MetadataInput) as Record<
              string,
              import("../vendor/native/index.js").VantaValue
            >)
          : undefined,
      };
    }
    return this._native("insertNode", () => this.inner.insertNode(wireInput));
  }

  /**
   * Retrieve a graph node by id. Returns `null` if absent.
   */
  async getNode(id: string | number | bigint): Promise<GraphNodeRecord | null> {
    this.ensureOpen();
    return this._native("getNode", () => this.inner.getNode(String(id)));
  }

  /**
   * Delete a graph node by id.
   */
  async deleteNode(id: string | number | bigint, reason: string = "deleted"): Promise<void> {
    this.ensureOpen();
    return this._native("deleteNode", () => this.inner.deleteNode(String(id), reason));
  }

  /**
   * Add a directed edge between two graph nodes.
   *
   * Automatically creates the reverse edge on the target node, enabling
   * bidirectional traversal queries. `weight` defaults to 1.0 and
   * `createdAtMs` to the current time.
   */
  async addEdge(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    label: string,
    weight?: number | null,
    createdAtMs?: number | null,
  ): Promise<void> {
    this.ensureOpen();
    return this._native("addEdge", () =>
      this.inner.addEdge(
        String(sourceId),
        String(targetId),
        label,
        weight ?? undefined,
        createdAtMs ?? undefined,
      ),
    );
  }

  /**
   * Remove all edges between two nodes with the given label (both directions).
   */
  async removeEdge(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    label: string,
  ): Promise<void> {
    this.ensureOpen();
    return this._native("removeEdge", () =>
      this.inner.removeEdge(String(sourceId), String(targetId), label),
    );
  }

  /**
   * Retrieve edges connected to a node.
   */
  async getEdges(nodeId: string | number | bigint): Promise<GraphEdgeRecord[]> {
    this.ensureOpen();
    return this._native("getEdges", async () => {
      const node = await this.inner.getNode(String(nodeId));
      return node?.edges ?? [];
    });
  }

  /**
   * Find nodes by edge/metadata label.
   */
  async findNodesByLabel(_label: string): Promise<string[]> {
    this.ensureOpen();
    return this._native("findNodesByLabel", async () => {
      // FIND-539: no label-index primitive exists in vantadb-node —
      // fail honestly instead of returning a fabricated empty set.
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "findNodesByLabel: label index not supported by the native backend",
      );
    });
  }

  /**
   * Breadth-first traversal from root node ids up to `maxDepth`.
   */
  async graphBfs(
    roots: (string | number | bigint)[],
    maxDepth: number = 3,
    direction: "Forward" | "Reverse" | "Both" | string = "Forward",
  ): Promise<string[]> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphBfs", () => this.inner.graphBfs(strRoots, maxDepth, direction));
  }

  /**
   * Depth-first traversal from root node ids up to `maxDepth`.
   */
  async graphDfs(
    roots: (string | number | bigint)[],
    maxDepth: number = 3,
    direction: "Forward" | "Reverse" | "Both" | string = "Forward",
  ): Promise<string[]> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphDfs", () => this.inner.graphDfs(strRoots, maxDepth, direction));
  }

  /**
   * Topological sort of the subgraph reachable from the given root ids.
   */
  async graphTopologicalSort(roots: (string | number | bigint)[]): Promise<string[]> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphTopologicalSort", () => this.inner.graphTopologicalSort(strRoots));
  }

  /**
   * Return whether the subgraph reachable from the given roots forms a DAG.
   */
  async graphIsDag(roots: (string | number | bigint)[]): Promise<boolean> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphIsDag", () => this.inner.graphIsDag(strRoots));
  }

  /**
   * Breadth-first traversal with optional edge label and time-range filtering.
   */
  async graphFilteredTraversal(
    roots: (string | number | bigint)[],
    maxDepth: number,
    direction: "Forward" | "Reverse" | "Both" | string,
    filter?: GraphFilterOptions | null,
  ): Promise<string[]> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphFilteredTraversal", () =>
      this.inner.graphFilteredTraversal(strRoots, maxDepth, direction, filter ?? undefined),
    );
  }

  /**
   * Degree centrality (in/out counts) for the subgraph reachable from roots.
   */
  async graphDegree(roots: (string | number | bigint)[]): Promise<DegreeEntry[]> {
    this.ensureOpen();
    const strRoots = roots.map((r) => String(r));
    return this._native("graphDegree", () => this.inner.graphDegree(strRoots));
  }

  /**
   * Shortest path traversal between two nodes.
   */
  async graphShortestPath(
    sourceId: string | number | bigint,
    targetId: string | number | bigint,
    _maxDepth: number = 10,
    _direction: "Forward" | "Reverse" | "Both" | string = "Forward",
  ): Promise<string[]> {
    this.ensureOpen();
    return this._native("graphShortestPath", async () => {
      // FIND-537: graphBfs returns a flat visited set without parents, so the
      // path is not honestly reconstructible here — fail closed.
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "graphShortestPath: shortest path not supported by the native backend",
      );
    });
  }

  // -------------------------------------------------------------------------
  // Advanced Memory & Search Operations (FIND-359 parity with vantadb-node)
  // -------------------------------------------------------------------------

  /**
   * Mark `old_key` as superseded by `new_key` (ADR-028).
   */
  async supersede(
    namespaceOrInput: string | SupersedeInput,
    oldKey?: string,
    newKey?: string,
  ): Promise<void> {
    this.ensureOpen();
    const [ns, oKey, nKey] =
      typeof namespaceOrInput === "object"
        ? [namespaceOrInput.namespace, namespaceOrInput.oldKey, namespaceOrInput.newKey]
        : [namespaceOrInput, oldKey ?? "", newKey ?? ""];
    return this._native("supersede", () => this.inner.supersede(ns, oKey, nKey));
  }

  /**
   * Explain the search plan for a memory search request without executing it.
   */
  async explainSearch(request: SearchRequest): Promise<SearchExplanation> {
    this.ensureOpen();
    return this._native("explainSearch", () =>
      this.inner.explainSearch(this._buildSearchRequest(request, true)),
    );
  }

  /**
   * Find records similar to an existing record.
   */
  async similarToKey(
    inputOrNamespace: SimilarToKeyInput | string,
    key?: string,
    topK?: number,
  ): Promise<SearchHit[]> {
    this.ensureOpen();
    const [ns, k, tk] =
      typeof inputOrNamespace === "object"
        ? [inputOrNamespace.namespace, inputOrNamespace.key, inputOrNamespace.topK ?? 10]
        : [inputOrNamespace, key ?? "", topK ?? 10];
    return this._native("similarToKey", async () => {
      const raw: unknown[] = await this.inner.similarToKey(ns, k, tk);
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
   * Search across multiple namespaces in a single call.
   */
  async searchMulti(
    namespacesOrRequest: string[] | BatchSearchRequest,
    request?: SearchRequest,
  ): Promise<SearchHit[]> {
    this.ensureOpen();
    const namespaces = Array.isArray(namespacesOrRequest)
      ? namespacesOrRequest
      : namespacesOrRequest.namespaces;
    if (!Array.isArray(namespaces) || namespaces.length === 0) {
      throw new DbError(
        ERROR_CODES.VALIDATION_ERROR,
        "searchMulti: namespaces must be a non-empty array",
      );
    }
    const rawReq = Array.isArray(namespacesOrRequest)
      ? (request as SearchRequest)
      : (namespacesOrRequest as unknown as SearchRequest);
    const req: SearchRequest = {
      ...rawReq,
      namespace:
        rawReq && typeof rawReq.namespace === "string" && rawReq.namespace.length > 0
          ? rawReq.namespace
          : namespaces[0],
    };
    return this._native("searchMulti", async () => {
      const raw: unknown[] = await this.inner.searchMulti(
        namespaces,
        this._buildSearchRequest(req),
      );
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
   * Search with an explicit dense-vector index backend override.
   */
  async searchWithMethod(request: SearchRequest, method?: string | null): Promise<SearchHit[]> {
    this.ensureOpen();
    return this._native("searchWithMethod", async () => {
      const raw: unknown[] = await this.inner.searchWithMethod(
        this._buildSearchRequest(request),
        method ?? undefined,
      );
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
   * Raw ANN search by vector, without namespace scoping (FIND-1098: parity
   * with the WASM `searchVector`). Returns `{node_id, distance}` entries —
   * distance is lower-is-better. A missing `topK` defaults to 10.
   */
  async searchVector(input: SearchVectorInput): Promise<{ node_id: string; distance: number }[]> {
    this._assertOpen();
    return this._native("searchVector", () =>
      this.inner.searchVector(new Float32Array(input.vector), input.topK ?? 10),
    );
  }

  /**
   * Delete records matching a metadata filter.
   */
  async deleteByFilter(
    inputOrNamespace: DeleteByFilterInput | string,
    filter?: FilterSpec,
  ): Promise<bigint> {
    this.ensureOpen();
    const [ns, filt] =
      typeof inputOrNamespace === "object"
        ? [inputOrNamespace.namespace, inputOrNamespace.filter]
        : [inputOrNamespace, filter];
    const items = toFilterItems(filt);
    return this._native("deleteByFilter", () =>
      this.inner.deleteByFilter(ns, items as unknown as NativeFilterItem[]),
    );
  }

  /**
   * Count records in a namespace, optionally filtered by metadata.
   */
  async count(
    inputOrNamespace?: CountInput | string,
    filters?: FilterSpec | null,
  ): Promise<bigint> {
    this.ensureOpen();
    let ns = "";
    let filt: FilterSpec | undefined | null = null;
    if (typeof inputOrNamespace === "object") {
      ns = inputOrNamespace.namespace;
      filt = inputOrNamespace.filters;
    } else if (typeof inputOrNamespace === "string") {
      ns = inputOrNamespace;
      filt = filters;
    }
    const items = filt ? toFilterItems(filt) : undefined;
    return this._native("count", () =>
      this.inner.count(
        ns,
        items && items.length > 0 ? (items as unknown as NativeFilterItem[]) : undefined,
      ),
    );
  }

  // -------------------------------------------------------------------------
  // Maintenance & Metrics (FIND-359 parity with vantadb-node)
  // -------------------------------------------------------------------------

  /**
   * Compact the vector store file. Returns estimated bytes reclaimed.
   */
  async compactLayout(): Promise<bigint> {
    this.ensureOpen();
    return this._native("compactLayout", () => this.inner.compactLayout());
  }

  /**
   * Compact the write-ahead log (WAL).
   */
  async compactWal(): Promise<void> {
    this.ensureOpen();
    return this._native("compactWal", () => this.inner.compactWal());
  }

  /**
   * Purge expired records based on TTL. Returns the count actually purged (a
   * record re-written between the expiry scan and the delete is deferred to a
   * later sweep).
   */
  async purgeExpired(): Promise<bigint> {
    this.ensureOpen();
    return this._native("purgeExpired", () => this.inner.purgeExpired());
  }

  /**
   * Rebuild the HNSW vector index, text index, and scalar indexes from scratch.
   */
  async rebuildIndex(): Promise<RebuildReport> {
    this.ensureOpen();
    return this._native("rebuildIndex", () => this.inner.rebuildIndex());
  }

  /**
   * Export Prometheus text metrics for the native engine.
   */
  async metricsPrometheus(): Promise<string> {
    this.ensureOpen();
    return this._native("metricsPrometheus", async () => {
      // FIND-536: vantadb-node exposes no metrics primitive — a hardcoded
      // "vantadb_up 1" body would fabricate observability data.
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "metricsPrometheus: metrics export not supported by the native backend",
      );
    });
  }

  /**
   * Execute an IQL statement against the engine (FIND-268).
   *
   * Same signature shape as the WASM (`Client.query`) and Python
   * (`Client.query`) bindings. Returns the externally-tagged `QueryResult`
   * enum: `{Read: GraphNodeRecord[]}` for reads, `{Write: {affected_nodes,
   * message, node_id}}` for mutations, `{StaleContext: {node_id}}` when
   * rehydration is required. All u128 ids are decimal strings (API-01).
   *
   * `abort` (optional, last arg): cooperative cancellation via `AbortHandle`
   * — same detach semantics as `search` (abort = detach: the op runs on,
   * the engine is never cancelled).
   */
  async query(iql: string, abort?: AbortHandle | undefined | null): Promise<QueryResult> {
    this.ensureOpen();
    if (typeof iql !== "string") {
      throw new DbError(ERROR_CODES.INVALID_ARGUMENT, "query: iql must be a string");
    }
    return this._native("query", async () => {
      if (
        typeof (
          this.inner as unknown as {
            query?: (i: string, a?: AbortHandle | null) => Promise<QueryResult>;
          }
        ).query === "function"
      ) {
        return await (
          this.inner as unknown as {
            query: (i: string, a?: AbortHandle | null) => Promise<QueryResult>;
          }
        ).query(iql, abort ?? undefined);
      }
      // The linked vantadb-node binary predates the query() primitive.
      throw new DbError(
        ERROR_CODES.NOT_SUPPORTED,
        "query: IQL not supported by the linked native binary (rebuild vantadb-node >= 0.10.0)",
      );
    });
  }
}
