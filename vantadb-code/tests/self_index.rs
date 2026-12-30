//! Self-index integration proof: VantaDB indexes VantaDB's own Rust core, and
//! the result is checked for structural correctness and spot-checked for
//! exactness against known source files.
//!
//! Run with:
//!
//! ```text
//! cargo test -p vantadb-code --test self_index -- --nocapture
//! ```
//!
//! # Walk root: `src`, not `src/sdk`
//!
//! The brief asked for `{CARGO_MANIFEST_DIR}/../src/sdk`, but two of its own
//! requirements are unreachable from there, and both are kept instead of
//! relaxed:
//!
//! - `indexed_files > 100`: `src/sdk` holds 57 `.rs` files; `src` holds 294.
//! - the `src/config.rs` spot-check (`Config` struct, `SyncMode` enum):
//!   `config.rs` is a sibling of `sdk/`, not inside it.
//!
//! Widening the root to `src` keeps every assertion intact and is still a real
//! subset of the repo: all Rust, all UTF-8, largest file 277 KB (< the 512 KB
//! per-file cap), so `files_skipped == 0` is a meaningful assertion, not a
//! vacuous one.
//!
//! # Test shape
//!
//! One test, not several: the index pass is the expensive fixture and the
//! checks share it. Each phase has its own assertion block with a message that
//! names the invariant, so a failure still reads as a specification.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use vantadb::config::Config;
use vantadb::sdk::{Embedded, MemoryListOptions, MemoryRecord, Value};
use vantadb_code::{index_repo, MAX_MAX_FILES};

/// Root of the indexed tree: the crate's sibling `src` directory, canonicalized
/// so `strip_prefix` in the indexer sees the exact walked path.
fn repo_src_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../src")).expect("canonicalize the repo src tree")
}

/// Every record of `namespace`, paginated to exhaustion.
fn all_records(embedded: &Embedded, namespace: &str) -> Vec<MemoryRecord> {
    let mut records = Vec::new();
    let mut cursor = None;
    loop {
        let page = embedded
            .list(
                namespace,
                MemoryListOptions {
                    limit: 500,
                    cursor,
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .expect("list namespace records");
        records.extend(page.records);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return records;
        }
    }
}

fn meta_str(record: &MemoryRecord, key: &str) -> Option<String> {
    match record.metadata.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    }
}

fn meta_strings(record: &MemoryRecord, key: &str) -> Vec<String> {
    match record.metadata.get(key) {
        Some(Value::ListString(values)) => values.clone(),
        _ => Vec::new(),
    }
}

fn meta_int(record: &MemoryRecord, key: &str) -> Option<i64> {
    match record.metadata.get(key) {
        Some(Value::Int(value)) => Some(*value),
        _ => None,
    }
}

/// Symbol name encoded in a `sym:{rel}#{kind}:{name}` key, without the `~N`
/// duplicate suffix.
fn symbol_name(key: &str) -> &str {
    let (_, rest) = key.rsplit_once('#').expect("symbol key has a kind");
    let (_, name) = rest.split_once(':').expect("symbol key has a name");
    name.split('~').next().unwrap_or(name)
}

/// Whether a symbol record for `name` exists under the repo-relative `path`.
fn has_symbol(symbols: &[&MemoryRecord], path: &str, name: &str) -> bool {
    symbols.iter().any(|record| {
        meta_str(record, "path").as_deref() == Some(path) && symbol_name(&record.key) == name
    })
}

#[test]
fn self_index_end_to_end() {
    let root = repo_src_root();
    let embedded = Embedded::open_with_config(Config::in_memory()).expect("open in-memory db");

    // ── 1. Index the real subset ─────────────────────────────────────────────
    let started = Instant::now();
    let first = index_repo(&embedded, "self", &root, MAX_MAX_FILES).expect("first index pass");
    let elapsed = started.elapsed();
    println!("IndexReport (first pass): {first:#?}");
    println!("elapsed: {elapsed:?}");

    assert_eq!(first.namespace, "self");
    assert_eq!(first.root, root.to_string_lossy());
    assert!(
        first.indexed_files > 100,
        "expected > 100 indexed files, got {}",
        first.indexed_files
    );
    assert!(
        first.symbols_indexed > 1000,
        "expected > 1000 indexed symbols, got {}",
        first.symbols_indexed
    );
    assert_eq!(
        first.files_skipped, 0,
        "every .rs file under src is UTF-8 and under the 512 KB cap: {first:?}"
    );
    assert!(!first.truncated, "MAX_MAX_FILES covers the tree: {first:?}");
    assert_eq!(first.stale_symbols_removed, 0);
    assert_eq!(first.orphans_removed, 0);

    // ── 2. Manifest ↔ reality ───────────────────────────────────────────────
    let records = all_records(&embedded, "self");
    let mut files: Vec<&MemoryRecord> = Vec::new();
    let mut symbols: Vec<&MemoryRecord> = Vec::new();
    for record in &records {
        if record.key.starts_with("file:") {
            files.push(record);
        } else if record.key.starts_with("sym:") {
            symbols.push(record);
        } else {
            panic!("unexpected record kind in index namespace: {}", record.key);
        }
    }
    assert_eq!(
        files.len(),
        first.indexed_files,
        "one file manifest per indexed file"
    );
    assert_eq!(
        symbols.len(),
        first.symbols_indexed,
        "one symbol record per counted symbol"
    );

    let symbol_keys: HashSet<&str> = symbols.iter().map(|record| record.key.as_str()).collect();
    let record_by_key: HashMap<&str, &MemoryRecord> = records
        .iter()
        .map(|record| (record.key.as_str(), record))
        .collect();

    for file in &files {
        let manifest = meta_strings(file, "symbols");
        let declared = meta_int(file, "symbol_count").expect("symbol_count metadata");
        assert_eq!(
            manifest.len() as i64,
            declared,
            "manifest length must equal symbol_count for {}",
            file.key
        );
        for key in &manifest {
            assert!(
                symbol_keys.contains(key.as_str()),
                "manifest of {} claims {key}, which has no record",
                file.key
            );
        }
    }

    for symbol in &symbols {
        let path = meta_str(symbol, "path").expect("symbol path metadata");
        let start = meta_int(symbol, "line_start").expect("line_start metadata");
        let end = meta_int(symbol, "line_end").expect("line_end metadata");
        assert!(start >= 1, "line_start is 1-based for {}", symbol.key);
        assert!(
            start <= end,
            "line_start <= line_end for {}: {start}..{end}",
            symbol.key
        );
        let file_key = meta_str(symbol, "file_key").expect("file_key metadata");
        assert!(
            symbol.derived_from.contains(&file_key),
            "{} must be derived from its file record {file_key}, got {:?}",
            symbol.key,
            symbol.derived_from
        );
        let file = record_by_key
            .get(file_key.as_str())
            .unwrap_or_else(|| panic!("{} names a missing file record {file_key}", symbol.key));
        assert_eq!(
            meta_str(file, "path").as_deref(),
            Some(path.as_str()),
            "{} and {} must agree on the path",
            symbol.key,
            file.key
        );
        assert!(
            meta_strings(file, "symbols").contains(&symbol.key),
            "{} is not listed in the manifest of {}",
            symbol.key,
            file.key
        );
    }

    // ── 3. Edges: defines for every manifest entry, imports > 0 ─────────────
    let key_by_id: HashMap<u128, &str> = records
        .iter()
        .map(|record| (record.node_id, record.key.as_str()))
        .collect();
    let mut defines_checked = 0usize;
    let mut imports_edges = 0usize;
    for file in &files {
        let node = embedded
            .get_node(file.node_id)
            .expect("read file node")
            .expect("file node exists");
        let defines: HashSet<u128> = node
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == "defines")
            .map(|edge| edge.target)
            .collect();
        imports_edges += node
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == "imports")
            .count();
        for key in meta_strings(file, "symbols") {
            let symbol = record_by_key
                .get(key.as_str())
                .unwrap_or_else(|| panic!("manifest symbol {key} has no record"));
            assert!(
                defines.contains(&symbol.node_id),
                "no defines edge {} -> {key}",
                file.key
            );
            defines_checked += 1;
        }
    }
    assert_eq!(
        defines_checked,
        symbols.len(),
        "every symbol has a defines edge"
    );
    assert!(
        imports_edges > 0,
        "the src tree is full of `use`/`mod` declarations: expected imports edges"
    );
    // Every edge target is a live record: no dangling halves.
    for file in &files {
        let node = embedded.get_node(file.node_id).unwrap().unwrap();
        for edge in &node.edges {
            assert!(
                key_by_id.contains_key(&edge.target),
                "{} has an edge to a missing node {}",
                file.key,
                edge.target
            );
        }
    }

    // ── 4. Exactness spot-checks on known files ────────────────────────────
    // Method names are `Type::method` per the tree-sitter chunker (impl/trait
    // containers prefix their functions). The brief expected `Embedded::search`
    // in `sdk/api/memory.rs`; the real definition is `src/sdk/search/mod.rs:80`
    // (`pub fn search`), so the expected file is the one that actually defines
    // it. The name is not relaxed: `Embedded::search` is still required.
    assert!(
        has_symbol(&symbols, "sdk/api/memory.rs", "Embedded::put"),
        "sdk/api/memory.rs must define Embedded::put"
    );
    assert!(
        has_symbol(&symbols, "sdk/search/mod.rs", "Embedded::search"),
        "sdk/search/mod.rs must define Embedded::search"
    );
    assert!(
        has_symbol(&symbols, "config.rs", "Config"),
        "config.rs must define Config"
    );
    assert!(
        has_symbol(&symbols, "config.rs", "SyncMode"),
        "config.rs must define SyncMode"
    );

    // No symbol may come from a comment-only line. Doc comments ARE attached
    // to the symbol they document (by design), so a `//` line_start is
    // legitimate only when the span continues into real code; a span made of
    // comments only would be a phantom symbol.
    let mut sources: HashMap<String, Vec<String>> = HashMap::new();
    for symbol in &symbols {
        let path = meta_str(symbol, "path").expect("symbol path metadata");
        sources.entry(path.clone()).or_insert_with(|| {
            let text = std::fs::read_to_string(root.join(&path))
                .unwrap_or_else(|e| panic!("read indexed source {path}: {e}"));
            text.lines().map(str::to_string).collect()
        });
    }
    let mut code_starts = 0usize;
    let mut doc_attached = 0usize;
    for symbol in &symbols {
        let path = meta_str(symbol, "path").expect("symbol path metadata");
        let lines = &sources[&path];
        let start = meta_int(symbol, "line_start").expect("line_start metadata") as usize;
        let end = meta_int(symbol, "line_end").expect("line_end metadata") as usize;
        assert!(
            end <= lines.len(),
            "{} spans past the end of {path} ({end} > {})",
            symbol.key,
            lines.len()
        );
        if lines[start - 1].trim_start().starts_with("//") {
            let has_code = lines[start - 1..end].iter().any(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty() && !trimmed.starts_with("//")
            });
            assert!(
                has_code,
                "{} starts on a comment and its span is comments only",
                symbol.key
            );
            doc_attached += 1;
        } else {
            code_starts += 1;
        }
    }
    assert!(code_starts > 0, "the check must not be vacuous");
    println!("comment-line check: {code_starts} code starts, {doc_attached} doc-attached");

    // ── 5. Idempotence: a second pass changes nothing ───────────────────────
    let reindex_started = Instant::now();
    let second = index_repo(&embedded, "self", &root, MAX_MAX_FILES).expect("second index pass");
    println!("IndexReport (second pass): {second:#?}");
    println!("reindex elapsed: {:?}", reindex_started.elapsed());
    assert_eq!(second.indexed_files, 0, "nothing changed: {second:?}");
    assert_eq!(
        second.skipped_unchanged, first.indexed_files,
        "every file of the first pass must be skipped as unchanged: {second:?}"
    );
    assert_eq!(second.symbols_indexed, 0);
    assert_eq!(second.files_skipped, 0);
    assert_eq!(second.stale_symbols_removed, 0);
    assert_eq!(second.orphans_removed, 0);

    // ── 6. Repo-map: written as a projection, inside its budget ─────────────
    // `repo_map` is a private module; the document is read through the record
    // `index_repo` persists under `{namespace}/repo-map`.
    let repo_map = embedded
        .get("self/repo-map", "repo-map:summary")
        .expect("read repo-map record")
        .expect("the index pass must persist a repo-map");
    println!("repo-map:\n{}", repo_map.payload);
    assert_eq!(meta_str(&repo_map, "kind").as_deref(), Some("repo_map"));
    assert_eq!(
        meta_str(&repo_map, "source_namespace").as_deref(),
        Some("self")
    );
    assert_eq!(meta_int(&repo_map, "files"), Some(files.len() as i64));
    let tokens = meta_int(&repo_map, "token_estimate").expect("token_estimate metadata");
    let chars = repo_map.payload.chars().count();
    assert!(
        tokens <= 1000,
        "repo-map must respect the 1k-token budget, got {tokens}"
    );
    assert_eq!(
        tokens as usize,
        chars.div_ceil(4),
        "token_estimate must be ceil(chars / 4)"
    );
    assert!(
        chars <= 4 * 1000,
        "the document itself must fit the char budget, got {chars} chars"
    );
    assert!(repo_map.payload.starts_with("repo-map: "));
    assert!(repo_map.payload.contains("stack: rust"));
    assert!(repo_map.payload.contains("files by rank:"));

    println!(
        "NUMEROS: indexed_files={} symbols_indexed={} imports_edges={} elapsed_ms={} reindex_skipped={}",
        first.indexed_files,
        first.symbols_indexed,
        imports_edges,
        elapsed.as_millis(),
        second.skipped_unchanged
    );
}
