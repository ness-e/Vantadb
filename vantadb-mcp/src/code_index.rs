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
use std::path::Path;
use std::sync::Arc;
use vantadb::sdk::Embedded;
use vantadb::storage::StorageEngine;
use vantadb_code::{IndexError, DEFAULT_MAX_FILES, MAX_MAX_FILES};

/// Tool definition for `tools/list` (full profile only).
pub(crate) fn code_index_tool_definitions() -> Vec<Value> {
    vec![json!({
        "name": "code_index",
        "description": "Indexes a source tree into a namespace: chunks by symbol and writes file-per-node memory records plus `defines` edges so code_search/code_explore/code_callers/code_callees/code_impact work over the result. Supported extensions: .rs, .py, .ts, .tsx, .js, .jsx. Idempotent by content hash; changed files reconcile stale symbols. Writes only its own `file:`/`sym:` keys in the target namespace.",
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
    let raw_path = required_str(args, "path")?;
    if raw_path.is_empty()
        || raw_path.contains('\0')
        || Path::new(raw_path)
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(McpError::invalid_params(
            "'path' must be a safe filesystem path without parent directory traversal ('..')",
        )
        .to_json());
    }
    let max_files = args["max_files"]
        .as_u64()
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_MAX_FILES)
        .clamp(1, MAX_MAX_FILES);

    let root = Path::new(raw_path);
    if !root.exists() {
        return Ok(error_content(format!(
            "code_index: path does not exist: {raw_path}"
        )));
    }
    if !root.is_dir() {
        return Ok(error_content(format!(
            "code_index: path is not a directory: {raw_path}"
        )));
    }

    let embedded = Embedded::from_engine(storage.clone());
    match vantadb_code::index_repo(&embedded, namespace, root, max_files) {
        Ok(report) => {
            let value = serde_json::to_value(report)
                .map_err(|e| McpError::internal_error(e.to_string()).to_json())?;
            Ok(text_content(serialize_content(&value)))
        }
        Err(IndexError::Path(msg)) => Ok(error_content(format!("code_index: {msg}"))),
        Err(IndexError::Engine(e)) => Ok(error_content_vanta(e)),
    }
}

/// Extract a required string argument.
fn required_str<'a>(args: &'a Value, field: &str) -> Result<&'a str, Value> {
    args[field]
        .as_str()
        .ok_or_else(|| McpError::invalid_params(format!("Missing or invalid '{field}'")).to_json())
}
