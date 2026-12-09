//! `code_index` — MGR-22 slice v0 (MEMG-09): symbol chunker + file-per-node
//! indexing into a memory namespace.
//!
//! Scans a Rust source tree, chunks by symbol (free functions, methods inside
//! `impl`/`trait` blocks, structs, enums, unions, modules, constants, statics,
//! type aliases — a `trait` declaration itself surfaces through its methods,
//! not as a container symbol), and writes **file-per-node** memory records plus
//! `defines` edges (file → symbol) into the target namespace, so the existing
//! read-only `code_*` tools (`code_search`, `code_explore`, `code_callers`,
//! `code_callees`, `code_impact`) can search and traverse the result.
//!
//! Keys are deterministic (`file:{rel}` / `sym:{rel}#{kind}:{name}`), so a
//! re-index maps every record to the same node id; the file record carries a
//! content hash (FNV-1a) in its metadata and unchanged files are skipped
//! entirely. A changed file reconciles its manifest: symbols no longer present
//! have their `defines` edge removed and their record deleted (no search
//! ghosts, no duplicate edges).
//!
//! Symbols come from the tree-sitter chunker (`chunker.rs`: Rust, Python,
//! TypeScript/TSX with exact spans); the line scanners below stay as the
//! fallback for languages without a grammar and for sources that do not parse.
//! `code_watch` ([`watch_repo`]/[`watch_repo_sync`], `watch.rs`) is the
//! on-demand freshness/sync half of the watcher contract: no daemon lives in
//! the MCP server (stdio, spec §4 decision 4) — host hooks call it. The
//! repo-map scene is still specified in `docs/dev/research/mgr-22-repo-map.md`
//! and tracked by FIND-299.
//!
//! Cross-symbol `references` edges are the heuristic fallback for what static
//! resolution cannot reach (dynamic dispatch, macros): a symbol's text is
//! tokenized into identifiers and each token is looked up in a namespace-wide
//! name index that holds **names and ids only**, never the text of every
//! symbol. Each edge carries [`REFERENCE_CONFIDENCE`] as its weight — the
//! confidence of the heuristic, **not** a calibrated probability: `1.0` is
//! reserved for a resolved call. A file owns its outgoing edges: they are
//! dropped and rebuilt on every re-index, so a vanished call leaves no ghost
//! and no pair is ever duplicated (FIND-1026, FIND-1029).

mod chunker;
mod watch;

pub use watch::{watch_repo, watch_repo_sync, WatchReport, WatchSyncReport};

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use vantadb::sdk::Value as SdkValue;
use vantadb::sdk::{
    ConfidenceClass, Embedded, FilterOp, MemoryFilterItem, MemoryInput, MemoryListOptions,
    MemoryRecord,
};

/// Errors from the indexing pipeline.
#[derive(Debug)]
pub enum IndexError {
    /// The root path cannot be read or is invalid.
    Path(String),
    /// An engine operation failed.
    Engine(vantadb::error::Error),
}

impl std::fmt::Display for IndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IndexError::Path(msg) => write!(f, "{msg}"),
            IndexError::Engine(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for IndexError {}

impl From<vantadb::error::Error> for IndexError {
    fn from(e: vantadb::error::Error) -> Self {
        IndexError::Engine(e)
    }
}

/// Outcome of one indexing pass.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct IndexReport {
    /// Namespace written to.
    pub namespace: String,
    /// Root directory scanned.
    pub root: String,
    /// Files (re)indexed this pass.
    pub indexed_files: usize,
    /// Files skipped because their content hash did not change.
    pub skipped_unchanged: usize,
    /// Symbol records written this pass.
    pub symbols_indexed: usize,
    /// Stale symbol records removed by the manifest reconcile.
    pub stale_symbols_removed: usize,
    /// Orphaned `file:` records (and their symbols) removed because their path
    /// left the walked tree (rename/delete). Always 0 when the walk was
    /// truncated: unvisited files are not orphans.
    pub orphans_removed: usize,
    /// Files skipped (too large, unreadable, non-UTF-8).
    pub files_skipped: usize,
    /// The walk hit `max_files` and stopped early.
    pub truncated: bool,
    /// At least one file exceeded the per-file symbol cap.
    pub symbols_truncated: bool,
}

/// Default walk cap for `max_files`.
pub const DEFAULT_MAX_FILES: usize = 200;
/// Hard cap for `max_files` — keeps a runaway walk bounded.
pub const MAX_MAX_FILES: usize = 2000;
/// Files larger than this are skipped (counted in `files_skipped`).
const MAX_FILE_BYTES: u64 = 512 * 1024;
/// Cap of symbols extracted per file (rest counted down by omission).
const MAX_SYMBOLS_PER_FILE: usize = 300;
/// Cap of source characters stored as a symbol payload (and of the text the
/// reference heuristic matches, so matching never processes more than was
/// stored).
const MAX_SYMBOL_PAYLOAD_CHARS: usize = 4000;
/// Cap of symbol signatures listed in the file-record payload.
const MAX_SYMBOL_NAMES_IN_FILE_PAYLOAD: usize = 50;
/// Directories never walked (build outputs, VCS, package stores).
const DENY_DIRS: [&str; 7] = [
    "target",
    "node_modules",
    ".git",
    "dist",
    "build",
    ".next",
    "__pycache__",
];
/// Key prefix of a file record.
const KEY_FILE_PREFIX: &str = "file:";
/// Key prefix of a symbol record.
const KEY_SYMBOL_PREFIX: &str = "sym:";
/// Version of the symbol chunker and key scheme. Bump it whenever extraction
/// changes shape (new language, tree-sitter, renamed symbol kinds): the file
/// content hash binds it, so every file is re-indexed even when its content did
/// not change (FIND-1028). `3`: `references` edges became file-owned and
/// confidence-weighted, so a full re-index rebuilds the ones written by the old
/// O(S²) pass.
pub const CHUNKER_VERSION: &str = "3";
/// Edge label between a file record and its symbols.
const EDGE_DEFINES: &str = "defines";
/// Edge label between referencing symbols.
const EDGE_REFERENCES: &str = "references";
/// Weight of a heuristic `references` edge: the confidence of an identifier
/// match, NOT a calibrated probability. `1.0` would claim a resolved call,
/// which only a real `calls` pass (tree-sitter) may declare.
const REFERENCE_CONFIDENCE: f32 = 0.5;
/// Bare symbol name → node ids, for the whole namespace (names and ids only:
/// payload text never enters this index).
type SymbolNameIndex = HashMap<String, Vec<u128>>;

// ── Indexing ────────────────────────────────────────────────────────────────

/// Walk `root`, extract symbols per file, and upsert records + `defines` edges.
/// Unchanged files (same content hash) are skipped; changed files reconcile
/// their stale symbols before the rewrite.
pub fn index_repo(
    embedded: &Embedded,
    namespace: &str,
    root: &Path,
    max_files: usize,
) -> Result<IndexReport, IndexError> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut truncated = false;
    if let Err(e) = std::fs::read_dir(root) {
        return Err(IndexError::Path(format!(
            "cannot read directory {root:?}: {e}"
        )));
    }
    collect_source_files(root, &mut files, &mut truncated, max_files);
    // Every walked path, including files later skipped (too large, unreadable):
    // the orphan sweep must never delete a record of a file that still exists.
    let walked: HashSet<String> = files.iter().map(|abs| rel_path(root, abs)).collect();

    // Orphan sweep first: it only needs the manifest records and the walked
    // set, and running it before the name index keeps swept symbols out of the
    // reference pass (no edge is ever aimed at a record this pass deletes).
    // Only when the walk was complete: with `max_files` truncation the
    // unwalked files are not orphans and deleting them would be data loss
    // (FIND-1027).
    let orphans_removed = if truncated {
        0
    } else {
        sweep_orphans(embedded, namespace, &walked)?
    };

    // Namespace-wide `bare name → ids` index: the reference heuristic matches
    // against every live symbol, unchanged files included (FIND-1026), and
    // holds no payload text (FIND-1029).
    let mut symbol_names = load_symbol_name_index(embedded, namespace)?;
    // Keys of the symbols (re)written this pass. Their text is matched in the
    // reference pass, once every file is indexed: a symbol may reference one
    // declared in a file indexed later in the same pass.
    let mut pending_references: Vec<String> = Vec::new();

    let mut indexed_files = 0usize;
    let mut skipped_unchanged = 0usize;
    let mut files_skipped = 0usize;
    let mut symbols_indexed = 0usize;
    let mut stale_symbols_removed = 0usize;
    let mut symbols_truncated = false;

    for abs in &files {
        let rel = rel_path(root, abs);
        let meta = match std::fs::metadata(abs) {
            Ok(meta) => meta,
            Err(_) => {
                files_skipped += 1;
                continue;
            }
        };
        if meta.len() > MAX_FILE_BYTES {
            files_skipped += 1;
            continue;
        }
        let Ok(source) = std::fs::read_to_string(abs) else {
            files_skipped += 1; // non-UTF-8 or unreadable
            continue;
        };

        let file_key = format!("{KEY_FILE_PREFIX}{rel}");
        let hash = content_hash(&source);
        let existing = embedded
            .get(namespace, &file_key)
            .map_err(IndexError::Engine)?;
        if let Some(record) = &existing {
            if metadata_str(&record.metadata, "hash").as_deref() == Some(hash.as_str()) {
                skipped_unchanged += 1;
                continue;
            }
        }

        let lang = detect_language(abs);
        let mut symbols = extract_symbols_for_lang(&source, lang);
        if symbols.len() > MAX_SYMBOLS_PER_FILE {
            symbols_truncated = true;
            symbols.truncate(MAX_SYMBOLS_PER_FILE);
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        let keyed: Vec<(String, SymbolChunk)> = symbols
            .iter()
            .map(|sym| (symbol_key(&rel, sym, &mut seen), sym.clone()))
            .collect();
        let new_keys: HashSet<&str> = keyed.iter().map(|(k, _)| k.as_str()).collect();
        let old_keys: Vec<String> = existing
            .as_ref()
            .map(|r| metadata_strings(&r.metadata, "symbols"))
            .unwrap_or_default();

        // Reconcile: symbols present before but gone now lose their edge and
        // their record (deterministic keys make the old node id reusable only
        // for keys that survive). A stale symbol also drops its outgoing
        // `references` edges before the delete: a vanished definition must not
        // leave half an edge pointing at nothing (FIND-1026).
        if let Some(record) = &existing {
            for old_key in &old_keys {
                let Some(old) = embedded.get(namespace, old_key)? else {
                    continue;
                };
                if new_keys.contains(old_key.as_str()) {
                    continue;
                }
                remove_outgoing_references(embedded, old.node_id)?;
                let _ = embedded.remove_edge(record.node_id, old.node_id, EDGE_DEFINES);
                let _ = embedded.delete(namespace, old_key);
                stale_symbols_removed += 1;
                forget_symbol_id(&mut symbol_names, old_key, old.node_id);
            }
        }

        // File record (manifest: hash + symbol keys). The file record and all
        // of its symbols are staged into ONE `put_batch`: the batch is atomic
        // (all-or-nothing), so a rejected symbol write can never leave the
        // manifest claiming the file is complete (FIND-1025). It also costs one
        // WAL frame per file instead of one per record.
        let mut file_input = MemoryInput::new(
            namespace,
            file_key.clone(),
            file_payload(&rel, &keyed, lang),
        );
        file_input
            .metadata
            .insert("kind".into(), SdkValue::String("file".into()));
        file_input
            .metadata
            .insert("path".into(), SdkValue::String(rel.clone()));
        file_input
            .metadata
            .insert("language".into(), SdkValue::String(lang.into()));
        file_input
            .metadata
            .insert("hash".into(), SdkValue::String(hash));
        // Declared, not only hashed: the freshness report of `code_status`
        // compares this against the running CHUNKER_VERSION to tell a current
        // index from one built by an older extractor (FIND-1031b).
        file_input.metadata.insert(
            "chunker_version".into(),
            SdkValue::String(CHUNKER_VERSION.into()),
        );
        file_input
            .metadata
            .insert("symbol_count".into(), SdkValue::Int(keyed.len() as i64));
        file_input.metadata.insert(
            "symbols".into(),
            SdkValue::ListString(keyed.iter().map(|(k, _)| k.clone()).collect()),
        );

        let mut inputs: Vec<MemoryInput> = Vec::with_capacity(keyed.len() + 1);
        inputs.push(file_input);
        for (key, sym) in &keyed {
            let mut input = MemoryInput::new(namespace, key.clone(), sym_payload(&sym.text));
            // The symbol is computed from its file record (ADR-046 §D2):
            // derived, with the file key as its only parent. The engine
            // rejects a derived write without a parent (V1), so this is
            // declared provenance, not a decoration (FIND-1031a).
            input.confidence_class = Some(ConfidenceClass::Derived);
            input.derived_from = Some(vec![file_key.clone()]);
            input
                .metadata
                .insert("kind".into(), SdkValue::String("symbol".into()));
            input
                .metadata
                .insert("symbol_kind".into(), SdkValue::String(sym.kind.into()));
            input
                .metadata
                .insert("path".into(), SdkValue::String(rel.clone()));
            input
                .metadata
                .insert("line_start".into(), SdkValue::Int(sym.line_start as i64));
            input
                .metadata
                .insert("line_end".into(), SdkValue::Int(sym.line_end as i64));
            input
                .metadata
                .insert("file_key".into(), SdkValue::String(file_key.clone()));
            inputs.push(input);
        }
        let records = embedded.put_batch(inputs).map_err(IndexError::Engine)?;
        // `put_batch` returns one record per input, in input order: index 0 is
        // the file manifest, the rest are its symbols.
        let file_record = &records[0];

        // A file owns its outgoing `references` edges: the previous generation
        // is dropped here, AFTER the atomic batch (a failed write keeps them
        // intact), and rebuilt in the reference pass. This is the
        // no-duplicate guarantee — `add_edge` does not deduplicate on its own
        // (FIND-1026).
        for record in records.iter().skip(1) {
            remove_outgoing_references(embedded, record.node_id)?;
        }

        // `defines` edges (only for keys that are new, so a surviving edge from
        // the previous generation is not duplicated).
        let old_key_set: HashSet<&str> = old_keys.iter().map(|k| k.as_str()).collect();
        for ((key, sym), record) in keyed.iter().zip(records.iter().skip(1)) {
            if !old_key_set.contains(key.as_str()) {
                embedded
                    .add_edge(
                        file_record.node_id,
                        record.node_id,
                        EDGE_DEFINES,
                        Some(1.0),
                        None,
                    )
                    .map_err(IndexError::Engine)?;
            }
            // Register the symbol in the name index (lookup dedups ids) and
            // queue its key for the reference pass.
            symbol_names
                .entry(bare_symbol_name(&sym.name).to_string())
                .or_default()
                .push(record.node_id);
            pending_references.push(key.clone());
            symbols_indexed += 1;
        }
        indexed_files += 1;
    }

    // Reference pass (FIND-1029): one (re)indexed symbol at a time is read
    // back, tokenized and looked up in the namespace-wide name index. Cost is
    // O(text + tokens × targets), never O(symbols²); the text is read from the
    // stored payload (already capped) and dropped before the next symbol, so
    // only one symbol's text is ever in RAM.
    for key in &pending_references {
        let Some(record) = embedded.get(namespace, key)? else {
            continue;
        };
        add_reference_edges(embedded, record.node_id, &record.payload, &symbol_names);
    }

    Ok(IndexReport {
        namespace: namespace.to_string(),
        root: root.to_string_lossy().into_owned(),
        indexed_files,
        skipped_unchanged,
        symbols_indexed,
        stale_symbols_removed,
        files_skipped,
        truncated,
        symbols_truncated,
        orphans_removed,
    })
}

/// Delete `file:` records whose path is no longer in the walked tree, together
/// with their symbols: `remove_edge(defines)` first, then `delete` (a dangling
/// edge is not recoverable from a deleted node). Renames and deletions leave no
/// ghosts in the namespace (FIND-1027). Records without a `path` are treated as
/// orphans: in a dedicated index namespace an unidentifiable file record is a
/// ghost. Returns the number of file records removed.
fn sweep_orphans(
    embedded: &Embedded,
    namespace: &str,
    walked: &HashSet<String>,
) -> Result<usize, IndexError> {
    const PAGE: usize = 500;
    // Phase 1: collect every orphan before deleting anything (deleting while
    // paginating would shift the cursor and skip records).
    let mut orphans: Vec<MemoryRecord> = Vec::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = embedded
            .list(
                namespace,
                MemoryListOptions {
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "kind".into(),
                        op: FilterOp::Eq,
                        value: SdkValue::String("file".into()),
                    }]),
                    limit: PAGE,
                    cursor,
                    // A quarantined file record is still an orphan candidate.
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .map_err(IndexError::Engine)?;
        for record in page.records {
            if !record.key.starts_with(KEY_FILE_PREFIX) {
                continue;
            }
            let in_walked =
                metadata_str(&record.metadata, "path").is_some_and(|path| walked.contains(&path));
            if !in_walked {
                orphans.push(record);
            }
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }

    // Phase 2: drop edges, symbols, then the file record (best effort on the
    // same terms as the manifest reconcile above).
    let mut removed = 0usize;
    for record in &orphans {
        for sym_key in metadata_strings(&record.metadata, "symbols") {
            if let Ok(Some(sym)) = embedded.get(namespace, &sym_key) {
                let _ = embedded.remove_edge(record.node_id, sym.node_id, EDGE_DEFINES);
                // The file is leaving the tree: its symbols' outgoing edges go
                // with them (a deleted node would leave their reverse halves
                // pointing at nothing).
                remove_outgoing_references(embedded, sym.node_id)?;
                let _ = embedded.delete(namespace, &sym_key);
            }
        }
        if matches!(embedded.delete(namespace, &record.key), Ok(true)) {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Recursively collect source files (`.rs`, `.py`, `.ts`, `.tsx`, `.js`, `.jsx`)
/// under `dir` in deterministic (sorted) order, skipping symlinks and [`DENY_DIRS`].
fn collect_source_files(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    truncated: &mut bool,
    max_files: usize,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if DENY_DIRS.contains(&name) {
                    continue;
                }
            }
            collect_source_files(&path, out, truncated, max_files);
        } else if meta.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if matches!(ext, "rs" | "py" | "ts" | "tsx" | "js" | "jsx") {
                    if out.len() >= max_files {
                        *truncated = true;
                        continue;
                    }
                    out.push(path);
                }
            }
        }
    }
}

/// Deprecated alias kept for backwards compatibility.
#[allow(dead_code)]
fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>, truncated: &mut bool, max_files: usize) {
    collect_source_files(dir, out, truncated, max_files);
}

/// Detect source language from file path extension.
fn detect_language(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => "rust",
        Some("py") => "python",
        Some("ts") => "typescript",
        Some("tsx") => "tsx",
        Some("js") => "javascript",
        Some("jsx") => "jsx",
        _ => "rust",
    }
}

/// Bare (last `::` segment) name of a symbol: the identifier the reference
/// heuristic matches against.
fn bare_symbol_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// Symbol name encoded in a `sym:{rel}#{kind}:{name}` key. The record does not
/// store the name in its metadata, so the key is the only source for records
/// loaded from the namespace; `~N` duplicate suffixes are dropped (they never
/// appear as an identifier in source text).
fn symbol_name_from_key(key: &str) -> Option<&str> {
    let (_, rest) = key.rsplit_once('#')?;
    let (_, name) = rest.split_once(':')?;
    Some(name.split('~').next().unwrap_or(name))
}

/// Load `bare name → ids` for every `kind=symbol` record in the namespace,
/// paginated. Only names and ids are kept: the payload text of each record is
/// dropped with the page (FIND-1029).
fn load_symbol_name_index(
    embedded: &Embedded,
    namespace: &str,
) -> Result<SymbolNameIndex, IndexError> {
    const PAGE: usize = 500;
    let mut names: SymbolNameIndex = HashMap::new();
    let mut cursor: Option<usize> = None;
    loop {
        let page = embedded
            .list(
                namespace,
                MemoryListOptions {
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "kind".into(),
                        op: FilterOp::Eq,
                        value: SdkValue::String("symbol".into()),
                    }]),
                    limit: PAGE,
                    cursor,
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .map_err(IndexError::Engine)?;
        for record in page.records {
            if !record.key.starts_with(KEY_SYMBOL_PREFIX) {
                continue;
            }
            let Some(name) = symbol_name_from_key(&record.key) else {
                continue;
            };
            names
                .entry(name.to_string())
                .or_default()
                .push(record.node_id);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(names)
}

/// Forget a symbol id that was just deleted, so the reference pass never aims
/// an edge at a dead node.
fn forget_symbol_id(names: &mut SymbolNameIndex, key: &str, id: u128) {
    let Some(name) = symbol_name_from_key(key) else {
        return;
    };
    if let Some(ids) = names.get_mut(name) {
        ids.retain(|candidate| *candidate != id);
    }
}

/// Call `f` with every identifier of `text` (runs of alphanumeric chars or
/// `_`), yielding slices of the input: no per-token allocation. Scans at most
/// [`MAX_SYMBOL_PAYLOAD_CHARS`] characters — the same cap the payload is
/// written with, so matching never processes more text than was stored.
fn for_each_identifier(text: &str, mut f: impl FnMut(&str)) {
    let capped = match text.char_indices().nth(MAX_SYMBOL_PAYLOAD_CHARS) {
        Some((end, _)) => &text[..end],
        None => text,
    };
    let mut start: Option<usize> = None;
    for (i, c) in capped.char_indices() {
        if c.is_alphanumeric() || c == '_' {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            f(&capped[s..i]);
        }
    }
    if let Some(s) = start {
        f(&capped[s..]);
    }
}

/// Add one `references` edge per distinct target named inside `text`.
///
/// The tokenizer is the authority on identifier boundaries, so a token is
/// always a whole identifier (the old substring scan had to re-check the
/// boundary bytes). Targets are deduplicated per source: one pair, one edge.
fn add_reference_edges(embedded: &Embedded, src_id: u128, text: &str, names: &SymbolNameIndex) {
    let mut targets: HashSet<u128> = HashSet::new();
    for_each_identifier(text, |token| {
        if token.len() < 2 {
            return; // single letters are noise, not a reference
        }
        if let Some(ids) = names.get(token) {
            targets.extend(ids.iter().copied());
        }
    });
    targets.remove(&src_id);
    for target in targets {
        // Best effort like the manifest reconcile: a target deleted earlier in
        // the pass must not fail the whole index (it is also dropped from the
        // name index, so this only guards a concurrent delete).
        let _ = embedded.add_edge(
            src_id,
            target,
            EDGE_REFERENCES,
            Some(REFERENCE_CONFIDENCE),
            None,
        );
    }
}

/// Drop every outgoing `references` edge of `src_id` (both halves). A file owns
/// its out-edges, so they are rebuilt from scratch on every pass.
fn remove_outgoing_references(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    let Some(node) = embedded.get_node(src_id)? else {
        return Ok(());
    };
    for edge in &node.edges {
        if edge.reverse || edge.label != EDGE_REFERENCES {
            continue;
        }
        if let Err(e) = embedded.remove_edge(src_id, edge.target, EDGE_REFERENCES) {
            // The target may already be gone: its half has nothing to clean,
            // and the source half is removed before the target is read.
            if !matches!(e, vantadb::error::Error::NodeNotFound(_)) {
                return Err(IndexError::Engine(e));
            }
        }
    }
    Ok(())
}

/// Path of `abs` relative to `root`, with `/` separators (stable keys on all
/// platforms).
fn rel_path(root: &Path, abs: &Path) -> String {
    abs.strip_prefix(root)
        .unwrap_or(abs)
        .to_string_lossy()
        .replace('\\', "/")
}

/// FNV-1a 64-bit, hex-encoded. Stable across runs and toolchains (unlike
/// `DefaultHasher`), dependency-free, non-cryptographic (content addressing
/// only — not a security primitive).
fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Content hash of a source file for the incremental skip: [`CHUNKER_VERSION`]
/// is part of the hashed bytes, so changing the extractor invalidates every
/// previously indexed file (FIND-1028).
fn content_hash(source: &str) -> String {
    fnv1a_hex(format!("{CHUNKER_VERSION}\n{source}").as_bytes())
}

/// Read a string metadata value.
fn metadata_str(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Option<String> {
    match meta.get(key) {
        Some(SdkValue::String(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Read a `ListString` metadata value (empty when absent/another type).
fn metadata_strings(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Vec<String> {
    match meta.get(key) {
        Some(SdkValue::ListString(values)) => values.clone(),
        _ => Vec::new(),
    }
}

/// File-record payload: path plus a bounded signature list (the symbols carry
/// the searchable source text).
fn file_payload(rel: &str, keyed: &[(String, SymbolChunk)], lang: &str) -> String {
    let mut names: Vec<String> = keyed
        .iter()
        .take(MAX_SYMBOL_NAMES_IN_FILE_PAYLOAD)
        .map(|(_, sym)| format!("{} {}", sym.kind, sym.name))
        .collect();
    if keyed.len() > names.len() {
        names.push(format!("… (+{} more)", keyed.len() - names.len()));
    }
    format!("{rel} ({lang})\nsymbols: {}", names.join(", "))
}

/// Symbol payload: source text capped at [`MAX_SYMBOL_PAYLOAD_CHARS`].
fn sym_payload(text: &str) -> String {
    if text.chars().count() <= MAX_SYMBOL_PAYLOAD_CHARS {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(MAX_SYMBOL_PAYLOAD_CHARS).collect();
        out.push_str("\n…[truncated]");
        out
    }
}

/// Deterministic symbol key `sym:{rel}#{kind}:{name}`; repeated `kind:name`
/// pairs in one file get a `~2`, `~3`, … suffix in file order.
fn symbol_key(rel: &str, sym: &SymbolChunk, seen: &mut HashMap<String, usize>) -> String {
    let base = format!("{KEY_SYMBOL_PREFIX}{rel}#{}:{}", sym.kind, sym.name);
    let count = seen.entry(base.clone()).or_insert(0);
    *count += 1;
    if *count == 1 {
        base
    } else {
        format!("{base}~{count}")
    }
}

// ── Symbol chunker (v0: line-based Rust declaration scanner) ────────────────

/// One extracted symbol chunk.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SymbolChunk {
    /// Symbol name (methods are `Type::method`).
    pub name: String,
    /// `fn` | `method` | `struct` | `enum` | `union` | `mod` |
    /// `const` | `static` | `type`.
    pub kind: &'static str,
    /// 1-based first line.
    pub line_start: usize,
    /// 1-based last line.
    pub line_end: usize,
    /// Verbatim source span (trimmed).
    pub text: String,
}

struct ParsedHeader {
    kind: &'static str,
    name: String,
    is_container: bool,
}

/// Extract symbols for the specified programming language.
///
/// The tree-sitter chunker (MGR-22 v1) runs first; the legacy line scanners
/// below are the fallback for languages without a bundled grammar and for
/// sources that do not parse (they are kept tested on their own).
pub(crate) fn extract_symbols_for_lang(source: &str, lang: &str) -> Vec<SymbolChunk> {
    if let Some(chunks) = chunker::extract_symbols_ts(source, lang) {
        return chunks;
    }
    match lang {
        "rust" => extract_symbols(source),
        "python" => extract_symbols_python(source),
        "typescript" | "tsx" | "javascript" | "jsx" => extract_symbols_typescript(source),
        _ => extract_symbols(source),
    }
}

/// Extract Python symbols (`def`, `class`, `import`, and methods inside classes).
pub(crate) fn extract_symbols_python(source: &str) -> Vec<SymbolChunk> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = Vec::new();
    let mut current_class: Option<(String, usize)> = None;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let indent = line.len() - line.trim_start().len();

        if let Some((_, class_indent)) = &current_class {
            if indent <= *class_indent {
                current_class = None;
            }
        }

        if trimmed.starts_with("class ") {
            if let Some(rest) = trimmed.strip_prefix("class ") {
                let name = rest
                    .split(['(', ':'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !name.is_empty() {
                    let end_idx = find_python_block_end(&lines, idx, indent);
                    let text = lines[idx..=end_idx].join("\n");
                    out.push(SymbolChunk {
                        name: name.clone(),
                        kind: "class",
                        line_start: idx + 1,
                        line_end: end_idx + 1,
                        text,
                    });
                    current_class = Some((name, indent));
                }
            }
        } else if trimmed.starts_with("def ") || trimmed.starts_with("async def ") {
            let rest = trimmed
                .strip_prefix("async def ")
                .unwrap_or_else(|| trimmed.strip_prefix("def ").unwrap_or(""));
            let fn_name = rest.split('(').next().unwrap_or("").trim().to_string();
            if !fn_name.is_empty() {
                let end_idx = find_python_block_end(&lines, idx, indent);
                let text = lines[idx..=end_idx].join("\n");
                let (sym_name, kind) = if let Some((class_name, _)) = &current_class {
                    (format!("{class_name}::{fn_name}"), "method")
                } else {
                    (fn_name, "def")
                };
                out.push(SymbolChunk {
                    name: sym_name,
                    kind,
                    line_start: idx + 1,
                    line_end: end_idx + 1,
                    text,
                });
            }
        } else if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
            let name = if let Some(rest) = trimmed.strip_prefix("from ") {
                rest.split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            } else if let Some(rest) = trimmed.strip_prefix("import ") {
                rest.split([',', ' '])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            } else {
                String::new()
            };
            if !name.is_empty() {
                out.push(SymbolChunk {
                    name,
                    kind: "import",
                    line_start: idx + 1,
                    line_end: idx + 1,
                    text: line.to_string(),
                });
            }
        }
    }

    out
}

fn find_python_block_end(lines: &[&str], start_idx: usize, base_indent: usize) -> usize {
    let mut end_idx = start_idx;
    for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent > base_indent {
            end_idx = i;
        } else {
            break;
        }
    }
    end_idx
}

/// Extract TypeScript / JavaScript symbols (`function`, `class`, `interface`, `type`, `import`, and methods).
pub(crate) fn extract_symbols_typescript(source: &str) -> Vec<SymbolChunk> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = Vec::new();
    let mut current_class: Option<(String, usize)> = None;
    let mut depth: i64 = 0;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let trimmed = trimmed.strip_prefix("default ").unwrap_or(trimmed).trim();

        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
            continue;
        }

        if let Some((_, class_depth)) = &current_class {
            if depth <= *class_depth as i64 {
                current_class = None;
            }
        }

        if trimmed.starts_with("class ") {
            let rest = trimmed.strip_prefix("class ").unwrap_or("");
            let name = rest
                .split([' ', '{', '<'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                let end_idx = find_ts_brace_end(&lines, idx);
                let text = lines[idx..=end_idx].join("\n");
                out.push(SymbolChunk {
                    name: name.clone(),
                    kind: "class",
                    line_start: idx + 1,
                    line_end: end_idx + 1,
                    text,
                });
                current_class = Some((name, depth as usize));
            }
        } else if trimmed.starts_with("interface ") {
            let rest = trimmed.strip_prefix("interface ").unwrap_or("");
            let name = rest
                .split([' ', '{', '<'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                let end_idx = find_ts_brace_end(&lines, idx);
                let text = lines[idx..=end_idx].join("\n");
                out.push(SymbolChunk {
                    name,
                    kind: "interface",
                    line_start: idx + 1,
                    line_end: end_idx + 1,
                    text,
                });
            }
        } else if trimmed.starts_with("type ") {
            let rest = trimmed.strip_prefix("type ").unwrap_or("");
            let name = rest
                .split([' ', '=', '<'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                let end_idx = find_ts_semicolon_end(&lines, idx);
                let text = lines[idx..=end_idx].join("\n");
                out.push(SymbolChunk {
                    name,
                    kind: "type",
                    line_start: idx + 1,
                    line_end: end_idx + 1,
                    text,
                });
            }
        } else if trimmed.starts_with("function ") || trimmed.starts_with("async function ") {
            let rest = trimmed
                .strip_prefix("async function ")
                .unwrap_or_else(|| trimmed.strip_prefix("function ").unwrap_or(""));
            let name = rest
                .split(['(', '<', ' '])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                let end_idx = find_ts_brace_end(&lines, idx);
                let text = lines[idx..=end_idx].join("\n");
                out.push(SymbolChunk {
                    name,
                    kind: "function",
                    line_start: idx + 1,
                    line_end: end_idx + 1,
                    text,
                });
            }
        } else if (trimmed.starts_with("const ") || trimmed.starts_with("let "))
            && trimmed.contains("=>")
        {
            let rest = trimmed
                .strip_prefix("const ")
                .unwrap_or_else(|| trimmed.strip_prefix("let ").unwrap_or(""));
            if let Some((name_part, _)) = rest.split_once('=') {
                let name = name_part
                    .split([':', ' '])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !name.is_empty() {
                    let end_idx = find_ts_brace_end(&lines, idx);
                    let text = lines[idx..=end_idx].join("\n");
                    out.push(SymbolChunk {
                        name,
                        kind: "function",
                        line_start: idx + 1,
                        line_end: end_idx + 1,
                        text,
                    });
                }
            }
        } else if let Some((class_name, _)) = &current_class {
            if trimmed.contains('(')
                && (trimmed.contains('{') || trimmed.ends_with(';'))
                && !trimmed.starts_with("if ")
                && !trimmed.starts_with("for ")
                && !trimmed.starts_with("while ")
            {
                let clean = trimmed.strip_prefix("async ").unwrap_or(trimmed);
                let clean = clean.strip_prefix("public ").unwrap_or(clean);
                let clean = clean.strip_prefix("private ").unwrap_or(clean);
                let clean = clean.strip_prefix("protected ").unwrap_or(clean);
                let clean = clean.strip_prefix("static ").unwrap_or(clean);
                let fn_name = clean
                    .split(['(', '<'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !fn_name.is_empty() && fn_name != "constructor" {
                    let end_idx = find_ts_brace_end(&lines, idx);
                    let text = lines[idx..=end_idx].join("\n");
                    out.push(SymbolChunk {
                        name: format!("{class_name}::{fn_name}"),
                        kind: "method",
                        line_start: idx + 1,
                        line_end: end_idx + 1,
                        text,
                    });
                }
            }
        } else if trimmed.starts_with("import ") {
            let name = if let Some(from_part) = trimmed.split("from").nth(1) {
                from_part
                    .trim()
                    .trim_matches(['\'', '"', ';', ' '])
                    .to_string()
            } else {
                trimmed
                    .strip_prefix("import ")
                    .unwrap_or("")
                    .trim()
                    .trim_matches(['\'', '"', ';'])
                    .to_string()
            };
            if !name.is_empty() {
                out.push(SymbolChunk {
                    name,
                    kind: "import",
                    line_start: idx + 1,
                    line_end: idx + 1,
                    text: line.to_string(),
                });
            }
        }

        for c in line.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
    }

    out
}

fn find_ts_brace_end(lines: &[&str], start_idx: usize) -> usize {
    let mut depth: i64 = 0;
    let mut seen_open = false;
    for (i, line) in lines.iter().enumerate().skip(start_idx) {
        for c in line.chars() {
            if c == '{' {
                depth += 1;
                seen_open = true;
            } else if c == '}' {
                depth -= 1;
            }
        }
        if seen_open && depth <= 0 {
            return i;
        }
        if !seen_open && line.trim().ends_with(';') {
            return i;
        }
    }
    lines.len().saturating_sub(1)
}

fn find_ts_semicolon_end(lines: &[&str], start_idx: usize) -> usize {
    for (i, line) in lines.iter().enumerate().skip(start_idx) {
        if line.trim().ends_with(';') {
            return i;
        }
    }
    start_idx
}

/// Extract Rust symbols from `source` (fallback scanner; the tree-sitter
/// chunker in `chunker.rs` is the primary path).
///
/// v0 heuristic (declared ceiling, FIND-299): a line-based scanner with a
/// code mask that ignores comments and string/char literals. It captures
/// top-level items plus `fn`s directly inside `impl`/`trait` blocks; nested
/// modules and multi-line `impl ... for` headers are out of scope.
pub(crate) fn extract_symbols(source: &str) -> Vec<SymbolChunk> {
    let bytes = source.as_bytes();
    let mask = code_mask(bytes);
    let line_starts = line_starts(bytes);
    let mut out = Vec::new();
    let mut depth: i64 = 0;

    for k in 0..line_starts.len() {
        let ls = line_starts[k];
        let le = line_bounds(&line_starts, bytes.len(), k).1;
        if depth == 0 {
            let text = masked_text(bytes, &mask, ls, le);
            if let Some(header) = parse_item(&text) {
                let (end_off, _is_block) = find_item_end(bytes, &mask, ls);
                let end_off = end_off.min(bytes.len());
                let end_line = line_of(&line_starts, end_off.saturating_sub(1).max(ls));
                if header.is_container {
                    extract_methods_in_span(
                        source,
                        bytes,
                        &mask,
                        &line_starts,
                        k,
                        end_off,
                        &header.name,
                        &mut out,
                    );
                } else {
                    let text = source.get(ls..end_off).unwrap_or("").trim_end().to_string();
                    out.push(SymbolChunk {
                        name: header.name,
                        kind: header.kind,
                        line_start: k + 1,
                        line_end: end_line,
                        text,
                    });
                }
            }
        }
        for i in ls..le {
            if mask[i] {
                match bytes[i] {
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    _ => {}
                }
            }
        }
    }
    out
}

/// Extract `fn`s directly inside an `impl`/`trait` block (relative depth 1),
/// naming them `{container}::{fn}`.
#[allow(clippy::too_many_arguments)]
fn extract_methods_in_span(
    source: &str,
    bytes: &[u8],
    mask: &[bool],
    line_starts: &[usize],
    header_line: usize,
    region_end: usize,
    container: &str,
    out: &mut Vec<SymbolChunk>,
) {
    let mut depth: i64 = 0;
    let mut seen_open = false;
    for k in header_line..line_starts.len() {
        let ls = line_starts[k];
        if ls >= region_end {
            break;
        }
        let (_, le) = line_bounds(line_starts, bytes.len(), k);
        let le = le.min(region_end);
        if seen_open && depth == 1 && k > header_line {
            let text = masked_text(bytes, mask, ls, le);
            if let Some(name) = parse_fn_name(&text) {
                let (end_off, _is_block) = find_item_end(bytes, mask, ls);
                let end_off = end_off.min(region_end);
                let end_line = line_of(line_starts, end_off.saturating_sub(1).max(ls));
                out.push(SymbolChunk {
                    name: format!("{container}::{name}"),
                    kind: "method",
                    line_start: k + 1,
                    line_end: end_line,
                    text: source.get(ls..end_off).unwrap_or("").trim_end().to_string(),
                });
            }
        }
        for i in ls..le {
            if mask[i] {
                match bytes[i] {
                    b'{' => {
                        depth += 1;
                        seen_open = true;
                    }
                    b'}' => depth -= 1,
                    _ => {}
                }
            }
        }
    }
}

/// Byte offsets of every line start (1-based lines = index + 1).
fn line_starts(bytes: &[u8]) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

/// `(start, end)` byte offsets of line `k` (end excludes the newline).
fn line_bounds(starts: &[usize], len: usize, k: usize) -> (usize, usize) {
    let start = starts[k];
    let end = starts.get(k + 1).copied().unwrap_or(len);
    (start, end)
}

/// 1-based line number containing `offset`.
fn line_of(starts: &[usize], offset: usize) -> usize {
    match starts.binary_search(&offset) {
        Ok(i) => i + 1,
        Err(i) => i.max(1),
    }
}

/// Mask of code bytes: `false` inside line/block comments, string literals,
/// raw strings and char literals.
fn code_mask(bytes: &[u8]) -> Vec<bool> {
    let mut mask = vec![true; bytes.len()];
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        // Line comment.
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            mask[start..i].fill(false);
            continue;
        }
        // Block comment (Rust nesting).
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            let mut nest = 1usize;
            i += 2;
            while i < len && nest > 0 {
                if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    nest += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    nest -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            mask[start..i.min(len)].fill(false);
            continue;
        }
        // String prefix forms: r"…", r#"…"#, b"…", br#"…"#, c"…".
        if (b == b'r' || b == b'b' || b == b'c') && i + 1 < len {
            let mut j = i + 1;
            let mut hashes = 0usize;
            if b == b'r' || bytes[i + 1] == b'r' {
                if bytes[j] == b'r' {
                    j += 1;
                }
                while j < len && bytes[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    let start = i;
                    i = skip_raw_string(bytes, j + 1, hashes);
                    mask[start..i.min(len)].fill(false);
                    continue;
                }
                if b == b'r' {
                    mask[i] = true;
                    i += 1;
                    continue;
                }
            }
            if (b == b'b' || b == b'c') && bytes[i + 1] == b'"' {
                let start = i;
                i = skip_normal_string(bytes, i + 1);
                mask[start..i.min(len)].fill(false);
                continue;
            }
            if b == b'b' && bytes[i + 1] == b'\'' {
                let start = i;
                i = skip_char(bytes, i + 1);
                mask[start..i.min(len)].fill(false);
                continue;
            }
        }
        if b == b'"' {
            let start = i;
            i = skip_normal_string(bytes, i);
            mask[start..i.min(len)].fill(false);
            continue;
        }
        if b == b'\'' {
            // Char literal (`'x'`, `'\n'`) vs lifetime (`'a`).
            let next = i + 1;
            if next < len && bytes[next] == b'\\' {
                let end = skip_char(bytes, i);
                if end > i + 1 {
                    mask[i..end.min(len)].fill(false);
                    i = end;
                    continue;
                }
            } else if next + 1 < len && bytes[next + 1] == b'\'' {
                mask[i..(i + 3).min(len)].fill(false);
                i += 3;
                continue;
            }
            mask[i] = true;
            i += 1;
            continue;
        }
        i += 1;
    }
    mask
}

/// Body of a `"…"` string starting at `open` (index of the quote); returns the
/// index just past the closing quote (or the line end on an unterminated
/// string, to stay conservative).
fn skip_normal_string(bytes: &[u8], open: usize) -> usize {
    let len = bytes.len();
    let mut i = open + 1;
    while i < len {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            b'\n' => return i, // unterminated on this line: stop
            _ => i += 1,
        }
    }
    len
}

/// Body of a raw string: starts after the opening quote; closes on
/// `"` followed by `hashes` `#`s.
fn skip_raw_string(bytes: &[u8], mut i: usize, hashes: usize) -> usize {
    let len = bytes.len();
    while i < len {
        if bytes[i] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && i + 1 + matched < len && bytes[i + 1 + matched] == b'#' {
                matched += 1;
            }
            if matched == hashes {
                return i + 1 + hashes;
            }
        }
        i += 1;
    }
    len
}

/// Body of a char literal whose opening quote sits at `open`; returns the
/// index just past the closing quote.
fn skip_char(bytes: &[u8], open: usize) -> usize {
    let len = bytes.len();
    let mut i = open + 1;
    if i < len && bytes[i] == b'\\' {
        i += 1;
        if i < len && bytes[i] == b'u' && i + 1 < len && bytes[i + 1] == b'{' {
            // `'\u{1F600}'`
            while i < len && bytes[i] != b'}' {
                i += 1;
            }
            i += 1;
        } else {
            i += 1;
        }
    } else if i < len {
        i += 1;
    }
    if i < len && bytes[i] == b'\'' {
        i + 1
    } else {
        open + 1 // not a char literal (lifetime): consume only the quote
    }
}

/// Reconstruct the code text of `[start, end)` ignoring masked bytes.
fn masked_text(bytes: &[u8], mask: &[bool], start: usize, end: usize) -> String {
    let buf: Vec<u8> = (start..end.min(mask.len()))
        .filter(|&k| mask[k])
        .map(|k| bytes[k])
        .collect();
    String::from_utf8_lossy(&buf).into_owned()
}

/// Scan from `from` for the item terminator: `;` at zero paren/bracket depth,
/// or the `}` matching the first `{`. Returns `(end offset, is_block)`.
fn find_item_end(bytes: &[u8], mask: &[bool], from: usize) -> (usize, bool) {
    let mut parens: i64 = 0;
    let mut brackets: i64 = 0;
    let mut depth: i64 = 0;
    let mut saw_open = false;
    let mut i = from;
    while i < bytes.len() {
        if mask[i] {
            match bytes[i] {
                b'(' => parens += 1,
                b')' => parens -= 1,
                b'[' => brackets += 1,
                b']' => brackets -= 1,
                b'{' => {
                    depth += 1;
                    saw_open = true;
                }
                b'}' => {
                    depth -= 1;
                    if saw_open && depth == 0 {
                        return (i + 1, true);
                    }
                }
                b';' if depth == 0 && parens <= 0 && brackets <= 0 => {
                    return (i + 1, false);
                }
                _ => {}
            }
        }
        i += 1;
    }
    (bytes.len(), saw_open)
}

/// Parse an item header from a masked line. Returns `None` for non-items.
fn parse_item(line: &str) -> Option<ParsedHeader> {
    let rest = strip_modifiers(line.trim())?;
    if let Some(name) = keyword_name(rest, "fn ") {
        return Some(ParsedHeader {
            kind: "fn",
            name,
            is_container: false,
        });
    }
    for (kw, kind) in [
        ("struct ", "struct"),
        ("enum ", "enum"),
        ("union ", "union"),
        ("mod ", "mod"),
        ("type ", "type"),
        ("const ", "const"),
        ("static ", "static"),
    ] {
        if let Some(rest_kw) = rest.strip_prefix(kw) {
            let name_src = if kind == "static" {
                rest_kw.strip_prefix("mut ").unwrap_or(rest_kw)
            } else {
                rest_kw
            };
            if let Some(name) = take_ident(name_src) {
                return Some(ParsedHeader {
                    kind,
                    name,
                    is_container: false,
                });
            }
            return None;
        }
    }
    if rest.starts_with("impl") {
        let head = rest.strip_prefix("impl")?;
        let name = impl_self_type(head)?;
        return Some(ParsedHeader {
            kind: "impl",
            name,
            is_container: true,
        });
    }
    if let Some(rest_kw) = rest.strip_prefix("trait ") {
        if let Some(name) = take_ident(rest_kw) {
            return Some(ParsedHeader {
                kind: "trait",
                name,
                is_container: true,
            });
        }
    }
    None
}

/// Name of a `fn` header (masked line), if the line declares one.
fn parse_fn_name(line: &str) -> Option<String> {
    let rest = strip_modifiers(line.trim())?;
    keyword_name(rest, "fn ")
}

/// Strip visibility and item modifiers (`pub`, `pub(crate)`, `async`,
/// `unsafe`, `const fn`, `extern "…"`) from a header. Returns `None` when the
/// line does not look like an item head at all.
fn strip_modifiers(line: &str) -> Option<&str> {
    let mut r = line.trim_start();
    if r.starts_with('#') || r.is_empty() {
        return None; // attribute line or empty
    }
    for _ in 0..8 {
        if r.starts_with("pub ") {
            r = r[4..].trim_start();
        } else if r.starts_with("pub(") {
            let close = r.find(')')?;
            r = r[close + 1..].trim_start();
        } else if r.starts_with("async ") {
            r = r[6..].trim_start();
        } else if r.starts_with("unsafe ") {
            r = r[7..].trim_start();
        } else if r.starts_with("const fn ") {
            // Strip only `const`, keep `fn` as the item keyword.
            r = r[6..].trim_start();
        } else if r.starts_with("extern ") {
            let after = r[7..].trim_start();
            if let Some(stripped) = after.strip_prefix('"') {
                let close = stripped.find('"')?;
                r = stripped[close + 1..].trim_start();
            } else {
                r = after;
            }
        } else {
            break;
        }
    }
    Some(r)
}

/// Identifier after `kw` in a header (stops at `<`, `(`, `:`, whitespace).
fn keyword_name(rest: &str, kw: &str) -> Option<String> {
    take_ident(rest.strip_prefix(kw)?)
}

/// Take a leading Rust identifier.
fn take_ident(s: &str) -> Option<String> {
    let ident: String = s
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() {
        None
    } else {
        Some(ident)
    }
}

/// Self type of an `impl` header: `impl<T> Foo<T> {` → `Foo`,
/// `impl fmt::Display for MyErr {` → `MyErr`,
/// `impl Trait for &mut Bar {` → `Bar`,
/// `impl<T> Foo<T> where T: Clone {` → `Foo`.
fn impl_self_type(head: &str) -> Option<String> {
    let mut rest = head.trim_start();
    // Skip generics `<…>`.
    if rest.starts_with('<') {
        let mut depth = 0i64;
        let mut end = None;
        for (i, c) in rest.char_indices() {
            match c {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i + c.len_utf8());
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = rest.get(end?..).unwrap_or("").trim_start();
    }
    let mut target = match rest.rfind(" for ") {
        Some(pos) => rest[pos + 5..].trim(),
        None => rest,
    };
    // Drop a trailing where-clause or the opening brace.
    if let Some(pos) = target.find(" where ") {
        target = target[..pos].trim_end();
    }
    if let Some(pos) = target.find('{') {
        target = target[..pos].trim_end();
    }
    // Strip references, pointers, lifetimes and modifiers: `&'a mut Foo` → `Foo`.
    let mut t = target;
    loop {
        let stripped = t
            .strip_prefix('&')
            .or_else(|| t.strip_prefix('*'))
            .or_else(|| {
                t.strip_prefix('\'').map(|r| {
                    let cut = r
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(r.len());
                    &r[cut..]
                })
            })
            .or_else(|| t.strip_prefix("mut "))
            .or_else(|| t.strip_prefix("const "))
            .or_else(|| t.strip_prefix("dyn "));
        match stripped {
            Some(r) => t = r.trim_start(),
            None => break,
        }
    }
    // Type name: cut generic arguments, take the last path segment, keep the ident.
    let t = t.split('<').next().unwrap_or(t);
    let t = t.rsplit("::").next().unwrap_or(t);
    let name: String = t
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(chunks: &[SymbolChunk]) -> Vec<(&str, &str)> {
        chunks.iter().map(|c| (c.kind, c.name.as_str())).collect()
    }

    #[test]
    fn extract_symbols_captures_top_level_items() {
        let src = "/// doc\npub fn hello() {\n    println!(\"hi\");\n}\n\npub struct Thing {\n    pub x: i32,\n}\n\npub enum Color { Red }\npub const LIMIT: usize = 3;\n";
        let chunks = extract_symbols(src);
        assert_eq!(
            names(&chunks),
            vec![
                ("fn", "hello"),
                ("struct", "Thing"),
                ("enum", "Color"),
                ("const", "LIMIT"),
            ]
        );
        assert_eq!(chunks[0].line_start, 2);
        assert_eq!(chunks[0].line_end, 4);
        assert!(chunks[0].text.contains("pub fn hello"));
    }

    #[test]
    fn braces_in_strings_comments_and_chars_do_not_confuse_spans() {
        let src = "pub fn f() {\n    let s = \"} not a brace {\";\n    // } comment {\n    let c = '}';\n    let r = r#\"{\"json\": {}}\"#;\n}\npub fn g() {}\n";
        let chunks = extract_symbols(src);
        assert_eq!(names(&chunks), vec![("fn", "f"), ("fn", "g")]);
        assert_eq!(chunks[0].line_end, 6, "string/comment braces ignored");
        assert_eq!(chunks[1].line_start, 7);
    }

    #[test]
    fn lifetimes_do_not_swallow_declarations() {
        let src = "pub struct Holder<'a> {\n    inner: &'a str,\n}\npub fn borrow<'a>(s: &'a str) -> &'a str { s }\n";
        let chunks = extract_symbols(src);
        assert_eq!(names(&chunks), vec![("struct", "Holder"), ("fn", "borrow")]);
        assert_eq!(chunks[1].line_end, 4);
    }

    #[test]
    fn impl_and_trait_blocks_yield_typed_methods() {
        let src = "pub trait Greet {\n    fn greet(&self);\n}\n\nimpl Greet for Foo {\n    fn greet(&self) {}\n    pub fn extra(&mut self) -> usize {\n        1\n    }\n}\n";
        let chunks = extract_symbols(src);
        assert_eq!(
            names(&chunks),
            vec![
                ("method", "Greet::greet"),
                ("method", "Foo::greet"),
                ("method", "Foo::extra"),
            ]
        );
        assert_eq!(chunks[0].line_start, 2, "trait required method");
        assert_eq!(chunks[2].line_start, 7);
        assert_eq!(chunks[2].line_end, 9);
    }

    #[test]
    fn impl_containers_resolve_through_where_clauses_and_references() {
        let src = "impl<T> Foo<T>\nwhere\n    T: Clone,\n{\n    fn m(&self) {}\n}\n\nimpl Trait for &mut Bar {\n    fn n(&self) {}\n}\n";
        let chunks = extract_symbols(src);
        assert_eq!(
            names(&chunks),
            vec![("method", "Foo::m"), ("method", "Bar::n")],
            "where-clauses and reference self types must not corrupt the container name"
        );
    }

    #[test]
    fn modifiers_and_visibility_are_stripped() {
        let src = "pub(crate) async fn a() {}\nunsafe fn b() {}\nconst fn c() {}\npub const X: u8 = 1;\nstatic mut Y: u8 = 0;\npub type T = u8;\npub union U { f: u8 }\n";
        let chunks = extract_symbols(src);
        assert_eq!(
            names(&chunks),
            vec![
                ("fn", "a"),
                ("fn", "b"),
                ("fn", "c"),
                ("const", "X"),
                ("static", "Y"),
                ("type", "T"),
                ("union", "U"),
            ]
        );
    }

    #[test]
    fn semicolons_inside_types_do_not_end_the_item_early() {
        let src = "pub fn f(x: [u8; 3]) -> usize { x.len() }\n";
        let chunks = extract_symbols(src);
        assert_eq!(names(&chunks), vec![("fn", "f")]);
        assert_eq!(
            chunks[0].line_end, 1,
            "`;` inside `[...]` is not the terminator"
        );
    }

    #[test]
    fn empty_and_comment_only_sources_yield_nothing() {
        assert!(extract_symbols("").is_empty());
        assert!(extract_symbols("// just a comment\n/* block { } */\n").is_empty());
    }

    #[test]
    fn unterminated_block_is_clamped_to_eof() {
        let src = "pub fn f() {\n    let x = 1;\n";
        let chunks = extract_symbols(src);
        assert_eq!(names(&chunks), vec![("fn", "f")]);
        assert_eq!(chunks[0].line_end, 2, "clamped to the last content line");
    }

    #[test]
    fn duplicate_symbol_names_get_stable_suffixes() {
        let mut seen = HashMap::new();
        let chunk = SymbolChunk {
            name: "x".into(),
            kind: "fn",
            line_start: 1,
            line_end: 1,
            text: String::new(),
        };
        assert_eq!(symbol_key("a.rs", &chunk, &mut seen), "sym:a.rs#fn:x");
        assert_eq!(symbol_key("a.rs", &chunk, &mut seen), "sym:a.rs#fn:x~2");
        assert_eq!(symbol_key("a.rs", &chunk, &mut seen), "sym:a.rs#fn:x~3");
    }

    #[test]
    fn fnv1a_matches_known_vectors() {
        assert_eq!(fnv1a_hex(b""), "cbf29ce484222325");
        assert_eq!(fnv1a_hex(b"a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn test_code_index_python_extraction() {
        let py_src = r#"import os
from math import sqrt

class Calculator:
    def __init__(self):
        self.val = 0

    def add(self, a, b):
        return a + b

def compute():
    calc = Calculator()
    return calc.add(1, 2)
"#;
        let symbols = extract_symbols_python(py_src);
        let pairs: Vec<(&str, &str)> = symbols.iter().map(|s| (s.kind, s.name.as_str())).collect();

        assert!(pairs.contains(&("import", "os")));
        assert!(pairs.contains(&("import", "math")));
        assert!(pairs.contains(&("class", "Calculator")));
        assert!(pairs.contains(&("method", "Calculator::__init__")));
        assert!(pairs.contains(&("method", "Calculator::add")));
        assert!(pairs.contains(&("def", "compute")));
    }

    #[test]
    fn test_code_index_typescript_extraction() {
        let ts_src = r#"import { helper } from "./helper";

export interface Config {
    port: number;
}

export type PortType = number;

export class Server {
    start(): void {
        console.log("running");
    }
}

export function createServer(config: Config): Server {
    return new Server();
}

export const run = () => {
    createServer({ port: 8080 });
};
"#;
        let symbols = extract_symbols_typescript(ts_src);
        let pairs: Vec<(&str, &str)> = symbols.iter().map(|s| (s.kind, s.name.as_str())).collect();

        assert!(pairs.contains(&("import", "./helper")));
        assert!(pairs.contains(&("interface", "Config")));
        assert!(pairs.contains(&("type", "PortType")));
        assert!(pairs.contains(&("class", "Server")));
        assert!(pairs.contains(&("method", "Server::start")));
        assert!(pairs.contains(&("function", "createServer")));
        assert!(pairs.contains(&("function", "run")));
    }

    #[test]
    fn failed_symbol_write_does_not_mark_file_indexed() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // A 600+ char identifier makes the symbol key exceed the engine's
        // 512-byte key limit, so the symbol write is rejected.
        let long_name = "x".repeat(600);
        fs::write(
            root.join("a.rs"),
            format!("pub fn {long_name}() {{}}\npub fn after_bad() {{}}\n"),
        )
        .unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_r1_ns";

        let err = index_repo(&embedded, ns, root, 100).expect_err("oversized key must fail");
        assert!(
            err.to_string().contains("512"),
            "expected the key-length rejection, got: {err}"
        );
        assert!(
            embedded.get(ns, "file:a.rs").unwrap().is_none(),
            "a failed run must not leave the file marked as indexed (FIND-1025)"
        );

        // Second run over the SAME content must retry (and fail again), not
        // skip the file by hash.
        index_repo(&embedded, ns, root, 100)
            .expect_err("second run must retry the file, not skip it");

        // Repair the source: the file is indexed and the symbol that followed
        // the failing one now exists.
        fs::write(root.join("a.rs"), "pub fn after_bad() {}\n").unwrap();
        let report = index_repo(&embedded, ns, root, 100).expect("reindex after repair");
        assert_eq!(report.skipped_unchanged, 0);
        assert_eq!(report.indexed_files, 1);
        assert!(embedded.get(ns, "sym:a.rs#fn:after_bad").unwrap().is_some());
    }

    #[test]
    fn stale_chunker_version_invalidates_the_skip() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        let src = "pub fn versioned() {}\n";
        fs::write(root.join("v.rs"), src).unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_r2_ns";

        // A manifest written by the previous chunker generation: the content
        // hash of the OLD formula (no version prefix), so the file would be
        // skipped forever if the chunker version were not bound into the hash.
        let mut input = MemoryInput::new(ns, "file:v.rs", "v.rs (rust)\nsymbols: fn versioned");
        input
            .metadata
            .insert("kind".into(), SdkValue::String("file".into()));
        input
            .metadata
            .insert("path".into(), SdkValue::String("v.rs".into()));
        input
            .metadata
            .insert("hash".into(), SdkValue::String(fnv1a_hex(src.as_bytes())));
        embedded.put(input).unwrap();

        let report = index_repo(&embedded, ns, root, 100).expect("index");
        assert_eq!(
            report.skipped_unchanged, 0,
            "a stale chunker version must not be trusted by content hash alone (FIND-1028)"
        );
        assert_eq!(report.indexed_files, 1);
        assert!(embedded.get(ns, "sym:v.rs#fn:versioned").unwrap().is_some());
    }

    #[test]
    fn renamed_file_leaves_no_ghost_records() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn old_name() {}\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_r5_ns";

        let first = index_repo(&embedded, ns, root, 100).expect("initial index");
        assert_eq!(first.indexed_files, 1);
        assert!(embedded.get(ns, "file:a.rs").unwrap().is_some());
        assert!(embedded.get(ns, "sym:a.rs#fn:old_name").unwrap().is_some());

        fs::rename(root.join("a.rs"), root.join("a2.rs")).unwrap();
        let second = index_repo(&embedded, ns, root, 100).expect("re-index after rename");
        assert_eq!(second.indexed_files, 1);
        assert_eq!(
            second.orphans_removed, 1,
            "the record of the renamed-away path must be swept"
        );

        assert!(
            embedded.get(ns, "file:a.rs").unwrap().is_none(),
            "ghost file record survived the rename (FIND-1027)"
        );
        assert!(
            embedded.get(ns, "sym:a.rs#fn:old_name").unwrap().is_none(),
            "ghost symbol survived the rename (FIND-1027)"
        );
        assert!(embedded.get(ns, "file:a2.rs").unwrap().is_some());
        assert!(embedded.get(ns, "sym:a2.rs#fn:old_name").unwrap().is_some());
    }

    #[test]
    fn test_code_index_multi_language_and_reconciliation() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        // 1. Rust file
        let rs_path = root.join("src/lib.rs");
        fs::create_dir_all(rs_path.parent().unwrap()).unwrap();
        fs::write(&rs_path, "pub fn core_func() {}\n").unwrap();

        // 2. Python file
        let py_path = root.join("scripts/worker.py");
        fs::create_dir_all(py_path.parent().unwrap()).unwrap();
        fs::write(
            &py_path,
            "def worker_step():\n    core_func()\n\ndef legacy_step():\n    pass\n",
        )
        .unwrap();

        // 3. TypeScript file
        let ts_path = root.join("web/index.ts");
        fs::create_dir_all(ts_path.parent().unwrap()).unwrap();
        fs::write(
            &ts_path,
            "export function startApp() {\n    worker_step();\n}\n",
        )
        .unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_code_ns";

        // Initial index pass
        let res = index_repo(&embedded, ns, root, 100).expect("index repo");

        assert_eq!(res.indexed_files, 3);
        assert_eq!(res.skipped_unchanged, 0);

        // Verify file nodes exist
        assert!(embedded.get(ns, "file:src/lib.rs").unwrap().is_some());
        assert!(embedded
            .get(ns, "file:scripts/worker.py")
            .unwrap()
            .is_some());
        assert!(embedded.get(ns, "file:web/index.ts").unwrap().is_some());

        // Verify symbol nodes exist
        let sym_core = embedded
            .get(ns, "sym:src/lib.rs#fn:core_func")
            .unwrap()
            .expect("core_func");
        let sym_worker = embedded
            .get(ns, "sym:scripts/worker.py#def:worker_step")
            .unwrap()
            .expect("worker_step");
        let _sym_legacy = embedded
            .get(ns, "sym:scripts/worker.py#def:legacy_step")
            .unwrap()
            .expect("legacy_step");

        // Verify references edge: worker_step calls core_func
        let callees = embedded
            .graph_bfs(
                &[sym_worker.node_id],
                1,
                vantadb::graph::TraversalDirection::Forward,
            )
            .unwrap();
        assert!(callees.contains(&sym_core.node_id));

        // Re-run index without changes -> all skipped unchanged
        let res2 = index_repo(&embedded, ns, root, 100).expect("index unchanged");
        assert_eq!(res2.indexed_files, 0);
        assert_eq!(res2.skipped_unchanged, 3);

        // Modify Python file: remove legacy_step, add new_step
        fs::write(
            &py_path,
            "def worker_step():\n    core_func()\n\ndef new_step():\n    pass\n",
        )
        .unwrap();

        // Re-index -> only worker.py is re-indexed, legacy_step is removed (reconciliation)
        let res3 = index_repo(&embedded, ns, root, 100).expect("re-index after edit");
        assert_eq!(res3.indexed_files, 1);
        assert_eq!(res3.skipped_unchanged, 2);
        assert_eq!(res3.stale_symbols_removed, 1);

        // Old legacy symbol is gone
        assert!(embedded
            .get(ns, "sym:scripts/worker.py#def:legacy_step")
            .unwrap()
            .is_none());
        // New symbol exists
        assert!(embedded
            .get(ns, "sym:scripts/worker.py#def:new_step")
            .unwrap()
            .is_some());
    }

    // ── `references` edges: ownership (R3) and cost (R4) ───────────────────

    /// `(target, weight)` of the forward `references` edges of symbol `key`.
    fn reference_targets(embedded: &Embedded, ns: &str, key: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == EDGE_REFERENCES)
            .map(|e| (e.target, e.weight))
            .collect()
    }

    /// Every `kind=symbol` record of the namespace (one page, test-sized).
    fn symbol_records(embedded: &Embedded, ns: &str) -> Vec<MemoryRecord> {
        embedded
            .list(
                ns,
                MemoryListOptions {
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "kind".into(),
                        op: FilterOp::Eq,
                        value: SdkValue::String("symbol".into()),
                    }]),
                    limit: 100_000,
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .expect("list")
            .records
    }

    #[test]
    fn symbol_records_are_derived_from_their_file() {
        use std::fs;
        use vantadb::sdk::ConfidenceClass;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn one() {}\npub struct Two;\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_derived_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        // The file record is the direct observation of the file: asserted.
        let file = embedded
            .get(ns, "file:a.rs")
            .expect("get file")
            .expect("file record");
        assert_eq!(
            file.confidence_class,
            ConfidenceClass::Asserted,
            "the file record is the direct observation of the file"
        );
        assert!(
            file.derived_from.is_empty(),
            "an asserted record declares no parents"
        );

        // Every symbol is computed from its file: derived, parent = file key.
        let symbols = symbol_records(&embedded, ns);
        assert_eq!(symbols.len(), 2, "both symbols are listed: {symbols:?}");
        for record in &symbols {
            assert_eq!(
                record.confidence_class,
                ConfidenceClass::Derived,
                "{} must be derived from its file",
                record.key
            );
            assert_eq!(
                record.derived_from,
                vec!["file:a.rs".to_string()],
                "{} must declare its file record as parent",
                record.key
            );
        }
    }

    /// Count of forward `references` edges in the namespace.
    fn reference_edge_count(embedded: &Embedded, ns: &str) -> usize {
        symbol_records(embedded, ns)
            .iter()
            .map(|record| {
                embedded
                    .get_node(record.node_id)
                    .expect("node")
                    .expect("node exists")
                    .edges
                    .iter()
                    .filter(|e| !e.reverse && e.label == EDGE_REFERENCES)
                    .count()
            })
            .sum()
    }

    #[test]
    fn references_are_removed_when_the_call_disappears() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn callee() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn caller() {\n    callee();\n}\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_refs_removed_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");

        let callee = embedded
            .get(ns, "sym:a.rs#fn:callee")
            .unwrap()
            .expect("callee");
        let caller_id = embedded
            .get(ns, "sym:b.rs#fn:caller")
            .unwrap()
            .expect("caller")
            .node_id;
        let targets = reference_targets(&embedded, ns, "sym:b.rs#fn:caller");
        assert_eq!(targets.len(), 1, "caller references callee: {targets:?}");
        assert_eq!(targets[0].0, callee.node_id);
        assert!(
            targets[0].1 < 1.0,
            "a heuristic reference must declare its confidence, never claim 1.0"
        );

        // The call disappears; `callee` is still declared in a.rs (unchanged).
        fs::write(root.join("b.rs"), "pub fn caller() {}\n").unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");

        assert!(
            reference_targets(&embedded, ns, "sym:b.rs#fn:caller").is_empty(),
            "the file owns its out-edges: they are rebuilt, not accumulated (FIND-1026)"
        );
        let callers = embedded
            .graph_bfs(
                &[callee.node_id],
                1,
                vantadb::graph::TraversalDirection::Reverse,
            )
            .unwrap();
        assert!(
            !callers.contains(&caller_id),
            "the reverse half must be gone too: {callers:?}"
        );
    }

    #[test]
    fn references_are_not_duplicated_across_two_changed_files() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn shared_fn() {}\n").unwrap();
        fs::write(
            root.join("b.rs"),
            "pub fn b_caller() {\n    shared_fn();\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("c.rs"),
            "pub fn c_caller() {\n    shared_fn();\n}\n",
        )
        .unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_refs_dup_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        assert_eq!(
            reference_targets(&embedded, ns, "sym:b.rs#fn:b_caller").len(),
            1
        );
        assert_eq!(
            reference_targets(&embedded, ns, "sym:c.rs#fn:c_caller").len(),
            1
        );

        // All three files change in the SAME pass (a.rs too, so the target is
        // part of the pass as well): each file removes its own edges before
        // rebuilding them.
        fs::write(
            root.join("a.rs"),
            "pub fn shared_fn() {\n    let _ = 0;\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("b.rs"),
            "pub fn b_caller() {\n    shared_fn();\n    let _ = 1;\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("c.rs"),
            "pub fn c_caller() {\n    shared_fn();\n    let _ = 2;\n}\n",
        )
        .unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");

        assert_eq!(
            reference_targets(&embedded, ns, "sym:b.rs#fn:b_caller").len(),
            1,
            "a re-index must not duplicate A→B (add_edge does not deduplicate)"
        );
        assert_eq!(
            reference_targets(&embedded, ns, "sym:c.rs#fn:c_caller").len(),
            1
        );
        let shared = embedded
            .get(ns, "sym:a.rs#fn:shared_fn")
            .unwrap()
            .expect("shared_fn");
        let reverse = embedded
            .get_node(shared.node_id)
            .unwrap()
            .expect("node")
            .edges
            .iter()
            .filter(|e| e.reverse && e.label == EDGE_REFERENCES)
            .count();
        assert_eq!(reverse, 2, "one reverse half per caller, not four");
    }

    #[test]
    fn references_see_symbols_from_unchanged_files() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn declared_in_a() {}\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_refs_cross_file_ns";
        index_repo(&embedded, ns, root, 100).expect("index a.rs alone");

        // z.rs arrives in a LATER pass: a.rs is unchanged, so its symbols are
        // not part of this pass at all.
        fs::write(
            root.join("z.rs"),
            "pub fn z_caller() {\n    declared_in_a();\n}\n",
        )
        .unwrap();
        index_repo(&embedded, ns, root, 100).expect("index z.rs");

        let a = embedded
            .get(ns, "sym:a.rs#fn:declared_in_a")
            .unwrap()
            .expect("declared_in_a");
        let z = embedded
            .get(ns, "sym:z.rs#fn:z_caller")
            .unwrap()
            .expect("z_caller");
        let callers = embedded
            .graph_bfs(&[a.node_id], 1, vantadb::graph::TraversalDirection::Reverse)
            .unwrap();
        assert!(
            callers.contains(&z.node_id),
            "the name index spans the whole namespace, not only the pass: {callers:?}"
        );
    }

    #[test]
    fn large_tree_does_not_blow_up() {
        use std::fs;

        // Measured (debug, in-memory engine, Windows): 120 files × 20 symbols
        // index in ~1.2 s; the previous O(S²) text-in-RAM pass took ~6.0 s on
        // the same tree (FIND-1029).
        const FILES: usize = 120;
        const SYMBOLS: usize = 20;
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // File f defines `sym_f_s`; each symbol calls the symbol of the same
        // position in the next file, so every symbol owns exactly one edge.
        for f in 0..FILES {
            let mut src = String::new();
            for s in 0..SYMBOLS {
                src.push_str(&format!(
                    "pub fn sym_{f}_{s}() {{\n    sym_{}_{s}();\n}}\n",
                    (f + 1) % FILES
                ));
            }
            fs::write(root.join(format!("f{f}.rs")), src).unwrap();
        }

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_refs_scale_ns";
        let started = std::time::Instant::now();
        let report = index_repo(&embedded, ns, root, 500).expect("index");
        let elapsed = started.elapsed();
        eprintln!(
            "large_tree_does_not_blow_up: {FILES} files × {SYMBOLS} symbols indexed in {elapsed:?}"
        );

        assert_eq!(report.indexed_files, FILES);
        assert_eq!(report.symbols_indexed, FILES * SYMBOLS);
        assert_eq!(
            reference_edge_count(&embedded, ns),
            FILES * SYMBOLS,
            "exactly one reference edge per symbol"
        );
        assert!(
            symbol_records(&embedded, ns)
                .iter()
                .all(|record| reference_targets(&embedded, ns, &record.key)
                    .iter()
                    .all(|(_, weight)| *weight < 1.0)),
            "every heuristic reference declares a confidence below 1.0"
        );
    }

    #[test]
    fn tsx_files_are_indexed_with_the_tsx_grammar() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // JSX text that starts a line with `function fake() {}`: the TSX
        // grammar treats it as text, the fallback scanner would emit `fake`
        // (and the plain TS grammar would fail on the JSX and fall back).
        fs::write(
            root.join("app.tsx"),
            "export function App() {\n    return (\n        <div>\n            function fake() {}\n        </div>\n    );\n}\n",
        )
        .unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_tsx_ns";
        let report = index_repo(&embedded, ns, root, 100).expect("index");
        assert_eq!(report.indexed_files, 1);
        assert!(
            embedded
                .get(ns, "sym:app.tsx#function:App")
                .unwrap()
                .is_some(),
            "the component must be indexed"
        );
        assert!(
            embedded
                .get(ns, "sym:app.tsx#function:fake")
                .unwrap()
                .is_none(),
            "JSX text is not a symbol: .tsx must use the TSX grammar, not the fallback"
        );
    }
}
