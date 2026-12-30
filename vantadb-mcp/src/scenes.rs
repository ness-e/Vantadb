//! MCP-30: MCP exposure of the vanta-memory gateway scene handlers.
//!
//! Read tools (`scene_read`/`scene_list`/`scene_query`) wrap
//! [`vanta_memory::gateway`]'s pure functions over `&Embedded`: structured
//! scene navigation for external agents.
//! Write tools (`scene_write`/`scene_edit`, FIND-107 S1) wrap
//! `vanta_memory::core::scene::scene_tools`' sandboxed write path
//! (`write_scene_tool`/`edit_scene_tool`): session-confined upserts with the
//! same boundary validation the L2 strategy uses. The gateway
//! request/response serde types ARE the wire shape (zero new
//! wire types); domain errors surface as `error_content` results the LLM can
//! self-correct (MEM-32) while param errors are JSON-RPC invalid-params.
//!
//! `scene_query` runs keyword-only ranking (`embed = None`) — the same
//! degraded mode the crate documents for hook-less callers (MEM-47/D38).

use crate::config::McpConfig;
use crate::error::McpError;
use crate::validation::{
    error_content, serialize_content, text_content, validate_identifier, validate_payload,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;
use vanta_memory::core::scene::scene_tools::{edit_scene_tool, write_scene_tool};
use vanta_memory::core::scene::{get_scene, upsert_scene};
use vanta_memory::gateway::{
    scene_list, scene_query, scene_read, SceneListRequest, SceneQueryRequest, SceneReadRequest,
};
use vantadb::sdk::{FilterOp, MemoryFilterItem, MemoryListOptions, Value as SdkValue};
use vantadb::storage::StorageEngine;

/// Tool definitions for `tools/list` (MEM-33 pattern).
pub(crate) fn scene_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "scene_read",
            "description": "Reads one live memory scene block by name from a session's structured scene store. Returns {scene:{scene_name, meta{created,updated,summary,heat}, content}}. Missing or soft-deleted scenes answer a 'not found' message (indistinguishable by design). Read-only.",
            "annotations": {
                "title": "Scene Read",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_key": { "type": "string", "description": "Session whose scene store is queried" },
                    "scene_name": { "type": "string", "description": "Scene name to read" }
                },
                "required": ["session_key", "scene_name"]
            }
        }),
        json!({
            "name": "scene_list",
            "description": "Lists the scene index of a session (heat descending, soft-deleted excluded). Returns {scenes:[{filename,summary,heat,created,updated}]} where filename is the scene id for scene_read. Read-only.",
            "annotations": {
                "title": "Scene List",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_key": { "type": "string", "description": "Session whose scene index is listed" }
                },
                "required": ["session_key"]
            }
        }),
        json!({
            "name": "scene_query",
            "description": "Keyword search over the live scene blocks of a session: ranks scenes by term overlap between the keyword and summary+content (ties by heat). Returns {hits:[{scene_name,summary,heat,updated,score}]}; empty when nothing matches. Load hits via scene_read. Read-only.",
            "annotations": {
                "title": "Scene Query",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_key": { "type": "string", "description": "Session whose scene store is searched" },
                    "keyword": { "type": "string", "description": "Free-text keyword query" },
                    "top_k": { "type": "number", "description": "Optional maximum hits (default 5)" }
                },
                "required": ["session_key", "keyword"]
            }
        }),
        json!({
            "name": "scene_write",
            "description": "Creates or fully replaces one scene block in a session's scene store (CREATE/UPDATE via upsert: heat bump, created preserved on update). Returns {scene:{...}} the stored block. Empty/whitespace-only content is rejected as an error-content message (it never deletes). Write path.",
            "annotations": {
                "title": "Scene Write",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_key": { "type": "string", "description": "Session whose scene store is written" },
                    "scene_name": { "type": "string", "description": "Scene name to create or replace" },
                    "summary": { "type": "string", "description": "Short summary of the scene" },
                    "content": { "type": "string", "description": "Full scene content (must not be empty or whitespace-only)" }
                },
                "required": ["session_key", "scene_name", "summary", "content"]
            }
        }),
        json!({
            "name": "scene_edit",
            "description": "Patches summary and/or content of an existing scene block (at least one field required; missing scene answers a 'not found' message). Returns {scene:{...}} the merged block. Write path.",
            "annotations": {
                "title": "Scene Edit",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_key": { "type": "string", "description": "Session whose scene store is edited" },
                    "scene_name": { "type": "string", "description": "Scene name to patch" },
                    "summary": { "type": "string", "description": "New summary (optional if content given)" },
                    "content": { "type": "string", "description": "New content (optional if summary given)" }
                },
                "required": ["session_key", "scene_name"]
            }
        }),
        json!({
            "name": "code_repo_map_scene",
            "description": "Projects the repo-map record (`repo-map:summary` in `{namespace}/repo-map`, written by code_index) into the L2 scene `repo-map` of the namespace's scene store, so context assembly can inject it. Idempotent: an unchanged record re-projects without a write (no heat bump, no duplicate). The scene declares its generation (chunker version of the file records) and marks itself stale when the index cannot be proven current. Write path.",
            "annotations": {
                "title": "Code Repo Map Scene",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "namespace": { "type": "string", "description": "Indexed code namespace whose repo-map is projected" }
                },
                "required": ["namespace"],
                "additionalProperties": false
            }
        }),
    ]
}

/// Dispatch a `tools/call` for the scene tools.
pub(crate) fn handle_scene_tool(
    name: &str,
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    match name {
        "scene_read" => scene_read_tool(args, storage, config),
        "scene_list" => scene_list_tool(args, storage, config),
        "scene_query" => scene_query_tool(args, storage, config),
        "scene_write" => scene_write_tool(args, storage, config),
        "scene_edit" => scene_edit_tool(args, storage, config),
        "code_repo_map_scene" => repo_map_scene_tool(args, storage, config),
        _ => McpError::method_not_found(format!("Tool not found: {}", name)).into_err(),
    }
}

/// Extract + validate `session_key` at the trust boundary.
fn session_key_arg(args: &Value, config: &McpConfig) -> Result<String, Value> {
    let key = args["session_key"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'session_key'").to_json())?;
    validate_identifier(key, "session_key", config.max_namespace_length)
        .map_err(|e| e.to_json())?;
    Ok(key.to_string())
}

fn db_from(storage: &Arc<StorageEngine>) -> vantadb::Embedded {
    vantadb::Embedded::from_engine(storage.clone())
}

/// `scene_read(session_key, scene_name)`: one live block by name.
fn scene_read_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let session_key = session_key_arg(args, config)?;
    let scene_name = args["scene_name"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'scene_name'").to_json())?;
    validate_identifier(scene_name, "scene_name", config.max_key_length)
        .map_err(|e| e.to_json())?;

    match scene_read(
        &db_from(storage),
        &SceneReadRequest {
            session_key,
            scene_name: scene_name.to_string(),
        },
    ) {
        Ok(resp) => Ok(text_content(serialize_content(&resp))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

/// `scene_list(session_key)`: the session's scene index, heat desc.
fn scene_list_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    match scene_list(
        &db_from(storage),
        &SceneListRequest {
            session_key: session_key_arg(args, config)?,
        },
    ) {
        Ok(resp) => Ok(text_content(serialize_content(&resp))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

/// `scene_query(session_key, keyword, top_k?)`: keyword search over blocks.
fn scene_query_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let session_key = session_key_arg(args, config)?;
    let keyword = args["keyword"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'keyword'").to_json())?;
    validate_payload(keyword, config.max_query_length).map_err(|e| e.to_json())?;
    let top_k = args["top_k"]
        .as_u64()
        .map(|k| (k as usize).min(config.max_top_k));

    match scene_query(
        &db_from(storage),
        &SceneQueryRequest {
            session_key,
            keyword: keyword.to_string(),
            top_k,
        },
        None,
    ) {
        Ok(resp) => Ok(text_content(serialize_content(&resp))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

/// Extract + validate `scene_name` at the trust boundary.
fn scene_name_arg(args: &Value, config: &McpConfig) -> Result<String, Value> {
    let name = args["scene_name"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'scene_name'").to_json())?;
    validate_identifier(name, "scene_name", config.max_key_length).map_err(|e| e.to_json())?;
    Ok(name.to_string())
}

/// `scene_write(session_key, scene_name, summary, content)`: create/replace one block.
fn scene_write_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let session_key = session_key_arg(args, config)?;
    let scene_name = scene_name_arg(args, config)?;
    let summary = args["summary"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'summary'").to_json())?;
    let content = args["content"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'content'").to_json())?;

    match write_scene_tool(
        &db_from(storage),
        &session_key,
        &scene_name,
        summary,
        content,
    ) {
        Ok(block) => Ok(text_content(serialize_content(&json!({ "scene": block })))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

/// `scene_edit(session_key, scene_name, summary?, content?)`: patch one block.
fn scene_edit_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let session_key = session_key_arg(args, config)?;
    let scene_name = scene_name_arg(args, config)?;
    let summary = args["summary"].as_str();
    let content = args["content"].as_str();

    match edit_scene_tool(
        &db_from(storage),
        &session_key,
        &scene_name,
        summary,
        content,
    ) {
        Ok(block) => Ok(text_content(serialize_content(&json!({ "scene": block })))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

// ── repo-map → scene projection (FIND-1078) ─────────────────────────────
//
// The repo-map document is written by `vantadb-code` as a plain record
// (`repo-map:summary` under `{namespace}/repo-map`), not as an L2 scene: the
// scene layer lives in `vanta-memory` and the indexer depends only on
// `vantadb` (layering documented in `vantadb-code/src/repo_map.rs`). The MCP
// depends on both, so the projection belongs here. The record stays the
// source of truth; the scene is regenerable.

/// Scene name of the projected repo-map in the namespace's scene store.
const REPO_MAP_SCENE: &str = "repo-map";
/// Key of the repo-map record inside its dedicated namespace. Mirrors the
/// private `vantadb_code::repo_map::REPO_MAP_KEY`; the projection test indexes
/// through the real producer, so a change there fails here instead of drifting
/// silently.
const REPO_MAP_RECORD_KEY: &str = "repo-map:summary";
/// Metadata `kind` the indexer stamps on the repo-map record.
const REPO_MAP_RECORD_KIND: &str = "repo_map";

/// Dedicated namespace of the repo-map record of an index namespace (mirrors
/// `vantadb_code::repo_map::repo_map_namespace`).
fn repo_map_record_namespace(namespace: &str) -> String {
    format!("{namespace}/repo-map")
}

/// What one projection did to the scene store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ProjectionAction {
    /// No `repo-map` scene existed: one was written.
    Created,
    /// The scene existed with a different body: it was rewritten.
    Updated,
    /// The scene already held this exact body: nothing was written.
    Unchanged,
}

/// Report of one repo-map → scene projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct RepoMapSceneReport {
    /// Code namespace the projection read.
    namespace: String,
    /// Scene written (always [`REPO_MAP_SCENE`]).
    scene_name: &'static str,
    /// What the projection did.
    action: ProjectionAction,
    /// Distinct chunker generations declared by the source `file:` records.
    chunker_generations: Vec<String>,
    /// Chunker generation of the running binary.
    current_chunker_version: &'static str,
    /// The map cannot be proven to come from the running extractor.
    stale: bool,
    /// Files the repo-map covers.
    files: i64,
    /// Estimated tokens of the document.
    token_estimate: i64,
    /// The document cut content to fit its budget (declared, never silent).
    truncated: bool,
}

/// Errors of the repo-map projection.
#[derive(Debug)]
enum RepoMapSceneError {
    /// The namespace has no repo-map record (never indexed, or a truncated pass).
    NoRecord { namespace: String },
    /// The record exists but is not a repo-map record.
    InvalidRecord { reason: String },
    /// An engine operation failed.
    Engine(vantadb::error::Error),
    /// The scene store rejected the write.
    Scene(vanta_memory::core::scene::SceneError),
}

impl std::fmt::Display for RepoMapSceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRecord { namespace } => write!(
                f,
                "no repo-map record in {namespace}/repo-map: run code_index on the namespace first"
            ),
            Self::InvalidRecord { reason } => write!(f, "invalid repo-map record: {reason}"),
            Self::Engine(error) => write!(f, "vantadb: {error}"),
            Self::Scene(error) => write!(f, "scene: {error}"),
        }
    }
}

impl std::error::Error for RepoMapSceneError {}

impl From<vantadb::error::Error> for RepoMapSceneError {
    fn from(error: vantadb::error::Error) -> Self {
        Self::Engine(error)
    }
}

impl From<vanta_memory::core::scene::SceneError> for RepoMapSceneError {
    fn from(error: vanta_memory::core::scene::SceneError) -> Self {
        Self::Scene(error)
    }
}

/// `code_repo_map_scene(namespace)`: project the repo-map record into a scene.
fn repo_map_scene_tool(
    args: &Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let namespace = args["namespace"]
        .as_str()
        .ok_or_else(|| McpError::invalid_params("Missing or invalid 'namespace'").to_json())?;
    validate_identifier(namespace, "namespace", config.max_namespace_length)
        .map_err(|e| e.to_json())?;

    match project_repo_map_scene(&db_from(storage), namespace) {
        Ok(report) => Ok(text_content(serialize_content(
            &json!({ "projection": report }),
        ))),
        Err(e) => Ok(error_content(e.to_string())),
    }
}

/// Project the namespace's repo-map record into the L2 scene `repo-map`.
///
/// The scene is a PROJECTION: the record (`{namespace}/repo-map` +
/// `repo-map:summary`, written by `code_index`) stays the source of truth and
/// the scene is regenerable at will. Idempotent: when the rendered summary and
/// content are already stored, nothing is written (no heat bump, no duplicate
/// record). Two concurrent projections are not serialized (get then upsert):
/// both may write and bump the heat, but the scene name is the key so the
/// block is never duplicated.
fn project_repo_map_scene(
    db: &vantadb::Embedded,
    namespace: &str,
) -> Result<RepoMapSceneReport, RepoMapSceneError> {
    let record_namespace = repo_map_record_namespace(namespace);
    let record = db
        .get(&record_namespace, REPO_MAP_RECORD_KEY)?
        .ok_or_else(|| RepoMapSceneError::NoRecord {
            namespace: namespace.to_string(),
        })?;

    match record.metadata.get("kind") {
        Some(SdkValue::String(kind)) if kind == REPO_MAP_RECORD_KIND => {}
        other => {
            return Err(RepoMapSceneError::InvalidRecord {
                reason: format!(
                    "{record_namespace}::{REPO_MAP_RECORD_KEY} has kind {other:?}, expected {REPO_MAP_RECORD_KIND:?}"
                ),
            });
        }
    }

    let files = metadata_int(&record.metadata, "files").unwrap_or(0);
    let token_estimate = metadata_int(&record.metadata, "token_estimate").unwrap_or_else(|| {
        i64::try_from(record.payload.chars().count().div_ceil(4)).unwrap_or(i64::MAX)
    });
    let truncated = metadata_bool(&record.metadata, "truncated");
    let root = metadata_str(&record.metadata, "root").unwrap_or_else(|| "unknown".to_string());

    let generations = chunker_generations(db, namespace)?;
    let current = vantadb_code::CHUNKER_VERSION;
    // No generation on record means freshness cannot be proven either; a
    // different one means a partial re-index left older records behind.
    let stale_reason = if generations.is_empty() {
        Some("no file generation on record")
    } else if generations.iter().any(|generation| generation != current) {
        Some("built by another chunker generation")
    } else {
        None
    };
    let stale = stale_reason.is_some();
    let generation = if generations.is_empty() {
        "unknown".to_string()
    } else {
        generations.join(", ")
    };

    let summary = format!(
        "repo-map of {namespace}: {files} files, ~{token_estimate} tokens, chunker v{generation}{}",
        if stale { " (stale)" } else { "" }
    );
    let freshness = match stale_reason {
        Some(reason) => format!(" · ⚠ STALE: {reason} (run code_index)"),
        None => " · fresh".to_string(),
    };
    let mut content = format!(
        "repo-map scene · namespace {namespace}\n\
         generation: chunker v{generation} · current v{current}{freshness}\n\
         map: {files} files · ~{token_estimate} tokens · truncated: {truncated}\n\
         root: {root}\n\
         record: {record_namespace}::{REPO_MAP_RECORD_KEY}\n\
         ---\n",
    );
    content.push_str(&record.payload);

    let existing = get_scene(db, namespace, REPO_MAP_SCENE)?;
    let unchanged = existing
        .as_ref()
        .is_some_and(|block| block.meta.summary == summary && block.content == content);
    let action = if unchanged {
        ProjectionAction::Unchanged
    } else {
        upsert_scene(db, namespace, REPO_MAP_SCENE, &summary, &content)?;
        if existing.is_some() {
            ProjectionAction::Updated
        } else {
            ProjectionAction::Created
        }
    };

    Ok(RepoMapSceneReport {
        namespace: namespace.to_string(),
        scene_name: REPO_MAP_SCENE,
        action,
        chunker_generations: generations,
        current_chunker_version: current,
        stale,
        files,
        token_estimate,
        truncated,
    })
}

/// Distinct `chunker_version` values of the namespace's `file:` records.
///
/// The repo-map only exists after a COMPLETE pass, and a version bump changes
/// every content hash (the version is hashed), so a complete pass rewrites
/// every file record with the current generation. A different leftover value
/// means a partial re-index: the map may predate the running extractor.
fn chunker_generations(
    db: &vantadb::Embedded,
    namespace: &str,
) -> Result<Vec<String>, vantadb::error::Error> {
    let mut generations: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = db.list(
            namespace,
            MemoryListOptions {
                // Push the record kind down to the storage filter: symbol
                // records are the bulk of a namespace and carry no generation.
                filter_ops: Some(vec![MemoryFilterItem {
                    field: "kind".into(),
                    op: FilterOp::Eq,
                    value: SdkValue::String("file".into()),
                }]),
                limit: 1000,
                cursor,
                ..MemoryListOptions::default()
            },
        )?;
        for record in page.records {
            match record.metadata.get("chunker_version") {
                Some(SdkValue::String(version)) => {
                    generations.insert(version.clone());
                }
                // A file record without its declared generation cannot prove
                // freshness.
                _ => {
                    generations.insert("unstamped".to_string());
                }
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => return Ok(generations.into_iter().collect()),
        }
    }
}

/// Read a string metadata value.
fn metadata_str(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Option<String> {
    match meta.get(key) {
        Some(SdkValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

/// Read an integer metadata value.
fn metadata_int(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Option<i64> {
    match meta.get(key) {
        Some(SdkValue::Int(value)) => Some(*value),
        _ => None,
    }
}

/// Whether a metadata value is the boolean `true` (absent/other type → false).
fn metadata_bool(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> bool {
    matches!(meta.get(key), Some(SdkValue::Bool(true)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vanta_memory::core::scene::get_scene;
    use vantadb::sdk::{MemoryInput, Value as SdkValue};

    /// Two Rust files so the document has structure, stack and a rank list.
    const FIXTURE: &[(&str, &str)] = &[
        (
            "src/lib.rs",
            "pub fn alpha() {}\npub fn beta() { alpha(); }\n",
        ),
        ("src/deep/mod.rs", "pub struct Deep;\n"),
    ];

    fn setup_storage() -> (tempfile::TempDir, Arc<StorageEngine>) {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = Arc::new(
            StorageEngine::open(dir.path().to_str().expect("utf8 temp path"))
                .expect("open storage"),
        );
        (dir, storage)
    }

    fn write_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for (rel, content) in files {
            let path = dir.path().join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create dirs");
            }
            std::fs::write(&path, content).expect("write fixture");
        }
        dir
    }

    /// Index the fixture through the real producer, so the mirrored record
    /// contract is verified end to end.
    fn indexed(storage: &Arc<StorageEngine>, repo: &std::path::Path) -> vantadb::Embedded {
        let db = db_from(storage);
        let report = vantadb_code::index_repo(&db, "code", repo, 200).expect("index");
        assert!(
            report.indexed_files > 0,
            "fixture must index files: {report:?}"
        );
        db
    }

    fn project(storage: &Arc<StorageEngine>, namespace: &str) -> Value {
        let out = handle_scene_tool(
            "code_repo_map_scene",
            &json!({ "namespace": namespace }),
            storage,
            &McpConfig::default(),
        )
        .expect("tools/call must answer");
        serde_json::from_str(out["content"][0]["text"].as_str().expect("text content"))
            .expect("projection report is JSON")
    }

    #[test]
    fn repo_map_scene_projects_the_record_into_a_scene() {
        let (_dir, storage) = setup_storage();
        let repo = write_repo(FIXTURE);
        let db = indexed(&storage, repo.path());

        let report = project(&storage, "code");

        assert_eq!(report["projection"]["action"], "created", "{report}");
        assert_eq!(report["projection"]["stale"], false, "{report}");
        assert_eq!(
            report["projection"]["files"], 2,
            "metadata read from the record: {report}"
        );
        assert_eq!(
            report["projection"]["truncated"], false,
            "metadata read from the record: {report}"
        );
        let scene = get_scene(&db, "code", "repo-map")
            .expect("get scene")
            .expect("the projection must persist the repo-map scene");
        assert!(
            scene.content.starts_with("repo-map scene · namespace code"),
            "{}",
            scene.content
        );
        assert!(
            scene.content.contains(&format!(
                "generation: chunker v{} · current v{} · fresh",
                vantadb_code::CHUNKER_VERSION,
                vantadb_code::CHUNKER_VERSION
            )),
            "{}",
            scene.content
        );
        assert!(
            scene.content.contains("---\nrepo-map: "),
            "document embedded verbatim: {}",
            scene.content
        );
        assert!(scene.content.contains("stack: rust 2"), "{}", scene.content);
        assert!(
            scene.meta.summary.contains("repo-map of code"),
            "{}",
            scene.meta.summary
        );
    }

    #[test]
    fn repo_map_scene_reprojection_is_idempotent() {
        let (_dir, storage) = setup_storage();
        let repo = write_repo(FIXTURE);
        let db = indexed(&storage, repo.path());
        let first = project(&storage, "code");
        let before = get_scene(&db, "code", "repo-map")
            .expect("get")
            .expect("exists");

        let second = project(&storage, "code");
        let after = get_scene(&db, "code", "repo-map")
            .expect("get")
            .expect("exists");

        assert_eq!(first["projection"]["action"], "created");
        assert_eq!(second["projection"]["action"], "unchanged", "{second}");
        assert_eq!(
            after.meta.heat, before.meta.heat,
            "no heat bump on a no-op projection"
        );
        assert_eq!(after.meta.updated, before.meta.updated, "no rewrite");
        assert_eq!(after.content, before.content);
    }

    #[test]
    fn repo_map_scene_without_a_repo_map_record_is_an_actionable_error() {
        let (_dir, storage) = setup_storage();
        let out = handle_scene_tool(
            "code_repo_map_scene",
            &json!({ "namespace": "never-indexed" }),
            &storage,
            &McpConfig::default(),
        )
        .expect("domain error is content, not a transport error");

        let text = out["content"][0]["text"].as_str().expect("text");
        assert_eq!(out["isError"], true, "{out}");
        assert!(
            text.contains("code_index"),
            "the error must name the fix: {text}"
        );
    }

    #[test]
    fn repo_map_scene_marks_a_stale_chunker_generation() {
        let (_dir, storage) = setup_storage();
        let repo = write_repo(FIXTURE);
        let db = indexed(&storage, repo.path());
        // A file record left by a previous extractor generation: the map cannot
        // be trusted as current even if its document looks fine.
        let record = db
            .get("code", "file:src/lib.rs")
            .expect("get")
            .expect("file record exists");
        let mut input = MemoryInput::new("code", &record.key, &record.payload);
        input.metadata = record.metadata.clone();
        input
            .metadata
            .insert("chunker_version".into(), SdkValue::String("0".into()));
        db.put(input).expect("rewrite file record");

        let report = project(&storage, "code");
        let scene = get_scene(&db, "code", "repo-map")
            .expect("get")
            .expect("scene");

        assert_eq!(report["projection"]["stale"], true, "{report}");
        assert!(
            scene
                .content
                .contains("STALE: built by another chunker generation"),
            "{}",
            scene.content
        );
        assert!(
            scene.meta.summary.contains("stale"),
            "{}",
            scene.meta.summary
        );
    }
}
