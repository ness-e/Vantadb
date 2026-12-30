// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MEMG-09 — `code_index` MCP tool (MGR-22 slice v0: symbol chunker + file-per-node).
//!
//! Contract: `code_index` scans a Rust source tree, chunks by symbol, and writes
//! file-per-node memory records (`file:{rel}` / `sym:{rel}#{kind}:{name}`) plus
//! `defines` edges into the target namespace, so the existing read-only `code_*`
//! tools can search and traverse it. Idempotent by content hash; a changed file
//! reconciles its stale symbols (edge removed + record deleted).

use serde_json::{json, Value};
use std::sync::Arc;
use tempfile::tempdir;
use vantadb::executor::Executor;
use vantadb::sdk::Value as SdkValue;
use vantadb::storage::StorageEngine;
use vantadb_mcp::{handle_tools_call, handle_tools_list, McpConfig, McpProfile};

fn full_config() -> McpConfig {
    McpConfig {
        profile: McpProfile::Full,
        ..Default::default()
    }
}

fn agent_config() -> McpConfig {
    McpConfig {
        profile: McpProfile::Agent,
        ..Default::default()
    }
}

fn setup_storage() -> (tempfile::TempDir, Arc<StorageEngine>) {
    let dir = tempdir().unwrap();
    let db_path = dir.path().to_str().unwrap();
    let storage = Arc::new(StorageEngine::open(db_path).expect("Failed to open StorageEngine"));
    // MCP-01/AUD-044 pattern: ensure the text_index registry exists so
    // code_search's BM25 seeding works (mirrors code_tests.rs).
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .ensure_indexes_current()
        .expect("startup index ensure should succeed");
    (dir, storage)
}

fn call(
    name: &str,
    args: Value,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
) -> Result<Value, Value> {
    let executor = Executor::new(storage);
    handle_tools_call(
        &Some(json!({ "name": name, "arguments": args })),
        &executor,
        storage,
        config,
    )
}

/// Message of a tool result (error_content text or JSON-RPC error message).
fn msg(res: Result<Value, Value>) -> String {
    match res {
        Ok(v) => v["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        Err(v) => v["message"].as_str().unwrap_or_default().to_string(),
    }
}

/// Parse the `code_index` report JSON out of the tool response text.
fn report(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_index report must be JSON: {e}\n{text}"))
}

/// Write `files` (relative path → content) under a fresh temp repo root.
fn write_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    for (rel, content) in files {
        let path = dir.path().join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, content).unwrap();
    }
    dir
}

/// Call `code_index` with a repo root and optional extra args.
fn index_call(
    ns: &str,
    root: &std::path::Path,
    extra: Value,
    storage: &Arc<StorageEngine>,
    cfg: &McpConfig,
) -> Value {
    let mut args = json!({"namespace": ns, "path": root.to_str().unwrap()});
    if let Some(map) = extra.as_object() {
        for (k, v) in map {
            args[k] = v.clone();
        }
    }
    report(call("code_index", args, storage, cfg))
}

/// Open a view over the storage for direct record assertions.
fn embedded(storage: &Arc<StorageEngine>) -> vantadb::Embedded {
    vantadb::Embedded::from_engine(storage.clone())
}

const SYMBOLS_RS: &str = "\
/// Greets.\n\
pub fn hello() {\n\
    println!(\"hi\");\n\
}\n\
\n\
pub struct Thing {\n\
    pub x: i32,\n\
}\n\
\n\
impl Thing {\n\
    pub fn new() -> Self {\n\
        Thing { x: 1 }\n\
    }\n\
}\n\
\n\
pub enum Color { Red, Green }\n\
\n\
pub const LIMIT: usize = 3;\n";

// ── Tool surface (WIRE-02 profile discipline) ───────────────────────────────

#[test]
fn code_index_is_listed_in_full_profile_only() {
    let full = handle_tools_list(&full_config()).expect("tools/list full");
    let full_names: Vec<&str> = full["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(
        full_names.contains(&"code_index"),
        "code_index must be listed in the full profile"
    );

    let agent = handle_tools_list(&agent_config()).expect("tools/list agent");
    let agent_names: Vec<&str> = agent["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(
        !agent_names.contains(&"code_index"),
        "code_index must NOT be listed in the agent profile (agent surface stays at 39 listed tools)"
    );

    // Writer tool: excluded from every non-`full` profile.
    for (label, profile) in [("dev", McpProfile::Dev), ("memory", McpProfile::Memory)] {
        let list = handle_tools_list(&McpConfig {
            profile,
            ..Default::default()
        })
        .expect("tools/list");
        let names: Vec<&str> = list["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(
            !names.contains(&"code_index"),
            "code_index must NOT be listed in the {label} profile"
        );
    }
}

#[test]
fn code_index_rejected_outside_full_profile() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/a.rs", "pub fn a() {}\n")]);

    let err = msg(call(
        "code_index",
        json!({"namespace": "codeidx", "path": repo.path().to_str().unwrap()}),
        &storage,
        &agent_config(),
    ));
    assert!(
        err.contains("not in profile agent"),
        "agent profile must reject code_index with the documented message: {err}"
    );
}

// ── Symbol extraction (chunker v0) ──────────────────────────────────────────

#[test]
fn code_index_extracts_symbols_with_kinds_lines_and_payload() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/lib.rs", SYMBOLS_RS)]);

    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &full_config());
    assert_eq!(rep["indexed_files"], 1, "one file indexed: {rep}");
    assert_eq!(rep["symbols_indexed"], 5, "five symbols: {rep}");
    assert_eq!(rep["stale_symbols_removed"], 0);
    assert_eq!(rep["truncated"], false);

    let db = embedded(&storage);

    // Free function: payload carries the source text, metadata the range.
    let hello = db
        .get("codeidx", "sym:src/lib.rs#fn:hello")
        .expect("get hello")
        .expect("hello symbol must exist");
    assert!(
        hello.payload.contains("pub fn hello"),
        "payload must carry the symbol source: {}",
        hello.payload
    );
    assert_eq!(
        hello.metadata.get("symbol_kind"),
        Some(&SdkValue::String("fn".into()))
    );
    // MGR-22 §3.2 v1: doc comments are attached to the symbol, so the chunk
    // span starts at the `///` line (1), not at `pub fn` (2).
    assert_eq!(hello.metadata.get("line_start"), Some(&SdkValue::Int(1)));
    assert_eq!(hello.metadata.get("line_end"), Some(&SdkValue::Int(4)));
    assert_eq!(
        hello.metadata.get("file_key"),
        Some(&SdkValue::String("file:src/lib.rs".into()))
    );

    // Container + method inside `impl` (name = Type::method).
    assert!(
        db.get("codeidx", "sym:src/lib.rs#struct:Thing")
            .expect("get struct")
            .is_some(),
        "struct Thing must be indexed"
    );
    let new = db
        .get("codeidx", "sym:src/lib.rs#method:Thing::new")
        .expect("get method")
        .expect("method Thing::new must be indexed");
    assert_eq!(new.metadata.get("line_start"), Some(&SdkValue::Int(11)));
    assert_eq!(new.metadata.get("line_end"), Some(&SdkValue::Int(13)));

    // Single-line items.
    assert!(
        db.get("codeidx", "sym:src/lib.rs#enum:Color")
            .expect("get enum")
            .is_some(),
        "enum Color must be indexed"
    );
    assert!(
        db.get("codeidx", "sym:src/lib.rs#const:LIMIT")
            .expect("get const")
            .is_some(),
        "const LIMIT must be indexed"
    );

    // File record: manifest metadata for reconcile + map payload.
    let file = db
        .get("codeidx", "file:src/lib.rs")
        .expect("get file")
        .expect("file record must exist");
    assert_eq!(
        file.metadata.get("kind"),
        Some(&SdkValue::String("file".into()))
    );
    assert_eq!(
        file.metadata.get("language"),
        Some(&SdkValue::String("rust".into()))
    );
    match file.metadata.get("symbols") {
        Some(SdkValue::ListString(keys)) => assert_eq!(keys.len(), 5, "manifest has 5 keys"),
        other => panic!("file metadata `symbols` must be ListString, got {other:?}"),
    }
    assert!(
        matches!(file.metadata.get("hash"), Some(SdkValue::String(h)) if !h.is_empty()),
        "content hash must be recorded"
    );
}

// ── File-per-node graph: `defines` edges ────────────────────────────────────

#[test]
fn code_index_creates_defines_edges_resolvable_by_code_tools() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/lib.rs", SYMBOLS_RS)]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 1);

    let db = embedded(&storage);
    let file = db
        .get("codeidx", "file:src/lib.rs")
        .expect("get file")
        .expect("file exists");
    let file_node = db
        .get_node(file.node_id)
        .expect("get file node")
        .expect("file node exists");

    // Outgoing `defines` edges (one per symbol, no reverse halves counted).
    let defines: Vec<&vantadb::sdk::EdgeRecord> = file_node
        .edges
        .iter()
        .filter(|e| e.label == "defines" && !e.reverse)
        .collect();
    assert_eq!(
        defines.len(),
        5,
        "one defines edge per symbol: {:?}",
        file_node.edges
    );

    // The existing read-only tool resolves the edge (callees of the file).
    let callees = msg(call(
        "code_callees",
        json!({"node_id": file.node_id.to_string()}),
        &storage,
        &cfg,
    ));
    let hello = db
        .get("codeidx", "sym:src/lib.rs#fn:hello")
        .expect("get hello")
        .expect("hello exists");
    assert!(
        callees.contains(&hello.node_id.to_string()),
        "code_callees(file) must list the hello symbol: {callees}"
    );

    // Reverse direction: callers of a symbol = the file node.
    let callers = msg(call(
        "code_callers",
        json!({"node_id": hello.node_id.to_string()}),
        &storage,
        &cfg,
    ));
    assert!(
        callers.contains(&file.node_id.to_string()),
        "code_callers(symbol) must list the file node: {callers}"
    );
}

// ── Idempotency + reconcile ─────────────────────────────────────────────────

#[test]
fn reindex_unchanged_repo_is_noop() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/lib.rs", SYMBOLS_RS)]);
    let cfg = full_config();

    let first = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(first["indexed_files"], 1);
    assert_eq!(first["skipped_unchanged"], 0);
    assert_eq!(first["symbols_indexed"], 5);

    let second = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(second["indexed_files"], 0, "no file re-indexed: {second}");
    assert_eq!(
        second["skipped_unchanged"], 1,
        "file skipped by hash: {second}"
    );
    assert_eq!(second["symbols_indexed"], 0);
    assert_eq!(second["stale_symbols_removed"], 0);

    // No version bump on skip: the record was never re-put.
    let db = embedded(&storage);
    let file = db
        .get("codeidx", "file:src/lib.rs")
        .expect("get")
        .expect("exists");
    assert_eq!(file.version, 1, "skip must not re-put the file record");
    let hello = db
        .get("codeidx", "sym:src/lib.rs#fn:hello")
        .expect("get")
        .expect("exists");
    assert_eq!(hello.version, 1, "skip must not re-put symbol records");
}

#[test]
fn changed_file_removes_stale_symbols_and_edges() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[(
        "src/lib.rs",
        "pub fn alpha() {\n    let _ = 1;\n}\n\npub fn beta() {\n    let _ = 2;\n}\n",
    )]);
    let cfg = full_config();

    let first = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(first["symbols_indexed"], 2);

    let db = embedded(&storage);
    let beta = db
        .get("codeidx", "sym:src/lib.rs#fn:beta")
        .expect("get beta")
        .expect("beta exists");
    let beta_id = beta.node_id;
    let file = db
        .get("codeidx", "file:src/lib.rs")
        .expect("get")
        .expect("exists");
    let file_id = file.node_id;

    // Rewrite: beta removed, gamma added.
    std::fs::write(
        repo.path().join("src/lib.rs"),
        "pub fn alpha() {\n    let _ = 1;\n}\n\npub fn gamma() {\n    let _ = 3;\n}\n",
    )
    .unwrap();

    let second = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(second["indexed_files"], 1);
    assert_eq!(
        second["stale_symbols_removed"], 1,
        "beta reconciled: {second}"
    );
    assert_eq!(second["symbols_indexed"], 2);

    // Stale symbol: record gone, edge gone, node gone.
    assert!(
        db.get("codeidx", "sym:src/lib.rs#fn:beta")
            .expect("get beta after")
            .is_none(),
        "stale beta record must be deleted"
    );
    let file_after = db
        .get_node(file_id)
        .expect("get node")
        .expect("file node alive");
    let defines: Vec<u128> = file_after
        .edges
        .iter()
        .filter(|e| e.label == "defines" && !e.reverse)
        .map(|e| e.target)
        .collect();
    assert_eq!(
        defines.len(),
        2,
        "no duplicate/stale defines edges: {defines:?}"
    );
    assert!(
        !defines.contains(&beta_id),
        "edge to the removed symbol must be gone"
    );
    assert!(
        db.get("codeidx", "sym:src/lib.rs#fn:gamma")
            .expect("get gamma")
            .is_some(),
        "new symbol gamma must be indexed"
    );
}

// ── Integration with the existing graphrag search ──────────────────────────

#[test]
fn code_search_seeds_from_indexed_namespace() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[(
        "src/zoo.rs",
        "pub fn zebra_quokka() {\n    let marker = \"unique-wombat-token\";\n    let _ = marker;\n}\n",
    )]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 1);

    let text = msg(call(
        "code_search",
        json!({"namespace": "codeidx", "query": "unique-wombat-token"}),
        &storage,
        &cfg,
    ));
    let search: Value = serde_json::from_str(&text).expect("code_search JSON");
    let symbol = embedded(&storage)
        .get("codeidx", "sym:src/zoo.rs#fn:zebra_quokka")
        .expect("get symbol")
        .expect("symbol exists");
    let nodes = search["nodes"].as_array().expect("nodes array");
    assert!(
        nodes
            .iter()
            .any(|n| n["id"].as_str() == Some(&symbol.node_id.to_string())),
        "graphrag must seed from the indexed symbol record: {text}"
    );
    assert_eq!(search["stats"]["seeds_found"], 1, "one seed: {text}");
    // The `defines` edge expands the search to the file node (traversal works),
    // and `extract_content` resolves `__vanta_payload` (`FIELD_PAYLOAD`, FIND-300).
    let file = embedded(&storage)
        .get("codeidx", "file:src/zoo.rs")
        .expect("get file")
        .expect("file exists");
    assert!(
        nodes
            .iter()
            .any(|n| n["id"].as_str() == Some(&file.node_id.to_string())),
        "expansion over `defines` must reach the file node: {text}"
    );
}

// ── Argument validation + walk shaping ─────────────────────────────────────

#[test]
fn code_index_rejects_invalid_root() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    let _ghost = tempdir().unwrap();
    let missing_path = _ghost.path().join("definitely-not-there");
    let missing = msg(call(
        "code_index",
        json!({"namespace": "codeidx", "path": missing_path.to_str().unwrap()}),
        &storage,
        &cfg,
    ));
    assert!(
        missing.contains("does not exist") || missing.contains("not found"),
        "nonexistent root must produce an actionable error: {missing}"
    );

    let (_fdir, file_path) = {
        let d = tempdir().unwrap();
        let p = d.path().join("plain.txt");
        std::fs::write(&p, "not a dir").unwrap();
        (d, p)
    };
    let not_dir = msg(call(
        "code_index",
        json!({"namespace": "codeidx", "path": file_path.to_str().unwrap()}),
        &storage,
        &cfg,
    ));
    assert!(
        not_dir.contains("not a directory"),
        "file-as-root must produce an actionable error: {not_dir}"
    );

    let no_path = msg(call(
        "code_index",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert!(
        no_path.contains("path"),
        "missing path must be reported: {no_path}"
    );
}

#[test]
fn code_index_skips_denylist_dirs_and_non_rust_files() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("src/keep.rs", "pub fn keep() {}\n"),
        ("target/junk.rs", "pub fn junk() {}\n"),
        ("node_modules/dep.rs", "pub fn dep() {}\n"),
        ("docs/readme.md", "# not rust\n"),
    ]);

    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &full_config());
    assert_eq!(rep["indexed_files"], 1, "only src/keep.rs: {rep}");

    let db = embedded(&storage);
    assert!(
        db.get("codeidx", "file:src/keep.rs")
            .expect("get")
            .is_some(),
        "kept file indexed"
    );
    assert!(
        db.get("codeidx", "file:target/junk.rs")
            .expect("get")
            .is_none(),
        "target/ must be skipped"
    );
    assert!(
        db.get("codeidx", "file:node_modules/dep.rs")
            .expect("get")
            .is_none(),
        "node_modules/ must be skipped"
    );
}

#[test]
fn code_index_caps_max_files_and_reports_truncation() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("a.rs", "pub fn a() {}\n"),
        ("b.rs", "pub fn b() {}\n"),
        ("c.rs", "pub fn c() {}\n"),
    ]);

    let rep = index_call(
        "codeidx",
        repo.path(),
        json!({"max_files": 2}),
        &storage,
        &full_config(),
    );
    assert_eq!(
        rep["indexed_files"], 2,
        "max_files must bound the walk: {rep}"
    );
    assert_eq!(rep["truncated"], true, "truncation must be reported: {rep}");
}

// ── Declared caps (trust-boundary hygiene) ──────────────────────────────────

#[test]
fn code_index_skips_oversized_and_non_utf8_files() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/ok.rs", "pub fn ok() {}\n")]);
    // > 512 KB cap.
    let big = "// filler\n".repeat(64 * 1024);
    std::fs::write(repo.path().join("src/big.rs"), big).unwrap();
    // Invalid UTF-8 bytes.
    std::fs::write(repo.path().join("src/bin.rs"), [0xFF, 0xFE, 0x00, 0x41]).unwrap();

    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &full_config());
    assert_eq!(rep["indexed_files"], 1, "only src/ok.rs: {rep}");
    assert_eq!(
        rep["files_skipped"], 2,
        "oversized + non-UTF-8 counted: {rep}"
    );
}

#[test]
fn code_index_declares_symbol_truncation_and_payload_cap() {
    let (_dir, storage) = setup_storage();
    // One fn with a >4000-char body, one file with 301 fns (> 300 cap).
    let body = "    let _ = 1;\n".repeat(400);
    let huge_fn = format!("pub fn huge() {{\n{body}}}\n");
    let mut many = String::new();
    for i in 0..301 {
        many.push_str(&format!("pub fn f{i}() {{}}\n"));
    }
    let repo = write_repo(&[
        ("src/huge.rs", huge_fn.as_str()),
        ("src/many.rs", many.as_str()),
    ]);

    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &full_config());
    assert_eq!(rep["indexed_files"], 2, "{rep}");
    assert_eq!(
        rep["symbols_truncated"], true,
        "symbol cap must be declared, never silent: {rep}"
    );

    let db = embedded(&storage);
    let huge = db
        .get("codeidx", "sym:src/huge.rs#fn:huge")
        .expect("get huge")
        .expect("huge exists");
    assert!(
        huge.payload.ends_with("…[truncated]"),
        "payload must carry the truncation marker"
    );
    assert_eq!(
        huge.payload.chars().count(),
        4000 + "\n…[truncated]".chars().count(),
        "payload capped at 4000 chars + marker"
    );
    assert!(
        db.get("codeidx", "sym:src/many.rs#fn:f299")
            .expect("get f299")
            .is_some(),
        "symbols up to the cap are kept"
    );
    assert!(
        db.get("codeidx", "sym:src/many.rs#fn:f300")
            .expect("get f300")
            .is_none(),
        "symbols beyond the cap are not written (declared via symbols_truncated)"
    );
}

#[test]
fn code_index_skips_symlinked_entries() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/real.rs", "pub fn real() {}\n")]);
    let link = repo.path().join("src/link.rs");
    #[cfg(windows)]
    let created =
        std::os::windows::fs::symlink_file(repo.path().join("src/real.rs"), &link).is_ok();
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(repo.path().join("src/real.rs"), &link).is_ok();
    if !created {
        eprintln!(
            "code_index_skips_symlinked_entries: symlink creation not permitted in this \
             environment; the real-file assertion still holds"
        );
    }

    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &full_config());
    assert_eq!(
        rep["indexed_files"], 1,
        "a symlinked entry must not add a second file: {rep}"
    );
    let db = embedded(&storage);
    assert!(
        db.get("codeidx", "file:src/link.rs")
            .expect("get link")
            .is_none(),
        "symlink must not be indexed as a file"
    );
}

// ── code_files: real listing of the indexed files (R6 / FIND-1030c) ────────

/// Parse the `code_files` payload out of the tool response text.
fn files_payload(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_files must return JSON: {e}\n{text}"))
}

/// `(path, language, symbol_count)` per listed file, sorted for determinism.
fn listed_files(payload: &Value) -> Vec<(String, String, i64)> {
    let mut files: Vec<(String, String, i64)> = payload["files"]
        .as_array()
        .unwrap_or_else(|| panic!("files must be an array: {payload}"))
        .iter()
        .map(|f| {
            (
                f["path"].as_str().expect("path").to_string(),
                f["language"].as_str().expect("language").to_string(),
                f["symbol_count"].as_i64().expect("symbol_count"),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn code_files_lists_exactly_the_indexed_files_with_metadata() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("src/lib.rs", SYMBOLS_RS),
        (
            "scripts/tool.py",
            "def alpha():\n    return 1\n\ndef beta():\n    return 2\n",
        ),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 2, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));

    assert_eq!(payload["namespace"], "codeidx", "{payload}");
    assert_eq!(payload["count"], 2, "{payload}");
    assert!(
        payload["next_cursor"].is_null(),
        "one short page must not trail a cursor: {payload}"
    );
    // Exactly the file records (never the `sym:` records), with the metadata
    // code_index wrote for each: language and symbol_count.
    assert_eq!(
        listed_files(&payload),
        vec![
            ("scripts/tool.py".to_string(), "python".to_string(), 2),
            ("src/lib.rs".to_string(), "rust".to_string(), 5),
        ],
        "code_files must list the indexed files with their metadata: {payload}"
    );
}

#[test]
fn code_files_respects_cursor_pagination() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("a.rs", "pub fn a() {}\n"), ("b.rs", "pub fn b() {}\n")]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 2, "{rep}");

    let first = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "limit": 1}),
        &storage,
        &cfg,
    ));
    assert_eq!(first["count"], 1, "{first}");
    let cursor = first["next_cursor"]
        .as_u64()
        .unwrap_or_else(|| panic!("a full page must trail a cursor: {first}"));
    assert_eq!(cursor, 1, "cursor is a numeric offset: {first}");

    let second = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "limit": 1, "cursor": cursor}),
        &storage,
        &cfg,
    ));
    assert_eq!(second["count"], 1, "{second}");

    let mut paths: Vec<String> = listed_files(&first)
        .into_iter()
        .chain(listed_files(&second))
        .map(|(path, _, _)| path)
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        vec!["a.rs".to_string(), "b.rs".to_string()],
        "both pages together cover every indexed file exactly once"
    );

    // Past the end: an empty page, not an error and not a phantom cursor.
    let third = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "limit": 1, "cursor": 2}),
        &storage,
        &cfg,
    ));
    assert_eq!(third["count"], 0, "{third}");
    assert!(third["next_cursor"].is_null(), "{third}");
}

#[test]
fn code_files_empty_namespace_returns_empty_list_without_error() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "ghost"}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["namespace"], "ghost", "{payload}");
    assert_eq!(payload["count"], 0, "{payload}");
    assert!(
        payload["files"].as_array().expect("files array").is_empty(),
        "{payload}"
    );
    assert!(payload["next_cursor"].is_null(), "{payload}");

    // An explicit null keeps the listing mode: only a real array switches.
    let null_files = files_payload(call(
        "code_files",
        json!({"namespace": "ghost", "files": null}),
        &storage,
        &cfg,
    ));
    assert_eq!(null_files["count"], 0, "{null_files}");
    assert!(
        null_files["tests"].is_null(),
        "listing shape, not the affected one: {null_files}"
    );
}

#[test]
fn code_files_orders_by_pagerank_and_exposes_rank() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("pkg/hub.py", "def hub():\n    return 1\n"),
        ("pkg/a.py", "from pkg.hub import hub\n"),
        ("pkg/b.py", "from pkg.hub import hub\n"),
        ("pkg/c.py", "from pkg.hub import hub\n"),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 4, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["total_files"], 4, "{payload}");
    let ranks: Vec<f64> = payload["files"]
        .as_array()
        .expect("files array")
        .iter()
        .map(|file| {
            file["rank"]
                .as_f64()
                .expect("every file carries a numeric rank")
        })
        .collect();
    assert!(
        ranks.windows(2).all(|pair| pair[0] >= pair[1]),
        "files are listed rank descending: {ranks:?}"
    );
    assert_eq!(
        payload["files"][0]["path"], "pkg/hub.py",
        "the module imported by many leads the listing: {payload}"
    );
    assert!(ranks[0] > 0.0, "the hub carries a real rank: {ranks:?}");
}

// ── code_files affected mode: test selection by changed files (FIND-1072) ──
//
// `files: [paths]` switches `code_files` from listing to test selection: the
// changed files seed a reverse walk over `imports` (who imports them,
// transitively) and every test symbol linked by `tested_by` to a symbol of an
// affected file is reported. Fail-open: an incomplete coverage (unindexed
// file, tree changed on disk, capped walk) returns `complete: false` and
// recommends the full suite instead of a short list.

/// Repo where `b.py` imports `a.py`, `test_b.py` imports and tests `b.py`,
/// and `c.py`/`test_c.py` are an unrelated pair: changing `a.py` must select
/// only `test_b.py`'s test.
fn affected_repo() -> tempfile::TempDir {
    write_repo(&[
        ("a.py", "def helper():\n    return 1\n"),
        (
            "b.py",
            "from a import helper\n\n\ndef run():\n    return helper()\n",
        ),
        ("c.py", "def other():\n    return 2\n"),
        (
            "test_b.py",
            "from b import run\n\n\ndef test_run():\n    assert run() == 1\n",
        ),
        (
            "test_c.py",
            "from c import other\n\n\ndef test_other():\n    assert other() == 2\n",
        ),
    ])
}

/// Test keys selected by `code_files {files}` (or empty when the call failed).
fn selected_test_keys(payload: &Value) -> Vec<String> {
    payload["tests"]
        .as_array()
        .unwrap_or_else(|| panic!("tests must be an array: {payload}"))
        .iter()
        .map(|t| t["key"].as_str().expect("test key").to_string())
        .collect()
}

#[test]
fn code_files_affected_selects_tests_of_transitive_importers() {
    let (_dir, storage) = setup_storage();
    let repo = affected_repo();
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 5, "{rep}");

    // `./a.py` exercises the path normalization (records store `a.py`),
    // the duplicate proves the dedupe, and 999 proves the depth clamp.
    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["./a.py", "a.py"], "max_depth": 999}),
        &storage,
        &cfg,
    ));

    assert_eq!(payload["mode"], "affected", "{payload}");
    assert_eq!(payload["files"], json!(["a.py"]), "{payload}");
    assert_eq!(payload["max_depth"], 10, "depth is clamped: {payload}");
    assert_eq!(
        payload["complete"], true,
        "a freshly indexed tree backs the selection: {payload}"
    );
    assert!(
        payload["fallback_reason"].is_null(),
        "a complete selection has no fallback: {payload}"
    );
    assert_eq!(
        selected_test_keys(&payload),
        vec!["sym:test_b.py#def:test_run"],
        "only the tests of importers of a.py (b.py is depth 1, test_b.py depth 2): {payload}"
    );
    assert_eq!(payload["tests"][0]["path"], "test_b.py", "{payload}");
    assert_eq!(
        payload["tests"][0]["covers"],
        json!(["sym:b.py#def:run"]),
        "the test declares what it covers: {payload}"
    );
}

#[test]
fn code_files_affected_normalizes_windows_separators_and_dedupes() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("pkg/a.py", "def helper():\n    return 1\n"),
        (
            "pkg/b.py",
            "from a import helper\n\n\ndef run():\n    return helper()\n",
        ),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 2, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["pkg\\a.py", "pkg/a.py", "./pkg/a.py"]}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["files"],
        json!(["pkg/a.py"]),
        "backslashes normalized, duplicates dropped, order kept: {payload}"
    );
    assert_eq!(payload["complete"], true, "{payload}");
}

#[test]
fn code_files_affected_includes_the_tests_of_a_changed_test_file() {
    let (_dir, storage) = setup_storage();
    let repo = affected_repo();
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 5, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["test_b.py"]}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["complete"], true, "{payload}");
    assert_eq!(
        selected_test_keys(&payload),
        vec!["sym:test_b.py#def:test_run"],
        "a changed test file selects its own tests: {payload}"
    );
}

#[test]
fn code_files_affected_fails_open_when_the_index_generation_is_stale() {
    let (_dir, storage) = setup_storage();
    let repo = affected_repo();
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 5, "{rep}");

    // Simulate a file record written by an older chunker generation (one
    // predating the `tested_by` edges), keeping every other field: only the
    // generation is stale, the tree on disk still matches.
    let db = embedded(&storage);
    let record = db
        .get("codeidx", "file:a.py")
        .expect("get")
        .expect("file record");
    let mut metadata = record.metadata.clone();
    metadata.insert("chunker_version".into(), SdkValue::String("0".into()));
    let mut legacy = vantadb::sdk::MemoryInput::new("codeidx", "file:a.py", record.payload.clone());
    legacy.metadata = metadata;
    db.put(legacy).expect("put legacy-generation file record");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["a.py"]}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["complete"], false,
        "a generation without tested_by cannot back a subset: {payload}"
    );
    assert!(
        payload["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("chunker generation")),
        "the reason declares the stale generation: {payload}"
    );
}

#[test]
fn code_files_affected_fails_open_for_unindexed_files() {
    let (_dir, storage) = setup_storage();
    let repo = affected_repo();
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 5, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["ghost.py"]}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["complete"], false,
        "an unindexed file makes the selection incomplete: {payload}"
    );
    assert!(
        payload["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("not indexed")),
        "the reason names the unindexed file: {payload}"
    );
    assert!(
        payload["recommendation"]
            .as_str()
            .is_some_and(|r| r.contains("full suite")),
        "fail-open recommends the full suite, never a short safe list: {payload}"
    );
    assert!(selected_test_keys(&payload).is_empty(), "{payload}");
}

#[test]
fn code_files_affected_fails_open_when_the_tree_changed_since_the_index() {
    let (_dir, storage) = setup_storage();
    let repo = affected_repo();
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 5, "{rep}");

    // Edit after indexing: the graph may no longer match the tree.
    std::fs::write(repo.path().join("a.py"), "def helper():\n    return 42\n").expect("edit a.py");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["a.py"]}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["complete"], false,
        "a tree that changed since the index is not a safe basis: {payload}"
    );
    assert!(
        payload["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("changed on disk")),
        "the reason declares the stale tree: {payload}"
    );
}

#[test]
fn code_files_affected_fails_open_when_the_import_walk_is_capped() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("a.py", "def helper():\n    return 1\n"),
        (
            "b.py",
            "from a import helper\n\n\ndef run():\n    return helper()\n",
        ),
        (
            "c.py",
            "from b import run\n\n\ndef top():\n    return run()\n",
        ),
        (
            "test_c.py",
            "from c import top\n\n\ndef test_top():\n    assert top() == 1\n",
        ),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 4, "{rep}");

    let payload = files_payload(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["a.py"], "max_depth": 1}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["complete"], false,
        "a capped walk hides deeper importers: {payload}"
    );
    assert!(
        payload["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("max_depth")),
        "the reason declares the cap: {payload}"
    );
    assert!(
        !selected_test_keys(&payload).contains(&"sym:test_c.py#def:test_top".to_string()),
        "the test beyond the cap is not silently claimed: {payload}"
    );
}

#[test]
fn code_files_affected_rejects_malformed_files_argument() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    for bad in [
        json!({"namespace": "codeidx", "files": []}),
        json!({"namespace": "codeidx", "files": "a.py"}),
        json!({"namespace": "codeidx", "files": [42]}),
    ] {
        match call("code_files", bad.clone(), &storage, &cfg) {
            // Invalid params (JSON-RPC error), never a listing result.
            Err(v) => {
                let err = v["message"].as_str().unwrap_or_default();
                assert!(
                    err.contains("files"),
                    "the invalid-params error names the argument: {bad} → {err}"
                );
            }
            Ok(v) => panic!("a malformed files argument must be rejected: {bad} → {v}"),
        }
    }

    // `max_depth` is validated when the affected mode reads it: no silent default.
    let err = msg(call(
        "code_files",
        json!({"namespace": "codeidx", "files": ["a.py"], "max_depth": "5"}),
        &storage,
        &cfg,
    ));
    assert!(err.contains("max_depth"), "{err}");
}

// ── code_status: declared freshness (R13 / FIND-1031b) ─────────────────────

/// Parse the `code_status` payload out of the tool response text.
fn status_payload(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_status must return JSON: {e}\n{text}"))
}

#[test]
fn code_status_reports_current_freshness_after_index() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("src/lib.rs", SYMBOLS_RS),
        ("scripts/tool.py", "def alpha():\n    return 1\n"),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 2, "{rep}");

    let status = status_payload(call(
        "code_status",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert!(status["metrics"].is_object(), "metrics stay: {status}");

    let freshness = &status["freshness"];
    assert_eq!(freshness["namespace"], "codeidx", "{status}");
    assert_eq!(freshness["verdict"], "current", "{status}");
    assert_eq!(freshness["indexed_files"], 2, "{status}");
    assert_eq!(freshness["stale_files"], 0, "{status}");
    assert_eq!(
        freshness["chunker_version"],
        vantadb_code::CHUNKER_VERSION,
        "every file agrees on the current chunker version: {status}"
    );
    assert!(
        freshness["last_indexed_at_ms"]
            .as_u64()
            .is_some_and(|t| t > 0),
        "the index timestamp is reported: {status}"
    );
}

#[test]
fn code_status_reports_stale_when_chunker_version_differs() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("src/lib.rs", "pub fn a() {}\n")]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 1, "{rep}");

    // Simulate a file record written by an older chunker generation.
    let db = embedded(&storage);
    let mut legacy =
        vantadb::sdk::MemoryInput::new("codeidx", "file:legacy.rs", "legacy.rs (rust)");
    legacy
        .metadata
        .insert("kind".into(), SdkValue::String("file".into()));
    legacy
        .metadata
        .insert("chunker_version".into(), SdkValue::String("0".into()));
    db.put(legacy).expect("put legacy file record");

    let status = status_payload(call(
        "code_status",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    let freshness = &status["freshness"];
    assert_eq!(freshness["verdict"], "stale", "{status}");
    assert_eq!(freshness["indexed_files"], 2, "{status}");
    assert_eq!(
        freshness["stale_files"], 1,
        "exactly the legacy record is stale: {status}"
    );
    let variants = freshness["chunker_version"]
        .as_array()
        .unwrap_or_else(|| panic!("mixed versions must be listed as variants: {status}"));
    assert!(
        variants.iter().any(|v| v == "0"),
        "the legacy version is listed: {status}"
    );
    assert!(
        variants.iter().any(|v| v == vantadb_code::CHUNKER_VERSION),
        "the current version is listed: {status}"
    );
}

#[test]
fn code_status_reports_unknown_freshness_without_namespace_or_when_empty() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    // No namespace: no per-namespace claim to make.
    let bare = status_payload(call("code_status", json!({}), &storage, &cfg));
    assert_eq!(bare["freshness"]["verdict"], "unknown", "{bare}");
    assert!(bare["freshness"]["namespace"].is_null(), "{bare}");

    // Namespace with no file records: unknown, not "current".
    let ghost = status_payload(call(
        "code_status",
        json!({"namespace": "ghost"}),
        &storage,
        &cfg,
    ));
    assert_eq!(ghost["freshness"]["verdict"], "unknown", "{ghost}");
    assert_eq!(ghost["freshness"]["indexed_files"], 0, "{ghost}");
    assert!(
        ghost["freshness"]["last_indexed_at_ms"].is_null(),
        "{ghost}"
    );
    assert!(ghost["freshness"]["chunker_version"].is_null(), "{ghost}");
}

#[test]
fn code_status_reports_disk_staleness_by_stat() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("a.rs", "pub fn a() {}\n"), ("b.rs", "pub fn b() {}\n")]);
    let cfg = full_config();
    index_call("codeidx", repo.path(), json!({}), &storage, &cfg);

    // Fresh right after indexing: every stat matches its stamp.
    let status = status_payload(call(
        "code_status",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    let disk = &status["freshness"]["disk"];
    assert_eq!(disk["stale"], 0, "{status}");
    assert!(disk["hint"].is_null(), "{status}");
    assert_eq!(disk["changed"], json!([]), "{status}");
    assert_eq!(disk["missing"], json!([]), "{status}");
    assert_eq!(disk["unchanged"], 2, "{status}");
    assert_eq!(
        disk["root"],
        json!(repo.path().to_string_lossy()),
        "the root recorded by the index pass is reported: {status}"
    );

    // One file changes on disk: the stat reports it, the store is untouched.
    let before = namespace_snapshot(&storage, "codeidx");
    std::fs::write(
        repo.path().join("a.rs"),
        "pub fn a() {\n    let _ = 1;\n}\n",
    )
    .unwrap();
    let status = status_payload(call(
        "code_status",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    let disk = &status["freshness"]["disk"];
    assert_eq!(disk["stale"], 1, "{status}");
    assert_eq!(disk["changed"], json!(["a.rs"]), "{status}");
    assert_eq!(
        disk["hint"], "stale: 1 files changed, run code_watch sync",
        "{status}"
    );
    assert_eq!(
        namespace_snapshot(&storage, "codeidx"),
        before,
        "code_status must never write the namespace"
    );
}

#[test]
fn code_status_degrades_when_the_indexed_root_is_gone() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[("a.rs", "pub fn a() {}\n")]);
    let cfg = full_config();
    index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    drop(repo); // the indexed tree disappears

    let status = status_payload(call(
        "code_status",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    // The tool still answers: metrics and the chunker verdict are kept.
    assert!(status["metrics"].is_object(), "{status}");
    assert_eq!(status["freshness"]["verdict"], "current", "{status}");
    let disk = &status["freshness"]["disk"];
    assert!(disk["stale"].is_null(), "{status}");
    assert!(disk["hint"].is_null(), "{status}");
    assert!(
        disk["error"]
            .as_str()
            .is_some_and(|error| error.contains("cannot read directory")),
        "the disk check reports why it cannot judge: {status}"
    );
}

// ── code_watch: freshness + incremental sync (MGR-22 §3.4 / FIND-299) ──────

/// Parse the `code_watch` payload out of the tool response text.
fn watch_payload(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_watch must return JSON: {e}\n{text}"))
}

/// `(key, version)` of every record in the namespace: a rewrite bumps the
/// version, so an equal snapshot proves nothing was written.
fn namespace_snapshot(storage: &Arc<StorageEngine>, ns: &str) -> Vec<(String, u64)> {
    let db = embedded(storage);
    let mut records: Vec<(String, u64)> = db
        .list(
            ns,
            vantadb::sdk::MemoryListOptions {
                limit: 100_000,
                include_quarantined: true,
                ..Default::default()
            },
        )
        .unwrap()
        .records
        .iter()
        .map(|r| (r.key.clone(), r.version))
        .collect();
    records.sort();
    records
}

/// `code_watch` args for a repo root, with optional sync.
fn watch_args(ns: &str, root: &std::path::Path, sync: Option<bool>) -> Value {
    let mut args = json!({"namespace": ns, "path": root.to_str().unwrap()});
    if let Some(sync) = sync {
        args["sync"] = json!(sync);
    }
    args
}

#[test]
fn code_watch_is_listed_in_full_profile_only() {
    let full = handle_tools_list(&full_config()).expect("tools/list full");
    let full_names: Vec<&str> = full["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(
        full_names.contains(&"code_watch"),
        "code_watch must be listed in the full profile"
    );

    let agent = handle_tools_list(&agent_config()).expect("tools/list agent");
    let agent_names: Vec<&str> = agent["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(
        !agent_names.contains(&"code_watch"),
        "code_watch must NOT be listed in the agent profile"
    );
}

#[test]
fn code_watch_reports_freshness_without_writing() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("a.rs", "pub fn a() {}\n"),
        ("b.rs", "pub fn b() {}\n"),
        ("c.rs", "pub fn c() {}\n"),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 3, "{rep}");
    let before = namespace_snapshot(&storage, "codeidx");

    // One modified, one new, one deleted.
    std::fs::write(
        repo.path().join("a.rs"),
        "pub fn a() {\n    let _ = 1;\n}\n",
    )
    .unwrap();
    std::fs::write(repo.path().join("d.rs"), "pub fn d() {}\n").unwrap();
    std::fs::remove_file(repo.path().join("c.rs")).unwrap();

    let watch = watch_payload(call(
        "code_watch",
        watch_args("codeidx", repo.path(), None),
        &storage,
        &cfg,
    ));
    assert_eq!(watch["namespace"], "codeidx", "{watch}");
    assert_eq!(watch["changed"], json!(["a.rs", "d.rs"]), "{watch}");
    assert_eq!(watch["unchanged"], 1, "b.rs only: {watch}");
    assert_eq!(watch["missing"], json!(["c.rs"]), "{watch}");
    assert!(
        watch["last_indexed"].as_u64().is_some_and(|t| t > 0),
        "the newest file-record write stamp is reported: {watch}"
    );
    assert_eq!(watch["truncated"], false, "{watch}");

    assert_eq!(
        namespace_snapshot(&storage, "codeidx"),
        before,
        "code_watch without sync must not write the namespace"
    );
}

#[test]
fn code_watch_sync_indexes_only_changed() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("a.rs", "pub fn a() {}\n"),
        ("b.rs", "pub fn b() {}\n"),
        ("c.rs", "pub fn c() {}\n"),
    ]);
    let cfg = full_config();
    index_call("codeidx", repo.path(), json!({}), &storage, &cfg);

    std::fs::write(
        repo.path().join("a.rs"),
        "pub fn a() {\n    let _ = 1;\n}\n",
    )
    .unwrap();
    std::fs::write(
        repo.path().join("c.rs"),
        "pub fn c() {\n    let _ = 2;\n}\n",
    )
    .unwrap();

    let sync = watch_payload(call(
        "code_watch",
        watch_args("codeidx", repo.path(), Some(true)),
        &storage,
        &cfg,
    ));
    assert_eq!(sync["changed_before"], 2, "{sync}");
    assert_eq!(sync["indexed_files"], 2, "only the changed files: {sync}");
    assert_eq!(
        sync["skipped_unchanged"], 1,
        "b.rs is skipped by hash: {sync}"
    );

    // Idempotent: a second sync rewrites nothing.
    let again = watch_payload(call(
        "code_watch",
        watch_args("codeidx", repo.path(), Some(true)),
        &storage,
        &cfg,
    ));
    assert_eq!(again["changed_before"], 0, "{again}");
    assert_eq!(again["indexed_files"], 0, "{again}");
    assert_eq!(again["skipped_unchanged"], 3, "{again}");
}

#[test]
fn code_watch_rejects_unsafe_path_and_non_boolean_sync() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    let err = msg(call(
        "code_watch",
        json!({"namespace": "codeidx", "path": "../.."}),
        &storage,
        &cfg,
    ));
    assert!(err.contains("safe filesystem path"), "{err}");

    let repo = write_repo(&[("a.rs", "pub fn a() {}\n")]);
    let err = msg(call(
        "code_watch",
        json!({"namespace": "codeidx", "path": repo.path().to_str().unwrap(), "sync": "yes"}),
        &storage,
        &cfg,
    ));
    assert!(err.contains("'sync' must be a boolean"), "{err}");
}

// ── code_cycles: SCCs over the imports graph (FIND-1071) ───────────────────
//
// `code_cycles` reads the file-to-file `imports` edges `code_index` writes and
// reports every strongly connected component with 2+ files: files that import
// each other directly or transitively. Read-only and deterministic.

/// Parse the `code_cycles` payload out of the tool response text.
fn cycles_payload(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_cycles must return JSON: {e}\n{text}"))
}

#[test]
fn code_cycles_reports_mutual_imports_as_sccs() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        (
            "a.py",
            "from b import beta\n\n\ndef alpha():\n    return 1\n",
        ),
        (
            "b.py",
            "from a import alpha\n\n\ndef beta():\n    return 2\n",
        ),
        (
            "c.py",
            "from a import alpha\n\n\ndef gamma():\n    return 3\n",
        ),
        ("d.py", "def delta():\n    return 4\n"),
    ]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 4, "{rep}");

    let payload = cycles_payload(call(
        "code_cycles",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["namespace"], "codeidx", "{payload}");
    assert_eq!(payload["files_scanned"], 4, "{payload}");
    assert_eq!(payload["import_edges"], 3, "a→b, b→a and c→a: {payload}");
    assert_eq!(
        payload["cycles"],
        json!([["a.py", "b.py"]]),
        "only the mutual pair is a cycle; c.py imports into it but is not imported back: {payload}"
    );
    assert_eq!(payload["count"], 1, "{payload}");
}

#[test]
fn code_cycles_ignores_a_self_import() {
    // A file importing itself is an SCC of size 1: the tool reports cycles of
    // 2+ files, so it must not appear (a regression counting size-1 SCCs would
    // list every file).
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[(
        "solo.py",
        "from solo import helper\n\n\ndef helper():\n    return 1\n",
    )]);
    let cfg = full_config();
    index_call("codeidx", repo.path(), json!({}), &storage, &cfg);

    let payload = cycles_payload(call(
        "code_cycles",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        payload["cycles"],
        json!([]),
        "a self import is not a 2+ file cycle: {payload}"
    );
    assert_eq!(payload["count"], 0, "{payload}");
}

#[test]
fn code_cycles_reports_each_component_sorted_and_deterministic() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[
        ("x.py", "from z import f_z\n\n\ndef f_x():\n    return 1\n"),
        ("y.py", "from x import f_x\n\n\ndef f_y():\n    return 2\n"),
        ("z.py", "from y import f_y\n\n\ndef f_z():\n    return 3\n"),
        ("m.py", "from n import f_n\n\n\ndef f_m():\n    return 4\n"),
        ("n.py", "from m import f_m\n\n\ndef f_n():\n    return 5\n"),
    ]);
    let cfg = full_config();
    index_call("codeidx", repo.path(), json!({}), &storage, &cfg);

    let payload = cycles_payload(call(
        "code_cycles",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["import_edges"], 5, "one import per file: {payload}");
    assert_eq!(
        payload["cycles"],
        json!([["m.py", "n.py"], ["x.py", "y.py", "z.py"]]),
        "each SCC is one cycle; members and cycles are sorted: {payload}"
    );
    assert_eq!(payload["count"], 2, "{payload}");

    // Same index, same answer: nothing depends on map iteration order.
    let again = cycles_payload(call(
        "code_cycles",
        json!({"namespace": "codeidx"}),
        &storage,
        &cfg,
    ));
    assert_eq!(again, payload, "the answer must be deterministic");
}

#[test]
fn code_cycles_empty_namespace_returns_no_cycles() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    let payload = cycles_payload(call(
        "code_cycles",
        json!({"namespace": "ghost"}),
        &storage,
        &cfg,
    ));
    assert_eq!(payload["namespace"], "ghost", "{payload}");
    assert_eq!(payload["files_scanned"], 0, "{payload}");
    assert_eq!(payload["import_edges"], 0, "{payload}");
    assert_eq!(payload["cycles"], json!([]), "{payload}");
    assert_eq!(payload["count"], 0, "{payload}");
}

#[test]
fn code_cycles_rejects_missing_namespace() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();

    match call("code_cycles", json!({}), &storage, &cfg) {
        Err(v) => {
            let err = v["message"].as_str().unwrap_or_default();
            assert!(
                err.contains("namespace"),
                "the invalid-params error names the argument: {err}"
            );
        }
        Ok(v) => panic!("a missing namespace must be rejected: {v}"),
    }
}

// ── repo-map scene consumption (FIND-1085) ─────────────────────────────────
//
// FIND-1078 projects the `repo-map:summary` record into the L2 scene
// `repo-map` of `scene/<namespace>`. These tests close the CONSUMPTION side:
// an agent navigates scenes through `scene_list`/`scene_query`/`scene_read`,
// so the projected scene must be reachable there, carry its chunker
// freshness and stay inside the injection budget.

/// MGR-22 §3.5: the repo-map belongs to the Aider-class injectable context
/// (~1k tokens). The producer budgets the document; the projection only
/// prepends a fixed header, so the scene must stay in the same class.
const REPO_MAP_BUDGET_TOKENS: usize = 1000;
/// Generous ceiling of the fixed header the projection prepends to the
/// document (namespace, generation, counts, root, record key).
const SCENE_HEADER_TOKENS: usize = 128;

/// Parse a `tools/call` payload as JSON with a task-specific failure message.
fn scene_payload(res: Result<Value, Value>, what: &str) -> Value {
    let text = msg(res);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{what} must return JSON: {e}\n{text}"))
}

/// Index the fixture repo into `ns`, project its repo-map record into the
/// `repo-map` scene, and return the projection report.
fn project_repo_map_scene(ns: &str, storage: &Arc<StorageEngine>, cfg: &McpConfig) -> Value {
    let repo = write_repo(&[
        (
            "src/lib.rs",
            "pub fn alpha() {}\npub fn beta() { alpha(); }\n",
        ),
        ("src/deep/mod.rs", "pub struct Deep;\n"),
    ]);
    index_call(ns, repo.path(), json!({}), storage, cfg);
    scene_payload(
        call(
            "code_repo_map_scene",
            json!({"namespace": ns}),
            storage,
            cfg,
        ),
        "code_repo_map_scene",
    )
}

#[test]
fn repo_map_scene_is_listed_and_queryable_with_chunker_freshness() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();
    let projection = project_repo_map_scene("code", &storage, &cfg);
    assert_eq!(
        projection["projection"]["action"], "created",
        "{projection}"
    );
    assert_eq!(projection["projection"]["stale"], false, "{projection}");
    let generation = format!("chunker v{}", vantadb_code::CHUNKER_VERSION);

    // scene_list: the scene index of the namespace exposes the projected scene.
    let listed = scene_payload(
        call("scene_list", json!({"session_key": "code"}), &storage, &cfg),
        "scene_list",
    );
    let scenes = listed["scenes"]
        .as_array()
        .unwrap_or_else(|| panic!("scene_list returns scenes[]: {listed}"));
    let entry = scenes
        .iter()
        .find(|scene| scene["filename"] == "repo-map")
        .unwrap_or_else(|| panic!("scene_list must expose the projected repo-map scene: {listed}"));
    let summary = entry["summary"].as_str().unwrap_or_default();
    assert!(
        summary.contains(&generation),
        "the chunker freshness travels in the summary: {summary}"
    );
    assert!(summary.contains("repo-map of code"), "{summary}");
    let files = projection["projection"]["files"]
        .as_u64()
        .expect("the projection reports the covered file count");
    assert!(
        summary.contains(&format!("{files} files")),
        "the summary declares the file count: {summary}"
    );
    assert!(
        !summary.contains("stale"),
        "a fresh projection must not be labelled stale: {summary}"
    );
    assert!(
        entry["updated"].as_str().is_some_and(|t| !t.is_empty()),
        "the index entry carries the META contract: {entry}"
    );

    // scene_query: keyword navigation returns the same scene, scored.
    let queried = scene_payload(
        call(
            "scene_query",
            json!({"session_key": "code", "keyword": "repo-map chunker"}),
            &storage,
            &cfg,
        ),
        "scene_query",
    );
    let hits = queried["hits"]
        .as_array()
        .unwrap_or_else(|| panic!("scene_query returns hits[]: {queried}"));
    let hit = hits
        .iter()
        .find(|hit| hit["scene_name"] == "repo-map")
        .unwrap_or_else(|| {
            panic!("scene_query must return the projected scene for 'repo-map chunker': {queried}")
        });
    assert!(
        hit["score"].as_u64().is_some_and(|score| score > 0),
        "term overlap must score the hit: {hit}"
    );
    assert_eq!(
        hit["summary"], entry["summary"],
        "list and query agree on the summary"
    );
}

#[test]
fn repo_map_scene_read_returns_the_budgeted_document_under_a_freshness_header() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();
    let projection = project_repo_map_scene("code", &storage, &cfg);
    let current = vantadb_code::CHUNKER_VERSION;

    let read = scene_payload(
        call(
            "scene_read",
            json!({"session_key": "code", "scene_name": "repo-map"}),
            &storage,
            &cfg,
        ),
        "scene_read",
    );
    let content = read["scene"]["content"].as_str().unwrap_or_default();
    assert!(
        content.contains(&format!(
            "generation: chunker v{current} · current v{current} · fresh"
        )),
        "the header declares the generation and freshness: {content}"
    );
    assert!(
        content.contains("stack: rust"),
        "the document is embedded: {content}"
    );

    // The document is the record's payload verbatim under a fixed header: the
    // scene never re-formats or duplicates the map.
    let (header, document) = content
        .split_once("---\n")
        .unwrap_or_else(|| panic!("the scene has a header separator: {content}"));
    let record = embedded(&storage)
        .get("code/repo-map", "repo-map:summary")
        .unwrap()
        .unwrap();
    assert_eq!(document, record.payload, "document embedded verbatim");
    assert!(
        header.contains("record: code/repo-map::repo-map:summary"),
        "the header names its source record: {header}"
    );

    // Budget: the document keeps the Aider class and the scene adds only the
    // fixed header on top.
    let document_tokens = document.chars().count().div_ceil(4);
    let scene_tokens = content.chars().count().div_ceil(4);
    assert_eq!(
        document_tokens as u64,
        projection["projection"]["token_estimate"]
            .as_u64()
            .expect("the projection reports its token estimate"),
        "the reported size is the embedded document's size"
    );
    assert!(
        document_tokens <= REPO_MAP_BUDGET_TOKENS,
        "the injected document stays in the Aider class (MGR-22 §3.5): {document_tokens} tokens"
    );
    assert!(
        scene_tokens <= document_tokens + SCENE_HEADER_TOKENS,
        "the scene is the document plus a fixed header: {scene_tokens} vs {document_tokens} + {SCENE_HEADER_TOKENS}"
    );
}

// ── code_implementations: inheritance relations (FIND-1098) ────────────────

/// Parse the `code_implementations` payload out of the tool response text.
fn implementations_payload(res: Result<Value, Value>) -> Value {
    let text = msg(res);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("code_implementations must return JSON: {e}\n{text}"))
}

fn inheritance_ids(payload: &Value, field: &str) -> Vec<String> {
    payload[field]
        .as_array()
        .unwrap_or_else(|| panic!("{field} must be an array: {payload}"))
        .iter()
        .filter_map(|record| record["id"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn code_implementations_reports_implements_extends_and_reverse() {
    let (_dir, storage) = setup_storage();
    let repo = write_repo(&[(
        "a.rs",
        "pub trait Greet {}\npub trait Friendly: Greet {}\npub struct Foo;\nimpl Greet for Foo {}\nimpl Friendly for Foo {}\n",
    )]);
    let cfg = full_config();
    let rep = index_call("codeidx", repo.path(), json!({}), &storage, &cfg);
    assert_eq!(rep["indexed_files"], 1, "{rep}");

    let db = embedded(&storage);
    let id_of = |key: &str| {
        db.get("codeidx", key)
            .expect("get symbol")
            .unwrap_or_else(|| panic!("{key} must be indexed"))
            .node_id
            .to_string()
    };
    let (foo, greet, friendly) = (
        id_of("sym:a.rs#struct:Foo"),
        id_of("sym:a.rs#trait:Greet"),
        id_of("sym:a.rs#trait:Friendly"),
    );

    // Forward from the derived type: two implements, no extends.
    let payload = implementations_payload(call(
        "code_implementations",
        json!({"node_id": foo}),
        &storage,
        &cfg,
    ));
    let mut got = inheritance_ids(&payload, "implements");
    got.sort();
    let mut want = vec![greet.clone(), friendly.clone()];
    want.sort();
    assert_eq!(got, want, "Foo implements both traits: {payload}");
    assert_eq!(inheritance_ids(&payload, "extends"), Vec::<String>::new());

    // Reverse from the base trait: Foo implements it, Friendly extends it.
    let payload = implementations_payload(call(
        "code_implementations",
        json!({"node_id": greet}),
        &storage,
        &cfg,
    ));
    assert_eq!(
        inheritance_ids(&payload, "implementers"),
        vec![foo.clone()],
        "Foo is Greet's implementer: {payload}"
    );
    assert_eq!(
        inheritance_ids(&payload, "subclasses"),
        vec![friendly],
        "Friendly extends Greet (super-trait): {payload}"
    );
}

#[test]
fn code_implementations_missing_node_is_a_domain_error() {
    let (_dir, storage) = setup_storage();
    let cfg = full_config();
    let text = msg(call(
        "code_implementations",
        json!({"node_id": "999999999999999999999999999"}),
        &storage,
        &cfg,
    ));
    assert!(
        text.contains("Node not found"),
        "a missing node must say so, never an empty payload: {text}"
    );
}
