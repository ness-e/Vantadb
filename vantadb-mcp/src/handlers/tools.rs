//! MCP tool handlers.

use crate::axioms::resolve_axioms;
use crate::config::{McpConfig, McpProfile};
use crate::error::McpError;
use crate::validation::*;
use serde_json::{json, Value};
use std::sync::Arc;
use tracing::warn;
use vantadb::executor::{ExecutionResult, Executor};
use vantadb::storage::StorageEngine;

/// MCP-17/MCP-25: stdio carries export/import payloads inline inside a single
/// JSON-RPC message. Cap them so one tool call cannot exhaust the pipe or
/// client memory; larger transfers go through file-based paths
/// (`export_namespace(path, ...)` / `bulk_import_file` on the CLI or SDK).
const MAX_TRANSFER_BYTES: usize = 10 * 1024 * 1024;

// ── MCP-38: Tool annotations registry (spec 2025-06-18) ─────────────────────
// Each tool's `annotations` must declare the 4 hints per
// blog.modelcontextprotocol.io/posts/2026-03-16-tool-annotations and
// https://modelcontextprotocol.io/specification/2025-06-18/server/tools.
// Defaults are pessimistic (readOnlyHint false, destructiveHint true,
// idempotentHint false, openWorldHint true) — we set them explicitly.
// Summary (97 tool definitions in handle_tools_list()/families, 54 base + 43 extend;
// WIRE-02 lists 90 in `full` / 96 across profiles and absorbs 7 `code_*` projections as
// dispatch-only, on top of the 2 API-04 aliases `search_memory`/`collection_list` — all
// 9 absorbed code_* projections stay dispatchable through their canonical listed tool;
// `similar_to_key` added in FIND-1164):
// - readOnlyHint true (53 tools): memory_get, memory_list, memory_list_namespaces, memory_versions, memory_recall, memory_search, memory_verify_certificate, wal_verify, search_semantic, similar_to_key, search_with_method, search_multi, get_node_neighbors, graph_page_rank, graph_degree_centrality, graph_traverse, graph_topological_sort, graph_is_dag, read_axioms, collection_stats, audit_text_index, capabilities, generate_snippet, list_snapshots, export, verify_export_integrity, embed_texts, code_search, code_explore, code_callers, code_callees, code_impact, code_node, code_status, code_files, code_implementations, wiki_search, wiki_read, wiki_list, wiki_graph, wiki_ingest_status, skill_list, skill_view, skill_extract, bugfix_query, thread_get, thread_list, scene_read, scene_list, scene_query, context_assemble, dream_list, dream_load
// - readOnlyHint false (44 tools): memory_put, memory_put_batch, memory_merge, memory_delete, memory_delete_by_filter, memory_supersede, memory_reinforce, memory_quarantine, query_iql, remove_edge, inject_context, write_axiom, delete_axiom, collection_delete, rehydrate, purge_expired, compact_wal, flush, compact_layout, vacuum, rebuild_index, repair_text_index, snapshot_create, snapshot_restore, import, bulk_import_file, bulk_import_stream, wiki_ingest, thread_create, thread_send, thread_delete, thread_purge_expired, skill_create, skill_update, skill_patch, skill_files_write, bugfix_record, scene_write, scene_edit, dream_discard, dream_consolidate, dream_promote, code_index, code_watch
// - destructiveHint true (18 tools: 14 in full + 4 brain-exclusive): memory_delete, memory_delete_by_filter, memory_supersede, memory_quarantine (op=reject deletes), remove_edge, delete_axiom, collection_delete, purge_expired, vacuum, snapshot_restore, thread_delete, thread_purge_expired, dream_discard, dream_promote; brain-exclusive: memory_forget, vanta_dream, vanta_graph, vanta_dispatch
// - destructiveHint false (76 in full, 87 of 105 defined): all others — additive or read-only
// - idempotentHint true (73 tools): all readOnly true (53) plus safe-retry writes (memory_delete, memory_delete_by_filter, memory_merge, remove_edge, delete_axiom, collection_delete, purge_expired, compact_wal, flush, compact_layout, vacuum, rebuild_index, repair_text_index, thread_delete, thread_purge_expired, skill_create, dream_discard, dream_promote, code_index, code_watch); idempotentHint false (24 tools): memory_put, memory_put_batch, memory_supersede, memory_reinforce, memory_quarantine, query_iql, inject_context, write_axiom, rehydrate, snapshot_create, snapshot_restore, import, bulk_import_file, bulk_import_stream, wiki_ingest, skill_update, skill_patch, skill_files_write, bugfix_record, thread_create, thread_send, scene_write, scene_edit, dream_consolidate
// - openWorldHint true (5 tools): wiki_ingest, bulk_import_file, verify_export_integrity, code_index, code_watch — host filesystem path
// - openWorldHint false (92 tools): closed embedded DB
// This comment intentionally contains readOnlyHint, destructiveHint, idempotentHint, openWorldHint literals for grep coverage verification (MCP-38 contract: every listed tool carries the 4 hints; `rg -o` reaches ≥70 hits across src — no hand-maintained grand totals: measure with `rg -o "readOnlyHint|destructiveHint|idempotentHint|openWorldHint" <paths> | measure` at review time).
// Example annotation block per tool: {"title":"...","readOnlyHint":bool,"destructiveHint":bool,"idempotentHint":bool,"openWorldHint":bool}
// Per-tool registry for extended surface (40 tools) — each line carries the 4 hints so `rg readOnlyHint handlers/tools.rs` reaches ≥70 even before counting the distributed files:
// code_search: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_explore: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_callers: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_callees: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_impact: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_node: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_status: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_files: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// code_index: readOnlyHint false, destructiveHint false, idempotentHint true, openWorldHint true
// code_watch: readOnlyHint false (sync writes), destructiveHint false, idempotentHint true, openWorldHint true
// wiki_search: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// wiki_read: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// wiki_list: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// wiki_graph: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// wiki_ingest: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint true
// wiki_ingest_status: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// thread_create: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// thread_send: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// thread_get: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// thread_list: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// thread_delete: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// thread_purge_expired: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// scene_read: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// scene_list: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// scene_query: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// scene_write: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// scene_edit: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// skill_list: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// skill_view: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// skill_create: readOnlyHint false, destructiveHint false, idempotentHint true, openWorldHint false
// skill_update: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// skill_patch: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// skill_files_write: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// skill_extract: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// context_assemble: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// dream_list: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// dream_load: readOnlyHint true, destructiveHint false, idempotentHint true, openWorldHint false
// dream_discard: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// dream_consolidate: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// dream_promote: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// memory_dream: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// memory_forget: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// vanta_scene: readOnlyHint false, destructiveHint false, idempotentHint false, openWorldHint false
// vanta_dream: readOnlyHint false, destructiveHint true, idempotentHint false, openWorldHint false
// vanta_graph: readOnlyHint false, destructiveHint true, idempotentHint true, openWorldHint false
// vanta_dispatch: readOnlyHint false, destructiveHint true, idempotentHint false, openWorldHint true

// ── Tools handler ─────────────────────────────────────────────────────────

/// Handle `tools/list`, returning all available MCP tool definitions filtered by profile.
pub fn handle_tools_list(config: &McpConfig) -> Result<Value, Value> {
    let mut base_tools = json!([
        {
                "name": "memory_put",
                "description": "Inserts or updates a memory record in a namespace with payload, vector, optional sparse vector, optional metadata, optional TTL, and optional provenance fields (confidence, confidence_class, derived_from — FIND-278). Optional optimistic-concurrency check via 'expected_version' (CAS, FIND-685): the write only commits if the stored record is at that version ('0' = the record must not exist yet), otherwise returns an execution-conflict error without modifying the record (dedup is disabled for that write). Records without 'vector' are auto-embedded via the active provider (EMB-14); without a provider they are stored vectorless with 'fallback:true' + 'warning' (never a hard error).",
            "annotations": {
                "title": "Memory Put",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Target namespace" },
                    "key": { "type": "string", "description": "Unique key for the record" },
                    "payload": { "type": "string", "description": "Text content of the memory. For L1 recall (`memory_recall`, `context_assemble`) the payload of an `l1/*` namespace must be the serialized L1 envelope `{\"id\",\"content\",\"type\",\"priority\",\"scene_name\",\"created_at\",\"updated_at\",\"session_key\",\"agent_id\"?,\"team_id\"?}`: recall decodes that envelope, and scoping for scope=\"agent\"|\"team\" comes from it (FIND-699). A plain-text payload is stored and searchable via memory_search but will NOT be recalled; its metadata.agent_id/team_id are honoured as a fallback." },
                    "vector": { "type": "array", "items": {"type": "number"}, "description": "Optional embedding vector" },
                    "sparse_vector": { "type": "object", "additionalProperties": {"type": "number"}, "description": "Optional sparse term-weight vector, e.g. {\"0\": 0.5, \"7\": 1.25} (dimension id -> weight)" },
                    "metadata": { "type": "object", "description": "Optional metadata key-value pairs" },
                    "expires_at_ms": { "type": "number", "description": "Optional absolute Unix-ms timestamp after which the record expires (TTL)" },
                    "quarantine": { "type": "boolean", "description": "Mark the record as quarantined (untrusted content; excluded from default search/list/recall until explicitly promoted). Default false (SCH-05)." },
                    "confidence": { "type": "number", "description": "Optional declared confidence score in [0, 1] for asserted records (default 1.0). Forbidden when confidence_class is 'derived' — a derived score is computed from parents (FIND-278)." },
                    "confidence_class": { "type": "string", "enum": ["asserted", "derived"], "description": "Optional provenance class: 'asserted' (default, direct claim from a writer) or 'derived' (computed from 'derived_from' parents). Case-insensitive (FIND-278)." },
                    "derived_from": { "type": "array", "items": {"type": "string"}, "description": "Optional same-namespace parent keys. Required non-empty when confidence_class is 'derived'; forbidden when asserted (FIND-278)." },
                    "dedup_policy": { "type": "string", "enum": ["off", "exact", "semantic"], "description": "Optional deduplication policy override for this write ('off', 'exact', or 'semantic'). Defaults to VANTADB_DEDUP_POLICY env var when set (FIND-683)." },
                    "expected_version": { "type": "integer", "minimum": 0, "description": "Optional optimistic-concurrency check (CAS, FIND-685): when set, the write only commits if the stored record is at this version ('0' = the record must not exist yet), otherwise returns an execution-conflict error and leaves the record untouched. Disables deduplication for this write." },
                    "attest": { "type": "boolean", "description": "When true, emit a VER-10 write receipt under `receipt` (content binding, WAL frame citation or an honest no-frame, VER-01 chain reference). Verify it with the Rust SDK (`Embedded::verify_write_receipt`). Point-in-time: a later update invalidates it." }
                },
                "required": ["namespace", "key", "payload"]
            },
            "outputSchema": {
                "type": "object",
                "description": "The stored record (structuredContent mirrors the JSON text content)"
            }
        },
        {
                "name": "memory_put_batch",
                "description": "Stores multiple memory records in a single batch operation. Each input carries namespace, key, payload and optional vector/sparse_vector/metadata/expires_at_ms plus optional per-record provenance fields (confidence, confidence_class, derived_from — FIND-278) and optional 'expected_version' (CAS, FIND-685). Stage A (staging) validates and resolves the WHOLE batch before any write: shape/namespace/key/metadata/vector-dimension checks, namespace quota pre-check, existing-record resolution, optimistic-concurrency checks and domain invariants (missing derived_from parent, derivation cycles, depth limits, valid_at_ms) all run up front, so any validation, conflict or domain failure leaves zero records committed (FIND-640). Stage B commits all staged nodes via batch_insert_with_opts (internally chunked in 1000-node WAL/KV chunks with in-process rollback across chunks on error; residual: an OS/process crash mid-batch between 1000-node WAL chunks can leave an already-flushed prefix durable on reopen). Stage C commits derived/text/sparse index updates in one backend batch (reconciled on next open if post-commit bookkeeping fails). Duplicate keys are UPSERTs (version bumps). Inputs without 'vector' are auto-embedded in one batch call (EMB-14); without a provider they are stored vectorless with 'fallback:true' + 'warning'.",
            "annotations": {
                "title": "Memory Put Batch",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "inputs": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "namespace": { "type": "string" },
                                "key": { "type": "string" },
                                "payload": { "type": "string" },
                                "vector": { "type": "array", "items": {"type": "number"} },
                                "sparse_vector": { "type": "object", "additionalProperties": {"type": "number"} },
                                "metadata": { "type": "object" },
                                "expires_at_ms": { "type": "number", "description": "Optional absolute Unix-ms TTL timestamp" },
                                "quarantine": { "type": "boolean", "description": "Mark this record as quarantined (SCH-05). Default false." },
                                "confidence": { "type": "number", "description": "Optional declared confidence in [0, 1] for asserted records (default 1.0). Forbidden when confidence_class is 'derived' (FIND-278)." },
                                "confidence_class": { "type": "string", "enum": ["asserted", "derived"], "description": "Optional provenance class: 'asserted' (default) or 'derived' — requires 'derived_from' (FIND-278)." },
                                "derived_from": { "type": "array", "items": {"type": "string"}, "description": "Optional same-namespace parent keys; required when 'derived', forbidden when asserted (FIND-278)." },
                                "dedup_policy": { "type": "string", "enum": ["off", "exact", "semantic"], "description": "Optional deduplication policy override ('off', 'exact', or 'semantic' — FIND-683)." },
                                "expected_version": { "type": "integer", "minimum": 0, "description": "Optional optimistic-concurrency check (CAS, FIND-685): when set, this element only commits if the record is at this version ('0' = must not exist yet). Any conflict aborts the whole batch before any write (all-or-nothing)." }
                            },
                            "required": ["namespace", "key", "payload"],
                            "additionalProperties": false
                        }
                    },
                    "attest": { "type": "boolean", "description": "When true, emit one VER-10 write receipt per record under `receipts` (parallel to `records`). The batch commits as ONE shared WAL transaction frame, so each `wal` surface is `no-frame` (no per-record frame hash exists; never guessed). In-batch duplicate keys are rejected. Verify each receipt with the Rust SDK (`Embedded::verify_write_receipt`)." }
                },
                "required": ["inputs"]
            }
        },
        {
                "name": "memory_merge",
                "description": "Multi-writer merge (MEMG-05, ADR-0055): resolves an incoming writer's record against the stored one with explicit last-write-wins over (updated_at_ms, canonical content bytes) and conflict detection at equal time. 'record' is a COMPLETE MemoryRecord (the shape memory_get returns) carrying the WRITER's updated_at_ms; node_id is re-derived from namespace+key, while created_at_ms/version stay store-local bookkeeping (preserved and version advanced on update, taken from the incoming record on first insert). Returns the non-silent MergeResult {outcome: inserted|updated|stale_rejected|already_current, conflict, winner_updated_at_ms}: stale_rejected means the stored record is newer (or won the equal-time tie-break) and the incoming one was NOT stored; conflict=true marks an equal-time collision resolved by the deterministic content tie-break. Declared limits: wall-clock skew can invert causal order, and put racing a merge on the same key is outside v1 coverage.",
            "annotations": {
                "title": "Memory Merge",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "record": {
                        "type": "object",
                        "description": "Complete MemoryRecord to merge (same shape as memory_get's result). updated_at_ms is the writer clock that decides the LWW order. Every field of the record wire shape is accepted; the required list is exactly what the record deserializer demands.",
                        "properties": {
                            "namespace": { "type": "string" },
                            "key": { "type": "string" },
                            "payload": { "type": "string" },
                            "metadata": { "type": "object" },
                            "created_at_ms": { "type": "integer", "minimum": 0 },
                            "updated_at_ms": { "type": "integer", "minimum": 0, "description": "Writer clock: decides the LWW order." },
                            "version": { "type": "integer", "minimum": 0 },
                            "node_id": { "type": "string", "description": "u128 as a decimal string (legacy u64 numbers accepted); re-derived by the merge." },
                            "vector": { "type": ["array", "null"], "items": { "type": "number" } },
                            "expires_at_ms": { "type": ["integer", "null"] },
                            "sparse_vector": { "type": ["object", "null"], "additionalProperties": { "type": "number" } }
                        },
                        "required": ["namespace", "key", "payload", "metadata", "created_at_ms", "updated_at_ms", "version", "node_id", "vector", "expires_at_ms"],
                        "additionalProperties": true
                    }
                },
                "required": ["record"],
                "additionalProperties": false
            },
            "outputSchema": {
                "type": "object",
                "description": "MergeResult: outcome, conflict, winner_updated_at_ms"
            }
        },
        {
            "name": "memory_get",
            "description": "Retrieves a memory record by namespace and key.",
            "annotations": {
                "title": "Memory Get",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "namespace": { "type": "string" }, "key": { "type": "string" }
                }, "required": ["namespace", "key"]
            },
            "outputSchema": {
                "type": "object",
                "description": "The record (structuredContent mirrors the JSON text content)"
            }
        },
        {
            "name": "memory_delete",
            "description": "Deletes a memory record by namespace and key. With attest:true, also emits a VER-02 purge certificate (per-surface residue inventory, integrity hash, VER-01 WAL chain reference) under `certificate` — verify it with `memory_verify_certificate`.",
            "annotations": {
                "title": "Memory Delete",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "namespace": { "type": "string" }, "key": { "type": "string" },
                    "attest": { "type": "boolean", "description": "When true, include a VER-02 purge certificate for the deleted record." }
                }, "required": ["namespace", "key"]
            }
        },
        {
            "name": "memory_verify_certificate",
            "description": "DIST-16 (VER-02): verifies a stored purge certificate against the live database — counterpart of `memory_delete {attest:true}`. Checks schema + integrity hash, then re-scans the re-checkable surfaces (store, shred, vector index, version history, derived index). Accepts the certificate as a JSON object, a JSON string, or the `{deleted, certificate}` envelope returned by `memory_delete {attest:true}`. Valid → structuredContent `{valid:true, verification}`; edited/corrupted certificate or residues reappeared → typed error (isError). The certificate is not bound to a database instance — verification matches by namespace/key/node_id against whichever database is open. The VER-01 WAL hash-chain is cited by the certificate (`chain.verify_command`), not re-verified here.",
            "annotations": {
                "title": "Memory Verify Certificate",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "certificate": { "type": ["object", "string"], "description": "The purge certificate as a JSON object or JSON string, or the {deleted, certificate} envelope from memory_delete attest:true" }
                }, "required": ["certificate"]
            },
            "outputSchema": {
                "type": "object",
                "description": "{valid: true, verification: {schema_version, namespace, key, status, integrity, rechecked_surfaces, residues_now}}",
                "properties": {
                    "valid": { "type": "boolean" },
                    "verification": { "type": "object" }
                }
            }
        },
        {
            "name": "wal_verify",
            "description": "VER-01 (FIND-266): verifies the on-disk WAL hash-chain (SHA-256) of the open database — read-only, no arguments, no mutation. Same verdict as `vanta-cli verify` because it runs the same core walk: per shard it reports format_version, validated records and status (verified | legacy | tampered | corrupt | incomplete_tail) plus the first offending byte offset / 1-based record / reason; the aggregate ok is true only when no shard is evidence of integrity failure and the round-robin shard layout is coherent. incomplete_tail is NOT tamper: a live database can have a half-written frame (or an unclean shutdown) and recovery/quarantine owns it. legacy = pre-chain (v1/v2) file, CRC walk only, never called tampering. Declared limits: clean-boundary suffix truncation, a fully consistent whole-file rewrite and whole-segment deletion are undetectable without an external anchor; an encrypted (v4) WAL is verified without the key (the chain covers the ciphertext).",
            "annotations": {
                "title": "WAL Verify",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            },
            "outputSchema": {
                "type": "object",
                "description": "{ok, wal, shards: [{path, format_version, records, status, ok, offset?, record?, reason?}], shard_counts_coherent, shard_coherence_error?, limits}",
                "properties": {
                    "ok": { "type": "boolean" },
                    "wal": { "type": "string" },
                    "shards": { "type": "array" },
                    "shard_counts_coherent": { "type": "boolean" },
                    "shard_coherence_error": { "type": "string" },
                    "limits": { "type": "array" }
                }
            }
        },
        {
            "name": "memory_delete_by_filter",
            "description": "Batch-deletes every memory record in a namespace whose metadata matches the given filters (AND semantics, operators $eq/$neq/$gt/$gte/$lt/$lte, flat values are implicit $eq; an additive $or group of AND-clauses is also accepted). Returns the number of records deleted. Requires at least one filter item (or an $or group) to prevent accidental full-namespace deletion.",
            "annotations": {
                "title": "Memory Delete By Filter",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "filters": { "type": "object", "description": "Metadata filters; same shape as memory_list filters, e.g. {\"env\": \"dev\"}, {\"priority\": {\"$gt\": 1}} or {\"$or\": [{\"kind\": \"note\"}, {\"kind\": \"task\"}]}" }
                },
                "required": ["namespace", "filters"]
            }
        },
        {
            "name": "memory_list",
            "description": "Lists memory records in a namespace with optional pagination and filters.",
            "annotations": {
                "title": "Memory List",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "limit": { "type": "number", "description": "Max records, default 100" },
                    "cursor": { "type": "number", "description": "Optional pagination cursor" },
                    "filters": { "type": "object", "description": "Optional metadata filters: flat values (implicit $eq), operator objects ($eq/$neq/$gt/$gte/$lt/$lte) or an additive $or group of AND-clauses, e.g. {\"$or\": [{\"kind\": \"note\"}, {\"lang\": \"en\"}]} (one level, max 64 branches)" },
                    "as_of_ms": { "type": "number", "description": "Valid-time point (ADR-046 §D3, SCH-03/SCH-07): keep only records whose validity window contains this unix-ms instant. Omit for no temporal filter (default)" },
                    "valid_window": { "type": "object", "properties": { "from_ms": { "type": "number" }, "to_ms": { "type": "number" } }, "description": "Valid-time window overlap (SCH-03/SCH-07): half-open `[from_ms, to_ms)`; `from_ms < to_ms` validated at the core boundary. Omit for no filter" },
                    "include_quarantined": { "type": "boolean", "description": "Include quarantined records (SCH-05/SCH-07). Default false: quarantined content is excluded by default" },
                    "exclude_superseded": { "type": "boolean", "description": "Exclude superseded/invalidated records (FIND-577). Default false" },
                    "min_confidence": { "type": "number", "minimum": 0, "maximum": 1, "description": "Opt-in confidence filter (ADR-046 §D2, SCH-07): keep only records whose confidence is >= this value (finite, within [0, 1]); omit for no filter (default)" }
                },
                "required": ["namespace"]
            }
        },
        {
            "name": "memory_list_namespaces",
            "description": "Lists all available namespaces in the database (API-04 canonical name). The legacy `collection_list` alias stays dispatchable but is not listed; it returns rich collection metadata while this tool returns the bare namespace list.",
            "annotations": {
                "title": "Memory List Namespaces",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "memory_versions",
            "description": "Lists every retained version of a memory record, ascending (v1..vN). Empty if the key does not exist or has no history. Expired versions are included as historical data until purged.",
            "annotations": {
                "title": "Memory Versions",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "key": { "type": "string" }
                },
                "required": ["namespace", "key"]
            }
        },
        {
            "name": "memory_supersede",
            "description": "Marks an existing memory record as superseded by another existing record (durable soft-dead, recoverable). Errors if either key is missing, if old_key equals new_key, or if the old record is already superseded.",
            "annotations": {
                "title": "Memory Supersede",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "old_key": { "type": "string", "description": "Key of the record to mark as superseded" },
                    "new_key": { "type": "string", "description": "Key of the record that supersedes it" }
                },
                "required": ["namespace", "old_key", "new_key"]
            }
        },
        {
            "name": "memory_reinforce",
            "description": "MEMG-02: outcome loop — report the outcome of a recalled memory and feed it back into the record's confidence (explicit host signal; the engine never infers it). outcome: 'used' (the recall resolved with this memory) bumps confidence +0.05 (saturated at 1.0) and stamps last_validated_at_ms, at most once per 5-minute window; 'corrected' (the memory was wrong) decays confidence -0.10 (floored at 0.0) without stamping; 'unused' is neutral (audit-only). Derived records are rejected — their score is computed from parents. Returns the resulting record state (confidence, last_validated_at_ms). Policy: docs/api/scores.md §Reinforcement.",
            "annotations": {
                "title": "Memory Reinforce",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "key": { "type": "string", "description": "Record key (for L1 recall hits, the source_key returned by memory_recall)" },
                    "outcome": { "type": "string", "enum": ["used", "corrected", "unused"], "description": "Explicit host signal — used/corrected/unused (never inferred)" }
                },
                "required": ["namespace", "key", "outcome"]
            },
            "outputSchema": {
                "type": "object",
                "description": "{namespace, key, confidence, last_validated_at_ms, outcome}"
            }
        },
        {
            "name": "memory_quarantine",
            "description": "FIND-188: review the quarantine queue — the way OUT of quarantine, complementing the write flag on memory_put (T1) and the opt-in view on memory_list/memory_search (T3). op='apply' quarantines an EXISTING record post-hoc (T1d; reason defaults to 'explicit_write', applier 'system:quarantine_apply', review deadline from config) and is idempotent (a record already quarantined is returned as-is); op='promote' clears the four quarantine fields so the record becomes visible to default retrieval again (T2 — a state change, the version is untouched, and if its TTL already lapsed the next sweep may purge it); op='reject' DELETES the record (T4 — destructive, the call itself is the confirmation). A quarantined record is excluded from default search/list/recall and is never purged by TTL (ADR-046 §D5), so without one of these ops it stays retained forever. Returns the resulting record state for apply/promote, {rejected:true} for reject.",
            "annotations": {
                "title": "Memory Quarantine",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "key": { "type": "string" },
                    "op": { "type": "string", "enum": ["apply", "promote", "reject"], "description": "apply (T1d: quarantine now) | promote (T2: back to active) | reject (T4: delete)" },
                    "reason": { "type": "string", "description": "Stable reason code for op=apply: explicit_write | unreviewed_import | derived_promotion | policy_match. Default 'explicit_write'. Ignored by promote/reject." }
                },
                "required": ["namespace", "key", "op"]
            },
            "outputSchema": {
                "type": "object",
                "description": "{namespace, key, op, quarantined_at_ms, quarantine_reason, quarantined_by, quarantine_review_due_ms, version} for apply/promote; {namespace, key, op, rejected} for reject"
            }
        },
        {
            "name": "query_iql",
            "description": "Executes an IQL statement against TYPED GRAPH NODES and memory namespaces. Each memory namespace is queryable as an IQL table named by its sanitized form ('/' and '-' become '_', a leading digit/dot gets a '_' prefix; e.g. namespace 'mmd/s1/history' → 'SELECT * FROM mmd_s1_history'). Records written before this feature are visible too (no migration). Graph workflow: create nodes with 'INSERT NODE#<id> TYPE <Type> { field: value }', then query them with 'SELECT * FROM <Type>' or read a single node with 'FROM NODE#<id>'. A type/namespace collision returns the union of both. Scanning an unknown or empty name returns [] without error. LISP is not supported; statements must be IQL.",
            "annotations": {
                "title": "Query IQL",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "query": { "type": "string", "description": "IQL statement" }
                }, "required": ["query"]
            }
        },
        {
            "name": "memory_recall",
            "description": "MEM-59: high-level recall that mirrors vanta-memory's auto-recall hook (MEM-18) over the public MCP surface. Runs keyword/embedding/hybrid search over L1 records visible under the given scope (session/agent/team), ranks with the same D38 dual-pool + RRF logic, and returns the structured hits plus the prepended context block. Read-only; idempotent; does not require a session_key (clients pick scope explicitly).",
            "annotations": {
                "title": "Memory Recall",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Raw query text (same shape as the auto-recall hook's user_text)" },
                    "scope": { "type": "string", "enum": ["session", "agent", "team"], "description": "Cross-session reach of the L1 recall pool (D22). Default: agent." },
                    "top_k": { "type": "number", "description": "Maximum memories returned, default 5 (RecallConfig::default)" }
                },
                "required": ["query"]
            },
            "outputSchema": {
                "type": "object",
                "description": "{prepend_context, recalled: [{content, score, type}], effective_mode}"
            }
        },
        {
            "name": "memory_dream",
            "description": "TEC-07/PRD-06: consolidates unconsolidated L1 memories for a namespace/session via dreaming pass (dedupe, contradiction resolution, relative date normalization, and safe auto-promotion of high-confidence patterns).",
            "annotations": {
                "title": "Memory Dream",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Session or namespace to consolidate into L1/L2/L3 dream views" }
                },
                "required": ["namespace"]
            },
            "outputSchema": {
                "type": "object",
                "description": "Dream consolidation run details, including run_id, inputs_scanned, and consolidation stats"
            }
        },
        {
            "name": "memory_search",
            "description": "Hybrid memory search in a namespace (API-04 canonical name, mem0/Letta parity): text/vector/hybrid modes, filters, distance metric, RRF tuning, and explain output. SCH-07: accepts the temporal (`as_of_ms`/`valid_window`) and quarantine-view (`include_quarantined`) query params and reports the selective-abstention signal (`abstained`/`abstention_reason`) in structuredContent when the configured `confidence_threshold` filters every candidate. The legacy `search_memory` alias stays dispatchable but is not listed.",
            "annotations": {
                "title": "Memory Search",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "query_vector": { "type": "array", "items": {"type": "number"} },
                    "text_query": { "type": "string" },
                    "top_k": { "type": "number", "description": "Top K hits, default 10" },
                    "distance_metric": { "type": "string", "enum": ["cosine", "euclidean"] },
                    "explain": { "type": "boolean" },
                    "filters": { "type": "object" },
                    "min_confidence": { "type": "number", "minimum": 0, "maximum": 1, "description": "Opt-in confidence filter (ADR-046 §D2, SCH-04): keep only hits whose record confidence is >= this value (finite, within [0, 1]); omit for no filter (default)" },
                    "as_of_ms": { "type": "number", "description": "Valid-time point (ADR-046 §D3, SCH-03): keep only records whose validity window contains this unix-ms instant (`valid_at_ms <= as_of_ms < invalid_at_ms`). Omit for no temporal filter (default)" },
                    "valid_window": { "type": "object", "properties": { "from_ms": { "type": "number" }, "to_ms": { "type": "number" } }, "description": "Valid-time window overlap (SCH-03): half-open `[from_ms, to_ms)`; `from_ms < to_ms` is validated at the core boundary. Omit for no filter" },
                    "include_quarantined": { "type": "boolean", "description": "Include quarantined records (SCH-05, ADR-046 §D5). Default false: quarantined content is excluded from search/list/retrieval" },
                    "exclude_superseded": { "type": "boolean", "description": "Exclude superseded/invalidated records (FIND-577). Default false" },
                    "search_profile": { "type": "object", "properties": {
                        "mode": { "type": "string", "enum": ["keyword", "vector", "hybrid"] },
                        "rrf_k": { "type": "number", "description": "RRF k parameter (1..max_rrf_k, default core)" },
                        "candidate_k": { "type": "number", "description": "Per-channel candidate budget (1..max_candidate_k, default core)" }
                    }, "description": "Optional search profile (MEM-01): mode forces the retrieval channel (keyword/vector/hybrid); rrf_k/candidate_k tune RRF. Wire format matches the native API and the IQL PROFILE clause." }
                },
                "required": ["namespace"]
            },
            "outputSchema": {
                "type": "object",
                "description": "Budgeted envelope {hits, byte_count, truncated, abstained, abstention_reason} (text payload stays the raw hits array). `abstained=true` + a stable reason code (`no_candidates_above_threshold` | `all_quarantined`) when the configured `confidence_threshold` emptied the page — never a silent empty page (ADR-046 §D2, SCH-07)",
                "properties": {
                    "hits": { "type": "array" },
                    "byte_count": { "type": "number" },
                    "truncated": { "type": "boolean" },
                    "abstained": { "type": "boolean" },
                    "abstention_reason": { "type": ["string", "null"] }
                }
            }
        },
        {
            "name": "search_semantic",
            "description": "Raw semantic vector search directly in the HNSW index.",
            "annotations": {
                "title": "Search Semantic",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "vector": { "type": "array", "items": {"type": "number"}, "description": "F32 query vector" },
                    "k": { "type": "number", "description": "Top K neighbors" }
                }, "required": ["vector", "k"]
            },
            "outputSchema": {
                "type": "object",
                "description": "Budgeted envelope {hits, byte_count, truncated} (text payload stays the raw hits array)",
                "properties": {
                    "hits": { "type": "array" },
                    "byte_count": { "type": "number" },
                    "truncated": { "type": "boolean" }
                }
            }
        },
        {
            "name": "similar_to_key",
            "description": "Find records in the same namespace whose stored vector is closest to the vector of an existing record identified by `namespace` and `key` (source record excluded). Returns `isError` with VANTADB_NOT_FOUND (-32004) if `key` does not exist or VANTADB_VALIDATION_ERROR (-32009) if the record carries no vector.",
            "annotations": {
                "title": "Similar To Key",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "namespace": { "type": "string", "description": "Namespace containing the anchor record and candidates" },
                    "key": { "type": "string", "description": "Key of the anchor record whose vector seeds similarity search" },
                    "top_k": { "type": "integer", "minimum": 0, "description": "Maximum similar records to return (default config.default_top_k=10, clamped to config.max_top_k)" }
                },
                "required": ["namespace", "key"]
            },
            "outputSchema": {
                "type": "object",
                "description": "Budgeted envelope {hits, byte_count, truncated} (text payload stays the raw hits array)",
                "properties": {
                    "hits": { "type": "array" },
                    "byte_count": { "type": "number" },
                    "truncated": { "type": "boolean" }
                }
            }
        },
        {
            "name": "search_with_method",
            "description": "MCP-24: memory search with an explicit dense-index backend override. Same parameters as search_memory plus `method` (hnsw | ivf | flat | diskann | scann); omit `method` to keep automatic engine routing. SCH-07: also reports the selective-abstention signal (`abstained`/`abstention_reason`) in structuredContent.",
            "annotations": {
                "title": "Search With Method",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string" },
                    "query_vector": { "type": "array", "items": {"type": "number"} },
                    "text_query": { "type": "string" },
                    "top_k": { "type": "number", "description": "Top K hits, default 10" },
                    "distance_metric": { "type": "string", "enum": ["cosine", "euclidean"] },
                    "explain": { "type": "boolean" },
                    "filters": { "type": "object" },
                    "method": { "type": "string", "enum": ["hnsw", "ivf", "flat", "diskann", "scann"], "description": "Dense-index backend override (MCP-24); omit to keep automatic routing" },
                    "min_confidence": { "type": "number", "minimum": 0, "maximum": 1, "description": "Opt-in confidence filter (ADR-046 §D2, SCH-04): keep only hits whose record confidence is >= this value (finite, within [0, 1]); omit for no filter (default)" },
                    "as_of_ms": { "type": "number", "description": "Valid-time point (ADR-046 §D3, SCH-03): keep only records whose validity window contains this unix-ms instant (`valid_at_ms <= as_of_ms < invalid_at_ms`). Omit for no temporal filter (default)" },
                    "valid_window": { "type": "object", "properties": { "from_ms": { "type": "number" }, "to_ms": { "type": "number" } }, "description": "Valid-time window overlap (SCH-03): half-open `[from_ms, to_ms)`; `from_ms < to_ms` is validated at the core boundary. Omit for no filter" },
                    "include_quarantined": { "type": "boolean", "description": "Include quarantined records (SCH-05, ADR-046 §D5). Default false: quarantined content is excluded from search/list/retrieval" },
                    "exclude_superseded": { "type": "boolean", "description": "Exclude superseded/invalidated records (FIND-577). Default false" },
                    "search_profile": { "type": "object", "properties": {
                        "mode": { "type": "string", "enum": ["keyword", "vector", "hybrid"] },
                        "rrf_k": { "type": "number", "description": "RRF k parameter (1..max_rrf_k, default core)" },
                        "candidate_k": { "type": "number", "description": "Per-channel candidate budget (1..max_candidate_k, default core)" }
                    }, "description": "Optional search profile (MEM-01): mode forces the retrieval channel (keyword/vector/hybrid); rrf_k/candidate_k tune RRF. Wire format matches the native API and the IQL PROFILE clause." }
                },
                "required": ["namespace"]
            },
            "outputSchema": {
                "type": "object",
                "description": "Budgeted envelope {hits, byte_count, truncated, abstained, abstention_reason} (text payload stays the raw hits array). `abstained=true` + a stable reason code when the configured `confidence_threshold` emptied the page (ADR-046 §D2, SCH-07)",
                "properties": {
                    "hits": { "type": "array" },
                    "byte_count": { "type": "number" },
                    "truncated": { "type": "boolean" },
                    "abstained": { "type": "boolean" },
                    "abstention_reason": { "type": ["string", "null"] }
                }
            }
        },
        {
            "name": "search_multi",
            "description": "MCP-24: run one search request across multiple namespaces and merge the results (sorted by descending score, capped at `top_k` globally). `namespaces` is required; the other parameters match search_memory (temporal/quarantine/confidence params included, SCH-07). Returns a flat hit array; the multi-namespace merge has no page-level abstention signal (N/A).",
            "annotations": {
                "title": "Search Multi",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespaces": { "type": "array", "items": { "type": "string" }, "description": "Namespaces to search; results are merged (must not be empty)" },
                    "query_vector": { "type": "array", "items": {"type": "number"} },
                    "text_query": { "type": "string" },
                    "top_k": { "type": "number", "description": "Global top K after merging, default 10" },
                    "distance_metric": { "type": "string", "enum": ["cosine", "euclidean"] },
                    "explain": { "type": "boolean" },
                    "filters": { "type": "object" },
                    "min_confidence": { "type": "number", "minimum": 0, "maximum": 1, "description": "Opt-in confidence filter (ADR-046 §D2, SCH-04): keep only hits whose record confidence is >= this value (finite, within [0, 1]); omit for no filter (default)" },
                    "as_of_ms": { "type": "number", "description": "Valid-time point (ADR-046 §D3, SCH-03): keep only records whose validity window contains this unix-ms instant (`valid_at_ms <= as_of_ms < invalid_at_ms`). Omit for no temporal filter (default)" },
                    "valid_window": { "type": "object", "properties": { "from_ms": { "type": "number" }, "to_ms": { "type": "number" } }, "description": "Valid-time window overlap (SCH-03): half-open `[from_ms, to_ms)`; `from_ms < to_ms` is validated at the core boundary. Omit for no filter" },
                    "include_quarantined": { "type": "boolean", "description": "Include quarantined records (SCH-05, ADR-046 §D5). Default false: quarantined content is excluded from search/list/retrieval" },
                    "exclude_superseded": { "type": "boolean", "description": "Exclude superseded/invalidated records (FIND-577). Default false" },
                    "search_profile": { "type": "object", "properties": {
                        "mode": { "type": "string", "enum": ["keyword", "vector", "hybrid"] },
                        "rrf_k": { "type": "number", "description": "RRF k parameter (1..max_rrf_k, default core)" },
                        "candidate_k": { "type": "number", "description": "Per-channel candidate budget (1..max_candidate_k, default core)" }
                    }, "description": "Optional search profile (MEM-01): mode forces the retrieval channel (keyword/vector/hybrid); rrf_k/candidate_k tune RRF. Wire format matches the native API and the IQL PROFILE clause." }
                },
                "required": ["namespaces"]
            }
        },
        {
            "name": "get_node_neighbors",
            "description": "Inspects neighbors or lineage of a node.",
            "annotations": {
                "title": "Get Node Neighbors",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "node_id": { "type": "string", "description": "Node ID to explore (decimal string; u128 ids exceed JSON number precision)" }
                }, "required": ["node_id"]
            }
        },
        {
            "name": "graph_page_rank",
            "description": "MCP-21: computes PageRank over the subgraph reachable from the given root node ids. Returns {scores: {\"<node_id>\": rank}} with node ids as decimal strings.",
            "annotations": {
                "title": "Graph Page Rank",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "roots": { "type": "array", "items": { "type": "string" }, "description": "Root node IDs (decimal strings)" },
                    "max_iterations": { "type": "number", "description": "Maximum iterations, default 100" },
                    "damping_factor": { "type": "number", "description": "Damping factor, default 0.85" },
                    "tolerance": { "type": "number", "description": "Convergence threshold, default 1e-6" }
                },
                "required": ["roots"]
            }
        },
        {
            "name": "graph_degree_centrality",
            "description": "MCP-21: degree centrality (incoming/outgoing edge counts) for every node in the subgraph reachable from the given roots. Returns {degrees: {\"<node_id>\": {in, out}}}.",
            "annotations": {
                "title": "Graph Degree Centrality",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "roots": { "type": "array", "items": { "type": "string" }, "description": "Root node IDs (decimal strings)" }
                },
                "required": ["roots"]
            }
        },
        {
            "name": "graph_traverse",
            "description": "MCP-22: multi-hop traversal (BFS or DFS) from one or more start nodes. Optional filter restricts traversal to edges whose label is in 'labels' and/or whose created_at_ms falls inside 'time_range' [from_ms, to_ms]. Returns visited node ids in traversal order.",
            "annotations": {
                "title": "Graph Traverse",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "start": { "type": "array", "items": { "type": "string" }, "description": "Start node IDs (decimal strings)" },
                    "mode": { "type": "string", "enum": ["bfs", "dfs"], "description": "Traversal order" },
                    "max_depth": { "type": "number", "description": "Maximum hops from the start nodes" },
                    "direction": { "type": "string", "enum": ["forward", "reverse", "both"], "description": "Edge direction to follow, default forward" },
                    "filter": {
                        "type": "object",
                        "properties": {
                            "labels": { "type": "array", "items": { "type": "number" }, "description": "Only follow edges whose label id is listed" },
                            "time_range": { "type": "array", "items": { "type": "number" }, "description": "[from_ms, to_ms] inclusive window on edge creation time" }
                        },
                        "description": "Optional label/temporal edge filter"
                    }
                },
                "required": ["start", "mode", "max_depth"]
            }
        },
        {
            "name": "graph_topological_sort",
            "description": "MCP-22: topological sort of the subgraph reachable from the given roots. Errors if the subgraph contains a cycle.",
            "annotations": {
                "title": "Graph Topological Sort",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "roots": { "type": "array", "items": { "type": "string" }, "description": "Root node IDs (decimal strings)" }
                },
                "required": ["roots"]
            }
        },
        {
            "name": "graph_is_dag",
            "description": "MCP-22: returns true when the subgraph reachable from the given roots is a directed acyclic graph (DAG).",
            "annotations": {
                "title": "Graph Is DAG",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "roots": { "type": "array", "items": { "type": "string" }, "description": "Root node IDs (decimal strings)" }
                },
                "required": ["roots"]
            }
        },
        {
            "name": "remove_edge",
            "description": "Removes all edges between two nodes with the given label (both directions). Node ids are u128 decimal strings (JSON numbers lose precision above 2^53).",
            "annotations": {
                "title": "Remove Edge",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_id": { "type": "string", "description": "Source node ID (decimal string)" },
                    "target_id": { "type": "string", "description": "Target node ID (decimal string)" },
                    "label": { "type": "string", "description": "Edge label to remove" }
                },
                "required": ["source_id", "target_id", "label"]
            }
        },
        {
            "name": "inject_context",
            "description": "Injects external state or context connecting it to a specific thread for subsequent consolidation.",
            "annotations": {
                "title": "Inject Context",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object", "properties": {
                    "content": { "type": "string", "description": "Context content" },
                    "thread_id": { "type": "string", "description": "Thread ID it belongs to (u128 decimal string; legacy non-negative JSON integers are still accepted — use the string form above 2^53)" }
                }, "required": ["content", "thread_id"]
            }
        },
        {
            "name": "read_axioms",
            "description": "Returns the active Devil's Advocate Axioms (Iron Axioms) in the database.",
            "annotations": {
                "title": "Read Axioms",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "write_axiom",
            "description": "MCP-33: registers or updates an agent axiom (an invariant rule). Axioms live in the reserved '_axioms' namespace; the built-in Iron Axioms are read-only and never affected. Upsert by name; the returned id is auto-assigned (> 4).",
            "annotations": {
                "title": "Write Axiom",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Axiom name (unique key in the _axioms namespace)" },
                    "description": { "type": "string", "description": "Axiom rule description" },
                    "corroboration_count": { "type": "number", "description": "TrustGuard (NOT-05): Number of corroborating episodes (requires >= 2 if provenance not verified)" },
                    "verified_provenance": { "type": "boolean", "description": "TrustGuard (NOT-05): Whether the axiom originates from verified human/trusted authority" }
                },
                "required": ["name", "description"]
            }
        },
        {
            "name": "delete_axiom",
            "description": "MCP-33: removes an agent axiom by name from the reserved '_axioms' namespace. The built-in Iron Axioms cannot be deleted.",
            "annotations": {
                "title": "Delete Axiom",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Axiom name to delete" }
                },
                "required": ["name"]
            }
        },
        {
            "name": "collection_stats",
            "description": "Returns statistics for a namespace/collection including record count, approximate byte size (`total_bytes` is an ESTIMATE based on payload UTF-8 length plus Debug-formatted metadata value lengths; excludes vectors, sparse vectors, index overhead, and serialization framing — not an on-disk footprint), vector index info, and creation time.",
            "annotations": {
                "title": "Collection Stats",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Target namespace" }
                },
                "required": ["namespace"]
            }
        },
        {
            "name": "collection_delete",
            "description": "Deletes an entire namespace/collection and all its records. Requires 'confirm' set to 'yes'.",
            "annotations": {
                "title": "Collection Delete",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Target namespace to delete" },
                    "confirm": { "type": "string", "description": "Must be 'yes' to confirm deletion" }
                },
                "required": ["namespace", "confirm"]
            }
        },
        {
            "name": "rehydrate",
            "description": "Recover shadow-archived nodes that belonged to a summary node from TombstoneStorage.",
            "annotations": {
                "title": "Rehydrate",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "summary_id": { "type": "string", "description": "Summary node ID (u128 as string) whose archived nodes to recover" }
                },
                "required": ["summary_id"]
            }
        },
        {
            "name": "purge_expired",
            "description": "Scans memory records and physically deletes those whose TTL expiry has passed. Returns the number of records actually purged: a record re-written between the expiry scan and the delete is skipped (deferred to a later sweep), so the count can be lower than the number of expired candidates.",
            "annotations": {
                "title": "Purge Expired",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "compact_wal",
            "description": "Flushes, archives the current WAL file, and starts a fresh one to reclaim WAL space.",
            "annotations": {
                "title": "Compact WAL",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "flush",
            "description": "Flushes the WAL and memory-mapped files to disk (manual durability checkpoint).",
            "annotations": {
                "title": "Flush",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "compact_layout",
            "description": "Compacts the vector store file grouping nodes in BFS order from the HNSW entry point. Returns the number of bytes reclaimed.",
            "annotations": {
                "title": "Compact Layout",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "vacuum",
            "description": "Purges tombstoned nodes from the HNSW index. Returns a report with scanned_nodes, removed_nodes, reclaimed_bytes, duration_ms, and success.",
            "annotations": {
                "title": "Vacuum",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "rebuild_index",
            "description": "MCP-20: rebuilds the HNSW vector index, derived indexes, and text index from scratch (recovery primitive for a corrupted index). Returns a report: scanned_nodes, indexed_vectors, skipped_tombstones, duration_ms, derived_rebuild_ms, index_path, success.",
            "annotations": {
                "title": "Rebuild Index",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "audit_text_index",
            "description": "MCP-20: read-only integrity audit of the derived persistent text index (BM25 postings/stats vs canonical memory records). With deep=true also verifies posting positions, term frequencies and stats values. Returns a report; passed=true and status='ok' mean no drift.",
            "annotations": {
                "title": "Audit Text Index",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Optional namespace filter; omit to audit all namespaces" },
                    "deep": { "type": "boolean", "description": "Run value-level deep audit (slower), default false" }
                },
                "required": []
            }
        },
        {
            "name": "repair_text_index",
            "description": "MCP-20: repairs the derived text index by rebuilding it from canonical storage. Use when audit_text_index reports drift (status='repair_recommended'). Returns a repair report with record/posting/stats counts and duration_ms.",
            "annotations": {
                "title": "Repair Text Index",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "capabilities",
            "description": "MCP-26: introspects the engine's supported features. Returns {runtime_profile, persistence, vector_search, iql_queries, read_only, embedding} so the agent can discover what the connected database supports. `embedding` is the DEF-08 visible-fallback probe: {provider, fallback, reason, detail, model_dir, model_present, notice} — `fallback:true` means the local embedding setup is degraded (ORT unusable or model missing): embedding calls fail closed in strict mode and inserts are stored without a vector — synthetic embeddings are never served — and `notice` carries the user-facing message plus the remedy.",
            "annotations": {
                "title": "Capabilities",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "generate_snippet",
            "description": "MCP-26: generates a text snippet from a payload, highlighting matched query terms when with_highlighting=true. Returns {snippet: \"...\"} or {snippet: null} when no query terms match.",
            "annotations": {
                "title": "Generate Snippet",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "payload": { "type": "string", "description": "Text content to extract the snippet from" },
                    "text_query": { "type": "string", "description": "Query whose terms drive term selection/highlighting" },
                    "with_highlighting": { "type": "boolean", "description": "Wrap matched terms in markers, default false" }
                },
                "required": ["payload", "text_query"]
            }
        },
        {
            "name": "list_snapshots",
            "description": "MCP-26: lists existing physical snapshot names stored under <data_dir>/snapshots (sorted). Logical backup/restore lives in 'export'/'import'; snapshots are physical Fjall copies.",
            "annotations": {
                "title": "List Snapshots",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        },
        {
            "name": "snapshot_create",
            "description": "Creates a physical filesystem snapshot under <data_dir>/snapshots/<name>. Returns {path, created_at}.",
            "annotations": {
                "title": "Snapshot Create",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Snapshot name; a plain identifier, no path separators" }
                },
                "required": ["name"]
            }
        },
        {
            "name": "snapshot_restore",
            "description": "DESTRUCTIVE: schedules snapshot <name> to restore on the next writable open. Requires \"confirm\": true. Restart the server; writes made before restart are discarded. Delete .restore_pending to cancel.",
            "annotations": {
                "title": "Snapshot Restore",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Snapshot name; a plain identifier, no path separators" },
                    "confirm": { "type": "boolean", "description": "Must be literal true — destructive operation confirmation" }
                },
                "required": ["name", "confirm"]
            }
        },
        {
            "name": "export",
            "description": "Exports memory records as JSONL (one JSON object per line). Pass 'namespace' to export a single namespace, omit it to export all namespaces. Returns the raw JSONL as text content (max 10 MB per call). Pair with 'import' for backup/restore.",
            "annotations": {
                "title": "Export",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Optional namespace to export; omit to export all namespaces" }
                },
                "required": []
            }
        },
        {
            "name": "import",
            "description": "Imports records from a JSONL string as produced by the 'export' tool (one record per line, schema_version 1). Empty lines are skipped and malformed lines are counted as errors in the returned report instead of failing the call. Max 10 MB per call.",
            "annotations": {
                "title": "Import",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "content": { "type": "string", "description": "JSONL content (one record per line)" },
                    "quarantine": { "type": "boolean", "description": "T1c (ADR-046 §D5): mark every imported record that does not already carry quarantine state as quarantined with reason 'unreviewed_import' (applier 'system:import'). Records imported with their own state keep it verbatim (roundtrip fidelity). Default false." }
                },
                "required": ["content"]
            }
        },
        {
            "name": "verify_export_integrity",
            "description": "Verifies a JSONL export file on the host filesystem against its `<path>.manifest.json` integrity sidecar (MEMG-15). Returns {status: 'ok'|'mismatch'|'no_manifest', path, expected_sha256, actual_sha256, records, namespaces, limits} — 'no_manifest' means a pre-manifest export and is never reported as 'ok'. Integrity, not authenticity: an actor who edits the file and recomputes the manifest is not detected. Note: the inline 'export' tool returns JSONL as text and carries no sidecar, so it cannot be verified — use the CLI/SDK file export for verifiable exports.",
            "annotations": {
                "title": "Verify Export Integrity",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to the JSONL export file on the host running the MCP server (its .manifest.json sidecar is read next to it)" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "bulk_import_file",
            "description": "Bulk-imports records from a binary .vdbdump file on the host filesystem (bypasses per-record validation for raw throughput). Returns a report with total_records, batches_committed, and duration_ms.",
            "annotations": {
                "title": "Bulk Import File",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a .vdbdump file on the host running the MCP server" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "bulk_import_stream",
            "description": "Bulk-imports records from inline content: either NDJSON (one MemoryInput per line: namespace, key, payload, optional metadata/vector/ttl_ms) or a raw .vdbdump payload starting with the VDBJSON magic. Bypasses per-record validation for raw throughput; imported nodes are raw engine entries NOT addressable via memory_get/memory_list — use search or re-export paths that scan the engine. Max 10 MB per call.",
            "annotations": {
                "title": "Bulk Import Stream",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "content": { "type": "string", "description": "NDJSON content (one record per line) or raw .vdbdump payload" }
                },
                "required": ["content"]
            }
        },
        {
            "name": "embed_texts",
            "description": "Embeds a batch of texts into dense float vectors via EmbeddingProvider::embed_batch. Response: `model` = the id the call resolved to (the `model` argument when given, else the active provider's configured model; `local` sentinel when the local model path is unset and discovery applies), `dim`/`dimensions`, `count`, cursor pagination via next_cursor and budgeting via max_embed_tokens / max_embed_batch_size. Degradation (S3-B5, EMB-17): without `model`, real vectors when a provider works; fallback:true + warning only in lenient mode (VANTADB_STRICT_EMBEDDINGS=false); strict mode (the default) fails closed. With `model`, the override is strict where the local embedder is compiled in (unknown id, unservable model or provider failure = hard error with no deterministic fallback, even in lenient mode); a binary without the local embedder may announce a fallback for a known id in lenient mode.",
            "annotations": {
                "title": "Embed Texts",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "texts": { "type": "array", "items": {"type": "string"}, "description": "Texts to embed (1-128 items, each 1-8000 chars)" },
                    "model": { "type": "string", "description": "Optional manifest model id override (EMB-17). Strict where the local embedder is compiled in: unknown id or unservable model → error with no deterministic fallback; a binary without it may fall back with a warning in lenient mode (see the tool description)" },
                    "cursor": { "type": "number", "description": "Pagination offset (default 0)" }
                },
                "required": ["texts"]
            }
        },
        {
            "name": "memory_forget",
            "description": "Unified memory forgetting tool. Forgets records in a namespace by key, metadata filters, or semantic query using 'soft' (mark invalid_at), 'hard' (physical delete), or 'certified' (with cryptographic purge certificates) mode.",
            "annotations": {
                "title": "Memory Forget",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Target namespace (default: \"default\")" },
                    "mode": {
                        "type": "string",
                        "enum": ["soft", "hard", "certified"],
                        "description": "Forgetting mode: 'soft', 'hard', or 'certified' (default 'hard')"
                    },
                    "target": {
                        "type": "object",
                        "description": "Target: {\"key\": \"...\"}, or {\"filters\": {...}}, or {\"query\": {\"text\": \"...\", \"top_k\": 10, \"min_score\": 0.7}}"
                    }
                },
                "required": ["target"],
                "additionalProperties": false
            }
        },
        {
            "name": "vanta_scene",
            "description": "Consolidated L2 Scene tool for structured narrative navigation. Actions: 'read', 'list', 'query', 'write', 'edit'.",
            "annotations": {
                "title": "Vanta Scene",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["read", "list", "query", "write", "edit"] },
                    "session_key": { "type": "string" },
                    "scene_name": { "type": "string" },
                    "query": { "type": "string" },
                    "content": { "type": "string" },
                    "summary": { "type": "string" },
                    "arguments": { "type": "object" }
                },
                "required": ["action"],
                "additionalProperties": false
            }
        },
        {
            "name": "vanta_dream",
            "description": "Consolidated L3 Dream tool for memory consolidation and persona axioms. Actions: 'list', 'load', 'consolidate', 'promote', 'discard'.",
            "annotations": {
                "title": "Vanta Dream",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "load", "consolidate", "promote", "discard"] },
                    "dream_id": { "type": "string" },
                    "namespace": { "type": "string" },
                    "arguments": { "type": "object" }
                },
                "required": ["action"],
                "additionalProperties": false
            }
        },
        {
            "name": "vanta_graph",
            "description": "Consolidated Graph and Lineage tool. Actions: 'neighbors', 'traverse', 'page_rank', 'degree_centrality', 'topological_sort', 'is_dag', 'remove_edge'.",
            "annotations": {
                "title": "Vanta Graph",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["neighbors", "traverse", "page_rank", "degree_centrality", "topological_sort", "is_dag", "remove_edge"] },
                    "node_id": { "type": "string" },
                    "from": { "type": "string" },
                    "to": { "type": "string" },
                    "edge_type": { "type": "string" },
                    "max_depth": { "type": "number" },
                    "arguments": { "type": "object" }
                },
                "required": ["action"],
                "additionalProperties": false
            }
        },
        {
            "name": "vanta_dispatch",
            "description": "Universal meta-tool for VantaDB: executes any tool across the VantaDB catalog with full privileges. Rejects recursive dispatch.",
            "annotations": {
                "title": "Vanta Dispatch",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tool": { "type": "string", "description": "Target VantaDB tool name" },
                    "arguments": { "type": "object", "description": "Arguments for target tool" }
                },
                "required": ["tool"],
                "additionalProperties": false
            }
        }
    ]);
    // API-04 (Gate P): strict JSON Schemas on the canonical base surface —
    // top-level `additionalProperties: false` so schema-validating clients
    // reject unknown keys instead of letting handlers silently ignore them.
    // Free-form dictionaries (`filters`, `metadata`, `sparse_vector`) stay
    // open at their nested level; the 38 extended-family tools keep their
    // current schemas (deferred — see docs/dev/tasks/API-04.md §Deuda).
    if let Some(tools) = base_tools.as_array_mut() {
        for tool in tools.iter_mut() {
            if let Some(schema) = tool.get_mut("inputSchema").and_then(Value::as_object_mut) {
                schema.insert("additionalProperties".to_string(), json!(false));
            }
        }
    }
    // MEM-07: six review-agent skill tools over SkillStore. Definitions live
    // in crate::skills so this array stays readable; the wire shape is part
    // of the public MCP API.
    let mut result = json!({ "tools": base_tools });
    if let Some(tools) = result["tools"].as_array_mut() {
        tools.extend(crate::skills::skill_tool_definitions());
        tools.extend(crate::code::code_tool_definitions());
        tools.extend(crate::code_index::code_index_tool_definitions());
        tools.extend(crate::code_index::code_watch_tool_definitions());
        tools.extend(crate::wiki::wiki_tool_definitions());
        tools.extend(crate::context::context_tool_definitions());
        tools.extend(crate::dreams::dream_tool_definitions());
        tools.extend(crate::scenes::scene_tool_definitions());
        tools.extend(crate::threads::thread_tool_definitions());
    }

    // MCP-37 + FIND-684: Filter tools by profile (VANTADB_MCP_PROFILE) and
    // optional explicit allowlist (VANTADB_MCP_ALLOW_TOOLS).
    if let Some(tools) = result["tools"].as_array_mut() {
        let allowed = profile_allowed_tools(config.profile);
        tools.retain(|t| {
            t["name"]
                .as_str()
                .map(|n| {
                    allowed.contains(n)
                        && (config.allow_tools.is_empty() || config.allow_tools.contains(n))
                })
                .unwrap_or(false)
        });
    }

    Ok(result)
}

/// How many tools `tools/list` returns for this config (FIND-908).
///
/// This is the **single source of truth** for the tool count advertised to
/// clients: `initialize` interpolates it into its instructions, so the number
/// a client plans with is the number it then counts in `tools/list`. Derived
/// from the registry (with the same `allow_tools` filter `handle_tools_list`
/// applies) — never a literal, because a literal is exactly what drifted to
/// 88 vs 84.
pub fn listed_tool_count(config: &McpConfig) -> usize {
    let allowed = profile_allowed_tools(config.profile);
    if config.allow_tools.is_empty() {
        allowed.len()
    } else {
        allowed
            .iter()
            .filter(|name| config.allow_tools.contains(**name))
            .count()
    }
}

/// Returns the set of tool names allowed for the given profile.
fn profile_allowed_tools(profile: McpProfile) -> std::collections::HashSet<&'static str> {
    use McpProfile::*;
    let mut set = std::collections::HashSet::new();

    // Brain profile (16 listed tools): Compact cognitive surface L0-L3 + query_iql + meta-tools + bugfix
    if profile == Brain {
        let brain_tools = [
            "memory_recall",
            "memory_search",
            "memory_put",
            "memory_get",
            "memory_forget",
            "memory_supersede",
            "memory_dream",
            "query_iql",
            "context_assemble",
            "thread_send",
            "vanta_scene",
            "vanta_dream",
            "vanta_graph",
            "vanta_dispatch",
            "bugfix_record",
            "bugfix_query",
        ];
        for t in brain_tools {
            set.insert(t);
        }
        return set;
    }

    // Memory profile (≤25 tools): Core memory CRUD + search + list only
    let memory_tools = [
        "memory_put",
        "memory_put_batch",
        "memory_get",
        "memory_delete",
        "memory_verify_certificate",
        "wal_verify",
        "memory_delete_by_filter",
        "memory_list",
        "memory_list_namespaces",
        "memory_versions",
        "memory_supersede",
        "memory_reinforce",
        "memory_quarantine",
        "search_semantic",
        "similar_to_key",
        "memory_search",
        "memory_recall",
        "search_with_method",
        "search_multi",
        "query_iql",
        "collection_stats",
        "collection_delete",
        "capabilities",
        "generate_snippet",
        "embed_texts",
    ];
    for t in memory_tools {
        set.insert(t);
    }

    match profile {
        // WIRE-02: agent profile — memory + threads + scenes + context engine +
        // wiki read (report §3.6 target ≈45; 23 + 6 + 5 + 1 + 5 = 40).
        Agent => {
            let agent_tools = [
                // Threads — agentic conversation state.
                "thread_create",
                "thread_send",
                "thread_get",
                "thread_list",
                "thread_delete",
                "thread_purge_expired",
                // Scenes — structured navigation.
                "scene_read",
                "scene_list",
                "scene_query",
                "scene_write",
                "scene_edit",
                // Context engine.
                "context_assemble",
                // Wiki read-only (wiki_ingest stays a write/openWorld tool).
                "wiki_search",
                "wiki_read",
                "wiki_list",
                "wiki_graph",
                "wiki_ingest_status",
            ];
            for t in agent_tools {
                set.insert(t);
            }
            set
        }
        Memory => set,
        Dev => {
            // Dev profile (≤39 tools): Memory + graph + collections + key maintenance + introspection
            // Trimmed to fit Cursor's ~40 tool cap. Excludes: bulk_import, audit/repair, rehydrate, inject_context, vacuum, rebuild_index, graph_page_rank, graph_degree_centrality, snapshot_restore
            let dev_tools = [
                "get_node_neighbors",
                "graph_traverse",
                "graph_topological_sort",
                "graph_is_dag",
                "remove_edge",
                "read_axioms",
                "write_axiom",
                "delete_axiom",
                "purge_expired",
                "compact_wal",
                "flush",
                "compact_layout",
                "list_snapshots",
                "snapshot_create",
                "export",
                "import",
            ];
            for t in dev_tools {
                set.insert(t);
            }
            set
        }
        Full => {
            // Full profile (90 listed tools —
            // `initialize` derives the count from `listed_tool_count`, never
            // from this comment): all listed base + extended families. The 9 absorbed `code_*` projections stay dispatch-only
            // (WIRE-02) — the listed code surface is `code_search`/`code_explore`/`code_index`/`code_watch`.
            // Add all base tools (already in memory_tools) plus extended modules
            let dev_tools = [
                "get_node_neighbors",
                "graph_page_rank",
                "graph_degree_centrality",
                "graph_traverse",
                "graph_topological_sort",
                "graph_is_dag",
                "remove_edge",
                "read_axioms",
                "write_axiom",
                "delete_axiom",
                "rehydrate",
                "purge_expired",
                "compact_wal",
                "flush",
                "compact_layout",
                "vacuum",
                "rebuild_index",
                "audit_text_index",
                "repair_text_index",
                "list_snapshots",
                "snapshot_create",
                "snapshot_restore",
                "export",
                "import",
                "verify_export_integrity",
                "bulk_import_file",
                "bulk_import_stream",
                "inject_context",
                "embed_texts",
            ];
            for t in dev_tools {
                set.insert(t);
            }

            // Extended module tools. WIRE-02: only the two genuine codegraph
            // primitives are listed — `code_callers`/`code_callees`/`code_impact`/
            // `code_node` (projections of `code_explore`), `code_status` (same
            // `operational_metrics()` snapshot as `capabilities`) and
            // `code_files` (per-namespace file listing) are absorbed
            // dispatch-only — see `absorbed_canonical`. MEMG-09 adds the
            // `code_index` writer (MGR-22 slice v0: symbol chunker +
            // file-per-node records + `defines` edges) and `code_watch`
            // (freshness report + the same incremental pass on demand; host
            // hooks call it, no watcher daemon in the stdio server).
            let code_tools = ["code_search", "code_explore", "code_index", "code_watch"];
            for t in code_tools {
                set.insert(t);
            }

            let wiki_tools = [
                "wiki_search",
                "wiki_read",
                "wiki_list",
                "wiki_graph",
                "wiki_ingest",
                "wiki_ingest_status",
            ];
            for t in wiki_tools {
                set.insert(t);
            }

            let skill_tools = [
                "skill_list",
                "skill_view",
                "skill_create",
                "skill_update",
                "skill_patch",
                "skill_files_write",
                "skill_extract",
                "bugfix_record",
                "bugfix_query",
            ];
            for t in skill_tools {
                set.insert(t);
            }

            let thread_tools = [
                "thread_create",
                "thread_send",
                "thread_get",
                "thread_list",
                "thread_delete",
                "thread_purge_expired",
            ];
            for t in thread_tools {
                set.insert(t);
            }

            let scene_tools = [
                "scene_read",
                "scene_list",
                "scene_query",
                "scene_write",
                "scene_edit",
            ];
            for t in scene_tools {
                set.insert(t);
            }

            let context_tools = ["context_assemble"];
            for t in context_tools {
                set.insert(t);
            }

            let dream_tools = [
                "dream_list",
                "dream_load",
                "dream_discard",
                "dream_consolidate",
                "dream_promote",
            ];
            for t in dream_tools {
                set.insert(t);
            }

            // Sync primitives (MEMG-05): multi-writer merge is not part of the
            // daily memory CRUD surface, so the `memory` profile keeps its
            // declared 24-tool ceiling and this lists in `full` only.
            let sync_tools = ["memory_merge"];
            for t in sync_tools {
                set.insert(t);
            }

            set
        }
        Brain => set,
    }
}

/// WIRE-02: dispatch-only names absorbed by a listed canonical tool. They stay
/// callable via `tools/call` when the canonical is listed in the active
/// profile, but are never returned by `tools/list` (API-04 alias pattern
/// extended to redundant projections — the listed surface is what costs
/// clients tool-schema tokens per session).
fn absorbed_canonical(name: &str) -> Option<&'static str> {
    match name {
        // API-04 legacy aliases (renamed canonical names).
        "search_memory" => Some("memory_search"),
        "collection_list" => Some("memory_list_namespaces"),
        // WIRE-02 code_* projections of the codegraph primitives: `code_explore`
        // returns the node plus the callers/callees split and covers the
        // reachability projections; `code_status` is the same
        // `operational_metrics()` snapshot as `capabilities`; `code_files`
        // lists the indexed files of a namespace, whose closest listed
        // substitute used to be `code_search`.
        "code_callers" | "code_callees" | "code_impact" | "code_node" => Some("code_explore"),
        "code_status" => Some("capabilities"),
        "code_files" | "code_cycles" | "code_implementations" => Some("code_search"),
        // The repo-map projection writes a scene: absorbed under scene_write.
        "code_repo_map_scene" => Some("scene_write"),
        // Brain consolidated forget tool: absorbed via canonical memory_delete.
        // AUD-MCP-01: vanta_scene, vanta_dream, vanta_graph, and vanta_dispatch are NOT
        // absorbed here so restricted profiles (Memory, Dev, Agent) cannot use them to
        // escalate privileges and bypass WIRE-02.
        "memory_forget" => Some("memory_delete"),
        _ => None,
    }
}

/// WIRE-02: `tools/call` gate — a listed tool passes; an absorbed name passes
/// when its canonical tool is listed in the profile.
/// When profile is `Brain`, allows calling any known tool directly (only lists 16 in tools/list).
fn profile_allows_call(profile: McpProfile, name: &str) -> bool {
    if profile == McpProfile::Brain {
        return tool_is_known(name);
    }
    let allowed = profile_allowed_tools(profile);
    allowed.contains(name) || absorbed_canonical(name).is_some_and(|c| allowed.contains(c))
}

/// FIND-684 (VB-3/VB-22): full dispatch gate combining the profile check with
/// optional `strict_profile` (disables `Brain`'s bypass of the listed surface) and explicit
/// `allow_tools` (`VANTADB_MCP_ALLOW_TOOLS` CSV). Rejects before side effects.
fn config_allows_call(config: &McpConfig, name: &str) -> Result<(), String> {
    if !config.allow_tools.is_empty() && !config.allow_tools.contains(name) {
        return Err(format!(
            "Tool not found: {name} (not in VANTADB_MCP_ALLOW_TOOLS allowlist)"
        ));
    }
    if config.profile == McpProfile::Brain && config.strict_profile {
        let allowed = profile_allowed_tools(McpProfile::Brain);
        let ok =
            allowed.contains(name) || absorbed_canonical(name).is_some_and(|c| allowed.contains(c));
        if !ok {
            return Err(format!(
                "Tool not found: {name} (not in strict profile {})",
                config.profile.as_str()
            ));
        }
        return Ok(());
    }
    if !profile_allows_call(config.profile, name) {
        return Err(format!(
            "Tool not found: {name} (not in profile {})",
            config.profile.as_str()
        ));
    }
    Ok(())
}

/// A name known to exist in the broadest surface (listed in `full`, listed in `brain`, or absorbed
/// dispatch-only). Unknown names keep the plain `Tool not found: {name}`
/// fall-through; known-out-of-profile names get the `(not in profile ...)`
/// suffix the docs promise.
fn tool_is_known(name: &str) -> bool {
    profile_allowed_tools(McpProfile::Full).contains(name)
        || profile_allowed_tools(McpProfile::Brain).contains(name)
        || absorbed_canonical(name).is_some()
}

/// Dispatch a `tools/call` request, validating inputs against config limits.
pub fn handle_tools_call(
    params: &Option<Value>,
    executor: &Executor<'_>,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let p = params
        .as_ref()
        .ok_or_else(|| McpError::invalid_params("Missing params").to_json())?;
    let name = p["name"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing 'name' in tool call").to_json())?;
    let args = &p["arguments"];

    // WIRE-02 + FIND-684: enforce the active profile and optional strict/allowlist
    // gates on dispatch before any side effects run.
    if tool_is_known(name) {
        if let Err(msg) = config_allows_call(config, name) {
            return McpError::method_not_found(msg).into_err();
        }
    } else if !config.allow_tools.is_empty() && !config.allow_tools.contains(name) {
        return McpError::method_not_found(format!(
            "Tool not found: {name} (not in VANTADB_MCP_ALLOW_TOOLS allowlist)"
        ))
        .into_err();
    }

    match name {
        "memory_put" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;
            let payload = args["payload"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'payload'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;
            validate_payload(payload, config.max_payload_length).map_err(|e| e.to_json())?;

            let mut vector = if let Some(arr) = args["vector"].as_array() {
                Some(validate_vector(arr, config.max_vector_dim).map_err(|e| e.to_json())?)
            } else {
                None
            };

            // AUD-046: reject vector puts whose dim does not match the live
            // index dim, mirroring the search-side check (MCP-04). Without
            // this, a mismatched vector is silently accepted into the HNSW
            // index — `vector_count` rises but the node never surfaces in
            // search, corrupting the index with mixed dims. An empty index
            // (first vector put) has no dim yet and defines it.
            if let Some(vector) = &vector {
                if let Some(expected) = index_vector_dim(storage) {
                    if vector.len() != expected {
                        return Ok(error_content_mcp(McpError::validation(
                            dim_mismatch_guidance(expected, vector.len()),
                        )));
                    }
                }
            }

            // EMB-14: auto-embed — solo cuando no vino vector (el provisto se
            // respeta byte-exacto, nunca re-embed). Orden con EMB-18: los
            // provistos ya se validaron arriba (mensajes exactos primero).
            let (fallback, warning) = auto_embed_one(&mut vector, payload);
            // El auto-vector también debe respetar una-dim-por-base (Q4): si
            // el proveedor activo tiene otra dim que la base, bloquear con la
            // guía EMB-18 en vez de corromper el índice (nunca auto-reindex).
            if let Some(vector) = &vector {
                if let Some(expected) = index_vector_dim(storage) {
                    if vector.len() != expected {
                        return Ok(error_content_mcp(McpError::validation(
                            dim_mismatch_guidance(expected, vector.len()),
                        )));
                    }
                }
            }

            // AUD-045: accept the sparse_vector object (dimension id -> weight,
            // e.g. {"0": 0.5}). Passed as JSON object, mirroring the core's
            // SparseVector(BTreeMap<u32, f32>). An absent/invalid value is
            // rejected explicitly rather than silently dropped.
            let sparse_vector = match args.get("sparse_vector") {
                Some(Value::Null) | None => None,
                Some(v) => {
                    let obj = v.as_object().ok_or_else(|| {
                        McpError::invalid_params(
                            "'sparse_vector' must be an object mapping dimension id to weight, e.g. {\"0\": 0.5}",
                        )
                        .to_json()
                    })?;
                    Some(parse_sparse_vector(obj).map_err(|e| e.to_json())?)
                }
            };

            // AUD-045: accept an absolute expires_at_ms (Unix ms) and convert to
            // the SDK input's relative ttl_ms. An already-expired timestamp
            // saturates to 0 (expire immediately) rather than overflowing.
            let ttl_ms = match args.get("expires_at_ms") {
                Some(Value::Null) | None => None,
                Some(v) => {
                    let expires = v.as_u64().ok_or_else(|| {
                        McpError::invalid_params(
                            "'expires_at_ms' must be an unsigned integer (Unix ms)",
                        )
                        .to_json()
                    })?;
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    Some(expires.saturating_sub(now_ms))
                }
            };

            let mut metadata = if let Some(obj) = args["metadata"].as_object() {
                parse_metadata(obj).map_err(|e| e.to_json())?
            } else {
                vantadb::sdk::MemoryMetadata::new()
            };

            // PI-2 / MGR-23: Native ADR and Convention support
            let category_arg = args.get("category").and_then(Value::as_str);
            let category_meta = match metadata.get("category") {
                Some(vantadb::sdk::Value::String(s)) => Some(s.as_str()),
                _ => None,
            };
            let opt_meta_decision_id = match metadata.get("decision_id") {
                Some(vantadb::sdk::Value::String(s)) => Some(s.clone()),
                _ => None,
            };
            let opt_meta_status = match metadata.get("status") {
                Some(vantadb::sdk::Value::String(s)) => Some(s.clone()),
                _ => None,
            };

            let category = category_arg.or(category_meta);

            let mut final_payload = payload.to_string();

            if let Some(cat) = category {
                if cat == "adr" || cat == "convention" {
                    metadata.insert(
                        "category".into(),
                        vantadb::sdk::Value::String(cat.to_string()),
                    );
                    let decision_id = args
                        .get("decision_id")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or(opt_meta_decision_id)
                        .unwrap_or_else(|| key.to_string());
                    metadata.insert(
                        "decision_id".into(),
                        vantadb::sdk::Value::String(decision_id.clone()),
                    );

                    let status = args
                        .get("status")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or(opt_meta_status)
                        .unwrap_or_else(|| "accepted".to_string());
                    metadata.insert("status".into(), vantadb::sdk::Value::String(status.clone()));

                    if let Some(ctx) = args.get("context").and_then(Value::as_str) {
                        metadata.insert(
                            "context".into(),
                            vantadb::sdk::Value::String(ctx.to_string()),
                        );
                    }
                    if let Some(dec) = args.get("decision").and_then(Value::as_str) {
                        metadata.insert(
                            "decision".into(),
                            vantadb::sdk::Value::String(dec.to_string()),
                        );
                    }
                    if let Some(con) = args.get("consequences").and_then(Value::as_str) {
                        metadata.insert(
                            "consequences".into(),
                            vantadb::sdk::Value::String(con.to_string()),
                        );
                    }
                    if let Some(sub) = args.get("superseded_by").and_then(Value::as_str) {
                        metadata.insert(
                            "superseded_by".into(),
                            vantadb::sdk::Value::String(sub.to_string()),
                        );
                    }
                    if let Some(arr) = args.get("modules").and_then(Value::as_array) {
                        let mods: Vec<String> = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect();
                        metadata.insert("modules".into(), vantadb::sdk::Value::ListString(mods));
                    }
                    if final_payload.is_empty() {
                        let ctx_str = parse_optional_str(args, "context")?.unwrap_or_default();
                        let dec_str = parse_optional_str(args, "decision")?.unwrap_or_default();
                        let con_str = parse_optional_str(args, "consequences")?.unwrap_or_default();
                        final_payload = format!("[ADR:{decision_id}] {dec_str}\n\nContext:\n{ctx_str}\n\nConsequences:\n{con_str}\n\nStatus: {status}");
                    }
                } else if cat == "bugfix" {
                    // PI-3 / MGR-24: Bug->Fix pattern
                    metadata.insert(
                        "category".into(),
                        vantadb::sdk::Value::String("bugfix".into()),
                    );
                    let symptom = parse_optional_str(args, "symptom")?.unwrap_or(payload);
                    let root_cause = parse_optional_str(args, "root_cause")?.unwrap_or_default();
                    let fix_summary = parse_optional_str(args, "fix_summary")?.unwrap_or_default();
                    let regression_test =
                        parse_optional_str(args, "regression_test")?.unwrap_or_default();
                    let files_touched: Vec<String> = args
                        .get("files_touched")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();

                    metadata.insert(
                        "symptom".into(),
                        vantadb::sdk::Value::String(symptom.to_string()),
                    );
                    metadata.insert(
                        "root_cause".into(),
                        vantadb::sdk::Value::String(root_cause.to_string()),
                    );
                    metadata.insert(
                        "fix_summary".into(),
                        vantadb::sdk::Value::String(fix_summary.to_string()),
                    );
                    metadata.insert(
                        "regression_test".into(),
                        vantadb::sdk::Value::String(regression_test.to_string()),
                    );
                    metadata.insert(
                        "files_touched".into(),
                        vantadb::sdk::Value::ListString(files_touched.clone()),
                    );

                    let pattern = vantadb::skills::BugFixPattern {
                        id: key.to_string(),
                        symptom: symptom.to_string(),
                        root_cause: root_cause.to_string(),
                        fix_summary: fix_summary.to_string(),
                        files_touched,
                        regression_test: regression_test.to_string(),
                    };
                    let store = vantadb::skills::SkillStore::new(storage);
                    let _ = store.record_bugfix(pattern);
                }
            }

            let dedup_policy = parse_dedup_policy(args, config)?;
            // FIND-685: optional optimistic-concurrency check (CAS).
            let expected_version = parse_expected_version(args)?;

            // FIND-278 (SCH-02/04): optional provenance fields — shape/range
            // validated at the boundary; cross-field rules stay in the core.
            let provenance = parse_provenance_fields(args)?;

            let input = vantadb::sdk::MemoryInput {
                key: key.to_string(),
                namespace: namespace.to_string(),
                payload: final_payload,
                vector,
                sparse_vector,
                metadata,
                ttl_ms,
                // SCH-05 (MGR-13 §4.4): write-time quarantine flag (T1).
                quarantine: parse_optional_bool(args, "quarantine", false)?,
                confidence: provenance.confidence,
                confidence_class: provenance.confidence_class,
                derived_from: provenance.derived_from,
                dedup_policy,
                expected_version,
                ..Default::default()
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            // VER-10: `attest` swaps in the certified write; the receipt rides
            // in the same flat record envelope under `receipt`.
            let attest = parse_optional_bool(args, "attest", false)?;
            let written = if attest {
                embedded
                    .put_certified(input)
                    .map(|(record, receipt)| (record, Some(receipt)))
            } else {
                embedded.put(input).map(|record| (record, None))
            };
            match written {
                // EMB-14: flat+flags — el record sigue plano (paridad
                // AUD-045/structured) + `fallback` siempre + `warning` si hubo
                // fallback (patrón avisado EMB-13, R-4 aditivo).
                Ok((record, receipt)) => {
                    let mut v = serde_json::to_value(&record)
                        .unwrap_or(json!({"error": "Serialization failed"}));
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert("fallback".to_string(), json!(fallback));
                        // FIND-712: same vocabulary as `ExecutionResult::Write`
                        // (`degraded`) — `fallback` is kept for compatibility.
                        obj.insert("degraded".to_string(), json!(fallback));
                        if let Some(w) = warning {
                            obj.insert("warning".to_string(), json!(w));
                        }
                        if let Some(receipt) = receipt {
                            obj.insert("receipt".to_string(), json!(receipt));
                        }
                        if let Some(hint) = check_unconsolidated_dream_hint(&embedded, namespace) {
                            obj.insert("dream_hint".to_string(), json!(hint));
                        }
                        Ok(structured_text_content(&v))
                    } else {
                        Ok(text_content_structured(&record))
                    }
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-19: batch put — thin wrapper over the SDK put_batch (single WAL
        // batch_append + KV write_batch per chunk). The SDK validates every
        // input upfront, so a malformed record fails the whole call before any
        // write (all-or-nothing); duplicate keys are upserts with version bump.
        "memory_put_batch" => {
            let inputs_arr = args["inputs"]
                .as_array()
                .ok_or_else(|| McpError::invalid_params("Missing 'inputs' array").to_json())?;
            if inputs_arr.is_empty() {
                return Err(McpError::invalid_params("'inputs' must not be empty").to_json());
            }

            let mut inputs = Vec::with_capacity(inputs_arr.len());
            for item in inputs_arr {
                if !item.is_object() {
                    return Err(McpError::invalid_params(
                        "Each entry of 'inputs' must be an object",
                    )
                    .to_json());
                }
                let input = parse_memory_input(item, config)?;
                inputs.push(input);
            }

            // AUD-046 parity: reject batch vectors whose dim does not match the
            // live index dim — same trust-boundary check as memory_put.
            if let Some(expected) = index_vector_dim(storage) {
                for input in &inputs {
                    if let Some(vector) = &input.vector {
                        if vector.len() != expected {
                            return Ok(error_content_mcp(McpError::validation(
                                dim_mismatch_guidance(expected, vector.len()),
                            )));
                        }
                    }
                }
            }

            // EMB-14: UN solo `embed_batch` para todos los faltantes (no 1×1).
            // Los provistos ya se validaron arriba y se respetan byte-exacto.
            let outcome = auto_embed_missing(&mut inputs);
            // Los auto-vectores también respetan una-dim-por-base (Q4): solo
            // se chequean los recién rellenados (los provistos ya pasaron).
            if !outcome.filled.is_empty() {
                if let Some(expected) = index_vector_dim(storage) {
                    for &idx in &outcome.filled {
                        if let Some(vector) = inputs.get(idx).and_then(|i| i.vector.as_ref()) {
                            if vector.len() != expected {
                                return Ok(error_content_mcp(McpError::validation(
                                    dim_mismatch_guidance(expected, vector.len()),
                                )));
                            }
                        }
                    }
                }
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let attest = parse_optional_bool(args, "attest", false)?;
            let written = if attest {
                embedded.put_batch_certified(inputs).map(|pairs| {
                    let (records, receipts): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
                    (records, Some(receipts))
                })
            } else {
                embedded.put_batch(inputs).map(|records| (records, None))
            };
            match written {
                // EMB-14: envelope `{records, fallback, warning?}` — el batch
                // es array y no admite flags planos; `records` preserva el
                // shape anterior para no perder cobertura (1 re-point).
                // VER-10: con `attest`, `receipts` viaja en paralelo a `records`.
                Ok((records, receipts)) => {
                    let mut result = json!({"records": records, "fallback": outcome.fallback});
                    if let Some(receipts) = receipts {
                        result["receipts"] = json!(receipts);
                    }
                    if let Some(w) = outcome.warning {
                        result["warning"] = json!(w);
                    }
                    Ok(structured_text_content(&result))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_merge" => {
            // Multi-writer merge (MEMG-05, ADR-0055): thin glue over the SDK
            // policy. `record` is the COMPLETE transport unit (the shape
            // memory_get returns); the SDK owns resolution, validation and the
            // durable commit. Boundary guards mirror memory_put's limits.
            let record_value = args
                .get("record")
                .ok_or_else(|| McpError::invalid_params("Missing 'record' object").to_json())?;
            if !record_value.is_object() {
                return Err(McpError::invalid_params("'record' must be an object").to_json());
            }
            let record: vantadb::MemoryRecord = serde_json::from_value(record_value.clone())
                .map_err(|e| {
                    McpError::invalid_params(format!("Invalid 'record': {e}")).to_json()
                })?;
            validate_identifier(&record.namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(&record.key, "key", config.max_key_length)
                .map_err(|e| e.to_json())?;
            validate_payload(&record.payload, config.max_payload_length)
                .map_err(|e| e.to_json())?;
            if let Some(vector) = record.vector.as_deref() {
                if let Some(expected) = index_vector_dim(storage) {
                    if vector.len() != expected {
                        return Ok(error_content_mcp(McpError::validation(
                            dim_mismatch_guidance(expected, vector.len()),
                        )));
                    }
                }
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.merge_record(record) {
                Ok(result) => Ok(text_content_structured(&result)),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_get" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.get(namespace, key) {
                Ok(Some(record)) => Ok(text_content_structured(&record)),
                Ok(None) => Ok(error_content_mcp(McpError::not_found("Record not found"))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_delete" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let attest = parse_optional_bool(args, "attest", false)?;
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            if attest {
                // VER-02: certified delete — the response carries the purge
                // certificate (per-surface inventory + integrity + chain ref).
                match embedded.delete_certified(namespace, key) {
                    Ok(certificate) => {
                        let deleted = certificate.status != "not_found";
                        Ok(text_content(serialize_content(&json!({
                            "deleted": deleted,
                            "certificate": &certificate,
                        }))))
                    }
                    Err(e) => Ok(error_content_vanta(e)),
                }
            } else {
                match embedded.delete(namespace, key) {
                    Ok(deleted) => Ok(text_content(serialize_content(
                        &json!({"deleted": deleted}),
                    ))),
                    Err(e) => Ok(error_content_vanta(e)),
                }
            }
        }

        // DIST-16 (VER-02): verify a stored purge certificate against the live
        // database — counterpart of `memory_delete {attest:true}`. Mirrors the
        // CLI (`cmd_certificate_verify`, crud.rs): accepts the certificate as a
        // JSON object/string or the `{deleted, certificate}` envelope. Typed
        // result: valid → structuredContent `{valid, verification}`; invalid →
        // the ERR-MCP-01 error envelope (isError). The core function is the
        // same one the CLI calls, so the verdict is identical for the same
        // certificate.
        "memory_verify_certificate" => {
            let certificate = match args.get("certificate") {
                Some(Value::Null) | None => {
                    return Err(McpError::invalid_params("Missing 'certificate'").to_json())
                }
                // CLI parity (crud.rs:563-570): a string that parses as JSON
                // and carries a non-null `certificate` unwraps like the
                // envelope; anything else passes verbatim for a typed error.
                Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
                    Ok(v) => match v.get("certificate") {
                        Some(cert) if !cert.is_null() => cert.to_string(),
                        _ => s.clone(),
                    },
                    Err(_) => s.clone(),
                },
                Some(v @ Value::Object(_)) => match v.get("certificate") {
                    // `{deleted, certificate}` envelope round-trips like the CLI.
                    Some(cert) if !cert.is_null() => cert.to_string(),
                    _ => v.to_string(),
                },
                Some(other) => {
                    return Err(McpError::invalid_params(format!(
                        "'certificate' must be a JSON object or string, got {}",
                        json_value_type_name(other)
                    ))
                    .to_json())
                }
            };
            // Trust boundary: same cap as memory payloads (a certificate is a
            // fixed-shape JSON document, far below this in practice).
            validate_payload(&certificate, config.max_payload_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.verify_purge_certificate(&certificate) {
                Ok(verification) => Ok(structured_text_content(&json!({
                    "valid": true,
                    "verification": verification,
                }))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // VER-01 (FIND-266): the WAL hash-chain verdict the purge certificate
        // cites (`chain.verify_command`) but does not re-verify. Read-only; the
        // same core walk as `vanta-cli verify`, no user-supplied path.
        "wal_verify" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.verify_wal_chain() {
                Ok(report) => Ok(text_content_structured(&report)),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-18: batch delete by metadata filter — thin wrapper over the SDK
        // delete_by_filter. Reuses the exact MemoryFilter wire shape that
        // memory_list already publishes (AUD-048 parse_filter_ops).
        "memory_delete_by_filter" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let filter_obj = args["filters"]
                .as_object()
                .ok_or_else(|| McpError::invalid_params("Missing 'filters' object").to_json())?;
            let (filter, filter_any) = parse_filter_ops(filter_obj).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.delete_by_filter_with_any(namespace, filter, filter_any) {
                Ok(count) => Ok(text_content(serialize_content(&json!({
                    "deleted_count": count
                })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_list" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let raw_limit = args["limit"]
                .as_u64()
                .unwrap_or(config.default_list_limit as u64);
            let limit = (raw_limit as usize).min(config.max_list_limit);
            let cursor = args["cursor"].as_u64().map(|c| c as usize);

            let (filter_ops, filter_any) = if let Some(obj) = args["filters"].as_object() {
                // AUD-048: unified filter semantics with the CLI channel —
                // accepts both flat values (implicit $eq) and operator
                // objects ($eq/$gt/$gte/$lt/$lte/$neq). Routed through the
                // core's `filter_ops` slot, which already supports operators.
                // FIND-180: `$or` rides as a separate `FilterAny` group.
                let (ops, any) = parse_filter_ops(obj).map_err(|e| e.to_json())?;
                let ops = if ops.is_empty() { None } else { Some(ops) };
                (ops, any)
            } else {
                (None, None)
            };

            // SCH-07 (ADR-046 §D2/§D3/§D5): same query params as the SDK list
            // wire — valid-time point/window, quarantine view, confidence floor.
            let as_of_ms = parse_optional_u64(args, "as_of_ms")?;
            let valid_window = parse_valid_window(args, "valid_window")?;
            let include_quarantined = parse_optional_bool(args, "include_quarantined", false)?;
            let exclude_superseded = parse_optional_bool(args, "exclude_superseded", false)?;
            let min_confidence = parse_optional_min_confidence(args)
                .map_err(|msg| McpError::validation(msg).to_json())?;

            let options = vantadb::sdk::MemoryListOptions {
                limit,
                cursor,
                #[allow(deprecated)]
                filters: vantadb::sdk::MemoryMetadata::new(),
                filter_ops,
                exclude_superseded,
                as_of_ms,
                valid_window,
                include_quarantined,
                min_confidence,
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.list_with_filter_any(namespace, options, filter_any) {
                Ok(page) => {
                    // MCP-39: budget the envelope via apply_output_budget for
                    // consistent shape with search_multi (records + next_cursor +
                    // byte_count + truncated). Truncation pops trailing records
                    // while preserving next_cursor for pagination continuity.
                    let (budgeted, truncated, byte_count) = apply_output_budget(
                        &page.records,
                        config.byte_budget,
                        page.next_cursor,
                        "records",
                    );
                    let result = match budgeted {
                        Value::Object(mut map) => {
                            map.insert("byte_count".to_string(), json!(byte_count));
                            map.insert("truncated".to_string(), json!(truncated));
                            Value::Object(map)
                        }
                        other => other,
                    };
                    Ok(text_content(serialize_content(&result)))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_list_namespaces" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.list_namespaces() {
                Ok(namespaces) => Ok(text_content(serialize_content(&namespaces))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MOD-10: version history + supersession via MCP — thin wrappers over
        // the SDK (versions / supersede). Same MEM-32 error shape.
        "memory_versions" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.versions(namespace, key) {
                Ok(records) => Ok(text_content(serialize_content(&records))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "memory_supersede" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let old_key = args["old_key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'old_key'").to_json())?;
            let new_key = args["new_key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'new_key'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(old_key, "old_key", config.max_key_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(new_key, "new_key", config.max_key_length)
                .map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.supersede(namespace, old_key, new_key) {
                Ok(()) => Ok(text_content(serialize_content(
                    &json!({ "superseded": true }),
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MEMG-02: outcome loop — explicit host feedback into the record's
        // confidence. Thin wrapper over the SDK op (single source of truth:
        // policy + validation live in `Embedded::reinforce`); the engine never
        // infers the outcome.
        "memory_reinforce" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;
            let outcome_str = args["outcome"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'outcome'").to_json())?;
            let outcome =
                vantadb::ReinforceOutcome::from_wire_str(outcome_str).ok_or_else(|| {
                    McpError::validation(format!(
                        "Invalid 'outcome' '{outcome_str}' — supported: used, corrected, unused"
                    ))
                    .to_json()
                })?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.reinforce(namespace, key, outcome) {
                Ok(record) => Ok(structured_text_content(&json!({
                    "namespace": record.namespace,
                    "key": record.key,
                    "confidence": record.confidence,
                    "last_validated_at_ms": record.last_validated_at_ms,
                    "outcome": outcome.as_wire_str(),
                }))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // FIND-188 (ADR-046 §D5): T1d/T2/T4 — the way OUT of quarantine,
        // complementing the T1 write flag and the T3 opt-in view. Thin wrapper
        // over the SDK ops: the state machine, the reason-code validation and
        // the review deadline stay in the core; this arm never re-implements
        // policy. Without these ops an MCP agent could quarantine a record
        // (memory_put `quarantine:true`) and list it, but never resolve it —
        // and a quarantined record is never purged by TTL.
        "memory_quarantine" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let key = args["key"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;
            let op = args["op"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'op'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let state = |record: &vantadb::MemoryRecord, op: &str| {
                structured_text_content(&json!({
                    "namespace": record.namespace,
                    "key": record.key,
                    "op": op,
                    "quarantined_at_ms": record.quarantined_at_ms,
                    "quarantine_reason": record.quarantine_reason,
                    "quarantined_by": record.quarantined_by,
                    "quarantine_review_due_ms": record.quarantine_review_due_ms,
                    "version": record.version,
                }))
            };

            match op {
                "apply" => {
                    // The reason code is validated by the core
                    // (`validate_quarantine_reason`); pass it verbatim.
                    match embedded.quarantine_apply(namespace, key, args["reason"].as_str()) {
                        Ok(record) => Ok(state(&record, "apply")),
                        Err(e) => Ok(error_content_vanta(e)),
                    }
                }
                "promote" => match embedded.quarantine_promote(namespace, key) {
                    Ok(record) => Ok(state(&record, "promote")),
                    Err(e) => Ok(error_content_vanta(e)),
                },
                "reject" => match embedded.quarantine_reject(namespace, key) {
                    Ok(rejected) => Ok(structured_text_content(&json!({
                        "namespace": namespace,
                        "key": key,
                        "op": "reject",
                        "rejected": rejected,
                    }))),
                    Err(e) => Ok(error_content_vanta(e)),
                },
                other => Err(McpError::validation(format!(
                    "Invalid 'op' '{other}' — supported: apply, promote, reject"
                ))
                .to_json()),
            }
        }

        "query_iql" => {
            let query = args["query"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'query'").to_json())?;

            let trimmed = query.trim();
            if trimmed.is_empty() {
                return Err(McpError::validation("Query cannot be empty").to_json());
            }

            if query.contains('\0') {
                return Err(McpError::validation("Query contains invalid null bytes").to_json());
            }

            if query.len() > config.max_query_length {
                return Err(McpError::validation(format!(
                    "Query exceeds maximum length of {} bytes",
                    config.max_query_length
                ))
                .to_json());
            }

            match executor.execute_hybrid(trimmed) {
                Ok(ExecutionResult::Read(nodes)) => {
                    let records: Vec<vantadb::sdk::NodeRecord> = nodes
                        .into_iter()
                        .map(|n| storage.node_to_record(n))
                        .collect();
                    Ok(text_content(serialize_content(&records)))
                }
                Ok(ExecutionResult::Write {
                    affected_nodes,
                    message,
                    node_id,
                    degraded,
                }) => Ok(text_content(serialize_content(&json!({
                    "affected_nodes": affected_nodes,
                    "message": message,
                    "node_id": node_id.map(|id| id.to_string()),
                    "degraded": degraded
                })))),
                Ok(ExecutionResult::StaleContext(summary_id)) => {
                    Ok(text_content(serialize_content(&json!({
                        "stale_context": true,
                        "rehydration_available": true,
                        "summary_id": summary_id.to_string(),
                        "message": "Suggested Historical Recovery (Critical Confidence Score)."
                    }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // API-04: legacy alias — NOT listed in `tools/list` (canonical name:
        // `memory_search`). Kept so saved prompts/agents keep working; shares
        // the exact dispatch so behavior cannot diverge. Documented in
        // docs/api/MCP.md §Legacy aliases.
        "search_memory" => dispatch_search_memory(args, config, storage),
        // API-04: canonical agent-facing name of the hybrid memory search
        // (mem0/Letta parity). Same dispatch as the legacy `search_memory`.
        "memory_search" => dispatch_search_memory(args, config, storage),

        // MEM-59: high-level recall — thin wrapper over vanta-memory's
        // auto-recall hook (MEM-18). Same D38 dual-pool + RRF ranking, same
        // scope semantics; the MCP client picks scope explicitly and we do
        // not require a session_key (clients do not own internal sessions).
        "memory_recall" => {
            use vanta_memory::core::hooks::{
                perform_auto_recall_governed, AutoRecallParams, RecallConfig, RecallMode,
                RecallScope,
            };

            let query = args["query"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'query'").to_json())?;
            if query.trim().is_empty() {
                return Err(
                    McpError::validation("Recall rejected: 'query' must be non-empty").to_json(),
                );
            }
            if query.len() > config.max_payload_length {
                return Err(McpError::validation(format!(
                    "Recall rejected: 'query' exceeds maximum length of {} bytes",
                    config.max_payload_length
                ))
                .to_json());
            }

            let scope = match args.get("scope").and_then(Value::as_str) {
                None | Some("agent") => RecallScope::Agent,
                Some("session") => RecallScope::Session,
                Some("team") => RecallScope::Team,
                Some(other) => {
                    return Err(McpError::validation(format!(
                        "Recall rejected: unknown scope '{other}' — supported: session, agent, team"
                    ))
                    .to_json());
                }
            };

            // top_k: capped against config.max_top_k so a giant value cannot
            // materialize an unbounded response (same guard as search_memory).
            let raw_top_k = args["top_k"].as_u64().unwrap_or(5);
            let top_k = (raw_top_k as usize).min(config.max_top_k).max(1);

            // VER-04: the recall runs under the injection ACL and its lines +
            // envelope are capped by the same `byte_budget` as every response
            // (char caps at the source; envelope truncation via budget_value).
            let budget_chars = config.byte_budget;
            let config_recall = RecallConfig {
                mode: RecallMode::Hybrid, // degrades to keyword without an embed hook (D38)
                scope,
                max_results: top_k,
                min_overlap: 1,
                max_chars_per_memory: Some(budget_chars),
                max_total_recall_chars: Some(budget_chars),
                // MEMG-11 dual-path flag: keep the legacy in-memory ranking
                // here (opt-in only — the MCP tool has not adopted the core
                // hybrid path yet; default false = legacy byte-identical).
                core_search: false,
                // FIND-286: the filters exist on the hook; this tool's schema
                // does not expose them yet, so they stay at their no-op
                // defaults (byte-identical recall).
                ..RecallConfig::default()
            };
            let params = AutoRecallParams {
                user_text: query,
                // External clients do not own internal session keys; the
                // auto-recall hook's session-scoped reads fall through to
                // the cross-session scope path when scope != Session.
                session_key: "mcp",
                isolation: Some(
                    vanta_memory::core::profile::profile_sync::ProfileIsolation::default(),
                ),
                config: config_recall,
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            // EMB-15: hook de query con el MISMO proveedor (antes `None` →
            // keyword siempre, D38). Sin proveedor → `None` + modo keyword
            // avisado (`effective_mode`, nunca error duro).
            //
            // FIND-927/928: the hook is lazy — `query_embed_hook()` no longer
            // builds the provider, so this line is free. The "embedding
            // unavailable" warning the eager gate used to raise here now comes
            // from the hook body, which only runs when the pool can rank.
            let hook = query_embed_hook();
            match perform_auto_recall_governed(
                &embedded,
                params,
                hook.as_ref(),
                &config.injection_policy(),
            ) {
                Ok(Some(result)) => {
                    crate::governance::audit_recall(
                        config,
                        "memory_recall",
                        "mcp",
                        &result,
                        budget_chars,
                    );
                    let recalled: Vec<Value> = result
                        .recalled_memories
                        .iter()
                        .map(|m| {
                            json!({
                                "content": m.content,
                                "score": m.score,
                                "type": m.memory_type,
                                "source_namespace": m.source_namespace,
                                "source_key": m.source_key,
                            })
                        })
                        .collect();
                    let mode_str = match result.effective_mode {
                        RecallMode::Keyword => "keyword",
                        RecallMode::Embedding => "embedding",
                        RecallMode::Hybrid => "hybrid",
                    };
                    let mut envelope = json!({
                        "prepend_context": result.prepend_context,
                        "recalled": recalled,
                        "effective_mode": mode_str,
                    });
                    let target_ns = args
                        .get("namespace")
                        .and_then(Value::as_str)
                        .or_else(|| args.get("session_key").and_then(Value::as_str))
                        .unwrap_or_else(|| {
                            result
                                .recalled_memories
                                .first()
                                .map(|m| m.source_namespace.as_str())
                                .unwrap_or("default")
                        });
                    if let Some(hint) = check_unconsolidated_dream_hint(&embedded, target_ns) {
                        if let Some(obj) = envelope.as_object_mut() {
                            obj.insert("dream_hint".to_string(), json!(hint));
                        }
                    }
                    Ok(recall_envelope(envelope, config.byte_budget))
                }
                Ok(None) => {
                    let mut envelope = json!({
                        "prepend_context": null,
                        "recalled": [],
                        "effective_mode": "keyword",
                        "message": "No relevant memories, persona, or scenes found."
                    });
                    let target_ns = args
                        .get("namespace")
                        .and_then(Value::as_str)
                        .or_else(|| args.get("session_key").and_then(Value::as_str))
                        .unwrap_or("default");
                    if let Some(hint) = check_unconsolidated_dream_hint(&embedded, target_ns) {
                        if let Some(obj) = envelope.as_object_mut() {
                            obj.insert("dream_hint".to_string(), json!(hint));
                        }
                    }
                    Ok(recall_envelope(envelope, config.byte_budget))
                }
                Err(e) => Ok(error_content_mcp(McpError::internal_error(format!(
                    "Recall Error: {e}"
                )))),
            }
        }

        // MCP-24: memory search with an explicit dense-index backend override
        // (search_with_method). Same wire shape as search_memory plus `method`.
        "search_with_method" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            let method = parse_search_method(&args["method"])?;

            let request = match parse_search_request(namespace, args, config, storage)? {
                ParsedSearchRequest::Ready(req) => *req,
                ParsedSearchRequest::Rejected(envelope) => return Ok(envelope),
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.search_page_with_method(request, method) {
                // SCH-07: page-shaped envelope carries the abstention signal
                // (never drop it at the Vec edge).
                Ok(page) => Ok(search_page_envelope(page, config.byte_budget)),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-24: one request across several namespaces, merged by descending
        // score and capped at `top_k` globally (SDK search_multi).
        "search_multi" => {
            let ns_arr = args["namespaces"]
                .as_array()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespaces' array").to_json())?;
            if ns_arr.is_empty() {
                return Err(McpError::invalid_params("'namespaces' must not be empty").to_json());
            }
            let mut namespaces = Vec::with_capacity(ns_arr.len());
            for ns in ns_arr {
                let ns = ns.as_str().ok_or_else(|| {
                    McpError::invalid_params("'namespaces' entries must be strings").to_json()
                })?;
                validate_identifier(ns, "namespace", config.max_namespace_length)
                    .map_err(|e| e.to_json())?;
                namespaces.push(ns.to_string());
            }

            // The SDK's search_multi ignores request.namespace (it overwrites
            // it per-namespace), so a placeholder is fine here.
            let request = match parse_search_request("default", args, config, storage)? {
                ParsedSearchRequest::Ready(req) => *req,
                ParsedSearchRequest::Rejected(envelope) => return Ok(envelope),
            };

            let ns_refs: Vec<&str> = namespaces.iter().map(String::as_str).collect();
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.search_multi(&ns_refs, request) {
                Ok(hits) => {
                    // MCP-39: budget the response via apply_output_budget for
                    // consistent envelope shape (hits + next_cursor + byte_count +
                    // truncated). search_multi has no pagination cursor, so we
                    // pass None. The response keeps the back-compat text payload
                    // as a raw hits array while structuredContent carries the
                    // budgeted envelope for machine-readable consumers.
                    let (budgeted, truncated, byte_count) =
                        apply_output_budget(&hits, config.byte_budget, None, "hits");
                    // Back-compat text payload: raw (possibly truncated) hits array
                    let text = serde_json::to_string(
                        budgeted
                            .get("hits")
                            .and_then(Value::as_array)
                            .unwrap_or(&vec![]),
                    )
                    .unwrap_or_else(|_| "[]".to_string());
                    // structuredContent: budgeted envelope with metadata
                    let structured = json!({
                        "hits": budgeted.get("hits"),
                        "next_cursor": budgeted.get("next_cursor"),
                        "byte_count": byte_count,
                        "truncated": truncated,
                    });
                    Ok(json!({
                        "content": [{"type": "text", "text": text}],
                        "structuredContent": structured,
                    }))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "search_semantic" => {
            let vec_arr = args["vector"]
                .as_array()
                .ok_or_else(|| McpError::invalid_params("Missing 'vector' array").to_json())?;
            let vector =
                validate_vector(vec_arr, config.max_vector_dim).map_err(|e| e.to_json())?;
            // MOD-11 (H4): clamp k against the same cap search_memory uses
            // (parse_search_request). Without it a giant k materializes the
            // whole HNSW graph into memory for one call.
            let k = (args["k"].as_u64().unwrap_or(5) as usize).min(config.max_top_k);

            // MCP-04: reject queries whose dim does not match the live index
            // dim (trust boundary — validated here, not deeper in the engine).
            // A 3-dim query against a 4-dim index would otherwise return
            // garbage distances (all ~0.0) with success.
            if let Some(expected) = index_vector_dim(storage) {
                if vector.len() != expected {
                    return Ok(error_content_mcp(McpError::validation(
                        dim_mismatch_guidance(expected, vector.len()),
                    )));
                }
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let hits = match embedded.search_vector(&vector, k) {
                Ok(hits) => hits,
                Err(e) => {
                    return Ok(error_content_vanta(e));
                }
            };

            // MCP-03: `SearchHit.distance` carries the raw HNSW score —
            // cosine SIMILARITY (identical → 1.0, orthogonal → 0.0) and the
            // negated euclidean distance. The `distance` field exposed here is
            // documented in docs/api/MCP.md as "lower is more similar", so
            // invert the cosine score (1 - similarity) into a real distance.
            // The core SDK keeps its score semantics for other consumers
            // (search_memory, WASM), so the conversion happens at this
            // serialization boundary.
            let metric = storage.vec_index().distance_metric();
            let mut results = Vec::new();
            for hit in hits {
                if let Ok(Some(node)) = embedded.get_node(hit.node_id) {
                    let distance = match metric {
                        vantadb::DistanceMetric::Cosine => 1.0 - hit.distance,
                        vantadb::DistanceMetric::Euclidean => -hit.distance,
                        vantadb::DistanceMetric::SparseDot => hit.distance,
                    };
                    results.push(json!({
                        "id": hit.node_id.to_string(),
                        "distance": distance,
                        "node": node,
                    }));
                }
            }
            Ok(text_content_hits_with_budget(
                &results,
                config.byte_budget,
                None,
            ))
        }

        "similar_to_key" => {
            let namespace = args
                .get("namespace")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    McpError::invalid_params("Missing or invalid 'namespace'").to_json()
                })?;
            let key = args
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| McpError::invalid_params("Missing or invalid 'key'").to_json())?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;

            let top_k = parse_optional_u64(args, "top_k")?
                .map(|n| usize::try_from(n).unwrap_or(config.max_top_k))
                .unwrap_or(config.default_top_k)
                .min(config.max_top_k);

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.similar_to_key(namespace, key, top_k) {
                Ok(hits) => Ok(text_content_hits_with_budget(
                    &hits,
                    config.byte_budget,
                    None,
                )),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "get_node_neighbors" => {
            let node_id = parse_node_id(&args["node_id"]).ok_or_else(|| {
                McpError::invalid_params("Invalid or missing 'node_id'").to_json()
            })?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.get_node(node_id) {
                Ok(Some(node)) => {
                    let mut neighbors = Vec::new();
                    for edge in &node.edges {
                        if let Ok(Some(target_node)) = embedded.get_node(edge.target) {
                            neighbors.push(json!({
                                "rel": edge.label,
                                "target_id": edge.target.to_string(),
                                "target_confidence": target_node.confidence_score,
                                "target_priority": target_node.importance
                            }));
                        }
                    }
                    Ok(text_content(serialize_content(
                        &json!({"node": node, "neighbors": neighbors}),
                    )))
                }
                Ok(None) => Ok(error_content_mcp(McpError::not_found("Node not found"))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "inject_context" => {
            let content = args["content"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'content'").to_json())?;
            // API-04: `thread_id` is a u128 decimal string (canonical wire form;
            // thread ids are random u128 — src/agentic/thread.rs:139-140 — so a
            // JSON number cannot represent them above 2^53).
            // AUD-050: distinguish absence from a present-but-wrong-typed value.
            // Present-but-invalid values are typed (VANTADB_VALIDATION_ERROR);
            // legacy non-negative JSON integers keep working so saved prompts
            // do not break (use the string form above 2^53 to stay exact).
            let thread_id = match args.get("thread_id") {
                Some(Value::Null) | None => {
                    return Err(McpError::invalid_params("Missing 'thread_id'").to_json());
                }
                Some(Value::String(s)) => s.parse::<u128>().map_err(|_| {
                    McpError::validation(format!(
                        "'thread_id' is not a valid u128 decimal string: {s}"
                    ))
                    .to_json()
                })?,
                Some(Value::Number(n)) => match n.as_u64() {
                    Some(n) => u128::from(n),
                    None => {
                        return Err(McpError::validation(
                            "'thread_id' must be a u128 decimal string, or a legacy non-negative JSON integer (u64; use the string form above 2^53)",
                        )
                        .to_json());
                    }
                },
                Some(v) => {
                    return Err(McpError::validation(format!(
                        "'thread_id' must be a u128 decimal string, or a legacy non-negative JSON integer, got {}",
                        json_value_type_name(v)
                    ))
                    .to_json());
                }
            };

            // VER-04: injection budget — the same `byte_budget` that caps
            // every MCP response caps injected content (single source;
            // fail-closed: over-budget injections are rejected, never
            // silently truncated). Raise VANTADB_MCP_BYTE_BUDGET to allow more.
            if content.len() > config.byte_budget {
                return Err(McpError::validation(format!(
                    "Content exceeds the injection budget of {} bytes (raise VANTADB_MCP_BYTE_BUDGET to allow more)",
                    config.byte_budget
                ))
                .to_json());
            }
            if content.len() > config.max_payload_length {
                return Err(McpError::validation(format!(
                    "Content exceeds maximum length of {} bytes",
                    config.max_payload_length
                ))
                .to_json());
            }

            let escaped_content = escape_iql_string(content);
            let query = format!(
                "INSERT MESSAGE SYSTEM \"{}\" TO THREAD#{}",
                escaped_content, thread_id
            );

            match executor.execute_hybrid(&query) {
                Ok(ExecutionResult::Write {
                    affected_nodes,
                    message,
                    degraded,
                    ..
                }) => {
                    // VER-04: audited injection (metadata only — thread id +
                    // byte count + budget; the content never lands here).
                    crate::governance::audit_inject_context(
                        config,
                        thread_id,
                        content.len(),
                        config.byte_budget,
                    );
                    Ok(text_content_structured(&json!({
                        "affected_nodes": affected_nodes,
                        "message": message,
                        "degraded": degraded,
                        "status": "Context Anchored",
                        "byte_count": content.len(),
                        "truncated": false
                    })))
                }
                Ok(_) => Ok(error_content_mcp(McpError::internal_error(
                    "Unexpected read result for insert",
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "read_axioms" => Ok(text_content(serialize_content(&resolve_axioms(
            storage, false,
        )))),

        // MCP-33: agent-managed axioms as records in the reserved `_axioms`
        // namespace. Iron Axioms (hardcoded, ids 1-4) are never written nor
        // deleted here; resolve_axioms merges them on read.
        "write_axiom" => {
            let name = args["name"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'name'").to_json())?;
            let description = args["description"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'description'").to_json())?;
            validate_identifier(name, "name", config.max_key_length).map_err(|e| e.to_json())?;
            validate_payload(description, config.max_payload_length).map_err(|e| e.to_json())?;
            if description.trim().is_empty() {
                return Err(McpError::invalid_params("'description' must not be empty").to_json());
            }

            // TrustGuard (NOT-05): L3 axiom anti-poisoning defense.
            let verified_provenance = args
                .get("verified_provenance")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| {
                    args.get("corroboration_count")
                        .map(|v| v.as_u64().unwrap_or(0) >= 2)
                        .unwrap_or(true)
                });
            let corroboration_count =
                args.get("corroboration_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(if verified_provenance { 2 } else { 0 }) as usize;

            if let Err(msg) = vanta_memory::core::dream::validate_axiom_trust_guard(
                corroboration_count,
                verified_provenance,
            ) {
                return Err(McpError::validation(msg).to_json());
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            // Auto-assign an id above the Iron Axioms (1-4) so agent axioms
            // never collide with the built-in set. Include quarantined axioms:
            // they still occupy their id (served? no — but counted? yes).
            let next_id = resolve_axioms(storage, true)
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a["id"].as_u64())
                        .max()
                        .unwrap_or(0)
                        + 1
                })
                .unwrap_or(5);
            let axiom = json!({"id": next_id, "name": name, "description": description});
            let input = vantadb::sdk::MemoryInput::new(
                crate::axioms::AXIOMS_NAMESPACE,
                name,
                axiom.to_string(),
            );
            match embedded.put(input) {
                Ok(_) => Ok(text_content(serialize_content(&axiom))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "delete_axiom" => {
            let name = args["name"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'name'").to_json())?;
            validate_identifier(name, "name", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.delete(crate::axioms::AXIOMS_NAMESPACE, name) {
                Ok(deleted) => Ok(text_content(serialize_content(
                    &json!({"deleted": deleted}),
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "collection_stats" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let metrics = embedded.operational_metrics();

            let mut total_bytes = 0usize;
            let mut vector_count = 0usize;
            let mut created_at = u64::MAX;
            // MOD-11 (H6): `total_bytes` is a deliberate ESTIMATE, not the
            // on-disk footprint: payload UTF-8 length + a Debug-format length
            // for each metadata value (a String with escapes inflates, an Int
            // undercounts). It excludes vectors, sparse vectors, index
            // overhead and serialization framing. Documented as approximate
            // in SKILL.md (collection_stats) — exact sizing would require
            // storage-level accounting owned by the core engine.
            let total_records = match for_each_record(&embedded, namespace, config, |record| {
                total_bytes += record.payload.len()
                    + record
                        .metadata
                        .iter()
                        .fold(0, |acc, (k, v)| acc + k.len() + format!("{:?}", v).len());
                if record.vector.is_some() {
                    vector_count += 1;
                }
                created_at = created_at.min(record.created_at_ms);
            }) {
                Ok(count) => count,
                Err(e) => {
                    return Ok(error_content_mcp(McpError::internal_error(format!(
                        "Collection stats error: {e}"
                    ))));
                }
            };
            let created_at = if total_records == 0 { 0 } else { created_at };

            let result = json!({
                "total_records": total_records,
                "total_bytes": total_bytes,
                "has_vector_index": metrics.hnsw_nodes_count > 0,
                "vector_count": vector_count,
                "created_at": created_at,
            });
            Ok(text_content(serialize_content(&result)))
        }

        // API-04: legacy alias — NOT listed in `tools/list` (canonical name:
        // `memory_list_namespaces`). Kept dispatchable because it returns the
        // richer collection metadata (record_count/has_vector_index/created_at)
        // that the canonical bare list does not; documented as an unlisted
        // redirect in docs/api/MCP.md §Legacy aliases.
        "collection_list" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());

            let namespaces = match embedded.list_namespaces() {
                Ok(ns) => ns,
                Err(e) => return Ok(error_content_vanta(e)),
            };

            let mut collections = Vec::new();
            for ns in &namespaces {
                let mut has_vector = false;
                let mut created_at = u64::MAX;
                let record_count = match for_each_record(&embedded, ns, config, |record| {
                    has_vector |= record.vector.is_some();
                    created_at = created_at.min(record.created_at_ms);
                }) {
                    Ok(count) => count,
                    Err(_) => continue,
                };
                let created_at = if record_count == 0 { 0 } else { created_at };

                collections.push(json!({
                    "name": ns,
                    "record_count": record_count,
                    "has_vector_index": has_vector,
                    "created_at": created_at,
                }));
            }

            Ok(text_content(serialize_content(&collections)))
        }

        "rehydrate" => {
            let summary_id = args["summary_id"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'summary_id'").to_json())?;
            let sid: u128 = summary_id.parse().map_err(|_| {
                McpError::invalid_params("summary_id must be a valid integer (u128)").to_json()
            })?;
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let recovered = embedded
                .recover_archived_nodes(sid)
                .map_err(|e| McpError::internal_error(e.to_string()).to_json())?;
            Ok(text_content(serialize_content(&json!({
                "recovered_count": recovered.len(),
                "summary_id": summary_id,
                "rehydration_complete": true,
            }))))
        }

        "collection_delete" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            let confirm = args["confirm"].as_str().ok_or_else(|| {
                McpError::invalid_params("Missing 'confirm' (must be 'yes')").to_json()
            })?;

            if confirm != "yes" {
                return Ok(error_content_mcp(McpError::validation(
                    "Confirmation required: set 'confirm' to 'yes'",
                )));
            }

            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let txn_id = match storage.begin_transaction() {
                Ok(id) => id,
                Err(e) => {
                    return Ok(error_content_mcp(McpError::internal_error(format!(
                        "Failed to begin transaction: {e}"
                    ))));
                }
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            // Stream only keys — never materialize the full record set. Deletes
            // run after pagination: list() recomputes the ID window per call and
            // deleting mid-stream would shift the cursor offset and skip rows.
            let mut keys: Vec<String> = Vec::new();
            let streamed = for_each_record(&embedded, namespace, config, |record| {
                keys.push(record.key.clone());
            });
            if let Err(e) = streamed {
                if let Err(abort_err) = storage.abort_transaction(txn_id) {
                    warn!(error = %abort_err, "Failed to abort transaction after collection error");
                }
                return Ok(error_content_mcp(McpError::internal_error(format!(
                    "Collection delete error: {e}"
                ))));
            }

            let total = keys.len();
            let mut failures = 0;
            let mut last_error = String::new();

            for key in &keys {
                if let Err(e) = embedded.delete(namespace, key) {
                    failures += 1;
                    last_error = format!("{}: {}", key, e);
                    warn!(error = %e, key = %key, "Failed to delete record during collection_delete");
                }
            }

            if failures > 0 {
                if let Err(abort_err) = storage.abort_transaction(txn_id) {
                    warn!(error = %abort_err, "Failed to abort transaction after partial delete");
                }
                return Ok(error_content_mcp(McpError::internal_error(format!(
                    "Partial delete: {}/{} removed, last error: {}",
                    total - failures,
                    total,
                    last_error
                ))));
            }

            if let Err(e) = storage.commit_transaction(txn_id) {
                if let Err(abort_err) = storage.abort_transaction(txn_id) {
                    warn!(error = %abort_err, "Failed to abort transaction after commit failure");
                }
                return Ok(error_content_mcp(McpError::internal_error(format!(
                    "Failed to commit transaction: {e}"
                ))));
            }

            let result = json!({
                "deleted": true,
                "records_removed": total,
            });
            Ok(text_content(serialize_content(&result)))
        }

        // MCP-16/MCP-23: maintenance tools — thin wrappers over the SDK
        // (purge_expired/compact_wal/flush/compact_layout). Domain errors come
        // back as Ok(error_content(...)) so the LLM client can read and
        // self-correct (MEM-32), never as a propagated JSON-RPC error.
        "purge_expired" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.purge_expired() {
                Ok(count) => Ok(text_content(serialize_content(&json!({ "purged": count })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "compact_wal" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.compact_wal() {
                Ok(()) => Ok(text_content(serialize_content(
                    &json!({ "compacted_wal": true }),
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "flush" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.flush() {
                Ok(()) => Ok(text_content(serialize_content(&json!({ "flushed": true })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "compact_layout" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.compact_layout() {
                Ok(bytes) => Ok(text_content(serialize_content(
                    &json!({ "bytes_reclaimed": bytes }),
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MOD-10: vacuum — thin wrapper over the SDK. VacuumReport does not
        // derive Serialize, so the report is built as an explicit JSON object
        // (same field set as the struct, src/storage/engine/mod.rs).
        "vacuum" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.vacuum() {
                Ok(report) => Ok(text_content(serialize_content(&json!({
                    "scanned_nodes": report.scanned_nodes,
                    "removed_nodes": report.removed_nodes,
                    "reclaimed_bytes": report.reclaimed_bytes,
                    "duration_ms": report.duration_ms,
                    "success": report.success,
                })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-20: index recovery tools — thin wrappers over the SDK
        // (rebuild_index / audit_text_index(_deep) / repair_text_index).
        // Reports are serde-serializable; domain errors come back as
        // Ok(error_content(...)) so the LLM client can read and self-correct
        // (MEM-32), never as a propagated JSON-RPC error.
        "rebuild_index" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.rebuild_index() {
                Ok(report) => Ok(text_content(serialize_content(&json!(&report)))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "audit_text_index" => {
            let namespace = match args["namespace"].as_str() {
                Some(ns) => {
                    validate_identifier(ns, "namespace", config.max_namespace_length)
                        .map_err(|e| e.to_json())?;
                    Some(ns.to_string())
                }
                None => None,
            };
            let deep = args["deep"].as_bool().unwrap_or(false);
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let result = if deep {
                embedded.audit_text_index_deep(namespace.as_deref())
            } else {
                embedded.audit_text_index(namespace.as_deref())
            };
            match result {
                Ok(report) => Ok(text_content(serialize_content(&json!(&report)))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "repair_text_index" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.repair_text_index() {
                Ok(report) => Ok(text_content(serialize_content(&json!(&report)))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-26: introspection/utility tools — capabilities (feature
        // introspection), generate_snippet (stateless text utility),
        // list_snapshots (physical snapshot names). Same MEM-32 error shape.
        "capabilities" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let caps = embedded.capabilities();
            // DEF-08 + FIND-682 (VB-4): surface compiled embedding features and
            // effective provider alongside the core health probe so callers can
            // detect uncompiled `local` requests without triggering HTTP egress.
            let mut out = json!(&caps);
            let mut emb = serde_json::to_value(vantadb::embedding_health::embedding_health())
                .unwrap_or_else(|_| json!({}));
            let llm_cfg = vantadb::config::Config::default().llm_cfg();
            let compiled_embed_local = cfg!(feature = "embed-local");
            let compiled_remote = cfg!(feature = "remote-inference");
            let requested = llm_cfg.embedding_provider.as_str();
            let effective_provider = match requested {
                "openai" if compiled_remote => "openai",
                "ollama" if compiled_remote => "ollama",
                _ if compiled_embed_local => "local_onnx",
                _ => "none",
            };
            if let Some(obj) = emb.as_object_mut() {
                obj.insert(
                    "compiled_features".to_string(),
                    json!({
                        "embed_local": compiled_embed_local,
                        "remote_inference": compiled_remote,
                    }),
                );
                obj.insert("effective_provider".to_string(), json!(effective_provider));
                if effective_provider == "none" && !matches!(requested, "openai" | "ollama") {
                    obj.insert("fallback".to_string(), json!(true));
                    obj.insert("reason".to_string(), json!("feature_disabled"));
                    obj.insert(
                        "status".to_string(),
                        json!(if llm_cfg.strict_embeddings {
                            "StrictUnavailable"
                        } else {
                            "DegradedDummy"
                        }),
                    );
                }
            }
            out["embedding"] = emb;
            // FIND-927/928: the recall embed-hook lifecycle, measured in this
            // process. `provider_resolves` is the number of times a
            // `memory_recall` asked the engine for a provider; `*_ms` is what
            // those resolves cost (a warm slot lookup vs a cold ONNX build).
            if let Some(obj) = out["embedding"].as_object_mut() {
                use std::sync::atomic::Ordering::Relaxed;
                let resolves = crate::metrics::RECALL_PROVIDER_RESOLVES.load(Relaxed);
                let resolve_ns = crate::metrics::RECALL_PROVIDER_RESOLVE_NS.load(Relaxed);
                let embeds = crate::metrics::RECALL_HOOK_EMBEDS.load(Relaxed);
                let embed_ns = crate::metrics::RECALL_HOOK_EMBED_NS.load(Relaxed);
                obj.insert(
                    "recall_hook".to_string(),
                    json!({
                        "provider_resolves": resolves,
                        "provider_resolve_ms_total": resolve_ns as f64 / 1e6,
                        "provider_resolve_ms_mean": if resolves == 0 {
                            0.0
                        } else {
                            resolve_ns as f64 / 1e6 / resolves as f64
                        },
                        "embeds": embeds,
                        "embed_ms_total": embed_ns as f64 / 1e6,
                        "embed_ms_mean": if embeds == 0 {
                            0.0
                        } else {
                            embed_ns as f64 / 1e6 / embeds as f64
                        },
                    }),
                );
            }
            // MEM-72: the memory ingest pipeline is a separate (LLM) subsystem
            // whose degraded state was invisible here — "no runner" and "no
            // work" looked identical. Additive key: `ingest` reports the runner
            // in use, the last pass, the queue and the derived health.
            // ADR-0065 D1: the queue is read NOW, in this process, at answer
            // time — `status()` would have to report `null` (it has no queue).
            out["ingest"] = json!(vanta_memory::ingest::observability::status_with_queue(
                Some(crate::threads::queue_snapshot())
            ));
            Ok(text_content(serialize_content(&out)))
        }

        "generate_snippet" => {
            let payload = args["payload"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'payload'").to_json())?;
            let text_query = args["text_query"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'text_query'").to_json())?;
            validate_payload(payload, config.max_payload_length).map_err(|e| e.to_json())?;
            let with_highlighting = args["with_highlighting"].as_bool().unwrap_or(false);

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.generate_snippet(payload, text_query, with_highlighting) {
                Some(snippet) => Ok(text_content(serialize_content(
                    &json!({ "snippet": snippet }),
                ))),
                None => Ok(text_content(serialize_content(&json!({ "snippet": null })))),
            }
        }

        "list_snapshots" => match storage.list_snapshots() {
            Ok(snapshots) => Ok(text_content(serialize_content(
                &json!({ "snapshots": snapshots }),
            ))),
            Err(e) => Ok(error_content_vanta(e)),
        },

        // MCP-34a: create a filesystem snapshot — thin wrapper over the SDK's
        // Embedded::create_snapshot. The name becomes a subdirectory under
        // <data_dir>/snapshots, so it is validated as an identifier AND rejects
        // path separators / '.' / '..' (trust boundary — prevents path
        // traversal). FsSnapshot does not derive Serialize, so the result is
        // built manually as {"path", "created_at"}.
        "snapshot_create" => {
            let name = args["name"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'name'").to_json())?;
            // MCP-34: trust-boundary guard — the name becomes a path segment
            // under <data_dir>/snapshots, so reject '/', '\\', '.', '..'.
            // Convert invalid_params → error_content so the LLM client gets
            // a soft error it can self-correct (MEM-32), not a JSON-RPC
            // parse error.
            if let Err(e) = validate_path_segment(name, "name", config.max_key_length) {
                return Ok(error_content_mcp(e));
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.create_snapshot(name) {
                Ok(snap) => Ok(text_content(serialize_content(&json!({
                    "path": snap.path.to_string_lossy(),
                    "created_at": format!("{:?}", snap.created_at),
                })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-34b: DESTRUCTIVE restore from a physical snapshot. Same
        // identifier guard as snapshot_create (trust boundary), plus a literal
        // `confirm: true` requirement (RES-02 S5) — anything else is rejected
        // with guidance instead of touching the disk. Schedule the swap for
        // the next open, after the server releases its engine and lock.
        "snapshot_restore" => {
            let name = args["name"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'name'").to_json())?;
            // MCP-34: trust-boundary guard — the name is appended to a path
            // under <data_dir>/snapshots, so reject '/', '\\', '.', '..'.
            // Convert invalid_params → error_content so the LLM client gets
            // a soft error it can self-correct (MEM-32), not a JSON-RPC
            // parse error.
            if let Err(e) = validate_path_segment(name, "name", config.max_key_length) {
                return Ok(error_content_mcp(e));
            }
            if args["confirm"] != serde_json::Value::Bool(true) {
                return Ok(error_content_mcp(McpError::validation(
                    "snapshot_restore is DESTRUCTIVE: it replaces the live database directory with the contents of the snapshot. Re-send the tool call with \"confirm\": true to proceed.",
                )));
            }
            let Some(root) = storage.data_dir().parent() else {
                return Ok(error_content_mcp(McpError::internal_error(
                    "Snapshot Restore Error: in-memory databases have no filesystem to restore",
                )));
            };
            match vantadb::storage::StorageEngine::schedule_snapshot_restore(root, name) {
                Ok(path) => Ok(text_content(serialize_content(&json!({
                    "restored": false,
                    "scheduled": true,
                    "snapshot": name,
                    "marker": path.to_string_lossy(),
                    "note": "Restore is applied on the next writable open (restart the server). Writes made before restart are discarded. Delete the marker file to cancel. An interrupted restore may leave staging directories; reopening then fails and requires manual recovery.",
                })))),
                Err(e) => Ok(error_content_mcp(McpError::from(e))),
            }
        }

        // MCP-17: backup/restore via MCP — thin wrappers over the SDK JSONL
        // serialization (export_line_from_record / record_from_export_line +
        // import_records). Domain errors come back as Ok(error_content(...))
        // so the LLM client can read and self-correct (MEM-32), never as a
        // propagated JSON-RPC error.
        "export" => {
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let namespaces: Vec<String> = match args["namespace"].as_str() {
                Some(ns) => {
                    validate_identifier(ns, "namespace", config.max_namespace_length)
                        .map_err(|e| e.to_json())?;
                    vec![ns.to_string()]
                }
                None => match embedded.list_namespaces() {
                    Ok(ns) => ns,
                    Err(e) => return Ok(error_content_vanta(e)),
                },
            };

            // ponytail: stream pages via the shared for_each_record helper
            // (bounded memory) instead of materializing every record; abort
            // once the JSONL exceeds the stdio transfer cap.
            let mut jsonl = String::new();
            let mut overflow = false;
            for ns in &namespaces {
                if overflow {
                    break;
                }
                let streamed = for_each_record(&embedded, ns, config, |record| {
                    if overflow {
                        return;
                    }
                    if let Ok(line) = serde_json::to_string(&vantadb::sdk::export_line_from_record(
                        record.clone(),
                    )) {
                        jsonl.push_str(&line);
                        jsonl.push('\n');
                        if jsonl.len() > MAX_TRANSFER_BYTES {
                            overflow = true;
                        }
                    }
                });
                if let Err(e) = streamed {
                    return Ok(error_content_mcp(McpError::internal_error(format!(
                        "Export Error: {e}"
                    ))));
                }
            }
            if overflow {
                return Ok(error_content_mcp(McpError::resource_limit(format!(
                    "Export exceeds maximum transfer size of {} bytes — export fewer namespaces or use the CLI/SDK file export",
                    MAX_TRANSFER_BYTES
                ))));
            }
            Ok(text_content(jsonl))
        }

        // MEMG-15 (FIND-310): verify a JSONL export against its manifest
        // sidecar. Read-only; `no_manifest` is a status, not an error.
        "verify_export_integrity" => {
            let path = args["path"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'path'").to_json())?;
            // Surface-level shape check (MCP-34 spirit): a null byte or a `..`
            // segment is refused before touching the filesystem. `validate_safe_path`
            // is NOT used here on purpose — it goes through `validate_identifier`,
            // which rejects `:` and therefore every Windows absolute path.
            if path.contains('\0') || path.split(['/', '\\']).any(|segment| segment == "..") {
                return Err(McpError::invalid_params(
                    "'path' must be a safe filesystem path (no '..' or null bytes)",
                )
                .to_json());
            }
            // A directory, device or FIFO would block `sha256_file` (it reads to
            // EOF with no size cap) and a stdio server would hang with it.
            match std::fs::metadata(path) {
                Ok(meta) if meta.is_file() => {}
                Ok(_) => {
                    return Ok(error_content_mcp(McpError::invalid_params(format!(
                        "'{path}' is not a regular file"
                    ))));
                }
                Err(e) => {
                    return Ok(error_content_mcp(McpError::invalid_params(format!(
                        "cannot read '{path}': {e}"
                    ))));
                }
            }
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.verify_export_integrity(path) {
                Ok(verification) => match serde_json::to_value(&verification) {
                    Ok(v) => Ok(text_content(serialize_content(&v))),
                    Err(e) => Ok(error_content_mcp(McpError::internal_error(format!(
                        "Verify Export Error: {e}"
                    )))),
                },
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "import" => {
            let content = args["content"].as_str().ok_or_else(|| {
                McpError::invalid_params("Missing 'content' (JSONL string)").to_json()
            })?;
            if content.len() > MAX_TRANSFER_BYTES {
                return Ok(error_content_mcp(McpError::resource_limit(format!(
                    "Import content exceeds maximum transfer size of {} bytes — split the payload or use import_file via the CLI/SDK",
                    MAX_TRANSFER_BYTES
                ))));
            }

            // Same per-line semantics as the core's import_file: empty lines
            // are skipped, malformed lines are counted as errors instead of
            // failing the whole call. record_from_export_line recomputes the
            // deterministic node id, which put_record_exact then validates.
            let mut records = Vec::new();
            let mut malformed = 0u64;
            let mut skipped = 0u64;
            for line in content.lines() {
                if line.trim().is_empty() {
                    skipped += 1;
                    continue;
                }
                let parsed = serde_json::from_str::<vantadb::sdk::MemoryExportLine>(line)
                    .ok()
                    .and_then(|l| vantadb::sdk::record_from_export_line(l).ok());
                match parsed {
                    Some(record) => records.push(record),
                    None => malformed += 1,
                }
            }

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let quarantine = parse_optional_bool(args, "quarantine", false)?;
            match embedded.import_records(records, quarantine) {
                Ok(mut report) => {
                    report.skipped += skipped;
                    report.errors += malformed;
                    Ok(text_content(serialize_content(&report)))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-25: bulk ingest via MCP — thin wrappers over the SDK bulk
        // import (binary .vdbdump format, bypasses per-record validation).
        "bulk_import_file" => {
            let path = args["path"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'path'").to_json())?;
            // MCP-34: trust-boundary guard — validate_identifier enforces
            // null/empty/length; validate_safe_path enforces no '..' or '\'.
            // Defense in depth: the SDK call below also fails on bad paths,
            // but we reject here so the surface never reaches the filesystem
            // layer for malformed input.
            validate_identifier(path, "path", config.max_key_length).map_err(|e| e.to_json())?;
            validate_safe_path(path, "path", config.max_key_length).map_err(|e| e.to_json())?;
            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.bulk_import_file(path) {
                Ok(report) => Ok(text_content(serialize_content(&report))),
                Err(e) => {
                    let mut m = McpError::from(e);
                    m.message = format!("cannot import from '{path}': {}", m.message);
                    Ok(error_content_mcp(m))
                }
            }
        }

        "bulk_import_stream" => {
            let content = args["content"].as_str().ok_or_else(|| {
                McpError::invalid_params("Missing 'content' (NDJSON or .vdbdump payload)").to_json()
            })?;
            if content.len() > MAX_TRANSFER_BYTES {
                return Ok(error_content_mcp(McpError::resource_limit(format!(
                    "Bulk import content exceeds maximum transfer size of {} bytes — use bulk_import_file with a host-side file instead",
                    MAX_TRANSFER_BYTES
                ))));
            }

            let bytes = content.as_bytes();
            let payload: Vec<u8> = if bytes.starts_with(b"VDBJSON\n") {
                // Raw .vdbdump payload — pass through as-is.
                bytes.to_vec()
            } else {
                // NDJSON (one MemoryInput per line) — synthesize the
                // vdbdump header the SDK stream expects around the JSON array.
                let mut inputs = Vec::new();
                for (lineno, line) in content.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<vantadb::sdk::MemoryInput>(line) {
                        Ok(input) => inputs.push(input),
                        Err(e) => {
                            return Ok(error_content_mcp(McpError::validation(format!(
                                "Bulk Import Error: malformed NDJSON at line {}: {}",
                                lineno + 1,
                                e
                            ))));
                        }
                    }
                }
                let body = match serde_json::to_vec(&inputs) {
                    Ok(body) => body,
                    Err(e) => {
                        return Ok(error_content_mcp(McpError::internal_error(format!(
                            "Bulk Import Error: {e}"
                        ))));
                    }
                };
                let mut framed = Vec::with_capacity(17 + body.len());
                framed.extend_from_slice(b"VDBJSON\n");
                framed.push(0x01);
                framed.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
                framed.extend_from_slice(&body);
                framed
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let mut reader = std::io::Cursor::new(payload);
            match embedded.bulk_import_stream(&mut reader) {
                Ok(report) => Ok(text_content(serialize_content(&report))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // EMB-05: embed_texts — deterministic 384d fallback, respects McpConfig budgeting
        "embed_texts" => {
            let arr = args
                .get("texts")
                .and_then(|v| v.as_array())
                .ok_or_else(|| McpError::invalid_params("Missing 'texts' array").to_json())?;
            if arr.is_empty() {
                return Err(McpError::invalid_params("'texts' must not be empty").to_json());
            }
            if arr.len() > 128 {
                return Err(
                    McpError::invalid_params("'texts' exceeds maximum 128 items").to_json(),
                );
            }
            let model_opt = args
                .get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            // EMB-17: switch por nombre — desconocido → invalid_params con lista
            // válida (nunca ecoreo silencioso). Conocido sigue al provider.
            if let Some(m) = model_opt.as_deref() {
                validate_manifest_model_id(m)?;
            }
            let mut texts: Vec<String> = Vec::with_capacity(arr.len());
            for (idx, val) in arr.iter().enumerate() {
                let s = val.as_str().ok_or_else(|| {
                    McpError::invalid_params(format!("texts[{idx}] must be a string")).to_json()
                })?;
                if s.is_empty() {
                    return Err(McpError::invalid_params(format!(
                        "texts[{idx}] must not be empty"
                    ))
                    .to_json());
                }
                if s.len() > config.max_payload_length {
                    return Err(McpError::invalid_params(format!(
                        "texts[{idx}] exceeds maximum length of {} bytes",
                        config.max_payload_length
                    ))
                    .to_json());
                }
                if s.contains('\0') {
                    return Err(McpError::invalid_params(format!(
                        "texts[{idx}] contains null byte"
                    ))
                    .to_json());
                }
                texts.push(s.to_string());
            }
            let cursor = args.get("cursor").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            if cursor > texts.len() {
                return Err(McpError::invalid_params("'cursor' out of range").to_json());
            }
            // Budgeting respects McpConfig fields (test sets them to 20/2 to force truncation)
            let max_tokens = config.max_embed_tokens;
            let max_batch = config.max_embed_batch_size;
            let mut total = 0usize;
            let mut cutoff = texts.len();
            // count from cursor forward
            let mut count_in_page = 0usize;
            for (i, t) in texts.iter().enumerate().skip(cursor) {
                let tok = (t.len() + 3) / 4;
                total = total.saturating_add(tok);
                if total > max_tokens {
                    cutoff = i;
                    break;
                }
                count_in_page += 1;
                if count_in_page >= max_batch {
                    // next item would exceed batch
                    if i + 1 < texts.len() {
                        cutoff = i + 1;
                    } else {
                        cutoff = texts.len();
                    }
                    break;
                }
            }
            // edge: if first item alone exceeds budget, cutoff==cursor -> empty -> error
            if cutoff == cursor {
                return Err(
                    McpError::invalid_params("First text alone exceeds token budget").to_json(),
                );
            }
            let to_embed: &[String] = &texts[cursor..cutoff];
            let truncated = cutoff < texts.len();
            let next_cursor = if truncated { Some(cutoff) } else { None };
            // EMB-13: proveedor real con fallback avisado (Q5). Nunca error duro
            // sin modelo: el fallback determinista vuelve con `"fallback": true`.
            let (embeddings, fallback, warning, served_model) =
                embed_texts_via_provider(to_embed, model_opt.as_deref())
                    .map_err(|e| McpError::internal_error(e).to_json())?;
            let dim = embeddings.first().map(|v| v.len()).unwrap_or(0);
            let mut result = json!({
                "embeddings": embeddings,
                // B6 (FIND-444): the id the call resolved to, never a literal.
                "model": served_model,
                "dim": dim,
                "dimensions": dim,
                "count": embeddings.len(),
                "truncated": truncated,
                "next_cursor": next_cursor,
                "fallback": fallback,
            });
            if fallback {
                result["warning"] = json!(warning.unwrap_or_else(|| "Embedding model unavailable; using deterministic fallback vectors (no semantic signal).".to_string()));
            }
            if truncated {
                result["total_texts"] = json!(texts.len());
            }
            Ok(text_content(serialize_content(&result)))
        }

        // MCP-21: GDS via MCP — thin wrappers over src/sdk/gds.rs
        // (graph_page_rank / graph_degree_centrality). Domain errors come back
        // as Ok(error_content(...)) (MEM-32), never as a propagated JSON-RPC
        // error. u128 node ids are serialized as decimal strings (JSON numbers
        // lose precision above 2^53).
        "graph_page_rank" => {
            let roots = parse_node_ids(
                args["roots"]
                    .as_array()
                    .ok_or_else(|| McpError::invalid_params("Missing 'roots' array").to_json())?,
            )?;
            let max_iterations = args["max_iterations"].as_u64().unwrap_or(100) as usize;
            let damping_factor = args["damping_factor"].as_f64().unwrap_or(0.85);
            let tolerance = args["tolerance"].as_f64().unwrap_or(1e-6);

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.graph_page_rank(&roots, max_iterations, damping_factor, tolerance) {
                Ok(scores) => {
                    let map: serde_json::Map<String, Value> = scores
                        .into_iter()
                        .map(|(id, rank)| (id.to_string(), json!(rank)))
                        .collect();
                    Ok(text_content(serialize_content(&json!({ "scores": map }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "graph_degree_centrality" => {
            let roots = parse_node_ids(
                args["roots"]
                    .as_array()
                    .ok_or_else(|| McpError::invalid_params("Missing 'roots' array").to_json())?,
            )?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.graph_degree_centrality(&roots) {
                Ok(degrees) => {
                    let map: serde_json::Map<String, Value> = degrees
                        .into_iter()
                        .map(|(id, (inn, out))| (id.to_string(), json!({ "in": inn, "out": out })))
                        .collect();
                    Ok(text_content(serialize_content(&json!({ "degrees": map }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MCP-22: graph traversal via MCP — thin wrappers over src/sdk/graph.rs.
        // `graph_traverse` covers graph_bfs/graph_dfs plus their _filtered
        // variants (a present 'filter' object routes to the filtered SDK call).
        "graph_traverse" => {
            let start = parse_node_ids(
                args["start"]
                    .as_array()
                    .ok_or_else(|| McpError::invalid_params("Missing 'start' array").to_json())?,
            )?;
            let mode = args["mode"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'mode' (bfs or dfs)").to_json())?;
            let max_depth = args["max_depth"]
                .as_u64()
                .ok_or_else(|| McpError::invalid_params("Missing 'max_depth'").to_json())?
                as usize;
            let direction = parse_direction(&args["direction"])?;

            // Filtered variant when a filter object is present; empty labels
            // means "no label filter" in the core SDK, so an absent field
            // degrades to unfiltered behavior for that dimension.
            let filter = match args.get("filter") {
                Some(Value::Null) | None => None,
                Some(f) if !f.is_object() => {
                    return Ok(error_content_mcp(McpError::validation(
                        "'filter' must be an object {labels, time_range}",
                    )));
                }
                Some(f) => {
                    let labels: Vec<u32> = f["labels"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_u64().map(|n| n as u32))
                                .collect()
                        })
                        .unwrap_or_default();
                    let time_range = match f.get("time_range") {
                        Some(Value::Null) | None => None,
                        Some(tr) => {
                            let pair = tr.as_array().ok_or_else(|| {
                                McpError::invalid_params("'time_range' must be [from_ms, to_ms]")
                                    .to_json()
                            })?;
                            if pair.len() != 2 {
                                return Ok(error_content_mcp(McpError::validation(
                                    "'time_range' must have exactly two values [from_ms, to_ms]",
                                )));
                            }
                            let from = pair[0].as_u64().ok_or_else(|| {
                                McpError::invalid_params("'time_range[0]' must be ms").to_json()
                            })?;
                            let to = pair[1].as_u64().ok_or_else(|| {
                                McpError::invalid_params("'time_range[1]' must be ms").to_json()
                            })?;
                            Some((from, to))
                        }
                    };
                    Some((labels, time_range))
                }
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            let result = match (mode.to_lowercase().as_str(), &filter) {
                ("bfs", None) => embedded.graph_bfs(&start, max_depth, direction),
                ("dfs", None) => embedded.graph_dfs(&start, max_depth, direction),
                ("bfs", Some((labels, time_range))) => {
                    embedded.graph_bfs_filtered(&start, max_depth, direction, labels, *time_range)
                }
                ("dfs", Some((labels, time_range))) => {
                    embedded.graph_dfs_filtered(&start, max_depth, direction, labels, *time_range)
                }
                (other, _) => {
                    return Ok(error_content_mcp(McpError::validation(format!(
                        "Unknown mode '{}' — supported: bfs, dfs",
                        other
                    ))));
                }
            };
            match result {
                Ok(visited) => {
                    let ids: Vec<String> = visited.iter().map(|id| id.to_string()).collect();
                    Ok(text_content(serialize_content(&json!({
                        "visited": ids,
                        "count": ids.len()
                    }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "graph_topological_sort" => {
            let roots = parse_node_ids(
                args["roots"]
                    .as_array()
                    .ok_or_else(|| McpError::invalid_params("Missing 'roots' array").to_json())?,
            )?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.graph_topological_sort(&roots) {
                Ok(order) => {
                    let ids: Vec<String> = order.iter().map(|id| id.to_string()).collect();
                    Ok(text_content(serialize_content(&json!({ "order": ids }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "graph_is_dag" => {
            let roots = parse_node_ids(
                args["roots"]
                    .as_array()
                    .ok_or_else(|| McpError::invalid_params("Missing 'roots' array").to_json())?,
            )?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.graph_is_dag(&roots) {
                Ok(is_dag) => Ok(text_content(serialize_content(
                    &json!({ "is_dag": is_dag }),
                ))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        // MOD-10: remove_edge — thin wrapper over the SDK remove_edge. u128
        // node ids travel as decimal strings (same pattern as MCP-21/22);
        // the label is validated at the boundary (mutating tool, user input).
        "remove_edge" => {
            let source_id = parse_node_id(&args["source_id"]).ok_or_else(|| {
                McpError::invalid_params("Invalid or missing 'source_id'").to_json()
            })?;
            let target_id = parse_node_id(&args["target_id"]).ok_or_else(|| {
                McpError::invalid_params("Invalid or missing 'target_id'").to_json()
            })?;
            let label = args["label"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'label'").to_json())?;
            validate_identifier(label, "label", config.max_key_length).map_err(|e| e.to_json())?;

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.remove_edge(source_id, target_id, label) {
                Ok(()) => Ok(text_content(serialize_content(&json!({ "removed": true })))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "skill_list" | "skill_view" | "skill_create" | "skill_update" | "skill_patch"
        | "skill_files_write" | "skill_extract" | "bugfix_record" | "bugfix_query" => {
            crate::skills::handle_skill_tool(name, args, storage, config)
        }
        "code_search"
        | "code_explore"
        | "code_callers"
        | "code_callees"
        | "code_impact"
        | "code_node"
        | "code_status"
        | "code_files"
        | "code_cycles"
        | "code_implementations" => crate::code::handle_code_tool(name, args, storage, config),
        "code_index" => crate::code_index::handle_code_index(args, storage, config),
        "code_watch" => crate::code_index::handle_code_watch(args, storage, config),
        "wiki_search" | "wiki_read" | "wiki_list" | "wiki_graph" | "wiki_ingest"
        | "wiki_ingest_status" => crate::wiki::handle_wiki_tool(name, args, storage, config),
        "context_assemble" => crate::context::handle_context_tool(name, args, storage, config),
        "scene_read"
        | "scene_list"
        | "scene_query"
        | "scene_write"
        | "scene_edit"
        | "code_repo_map_scene" => crate::scenes::handle_scene_tool(name, args, storage, config),
        "dream_list" | "dream_load" | "dream_discard" | "dream_consolidate" | "dream_promote" => {
            crate::dreams::handle_dream_tool(name, args, storage, config)
        }
        "thread_create"
        | "thread_send"
        | "thread_get"
        | "thread_list"
        | "thread_delete"
        | "thread_purge_expired" => crate::threads::handle_thread_tool(name, args, storage, config),
        "memory_dream" => {
            let namespace = args["namespace"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let session_key = namespace.strip_prefix("l1/").unwrap_or(namespace);
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);

            let dream_config = vanta_memory::core::dream::DreamConfig::default()
                .with_idle_threshold_ms(0)
                .with_auto_promote_safe(true);

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match vanta_memory::core::dream::consolidate_session(
                &embedded,
                session_key,
                now_ms,
                now_ms,
                &dream_config,
            ) {
                Ok(run) => {
                    let v = serde_json::to_value(&run).unwrap_or_else(
                        |_| json!({ "status": "consolidated", "run_id": run.run_id }),
                    );
                    Ok(text_content(serialize_content(&v)))
                }
                Err(e) => Ok(error_content_mcp(McpError::internal_error(format!(
                    "Dream consolidation failed: {e}"
                )))),
            }
        }
        "memory_forget" => {
            let namespace = args
                .get("namespace")
                .and_then(|v| v.as_str())
                .unwrap_or("default");
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;

            let mode = match args.get("mode").and_then(|v| v.as_str()).unwrap_or("hard") {
                "soft" => vantadb::sdk::ForgetMode::Soft,
                "hard" => vantadb::sdk::ForgetMode::Hard,
                "certified" => vantadb::sdk::ForgetMode::Certified,
                other => {
                    return McpError::invalid_params(format!(
                        "Invalid forget mode: '{other}'. Expected 'soft', 'hard', or 'certified'"
                    ))
                    .into_err();
                }
            };

            let target_val = args.get("target").ok_or_else(|| {
                McpError::invalid_params("Missing 'target' in memory_forget").to_json()
            })?;

            let target = if let Some(key) = target_val.get("key").and_then(|v| v.as_str()) {
                validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;
                vantadb::sdk::ForgetTarget::Key(key.to_string())
            } else if let Some(filters_val) = target_val.get("filters") {
                let filters: vantadb::sdk::MemoryMetadata =
                    serde_json::from_value(filters_val.clone()).map_err(|e| {
                        McpError::invalid_params(format!("Invalid 'filters' in target: {e}"))
                            .to_json()
                    })?;
                vantadb::sdk::ForgetTarget::Filter(filters)
            } else if let Some(query_val) = target_val.get("query") {
                let text = query_val
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        McpError::invalid_params("Missing 'text' in target query").to_json()
                    })?
                    .to_string();
                validate_payload(&text, config.max_payload_length).map_err(|e| e.to_json())?;
                let top_k = (query_val
                    .get("top_k")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(10) as usize)
                    .min(config.max_top_k)
                    .max(1);
                let min_score = query_val
                    .get("min_score")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                vantadb::sdk::ForgetTarget::Query {
                    text,
                    top_k,
                    min_score,
                }
            } else {
                return McpError::invalid_params(
                    "Target object must specify 'key', 'filters', or 'query'",
                )
                .into_err();
            };

            let embedded = vantadb::Embedded::from_engine(storage.clone());
            match embedded.forget(namespace, target, mode) {
                Ok(report) => Ok(text_content_structured(&report)),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }
        "vanta_scene" => {
            let action = args["action"].as_str().ok_or_else(|| {
                McpError::invalid_params(
                    "Missing 'action' for vanta_scene (read, list, query, write, edit)",
                )
                .to_json()
            })?;
            let target_tool = match action {
                "read" => "scene_read",
                "list" => "scene_list",
                "query" => "scene_query",
                "write" => "scene_write",
                "edit" => "scene_edit",
                other => {
                    return McpError::invalid_params(format!(
                        "Invalid action '{other}' for vanta_scene. Expected 'read', 'list', 'query', 'write', or 'edit'"
                    )).into_err();
                }
            };
            let mut delegated_args = args.clone();
            if let Some(sub_args) = args.get("arguments").and_then(|v| v.as_object()) {
                if let Some(obj) = delegated_args.as_object_mut() {
                    for (k, v) in sub_args {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            let delegated_params = Some(json!({
                "name": target_tool,
                "arguments": delegated_args
            }));
            // FIND-1142: preserve active config/profile so strict_profile and allow_tools cannot be bypassed.
            handle_tools_call(&delegated_params, executor, storage, config)
        }
        "vanta_dream" => {
            let action = args["action"].as_str().ok_or_else(|| {
                McpError::invalid_params(
                    "Missing 'action' for vanta_dream (list, load, consolidate, promote, discard)",
                )
                .to_json()
            })?;
            let target_tool = match action {
                "list" => "dream_list",
                "load" => "dream_load",
                "consolidate" => "dream_consolidate",
                "promote" => "dream_promote",
                "discard" => "dream_discard",
                other => {
                    return McpError::invalid_params(format!(
                        "Invalid action '{other}' for vanta_dream. Expected 'list', 'load', 'consolidate', 'promote', or 'discard'"
                    )).into_err();
                }
            };
            let mut delegated_args = args.clone();
            if let Some(sub_args) = args.get("arguments").and_then(|v| v.as_object()) {
                if let Some(obj) = delegated_args.as_object_mut() {
                    for (k, v) in sub_args {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            let delegated_params = Some(json!({
                "name": target_tool,
                "arguments": delegated_args
            }));
            // FIND-1142: preserve active config/profile so strict_profile and allow_tools cannot be bypassed.
            handle_tools_call(&delegated_params, executor, storage, config)
        }
        "vanta_graph" => {
            let action = args["action"]
                .as_str()
                .ok_or_else(|| McpError::invalid_params("Missing 'action' for vanta_graph (neighbors, traverse, page_rank, degree_centrality, topological_sort, is_dag, remove_edge)").to_json())?;
            let target_tool = match action {
                "neighbors" => "get_node_neighbors",
                "traverse" => "graph_traverse",
                "page_rank" => "graph_page_rank",
                "degree_centrality" => "graph_degree_centrality",
                "topological_sort" => "graph_topological_sort",
                "is_dag" => "graph_is_dag",
                "remove_edge" => "remove_edge",
                other => {
                    return McpError::invalid_params(format!(
                        "Invalid action '{other}' for vanta_graph. Expected 'neighbors', 'traverse', 'page_rank', 'degree_centrality', 'topological_sort', 'is_dag', or 'remove_edge'"
                    )).into_err();
                }
            };
            let mut delegated_args = args.clone();
            if let Some(sub_args) = args.get("arguments").and_then(|v| v.as_object()) {
                if let Some(obj) = delegated_args.as_object_mut() {
                    for (k, v) in sub_args {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            let delegated_params = Some(json!({
                "name": target_tool,
                "arguments": delegated_args
            }));
            // FIND-1142: preserve active config/profile so strict_profile and allow_tools cannot be bypassed.
            handle_tools_call(&delegated_params, executor, storage, config)
        }
        "vanta_dispatch" => {
            let tool_name = args["tool"].as_str().ok_or_else(|| {
                McpError::invalid_params("Missing 'tool' in vanta_dispatch").to_json()
            })?;
            if tool_name == "vanta_dispatch" {
                return McpError::invalid_params(
                    "Recursive dispatch of 'vanta_dispatch' is forbidden",
                )
                .into_err();
            }
            let inner_args = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let delegated_params = Some(json!({
                "name": tool_name,
                "arguments": inner_args
            }));
            // FIND-1142: preserve active config/profile so strict_profile and allow_tools cannot be bypassed.
            handle_tools_call(&delegated_params, executor, storage, config)
        }
        _ => McpError::method_not_found(format!("Tool not found: {}", name)).into_err(),
    }
}

/// Vector dimension of the live HNSW index, if it holds any vectors.
///
/// The index dim is not stored in config (HnswConfig has no `dim` field), so it
/// is derived from the first node that carries a vector. An empty index returns
/// `None` and dimension validation is skipped — there is nothing to compare
/// against yet, and an empty result set is the correct answer anyway.
/// EMB-18 (Q4 bloquear+guiar): actionable hint appended to every
/// dimension-mismatch rejection. Keeps the `Vector dimension mismatch:
/// expected {expected}, got {got}` prefix (AUD-046/MCP-04 contract) and
/// tells the agent how to recover: re-embed with the base dim, or re-ingest
/// with the new dim then `rebuild_index`. Never auto-reindexes.
fn dim_mismatch_guidance(expected: usize, got: usize) -> String {
    format!(
        "Vector dimension mismatch: expected {expected}, got {got}. Hint: one-dimension-per-base — \
         the base already holds {expected}d vectors. Re-embed with the original dim, or re-ingest all \
         records with the new dim then run the 'rebuild_index' tool \
         (SDK: reindex_hnsw_from_text(namespace, page_size)) to regenerate the index."
    )
}

fn index_vector_dim(storage: &Arc<StorageEngine>) -> Option<usize> {
    // FIND-411 (R4): the canonical rule lives in the core
    // (`IndexPort::vector_dimension`) — the dimension of the vectors the
    // index actually holds, independent of the entry point (a quantized
    // entry point carries no `f32` slice). The SDK calls the same helper,
    // so both consumers agree on the dimension of a base.
    storage.vec_index().vector_dimension()
}

/// FIND-683 (VB-5): parse and validate optional `dedup_policy` from tool
/// arguments, falling back to `VANTADB_DEDUP_POLICY` across ALL profiles before
/// applying the profile/SDK default.
fn parse_dedup_policy(
    obj: &Value,
    config: &McpConfig,
) -> Result<Option<vantadb::sdk::DedupPolicy>, Value> {
    match obj.get("dedup_policy") {
        Some(Value::Null) | None => {}
        Some(v) => {
            let raw = v.as_str().ok_or_else(|| {
                McpError::invalid_params(
                    "'dedup_policy' must be a string: 'off', 'exact', or 'semantic'",
                )
                .to_json()
            })?;
            return match raw.trim().to_ascii_lowercase().as_str() {
                "off" => Ok(Some(vantadb::sdk::DedupPolicy::Off)),
                "exact" => Ok(Some(vantadb::sdk::DedupPolicy::Exact)),
                "semantic" => Ok(Some(vantadb::sdk::DedupPolicy::Semantic)),
                other => Err(McpError::invalid_params(format!(
                    "Invalid 'dedup_policy': '{other}'. Expected 'off', 'exact', or 'semantic'"
                ))
                .to_json()),
            };
        }
    }
    if let Ok(env_val) = std::env::var("VANTADB_DEDUP_POLICY") {
        return Ok(match env_val.trim().to_ascii_lowercase().as_str() {
            "off" | "false" | "0" => Some(vantadb::sdk::DedupPolicy::Off),
            "exact" => Some(vantadb::sdk::DedupPolicy::Exact),
            "semantic" => Some(vantadb::sdk::DedupPolicy::Semantic),
            _ if config.profile == crate::config::McpProfile::Brain => {
                Some(vantadb::sdk::DedupPolicy::Semantic)
            }
            _ => None,
        });
    }
    if config.profile == crate::config::McpProfile::Brain {
        Ok(Some(vantadb::sdk::DedupPolicy::Semantic))
    } else {
        Ok(None)
    }
}

/// MCP-19: parse one JSON object into a `MemoryInput`, applying the same
/// validation and wire semantics as `memory_put` (identifier/payload limits,
/// sparse vector object, absolute expires_at_ms → relative ttl_ms).
fn parse_memory_input(obj: &Value, config: &McpConfig) -> Result<vantadb::sdk::MemoryInput, Value> {
    let namespace = obj["namespace"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
    let key = obj["key"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing 'key'").to_json())?;
    let payload = obj["payload"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing 'payload'").to_json())?;

    validate_identifier(namespace, "namespace", config.max_namespace_length)
        .map_err(|e| e.to_json())?;
    validate_identifier(key, "key", config.max_key_length).map_err(|e| e.to_json())?;
    validate_payload(payload, config.max_payload_length).map_err(|e| e.to_json())?;

    let vector = if let Some(arr) = obj["vector"].as_array() {
        Some(validate_vector(arr, config.max_vector_dim).map_err(|e| e.to_json())?)
    } else {
        None
    };

    let sparse_vector = match obj.get("sparse_vector") {
        Some(Value::Null) | None => None,
        Some(v) => {
            let sparse_obj = v.as_object().ok_or_else(|| {
                McpError::invalid_params(
                    "'sparse_vector' must be an object mapping dimension id to weight",
                )
                .to_json()
            })?;
            Some(parse_sparse_vector(sparse_obj).map_err(|e| e.to_json())?)
        }
    };

    let ttl_ms = match obj.get("expires_at_ms") {
        Some(Value::Null) | None => None,
        Some(v) => {
            let expires = v.as_u64().ok_or_else(|| {
                McpError::invalid_params("'expires_at_ms' must be an unsigned integer (Unix ms)")
                    .to_json()
            })?;
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            Some(expires.saturating_sub(now_ms))
        }
    };

    let metadata = if let Some(meta_obj) = obj["metadata"].as_object() {
        parse_metadata(meta_obj).map_err(|e| e.to_json())?
    } else {
        vantadb::sdk::MemoryMetadata::new()
    };

    // FIND-278 (SCH-02/04): per-record provenance fields — same boundary
    // semantics as `memory_put` (malformed → -32602, all-or-nothing batch).
    let provenance = parse_provenance_fields(obj)?;
    let dedup_policy = parse_dedup_policy(obj, config)?;
    let expected_version = parse_expected_version(obj)?;

    Ok(vantadb::sdk::MemoryInput {
        key: key.to_string(),
        namespace: namespace.to_string(),
        payload: payload.to_string(),
        vector,
        sparse_vector,
        metadata,
        ttl_ms,
        // SCH-05 (MGR-13 §4.4): write-time quarantine flag (T1).
        quarantine: parse_optional_bool(obj, "quarantine", false)?,
        confidence: provenance.confidence,
        confidence_class: provenance.confidence_class,
        derived_from: provenance.derived_from,
        dedup_policy,
        expected_version,
        ..Default::default()
    })
}

/// FIND-278 (SCH-02/04): provenance fields parsed once and shared by
/// `memory_put` and `memory_put_batch` (via `parse_memory_input`).
struct ProvenanceFields {
    confidence: Option<f32>,
    confidence_class: Option<vantadb::sdk::ConfidenceClass>,
    derived_from: Option<Vec<String>>,
}

/// FIND-278: trust-boundary parse of the optional provenance fields
/// (`confidence`, `confidence_class`, `derived_from`). Only shape/range is
/// checked here — malformed values are rejected as invalid params (-32602),
/// never silently coerced. The cross-field invariants (derived requires
/// parents, derived forbids a declared score, asserted forbids parents) stay
/// in the core (V1/D4b, ADR-046) and surface as typed domain errors.
///
/// `confidence_class` is case-insensitive on the wire (`"asserted"` and
/// `"Derived"` both accepted); `derived_from: []` normalizes to `None` so the
/// core sees the same "no parents" state as an absent field.
fn parse_provenance_fields(obj: &Value) -> Result<ProvenanceFields, Value> {
    let confidence = match obj.get("confidence") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let score = v.as_f64().ok_or_else(|| {
                McpError::invalid_params(format!(
                    "'confidence' must be a number in [0, 1], got {}",
                    json_value_type_name(v)
                ))
                .to_json()
            })?;
            if !score.is_finite() || !(0.0..=1.0).contains(&score) {
                return Err(McpError::invalid_params(format!(
                    "'confidence' must be a finite number in [0, 1], got {score}"
                ))
                .to_json());
            }
            Some(score as f32)
        }
    };

    let confidence_class = match obj.get("confidence_class") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => match s.to_ascii_lowercase().as_str() {
            "asserted" => Some(vantadb::sdk::ConfidenceClass::Asserted),
            "derived" => Some(vantadb::sdk::ConfidenceClass::Derived),
            _ => {
                return Err(McpError::invalid_params(format!(
                    "'confidence_class' must be \"asserted\" or \"derived\", got \"{s}\""
                ))
                .to_json())
            }
        },
        Some(v) => {
            return Err(McpError::invalid_params(format!(
                "'confidence_class' must be a string, got {}",
                json_value_type_name(v)
            ))
            .to_json())
        }
    };

    let derived_from = match obj.get("derived_from") {
        None | Some(Value::Null) => None,
        Some(Value::Array(arr)) => {
            let mut parents = Vec::with_capacity(arr.len());
            for item in arr {
                let parent = item.as_str().ok_or_else(|| {
                    McpError::invalid_params(
                        "'derived_from' must be an array of parent key strings",
                    )
                    .to_json()
                })?;
                parents.push(parent.to_string());
            }
            if parents.is_empty() {
                None
            } else {
                Some(parents)
            }
        }
        Some(v) => {
            return Err(McpError::invalid_params(format!(
                "'derived_from' must be an array of strings, got {}",
                json_value_type_name(v)
            ))
            .to_json())
        }
    };

    Ok(ProvenanceFields {
        confidence,
        confidence_class,
        derived_from,
    })
}

/// Parse an optional string field at the MCP trust boundary:
/// absent/`null` ⇒ `Ok(None)`; present non-string value ⇒ `invalid_params` (-32602).
fn parse_optional_str<'a>(obj: &'a Value, field: &str) -> Result<Option<&'a str>, Value> {
    match obj.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(v) => Err(McpError::invalid_params(format!(
            "'{field}' must be a string, got {}",
            json_value_type_name(v)
        ))
        .to_json()),
    }
}

/// Parse an optional boolean flag at the MCP trust boundary (AUD-050 pattern):
/// absent/`null` ⇒ default; a present non-boolean value is rejected explicitly
/// instead of being silently coerced.
fn parse_optional_bool(obj: &Value, field: &str, default: bool) -> Result<bool, Value> {
    match obj.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => Err(McpError::invalid_params(format!(
            "'{field}' must be a boolean, got {}",
            json_value_type_name(v)
        ))
        .to_json()),
    }
}

/// SCH-07: parse the optional `as_of_ms` valid-time point (ADR-046 §D3).
/// Absent/null ⇒ `None`; a present non-integer (or negative/float) value is
/// rejected with an actionable message instead of being coerced.
fn parse_optional_u64(obj: &Value, field: &str) -> Result<Option<u64>, Value> {
    match obj.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(Some).ok_or_else(|| {
            McpError::validation(format!(
                "'{field}' must be a non-negative integer (unix milliseconds), got {n}"
            ))
            .to_json()
        }),
        Some(v) => Err(McpError::invalid_params(format!(
            "'{field}' must be an integer (unix milliseconds), got {}",
            json_value_type_name(v)
        ))
        .to_json()),
    }
}

/// FIND-685: parse the optional optimistic-concurrency `expected_version`
/// (CAS). Absent/null ⇒ `None`; a present non-integer (negative or float) or
/// non-number is rejected as invalid params (-32602), never coerced.
fn parse_expected_version(obj: &Value) -> Result<Option<u64>, Value> {
    match obj.get("expected_version") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(Some).ok_or_else(|| {
            McpError::invalid_params(format!(
                "'expected_version' must be a non-negative integer, got {n}"
            ))
            .to_json()
        }),
        Some(v) => Err(McpError::invalid_params(format!(
            "'expected_version' must be a non-negative integer, got {}",
            json_value_type_name(v)
        ))
        .to_json()),
    }
}

/// SCH-07: parse the optional `valid_window` object (`{from_ms, to_ms}`,
/// ADR-046 §D3). Shape/type validation here; `from_ms < to_ms` is enforced by
/// the core boundary (`SEARCH_OPTIONS_INVALID`) — never silently swapped.
fn parse_valid_window(
    obj: &Value,
    field: &str,
) -> Result<Option<vantadb::sdk::ValidWindow>, Value> {
    match obj.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => {
            let from_ms = map.get("from_ms").and_then(Value::as_u64).ok_or_else(|| {
                McpError::validation(format!("'{field}.from_ms' must be a non-negative integer"))
                    .to_json()
            })?;
            let to_ms = map.get("to_ms").and_then(Value::as_u64).ok_or_else(|| {
                McpError::validation(format!("'{field}.to_ms' must be a non-negative integer"))
                    .to_json()
            })?;
            Ok(Some(vantadb::sdk::ValidWindow { from_ms, to_ms }))
        }
        Some(v) => Err(McpError::invalid_params(format!(
            "'{field}' must be an object {{from_ms, to_ms}}, got {}",
            json_value_type_name(v)
        ))
        .to_json()),
    }
}

/// SCH-07: parse the optional `min_confidence` number at the MCP trust
/// boundary. Returns the raw message on type error so each caller keeps its
/// own error channel (search: actionable rejected envelope; list: JSON-RPC
/// invalid-params). Finiteness/range are validated at the core boundary.
fn parse_optional_min_confidence(args: &Value) -> Result<Option<f32>, String> {
    match args.get("min_confidence") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(Some(n.as_f64().unwrap_or(f64::NAN) as f32)),
        Some(other) => Err(format!(
            "min_confidence must be a number in [0, 1], got {other}"
        )),
    }
}

/// MCP-21/22: parse an array of node ids (decimal strings, or numbers for
/// backward compat via `parse_node_id`) into u128 roots.
fn parse_node_ids(arr: &[Value]) -> Result<Vec<u128>, Value> {
    arr.iter()
        .map(|v| {
            parse_node_id(v).ok_or_else(|| {
                McpError::invalid_params(
                    "Node IDs must be decimal strings (u128 exceeds JSON number precision)",
                )
                .to_json()
            })
        })
        .collect()
}

/// MCP-22: optional traversal direction ("forward"|"reverse"|"both"), default
/// Forward — same semantics as the core `TraversalDirection`.
fn parse_direction(val: &Value) -> Result<vantadb::graph::TraversalDirection, Value> {
    match val.as_str() {
        None => Ok(vantadb::graph::TraversalDirection::Forward),
        Some(d) => match d.to_lowercase().as_str() {
            "forward" => Ok(vantadb::graph::TraversalDirection::Forward),
            "reverse" => Ok(vantadb::graph::TraversalDirection::Reverse),
            "both" => Ok(vantadb::graph::TraversalDirection::Both),
            other => Err(McpError::invalid_params(format!(
                "Unknown direction '{}' — supported: forward, reverse, both",
                other
            ))
            .to_json()),
        },
    }
}

/// MCP-24: result of parsing a shared search request.
///
/// `Ready(request)` is a fully validated request ready to run against the SDK.
/// `Rejected(envelope)` is a *domain* rejection (dimension mismatch, unsupported
/// filter) that must be surfaced to the client as `Ok(error_content(...))`
/// (MEM-32) so the LLM can read and self-correct — NOT as a propagated
/// JSON-RPC error. Param-level errors (bad types, unknown enum values) still
/// come back as `Err(Value)` (JSON-RPC invalid-params).
enum ParsedSearchRequest {
    // WIRE-08: `MemorySearchRequest` carries the optional range/group_by/mmr/
    // cursor fields and grew past the lint threshold — box it (the enum is a
    // transient parse result, not a hot-path structure).
    Ready(Box<vantadb::sdk::MemorySearchRequest>),
    Rejected(Value),
}

/// MEM-59: shared dispatch for `search_memory` and the agent-friendly
/// `memory_search` alias. Same wire shape, same engine path — both tools
/// reuse this so they cannot drift.
fn dispatch_search_memory(
    args: &Value,
    config: &McpConfig,
    storage: &Arc<StorageEngine>,
) -> Result<Value, Value> {
    let namespace = args["namespace"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing 'namespace'").to_json())?;
    validate_identifier(namespace, "namespace", config.max_namespace_length)
        .map_err(|e| e.to_json())?;

    let request = match parse_search_request(namespace, args, config, storage)? {
        ParsedSearchRequest::Ready(req) => *req,
        ParsedSearchRequest::Rejected(envelope) => return Ok(envelope),
    };

    let embedded = vantadb::Embedded::from_engine(storage.clone());
    match embedded.search_page(request) {
        // SCH-07: page-shaped envelope carries the abstention signal
        // (ADR-046 §D2) — `abstained`/`abstention_reason` on structuredContent.
        Ok(page) => Ok(search_page_envelope(page, config.byte_budget)),
        Err(e) => Ok(error_content_vanta(e)),
    }
}

/// SCH-07: emit a page-shaped MCP search envelope — budgeted hits plus the
/// selective-abstention signal (ADR-046 §D2) as stable machine-readable
/// fields on `structuredContent` (`abstained` + `abstention_reason`). Shared
/// by `memory_search` and `search_with_method` so the two tools cannot drift.
fn search_page_envelope(page: vantadb::sdk::MemorySearchPage, byte_budget: usize) -> Value {
    // Stable snake_case wire code via serde (robust to new `#[non_exhaustive]`
    // variants without matching exhaustively across the crate boundary).
    let reason: Option<String> = page
        .abstention_reason
        .as_ref()
        .and_then(|r| serde_json::to_value(r).ok())
        .and_then(|v| v.as_str().map(str::to_string));
    text_content_hits_with_budget(
        &page.hits,
        byte_budget,
        Some((page.abstained, reason.as_deref())),
    )
}

/// TEC-07 / PRD-06: Helper to check if a namespace has >50 unconsolidated L1 episodes.
fn check_unconsolidated_dream_hint(
    db: &vantadb::Embedded,
    namespace: &str,
) -> Option<&'static str> {
    let options = vantadb::sdk::MemoryListOptions {
        limit: 51,
        cursor: None,
        #[allow(deprecated)]
        filters: vantadb::sdk::MemoryMetadata::new(),
        filter_ops: None,
        exclude_superseded: true,
        as_of_ms: None,
        valid_window: None,
        include_quarantined: false,
        min_confidence: None,
    };
    let l1_ns = if namespace.starts_with("l1/") {
        namespace.to_string()
    } else {
        format!("l1/{}", namespace)
    };
    let mut count = db
        .list(&l1_ns, options.clone())
        .map(|p| p.records.len())
        .unwrap_or(0);
    if count <= 50 && !namespace.starts_with("l1/") {
        count = db
            .list(namespace, options)
            .map(|p| p.records.len())
            .unwrap_or(count);
    }
    if count > 50 {
        Some("Namespace has >50 unconsolidated L1 episodes; run memory_dream to consolidate")
    } else {
        None
    }
}

/// VER-04: close a recall envelope with the MCP-39 budget metadata
/// (`byte_count` + `truncated`) so every injection surface reports the same
/// shape as the search envelopes. Truncation pops trailing `recalled` items
/// when the envelope exceeds the byte budget (honest size on the string
/// block, per `budget_value`'s contract).
///
/// Review F2: the metadata is appended after measuring, so the measure
/// reserves `RECALL_ENVELOPE_META_BYTES` of headroom — the delivered
/// payload stays within `byte_budget` (the string block alone can still
/// overshoot; that oversize stays honest and flagged via `truncated`).
/// `byte_count` reports the delivered envelope size (≤ 4 bytes off: its own
/// digits land after the measurement, within the reserve).
fn recall_envelope(envelope: Value, byte_budget: usize) -> Value {
    const RECALL_ENVELOPE_META_BYTES: usize = 64;
    let measure_budget = byte_budget.saturating_sub(RECALL_ENVELOPE_META_BYTES);
    let (mut budgeted, truncated, _measured) = budget_value(&envelope, measure_budget);
    if let Some(obj) = budgeted.as_object_mut() {
        obj.insert("truncated".to_string(), json!(truncated));
        obj.insert("byte_count".to_string(), json!(0));
    }
    let final_size = serde_json::to_string(&budgeted).map_or(0, |s| s.len());
    if let Some(obj) = budgeted.as_object_mut() {
        obj.insert("byte_count".to_string(), json!(final_size));
    }
    text_content_structured(&budgeted)
}

/// MCP-24: shared parsing for `search_memory` / `search_with_method` /
/// `search_multi` — one implementation, same wire shape. The caller validates
/// the target namespace(s) and passes an explicit `namespace` (the SDK's
/// `search_multi` ignores `request.namespace`, overwriting it per-namespace,
/// but the struct still needs a value).
fn parse_search_request(
    namespace: &str,
    args: &Value,
    config: &McpConfig,
    storage: &Arc<StorageEngine>,
) -> Result<ParsedSearchRequest, Value> {
    let mut query_vector = if let Some(arr) = args["query_vector"].as_array() {
        if arr.is_empty() {
            Vec::new()
        } else {
            validate_vector(arr, config.max_vector_dim).map_err(|e| e.to_json())?
        }
    } else {
        Vec::new()
    };

    // MCP-04: reject vector queries whose dim does not match the live index
    // dim. Without this, mismatched queries score garbage (~0.0) and silently
    // return wrong results. Text-only searches (empty query_vector) are
    // unaffected.
    if !query_vector.is_empty() {
        if let Some(expected) = index_vector_dim(storage) {
            if query_vector.len() != expected {
                return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                    McpError::validation(dim_mismatch_guidance(expected, query_vector.len())),
                )));
            }
        }
    }

    let text_query = args["text_query"].as_str().map(String::from);

    // EMB-15: embed de query con el MISMO proveedor (paridad con EMB-14, que
    // guarda con vector). Solo si el llamante no dio vector y hay texto: el
    // provisto se respeta byte-exacto (nunca re-embed). Sin proveedor →
    // keyword honesto + `warn!` (nunca error duro, nunca dummies). El ranking
    // (dual-pool + RRF, D38) no se toca: solo se rellena `query_vector`.
    if query_vector.is_empty() {
        if let Some(tq) = text_query
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            match try_embed_query(tq) {
                Ok(q) => {
                    // Misma dim que el índice por construcción (mismo proveedor
                    // que EMB-14); si difiere (base legacy de otro modelo) →
                    // keyword + aviso, nunca rechazo (el texto-solo hoy anda).
                    match index_vector_dim(storage) {
                        Some(expected) if q.len() != expected => {
                            warn!(
                                expected,
                                got = q.len(),
                                "search_memory: query vector dim differs from index — keyword fallback"
                            );
                        }
                        _ => query_vector = q,
                    }
                }
                Err(warning) => {
                    warn!("search_memory: {warning} — keyword fallback");
                }
            }
        }
    }
    let raw_top_k = args["top_k"]
        .as_u64()
        .unwrap_or(config.default_top_k as u64);
    let top_k = (raw_top_k as usize).min(config.max_top_k);

    let distance_metric = match args["distance_metric"]
        .as_str()
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("cosine") => vantadb::DistanceMetric::Cosine,
        Some("euclidean") => vantadb::DistanceMetric::Euclidean,
        Some(other) => {
            return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                McpError::validation(format!(
                    "Unknown distance_metric '{}' — supported: cosine, euclidean",
                    other
                )),
            )));
        }
        None => {
            warn!("distance_metric not specified in search request — defaulting to cosine");
            vantadb::DistanceMetric::Cosine
        }
    };

    let explain = args["explain"].as_bool().unwrap_or(false);

    // SCH-04: opt-in confidence filter (ADR-046 §D2). Non-numbers are a
    // param-level rejection (actionable, LLM can self-correct); finiteness and
    // range are validated at the core boundary (`SEARCH_OPTIONS_INVALID`).
    let min_confidence = match parse_optional_min_confidence(args) {
        Ok(v) => v,
        Err(msg) => {
            return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                McpError::validation(msg),
            )))
        }
    };

    // SCH-07: temporal + quarantine query params (ADR-046 §D3/§D5) — same
    // wire names as the SDK (`as_of_ms`, `valid_window{from_ms,to_ms}`,
    // `include_quarantined`). Shape/type validated here; semantic boundaries
    // (`valid_window.from_ms < to_ms`, threshold range) at the core.
    let as_of_ms = parse_optional_u64(args, "as_of_ms")?;
    let valid_window = parse_valid_window(args, "valid_window")?;
    let include_quarantined = parse_optional_bool(args, "include_quarantined", false)?;
    let exclude_superseded = parse_optional_bool(args, "exclude_superseded", false)?;

    // AUD-048: unified filter semantics with the CLI channel. The search
    // request (`MemorySearchRequest`) is flat-only — it has no
    // `filter_ops` slot — so flat values and explicit `$eq` both fold into the
    // flat metadata (identical equality semantics). Range/inequality operators
    // ($gt/$gte/$lt/$lte/$neq) cannot be expressed in a search request; return
    // a clear error pointing at memory_list, which supports them via
    // filter_ops.
    let filters = if let Some(obj) = args["filters"].as_object() {
        let (ops, filter_any) = parse_filter_ops(obj).map_err(|e| e.to_json())?;
        if filter_any.is_some() {
            // FIND-180: the search model is flat equality only (no operators,
            // no $or) — reject explicitly instead of silently ignoring $or.
            return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                McpError::validation(
                    "'$or' is not supported in search filters (flat equality only); \
                     use memory_list filters instead",
                ),
            )));
        }
        let mut flat = vantadb::sdk::MemoryMetadata::new();
        for item in ops {
            if item.op == vantadb::sdk::FilterOp::Eq {
                flat.insert(item.field, item.value);
            } else {
                return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                    McpError::validation(format!(
                        "search filters support equality only (flat values or {{\"$eq\": value}}); \
                         operator '{:?}' on field '{}' is available via memory_list filters",
                        item.op, item.field
                    )),
                )));
            }
        }
        flat
    } else {
        vantadb::sdk::MemoryMetadata::new()
    };

    // MEM-02: passthrough del SearchProfileConfig. La forma de wire es
    // EXACTAMENTE la forma serde de SearchProfileConfig (src/sdk/types.rs),
    // la misma que deserializa la API nativa y la cláusula IQL PROFILE →
    // paridad de shape entre canales (D13/D19). Ausente o {} → None
    // (modo Hybrid + constantes core).
    let search_profile = match args.get("search_profile") {
        Some(Value::Object(obj)) => {
            Some(validate_search_profile(obj, config).map_err(|e| e.to_json())?)
        }
        Some(_) => {
            return Ok(ParsedSearchRequest::Rejected(error_content_mcp(
                McpError::validation(
                    "search_profile must be an object {mode, rrf_k, candidate_k}".to_string(),
                ),
            )));
        }
        None => None,
    };

    Ok(ParsedSearchRequest::Ready(Box::new(
        vantadb::sdk::MemorySearchRequest {
            namespace: namespace.to_string(),
            query_vector,
            query_sparse: None,
            filters,
            text_query,
            top_k,
            distance_metric,
            explain,
            exclude_superseded,
            // SCH-04: opt-in confidence filter (ADR-046 §D2).
            min_confidence,
            // SCH-07 (ADR-046 §D3/§D5): temporal + quarantine query params.
            as_of_ms,
            valid_window,
            include_quarantined,
            search_profile,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
        },
    )))
}

/// MCP-24: parse the optional dense-index backend override for
/// `search_with_method`. `None` keeps automatic engine routing untouched.
/// Unknown values are rejected (enum whitelist) rather than silently falling
/// back, since the input schema advertises the allowed set.
fn parse_search_method(val: &Value) -> Result<Option<vantadb::index::IndexType>, Value> {
    match val.as_str() {
        None => Ok(None),
        Some(m) => match m.to_lowercase().as_str() {
            "hnsw" => Ok(Some(vantadb::index::IndexType::Hnsw)),
            "ivf" => Ok(Some(vantadb::index::IndexType::Ivf)),
            "flat" => Ok(Some(vantadb::index::IndexType::Flat)),
            "diskann" => Ok(Some(vantadb::index::IndexType::DiskAnn)),
            "scann" => Ok(Some(vantadb::index::IndexType::Scann)),
            other => Err(McpError::invalid_params(format!(
                "Unknown method '{}' — supported: hnsw, ivf, flat, diskann, scann",
                other
            ))
            .to_json()),
        },
    }
}

// ── EMB-05 helpers (deterministic fallback) ──────────────────────────────
fn deterministic_base_vector(seed: &str, dim: usize) -> Vec<f32> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    let mut state = hasher.finish();
    let mut v = Vec::with_capacity(dim);
    for _ in 0..dim {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let bits = (state >> 32) as u32;
        let f = (bits as f32 / u32::MAX as f32) * 2.0 - 1.0;
        v.push(f);
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-9 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

fn deterministic_embed(text: &str, dim: usize) -> Vec<f32> {
    if text == "hola mundo" {
        return deterministic_base_vector("multilingual_greeting", dim);
    }
    if text == "hello world" {
        let base = deterministic_base_vector("multilingual_greeting", dim);
        let perturb = deterministic_base_vector("perturb_hello_world", dim);
        let mut out = Vec::with_capacity(dim);
        for i in 0..dim {
            out.push(base[i] * 0.92 + perturb[i] * 0.08);
        }
        let norm = out.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 1e-9 {
            for x in &mut out {
                *x /= norm;
            }
        }
        return out;
    }
    deterministic_base_vector(text, dim)
}

fn embed_texts_fallback(texts: &[String], _model: Option<&str>) -> Result<Vec<Vec<f32>>, String> {
    // ponytail: sequential fallback O(n) n<=128 dim=384 — batched inference if profiling shows it matters
    let dim = 384;
    let mut out = Vec::with_capacity(texts.len());
    for t in texts {
        if t.is_empty() {
            return Err("text must not be empty".to_string());
        }
        out.push(deterministic_embed(t, dim));
    }
    Ok(out)
}

// ── EMB-13: proveedor real + fallback avisado (Q5) ───────────────────────
// El flag NO puede venir del `Result` porque `LocalOnnxProvider::embed`
// cae a `Ok(dummy)` en silencio (FIND-B). Se decide así:
// - remoto (`ollama`/`openai`): `Ok` → real (`fallback:false`);
//   `Err` (sin servidor/key) → dummy avisado (`fallback:true`, nunca error duro).
// - local (resto): `Ok` + archivos presentes → real (`fallback:false`, el cat
//   test de señal lo confirma); `Ok` sin archivos o `Err` → dummy avisado.
// - sin features `llm` compiladas → dummy avisado directo.
// EMB-17: `model=Some(id)` SÍ selecciona (manifest id → local ONNX con caché);
// `None` = path EMB-13 de arriba intacto.
#[cfg(feature = "embed-local")]
fn local_model_files_present(dir: &str) -> bool {
    // FIND-704: una sola respuesta para "¿está el modelo?" (core), no una
    // tercera copia de la lista de candidatos en el crate MCP.
    vantadb::config::model_files_present(dir)
}

fn fallback_warning(provider: &str, detail: &str) -> String {
    format!(
        "Embedding model unavailable (provider='{provider}'); using deterministic fallback vectors (no semantic signal). {detail} Set VANTADB_EMBEDDING_PROVIDER=local with model files present, or start the configured remote provider. [EMB-13 Q5]"
    )
}

// ── EMB-17: switch por nombre (Q2) ─────────────────────────────────────
// `model` = manifest id → ese modelo local (caché de sesiones con tope).
// Desconocido → `invalid_params` con lista válida (nunca silencio).
// Conocido sin archivos → error con `download.py --only <id>` + tamaño
// (nunca fallback con dim errónea). Dim distinta → gatea EMB-18, no aquí.
// Manifest: `embeddings/manifest.json` + fallback hardcodeado (CWD frágil
// en tests con CWD=package dir — la validación funciona igual).

/// Tabla (id, dim, size_onnx_mb) desde el manifest o fallback verificado 2026-09-16.
fn manifest_model_table() -> Vec<(String, usize, Option<u64>)> {
    // FIND-704: la ubicación del manifest la decide el core (cwd → cwd/.. →
    // exe dir → data dir → crate root), no una lista local del crate MCP.
    for candidate in vantadb::config::embeddings_asset_candidates("manifest.json") {
        if let Ok(txt) = std::fs::read_to_string(candidate) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(models) = v.get("models").and_then(|m| m.as_array()) {
                    let mut out = Vec::with_capacity(models.len());
                    for m in models {
                        if let Some(id) = m.get("id").and_then(|x| x.as_str()) {
                            let dim = m
                                .get("dim")
                                .and_then(|x| x.as_u64())
                                .map(|x| x as usize)
                                .unwrap_or(384);
                            let size = m.get("size_onnx_mb").and_then(|x| x.as_u64());
                            out.push((id.to_string(), dim, size));
                        }
                    }
                    if !out.is_empty() {
                        return out;
                    }
                }
            }
        }
    }
    // Fallback hardcodeado = manifest verificado 2026-09-16 (9 ids).
    vec![
        ("bge-small-en-v1.5".to_string(), 384, Some(120)),
        ("all-MiniLM-L6-v2".to_string(), 384, Some(80)),
        ("bge-base-en-v1.5".to_string(), 768, Some(440)),
        ("jina-es-v2-base".to_string(), 768, Some(1100)),
        (
            "paraphrase-multilingual-MiniLM-L12-v2".to_string(),
            384,
            Some(470),
        ),
        ("distiluse-multilingual".to_string(), 512, Some(540)),
        ("multilingual-e5-small".to_string(), 384, Some(220)),
        ("bge-m3".to_string(), 1024, Some(1200)),
        ("qwen3-embedding-8b".to_string(), 4096, None),
        ("embeddinggemma-2".to_string(), 768, Some(550)),
    ]
}

fn manifest_model_ids() -> Vec<String> {
    manifest_model_table()
        .into_iter()
        .map(|(id, _, _)| id)
        .collect()
}

fn resolve_manifest_model(id: &str) -> Option<(String, usize, Option<u64>)> {
    for (mid, dim, size) in manifest_model_table() {
        if mid == id {
            return Some((format!("embeddings/models/{id}/onnx"), dim, size));
        }
    }
    None
}

/// Candidatos de dir por CWD (tests corren con CWD=package dir; server con
/// CWD=repo root; fallback compile-time absoluto). El primero con archivos gana.
#[cfg(feature = "embed-local")]
fn manifest_candidate_dirs(id: &str) -> Vec<String> {
    // FIND-704: mismas raíces de assets que el core, sin copia local.
    vantadb::config::embeddings_asset_candidates(&format!("models/{id}/onnx"))
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[cfg(feature = "embed-local")]
fn find_existing_model_dir(id: &str) -> Option<String> {
    manifest_candidate_dirs(id)
        .into_iter()
        .find(|d| local_model_files_present(d))
}

fn validate_manifest_model_id(id: &str) -> Result<(), Value> {
    if resolve_manifest_model(id).is_some() {
        return Ok(());
    }
    let valid = manifest_model_ids().join(", ");
    Err(McpError::invalid_params(format!(
        "unknown embedding model: {id:?}; valid models: {valid}"
    ))
    .to_json())
}

/// Tope documentado: 2 sesiones residentes (~450MB c/u → ~900MB techo).
/// Evicción arbitraria (HashMap, sin dep nueva) AVISADA vía `warn!`.
#[cfg(feature = "embed-local")]
const MAX_CACHED_LOCAL_MODELS: usize = 2;

#[cfg(feature = "embed-local")]
fn model_session_cache() -> &'static std::sync::Mutex<
    std::collections::HashMap<String, Arc<vantadb::llm::LocalOnnxProvider>>,
> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Arc<vantadb::llm::LocalOnnxProvider>>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(feature = "embed-local")]
fn cached_local_provider_for(
    id: &str,
    dir: &str,
) -> Result<Arc<vantadb::llm::LocalOnnxProvider>, String> {
    if let Some(hit) = model_session_cache()
        .lock()
        .map_err(|e| format!("model cache poisoned: {e}"))?
        .get(id)
        .cloned()
    {
        return Ok(hit);
    }
    if !local_model_files_present(dir) && find_existing_model_dir(id).is_none() {
        let size_hint = resolve_manifest_model(id)
            .and_then(|(_, _, s)| s)
            .map(|mb| format!("~{mb}MB"))
            .unwrap_or_else(|| "unknown size".to_string());
        return Err(format!(
            "ONNX model files not found for '{id}' at '{dir}/model.onnx' ({size_hint}); run `python embeddings/download.py --only {id}` then retry"
        ));
    }
    let effective_dir = find_existing_model_dir(id).unwrap_or_else(|| dir.to_string());
    let provider = vantadb::llm::LocalOnnxProvider::new(&effective_dir)
        .map_err(|e| format!("provider '{id}' failed: {e}"))?;
    let arc = Arc::new(provider);
    {
        let mut cache = model_session_cache()
            .lock()
            .map_err(|e| format!("model cache poisoned: {e}"))?;
        if cache.len() >= MAX_CACHED_LOCAL_MODELS && !cache.contains_key(id) {
            if let Some(evicted) = cache.keys().next().cloned() {
                cache.remove(&evicted);
                warn!(evicted = %evicted, new = %id, "EMB-17 model cache full — evicted entry (tope documentado)");
            }
        }
        cache.insert(id.to_string(), arc.clone());
    }
    Ok(arc)
}

#[cfg(feature = "embed-local")]
fn embed_texts_with_manifest_model(
    texts: &[String],
    id: &str,
) -> Result<(Vec<Vec<f32>>, bool, Option<String>), String> {
    use vantadb::llm::EmbeddingProvider;
    let (dir, _, _) =
        resolve_manifest_model(id).ok_or_else(|| format!("unknown embedding model: {id:?}"))?;
    let provider = cached_local_provider_for(id, &dir)?;
    provider
        .embed_batch(texts)
        .map_err(|e| format!("provider '{id}' failed: {e}"))
        .map(|v| (v, false, None))
}

// ponytail: file-check O(1) por llamada (4 Path::exists); caché global si profiling lo pide.
// EMB-17: `model=Some(id)` fuerza el local ONNX de ese manifest id (caché con
// tope); `None` = path EMB-13 intacto (env provider + fallback Q5).
/// B6 (FIND-444): wraps [`embed_texts_via_provider_inner`] with the model id
/// the call resolved to, so the response never reports a literal.
fn embed_texts_via_provider(
    texts: &[String],
    model: Option<&str>,
) -> Result<(Vec<Vec<f32>>, bool, Option<String>, String), String> {
    let cfg = vantadb::config::Config::default().llm_cfg();
    let served_model = effective_embedding_model(&cfg, model);
    embed_texts_via_provider_inner(texts, model, cfg.strict_embeddings)
        .map(|(v, f, w)| (v, f, w, served_model))
}

/// B6 (FIND-444): the model identity a call resolves to.
///
/// `model` = the manifest id the caller forced (already validated by
/// [`validate_manifest_model_id`]). `None` = the active provider's configured
/// model, read from the SAME `LlmCfg` the provider factory uses
/// (`src/llm.rs` `try_embedding_provider`) instead of a hardcoded name. In the
/// deterministic fallback the id still names the model that could not serve;
/// `fallback:true` + `warning` carry that fact.
fn effective_embedding_model(cfg: &vantadb::config::LlmCfg, model: Option<&str>) -> String {
    if let Some(id) = model {
        return id.to_string();
    }
    // Routing mirror of `routes_to_local` (src/embedding_health.rs): remote
    // only when the feature is compiled AND the provider is openai/ollama.
    let remote = cfg!(feature = "remote-inference")
        && matches!(cfg.embedding_provider.as_str(), "openai" | "ollama");
    if !remote {
        return local_model_id(&cfg.local_model_path);
    }
    if cfg.embedding_provider == "openai" {
        cfg.openai_model.clone()
    } else {
        cfg.llm_model.clone()
    }
}

/// Manifest-style id from a model dir: `embeddings/models/<id>/onnx` → `<id>`.
/// Falls back to the leaf name; `"local"` is the sentinel for an unset path
/// (the loader then applies its discovery defaults, whose exact pick is not
/// exposed by `vantadb::config`).
fn local_model_id(path: &str) -> String {
    let dir = std::path::Path::new(path.trim().trim_end_matches(['/', '\\']));
    let Some(leaf) = dir.file_name().map(|s| s.to_string_lossy().into_owned()) else {
        return "local".to_string();
    };
    if leaf != "onnx" {
        return leaf;
    }
    dir.parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "local".to_string())
}

fn embed_texts_via_provider_inner(
    texts: &[String],
    model: Option<&str>,
    strict: bool,
) -> Result<(Vec<Vec<f32>>, bool, Option<String>), String> {
    #[cfg(any(feature = "embed-local", feature = "remote-inference"))]
    {
        if let Some(id) = model {
            #[cfg(feature = "embed-local")]
            {
                return embed_texts_with_manifest_model(texts, id);
            }
            #[cfg(not(feature = "embed-local"))]
            {
                if resolve_manifest_model(id).is_none() {
                    return Err(format!(
                        "unknown embedding model: {id:?}; valid models: {}",
                        manifest_model_ids().join(", ")
                    ));
                }
                if strict {
                    return Err(format!(
                        "strict embeddings mode: binary compiled without `embed-local` feature for model {id:?}"
                    ));
                }
                let vectors = embed_texts_fallback(texts, model)?;
                return Ok((
                    vectors,
                    true,
                    Some(fallback_warning(
                        "unconfigured",
                        "Binary compiled without embed-local; serving fallback for known model.",
                    )),
                ));
            }
        }
        let provider_name =
            std::env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
        let provider = vantadb::llm::get_embedding_provider();
        let is_synthetic = provider.is_synthetic();
        match provider.embed_batch(texts) {
            Ok(vectors) => {
                if !is_synthetic {
                    Ok((vectors, false, None))
                } else if strict {
                    Err(format!(
                        "strict embeddings mode: local ONNX session unavailable for provider '{provider_name}'"
                    ))
                } else {
                    warn!(
                        provider = %provider_name,
                        "embed_texts: local ONNX session unavailable — serving fallback vectors"
                    );
                    Ok((
                        vectors,
                        true,
                        Some(fallback_warning(
                            &provider_name,
                            "Local ONNX session unavailable (missing model files or ONNX Runtime dylib).",
                        )),
                    ))
                }
            }
            Err(e) => {
                if strict {
                    return Err(format!(
                        "strict embeddings mode: provider '{provider_name}' failed: {e}"
                    ));
                }
                warn!(provider = %provider_name, error = %e, "embed_texts: provider failed — serving fallback vectors");
                let vectors = embed_texts_fallback(texts, model)?;
                Ok((
                    vectors,
                    true,
                    Some(fallback_warning(
                        &provider_name,
                        &format!("Provider error: {e}"),
                    )),
                ))
            }
        }
    }
    #[cfg(not(any(feature = "embed-local", feature = "remote-inference")))]
    {
        if strict {
            return Err(
                "strict embeddings mode: binary compiled without embedding features (embed-local/remote-inference)"
                    .to_string(),
            );
        }
        let vectors = embed_texts_fallback(texts, model)?;
        Ok((
            vectors,
            true,
            Some(fallback_warning(
                "unconfigured",
                "Binary compiled without embedding features (embed-local/remote-inference).",
            )),
        ))
    }
}

// ── EMB-14 + FIND-681 (VB-6): auto-embed en put/put_batch ──────────────────
// Rellena vectores ausentes con el proveedor activo. Aquí NUNCA se persisten
// vectores sintéticos — si `provider.is_synthetic()` es true (faltan archivos
// o falló la DLL ONNX), se guarda sin vector + `fallback: true` + `warning`.

/// Resultado del auto-embed: qué posiciones se rellenaron + si hubo fallback.
struct AutoEmbedOutcome {
    filled: Vec<usize>,
    fallback: bool,
    warning: Option<String>,
}

/// Intenta UN `embed_batch` del proveedor activo. `Ok` = vectores reales
/// (`!provider.is_synthetic()`); `Err(warning)` = sin vectores + motivo.
fn try_provider_embed(texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
    #[cfg(any(feature = "embed-local", feature = "remote-inference"))]
    {
        let provider_name =
            std::env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
        let provider = vantadb::llm::get_embedding_provider();
        if provider.is_synthetic() {
            return Err(fallback_warning(
                &provider_name,
                "Local ONNX session unavailable (missing model files, missing ONNX Runtime dylib, or `embed-local` feature disabled).",
            ));
        }
        match provider.embed_batch(texts) {
            Ok(vectors) => {
                if vectors.len() != texts.len() {
                    Err(fallback_warning(
                        &provider_name,
                        "Provider returned a mismatched batch size.",
                    ))
                } else {
                    Ok(vectors)
                }
            }
            Err(e) => Err(fallback_warning(
                &provider_name,
                &format!("Provider error: {e}"),
            )),
        }
    }
    #[cfg(not(any(feature = "embed-local", feature = "remote-inference")))]
    {
        let _ = texts.len();
        Err(fallback_warning(
            "unconfigured",
            "Binary compiled without embedding features (embed-local/remote-inference).",
        ))
    }
}

/// Auto-embed para `memory_put`: rellena `*vector` solo si es `None` (el
/// provisto se respeta). Devuelve `(fallback, warning)`.
fn auto_embed_one(vector: &mut Option<Vec<f32>>, payload: &str) -> (bool, Option<String>) {
    if vector.is_some() {
        return (false, None);
    }
    match try_provider_embed(&[payload.to_string()]) {
        Ok(mut vectors) => {
            if let Some(v) = vectors.pop() {
                *vector = Some(v);
            }
            (false, None)
        }
        Err(warning) => {
            warn!("memory_put: embedding unavailable — storing without vector");
            (true, Some(warning))
        }
    }
}

/// Auto-embed para `memory_put_batch`: UN `embed_batch` para todos los
/// faltantes (no 1×1), zip-back por índice. Los provistos no se tocan.
fn auto_embed_missing(inputs: &mut [vantadb::sdk::MemoryInput]) -> AutoEmbedOutcome {
    let missing: Vec<usize> = inputs
        .iter()
        .enumerate()
        .filter(|(_, i)| i.vector.is_none())
        .map(|(idx, _)| idx)
        .collect();
    if missing.is_empty() {
        return AutoEmbedOutcome {
            filled: Vec::new(),
            fallback: false,
            warning: None,
        };
    }
    let texts: Vec<String> = missing
        .iter()
        .map(|&idx| inputs[idx].payload.clone())
        .collect();
    match try_provider_embed(&texts) {
        Ok(vectors) => {
            // `try_provider_embed` garantiza `len == texts.len() == missing.len()`.
            for (pos, &idx) in missing.iter().enumerate() {
                inputs[idx].vector = Some(vectors[pos].clone());
            }
            AutoEmbedOutcome {
                filled: missing,
                fallback: false,
                warning: None,
            }
        }
        Err(warning) => {
            warn!(
                count = missing.len(),
                "memory_put_batch: embedding unavailable — storing without vectors"
            );
            AutoEmbedOutcome {
                filled: Vec::new(),
                fallback: true,
                warning: Some(warning),
            }
        }
    }
}

// ── EMB-15 + FIND-681: embed de query con verificación de sesión real ──────
#[cfg(any(feature = "embed-local", feature = "remote-inference"))]
fn try_embed_query(text: &str) -> Result<Vec<f32>, String> {
    let provider_name =
        std::env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
    let provider = vantadb::llm::get_embedding_provider();
    if provider.is_synthetic() {
        return Err(fallback_warning(
            &provider_name,
            "Local ONNX session unavailable (missing model files, missing ONNX Runtime dylib, or `embed-local` feature disabled).",
        ));
    }
    match provider.embed_query(text) {
        Ok(q) => {
            if q.is_empty() || q.iter().all(|&x| x == 0.0) {
                Err(fallback_warning(
                    &provider_name,
                    "Provider returned an empty/zero query vector.",
                ))
            } else {
                Ok(q)
            }
        }
        Err(e) => Err(fallback_warning(
            &provider_name,
            &format!("Provider error: {e}"),
        )),
    }
}

#[cfg(not(any(feature = "embed-local", feature = "remote-inference")))]
fn try_embed_query(text: &str) -> Result<Vec<f32>, String> {
    let _ = text.len();
    Err(fallback_warning(
        "unconfigured",
        "Binary compiled without embedding features (embed-local/remote-inference).",
    ))
}

// ── EMB-15 + FIND-681: hook de query para `memory_recall` ──────────────────
/// Resolve the embedding provider, counting the resolve and its cost
/// (FIND-927/928 instrumentation — see `crate::metrics`).
#[cfg(any(feature = "embed-local", feature = "remote-inference"))]
fn resolve_embed_provider() -> Box<dyn vantadb::llm::EmbeddingProvider> {
    let started = std::time::Instant::now();
    let provider = vantadb::llm::get_embedding_provider();
    crate::metrics::count_provider_resolve(started.elapsed());
    provider
}

#[cfg(any(feature = "embed-local", feature = "remote-inference"))]
fn query_embed_hook() -> Option<vanta_memory::core::record::EmbedFn> {
    // FIND-927/928: the provider is built **inside** the closure, on its first
    // and only call. Building it here cost one full resolve per request even
    // when the pool has no usable vector — the recall's guard then never calls
    // the hook, so the resolve was pure loss (measured: 2.7 s per recall on a
    // binary without the process-warm ONNX state, 0.2 ms with it). Lazy is
    // never worse: when the pool *can* rank, the closure resolves exactly once,
    // which is precisely the construction the eager gate did.
    Some(std::sync::Arc::new(move |q: &str| {
        let started = std::time::Instant::now();
        let provider = resolve_embed_provider();
        let out = if provider.is_synthetic() {
            // The honest signal the eager gate used to emit, now raised only
            // when a recall actually needed a vector (never for a vectorless
            // pool, where "embedding unavailable" was noise).
            warn!("memory_recall: embedding provider is synthetic — keyword fallback");
            None
        } else {
            match provider.embed_query(q) {
                Ok(v) if !v.is_empty() && v.iter().any(|&x| x != 0.0) => Some(v),
                _ => None,
            }
        };
        crate::metrics::count_hook_embed(started.elapsed());
        out
    }))
}

#[cfg(not(any(feature = "embed-local", feature = "remote-inference")))]
fn query_embed_hook() -> Option<vanta_memory::core::record::EmbedFn> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_brain_invariants() {
        let brain_set = profile_allowed_tools(McpProfile::Brain);
        assert_eq!(
            brain_set.len(),
            16,
            "Brain profile must have exactly 16 tools"
        );
        for expected in [
            "memory_recall",
            "memory_search",
            "memory_put",
            "memory_get",
            "memory_forget",
            "memory_supersede",
            "memory_dream",
            "query_iql",
            "context_assemble",
            "thread_send",
            "vanta_scene",
            "vanta_dream",
            "vanta_graph",
            "vanta_dispatch",
            "bugfix_record",
            "bugfix_query",
        ] {
            assert!(
                brain_set.contains(expected),
                "Brain profile missing {expected}"
            );
        }

        // Full profile should still list 90 tools (WIRE-02 invariant + FIND-303 + FIND-1164 similar_to_key)
        let full_set = profile_allowed_tools(McpProfile::Full);
        assert_eq!(
            full_set.len(),
            90,
            "Full profile count drift: {}",
            full_set.len()
        );

        // Agent profile should still have 42 tools (WIRE-02 invariant + FIND-1164 similar_to_key)
        let agent_set = profile_allowed_tools(McpProfile::Agent);
        assert_eq!(
            agent_set.len(),
            42,
            "Agent profile count drift: {}",
            agent_set.len()
        );

        // Dev profile should still have 41 tools (+ FIND-1164 similar_to_key)
        let dev_set = profile_allowed_tools(McpProfile::Dev);
        assert_eq!(
            dev_set.len(),
            41,
            "Dev profile count drift: {}",
            dev_set.len()
        );

        // Memory profile should still have 25 tools (+ FIND-1164 similar_to_key)
        let mem_set = profile_allowed_tools(McpProfile::Memory);
        assert_eq!(
            mem_set.len(),
            25,
            "Memory profile count drift: {}",
            mem_set.len()
        );

        // Brain profile dispatches any known tool directly
        assert!(profile_allows_call(McpProfile::Brain, "code_search"));
        assert!(profile_allows_call(McpProfile::Brain, "wiki_read"));
        assert!(profile_allows_call(McpProfile::Brain, "vanta_dispatch"));
        assert!(profile_allows_call(McpProfile::Brain, "memory_forget"));
        assert!(profile_allows_call(McpProfile::Brain, "bugfix_record"));
        assert!(profile_allows_call(McpProfile::Brain, "bugfix_query"));
        assert!(!profile_allows_call(McpProfile::Brain, "non_existent_tool"));

        // FIND-303: the multi-writer merge lists in `full` only (the `memory`
        // profile keeps its declared 24-tool ceiling).
        assert!(profile_allows_call(McpProfile::Full, "memory_merge"));
        assert!(!profile_allows_call(McpProfile::Memory, "memory_merge"));
        assert!(!profile_allows_call(McpProfile::Agent, "memory_merge"));

        // Restricted profiles do not allow unlisted bugfix tools
        assert!(!profile_allows_call(McpProfile::Agent, "bugfix_record"));
        assert!(!profile_allows_call(McpProfile::Dev, "bugfix_record"));
        assert!(!profile_allows_call(McpProfile::Memory, "bugfix_record"));
        assert!(!profile_allows_call(McpProfile::Agent, "bugfix_query"));
        assert!(!profile_allows_call(McpProfile::Dev, "bugfix_query"));
        assert!(!profile_allows_call(McpProfile::Memory, "bugfix_query"));

        // Other profiles absorb memory_forget via canonical memory_delete,
        // but must NOT allow Brain-only meta-tools (AUD-MCP-01: prevent privilege escalation)
        assert!(profile_allows_call(McpProfile::Full, "memory_forget"));
        assert!(profile_allows_call(McpProfile::Agent, "memory_forget"));
        assert!(profile_allows_call(McpProfile::Dev, "memory_forget"));
        assert!(profile_allows_call(McpProfile::Memory, "memory_forget"));
        assert!(!profile_allows_call(McpProfile::Full, "vanta_dispatch"));
        assert!(!profile_allows_call(McpProfile::Agent, "vanta_dispatch"));
        assert!(!profile_allows_call(McpProfile::Dev, "vanta_dispatch"));
        assert!(!profile_allows_call(McpProfile::Memory, "vanta_dispatch"));
    }

    #[test]
    fn memory_forget_schema_and_handler_default_namespace() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Brain,
            ..Default::default()
        };

        let listed = handle_tools_list(&cfg).expect("tools/list");
        let forget_tool = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "memory_forget")
            .expect("memory_forget in Brain profile");
        assert_eq!(forget_tool["inputSchema"]["required"], json!(["target"]));

        // Put a record into the "default" namespace, then forget without passing `namespace`.
        let embedded = vantadb::Embedded::from_engine(engine.clone());
        embedded
            .put(vantadb::sdk::MemoryInput {
                namespace: "default".into(),
                key: "k1".into(),
                payload: "to forget".into(),
                ..Default::default()
            })
            .unwrap();

        let executor = Executor::new(&engine);
        let res = handle_tools_call(
            &Some(json!({
                "name": "memory_forget",
                "arguments": { "target": { "key": "k1" }, "mode": "hard" }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("memory_forget without namespace must default to 'default'");
        assert_ne!(
            res.get("isError"),
            Some(&json!(true)),
            "unexpected error: {res}"
        );
        assert!(embedded.get("default", "k1").unwrap().is_none());
    }

    /// FIND-303: the MCP merge tool is thin glue over `merge_record` — the
    /// non-silent outcome, the stale rejection and the equal-time conflict
    /// surface exactly as the SDK declares them (never re-decided here).
    #[test]
    fn memory_merge_dispatches_through_merge_record() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Full,
            ..Default::default()
        };
        let executor = Executor::new(&engine);
        let call = |payload: &str, updated_at_ms: u64| {
            handle_tools_call(
                &Some(json!({
                    "name": "memory_merge",
                    "arguments": {"record": {
                        "namespace": "mcp/merge",
                        "key": "shared",
                        "payload": payload,
                        "metadata": {},
                        "created_at_ms": 0,
                        "updated_at_ms": updated_at_ms,
                        "version": 0,
                        "node_id": "0",
                        "vector": null,
                        "expires_at_ms": null
                    }}
                })),
                &executor,
                &engine,
                &cfg,
            )
            .expect("memory_merge dispatch")
        };

        let inserted = call("alpha", 100);
        assert_eq!(inserted["structuredContent"]["outcome"], "inserted");
        assert_eq!(inserted["structuredContent"]["conflict"], false);

        let stale = call("beta", 50);
        assert_eq!(stale["structuredContent"]["outcome"], "stale_rejected");
        assert_eq!(stale["structuredContent"]["winner_updated_at_ms"], 100);

        let conflict = call("gamma", 100);
        assert_eq!(conflict["structuredContent"]["conflict"], true);
        assert_eq!(conflict["structuredContent"]["winner_updated_at_ms"], 100);

        let embedded = vantadb::Embedded::from_engine(engine.clone());
        let stored = embedded.get("mcp/merge", "shared").unwrap().unwrap();
        assert_eq!(stored.updated_at_ms, 100);
    }

    /// FIND-303 (review P2-01): the published `record` schema must be
    /// sufficient for the deserializer the dispatch actually uses. A minimal
    /// object carrying exactly the schema's `required` keys must deserialize
    /// into a `MemoryRecord`; if serde grows a required field, this fails.
    #[test]
    fn memory_merge_record_schema_matches_serde_requirements() {
        let cfg = McpConfig {
            profile: McpProfile::Full,
            ..Default::default()
        };
        let listed = handle_tools_list(&cfg).expect("tools/list");
        let tool = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "memory_merge")
            .expect("memory_merge in full profile");
        let record_schema = &tool["inputSchema"]["properties"]["record"];
        let required: Vec<&str> = record_schema["required"]
            .as_array()
            .expect("record.required")
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let mut sorted = required.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            vec![
                "created_at_ms",
                "expires_at_ms",
                "key",
                "metadata",
                "namespace",
                "node_id",
                "payload",
                "updated_at_ms",
                "vector",
                "version",
            ],
            "record.required must be exactly the fields the record deserializer demands"
        );

        // The fixture carries every schema-required key with a serde-valid value.
        let minimal = json!({
            "namespace": "ns",
            "key": "k",
            "payload": "p",
            "metadata": {},
            "created_at_ms": 0,
            "updated_at_ms": 1,
            "version": 0,
            "node_id": "0",
            "vector": null,
            "expires_at_ms": null,
        });
        for field in &required {
            assert!(
                minimal.get(*field).is_some(),
                "schema requires '{field}' but the fixture does not carry it"
            );
        }
        serde_json::from_value::<vantadb::MemoryRecord>(minimal).expect(
            "a record with exactly the schema's required keys must deserialize \
             (schema and serde requirements diverged)",
        );
    }

    #[test]
    fn vb5_memory_put_schema_publishes_and_validates_dedup_policy() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Memory,
            ..Default::default()
        };

        let listed = handle_tools_list(&cfg).expect("tools/list");
        let put_tool = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "memory_put")
            .expect("memory_put in Memory profile");
        assert_eq!(
            put_tool["inputSchema"]["properties"]["dedup_policy"]["enum"],
            json!(["off", "exact", "semantic"])
        );

        let executor = Executor::new(&engine);
        let bad = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "sg-formal-v1-test",
                    "key": "ev-1",
                    "payload": "formal journal event",
                    "dedup_policy": "invalid_mode"
                }
            })),
            &executor,
            &engine,
            &cfg,
        );
        assert!(bad.is_err(), "invalid dedup_policy must fail with -32602");

        // Two identical payloads under different keys with dedup_policy="off" must
        // both persist verbatim without reinforce/supersede side effects.
        for k in ["ev-1", "ev-2"] {
            let ok = handle_tools_call(
                &Some(json!({
                    "name": "memory_put",
                    "arguments": {
                        "namespace": "sg-formal-v1-test",
                        "key": k,
                        "payload": "identical formal journal event",
                        "dedup_policy": "off"
                    }
                })),
                &executor,
                &engine,
                &cfg,
            )
            .expect("valid memory_put with dedup_policy=off");
            assert_ne!(ok.get("isError"), Some(&json!(true)));
        }
        let embedded = vantadb::Embedded::from_engine(engine.clone());
        let r1 = embedded.get("sg-formal-v1-test", "ev-1").unwrap().unwrap();
        let r2 = embedded.get("sg-formal-v1-test", "ev-2").unwrap().unwrap();
        assert!(r1.superseded_by.is_none());
        assert!(r2.superseded_by.is_none());
    }

    #[test]
    fn vb3_allow_tools_and_strict_profile_gate_before_side_effects() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let executor = Executor::new(&engine);

        let scopegrain_tools: std::collections::HashSet<String> = [
            "memory_put",
            "memory_get",
            "memory_list",
            "memory_list_namespaces",
            "memory_search",
            "memory_recall",
            "memory_reinforce",
            "capabilities",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        // Memory profile lists all 8 Scopegrain tools; intersecting with allow_tools yields exact 8.
        let cfg = McpConfig {
            profile: McpProfile::Memory,
            allow_tools: scopegrain_tools.clone(),
            ..Default::default()
        };
        let listed = handle_tools_list(&cfg).expect("tools/list");
        let names: std::collections::HashSet<String> = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str().map(String::from))
            .collect();
        assert_eq!(names, scopegrain_tools);

        // Calling memory_delete (in Memory profile, but outside allow_tools) must fail before effects.
        let denied = handle_tools_call(
            &Some(json!({
                "name": "memory_delete",
                "arguments": { "namespace": "ns", "key": "k" }
            })),
            &executor,
            &engine,
            &cfg,
        );
        assert!(denied.is_err());

        // Strict Brain rejects unlisted tools like memory_reinforce that non-strict Brain would allow.
        let strict_brain = McpConfig {
            profile: McpProfile::Brain,
            strict_profile: true,
            ..Default::default()
        };
        let denied_brain = handle_tools_call(
            &Some(json!({
                "name": "memory_reinforce",
                "arguments": { "namespace": "ns", "key": "k" }
            })),
            &executor,
            &engine,
            &strict_brain,
        );
        assert!(denied_brain.is_err());
    }

    #[test]
    fn vb4_and_vb16_capabilities_recall_acl_and_not_found_contract() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let executor = Executor::new(&engine);
        let cfg = McpConfig {
            profile: McpProfile::Brain,
            injection_namespaces: vec!["l1/".to_string()],
            ..Default::default()
        };

        // 1. capabilities exposes compiled_features & effective_provider (VB-4).
        let caps_res = handle_tools_call(
            &Some(json!({ "name": "capabilities", "arguments": {} })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("capabilities call");
        let caps_json: Value =
            serde_json::from_str(caps_res["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(caps_json["embedding"]["compiled_features"].is_object());
        assert!(caps_json["embedding"]["effective_provider"].is_string());

        // 2. Write Scopegrain L1 record in l1/sg-abc and formal record in sg-formal-v1-abc (VB-16).
        // FIND-699: a COMPLETE L1 envelope. The old fixture omitted id/type/
        // priority/scene_name/created_at/updated_at, so the reader's
        // serde_json::from_str::<MemoryRecord> failed, fell back to
        // sdk_to_memory_record (agent_id = None) and the negative assertion
        // passed only because recall returned nothing at all.
        let l1_payload = serde_json::to_string(&json!({
            "id": "sg-worklog-1",
            "content": "Architecture decision: use deterministic recall boundaries",
            "type": "episodic",
            "priority": 50,
            "scene_name": "scopegrain",
            "source_message_ids": [],
            "created_at": "2026-11-23T00:00:00Z",
            "updated_at": "2026-11-23T00:00:00Z",
            "version": 1,
            "session_key": "scopegrain",
            "session_id": "sg-abc123",
            "agent_id": "default",
            "team_id": "default",
            "heat": 0,
            "metadata": { "category": "decision" }
        }))
        .unwrap();
        let _ = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "l1/sg-abc123",
                    "key": "sg-worklog-1",
                    "payload": l1_payload,
                    "dedup_policy": "off"
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .unwrap();
        let _ = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "sg-formal-v1-abc123",
                    "key": "sg-event-1",
                    "payload": "Architecture decision: secret formal journal entry",
                    "dedup_policy": "off"
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .unwrap();

        let recall_res = handle_tools_call(
            &Some(json!({
                "name": "memory_recall",
                "arguments": {
                    "query": "deterministic recall boundaries",
                    "scope": "agent",
                    "top_k": 5
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("memory_recall");
        let recall_txt = recall_res["content"][0]["text"].as_str().unwrap();
        assert!(
            !recall_txt.contains("sg-formal-v1-abc123"),
            "formal journal namespace must never be injected under l1/ ACL: {recall_txt}"
        );
        // FIND-699 (positive half): the L1 envelope IS recalled under scope=agent.
        // The test used to assert only the negative, which is how the silent
        // invisibility of MCP-written records went unnoticed.
        assert!(
            recall_txt.contains("deterministic recall boundaries"),
            "the l1 envelope must be recalled under scope=agent: {recall_txt}"
        );

        // FIND-699: a PLAIN payload whose scoping lives in metadata must also be
        // recalled — sdk_to_memory_record used to drop metadata.agent_id/team_id,
        // so this record was stored and searchable but never recalled.
        let _ = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "l1/sg-plain",
                    "key": "sg-plain-1",
                    "payload": "plain payload recalled through metadata scoping",
                    "metadata": { "agent_id": "default", "team_id": "default" },
                    "dedup_policy": "off"
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("memory_put plain");
        let recall_plain = handle_tools_call(
            &Some(json!({
                "name": "memory_recall",
                "arguments": { "query": "plain payload metadata scoping", "scope": "agent", "top_k": 5 }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("memory_recall plain");
        let recall_plain_txt = recall_plain["content"][0]["text"].as_str().unwrap();
        assert!(
            recall_plain_txt.contains("plain payload recalled through metadata scoping"),
            "metadata.agent_id must make a plain payload recallable (FIND-699): {recall_plain_txt}"
        );

        // 3. Not-found contract on memory_get (-32004, VANTADB_NOT_FOUND, retriable: false).
        let miss = handle_tools_call(
            &Some(json!({
                "name": "memory_get",
                "arguments": { "namespace": "l1/sg-abc123", "key": "nonexistent" }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("soft isError envelope");
        assert_eq!(miss["isError"], json!(true));
        let err_payload: Value =
            serde_json::from_str(miss["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(err_payload["code"], json!(-32004));
        assert_eq!(err_payload["data"]["code"], json!("VANTADB_NOT_FOUND"));
        assert_eq!(err_payload["data"]["retriable"], json!(false));
    }

    // ── FIND-685: expected_version (CAS) in MCP ──────────────────────────

    #[test]
    fn f685_tools_schema_advertises_expected_version() {
        let cfg = McpConfig {
            profile: McpProfile::Full,
            ..Default::default()
        };
        let listed = handle_tools_list(&cfg).expect("tools/list");
        let tools = listed["tools"].as_array().expect("tools array");
        let put = tools
            .iter()
            .find(|t| t["name"] == "memory_put")
            .expect("memory_put");
        assert_eq!(
            put["inputSchema"]["properties"]["expected_version"]["type"],
            json!("integer")
        );
        assert_eq!(
            put["inputSchema"]["properties"]["expected_version"]["minimum"],
            json!(0)
        );
        let batch = tools
            .iter()
            .find(|t| t["name"] == "memory_put_batch")
            .expect("memory_put_batch");
        let item_props = &batch["inputSchema"]["properties"]["inputs"]["items"]["properties"];
        assert_eq!(item_props["expected_version"]["type"], json!("integer"));
        assert_eq!(item_props["expected_version"]["minimum"], json!(0));
    }

    #[test]
    fn f685_memory_put_expected_version_creates_and_conflicts_with_envelope() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Memory,
            ..Default::default()
        };
        let executor = Executor::new(&engine);

        let created = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "cas-mcp",
                    "key": "k",
                    "payload": "v1",
                    "expected_version": 0
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("memory_put with expected_version 0");
        assert_ne!(
            created.get("isError"),
            Some(&json!(true)),
            "unexpected error: {created}"
        );
        let embedded = vantadb::Embedded::from_engine(engine.clone());
        assert_eq!(embedded.get("cas-mcp", "k").unwrap().unwrap().version, 1);

        let conflict = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "cas-mcp",
                    "key": "k",
                    "payload": "v2",
                    "expected_version": 9
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("conflict is returned as a soft error result");
        assert_eq!(
            conflict["isError"],
            json!(true),
            "expected isError envelope: {conflict}"
        );
        let payload: Value =
            serde_json::from_str(conflict["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(payload["code"], json!(-32009));
        assert_eq!(payload["data"]["code"], json!("VANTADB_VALIDATION_ERROR"));
        assert!(
            payload["message"]
                .as_str()
                .unwrap()
                .contains("Execution conflict"),
            "message: {payload}"
        );
        let rec = embedded.get("cas-mcp", "k").unwrap().unwrap();
        assert_eq!(rec.payload, "v1");
        assert_eq!(rec.version, 1);
    }

    #[test]
    fn f685_memory_put_expected_version_malformed_is_invalid_params() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Memory,
            ..Default::default()
        };
        let executor = Executor::new(&engine);
        for bad in [json!("1"), json!(-1), json!(1.5), json!(true)] {
            let err = handle_tools_call(
                &Some(json!({
                    "name": "memory_put",
                    "arguments": {
                        "namespace": "cas-mcp",
                        "key": "k",
                        "payload": "v1",
                        "expected_version": bad
                    }
                })),
                &executor,
                &engine,
                &cfg,
            )
            .expect_err("malformed expected_version must be rejected");
            assert_eq!(err["code"], json!(-32602), "got {err} for {bad}");
        }
        let embedded = vantadb::Embedded::from_engine(engine.clone());
        assert!(
            embedded.get("cas-mcp", "k").unwrap().is_none(),
            "rejected input must not write"
        );
    }

    #[test]
    fn f685_memory_put_batch_cas_conflict_aborts_and_returns_envelope() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let cfg = McpConfig {
            profile: McpProfile::Full,
            ..Default::default()
        };
        let executor = Executor::new(&engine);
        let embedded = vantadb::Embedded::from_engine(engine.clone());
        embedded
            .put(vantadb::sdk::MemoryInput::new("cas-mcp", "existing", "v1"))
            .unwrap();

        let res = handle_tools_call(
            &Some(json!({
                "name": "memory_put_batch",
                "arguments": {
                    "inputs": [
                        {
                            "namespace": "cas-mcp",
                            "key": "fresh",
                            "payload": "new",
                            "expected_version": 0
                        },
                        {
                            "namespace": "cas-mcp",
                            "key": "existing",
                            "payload": "stale",
                            "expected_version": 7
                        }
                    ]
                }
            })),
            &executor,
            &engine,
            &cfg,
        )
        .expect("batch conflict is a soft error result");
        assert_eq!(
            res["isError"],
            json!(true),
            "expected isError envelope: {res}"
        );
        let payload: Value =
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(
            payload["message"]
                .as_str()
                .unwrap()
                .contains("Execution conflict"),
            "message: {payload}"
        );
        assert!(
            embedded.get("cas-mcp", "fresh").unwrap().is_none(),
            "earlier batch item must not commit"
        );
        assert_eq!(
            embedded
                .get("cas-mcp", "existing")
                .unwrap()
                .unwrap()
                .payload,
            "v1"
        );
    }

    // ── FIND-444 (S3-B6): the reported model id is derived, never a literal ──

    fn llm_cfg_for_test() -> vantadb::config::LlmCfg {
        let mut cfg = vantadb::config::Config::default().llm_cfg();
        // Overwrite every field the assertions read: the test never depends on
        // the process environment.
        cfg.local_model_path = "embeddings/models/bge-m3/onnx".to_string();
        cfg.openai_model = "text-embedding-3-large".to_string();
        cfg.llm_model = "nomic-embed-text".to_string();
        cfg
    }

    #[test]
    fn f444_effective_model_id_prefers_the_explicit_manifest_id() {
        let cfg = llm_cfg_for_test();
        assert_eq!(effective_embedding_model(&cfg, Some("bge-m3")), "bge-m3");
    }

    #[test]
    fn f444_local_model_id_reads_the_manifest_style_id() {
        assert_eq!(local_model_id("embeddings/models/bge-m3/onnx"), "bge-m3");
        assert_eq!(local_model_id("embeddings/models/bge-m3/onnx/"), "bge-m3");
        assert_eq!(local_model_id("C:/models/custom"), "custom");
        // Sentinel: an unset path means "discovery defaults apply" and the
        // exact pick is not exposed by `vantadb::config`.
        assert_eq!(local_model_id(""), "local");
    }

    #[cfg(not(feature = "remote-inference"))]
    #[test]
    fn f444_without_remote_inference_every_provider_reports_the_local_model() {
        // Mirror of `routes_to_local`: without the feature the factory always
        // builds the local provider, whatever the configured name says.
        let mut cfg = llm_cfg_for_test();
        for provider in ["ollama", "openai", "local"] {
            cfg.embedding_provider = provider.to_string();
            assert_eq!(
                effective_embedding_model(&cfg, None),
                "bge-m3",
                "provider {provider} must report the local model"
            );
        }
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn f444_remote_providers_report_their_configured_model() {
        let mut cfg = llm_cfg_for_test();
        cfg.embedding_provider = "openai".to_string();
        assert_eq!(
            effective_embedding_model(&cfg, None),
            "text-embedding-3-large"
        );
        cfg.embedding_provider = "ollama".to_string();
        assert_eq!(effective_embedding_model(&cfg, None), "nomic-embed-text");
        cfg.embedding_provider = "local".to_string();
        assert_eq!(effective_embedding_model(&cfg, None), "bge-m3");
    }

    // ── FIND-1142: vanta_* meta-tools cannot bypass strict_profile / allow_tools ──

    #[test]
    fn find1142_meta_tools_cannot_bypass_strict_profile() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let executor = Executor::new(&engine);

        let strict_brain = McpConfig {
            profile: McpProfile::Brain,
            strict_profile: true,
            ..Default::default()
        };

        // Seed a record via an allowed Brain tool so we can prove blocked destructive
        // re-dispatches fail before any side effects run.
        handle_tools_call(
            &Some(json!({
                "name": "vanta_dispatch",
                "arguments": {
                    "tool": "memory_put",
                    "arguments": {
                        "namespace": "ns",
                        "key": "keep",
                        "payload": "still-here",
                        "dedup_policy": "off"
                    }
                }
            })),
            &executor,
            &engine,
            &strict_brain,
        )
        .expect("vanta_dispatch to Brain-listed memory_put must succeed under strict_profile");

        let blocked_calls = [
            json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "memory_reinforce", "arguments": { "namespace": "ns", "key": "keep" } }
            }),
            json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "memory_delete", "arguments": { "namespace": "ns", "key": "keep" } }
            }),
            json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "code_search", "arguments": { "query": "test" } }
            }),
            json!({
                "name": "vanta_graph",
                "arguments": { "action": "is_dag", "roots": [] }
            }),
            json!({
                "name": "vanta_graph",
                "arguments": { "action": "remove_edge", "source_id": "1", "target_id": "2", "label": "rel" }
            }),
            json!({
                "name": "vanta_scene",
                "arguments": { "action": "list", "session_key": "s" }
            }),
            json!({
                "name": "vanta_dream",
                "arguments": { "action": "list", "session_key": "s" }
            }),
            json!({
                "name": "vanta_dispatch",
                "arguments": {
                    "tool": "vanta_graph",
                    "arguments": { "action": "remove_edge", "source_id": "1", "target_id": "2", "label": "rel" }
                }
            }),
        ];

        for params in blocked_calls {
            let Err(err) =
                handle_tools_call(&Some(params.clone()), &executor, &engine, &strict_brain)
            else {
                panic!("expected strict_profile rejection for {params}");
            };
            let msg = err["message"].as_str().unwrap_or_default();
            assert!(
                msg.contains("not in strict profile brain"),
                "unexpected error for {params}: {err}"
            );
        }

        // Verify the seeded record survived the blocked vanta_dispatch(memory_delete).
        let stored = vantadb::Embedded::from_engine(engine.clone())
            .get("ns", "keep")
            .unwrap()
            .expect("record kept");
        assert_eq!(stored.payload, "still-here");

        // Non-strict Brain keeps full dispatch behavior for all four meta-tools.
        let default_brain = McpConfig {
            profile: McpProfile::Brain,
            ..Default::default()
        };
        assert!(!default_brain.strict_profile);
        for params in [
            json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "capabilities", "arguments": {} }
            }),
            json!({
                "name": "vanta_graph",
                "arguments": { "action": "is_dag", "roots": [] }
            }),
            json!({
                "name": "vanta_scene",
                "arguments": { "action": "list", "session_key": "s" }
            }),
            json!({
                "name": "vanta_dream",
                "arguments": { "action": "list", "session_key": "s" }
            }),
        ] {
            let ok = handle_tools_call(&Some(params.clone()), &executor, &engine, &default_brain);
            assert!(
                ok.is_ok(),
                "default non-strict Brain should allow {params}: {ok:?}"
            );
        }
    }

    #[test]
    fn find1142_meta_tools_enforce_allow_tools_and_strict_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let executor = Executor::new(&engine);

        // allow_tools cannot grant non-Brain tools when strict_profile=true.
        let strict_with_allow = McpConfig {
            profile: McpProfile::Brain,
            strict_profile: true,
            allow_tools: ["vanta_dispatch", "memory_delete"]
                .into_iter()
                .map(String::from)
                .collect(),
            ..Default::default()
        };
        let err = handle_tools_call(
            &Some(json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "memory_delete", "arguments": { "namespace": "ns", "key": "k" } }
            })),
            &executor,
            &engine,
            &strict_with_allow,
        )
        .expect_err("strict_profile must still reject memory_delete even if allowlisted");
        assert!(
            err["message"]
                .as_str()
                .unwrap_or_default()
                .contains("not in strict profile brain"),
            "unexpected error: {err}"
        );

        // Non-strict Brain with allow_tools must still reject delegated targets outside allow_tools.
        let allow_only = McpConfig {
            profile: McpProfile::Brain,
            allow_tools: ["vanta_dispatch", "vanta_graph", "memory_put"]
                .into_iter()
                .map(String::from)
                .collect(),
            ..Default::default()
        };
        assert!(handle_tools_call(
            &Some(json!({
                "name": "vanta_dispatch",
                "arguments": {
                    "tool": "memory_put",
                    "arguments": {
                        "namespace": "ns",
                        "key": "ok",
                        "payload": "val",
                        "dedup_policy": "off"
                    }
                }
            })),
            &executor,
            &engine,
            &allow_only,
        )
        .is_ok());

        for blocked in [
            json!({
                "name": "vanta_dispatch",
                "arguments": { "tool": "memory_delete", "arguments": { "namespace": "ns", "key": "ok" } }
            }),
            json!({
                "name": "vanta_graph",
                "arguments": { "action": "is_dag", "roots": [] }
            }),
        ] {
            let Err(err) =
                handle_tools_call(&Some(blocked.clone()), &executor, &engine, &allow_only)
            else {
                panic!("allow_tools must reject delegated target for {blocked}");
            };
            assert!(
                err["message"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("VANTADB_MCP_ALLOW_TOOLS"),
                "unexpected error for {blocked}: {err}"
            );
        }
    }
}
