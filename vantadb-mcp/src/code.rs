//! MCP tool handlers for the `code_*` tools (MEM-32).
//!
//! Nine query-only tools over the built-in graphrag (`src/graphrag/` +
//! `src/graph.rs` traversal primitives) — D28: no external codegraph
//! dependency. Every tool is a thin read-only wrapper; all logic lives in the
//! core SDK (no duplicated semantics).
//!
//! Tool↔primitive mapping (documented per plan pre-mortem 1):
//!
//! | Tool | Primitive | Edge direction |
//! |---|---|---|
//! | `code_search` | `Embedded::graphrag_search` (own pipeline) | n/a |
//! | `code_explore` | `get_node` + depth-1 BFS Forward/Reverse | explicit |
//! | `code_callers` | depth-1 BFS `Reverse` minus root (incoming edges) | Reverse |
//! | `code_callees` | depth-1 BFS `Forward` minus root (outgoing edges) | Forward |
//! | `code_impact` | `graph_bfs(id, max_depth, direction)` reachable subgraph | parameterized |
//! | `code_node` | `get_node` → `NodeRecord` | n/a |
//! | `code_status` | `operational_metrics()` snapshot + declared index freshness | `namespace` (optional) |
//! | `code_files` | `Embedded::list` filtered to `kind=file` records written by `code_index` | `namespace` |
//! | `code_cycles` | file records + `imports` edges → strongly connected components (Tarjan) | `namespace` |

use crate::config::McpConfig;
use crate::error::McpError;
use crate::validation::{
    error_content, error_content_vanta, serialize_content, text_content, validate_identifier,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use vantadb::graph::TraversalDirection;
use vantadb::sdk::{
    Embedded, FilterOp, MemoryFilterItem, MemoryListOptions, NodeRecord, Value as SdkValue,
};
use vantadb::storage::StorageEngine;

/// Default traversal depth for `code_impact`.
const IMPACT_DEFAULT_DEPTH: usize = 3;
/// Hard cap for `code_impact` depth — keeps a runaway traversal bounded.
const IMPACT_MAX_DEPTH: usize = 10;

/// Edge label between a file and a file it imports (`vantadb-code`).
const EDGE_IMPORTS: &str = "imports";
/// Edge label from a file record to each symbol it declares (`vantadb-code`).
const EDGE_DEFINES: &str = "defines";
/// Edge label from a test symbol to the code symbol it covers (`vantadb-code`).
const EDGE_TESTED_BY: &str = "tested_by";
/// Default import depth of the `code_files` affected-tests walk.
const AFFECTED_DEFAULT_DEPTH: usize = 5;
/// Hard cap for the affected-tests walk depth.
const AFFECTED_MAX_DEPTH: usize = 10;
/// Cap of files visited by the affected-tests walk (importers closure).
const AFFECTED_MAX_FILES: usize = 200;
/// Cap of tests reported by the affected-tests selection.
const AFFECTED_MAX_TESTS: usize = 100;

/// Tool definitions for `tools/list` (MEM-32).
pub(crate) fn code_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "code_search",
            "description": "GraphRAG search over the built-in pipeline (seed → expand → retrieve → context). Read-only.",
            "annotations": {
                "title": "Code Search",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Namespace to search" },
                    "query": { "type": "string", "description": "Text query used to seed the pipeline" }
                },
                "required": ["namespace", "query"]
            }
        }),
        json!({
            "name": "code_explore",
            "description": "Inspects a node plus its direct neighborhood, separating outgoing (callees) from incoming (callers) neighbors. Read-only.",
            "annotations": {
                "title": "Code Explore",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Node ID to explore (decimal string; u128 ids exceed JSON number precision)" }
                },
                "required": ["node_id"]
            }
        }),
        json!({
            "name": "code_callers",
            "description": "Lists nodes that point AT the given node (incoming edges), via reverse-edge traversal. Read-only.",
            "annotations": {
                "title": "Code Callers",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Node ID whose callers to list (decimal string)" }
                },
                "required": ["node_id"]
            }
        }),
        json!({
            "name": "code_callees",
            "description": "Lists nodes the given node points TO (outgoing edges), via forward-edge traversal. Read-only.",
            "annotations": {
                "title": "Code Callees",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Node ID whose callees to list (decimal string)" }
                },
                "required": ["node_id"]
            }
        }),
        json!({
            "name": "code_impact",
            "description": "Returns every node reachable from the given node within max_depth hops, following edges only in the requested direction (default Forward). Read-only.",
            "annotations": {
                "title": "Code Impact",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Root node ID (decimal string)" },
                    "max_depth": { "type": "number", "description": "Max hops, default 3, capped at 10" },
                    "direction": { "type": "string", "enum": ["Forward", "Reverse", "Both"], "description": "Edge direction to follow, default Forward" }
                },
                "required": ["node_id"]
            }
        }),
        json!({
            "name": "code_node",
            "description": "Fetches a single graph node by ID as a full record. Read-only.",
            "annotations": {
                "title": "Code Node",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Node ID (decimal string)" }
                },
                "required": ["node_id"]
            }
        }),
        json!({
            "name": "code_status",
            "description": "Returns an operational-metrics snapshot of the engine backing the graph. With `namespace`, adds the declared freshness of that namespace's code index: number of indexed files, last index time, the chunker version(s) they were built with, a current/stale/unknown verdict, and a layer-1 disk check (one stat per walked file comparing size+mtime against the stamps stored in the file records; `disk.stale` counts files that may have changed, `disk.hint` says to run code_watch sync, `disk.error` appears when the recorded root is unreachable). The disk check is read-only: it never deletes records nor re-indexes anything, and its verdict is advisory (the content hash of code_watch is the truth). Read-only.",
            "annotations": {
                "title": "Code Status",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Optional namespace: adds a freshness section for its code_index records (indexed files, last index time, chunker version, current/stale/unknown verdict, and the layer-1 disk check with its stale count)" }
                },
                "required": []
            }
        }),
        json!({
            "name": "code_files",
            "description": "Lists the source files indexed in a namespace by code_index: one entry per file record with path, rank (PageRank over the file-to-file `imports` graph; 0 when unranked), language and symbol_count, ordered by rank descending (ties by path). Paginated with a numeric offset cursor. With `files` (repo-relative, `/`-separated paths, e.g. the changed files of a diff) it instead selects the affected tests: it walks the `imports` graph backwards from those files (who imports them, transitively, up to `max_depth`) and collects every test symbol linked by `tested_by` edges to a symbol of an affected file. The affected response is `{files, max_depth, tests: [{path, key, covers}], complete, fallback_reason, recommendation}`. Fail-open: `complete` is false (and `recommendation` is the full suite) whenever the index cannot back a safe subset — a requested file is not indexed, file records come from another chunker generation, the tree changed on disk since the index, the walk was truncated or capped, or a graph node is unavailable. Read-only.",
            "annotations": {
                "title": "Code Files",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Namespace holding the code_index records" },
                    "limit": { "type": "number", "description": "Max files per page (default 100, capped by server config)" },
                    "cursor": { "type": "number", "description": "Numeric offset cursor from a previous page's next_cursor" },
                    "files": { "type": "array", "items": { "type": "string" }, "description": "Changed files of a diff: switches to affected-test selection instead of listing" },
                    "max_depth": { "type": "number", "description": "Max import hops for the affected walk (default 5, capped at 10)" }
                },
                "required": ["namespace"]
            }
        }),
        json!({
            "name": "code_cycles",
            "description": "Finds circular imports among the source files indexed in a namespace: rebuilds the file-to-file `imports` graph from the code_index file records and reports every strongly connected component with 2+ files (iterative Tarjan), i.e. files that import each other directly or transitively. Each cycle is the sorted list of repo paths; cycles are sorted for a deterministic answer. Read-only.",
            "annotations": {
                "title": "Code Cycles",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Namespace holding the code_index records" }
                },
                "required": ["namespace"]
            }
        }),
        json!({
            "name": "code_implementations",
            "description": "Reports the inheritance relations of an indexed type symbol: what it implements (`implements` edges: Rust `impl Trait for T`, TS `implements`), what it extends (`extends`: TS/Py class bases, Rust super-traits), what implements it, and what extends it. Edges come from real AST declarations resolved by unique name (FIND-1098), so an ambiguous or missing name produces no relation. Read-only.",
            "annotations": {
                "title": "Code Implementations",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "node_id": { "type": "string", "description": "Decimal u128 id of the type symbol (from code_search/code_node)" }
                },
                "required": ["node_id"]
            }
        }),
    ]
}

/// Dispatch a `tools/call` for one of the `code_*` tools.
///
/// Param errors surface as JSON-RPC invalid-params; domain errors (missing
/// node, unsupported tool) surface as `error_content` results the LLM can
/// self-correct — matching the existing MCP tool pattern.
pub(crate) fn handle_code_tool(
    name: &str,
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let embedded = Embedded::from_engine(storage.clone());
    match name {
        "code_search" => {
            let namespace = required_str(args, "namespace")?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            let query = required_str(args, "query")?;

            match embedded.graphrag_search(namespace, Some(query), None) {
                Ok(result) => {
                    let nodes: Vec<Value> = result
                        .nodes
                        .iter()
                        .map(|n| {
                            json!({
                                "id": n.id.to_string(),
                                "content": n.content,
                                "score": n.score,
                                "hop_distance": n.hop_distance,
                            })
                        })
                        .collect();
                    let edges: Vec<Value> = result
                        .edges
                        .iter()
                        .map(|e| {
                            json!({
                                "source": e.source.to_string(),
                                "target": e.target.to_string(),
                                "label": e.label,
                            })
                        })
                        .collect();
                    Ok(text_content(serialize_content(&json!({
                        "nodes": nodes,
                        "edges": edges,
                        "context_text": result.context_text,
                        "stats": {
                            "seeds_found": result.stats.seeds_found,
                            "nodes_expanded": result.stats.nodes_expanded,
                            "total_candidates": result.stats.total_candidates,
                            "expansion_hops_used": result.stats.expansion_hops_used,
                        },
                    }))))
                }
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "code_explore" => {
            let node_id = required_node(args)?;
            let record = match fetch_record(&embedded, node_id)? {
                Some(record) => record,
                None => return Ok(error_content(format!("Node not found: {}", node_id))),
            };
            let outgoing = neighbors(&embedded, &[node_id], 1, TraversalDirection::Forward);
            let incoming = neighbors(&embedded, &[node_id], 1, TraversalDirection::Reverse);
            Ok(text_content(serialize_content(&json!({
                "node": record,
                "outgoing": outgoing,
                "incoming": incoming,
            }))))
        }

        "code_callers" => {
            let node_id = required_node(args)?;
            let callers = neighbors(&embedded, &[node_id], 1, TraversalDirection::Reverse);
            Ok(text_content(serialize_content(
                &json!({ "callers": callers, "count": callers.len() }),
            )))
        }

        "code_callees" => {
            let node_id = required_node(args)?;
            let callees = neighbors(&embedded, &[node_id], 1, TraversalDirection::Forward);
            Ok(text_content(serialize_content(
                &json!({ "callees": callees, "count": callees.len() }),
            )))
        }

        "code_impact" => {
            let node_id = required_node(args)?;
            let raw_depth = args["max_depth"]
                .as_u64()
                .unwrap_or(IMPACT_DEFAULT_DEPTH as u64);
            let max_depth = (raw_depth as usize).clamp(1, IMPACT_MAX_DEPTH);
            // Domain errors surface as error_content (self-correctable), not
            // as JSON-RPC protocol errors.
            let direction = match args["direction"].as_str() {
                None | Some("Forward") => TraversalDirection::Forward,
                Some("Reverse") => TraversalDirection::Reverse,
                Some("Both") => TraversalDirection::Both,
                Some(other) => {
                    return Ok(error_content(format!(
                        "Invalid direction '{}' — expected 'Forward', 'Reverse', or 'Both'",
                        other
                    )))
                }
            };
            let ids = embedded
                .graph_bfs(&[node_id], max_depth, direction)
                .map_err(|e| McpError::from(e).to_json())?;
            // bfs includes the root itself; impact reports what it REACHES.
            let reached: Vec<String> = ids
                .iter()
                .filter(|&&id| id != node_id)
                .map(|id| id.to_string())
                .collect();
            Ok(text_content(serialize_content(&json!({
                "root": node_id.to_string(),
                "direction": format!("{:?}", direction),
                "max_depth": max_depth,
                "reached": reached,
                "count": reached.len(),
            }))))
        }

        "code_node" => {
            let node_id = required_node(args)?;
            let record = match fetch_record(&embedded, node_id)? {
                Some(record) => record,
                None => return Ok(error_content(format!("Node not found: {}", node_id))),
            };
            Ok(text_content(serialize_content(&record)))
        }

        "code_status" => {
            let metrics = embedded.operational_metrics();
            let snapshot = serde_json::to_value(&metrics)
                .map_err(|e| McpError::internal_error(e.to_string()).to_json())?;
            let freshness = match args["namespace"].as_str().filter(|ns| !ns.is_empty()) {
                Some(namespace) => {
                    validate_identifier(namespace, "namespace", config.max_namespace_length)
                        .map_err(|e| e.to_json())?;
                    code_freshness(&embedded, namespace, config.max_list_limit)
                        .map_err(|e| e.to_json())?
                }
                // No namespace: no per-namespace claim to make.
                None => json!({
                    "namespace": Value::Null,
                    "verdict": "unknown",
                    "indexed_files": 0,
                    "stale_files": 0,
                    "last_indexed_at_ms": Value::Null,
                    "chunker_version": Value::Null,
                    "disk": Value::Null,
                }),
            };
            Ok(text_content(serialize_content(&json!({
                "metrics": snapshot,
                "read_only": embedded.capabilities().read_only,
                "freshness": freshness,
            }))))
        }

        "code_files" => {
            let namespace = required_str(args, "namespace")?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            // A `files` list switches the tool from listing to test selection
            // for a diff (FIND-1072): the listing args are not read then.
            if args.get("files").is_some_and(|files| !files.is_null()) {
                let payload = affected_tests_payload(&embedded, namespace, args, config)
                    .map_err(|e| e.to_json())?;
                return Ok(text_content(serialize_content(&payload)));
            }
            let raw_limit = args["limit"]
                .as_u64()
                .unwrap_or(config.default_list_limit as u64);
            let limit = (raw_limit as usize).clamp(1, config.max_list_limit);
            let offset = args["cursor"].as_u64().unwrap_or(0) as usize;

            // Load every file record: the ranking order is global (rank
            // descending), and the engine cursor cannot order by a metadata
            // field. File records are bounded by the indexing caps, so the
            // full load is bounded too.
            let records = match load_indexed_files(&embedded, namespace) {
                Ok(records) => records,
                Err(e) => return Ok(error_content_vanta(e)),
            };
            let mut files: Vec<Value> = records.iter().filter_map(file_entry).collect();
            // Rank descending, path ascending: deterministic and stable
            // across pages (a page is a slice of this order, never a re-sort).
            files.sort_by(|a, b| {
                let rank_a = a["rank"].as_f64().unwrap_or(0.0);
                let rank_b = b["rank"].as_f64().unwrap_or(0.0);
                rank_b
                    .partial_cmp(&rank_a)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| {
                        a["path"]
                            .as_str()
                            .unwrap_or("")
                            .cmp(b["path"].as_str().unwrap_or(""))
                    })
            });
            let total = files.len();
            let page: Vec<Value> = files.into_iter().skip(offset).take(limit).collect();
            let next_cursor = if offset + limit < total {
                Some(offset + limit)
            } else {
                None
            };
            Ok(text_content(serialize_content(&json!({
                "namespace": namespace,
                "files": page,
                "count": page.len(),
                "total_files": total,
                "next_cursor": next_cursor,
            }))))
        }

        "code_cycles" => {
            let namespace = required_str(args, "namespace")?;
            validate_identifier(namespace, "namespace", config.max_namespace_length)
                .map_err(|e| e.to_json())?;
            match cycles_payload(&embedded, namespace) {
                Ok(payload) => Ok(text_content(serialize_content(&payload))),
                Err(e) => Ok(error_content_vanta(e)),
            }
        }

        "code_implementations" => {
            let node_id = required_node(args)?;
            let record = match fetch_record(&embedded, node_id)? {
                Some(record) => record,
                None => return Ok(error_content(format!("Node not found: {}", node_id))),
            };
            Ok(text_content(serialize_content(&implementations_payload(
                &embedded, node_id, &record,
            ))))
        }

        _ => McpError::method_not_found(format!("Tool not found: {}", name)).into_err(),
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────

/// Every `kind=file` record `code_index` wrote in `namespace`, in engine page
/// order. Shared by the `code_files` listing and its affected-tests mode: the
/// records are bounded by the indexing caps, so the full load is bounded.
fn load_indexed_files(
    embedded: &Embedded,
    namespace: &str,
) -> Result<Vec<vantadb::sdk::MemoryRecord>, vantadb::Error> {
    let mut files = Vec::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = embedded.list(
            namespace,
            MemoryListOptions {
                // `code_index` writes one record per file with `kind=file`;
                // the filter keeps the scan off the per-symbol records.
                filter_ops: Some(vec![MemoryFilterItem {
                    field: "kind".into(),
                    op: FilterOp::Eq,
                    value: SdkValue::String("file".into()),
                }]),
                limit: 500,
                cursor,
                ..MemoryListOptions::default()
            },
        )?;
        // `kind=file` is the authoritative marker; the `file:` key prefix is
        // the second guard against a foreign record declaring the metadata.
        files.extend(
            page.records
                .into_iter()
                .filter(|record| record.key.starts_with("file:")),
        );
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(files)
}

// ── `code_files` affected-tests mode (FIND-1072) ─────────────────────────

/// Reverse `imports` walk result: see [`importer_closure`].
struct ImporterClosure {
    /// Visited files (node ids) in BFS order.
    files: Vec<u128>,
    /// `defines` symbol ids per visited file.
    symbols: BTreeMap<u128, Vec<u128>>,
    /// The walk stopped on `max_depth` with importers left unvisited.
    depth_capped: bool,
    /// The walk stopped on [`AFFECTED_MAX_FILES`].
    files_capped: bool,
    /// Visited ids whose graph node was unavailable (dangling record).
    missing_nodes: usize,
}

/// Affected-test selection for a diff (FIND-1072): given the changed files,
/// the tests that cover them.
///
/// The direction matters: a changed file affects the files that IMPORT it, so
/// the walk follows `imports` backwards; from every affected file's symbols,
/// the tests are read off the `tested_by` edges (test → code, both halves).
///
/// Fail-open by contract: `complete` is true only when the index coverage
/// backs the subset (every requested file indexed, file records of the current
/// chunker generation, tree unchanged on disk, walk not capped, every graph
/// node readable). Any doubt returns `complete: false` with the reasons and
/// the full-suite recommendation, never a short list presented as safe.
fn affected_tests_payload(
    embedded: &Embedded,
    namespace: &str,
    args: &Value,
    config: &McpConfig,
) -> Result<Value, McpError> {
    let requested = requested_paths(&args["files"], config)?;
    let max_depth = match args.get("max_depth") {
        None | Some(Value::Null) => AFFECTED_DEFAULT_DEPTH,
        Some(value) => value
            .as_u64()
            .ok_or_else(|| McpError::invalid_params("'max_depth' must be a non-negative integer"))?
            as usize,
    }
    .clamp(1, AFFECTED_MAX_DEPTH);

    let records = load_indexed_files(embedded, namespace).map_err(McpError::from)?;
    // A record built by another chunker generation may predate `tested_by`
    // (v6): the edge graph of that file is not trustworthy for selection.
    // `None` counts as stale, same rule as `code_status`'s freshness verdict.
    let stale_generation = records
        .iter()
        .filter(|record| {
            !matches!(
                record.metadata.get("chunker_version"),
                Some(SdkValue::String(version)) if version == vantadb_code::CHUNKER_VERSION
            )
        })
        .count();
    let by_path: BTreeMap<String, &vantadb::sdk::MemoryRecord> = records
        .iter()
        .filter_map(|record| file_path(record).map(|path| (path, record)))
        .collect();
    let by_id: BTreeMap<u128, &vantadb::sdk::MemoryRecord> = records
        .iter()
        .map(|record| (record.node_id, record))
        .collect();

    let mut reasons: Vec<String> = Vec::new();
    if stale_generation > 0 {
        reasons.push(format!(
            "{stale_generation} file record(s) were built by another chunker generation (run code_index): tested_by edges may be missing"
        ));
    }
    let requested: Vec<String> = if requested.len() > AFFECTED_MAX_FILES {
        reasons.push(format!(
            "changed-file list capped at {AFFECTED_MAX_FILES} ({} given)",
            requested.len()
        ));
        requested.into_iter().take(AFFECTED_MAX_FILES).collect()
    } else {
        requested
    };

    let mut seeds: Vec<u128> = Vec::new();
    for path in &requested {
        match by_path.get(path.as_str()) {
            Some(record) => seeds.push(record.node_id),
            None => reasons.push(format!("file not indexed: {path}")),
        }
    }
    reasons.extend(disk_coverage_reasons(embedded, namespace));

    let closure = importer_closure(embedded, &seeds, max_depth)?;
    if closure.depth_capped {
        reasons.push(format!(
            "import walk hit max_depth {max_depth}: deeper importers were not visited"
        ));
    }
    if closure.files_capped {
        reasons.push(format!("import walk capped at {AFFECTED_MAX_FILES} files"));
    }
    if closure.missing_nodes > 0 {
        reasons.push(format!(
            "{} file node(s) unavailable during the walk: the index is inconsistent",
            closure.missing_nodes
        ));
    }

    let mut incomplete = 0usize;
    for id in &closure.files {
        let Some(record) = by_id.get(id) else {
            continue;
        };
        // A symbol the manifest declares but no `defines` edge reaches is
        // invisible to the test selection.
        if manifest_symbols(record) > closure.symbols.get(id).map_or(0, Vec::len) {
            incomplete += 1;
        }
    }
    if incomplete > 0 {
        reasons.push(format!(
            "{incomplete} affected file(s) have symbols unreachable via defines edges: the symbol graph is incomplete"
        ));
    }

    // One node read per symbol of the affected files: `tested_by` halves name
    // both endpoints (reverse half = the covering test, forward = covered).
    let mut symbol_keys: BTreeMap<u128, String> = BTreeMap::new();
    let mut covers: BTreeMap<u128, BTreeSet<u128>> = BTreeMap::new();
    let mut missing_symbols = 0usize;
    for symbols in closure.symbols.values() {
        for symbol_id in symbols {
            let Some(node) = embedded.get_node(*symbol_id).map_err(McpError::from)? else {
                missing_symbols += 1;
                continue;
            };
            if let Some(key) = node_key(&node) {
                symbol_keys.insert(*symbol_id, key);
            }
            for edge in node
                .edges
                .iter()
                .filter(|edge| edge.label == EDGE_TESTED_BY)
            {
                if edge.reverse {
                    covers.entry(edge.target).or_default().insert(*symbol_id);
                } else {
                    covers.entry(*symbol_id).or_default().insert(edge.target);
                }
            }
        }
    }

    let mut entries: Vec<(String, String, Vec<String>)> = Vec::new();
    for (test_id, covered) in &covers {
        let Some(node) = embedded.get_node(*test_id).map_err(McpError::from)? else {
            missing_symbols += 1;
            continue;
        };
        let key = node_key(&node).unwrap_or_else(|| test_id.to_string());
        let path = node_path(&node).unwrap_or_default();
        let mut covered_keys: Vec<String> = Vec::new();
        for id in covered {
            match resolve_symbol_key(embedded, &mut symbol_keys, *id)? {
                Some(covered_key) => covered_keys.push(covered_key),
                None => missing_symbols += 1,
            }
        }
        covered_keys.sort();
        covered_keys.dedup();
        entries.push((path, key, covered_keys));
    }
    if missing_symbols > 0 {
        reasons.push(format!(
            "{missing_symbols} symbol/test node(s) unavailable: the index is inconsistent"
        ));
    }
    entries.sort();
    if entries.len() > AFFECTED_MAX_TESTS {
        reasons.push(format!(
            "test list capped at {AFFECTED_MAX_TESTS} ({} affected)",
            entries.len()
        ));
        entries.truncate(AFFECTED_MAX_TESTS);
    }

    let complete = reasons.is_empty();
    Ok(json!({
        "namespace": namespace,
        "mode": "affected",
        "files": requested,
        "max_depth": max_depth,
        "tests": entries
            .into_iter()
            .map(|(path, key, covers)| json!({ "path": path, "key": key, "covers": covers }))
            .collect::<Vec<Value>>(),
        "complete": complete,
        "fallback_reason": if complete { Value::Null } else { json!(reasons.join("; ")) },
        // Fail-open: an incomplete selection recommends the full suite.
        "recommendation": if complete {
            Value::Null
        } else {
            json!("run the full suite: the index coverage is insufficient for a safe subset")
        },
    }))
}

/// Parse and normalize the `files` argument: repo-relative, `/`-separated
/// paths as `code_index` stores them, deduplicated, each bounded by the key
/// length limit. A malformed list is an invalid-params error.
fn requested_paths(files: &Value, config: &McpConfig) -> Result<Vec<String>, McpError> {
    let raw = files.as_array().ok_or_else(|| {
        McpError::invalid_params("'files' must be an array of repo-relative paths")
    })?;
    let mut requested: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for value in raw {
        let path = value
            .as_str()
            .ok_or_else(|| McpError::invalid_params("'files' entries must be strings"))?;
        let normalized = normalize_repo_path(path);
        if normalized.is_empty() {
            return Err(McpError::invalid_params(
                "'files' entries must not be empty",
            ));
        }
        if normalized.len() > config.max_key_length {
            return Err(McpError::invalid_params(format!(
                "'files' entry exceeds max_key_length ({}): {normalized}",
                config.max_key_length
            )));
        }
        // Dedupe via the set (O(log n)), keeping the caller's order for the echo.
        if seen.insert(normalized.clone()) {
            requested.push(normalized);
        }
    }
    if requested.is_empty() {
        return Err(McpError::invalid_params("'files' must not be empty"));
    }
    Ok(requested)
}

/// Normalize a caller path to the repo-relative, `/`-separated form the file
/// records store (`rel_path` in `vantadb-code`): backslashes become slashes,
/// `./` prefixes and leading slashes are dropped. Nothing else is guessed: a
/// path that still does not match is reported as not indexed.
fn normalize_repo_path(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let mut normalized = slashed.as_str();
    while let Some(rest) = normalized.strip_prefix("./") {
        normalized = rest;
    }
    normalized.trim_start_matches('/').to_string()
}

/// Reverse `imports` walk from `seeds`: every file that (transitively) imports
/// one of them, up to `max_depth` hops and [`AFFECTED_MAX_FILES`] files.
///
/// The `imports` edge points importer → imported, so the reverse half on the
/// imported file names its importer. Both caps are reported to the caller,
/// which must fail open when either cut the walk.
fn importer_closure(
    embedded: &Embedded,
    seeds: &[u128],
    max_depth: usize,
) -> Result<ImporterClosure, McpError> {
    let mut visited: BTreeSet<u128> = seeds.iter().copied().collect();
    let mut queue: VecDeque<(u128, usize)> = seeds.iter().map(|id| (*id, 0)).collect();
    let mut files: Vec<u128> = Vec::new();
    let mut symbols: BTreeMap<u128, Vec<u128>> = BTreeMap::new();
    let mut depth_capped = false;
    let mut files_capped = false;

    while let Some((id, depth)) = queue.pop_front() {
        let Some(node) = embedded.get_node(id).map_err(McpError::from)? else {
            continue;
        };
        files.push(id);
        symbols.insert(
            id,
            node.edges
                .iter()
                .filter(|edge| !edge.reverse && edge.label == EDGE_DEFINES)
                .map(|edge| edge.target)
                .collect(),
        );
        for edge in node
            .edges
            .iter()
            .filter(|edge| edge.reverse && edge.label == EDGE_IMPORTS)
        {
            if visited.contains(&edge.target) {
                continue;
            }
            if depth >= max_depth {
                depth_capped = true;
                continue;
            }
            if visited.len() >= AFFECTED_MAX_FILES {
                files_capped = true;
                continue;
            }
            visited.insert(edge.target);
            queue.push_back((edge.target, depth + 1));
        }
    }

    Ok(ImporterClosure {
        missing_nodes: visited.len() - files.len(),
        files,
        symbols,
        depth_capped,
        files_capped,
    })
}

/// Coverage of the code index against the tree on disk, as fail-open reasons.
///
/// The stat check is the same layer-1 freshness `code_status` reports: a tree
/// that changed since the index (or an unreadable/unknown root, or a truncated
/// walk) means the `imports` graph may not match the diff, so the selection
/// cannot claim completeness.
fn disk_coverage_reasons(embedded: &Embedded, namespace: &str) -> Vec<String> {
    match vantadb_code::check_disk_freshness(embedded, namespace) {
        Ok(vantadb_code::DiskCheck::Checked(report)) => {
            let mut reasons = Vec::new();
            if report.truncated {
                reasons.push("disk walk truncated: freshness is a lower bound".to_string());
            }
            if !report.changed.is_empty() {
                reasons.push(format!(
                    "{} indexed file(s) changed on disk since the index (run code_watch sync)",
                    report.changed.len()
                ));
            }
            if !report.missing.is_empty() {
                reasons.push(format!(
                    "{} indexed file(s) missing on disk (run code_watch sync)",
                    report.missing.len()
                ));
            }
            reasons
        }
        // No recorded root: nothing indexed, or a truncated pass.
        Ok(vantadb_code::DiskCheck::Unknown) => {
            vec!["no recorded index root: the index may be empty or truncated".to_string()]
        }
        Ok(vantadb_code::DiskCheck::Unreachable { root, .. }) => {
            vec![format!("indexed root unreachable: {root}")]
        }
        Err(e) => vec![format!("disk freshness check failed: {e}")],
    }
}

/// Key of a symbol node, cached: a test's covers may point outside the
/// affected closure and not have been read yet.
fn resolve_symbol_key(
    embedded: &Embedded,
    cache: &mut BTreeMap<u128, String>,
    id: u128,
) -> Result<Option<String>, McpError> {
    if let Some(key) = cache.get(&id) {
        return Ok(Some(key.clone()));
    }
    let Some(node) = embedded.get_node(id).map_err(McpError::from)? else {
        return Ok(None);
    };
    let key = node_key(&node);
    if let Some(key) = &key {
        cache.insert(id, key.clone());
    }
    Ok(key)
}

/// Memory key stored in a graph node's relational fields.
fn node_key(node: &NodeRecord) -> Option<String> {
    match node.fields.get("__vanta_key") {
        Some(SdkValue::String(key)) => Some(key.clone()),
        _ => None,
    }
}

/// Repo path of a `code_index` record: its stored `path` metadata, else the
/// path embedded in the memory key (`file:{path}` / `sym:{path}#…`).
fn node_path(node: &NodeRecord) -> Option<String> {
    match node.fields.get("path") {
        Some(SdkValue::String(path)) => Some(path.clone()),
        _ => node_key(node).map(|key| key_path(&key)),
    }
}

/// Repo path embedded in a `code_index` memory key.
fn key_path(key: &str) -> String {
    let rest = key
        .strip_prefix("sym:")
        .or_else(|| key.strip_prefix("file:"))
        .unwrap_or(key);
    rest.split('#').next().unwrap_or(rest).to_string()
}

/// Repo path of a file record: its stored `path` metadata, else the key.
fn file_path(record: &vantadb::sdk::MemoryRecord) -> Option<String> {
    match record.metadata.get("path") {
        Some(SdkValue::String(path)) => Some(path.clone()),
        _ => record.key.strip_prefix("file:").map(str::to_string),
    }
}

/// Symbol keys a file record declares in its manifest (count), falling back to
/// the declared `symbol_count` of records written before the manifest list.
fn manifest_symbols(record: &vantadb::sdk::MemoryRecord) -> usize {
    match record.metadata.get("symbols") {
        Some(SdkValue::ListString(symbols)) => symbols.len(),
        _ => match record.metadata.get("symbol_count") {
            Some(SdkValue::Int(count)) => (*count).max(0) as usize,
            _ => 0,
        },
    }
}

/// Project a `code_index` file record onto the `code_files` entry shape.
///
/// `kind=file` is the authoritative marker written by `code_index`; the
/// `file:` key prefix is the second guard, so a foreign record that happens to
/// declare the same metadata is never reported as an indexed source file.
/// Missing metadata degrades to the key-derived path, `"unknown"` language and
/// a zero symbol count instead of dropping the file from the listing.
fn file_entry(record: &vantadb::sdk::MemoryRecord) -> Option<Value> {
    if !record.key.starts_with("file:") {
        return None;
    }
    let path = file_path(record).unwrap_or_else(|| record.key.clone());
    let language = match record.metadata.get("language") {
        Some(SdkValue::String(language)) => language.clone(),
        _ => "unknown".to_string(),
    };
    let symbol_count = match record.metadata.get("symbol_count") {
        Some(SdkValue::Int(count)) => *count,
        _ => 0,
    };
    // PageRank over the `imports` graph (0.0 when the file is unranked: no
    // imports in the namespace yet, or an index built before ranking).
    let rank = match record.metadata.get("rank") {
        Some(SdkValue::Float(rank)) => *rank,
        Some(SdkValue::Int(rank)) => *rank as f64,
        _ => 0.0,
    };
    Some(json!({
        "path": path,
        "rank": rank,
        "language": language,
        "symbol_count": symbol_count,
    }))
}

/// Declared freshness of the code index in `namespace` (FIND-1031b / R13).
///
/// Walks every `kind=file` record `code_index` writes and compares its
/// declared `chunker_version` metadata against this build's
/// [`vantadb_code::CHUNKER_VERSION`]:
///
/// - `current` — every file record carries the running version;
/// - `stale` — at least one does not (`stale_files` counts them);
/// - `unknown` — the namespace holds no file records.
///
/// `chunker_version` is the agreed version as a string when all records
/// match, or the sorted list of variants otherwise (`null` in the list = a
/// record with no declared version). `last_indexed_at_ms` is the newest
/// `updated_at_ms` among the file records, `null` when there are none.
///
/// `disk` is the layer-1 freshness (`size+mtime` stat against the stamps of
/// the file records, `vantadb_code::check_disk_freshness`): `null` without a
/// recorded root, otherwise either `{root, unchanged, changed, missing,
/// truncated, stale, hint}` where `stale` = changed + missing and `hint` is
/// the actionable message (null when clean), or `{root, stale: null, hint:
/// null, error}` when the recorded root cannot be read. Advisory only: it
/// never writes.
fn code_freshness(
    embedded: &Embedded,
    namespace: &str,
    max_page: usize,
) -> Result<Value, McpError> {
    let mut versions: Vec<Option<String>> = Vec::new();
    let mut last_indexed_at_ms: Option<u64> = None;
    let mut cursor: Option<usize> = None;
    loop {
        let page = embedded.list(
            namespace,
            MemoryListOptions {
                // Same `kind=file` marker `code_files` uses: the namespace
                // also holds one record per symbol.
                filter_ops: Some(vec![MemoryFilterItem {
                    field: "kind".into(),
                    op: FilterOp::Eq,
                    value: SdkValue::String("file".into()),
                }]),
                limit: max_page.max(1),
                cursor,
                ..MemoryListOptions::default()
            },
        )?;
        for record in &page.records {
            versions.push(match record.metadata.get("chunker_version") {
                Some(SdkValue::String(version)) => Some(version.clone()),
                _ => None,
            });
            last_indexed_at_ms = Some(
                last_indexed_at_ms.map_or(record.updated_at_ms, |t| t.max(record.updated_at_ms)),
            );
        }
        match page.next_cursor {
            Some(next) if !page.records.is_empty() => cursor = Some(next),
            _ => break,
        }
    }

    let stale_files = versions
        .iter()
        .filter(|version| version.as_deref() != Some(vantadb_code::CHUNKER_VERSION))
        .count();
    let verdict = if versions.is_empty() {
        "unknown"
    } else if stale_files == 0 {
        "current"
    } else {
        "stale"
    };

    // BTreeSet: deterministic variant order in the response.
    let mut distinct: BTreeSet<&str> = versions.iter().flatten().map(String::as_str).collect();
    let has_missing = versions.iter().any(Option::is_none);
    let chunker_version = if versions.is_empty() {
        Value::Null
    } else if distinct.len() == 1 && !has_missing {
        Value::String(distinct.pop_first().unwrap_or_default().to_string())
    } else {
        let mut variants: Vec<Value> = distinct
            .into_iter()
            .map(|version| Value::String(version.to_string()))
            .collect();
        if has_missing {
            variants.push(Value::Null);
        }
        Value::Array(variants)
    };

    // Layer 1: size+mtime stat of the recorded root against the file records.
    // Read-only, and advisory: the hash-based `code_watch sync` is the truth.
    let disk = match vantadb_code::check_disk_freshness(embedded, namespace)
        .map_err(|e| McpError::internal_error(e.to_string()))?
    {
        vantadb_code::DiskCheck::Checked(report) => {
            let stale = report.stale_count();
            let hint = if stale > 0 {
                json!(format!("stale: {stale} files changed, run code_watch sync"))
            } else if report.truncated {
                // A truncated walk proves nothing about the unvisited files.
                json!("truncated walk: freshness is a lower bound, run code_watch sync")
            } else {
                Value::Null
            };
            json!({
                "root": report.root,
                "unchanged": report.unchanged,
                "changed": report.changed,
                "missing": report.missing,
                "truncated": report.truncated,
                "stale": stale,
                "hint": hint,
            })
        }
        // A recorded root that cannot be read: report it, never fail the whole
        // status (the metrics and the chunker verdict are still valid).
        vantadb_code::DiskCheck::Unreachable { root, error } => json!({
            "root": root,
            "stale": Value::Null,
            "hint": Value::Null,
            "error": error,
        }),
        // No recorded root (nothing indexed, or a truncated pass): no claim.
        vantadb_code::DiskCheck::Unknown => Value::Null,
    };

    Ok(json!({
        "namespace": namespace,
        "verdict": verdict,
        "indexed_files": versions.len(),
        "stale_files": stale_files,
        "last_indexed_at_ms": last_indexed_at_ms,
        "chunker_version": chunker_version,
        "disk": disk,
    }))
}

/// Extract a required string argument.
fn required_str<'a>(args: &'a Value, field: &str) -> Result<&'a str, Value> {
    args[field]
        .as_str()
        .ok_or_else(|| McpError::invalid_params(format!("Missing or invalid '{field}'")).to_json())
}

/// Parse a required decimal-string node id.
fn required_node(args: &Value) -> Result<u128, Value> {
    crate::validation::parse_node_id(&args["node_id"])
        .ok_or_else(|| McpError::invalid_params("Invalid or missing 'node_id'").to_json())
}

/// Fetch a node record. Engine failures are protocol errors; a missing node
/// yields `Ok(None)` so callers can respond with the domain-error
/// `error_content` shape (self-correctable), matching `memory_get`.
fn fetch_record(
    embedded: &Embedded,
    node_id: u128,
) -> Result<Option<vantadb::sdk::NodeRecord>, Value> {
    embedded
        .get_node(node_id)
        .map_err(|e| McpError::from(e).to_json())
}

/// Depth-1 BFS in `direction`, excluding the root itself, each neighbor
/// serialized as a full node record.
fn neighbors(
    embedded: &Embedded,
    roots: &[u128],
    max_depth: usize,
    direction: TraversalDirection,
) -> Vec<Value> {
    let Ok(ids) = embedded.graph_bfs(roots, max_depth, direction) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for id in ids {
        if roots.contains(&id) {
            continue;
        }
        if let Ok(Some(record)) = embedded.get_node(id) {
            if let Ok(value) = serde_json::to_value(&record) {
                out.push(value);
            }
        }
    }
    out
}

// ── `code_implementations`: inheritance relations of one type (FIND-1098) ──

/// Inheritance relations of `node_id` from its own edge list: forward
/// `implements`/`extends` (what the type declares) and reverse halves (what
/// declares this type). Each category carries the full neighbor records,
/// sorted by node id for a deterministic answer.
fn implementations_payload(
    embedded: &Embedded,
    node_id: u128,
    record: &vantadb::sdk::NodeRecord,
) -> Value {
    let mut implements: Vec<u128> = Vec::new();
    let mut extends: Vec<u128> = Vec::new();
    let mut implementers: Vec<u128> = Vec::new();
    let mut subclasses: Vec<u128> = Vec::new();
    for edge in &record.edges {
        match (edge.label.as_str(), edge.reverse) {
            ("implements", false) => implements.push(edge.target),
            ("extends", false) => extends.push(edge.target),
            ("implements", true) => implementers.push(edge.target),
            ("extends", true) => subclasses.push(edge.target),
            _ => {}
        }
    }
    let fetch = |ids: &mut Vec<u128>| -> Vec<Value> {
        ids.sort_unstable();
        ids.dedup();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids.iter() {
            if let Ok(Some(neighbor)) = embedded.get_node(*id) {
                if let Ok(value) = serde_json::to_value(&neighbor) {
                    out.push(value);
                }
            }
        }
        out
    };
    json!({
        "node_id": node_id.to_string(),
        "implements": fetch(&mut implements),
        "extends": fetch(&mut extends),
        "implementers": fetch(&mut implementers),
        "subclasses": fetch(&mut subclasses),
    })
}

// ── `code_cycles`: SCCs over the `imports` graph (FIND-1071) ────────────────

/// Circular imports among the files indexed in `namespace` (FIND-1071).
///
/// Reads the `kind=file` records `code_index` wrote, rebuilds the file-to-file
/// `imports` graph from their forward edges (importer → imported) and reports
/// every strongly connected component with 2+ files: each member reaches every
/// other, i.e. they import each other directly or transitively. Targets outside
/// the indexed file set are ignored (a cycle needs both ends in the namespace).
///
/// Deterministic by construction (`BTreeMap`/`BTreeSet`, members and cycles
/// sorted) and read-only: it never writes records or edges.
fn cycles_payload(embedded: &Embedded, namespace: &str) -> Result<Value, vantadb::Error> {
    let records = load_indexed_files(embedded, namespace)?;
    let paths: BTreeMap<u128, String> = records
        .iter()
        .filter_map(|record| file_path(record).map(|path| (record.node_id, path)))
        .collect();

    let mut adjacency: BTreeMap<u128, Vec<u128>> = BTreeMap::new();
    let mut import_edges = 0usize;
    for record in &records {
        let Some(node) = embedded.get_node(record.node_id)? else {
            continue;
        };
        // Forward half only (the imported file stores the reverse half), and
        // only edges whose target is an indexed file of this namespace.
        let mut targets: Vec<u128> = node
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == EDGE_IMPORTS)
            .map(|edge| edge.target)
            .filter(|target| paths.contains_key(target))
            .collect();
        targets.sort_unstable();
        targets.dedup();
        import_edges += targets.len();
        adjacency.insert(record.node_id, targets);
    }

    let mut cycles: Vec<Vec<String>> = strongly_connected_components(&adjacency)
        .into_iter()
        .filter(|component| component.len() > 1)
        .map(|component| {
            let mut files: Vec<String> = component
                .iter()
                .filter_map(|id| paths.get(id).cloned())
                .collect();
            files.sort();
            files
        })
        .collect();
    cycles.sort();
    let count = cycles.len();

    Ok(json!({
        "namespace": namespace,
        "files_scanned": paths.len(),
        "import_edges": import_edges,
        "cycles": cycles,
        "count": count,
    }))
}

/// Strongly connected components of a directed graph (iterative Tarjan).
///
/// One pass, O(V + E): every component is a maximal set of nodes that reach
/// each other. Iterative on purpose — the frame stack is heap-allocated, so an
/// import chain as deep as the indexing caps allow can never overflow the
/// thread stack. Nodes that only appear as successors get their own component.
fn strongly_connected_components(adjacency: &BTreeMap<u128, Vec<u128>>) -> Vec<Vec<u128>> {
    struct Frame {
        node: u128,
        successors: Vec<u128>,
        next: usize,
    }

    let mut discovery: BTreeMap<u128, usize> = BTreeMap::new();
    let mut low: BTreeMap<u128, usize> = BTreeMap::new();
    let mut pending: Vec<u128> = Vec::new();
    let mut on_pending: BTreeSet<u128> = BTreeSet::new();
    let mut next_index = 0usize;
    let mut components: Vec<Vec<u128>> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();

    let mut roots: BTreeSet<u128> = adjacency.keys().copied().collect();
    for successors in adjacency.values() {
        roots.extend(successors.iter().copied());
    }

    for root in roots {
        if discovery.contains_key(&root) {
            continue;
        }
        discovery.insert(root, next_index);
        low.insert(root, next_index);
        next_index += 1;
        pending.push(root);
        on_pending.insert(root);
        frames.push(Frame {
            node: root,
            successors: adjacency.get(&root).cloned().unwrap_or_default(),
            next: 0,
        });

        while !frames.is_empty() {
            let top = frames.len() - 1;
            let node = frames[top].node;
            if let Some(&successor) = frames[top].successors.get(frames[top].next) {
                frames[top].next += 1;
                match discovery.entry(successor) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(next_index);
                        low.insert(successor, next_index);
                        next_index += 1;
                        pending.push(successor);
                        on_pending.insert(successor);
                        frames.push(Frame {
                            node: successor,
                            successors: adjacency.get(&successor).cloned().unwrap_or_default(),
                            next: 0,
                        });
                    }
                    std::collections::btree_map::Entry::Occupied(entry) => {
                        if on_pending.contains(&successor) {
                            // Back edge into the open component: the lowlink is
                            // the successor's discovery index, not its lowlink.
                            let discovered = *entry.get();
                            if let Some(node_low) = low.get_mut(&node) {
                                *node_low = (*node_low).min(discovered);
                            }
                        }
                    }
                }
            } else {
                frames.pop();
                // The parent's lowlink accounts for this finished subtree.
                if let Some(parent) = frames.last() {
                    let node_low = low.get(&node).copied().unwrap_or(usize::MAX);
                    if let Some(parent_low) = low.get_mut(&parent.node) {
                        *parent_low = (*parent_low).min(node_low);
                    }
                }
                // Root of an SCC: drain it off the pending stack.
                if low.get(&node) == discovery.get(&node) {
                    let mut component = Vec::new();
                    while let Some(member) = pending.pop() {
                        on_pending.remove(&member);
                        component.push(member);
                        if member == node {
                            break;
                        }
                    }
                    components.push(component);
                }
            }
        }
    }

    components
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Adjacency map from an edge list; both ends become nodes.
    fn graph(edges: &[(u128, u128)]) -> BTreeMap<u128, Vec<u128>> {
        let mut adjacency: BTreeMap<u128, Vec<u128>> = BTreeMap::new();
        for &(from, to) in edges {
            adjacency.entry(from).or_default().push(to);
            adjacency.entry(to).or_default();
        }
        for successors in adjacency.values_mut() {
            successors.sort_unstable();
            successors.dedup();
        }
        adjacency
    }

    /// Components with sorted members and sorted order: the assertion must not
    /// depend on Tarjan's discovery order.
    fn sorted_components(adjacency: &BTreeMap<u128, Vec<u128>>) -> Vec<Vec<u128>> {
        let mut components = strongly_connected_components(adjacency);
        for component in &mut components {
            component.sort_unstable();
        }
        components.sort();
        components
    }

    #[test]
    fn scc_groups_nodes_that_reach_each_other() {
        // 1↔2↔3→1 is one cycle; 4 imports into it but nothing imports 4.
        let adjacency = graph(&[(1, 2), (2, 1), (2, 3), (3, 1), (4, 1)]);
        assert_eq!(sorted_components(&adjacency), vec![vec![1, 2, 3], vec![4]]);
    }

    #[test]
    fn scc_of_an_acyclic_graph_is_singletons() {
        let adjacency = graph(&[(1, 2), (2, 3), (3, 4)]);
        assert_eq!(
            sorted_components(&adjacency),
            vec![vec![1], vec![2], vec![3], vec![4]]
        );
    }

    #[test]
    fn scc_reports_disjoint_cycles_separately() {
        let adjacency = graph(&[(1, 2), (2, 1), (3, 4), (4, 3)]);
        assert_eq!(sorted_components(&adjacency), vec![vec![1, 2], vec![3, 4]]);
    }

    #[test]
    fn scc_ignores_successors_without_out_edges() {
        // A single directed edge is not a cycle, and 9 has no entry of its own.
        let adjacency = graph(&[(7, 9)]);
        assert_eq!(sorted_components(&adjacency), vec![vec![7], vec![9]]);
    }

    #[test]
    fn cycles_payload_reads_imports_edges_and_reports_sccs() {
        use vantadb::sdk::MemoryInput;

        let dir = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let embedded = Embedded::from_engine(storage);
        embedded.ensure_indexes_current().unwrap();

        let mut nodes: BTreeMap<&str, u128> = BTreeMap::new();
        for key in ["file:a.py", "file:b.py", "file:c.py"] {
            let mut input = MemoryInput::new("codeidx", key, key);
            input
                .metadata
                .insert("kind".into(), SdkValue::String("file".into()));
            let record = embedded.put(input).unwrap();
            nodes.insert(key, record.node_id);
        }
        // a ↔ b is a cycle; c → a only imports into it.
        for (from, to) in [
            ("file:a.py", "file:b.py"),
            ("file:b.py", "file:a.py"),
            ("file:c.py", "file:a.py"),
        ] {
            embedded
                .add_edge(nodes[from], nodes[to], EDGE_IMPORTS, Some(1.0), None)
                .unwrap();
        }

        let payload = cycles_payload(&embedded, "codeidx").unwrap();
        assert_eq!(payload["files_scanned"], 3, "{payload}");
        assert_eq!(payload["import_edges"], 3, "{payload}");
        assert_eq!(payload["cycles"], json!([["a.py", "b.py"]]), "{payload}");
        assert_eq!(payload["count"], 1, "{payload}");
    }

    #[test]
    fn cycles_ignores_a_self_loop() {
        // The indexer never writes self edges (`targets.remove(src_id)`), but
        // `cycles_payload` is a public surface over any graph: a self import is
        // an SCC of size 1 and must not be reported (filter `len() > 1`).
        use vantadb::sdk::MemoryInput;

        let dir = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let embedded = Embedded::from_engine(storage);
        embedded.ensure_indexes_current().unwrap();

        let mut input = MemoryInput::new("selfloop", "file:solo.py", "file:solo.py");
        input
            .metadata
            .insert("kind".into(), SdkValue::String("file".into()));
        let record = embedded.put(input).unwrap();
        embedded
            .add_edge(
                record.node_id,
                record.node_id,
                EDGE_IMPORTS,
                Some(1.0),
                None,
            )
            .unwrap();

        let payload = cycles_payload(&embedded, "selfloop").unwrap();
        assert_eq!(payload["files_scanned"], 1, "{payload}");
        assert_eq!(payload["import_edges"], 1, "{payload}");
        assert_eq!(
            payload["cycles"],
            json!([]),
            "a self loop is not a 2+ file cycle: {payload}"
        );
        assert_eq!(payload["count"], 0, "{payload}");
    }
}
