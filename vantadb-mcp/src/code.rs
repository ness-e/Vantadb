//! MCP tool handlers for the `code_*` tools (MEM-32).
//!
//! Eight query-only tools over the built-in graphrag (`src/graphrag/` +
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
//! | `code_files` | `Embedded::list` filtered to `kind=file` records written by `code_index` | n/a |

use crate::config::McpConfig;
use crate::error::McpError;
use crate::validation::{
    error_content, error_content_vanta, serialize_content, text_content, validate_identifier,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;
use vantadb::graph::TraversalDirection;
use vantadb::sdk::{Embedded, FilterOp, MemoryFilterItem, MemoryListOptions, Value as SdkValue};
use vantadb::storage::StorageEngine;

/// Default traversal depth for `code_impact`.
const IMPACT_DEFAULT_DEPTH: usize = 3;
/// Hard cap for `code_impact` depth — keeps a runaway traversal bounded.
const IMPACT_MAX_DEPTH: usize = 10;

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
            "description": "Lists the source files indexed in a namespace by code_index: one entry per file record with path, rank (PageRank over the file-to-file `imports` graph; 0 when unranked), language and symbol_count, ordered by rank descending (ties by path). Paginated with a numeric offset cursor. Read-only.",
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
                    "cursor": { "type": "number", "description": "Numeric offset cursor from a previous page's next_cursor" }
                },
                "required": ["namespace"]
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
            let raw_limit = args["limit"]
                .as_u64()
                .unwrap_or(config.default_list_limit as u64);
            let limit = (raw_limit as usize).clamp(1, config.max_list_limit);
            let offset = args["cursor"].as_u64().unwrap_or(0) as usize;

            // Load every file record: the ranking order is global (rank
            // descending), and the engine cursor cannot order by a metadata
            // field. File records are bounded by the indexing caps, so the
            // full load is bounded too.
            let mut files: Vec<Value> = Vec::new();
            let mut cursor: Option<usize> = None;
            loop {
                let page = embedded.list(
                    namespace,
                    MemoryListOptions {
                        // `code_index` writes one record per file with
                        // `kind=file`; the filter keeps the scan off the
                        // per-symbol records.
                        filter_ops: Some(vec![MemoryFilterItem {
                            field: "kind".into(),
                            op: FilterOp::Eq,
                            value: SdkValue::String("file".into()),
                        }]),
                        limit: 500,
                        cursor,
                        ..MemoryListOptions::default()
                    },
                );
                match page {
                    Ok(page) => {
                        files.extend(page.records.iter().filter_map(file_entry));
                        cursor = page.next_cursor;
                        if cursor.is_none() {
                            break;
                        }
                    }
                    Err(e) => return Ok(error_content_vanta(e)),
                }
            }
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

        _ => McpError::method_not_found(format!("Tool not found: {}", name)).into_err(),
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────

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
    let path = match record.metadata.get("path") {
        Some(SdkValue::String(path)) => path.clone(),
        _ => record
            .key
            .strip_prefix("file:")
            .unwrap_or(&record.key)
            .to_string(),
    };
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
