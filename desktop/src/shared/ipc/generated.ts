// GENERATED — do not edit, run npm run gen:ipc
import { transport } from "../../transport";

export type IpcFamily = "Data" | "Connection" | "Metrics" | "Audit" | "Memory" | "Embed" | "Secrets" | "Crash" | "Jobs" | "Snapshots";
export type IpcRisk = "read" | "write";
export type IpcArgType = "string" | "number" | "boolean" | "object" | "array" | "null";

export interface IpcArg {
  name: string;
  type: IpcArgType;
  optional: boolean;
}

export interface IpcTransports {
  tauri: boolean;
  http: boolean;
  wasm: boolean;
}

export interface IpcCommandMeta {
  name: CommandName;
  family: IpcFamily;
  args: IpcArg[];
  returns: string;
  risk: IpcRisk;
  destructive: boolean;
  expensive: boolean;
  transports: IpcTransports;
  notes: string;
}

export type CommandName =
  | "ping"
  | "vanta_deep_link_take"
  | "vanta_health"
  | "vanta_connect"
  | "vanta_disconnect"
  | "vanta_list_connections"
  | "vanta_set_active"
  | "vanta_ingest"
  | "vanta_ingest_batch"
  | "vanta_search"
  | "vanta_put"
  | "vanta_get"
  | "vanta_get_version"
  | "vanta_versions"
  | "vanta_delete"
  | "vanta_list"
  | "vanta_query"
  | "vanta_namespace_stats"
  | "vanta_iql_autocomplete"
  | "vanta_export_namespace"
  | "vanta_delete_by_filter"
  | "vanta_graph_bfs"
  | "vanta_graph_dfs"
  | "vanta_graph_degree"
  | "vanta_metrics"
  | "vanta_audit_events"
  | "vanta_memory_capture"
  | "vanta_memory_recall"
  | "vanta_context_assemble"
  | "vanta_persona_get"
  | "vanta_scenes_list"
  | "vanta_scene_current"
  | "vanta_skills_list"
  | "vanta_wiki_status"
  | "vanta_scene_read"
  | "vanta_scene_query"
  | "vanta_scene_write"
  | "vanta_scene_edit"
  | "vanta_genlog_query"
  | "vanta_embed_text"
  | "vanta_embed_capabilities"
  | "vanta_crash_take"
  | "vanta_secret_set"
  | "vanta_secret_get"
  | "vanta_secret_delete"
  | "vanta_job_create"
  | "vanta_job_get"
  | "vanta_job_cancel"
  | "vanta_ingest_batch_run"
  | "vanta_snapshot_create"
  | "vanta_snapshot_list"
  | "vanta_snapshot_restore"
  | "vanta_job_list";

export const COMMANDS: Record<CommandName, IpcCommandMeta> = {
  "ping": {
    "name": "ping",
    "family": "Connection",
    "args": [],
    "returns": "string",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Stateless bridge round-trip probe; touches no state on any transport."
  },
  "vanta_deep_link_take": {
    "name": "vanta_deep_link_take",
    "family": "Connection",
    "args": [],
    "returns": "string[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Drains the buffered startup vanta:// URLs; ephemeral buffer only, no stored data mutated."
  },
  "vanta_health": {
    "name": "vanta_health",
    "family": "Connection",
    "args": [],
    "returns": "HealthReport",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Probe opens an engine in a throwaway temp dir and closes it; persists nothing."
  },
  "vanta_connect": {
    "name": "vanta_connect",
    "family": "Connection",
    "args": [
      {
        "name": "target",
        "type": "object",
        "optional": false
      }
    ],
    "returns": "ConnectionInfo",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Registers a new live connection and makes it active; multi-connection management is Tauri-only."
  },
  "vanta_disconnect": {
    "name": "vanta_disconnect",
    "family": "Connection",
    "args": [
      {
        "name": "id",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "void",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Removes a connection from the registry; stored records are untouched."
  },
  "vanta_list_connections": {
    "name": "vanta_list_connections",
    "family": "Connection",
    "args": [],
    "returns": "[string, ConnectionInfo][]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Lists registry (id, info) pairs; pure read of connection state."
  },
  "vanta_set_active": {
    "name": "vanta_set_active",
    "family": "Connection",
    "args": [
      {
        "name": "id",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "void",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Retargets the active connection; stored records are untouched."
  },
  "vanta_ingest": {
    "name": "vanta_ingest",
    "family": "Data",
    "args": [
      {
        "name": "records",
        "type": "array",
        "optional": false
      }
    ],
    "returns": "string[]",
    "risk": "write",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Batch insert of records; cost scales with batch size and indexing work."
  },
  "vanta_ingest_batch": {
    "name": "vanta_ingest_batch",
    "family": "Data",
    "args": [
      {
        "name": "records",
        "type": "array",
        "optional": false
      }
    ],
    "returns": "string[]",
    "risk": "write",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Explicit batch alias of vanta_ingest; same batch-scale write cost."
  },
  "vanta_search": {
    "name": "vanta_search",
    "family": "Data",
    "args": [
      {
        "name": "query",
        "type": "object",
        "optional": false
      }
    ],
    "returns": "SearchResult[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "One-shot ranked search; reads only, no state change."
  },
  "vanta_put": {
    "name": "vanta_put",
    "family": "Data",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      },
      {
        "name": "key",
        "type": "string",
        "optional": false
      },
      {
        "name": "payload",
        "type": "string",
        "optional": false
      },
      {
        "name": "metadata",
        "type": "object",
        "optional": true
      },
      {
        "name": "sparse_vector",
        "type": "object",
        "optional": true
      },
      {
        "name": "expires_at_ms",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "MemoryRecord",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Single-record upsert; overwrites are versioned, not wiped."
  },
  "vanta_get": {
    "name": "vanta_get",
    "family": "Data",
    "args": [
      {
        "name": "key",
        "type": "string",
        "optional": false
      },
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "MemoryRecord",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Point read of one record; no state change."
  },
  "vanta_get_version": {
    "name": "vanta_get_version",
    "family": "Data",
    "args": [
      {
        "name": "key",
        "type": "string",
        "optional": false
      },
      {
        "name": "version",
        "type": "number",
        "optional": false
      },
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "MemoryRecord",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Version history is native-only; the WASM binding has no versioned get."
  },
  "vanta_versions": {
    "name": "vanta_versions",
    "family": "Data",
    "args": [
      {
        "name": "key",
        "type": "string",
        "optional": false
      },
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "MemoryRecord[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Lists retained versions v1..vN; native-only like vanta_get_version."
  },
  "vanta_delete": {
    "name": "vanta_delete",
    "family": "Data",
    "args": [
      {
        "name": "key",
        "type": "string",
        "optional": false
      },
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "void",
    "risk": "write",
    "destructive": true,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Idempotent single-record delete; removed data is unrecoverable, no undo at IPC level."
  },
  "vanta_list": {
    "name": "vanta_list",
    "family": "Data",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      },
      {
        "name": "cursor",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "ListPage",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Paginated record listing; cursor pagination keeps each call bounded."
  },
  "vanta_query": {
    "name": "vanta_query",
    "family": "Data",
    "args": [
      {
        "name": "iql",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "VantaQueryResult",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Arbitrary IQL; Write statements mutate the graph so the command is classified write. WASM reads resolve empty against the engine, so it stays unwired there."
  },
  "vanta_namespace_stats": {
    "name": "vanta_namespace_stats",
    "family": "Metrics",
    "args": [
      {
        "name": "expiring_soon_window_ms",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "NamespaceStatsMap",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Aggregated per-namespace counters; the WASM binding has no stats method."
  },
  "vanta_iql_autocomplete": {
    "name": "vanta_iql_autocomplete",
    "family": "Data",
    "args": [
      {
        "name": "prefix",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "string[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Pure string shim over the parser keyword table; no connection or backend access."
  },
  "vanta_export_namespace": {
    "name": "vanta_export_namespace",
    "family": "Data",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": false
      },
      {
        "name": "path",
        "type": "string",
        "optional": false
      },
      {
        "name": "filter",
        "type": "array",
        "optional": true
      }
    ],
    "returns": "ExportReport",
    "risk": "read",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Reads the DB but writes a JSONL file to a filesystem path; file I/O scales with namespace size and the browser has no such path."
  },
  "vanta_delete_by_filter": {
    "name": "vanta_delete_by_filter",
    "family": "Data",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": false
      },
      {
        "name": "filter",
        "type": "array",
        "optional": false
      }
    ],
    "returns": "number",
    "risk": "write",
    "destructive": true,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Batch delete over a metadata filter; the core rejects empty filters but matched records are unrecoverable."
  },
  "vanta_graph_bfs": {
    "name": "vanta_graph_bfs",
    "family": "Data",
    "args": [
      {
        "name": "roots",
        "type": "array",
        "optional": false
      },
      {
        "name": "maxDepth",
        "type": "number",
        "optional": false
      },
      {
        "name": "direction",
        "type": "string",
        "optional": true
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "VantaGraphTraversalResult",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "BFS traversal returning the desktop node/edge DTO; WASM returns bare id lists, not this DTO."
  },
  "vanta_graph_dfs": {
    "name": "vanta_graph_dfs",
    "family": "Data",
    "args": [
      {
        "name": "roots",
        "type": "array",
        "optional": false
      },
      {
        "name": "maxDepth",
        "type": "number",
        "optional": false
      },
      {
        "name": "direction",
        "type": "string",
        "optional": true
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "VantaGraphTraversalResult",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "DFS twin of vanta_graph_bfs; same DTO mismatch keeps it off WASM."
  },
  "vanta_graph_degree": {
    "name": "vanta_graph_degree",
    "family": "Data",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": false
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "VantaGraphNodeInfo[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Namespace-scoped degree centrality; WASM degree is root-based, not namespace-based."
  },
  "vanta_metrics": {
    "name": "vanta_metrics",
    "family": "Metrics",
    "args": [],
    "returns": "OperationalMetrics",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": true
    },
    "notes": "Point-in-time snapshot of process-global engine counters; no I/O per poll."
  },
  "vanta_audit_events": {
    "name": "vanta_audit_events",
    "family": "Audit",
    "args": [
      {
        "name": "namespace",
        "type": "string",
        "optional": true
      },
      {
        "name": "op",
        "type": "string",
        "optional": true
      },
      {
        "name": "outcome",
        "type": "string",
        "optional": true
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      },
      {
        "name": "cursor",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "AuditPage",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": true,
      "wasm": false
    },
    "notes": "Tail read of the active connection audit log; the WASM binding keeps no audit log."
  },
  "vanta_memory_capture": {
    "name": "vanta_memory_capture",
    "family": "Memory",
    "args": [
      {
        "name": "sessionId",
        "type": "string",
        "optional": false
      },
      {
        "name": "messages",
        "type": "array",
        "optional": false
      }
    ],
    "returns": "CaptureOutcome",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "L0 capture appends conversation records; idempotent per cursor. No TS wrapper yet, keys follow the Tauri camelCase default."
  },
  "vanta_memory_recall": {
    "name": "vanta_memory_recall",
    "family": "Memory",
    "args": [
      {
        "name": "userText",
        "type": "string",
        "optional": false
      },
      {
        "name": "sessionKey",
        "type": "string",
        "optional": false
      },
      {
        "name": "scope",
        "type": "object",
        "optional": true
      }
    ],
    "returns": "RecallOutcome | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Auto-recall computes relevant memories without persisting; null means nothing to inject. No TS wrapper yet, keys follow the Tauri camelCase default."
  },
  "vanta_context_assemble": {
    "name": "vanta_context_assemble",
    "family": "Memory",
    "args": [
      {
        "name": "messages",
        "type": "array",
        "optional": false
      },
      {
        "name": "budget_tokens",
        "type": "number",
        "optional": false
      },
      {
        "name": "user_text",
        "type": "string",
        "optional": true
      },
      {
        "name": "session_key",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "AssembledContext",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Real context-engine consolidation over one shared token budget; snake_case keys per rename_all, persists nothing."
  },
  "vanta_persona_get": {
    "name": "vanta_persona_get",
    "family": "Memory",
    "args": [
      {
        "name": "sessionKey",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "PersonaSnapshot | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Reads the stored persona snapshot; null when none was generated yet."
  },
  "vanta_scenes_list": {
    "name": "vanta_scenes_list",
    "family": "Memory",
    "args": [
      {
        "name": "sessionKey",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "SceneEntry[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Scene index in heat-descending order; read-only navigation data."
  },
  "vanta_scene_current": {
    "name": "vanta_scene_current",
    "family": "Memory",
    "args": [
      {
        "name": "sessionKey",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "SceneBlock | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Most recently updated live scene block, if any. No TS wrapper yet, keys follow the Tauri camelCase default."
  },
  "vanta_skills_list": {
    "name": "vanta_skills_list",
    "family": "Memory",
    "args": [],
    "returns": "StoredSkillRecord[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Extracted skills across skills_extract namespaces, newest first; read-only."
  },
  "vanta_wiki_status": {
    "name": "vanta_wiki_status",
    "family": "Memory",
    "args": [
      {
        "name": "runId",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "IngestProgress | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Polls the in-process wiki-ingest progress tracker; unknown runs return null. No TS wrapper yet, keys follow the Tauri camelCase default."
  },
  "vanta_scene_read": {
    "name": "vanta_scene_read",
    "family": "Memory",
    "args": [
      {
        "name": "session_key",
        "type": "string",
        "optional": false
      },
      {
        "name": "scene_name",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "SceneBlock",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "One live scene block by name; snake_case keys per rename_all, missing scenes surface NotFound."
  },
  "vanta_scene_query": {
    "name": "vanta_scene_query",
    "family": "Memory",
    "args": [
      {
        "name": "session_key",
        "type": "string",
        "optional": false
      },
      {
        "name": "keyword",
        "type": "string",
        "optional": false
      },
      {
        "name": "top_k",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "SceneHit[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Keyword search over live scenes ranked by overlap; snake_case keys per rename_all."
  },
  "vanta_scene_write": {
    "name": "vanta_scene_write",
    "family": "Memory",
    "args": [
      {
        "name": "session_key",
        "type": "string",
        "optional": false
      },
      {
        "name": "scene_name",
        "type": "string",
        "optional": false
      },
      {
        "name": "summary",
        "type": "string",
        "optional": false
      },
      {
        "name": "content",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "SceneBlock",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Create or fully replace one scene block (upsert: heat bump, created preserved); blank content rejected. Snake_case keys per rename_all."
  },
  "vanta_scene_edit": {
    "name": "vanta_scene_edit",
    "family": "Memory",
    "args": [
      {
        "name": "session_key",
        "type": "string",
        "optional": false
      },
      {
        "name": "scene_name",
        "type": "string",
        "optional": false
      },
      {
        "name": "summary",
        "type": "string",
        "optional": true
      },
      {
        "name": "content",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "SceneBlock",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Patch summary and/or content of an existing scene block (at least one field required); missing scenes surface NotFound. Snake_case keys per rename_all."
  },
  "vanta_genlog_query": {
    "name": "vanta_genlog_query",
    "family": "Memory",
    "args": [
      {
        "name": "session_key",
        "type": "string",
        "optional": false
      },
      {
        "name": "layer",
        "type": "string",
        "optional": true
      },
      {
        "name": "limit",
        "type": "number",
        "optional": true
      }
    ],
    "returns": "GenlogEntry[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Generation-log provenance oldest-first; snake_case keys per rename_all."
  },
  "vanta_embed_text": {
    "name": "vanta_embed_text",
    "family": "Embed",
    "args": [
      {
        "name": "text",
        "type": "string",
        "optional": false
      },
      {
        "name": "model",
        "type": "string",
        "optional": true
      }
    ],
    "returns": "EmbeddingResult",
    "risk": "read",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Local ONNX inference (deterministic dummy when built without embed-local); model weights stay cached per model id."
  },
  "vanta_embed_capabilities": {
    "name": "vanta_embed_capabilities",
    "family": "Embed",
    "args": [],
    "returns": "EmbedCapabilities",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Compile-time capability probe for the UI banner; answers from constants, no I/O."
  },
  "vanta_crash_take": {
    "name": "vanta_crash_take",
    "family": "Crash",
    "args": [],
    "returns": "CrashReport[]",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Take semantics delete the reports after returning them; ephemeral diagnostics delivered to the caller, shown exactly once."
  },
  "vanta_secret_set": {
    "name": "vanta_secret_set",
    "family": "Secrets",
    "args": [
      {
        "name": "alias",
        "type": "string",
        "optional": false
      },
      {
        "name": "secret",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "void",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Stores or overwrites a keychain entry under the com.vantadb.desktop service."
  },
  "vanta_secret_get": {
    "name": "vanta_secret_get",
    "family": "Secrets",
    "args": [
      {
        "name": "alias",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "string | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Reads one keychain entry; null when no entry exists."
  },
  "vanta_secret_delete": {
    "name": "vanta_secret_delete",
    "family": "Secrets",
    "args": [
      {
        "name": "alias",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "void",
    "risk": "write",
    "destructive": true,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Keychain entry removal is irreversible; missing entries are a no-op success."
  },
  "vanta_job_create": {
    "name": "vanta_job_create",
    "family": "Jobs",
    "args": [
      {
        "name": "kind",
        "type": "string",
        "optional": false
      },
      {
        "name": "total",
        "type": "number",
        "optional": false
      }
    ],
    "returns": "JobId (number)",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Creates a Running job entry; instant. P2-4."
  },
  "vanta_job_get": {
    "name": "vanta_job_get",
    "family": "Jobs",
    "args": [
      {
        "name": "id",
        "type": "number",
        "optional": false
      }
    ],
    "returns": "JobState | null",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Poll endpoint for progress; null = unknown id. P2-4."
  },
  "vanta_job_cancel": {
    "name": "vanta_job_cancel",
    "family": "Jobs",
    "args": [
      {
        "name": "id",
        "type": "number",
        "optional": false
      }
    ],
    "returns": "boolean",
    "risk": "write",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Cooperative cancel request; worker stops between chunks. P2-4."
  },
  "vanta_ingest_batch_run": {
    "name": "vanta_ingest_batch_run",
    "family": "Jobs",
    "args": [
      {
        "name": "id",
        "type": "number",
        "optional": false
      },
      {
        "name": "records",
        "type": "array",
        "optional": false
      }
    ],
    "returns": "JobState (terminal)",
    "risk": "write",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "P2-5 pilot: chunked bulk ingest (200/chunk) with progress + cancel + job://progress emits. Chunk failures are recorded, run continues; cancel keeps partial writes."
  },
  "vanta_snapshot_create": {
    "name": "vanta_snapshot_create",
    "family": "Snapshots",
    "args": [
      {
        "name": "name",
        "type": "string",
        "optional": false
      }
    ],
    "returns": "SnapshotInfo",
    "risk": "write",
    "destructive": false,
    "expensive": true,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Point-in-time hard-link image (copy fallback on Windows). Expensive on large DBs."
  },
  "vanta_snapshot_list": {
    "name": "vanta_snapshot_list",
    "family": "Snapshots",
    "args": [],
    "returns": "SnapshotInfo[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "Oldest-first by snapshot dir mtime; age/size unknown when the FS cannot report them."
  },
  "vanta_snapshot_restore": {
    "name": "vanta_snapshot_restore",
    "family": "Snapshots",
    "args": [
      {
        "name": "name",
        "type": "string",
        "optional": false
      },
      {
        "name": "confirm",
        "type": "boolean",
        "optional": false
      }
    ],
    "returns": "string",
    "risk": "write",
    "destructive": true,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "DESTRUCTIVE: replaces live dir. confirm:true required. Native closes, swaps, reopens â€” no restart. Boundary FIND-287: data/ only â€” post-snapshot deletes/supersessions are NOT rolled back."
  },
  "vanta_job_list": {
    "name": "vanta_job_list",
    "family": "Jobs",
    "args": [],
    "returns": "JobState[]",
    "risk": "read",
    "destructive": false,
    "expensive": false,
    "transports": {
      "tauri": true,
      "http": false,
      "wasm": false
    },
    "notes": "StatusBar poll endpoint (P3-5); registry is Tauri-only."
  },
};

export function invokeCommand<T>(name: CommandName, args?: Record<string, unknown>): Promise<T> {
  return transport.call<T>(name, args);
}

export function isDestructive(name: CommandName): boolean {
  return COMMANDS[name].destructive;
}

export function isExpensive(name: CommandName): boolean {
  return COMMANDS[name].expensive;
}
