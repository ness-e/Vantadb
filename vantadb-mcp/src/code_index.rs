//! MCP wrapper for the `code_index` tool (MGR-22).
//!
//! The indexing pipeline itself lives in the `vantadb-code` crate
//! (`vantadb_code::index_repo`); this module owns only the MCP surface:
//! argument validation, the tool definition, and the JSON-RPC/domain-error
//! mapping. Keeping the handler thin is what lets the pipeline be reused by
//! other consumers without pulling in the MCP server.

use crate::config::McpConfig;
use crate::error::McpError;
use crate::validation::{
    error_content, error_content_vanta, serialize_content, text_content, validate_identifier,
};
use serde_json::{json, Value};
use std::sync::Arc;
use vantadb::sdk::Embedded;
use vantadb::storage::{validate_index_root, StorageEngine};
use vantadb_code::{IndexError, DEFAULT_MAX_FILES, MAX_MAX_FILES};

/// Tool definition for `tools/list` (full profile only).
pub(crate) fn code_index_tool_definitions() -> Vec<Value> {
    vec![json!({
        "name": "code_index",
        "description": "Indexes a source tree into a namespace: chunks by symbol and writes file-per-node memory records plus `defines` (file→symbol) and `imports` (file→file, resolved imports only) edges so code_search/code_explore/code_callers/code_callees/code_impact work over the result. A complete pass also ranks files with PageRank over the imports graph (`rank` metadata, exposed by code_files) and writes a budgeted repo-map document (`repo-map:summary` in the dedicated `{namespace}/repo-map` namespace). Supported extensions: .rs, .py, .ts, .tsx, .js, .jsx. Idempotent by content hash; changed files reconcile stale symbols. Writes only its own keys in the target namespaces.",
        "annotations": {
            "title": "Code Index",
            "readOnlyHint": false,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": true
        },
        "inputSchema": {
            "type": "object",
            "properties": {
                "namespace": { "type": "string", "description": "Target memory namespace (dedicated, e.g. \"code\")" },
                "path": { "type": "string", "description": "Root directory to scan (.rs/.py/.ts/.tsx/.js/.jsx; denylist dirs skipped)" },
                "max_files": { "type": "number", "description": "Max files to index this run (default 200, capped at 2000)" }
            },
            "required": ["namespace", "path"],
            "additionalProperties": false
        }
    })]
}

/// Tool definition for `code_watch` (full profile only).
///
/// `readOnlyHint` stays `false`: without `sync` it only reports, but with
/// `sync: true` it runs the same writing pass as `code_index`.
pub(crate) fn code_watch_tool_definitions() -> Vec<Value> {
    vec![json!({
        "name": "code_watch",
        "description": "Reports code-index freshness of a source tree WITHOUT writing: walks `path` with the same filters, denylist and caps as code_index, hashes each file with the same chunker-version-bound content hash and compares it against the namespace's `file:` records. Returns {namespace, root, changed, unchanged, missing, last_indexed, truncated}: changed = files whose hash differs or that are not indexed yet, missing = file records whose path left the tree, last_indexed = newest file-record write stamp (ms) or null. With sync=true it also runs the incremental indexing pass (idempotent: skips unchanged files by hash, reconciles stale symbols) and returns the index report plus changed_before. No watcher daemon runs inside the server: host hooks (git post-commit/post-merge/post-checkout) call this tool.",
        "annotations": {
            "title": "Code Watch",
            "readOnlyHint": false,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": true
        },
        "inputSchema": {
            "type": "object",
            "properties": {
                "namespace": { "type": "string", "description": "Target memory namespace (dedicated, e.g. \"code\")" },
                "path": { "type": "string", "description": "Root directory to check (.rs/.py/.ts/.tsx/.js/.jsx; denylist dirs skipped)" },
                "sync": { "type": "boolean", "description": "Run the incremental indexing pass after reporting (default false: report only, nothing is written)" }
            },
            "required": ["namespace", "path"],
            "additionalProperties": false
        }
    })]
}

/// Dispatch a `tools/call` for `code_index`.
///
/// Annotations rationale (MCP-38): `destructiveHint` stays `false` even though
/// the reconcile deletes stale symbol records: the tool only overwrites and
/// deletes records it owns (`file:`/`sym:` keys in the target namespace) as
/// part of a rebuild, matching the `rebuild_index`/`memory_put` precedent
/// (user-authored data is never destroyed).
pub(crate) fn handle_code_index(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let namespace = required_str(args, "namespace")?;
    validate_identifier(namespace, "namespace", config.max_namespace_length)
        .map_err(|e| e.to_json())?;
    let root = validated_path_arg(args)?;
    let max_files = args["max_files"]
        .as_u64()
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_MAX_FILES)
        .clamp(1, MAX_MAX_FILES);

    let embedded = Embedded::from_engine(storage.clone());
    report_content(
        vantadb_code::index_repo(&embedded, namespace, &root, max_files),
        "code_index",
    )
}

/// Dispatch a `tools/call` for `code_watch`.
///
/// Freshness only (`sync` absent/false) writes nothing; `sync: true` runs the
/// incremental indexing pass and returns its report with `changed_before`.
/// The run is the same idempotent pass as `code_index` (hash skip + reconcile),
/// so a host hook can call it on every commit without doing work twice.
pub(crate) fn handle_code_watch(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let namespace = required_str(args, "namespace")?;
    validate_identifier(namespace, "namespace", config.max_namespace_length)
        .map_err(|e| e.to_json())?;
    let root = validated_path_arg(args)?;
    let sync = match args.get("sync") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(sync)) => *sync,
        // A string "true" silently meaning "no write" would be a lie.
        Some(_) => return Err(McpError::invalid_params("'sync' must be a boolean").to_json()),
    };

    let embedded = Embedded::from_engine(storage.clone());
    if sync {
        report_content(
            vantadb_code::watch_repo_sync(&embedded, namespace, &root),
            "code_watch",
        )
    } else {
        report_content(
            vantadb_code::watch_repo(&embedded, namespace, &root),
            "code_watch",
        )
    }
}

/// Validate the client-provided `path` through the shared core guard
/// ([`validate_index_root`]): one truth for the trust boundary across MCP and
/// HTTP. The domain error is rendered verbatim so both surfaces report the
/// same message for the same input.
fn validated_path_arg(args: &Value) -> Result<std::path::PathBuf, Value> {
    let raw_path = required_str(args, "path")?;
    validate_index_root(raw_path).map_err(|e| McpError::validation(e.to_string()).to_json())
}

/// Map an index/watch report to MCP content: a serialized success report, or
/// the domain-error shapes (path errors are actionable content, engine errors
/// carry the VantaDB error).
fn report_content<T: serde::Serialize>(
    report: Result<T, IndexError>,
    tool: &str,
) -> Result<Value, Value> {
    match report {
        Ok(report) => {
            let value = serde_json::to_value(report)
                .map_err(|e| McpError::internal_error(e.to_string()).to_json())?;
            Ok(text_content(serialize_content(&value)))
        }
        Err(IndexError::Path(msg)) => Ok(error_content(format!("{tool}: {msg}"))),
        Err(IndexError::Engine(e)) => Ok(error_content_vanta(e)),
    }
}

/// Extract a required string argument.
fn required_str<'a>(args: &'a Value, field: &str) -> Result<&'a str, Value> {
    args[field]
        .as_str()
        .ok_or_else(|| McpError::invalid_params(format!("Missing or invalid '{field}'")).to_json())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIND-1082: the MCP surface renders the shared core validator verbatim,
    /// so MCP and HTTP cannot drift apart for the same invalid input.
    #[test]
    fn path_arg_error_is_the_shared_validator_message() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("plain.txt");
        std::fs::write(&file, "not a dir").unwrap();
        let missing = dir.path().join("definitely-not-there");
        for bad in [
            "../escape".to_string(),
            String::new(),
            "a\0b".to_string(),
            file.to_string_lossy().into_owned(),
            missing.to_string_lossy().into_owned(),
        ] {
            let args = json!({ "path": bad.clone() });
            let err = validated_path_arg(&args).unwrap_err();
            let expected = vantadb::storage::validate_index_root(&bad).unwrap_err();
            assert_eq!(err["message"], expected.to_string(), "input {bad:?}");
            assert_eq!(err["code"], -32602, "input {bad:?}");
            assert_eq!(
                err["data"]["code"], "VANTADB_VALIDATION_ERROR",
                "input {bad:?}"
            );
        }
    }

    /// FIND-1082: a directory that exists passes through as the validated root.
    #[test]
    fn path_arg_accepts_an_existing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let raw = dir.path().to_str().unwrap();
        let args = json!({ "path": raw });
        assert_eq!(validated_path_arg(&args).unwrap(), dir.path());
    }
}
