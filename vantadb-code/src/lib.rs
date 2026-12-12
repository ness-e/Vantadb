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
//! reserved for a compiler-grade resolution. A file owns its outgoing edges:
//! they are dropped and rebuilt on every re-index, so a vanished call leaves no
//! ghost and no pair is ever duplicated (FIND-1026, FIND-1029).
//!
//! On top of that fallback, `calls` edges are resolved from the call sites the
//! tree-sitter chunker finds (`call_expression` in Rust/TS, `call` in Python):
//! the AST proves the call, so a name in a comment, a string or a macro
//! invocation is never one (FIND-1076). The callee is resolved deterministically
//! against the same name indexes (`self.m()` inside `impl T` → `T::m`, a type
//! receiver → `Type::m`, otherwise the bare name); only a UNIQUE candidate
//! becomes an edge, with weight [`CALL_CONFIDENCE`], and every `calls` edge
//! declares its resolution in the evidence sidecar of the engine
//! (`put_edge_evidence`). Several candidates leave no edge: the ambiguity is
//! kept as evidence on the existing `references` edges instead of collapsing
//! into a guess.
//!
//! An optional SCIP import (`scip_import::import_scip`, env
//! [`scip_import::SCIP_INDEX_ENV`]) runs offline after indexing and upgrades
//! the `references` edges a compiler or language server resolved exactly to
//! weight `1.0` with `scip` evidence (FIND-1090). It never guesses: an
//! occurrence that does not map uniquely on both sides creates no edge.

mod chunker;
mod repo_map;
mod scip_import;
mod watch;

pub use scip_import::{
    import_scip, import_scip_from_env, ScipImportReport, SCIP_CONFIDENCE, SCIP_INDEX_ENV,
};
pub use watch::{watch_repo, watch_repo_sync, WatchReport, WatchSyncReport};

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use vantadb::sdk::Value as SdkValue;
use vantadb::sdk::{
    ConfidenceClass, EdgeEvidence, Embedded, EvidenceCandidate, EvidenceOrigin, EvidenceSpan,
    FilterOp, MemoryFilterItem, MemoryInput, MemoryListOptions, MemoryRecord,
};

/// Errors from the indexing pipeline.
#[derive(Debug)]
pub enum IndexError {
    /// A filesystem path cannot be read or is invalid: the index root, or the
    /// optional SCIP index file (unreadable or not a SCIP index).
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
/// Directories never walked (build outputs, VCS, package stores, virtualenvs).
const DENY_DIRS: [&str; 14] = [
    "target",
    "node_modules",
    ".git",
    "dist",
    "build",
    ".next",
    "__pycache__",
    ".venv",
    "venv",
    "site-packages",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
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
/// O(S²) pass. `4`: `imports` file→file edges and PageRank ranks joined the
/// index, so the previous generation must rebuild them once. `5`: `calls`
/// edges are resolved from tree-sitter call sites (FIND-1076), so the previous
/// generation (references only) must be rebuilt once with the new extractor.
/// `6`: `tested_by` edges project the resolved `calls` of the test symbols
/// (FIND-1077), so the previous generation must rebuild once. `7`: `route`
/// symbols (Axum/Express/Django registrations) and their `handles` edges
/// (FIND-1069) join the index, so the previous generation must rebuild once.
/// `8`: the Tauri bridge (`#[tauri::command]` ↔ `invoke('name')`) adds
/// `invokes` edges and a `tauri_command` symbol marker (FIND-1070), so the
/// previous generation must rebuild once.
pub const CHUNKER_VERSION: &str = "9";
/// Edge label between a file record and its symbols.
const EDGE_DEFINES: &str = "defines";
/// Edge label between referencing symbols.
const EDGE_REFERENCES: &str = "references";
/// Edge label of a resolved call (symbol → symbol).
const EDGE_CALLS: &str = "calls";
/// Edge label from a test symbol to the code it calls (test → code, one hop
/// over the resolved `calls`; FIND-1077).
const EDGE_TESTED_BY: &str = "tested_by";
/// Edge label from a route symbol to the handler it dispatches to (FIND-1069).
const EDGE_HANDLES: &str = "handles";
/// Edge label from the TS/JS symbol that calls `invoke('name')` to the Rust
/// `#[tauri::command]` symbol it names (Tauri IPC bridge, FIND-1070).
const EDGE_INVOKES: &str = "invokes";
/// Edge label from a type to a trait it implements (`impl Trait for Type`,
/// TS `implements`), FIND-1098.
const EDGE_IMPLEMENTS: &str = "implements";
/// Edge label from a type to a type/trait/interface it extends (TS/Py class
/// bases, Rust super-traits), FIND-1098.
const EDGE_EXTENDS: &str = "extends";
/// Edge label between a file and a file it imports (resolved, deterministic).
const EDGE_IMPORTS: &str = "imports";
/// Weight of a resolved `imports` edge: the module resolution is deterministic
/// (the target file exists at a resolved path), so unlike a heuristic
/// `references` edge this one can declare full confidence.
const IMPORT_CONFIDENCE: f32 = 1.0;
/// Weight of a heuristic `references` edge: the confidence of an identifier
/// match, NOT a calibrated probability. `1.0` would claim a compiler-grade
/// resolution; even the AST-based `calls` pass declares [`CALL_CONFIDENCE`]
/// (name resolution, no type information), never full confidence.
const REFERENCE_CONFIDENCE: f32 = 0.5;
/// Weight of a `calls` edge resolved from a call site by a UNIQUE name match:
/// the callee is proven to be called by the syntax, but its target is resolved
/// by name, not by types (no type information of the receiver), so it stays
/// below the full confidence that only a compiler-grade resolution (SCIP,
/// FIND-1090) could declare.
const CALL_CONFIDENCE: f32 = 0.8;
/// Weight of a `tested_by` edge: it inherits the `calls` resolution
/// ([`CALL_CONFIDENCE`]) because the link is exactly a resolved call seen from
/// the test side; detecting the test adds no uncertainty of its own.
const TESTED_BY_CONFIDENCE: f32 = CALL_CONFIDENCE;
/// Weight of a `handles` edge resolved from a literal route registration by a
/// UNIQUE name match: the AST proves the registration, but the handler target
/// is resolved by name (no type information), so it declares the same
/// confidence as a resolved call, never full confidence.
const ROUTE_CONFIDENCE: f32 = CALL_CONFIDENCE;
/// Weight of an `invokes` edge (Tauri bridge): the AST proves the literal
/// `invoke('name')` and a UNIQUE command name chose the target, but the name is
/// resolved across the namespace without type information of the IPC glue, so
/// it declares the same confidence as a resolved call, never full confidence.
const TAURI_CONFIDENCE: f32 = CALL_CONFIDENCE;
/// Weight of an `implements`/`extends` edge (FIND-1098): the AST proves the
/// declaration (`impl Trait for Type`, `class X extends Y`), but both ends are
/// resolved by bare name without type information, so it declares the same
/// confidence as a resolved call, never full confidence.
const INHERITANCE_CONFIDENCE: f32 = CALL_CONFIDENCE;
/// Max lines scanned above/inside a symbol looking for its attributes.
const MAX_ATTRIBUTE_SCAN_LINES: usize = 12;
/// File-record metadata key of the import specs that did not resolve when the
/// file was indexed. A later pass retries them against its updated file map, so
/// a target that appears afterwards resolves the edge without re-indexing the
/// importer (FIND-1079).
const META_UNRESOLVED_IMPORTS: &str = "unresolved_imports";
/// Symbol metadata marker: the symbol is a `#[tauri::command]` function, so a
/// literal `invoke('name')` may resolve to it. It lives in the record (not only
/// in the pass) because the content-hash skip leaves its file unread.
const META_TAURI_COMMAND: &str = "tauri_command";
/// Bare symbol name → node ids, for the whole namespace (names and ids only:
/// payload text never enters this index).
type SymbolNameIndex = HashMap<String, Vec<u128>>;

/// Qualified symbol name (`Type::method`) → node ids. Kept apart from
/// [`SymbolNameIndex`] so the reference heuristic (which matches single
/// identifier tokens, never `::`) sees exactly what it saw before, while the
/// call resolver can turn `self.m()` into `T::m` (FIND-1076).
type SymbolQualifiedIndex = HashMap<String, Vec<u128>>;

/// The two namespace-wide name indexes the reference and call passes read.
#[derive(Default)]
struct SymbolIndexes {
    /// Bare name → ids (the reference heuristic).
    bare: SymbolNameIndex,
    /// Qualified name → ids (the call resolver).
    qualified: SymbolQualifiedIndex,
    /// Registered Tauri command name → ids (the Rust half of the bridge).
    tauri: SymbolNameIndex,
}

/// One module reference extracted from a source file, before resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportSpec {
    /// Raw module path/specifier (`crate::sdk::api`, `a.b`, `./helper`).
    pub module: String,
    /// Language family, which decides how the module path is resolved.
    pub kind: ImportKind,
}

/// One call site extracted from the AST, before resolution.
///
/// It is what the tree knows for sure: the callee as written, the receiver
/// expression when the syntax exposes it (`self.m()`, `Type::m()`, `x.m()`),
/// and the line. Whether a *symbol* named `callee` exists is decided later by
/// the resolver, against the namespace name indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallSite {
    /// Last segment of the callee as written (`m` in `self.m()`, `foo` in `foo()`).
    pub callee: String,
    /// Receiver text when present (`self`, `Type`, `x`): the resolver prefers
    /// the qualified name `Receiver::callee` before falling back to the name.
    pub receiver: Option<String>,
    /// 1-based line of the call.
    pub line: usize,
}

/// Which inheritance relation a declaration states (FIND-1098).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InheritanceKind {
    /// `impl Trait for Type` / TS `implements` (derived → trait).
    Implements,
    /// TS/Py `extends`/bases, Rust super-traits (derived → base).
    Extends,
}

/// One inheritance declaration extracted from the AST, before resolution.
///
/// The derived type is named as written in the declaration and the base is the
/// LAST segment of the base type as written (`fmt::Display` → `Display`,
/// `mod.Base` → `Base`): whether symbols with those names exist — and which
/// ones — is decided later by the resolver against the namespace name indexes,
/// exactly like a call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InheritanceSite {
    /// Bare name of the derived type (`Foo` in `impl Bar for Foo`).
    pub derived: String,
    /// Bare (last-segment) name of the base type/trait.
    pub base: String,
    /// Which relation the declaration states.
    pub kind: InheritanceKind,
    /// 1-based line of the declaration.
    pub line: usize,
}

/// One route registration extracted from the AST, before symbol creation.
///
/// A route is a named endpoint of a program: the URL it answers and the
/// handler it dispatches to. Only a literal URL is ever recorded, and the
/// handler is a name as written (whether a symbol with that name exists is
/// decided later, against the namespace name indexes, exactly like a call).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RouteSite {
    /// URL literal of the route (always a string literal, never a dynamic
    /// expression: `format!`/template/f-string paths are not routes).
    pub url: String,
    /// Handler name as the registration writes it (last segment), `None` when
    /// the registration names no handler (middleware, `include(...)`, closure).
    pub handler: Option<String>,
    /// 1-based first line of the registration.
    pub line_start: usize,
    /// 1-based last line of the registration.
    pub line_end: usize,
    /// Verbatim source of the registration (the route symbol payload).
    pub text: String,
    /// Framework family that produced it (the caller decides by file
    /// convention: Django `path()` is only a route in a URLconf).
    pub framework: RouteFramework,
}

/// Framework family of a route registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RouteFramework {
    /// Axum (Rust): `.route("/x", get(handler))`.
    Axum,
    /// Express (TS/JS): `app.get("/x", handler)`.
    Express,
    /// Django (Python): `path("x", view)`.
    Django,
}

/// One `#[tauri::command]` function extracted from the AST, before it is mapped
/// to its symbol record.
///
/// Tauri names a command after the bare function name and ignores the module
/// path (`commands::greet` is invoked as `greet`), so the site carries the name
/// as registered plus the function span that identifies its symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TauriCommandSite {
    /// Registered command name (bare function name).
    pub name: String,
    /// 1-based first line of the annotated function.
    pub line_start: usize,
    /// 1-based last line of the annotated function.
    pub line_end: usize,
}

/// One literal `invoke('name')` call site of a TS/JS file, before resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TauriInvokeSite {
    /// Command name as written in the literal.
    pub command: String,
    /// 1-based line of the call.
    pub line: usize,
}

/// How an [`ImportSpec`] module path is interpreted during resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportKind {
    /// Rust `use` path (`crate::a::b`, `super::x`, `a::b`).
    Rust,
    /// Rust `mod name;` declaration (always relative to the current module).
    RustMod,
    /// Python dotted module; `level` = leading dots of a relative import.
    Python { level: usize },
    /// JS/TS module specifier (`./helper`, `../pkg`, `pkg`).
    Js,
}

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

    // Namespace-wide name indexes: the reference heuristic matches bare names
    // against every live symbol, unchanged files included (FIND-1026), and the
    // call resolver uses the qualified ones (FIND-1076). No payload text is
    // held (FIND-1029).
    let mut symbol_indexes = load_symbol_name_index(embedded, namespace)?;
    // Every surviving `file:` record by repo path: the file map both the
    // `imports` resolution and the PageRank projection read. Loaded AFTER the
    // orphan sweep so no edge is ever aimed at a record this pass deletes.
    let mut file_records = load_file_records(embedded, namespace)?;
    // Keys of the symbols (re)written this pass. Their text is matched in the
    // reference pass, once every file is indexed: a symbol may reference one
    // declared in a file indexed later in the same pass.
    let mut pending_references: Vec<String> = Vec::new();
    // Call sites of the symbols (re)written this pass, by caller node id and
    // caller name. Resolved after the loop against the final name indexes: a
    // callee may live in a file indexed later. `BTreeMap` on purpose: the
    // resolution writes edges and must never follow `HashMap` iteration order.
    let mut pending_calls: BTreeMap<u128, (String, Vec<CallSite>)> = BTreeMap::new();
    // `(file node id, path, imports)` of every (re)indexed file: resolved
    // after the loop, when the file map includes files indexed later.
    let mut pending_imports: Vec<(u128, String, Vec<ImportSpec>)> = Vec::new();
    // Node ids of the test symbols (re)indexed this pass: after the call pass
    // their resolved `calls` are projected into `tested_by` edges (FIND-1077).
    // `BTreeSet` on purpose: the projection writes edges in a stable order.
    let mut test_symbols: BTreeSet<u128> = BTreeSet::new();
    // `(handler name, line)` of every route symbol (re)indexed this pass, by
    // route node id. Resolved after the loop against the final name indexes (a
    // handler may live in a file indexed later). `BTreeMap` on purpose: the
    // resolution writes edges and must never follow `HashMap` iteration order.
    let mut pending_handlers: BTreeMap<u128, (String, usize)> = BTreeMap::new();
    // `invoke('name')` sites of the (re)indexed TS/JS symbols, by invoker node
    // id. Resolved after the loop against the namespace-wide command registry
    // (the command may live in a file indexed later or skipped by hash).
    // `BTreeMap` on purpose: the resolution writes edges in a stable order.
    let mut pending_invokes: BTreeMap<u128, Vec<TauriInvokeSite>> = BTreeMap::new();
    // Inheritance declarations of the (re)indexed files (FIND-1098): the
    // derived symbol id when this file declares it, `None` when it lives in
    // another file (resolved post-loop by unique bare name, like a call).
    let mut pending_inheritance: Vec<(Option<u128>, InheritanceSite)> = Vec::new();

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
                // The hash proves the CONTENT is unchanged: refresh a missing
                // or mtime-only stale stamp so the layer-1 warning of
                // `code_status` stays actionable (see `refresh_file_stamp`).
                if let Some(healed) = refresh_file_stamp(embedded, namespace, record, &meta)? {
                    file_records.insert(rel.clone(), healed);
                }
                continue;
            }
        }

        let lang = detect_language(abs);
        let FileExtraction {
            mut symbols,
            imports,
            calls,
            routes,
            tauri_commands,
            tauri_invokes,
            inheritance,
        } = extract_for_lang(&source, lang);
        // Symbols of the file's own declarations, before route registrations
        // are appended: call-site assignment sees only these, so a call on a
        // registration line stays with the enclosing function instead of
        // being re-attributed to the smaller route span (FIND-1069 review F1).
        let walked_symbols = symbols.len();
        // Route registrations become symbols (kind `route`) at the end of the
        // list. Django `path()` is only a route in a URLconf (`urls.py`): in
        // any other Python file it is an ordinary call and no route is
        // invented from it.
        let routes: Vec<RouteSite> = routes
            .into_iter()
            .filter(|route| route.framework != RouteFramework::Django || is_urlconf(&rel))
            .collect();
        for route in &routes {
            symbols.push(route_symbol(route));
        }
        // Source lines for the test detector: attributes are not part of the
        // emitted symbol (the chunker skips them), so they are read here.
        let lines: Vec<&str> = source.lines().collect();
        if symbols.len() > MAX_SYMBOLS_PER_FILE {
            symbols_truncated = true;
            symbols.truncate(MAX_SYMBOLS_PER_FILE);
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        let keyed: Vec<(String, SymbolChunk)> = symbols
            .iter()
            .map(|sym| (symbol_key(&rel, sym, &mut seen), sym.clone()))
            .collect();
        // Tauri command symbols of this file: the annotated function span
        // identifies its symbol precisely (a bare name alone could be
        // duplicated). Routes are appended after the walked symbols and are
        // endpoints, never commands.
        let command_indexes: HashSet<usize> = tauri_commands
            .iter()
            .filter_map(|site| find_definition(&keyed, &site.name, site.line_start, site.line_end))
            .collect();
        let new_keys: HashSet<&str> = keyed.iter().map(|(k, _)| k.as_str()).collect();
        let old_keys: Vec<String> = existing
            .as_ref()
            .map(|r| metadata_strings(&r.metadata, "symbols"))
            .unwrap_or_default();

        // Reconcile: symbols present before but gone now lose their edge and
        // their record (deterministic keys make the old node id reusable only
        // for keys that survive). A stale symbol also drops its outgoing
        // `references` and `calls` edges before the delete: a vanished
        // definition must not leave half an edge pointing at nothing
        // (FIND-1026, FIND-1076).
        if let Some(record) = &existing {
            for old_key in &old_keys {
                let Some(old) = embedded.get(namespace, old_key)? else {
                    continue;
                };
                if new_keys.contains(old_key.as_str()) {
                    continue;
                }
                remove_outgoing_references(embedded, old.node_id)?;
                remove_outgoing_calls(embedded, old.node_id)?;
                remove_outgoing_tested_by(embedded, old.node_id)?;
                remove_outgoing_handles(embedded, old.node_id)?;
                remove_outgoing_invokes(embedded, old.node_id)?;
                remove_outgoing_inheritance(embedded, old.node_id)?;
                let _ = embedded.remove_edge(record.node_id, old.node_id, EDGE_DEFINES);
                let _ = embedded.delete(namespace, old_key);
                stale_symbols_removed += 1;
                forget_symbol_id(&mut symbol_indexes, old_key, old.node_id);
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
        // Layer-1 freshness stamp: `code_status` compares it against a quick
        // stat to warn when the tree changed since the index, without reading
        // or hashing anything (a mismatch is a hint; the hash is the truth).
        if let Some((size, mtime_ns)) = file_stamp(&meta) {
            file_input
                .metadata
                .insert("size".into(), SdkValue::Int(size));
            file_input
                .metadata
                .insert("mtime_ns".into(), SdkValue::Int(mtime_ns));
        }
        file_input
            .metadata
            .insert("symbol_count".into(), SdkValue::Int(keyed.len() as i64));
        file_input.metadata.insert(
            "symbols".into(),
            SdkValue::ListString(keyed.iter().map(|(k, _)| k.clone()).collect()),
        );

        let mut inputs: Vec<MemoryInput> = Vec::with_capacity(keyed.len() + 1);
        inputs.push(file_input);
        for (symbol_index, (key, sym)) in keyed.iter().enumerate() {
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
            if sym.kind == "route" {
                // The URL is a property of the route node: consumers read it
                // without parsing the key (which may carry a `~N` suffix).
                input
                    .metadata
                    .insert("url".into(), SdkValue::String(sym.name.clone()));
            }
            if command_indexes.contains(&symbol_index) {
                // Declared in the record: the registry of a later pass reads
                // it back even when this file is skipped by content hash.
                input
                    .metadata
                    .insert(META_TAURI_COMMAND.into(), SdkValue::Bool(true));
            }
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

        // Route symbols were appended after the walked symbols, in extraction
        // order: pairing by order ties each registration to its record even
        // when the per-file cap truncated the tail (both keep a prefix).
        let route_indexes = keyed
            .iter()
            .enumerate()
            .filter(|(_, (_, sym))| sym.kind == "route")
            .map(|(index, _)| index);
        for (symbol_index, route) in route_indexes.zip(routes.iter()) {
            if let Some(handler) = &route.handler {
                pending_handlers.insert(
                    records[symbol_index + 1].node_id,
                    (handler.clone(), route.line_start),
                );
            }
        }

        // A symbol owns its outgoing `references`, `calls` and `tested_by`
        // edges: the previous generation is dropped here, AFTER the atomic
        // batch (a failed write keeps them intact), and rebuilt in the
        // reference, call and test-projection passes. This is the
        // no-duplicate guarantee — `add_edge` does not deduplicate on its own
        // (FIND-1026, FIND-1076, FIND-1077).
        for record in records.iter().skip(1) {
            remove_outgoing_edges(
                embedded,
                record.node_id,
                &[
                    EDGE_REFERENCES,
                    EDGE_CALLS,
                    EDGE_TESTED_BY,
                    EDGE_HANDLES,
                    EDGE_INVOKES,
                    EDGE_IMPLEMENTS,
                    EDGE_EXTENDS,
                ],
            )?;
        }
        // Same ownership for `imports`: the old file→file edges are dropped and
        // rebuilt from this pass's extraction, once the whole file map is known.
        remove_outgoing_imports(embedded, file_record.node_id)?;
        pending_imports.push((file_record.node_id, rel.clone(), imports));
        file_records.insert(rel.clone(), file_record.clone());

        // `defines` edges (only for keys that are new, so a surviving edge from
        // the previous generation is not duplicated).
        let old_key_set: HashSet<&str> = old_keys.iter().map(|k| k.as_str()).collect();
        for (symbol_index, ((key, sym), record)) in
            keyed.iter().zip(records.iter().skip(1)).enumerate()
        {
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
            // Register the symbol in the name indexes (lookups dedup ids) and
            // queue its key for the reference pass. A route is an endpoint,
            // not a resolvable name: its URL is not an identifier and must not
            // feed the reference or call passes.
            if sym.kind != "route" {
                let bare = bare_symbol_name(&sym.name);
                // The symbol was just rewritten: its previous Tauri marker (if
                // any) is purged before the current state is registered, so a
                // command that lost its attribute stops being a candidate.
                forget_tauri_id(&mut symbol_indexes.tauri, bare, record.node_id);
                if command_indexes.contains(&symbol_index) {
                    symbol_indexes
                        .tauri
                        .entry(bare.to_string())
                        .or_default()
                        .push(record.node_id);
                }
                symbol_indexes
                    .bare
                    .entry(bare.to_string())
                    .or_default()
                    .push(record.node_id);
                if sym.name.contains("::") {
                    symbol_indexes
                        .qualified
                        .entry(sym.name.clone())
                        .or_default()
                        .push(record.node_id);
                }
                pending_references.push(key.clone());
            }
            symbols_indexed += 1;
        }
        // Call sites belong to the innermost symbol whose span contains them
        // (a call inside a method never leaks to the file or the class). The
        // `records` vector is input-ordered: index 0 is the file, so symbol
        // `i` of `keyed` is `records[i + 1]`. Route symbols are excluded: they
        // are endpoints, not callers (see `walked_symbols`); the bound is
        // clamped because the per-file cap may have truncated the list below
        // the walked count (a file with more walked symbols than the cap).
        let assigned = assign_calls(calls, &keyed[..walked_symbols.min(keyed.len())]);
        // TS/JS: a symbol that registers `it(`/`test(` calls is a test
        // container (the callback itself is not a symbol of its own).
        let mut test_call_owners: HashSet<usize> = HashSet::new();
        if is_ts_lang(lang) {
            for (symbol_index, call) in &assigned {
                if matches!(call.callee.as_str(), "it" | "test") {
                    test_call_owners.insert(*symbol_index);
                }
            }
        }
        let detector = TestDetector {
            lines: &lines,
            test_mods: test_module_spans(&keyed, &lines),
            test_call_owners,
            lang,
        };
        for (symbol_index, call) in assigned {
            pending_calls
                .entry(records[symbol_index + 1].node_id)
                .or_insert_with(|| (keyed[symbol_index].1.name.clone(), Vec::new()))
                .1
                .push(call);
        }
        // `invoke('name')` sites belong to the innermost walked symbol whose
        // span contains them (a route registration is an endpoint, not an
        // invoker). Same bound as calls: the per-file cap may have truncated
        // the list below the walked count.
        for site in tauri_invokes {
            if let Some(symbol_index) =
                assign_line(&keyed[..walked_symbols.min(keyed.len())], site.line)
            {
                pending_invokes
                    .entry(records[symbol_index + 1].node_id)
                    .or_default()
                    .push(site);
            }
        }
        // Test detection: the syntactic markers of the language decide which
        // symbols are tests; their `tested_by` edges are projected from the
        // final `calls` after the loop.
        for (index, ((_, sym), record)) in keyed.iter().zip(records.iter().skip(1)).enumerate() {
            if detector.is_test(sym, index) {
                test_symbols.insert(record.node_id);
            }
        }
        // Inheritance sites (FIND-1098): the derived symbol is matched inside
        // this file first (the common case — a class and its `extends` live
        // together); a cross-file derived type (Rust `impl` in another file)
        // falls back to unique bare-name resolution after the loop.
        for site in inheritance {
            let derived_id = keyed[..walked_symbols.min(keyed.len())]
                .iter()
                .zip(records.iter().skip(1))
                .find(|((_, sym), _)| bare_symbol_name(&sym.name) == site.derived)
                .map(|(_, record)| record.node_id);
            pending_inheritance.push((derived_id, site));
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
        add_reference_edges(
            embedded,
            record.node_id,
            &record.payload,
            &symbol_indexes.bare,
        );
    }

    // Call pass (FIND-1076): resolve every call site of the (re)indexed symbols
    // against the final name indexes and write `calls` edges plus their
    // evidence. Runs after the reference pass so an ambiguous call can leave
    // its candidates on the `references` edges that already exist.
    resolve_calls(embedded, &pending_calls, &symbol_indexes)?;

    // Route pass (FIND-1069): resolve each route handler against the final name
    // indexes and write `handles` edges. Same deterministic strategy as calls:
    // a unique candidate becomes an edge, an ambiguous name never does.
    resolve_handlers(embedded, &pending_handlers, &symbol_indexes)?;

    // Tauri bridge pass (FIND-1070): resolve each literal `invoke('name')`
    // against the namespace-wide registry of `#[tauri::command]` symbols.
    // Same deterministic strategy: a unique command name becomes an edge, an
    // ambiguous or missing one never does.
    resolve_tauri_invokes(embedded, &pending_invokes, &symbol_indexes.tauri)?;

    // Inheritance pass (FIND-1098): resolve each declaration's derived and
    // base names against the final name indexes and write
    // `implements`/`extends` edges. Same deterministic strategy: unique
    // candidates or nothing.
    resolve_inheritance(embedded, &pending_inheritance, &symbol_indexes)?;

    // Test projection (FIND-1077): each detected test gets a `tested_by` edge
    // to every symbol its resolved `calls` reach. Runs after the call pass and
    // reuses its resolution: no name is resolved twice and no target invented.
    link_tested_by(embedded, &test_symbols)?;

    // Import pass: resolve every (re)indexed file's imports against the whole
    // namespace file map (unchanged files included) and add one `imports` edge
    // per distinct target. An import that does not resolve to a file creates
    // no edge: a guessed dependency is worse than a missing one.
    index_imports(embedded, namespace, &pending_imports, &mut file_records)?;

    if !truncated {
        // Ranking and the repo-map are projections of a COMPLETE walk: on a
        // truncated pass the graph is missing files, so neither is recomputed
        // (the previous projection stays, and `truncated` declares it stale).
        // The unresolved retry shares the guard: on a truncated pass the file
        // map may still hold records the sweep has not removed, and resolving
        // a spec against one would drop it for good when the sweep follows.
        retry_unresolved_imports(embedded, namespace, &mut file_records)?;
        let ranks = page_rank_files(embedded, &file_records)?;
        write_file_ranks(embedded, namespace, &mut file_records, &ranks)?;
        write_repo_map(embedded, namespace, root, &file_records)?;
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
                remove_outgoing_calls(embedded, sym.node_id)?;
                remove_outgoing_tested_by(embedded, sym.node_id)?;
                remove_outgoing_handles(embedded, sym.node_id)?;
                remove_outgoing_invokes(embedded, sym.node_id)?;
                remove_outgoing_inheritance(embedded, sym.node_id)?;
                let _ = embedded.delete(namespace, &sym_key);
            }
        }
        // `imports` edges touch two file records: drop the outgoing generation
        // and the incoming halves other files still hold, or the surviving
        // file keeps an edge pointing at a deleted node.
        remove_outgoing_imports(embedded, record.node_id)?;
        remove_incoming_imports(embedded, record.node_id)?;
        if matches!(embedded.delete(namespace, &record.key), Ok(true)) {
            removed += 1;
        }
    }
    Ok(removed)
}

// ── Imports (file → file) ───────────────────────────────────────────────────

/// Load every surviving `kind=file` record of the namespace, by repo path.
///
/// `path` metadata is the record's identity; a record without it falls back to
/// its key (same degradation as `code_files`/`code_watch`).
fn load_file_records(
    embedded: &Embedded,
    namespace: &str,
) -> Result<HashMap<String, MemoryRecord>, IndexError> {
    const PAGE: usize = 500;
    let mut records: HashMap<String, MemoryRecord> = HashMap::new();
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
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .map_err(IndexError::Engine)?;
        for record in page.records {
            if !record.key.starts_with(KEY_FILE_PREFIX) {
                continue;
            }
            let path = metadata_str(&record.metadata, "path")
                .unwrap_or_else(|| record.key[KEY_FILE_PREFIX.len()..].to_string());
            records.insert(path, record);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(records)
}

// ── Layer-1 freshness (stat) ───────────────────────────────────────────────

/// Layer-1 freshness of a namespace: the on-disk `size+mtime` of every walked
/// file against the stamp stored in its `file:` record.
///
/// Cheap (one `stat` per walked file, no reads, no hashing) and read-only: it
/// never deletes records nor re-indexes anything. It is a warning, not a
/// verdict -- an mtime can move without a content change (checkout), and a
/// same-size edit inside one timestamp tick is invisible -- the content hash of
/// [`watch_repo`] remains the truth.
///
/// Declared ceilings: a file the index can never cover (non-UTF-8) stays listed
/// as changed; an oversized or unstattable file is skipped exactly like the
/// index skips it; a record whose mtime cannot be represented (pre-epoch, or
/// past 2262 in ns) has no stamp and stays listed; with `truncated` every count
/// is a lower bound. The `code_watch` report (`files_skipped`) is the
/// authoritative account of what cannot be indexed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskFreshness {
    /// Root directory walked (the one the last complete index pass recorded).
    pub root: String,
    /// Walked files whose stamp matches their record.
    pub unchanged: usize,
    /// Files `code_watch sync` would revisit (sorted, `/`-separated): stamp
    /// mismatch, no record yet, or a record with no stamp (freshness cannot
    /// be proven by stat alone).
    pub changed: Vec<String>,
    /// `file:` records whose path left the walked tree (deleted/renamed).
    /// Empty when the walk was truncated: unvisited files are not missing.
    pub missing: Vec<String>,
    /// The walk hit its cap: `changed`/`missing` are lower bounds.
    pub truncated: bool,
}

impl DiskFreshness {
    /// Files that may have changed since the index: `changed` + `missing`.
    pub fn stale_count(&self) -> usize {
        self.changed.len() + self.missing.len()
    }
}

/// Outcome of the layer-1 freshness check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskCheck {
    /// The namespace has no recorded root (nothing indexed, or a truncated
    /// pass): nothing to compare against, so no freshness is claimed.
    Unknown,
    /// The stat comparison ran.
    Checked(DiskFreshness),
    /// A root is recorded but the tree cannot be read (moved, deleted,
    /// permissions): reported as-is, never treated as fresh.
    Unreachable { root: String, error: String },
}

/// Detect whether the tree behind `namespace` changed since the index, judging
/// by `size+mtime` only (layer 1).
///
/// Read-only: it stats the walked files and compares them with the stamps of
/// the `file:` records; it never reads a file, deletes a record nor re-indexes.
/// The root is the one the last complete index pass recorded in the
/// namespace's repo-map record ([`DiskCheck::Unknown`] when there is none:
/// nothing indexed, or a truncated pass). An unreadable root is reported as
/// [`DiskCheck::Unreachable`], not as an error: a status tool must answer.
pub fn check_disk_freshness(embedded: &Embedded, namespace: &str) -> Result<DiskCheck, IndexError> {
    let Some(root) = indexed_root(embedded, namespace)? else {
        return Ok(DiskCheck::Unknown);
    };
    let root_str = root.to_string_lossy().into_owned();
    if let Err(e) = std::fs::read_dir(&root) {
        return Ok(DiskCheck::Unreachable {
            root: root_str,
            error: format!("cannot read directory {root:?}: {e}"),
        });
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut truncated = false;
    collect_source_files(&root, &mut files, &mut truncated, MAX_MAX_FILES);
    let walked: HashSet<String> = files.iter().map(|abs| rel_path(&root, abs)).collect();
    let records = load_file_records(embedded, namespace)?;

    let mut changed: Vec<String> = Vec::new();
    let mut unchanged = 0usize;
    for abs in &files {
        // Mirror the indexing pass: an oversized or unreadable file is never
        // indexed, so it is not claimed changed either.
        let Ok(meta) = std::fs::metadata(abs) else {
            continue;
        };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let rel = rel_path(&root, abs);
        let stored = records
            .get(&rel)
            .and_then(|record| record_stamp(&record.metadata));
        match (file_stamp(&meta), stored) {
            (Some(disk), Some(record)) if disk == record => unchanged += 1,
            _ => changed.push(rel),
        }
    }
    changed.sort();

    let mut missing: Vec<String> = if truncated {
        Vec::new()
    } else {
        records
            .keys()
            .filter(|path| !walked.contains(*path))
            .cloned()
            .collect()
    };
    missing.sort();

    Ok(DiskCheck::Checked(DiskFreshness {
        root: root_str,
        unchanged,
        changed,
        missing,
        truncated,
    }))
}

/// Root recorded by the last complete index pass, read from the namespace's
/// repo-map record (`None` when the namespace has none).
fn indexed_root(embedded: &Embedded, namespace: &str) -> Result<Option<PathBuf>, IndexError> {
    let map_namespace = repo_map::repo_map_namespace(namespace);
    let record = embedded
        .get(&map_namespace, repo_map::REPO_MAP_KEY)
        .map_err(IndexError::Engine)?;
    Ok(record
        .and_then(|record| metadata_str(&record.metadata, "root"))
        .map(PathBuf::from))
}

/// `(size, mtime in ns since the epoch)` of a file: the layer-1 stamp stored in
/// its `file:` record. `None` when the mtime cannot be read.
fn file_stamp(meta: &std::fs::Metadata) -> Option<(i64, i64)> {
    let mtime = meta.modified().ok()?;
    let nanos = mtime.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((i64::try_from(meta.len()).ok()?, i64::try_from(nanos).ok()?))
}

/// The layer-1 stamp stored in a record, `None` when it has none (an index
/// built before stamps existed).
fn record_stamp(meta: &vantadb::sdk::MemoryMetadata) -> Option<(i64, i64)> {
    match (meta.get("size"), meta.get("mtime_ns")) {
        (Some(SdkValue::Int(size)), Some(SdkValue::Int(mtime_ns))) => Some((*size, *mtime_ns)),
        _ => None,
    }
}

/// Re-stamp a hash-skipped `file:` record when its stamp is missing or differs
/// from disk.
///
/// The caller just proved the CONTENT is unchanged (hash equality), so the
/// record is updated to the verified state: without it, a checkout that only
/// touches mtimes would keep [`check_disk_freshness`] warning forever with
/// nothing for `code_watch sync` to fix. Returns the rewritten record (`None`
/// when the stamp was already current) so the pass keeps its in-memory file
/// map consistent with the store (the rank projection rewrites from it).
fn refresh_file_stamp(
    embedded: &Embedded,
    namespace: &str,
    record: &MemoryRecord,
    meta: &std::fs::Metadata,
) -> Result<Option<MemoryRecord>, IndexError> {
    let Some(stamp) = file_stamp(meta) else {
        return Ok(None);
    };
    if record_stamp(&record.metadata) == Some(stamp) {
        return Ok(None);
    }
    let mut metadata = record.metadata.clone();
    metadata.insert("size".into(), SdkValue::Int(stamp.0));
    metadata.insert("mtime_ns".into(), SdkValue::Int(stamp.1));
    let mut input = MemoryInput::new(namespace, record.key.clone(), record.payload.clone());
    input.metadata = metadata;
    let written = embedded.put(input).map_err(IndexError::Engine)?;
    Ok(Some(written))
}

/// Resolve the imports of every (re)indexed file against the namespace file map
/// and add one `imports` edge per distinct target.
///
/// The edge points importer → imported: an import is a dependency of the file
/// that declares it. Unresolved imports add nothing (no guessed edges): they are
/// stored in the file record metadata ([`META_UNRESOLVED_IMPORTS`]) so a later
/// pass retries them once their target appears (FIND-1079,
/// [`retry_unresolved_imports`]).
fn index_imports(
    embedded: &Embedded,
    namespace: &str,
    pending: &[(u128, String, Vec<ImportSpec>)],
    files: &mut HashMap<String, MemoryRecord>,
) -> Result<(), IndexError> {
    if pending.is_empty() {
        return Ok(());
    }
    let file_nodes: HashMap<String, u128> = files
        .iter()
        .map(|(path, record)| (path.clone(), record.node_id))
        .collect();
    for (src_id, importer, specs) in pending {
        let mut targets: HashSet<u128> = HashSet::new();
        let mut unresolved: Vec<String> = Vec::new();
        for spec in specs {
            match resolve_import(importer, spec, &file_nodes) {
                Some(path) => {
                    if let Some(target) = file_nodes.get(&path) {
                        targets.insert(*target);
                    }
                }
                None => {
                    let encoded = encode_import_spec(spec);
                    if !unresolved.contains(&encoded) {
                        unresolved.push(encoded);
                    }
                }
            }
        }
        targets.remove(src_id);
        for target in targets {
            embedded
                .add_edge(*src_id, target, EDGE_IMPORTS, Some(IMPORT_CONFIDENCE), None)
                .map_err(IndexError::Engine)?;
        }
        set_unresolved_imports(embedded, namespace, files, importer, &unresolved)?;
    }
    Ok(())
}

/// Retry the imports stored as unresolved by earlier passes against the file
/// map of this one (FIND-1079): a target that appeared later resolves the
/// importer's edge without re-reading or re-indexing the importer.
///
/// Cost is O(unresolved stored) resolutions, never O(files × imports): only the
/// specs kept in the file records are attempted. The pass still scans the file
/// records and orders the paths (O(files log files)) to keep its writes
/// deterministic. A spec that still does not resolve stays stored for the next
/// pass; a resolved one is dropped. The outgoing edge set is read before adding
/// so a retry can never duplicate an edge (`add_edge` does not deduplicate).
fn retry_unresolved_imports(
    embedded: &Embedded,
    namespace: &str,
    files: &mut HashMap<String, MemoryRecord>,
) -> Result<(), IndexError> {
    let file_nodes: HashMap<String, u128> = files
        .iter()
        .map(|(path, record)| (path.clone(), record.node_id))
        .collect();
    // Deterministic order: writes are version bumps and must not follow
    // HashMap iteration.
    let mut paths: Vec<String> = files.keys().cloned().collect();
    paths.sort();
    for path in paths {
        let Some(record) = files.get(&path) else {
            continue;
        };
        let stored = metadata_strings(&record.metadata, META_UNRESOLVED_IMPORTS);
        if stored.is_empty() {
            continue;
        }
        let mut remaining: Vec<String> = Vec::new();
        let mut resolved: Vec<u128> = Vec::new();
        for encoded in &stored {
            // Unknown tag: written by another generation; ignore, never misread.
            let Some(spec) = decode_import_spec(encoded) else {
                continue;
            };
            match resolve_import(&path, &spec, &file_nodes) {
                Some(target_path) => {
                    if let Some(target) = file_nodes.get(&target_path) {
                        if *target != record.node_id {
                            resolved.push(*target);
                        }
                    }
                }
                None => remaining.push(encoded.clone()),
            }
        }
        if remaining.len() == stored.len() {
            continue; // nothing resolved: no write
        }
        resolved.sort_unstable();
        resolved.dedup();
        if !resolved.is_empty() {
            let existing: HashSet<u128> = embedded
                .get_node(record.node_id)?
                .map(|node| {
                    node.edges
                        .iter()
                        .filter(|edge| !edge.reverse && edge.label == EDGE_IMPORTS)
                        .map(|edge| edge.target)
                        .collect()
                })
                .unwrap_or_default();
            for target in resolved {
                if existing.contains(&target) {
                    continue;
                }
                embedded
                    .add_edge(
                        record.node_id,
                        target,
                        EDGE_IMPORTS,
                        Some(IMPORT_CONFIDENCE),
                        None,
                    )
                    .map_err(IndexError::Engine)?;
            }
        }
        set_unresolved_imports(embedded, namespace, files, &path, &remaining)?;
    }
    Ok(())
}

/// Text form of an [`ImportSpec`] in file metadata: `{tag}:{module}`, with the
/// leading-dot level of a Python relative import between tag and module
/// (`python:2:a.b`). The module never contains the first `:` (Rust paths use
/// `::`, which stays in the module part).
fn encode_import_spec(spec: &ImportSpec) -> String {
    match spec.kind {
        ImportKind::Rust => format!("rust:{}", spec.module),
        ImportKind::RustMod => format!("mod:{}", spec.module),
        ImportKind::Python { level } => format!("python:{level}:{}", spec.module),
        ImportKind::Js => format!("js:{}", spec.module),
    }
}

/// Inverse of [`encode_import_spec`]; `None` for an unknown tag (a record
/// written by another generation is ignored, never misread).
fn decode_import_spec(encoded: &str) -> Option<ImportSpec> {
    let (tag, rest) = encoded.split_once(':')?;
    let (kind, module) = match tag {
        "rust" => (ImportKind::Rust, rest),
        "mod" => (ImportKind::RustMod, rest),
        "js" => (ImportKind::Js, rest),
        "python" => {
            let (level, module) = rest.split_once(':')?;
            (
                ImportKind::Python {
                    level: level.parse().ok()?,
                },
                module,
            )
        }
        _ => return None,
    };
    Some(ImportSpec {
        module: module.to_string(),
        kind,
    })
}

/// Persist (or clear) the unresolved import list of a file record. Nothing is
/// written when the stored list already matches, so a no-op pass stays a no-op.
fn set_unresolved_imports(
    embedded: &Embedded,
    namespace: &str,
    files: &mut HashMap<String, MemoryRecord>,
    path: &str,
    unresolved: &[String],
) -> Result<(), IndexError> {
    let Some(record) = files.get(path) else {
        return Ok(());
    };
    if metadata_strings(&record.metadata, META_UNRESOLVED_IMPORTS).as_slice() == unresolved {
        return Ok(());
    }
    let mut metadata = record.metadata.clone();
    if unresolved.is_empty() {
        metadata.remove(META_UNRESOLVED_IMPORTS);
    } else {
        metadata.insert(
            META_UNRESOLVED_IMPORTS.into(),
            SdkValue::ListString(unresolved.to_vec()),
        );
    }
    let mut input = MemoryInput::new(namespace, record.key.clone(), record.payload.clone());
    input.metadata = metadata;
    let written = embedded.put(input).map_err(IndexError::Engine)?;
    files.insert(path.to_string(), written);
    Ok(())
}

/// Resolve one import spec to an indexed file path, or `None` when the
/// resolution is not deterministic.
fn resolve_import(
    importer: &str,
    spec: &ImportSpec,
    files: &HashMap<String, u128>,
) -> Option<String> {
    match spec.kind {
        ImportKind::Rust => resolve_rust(importer, &spec.module, false, files),
        ImportKind::RustMod => resolve_rust(importer, &spec.module, true, files),
        ImportKind::Python { level } => resolve_python(importer, &spec.module, level, files),
        ImportKind::Js => resolve_js(importer, &spec.module, files),
    }
}

/// Rust module resolution.
///
/// `mod`/`self`/`super` are relative to the importing file's module directory
/// (known from its path), so they resolve exactly. `crate::` and plain paths
/// are resolved by unique module suffix over the indexed files: the crate root
/// is not knowable from an arbitrary walk root, and a suffix claimed by two
/// files is ambiguous → unresolved, never guessed.
fn resolve_rust(
    importer: &str,
    module: &str,
    is_mod: bool,
    files: &HashMap<String, u128>,
) -> Option<String> {
    // `use a::{self}` imports `a` itself.
    let module = module.strip_suffix("::self").unwrap_or(module);
    let segments: Vec<&str> = module
        .split("::")
        .filter(|segment| !segment.is_empty() && *segment != "*")
        .collect();
    if segments.is_empty() {
        return None;
    }
    let current = rust_current_module_dir(importer);
    if is_mod {
        // `mod foo;` is relative to the current module, always.
        return find_module_file(files, &join_segments(&current, &segments));
    }
    match segments[0] {
        "crate" => resolve_rust_suffix(files, &segments[1..], true),
        "self" => resolve_rust_relative(files, &current, &segments[1..]),
        "super" => {
            let mut base = current;
            let mut idx = 0;
            while segments.get(idx) == Some(&"super") {
                base = parent_dir(&base);
                idx += 1;
            }
            resolve_rust_relative(files, &base, &segments[idx..])
        }
        _ => resolve_rust_suffix(files, &segments, false),
    }
}

/// Module directory of the file's own module: `src/a/b.rs` → `src/a/b`,
/// `src/a/mod.rs` → `src/a`, `src/lib.rs` → `src`.
fn rust_current_module_dir(importer: &str) -> String {
    let (dir, file) = split_path(importer);
    match file {
        "lib.rs" | "main.rs" | "mod.rs" => dir.to_string(),
        _ => {
            let stem = file.strip_suffix(".rs").unwrap_or(file);
            join_segments(dir, &[stem])
        }
    }
}

/// Try `base/rest` as a module file, then `base/rest` minus its last segment
/// (the last segment is often the imported item, not a module).
fn resolve_rust_relative(
    files: &HashMap<String, u128>,
    base: &str,
    rest: &[&str],
) -> Option<String> {
    if rest.is_empty() {
        return find_module_file(files, base);
    }
    let mut len = rest.len();
    loop {
        let module = join_segments(base, &rest[..len]);
        if let Some(found) = find_module_file(files, &module) {
            return Some(found);
        }
        if len == 1 {
            return None;
        }
        len -= 1;
    }
}

/// Unique module suffix resolution: `crate::sdk::api` matches the single file
/// ending in `sdk/api.rs` or `sdk/api/mod.rs`.
fn resolve_rust_suffix(
    files: &HashMap<String, u128>,
    segments: &[&str],
    allow_trim: bool,
) -> Option<String> {
    if segments.is_empty() {
        return None;
    }
    let mut len = segments.len();
    loop {
        let path = segments[..len].join("/");
        let candidates = [format!("{path}.rs"), format!("{path}/mod.rs")];
        let matches = matching_files(files, &candidates);
        match matches.len() {
            0 => {}
            1 => return matches.into_iter().next(),
            // Two indexed files claim the same module suffix: choosing one
            // would be a false edge, so the import stays unresolved.
            _ => return None,
        }
        if !allow_trim || len == 1 {
            return None;
        }
        len -= 1;
    }
}

/// `{module}.rs` or `{module}/mod.rs`, whichever exists.
fn find_module_file(files: &HashMap<String, u128>, module: &str) -> Option<String> {
    if module.is_empty() {
        return None;
    }
    [format!("{module}.rs"), format!("{module}/mod.rs")]
        .into_iter()
        .find(|candidate| files.contains_key(candidate))
}

/// Python module resolution: absolute dotted paths from the walk root (plus a
/// unique-suffix fallback for `src/` layouts), relative paths from the
/// importer's package directory (`level` leading dots).
fn resolve_python(
    importer: &str,
    module: &str,
    level: usize,
    files: &HashMap<String, u128>,
) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if level > 0 {
        let (dir, _) = split_path(importer);
        let mut base: Vec<&str> = if dir.is_empty() {
            Vec::new()
        } else {
            dir.split('/').collect()
        };
        // One dot = the package containing the importer; each extra dot
        // climbs one package.
        for _ in 1..level {
            // More dots than packages: an unresolved import, not a guess.
            base.pop()?;
        }
        parts.extend(base);
    }
    parts.extend(module.split('.').filter(|part| !part.is_empty()));
    if parts.is_empty() {
        return None;
    }
    let path = parts.join("/");
    // Package first: the import system prefers a directory with `__init__`
    // over a same-named module file.
    let candidates = [format!("{path}/__init__.py"), format!("{path}.py")];
    for candidate in &candidates {
        if files.contains_key(candidate) {
            return Some(candidate.clone());
        }
    }
    let matches = matching_files(files, &candidates);
    if matches.len() == 1 {
        matches.into_iter().next()
    } else {
        None
    }
}

/// JS/TS module resolution: only relative (or root-relative) specifiers resolve;
/// bare specifiers are packages, and `node_modules` is never indexed.
fn resolve_js(importer: &str, specifier: &str, files: &HashMap<String, u128>) -> Option<String> {
    let specifier = specifier.trim();
    if !(specifier.starts_with("./") || specifier.starts_with("../") || specifier.starts_with('/'))
    {
        return None;
    }
    let (dir, _) = split_path(importer);
    let joined = normalize_path(&format!("{dir}/{specifier}"));
    const EXTENSIONS: [&str; 7] = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json"];
    // `.js` in an ESM TS import often names a `.ts` file: strip a known
    // extension and try every grammar extension.
    let stem = EXTENSIONS
        .iter()
        .find_map(|ext| joined.strip_suffix(*ext))
        .unwrap_or(&joined)
        .to_string();
    let mut candidates = vec![joined.clone()];
    for ext in EXTENSIONS {
        candidates.push(format!("{stem}{ext}"));
        candidates.push(format!("{joined}/index{ext}"));
    }
    candidates
        .into_iter()
        .find(|candidate| files.contains_key(candidate))
}

/// Collapse `.`/`..`/empty segments of a `/`-separated relative path.
fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                let _ = parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// `(dir, file name)` of a repo-relative path (dir empty at the root).
fn split_path(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((dir, file)) => (dir, file),
        None => ("", path),
    }
}

/// Parent of a repo-relative directory (empty at the root).
fn parent_dir(dir: &str) -> String {
    match dir.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

/// Join a base directory and path segments with `/`.
fn join_segments(base: &str, segments: &[&str]) -> String {
    let rest = segments.join("/");
    match (base.is_empty(), rest.is_empty()) {
        (true, _) => rest,
        (false, true) => base.to_string(),
        (false, false) => format!("{base}/{rest}"),
    }
}

/// Every indexed file matching one of `candidates` exactly or as a path
/// suffix (`…/candidate`), sorted and deduplicated.
fn matching_files(files: &HashMap<String, u128>, candidates: &[String]) -> Vec<String> {
    let suffixes: Vec<String> = candidates.iter().map(|c| format!("/{c}")).collect();
    let mut matches: Vec<String> = files
        .keys()
        .filter(|path| {
            candidates.iter().any(|c| path.as_str() == c.as_str())
                || suffixes.iter().any(|s| path.ends_with(s.as_str()))
        })
        .cloned()
        .collect();
    matches.sort();
    matches.dedup();
    matches
}

// ── Ranking (PageRank over `imports`) ──────────────────────────────────────

/// PageRank damping factor (standard value).
const PAGERANK_DAMPING: f64 = 0.85;
/// Bounded power iterations: the graph is small (≤ per-pass file cap) and the
/// ranks only need to be stable, not converged to machine precision.
const PAGERANK_ITERATIONS: usize = 20;

/// PageRank over the `imports` graph of the namespace's file records.
///
/// Direction: an `imports` edge points importer → imported, and rank flows
/// WITH the edge. A file imported by many therefore accumulates rank (it is
/// the hub the repo map should surface), which is the Aider repo-map intent.
///
/// Returns an empty map when the graph has no edge: with no dependency signal
/// every file would get the same rank, so nothing is persisted (a no-op pass
/// must stay a no-op).
fn page_rank_files(
    embedded: &Embedded,
    files: &HashMap<String, MemoryRecord>,
) -> Result<HashMap<String, f64>, IndexError> {
    // Deterministic node order: ranks are persisted and compared across runs,
    // so the floating-point summation order must not follow HashMap iteration.
    let mut paths: Vec<&String> = files.keys().collect();
    paths.sort();
    let index: HashMap<&str, usize> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| (path.as_str(), i))
        .collect();
    let id_to_path: HashMap<u128, &str> = files
        .iter()
        .map(|(path, record)| (record.node_id, path.as_str()))
        .collect();

    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); paths.len()];
    let mut edge_count = 0usize;
    for (i, path) in paths.iter().enumerate() {
        let Some(node) = embedded.get_node(files[*path].node_id)? else {
            continue;
        };
        for edge in &node.edges {
            if edge.reverse || edge.label != EDGE_IMPORTS {
                continue;
            }
            if let Some(target) = id_to_path.get(&edge.target) {
                adjacency[i].push(index[target]);
                edge_count += 1;
            }
        }
        adjacency[i].sort_unstable();
        adjacency[i].dedup();
    }
    if edge_count == 0 {
        return Ok(HashMap::new());
    }

    let n = paths.len();
    let mut rank = vec![1.0 / n as f64; n];
    for _ in 0..PAGERANK_ITERATIONS {
        let dangling: f64 = rank
            .iter()
            .enumerate()
            .filter(|(i, _)| adjacency[*i].is_empty())
            .map(|(_, rank)| rank)
            .sum();
        let mut next =
            vec![(1.0 - PAGERANK_DAMPING) / n as f64 + PAGERANK_DAMPING * dangling / n as f64; n];
        for i in 0..n {
            if adjacency[i].is_empty() {
                continue;
            }
            let share = PAGERANK_DAMPING * rank[i] / adjacency[i].len() as f64;
            for &target in &adjacency[i] {
                next[target] += share;
            }
        }
        rank = next;
    }
    Ok(paths
        .iter()
        .enumerate()
        .map(|(i, path)| ((*path).clone(), rank[i]))
        .collect())
}

/// Persist `rank` into the metadata of each file record whose rank changed.
///
/// Writing only on change keeps an unchanged pass a true no-op (no version
/// bump), and the rewrite carries the previous metadata (hash, manifest,
/// chunker version) so the record keeps meaning what it meant.
fn write_file_ranks(
    embedded: &Embedded,
    namespace: &str,
    files: &mut HashMap<String, MemoryRecord>,
    ranks: &HashMap<String, f64>,
) -> Result<usize, IndexError> {
    let mut updated = 0usize;
    for (path, rank) in ranks {
        let Some(record) = files.get(path) else {
            continue;
        };
        if metadata_float(&record.metadata, "rank").is_some_and(|old| (old - rank).abs() <= 1e-12) {
            continue;
        }
        let mut metadata = record.metadata.clone();
        metadata.insert("rank".into(), SdkValue::Float(*rank));
        let mut input = MemoryInput::new(namespace, record.key.clone(), record.payload.clone());
        input.metadata = metadata;
        let written = embedded.put(input).map_err(IndexError::Engine)?;
        files.insert(path.clone(), written);
        updated += 1;
    }
    Ok(updated)
}

/// Render and persist the repo-map document of the namespace.
///
/// It is a PROJECTION of the index (PROJECTMEM pattern), regenerable at will,
/// stored under its own namespace so it never mixes with `file:`/`sym:`
/// records. It is written as a plain record and not as an L2 scene because the
/// scene layer lives in `vanta-memory` (`core::scene::scene_index`) and
/// `vantadb-code` deliberately depends only on `vantadb`: adding the memory
/// product as a dependency of a leaf indexer would invert the layering. The
/// MCP, which already depends on both, can project this record into a scene.
fn write_repo_map(
    embedded: &Embedded,
    namespace: &str,
    root: &Path,
    files: &HashMap<String, MemoryRecord>,
) -> Result<bool, IndexError> {
    let map_files: Vec<repo_map::RepoMapFile> = files
        .iter()
        .map(|(path, record)| repo_map::RepoMapFile {
            path: path.clone(),
            rank: metadata_float(&record.metadata, "rank").unwrap_or(0.0),
            language: metadata_str(&record.metadata, "language")
                .unwrap_or_else(|| "unknown".to_string()),
            symbol_count: match record.metadata.get("symbol_count") {
                Some(SdkValue::Int(count)) => *count,
                _ => 0,
            },
        })
        .collect();
    let rendered = repo_map::render_repo_map(root, &map_files, repo_map::REPO_MAP_MAX_TOKENS);
    let map_namespace = repo_map::repo_map_namespace(namespace);
    let mut metadata = vantadb::sdk::MemoryMetadata::default();
    metadata.insert("kind".into(), SdkValue::String("repo_map".into()));
    // Absolute root: `code_status` reads it back from another process, where a
    // relative root would resolve against a different working directory.
    metadata.insert("root".into(), SdkValue::String(absolute_root(root)));
    metadata.insert(
        "source_namespace".into(),
        SdkValue::String(namespace.to_string()),
    );
    metadata.insert("files".into(), SdkValue::Int(files.len() as i64));
    metadata.insert(
        "token_estimate".into(),
        SdkValue::Int(rendered.token_estimate as i64),
    );
    metadata.insert("truncated".into(), SdkValue::Bool(rendered.truncated));
    // A byte-identical document is not enough to skip: the document embeds only
    // the root's basename, so a re-index of another tree with the same name (a
    // worktree, a moved copy) would keep the old root and the freshness check
    // would stat the wrong tree.
    if let Some(existing) = embedded
        .get(&map_namespace, repo_map::REPO_MAP_KEY)
        .map_err(IndexError::Engine)?
    {
        if existing.payload == rendered.document && metadata_matches(&existing.metadata, &metadata)
        {
            return Ok(false);
        }
    }
    let mut input = MemoryInput::new(map_namespace, repo_map::REPO_MAP_KEY, rendered.document);
    input.metadata = metadata;
    embedded.put(input).map_err(IndexError::Engine)?;
    Ok(true)
}

/// Read a numeric metadata value (float or int).
fn metadata_float(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Option<f64> {
    match meta.get(key) {
        Some(SdkValue::Float(value)) => Some(*value),
        Some(SdkValue::Int(value)) => Some(*value as f64),
        _ => None,
    }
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
                if matches!(ext, "rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "go") {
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
        Some("go") => "go",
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

/// Load the namespace-wide name indexes of every `kind=symbol` record,
/// paginated. Only names and ids are kept: the payload text of each record is
/// dropped with the page (FIND-1029).
fn load_symbol_name_index(
    embedded: &Embedded,
    namespace: &str,
) -> Result<SymbolIndexes, IndexError> {
    const PAGE: usize = 500;
    let mut indexes = SymbolIndexes::default();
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
            // A route's URL is not a resolvable name: it never feeds the name
            // index (a loaded generation would otherwise pollute it and make a
            // real handler look ambiguous).
            if metadata_str(&record.metadata, "symbol_kind").as_deref() == Some("route") {
                continue;
            }
            let Some(name) = symbol_name_from_key(&record.key) else {
                continue;
            };
            indexes
                .bare
                .entry(name.to_string())
                .or_default()
                .push(record.node_id);
            if name.contains("::") {
                indexes
                    .qualified
                    .entry(name.to_string())
                    .or_default()
                    .push(record.node_id);
            }
            // The Tauri registry spans the namespace for the same reason as
            // the name indexes: the command's file may be skipped by hash.
            if metadata_bool(&record.metadata, META_TAURI_COMMAND) {
                indexes
                    .tauri
                    .entry(bare_symbol_name(name).to_string())
                    .or_default()
                    .push(record.node_id);
            }
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(indexes)
}

/// Forget a symbol id that was just deleted, so the reference and call passes
/// never aim an edge at a dead node.
fn forget_symbol_id(indexes: &mut SymbolIndexes, key: &str, id: u128) {
    let Some(name) = symbol_name_from_key(key) else {
        return;
    };
    if let Some(ids) = indexes.bare.get_mut(name) {
        ids.retain(|candidate| *candidate != id);
    }
    if name.contains("::") {
        if let Some(ids) = indexes.qualified.get_mut(name) {
            ids.retain(|candidate| *candidate != id);
        }
    }
    forget_tauri_id(&mut indexes.tauri, bare_symbol_name(name), id);
}

/// Forget a Tauri command id that is no longer a live command symbol (stale
/// reconcile, or a rewritten symbol that lost its `#[tauri::command]`).
fn forget_tauri_id(index: &mut SymbolNameIndex, name: &str, id: u128) {
    if let Some(ids) = index.get_mut(name) {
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
    remove_outgoing_edges(embedded, src_id, &[EDGE_REFERENCES])
}

// ── Calls (symbol → symbol, resolved from tree-sitter call sites) ──────────

/// Cap of candidates listed in the ambiguity evidence of one call: above it
/// the list is dropped (never truncated into a partial lie). A common name
/// (`new`) can have hundreds of definitions; the evidence is a hint, not a
/// registry, and its cost is one sidecar write per candidate.
const MAX_EVIDENCE_CANDIDATES: usize = 8;

/// `(symbol index, call)` of every call site, attached to the innermost symbol
/// whose span contains its line (the most specific span wins; ties keep the
/// first symbol in file order, which is deterministic).
fn assign_calls(calls: Vec<CallSite>, keyed: &[(String, SymbolChunk)]) -> Vec<(usize, CallSite)> {
    let mut assigned = Vec::new();
    for call in calls {
        if let Some(index) = assign_line(keyed, call.line) {
            assigned.push((index, call));
        }
    }
    assigned
}

/// Index of the innermost symbol whose span contains `line` (the most specific
/// span wins; ties keep the first symbol in file order, which is
/// deterministic). `None` when no symbol contains the line.
fn assign_line(keyed: &[(String, SymbolChunk)], line: usize) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None; // (span in lines, symbol index)
    for (index, (_, symbol)) in keyed.iter().enumerate() {
        if line < symbol.line_start || line > symbol.line_end {
            continue;
        }
        let span = symbol.line_end - symbol.line_start;
        match best {
            Some((best_span, _)) if best_span <= span => {}
            _ => best = Some((span, index)),
        }
    }
    best.map(|(_, index)| index)
}

/// Index of the callable symbol whose span contains the whole
/// `line_start..=line_end` range and whose bare name is `name`: how a
/// `#[tauri::command]` site is tied to its `fn`/`method` record (the site span
/// is the annotated function itself). The name check matters: a command
/// attribute on a nested fn (not emitted as a symbol) must not mark the
/// enclosing function, whose span also contains it.
fn find_definition(
    keyed: &[(String, SymbolChunk)],
    name: &str,
    line_start: usize,
    line_end: usize,
) -> Option<usize> {
    keyed.iter().position(|(_, symbol)| {
        matches!(symbol.kind, "fn" | "method" | "function" | "def")
            && bare_symbol_name(&symbol.name) == name
            && symbol.line_start <= line_start
            && symbol.line_end >= line_end
    })
}

/// Resolve and write the `calls` edges of the symbols (re)indexed this pass.
///
/// Deterministic by construction: callers are visited in `BTreeMap` order, the
/// candidates of a call are sorted and deduplicated, and one `BTreeMap` of
/// targets per caller collapses repeated call sites before any edge is added
/// (`add_edge` does not deduplicate).
///
/// Resolution ladder of one call (first non-empty step wins):
/// 1. receiver `self`/`Self`/`this`/`cls` → `{caller container}::{callee}`;
/// 2. receiver that names a type (`Foo::m`, `Type.method`) → `{receiver}::{callee}`;
/// 3. the bare callee name in the namespace name index.
///
/// One candidate → a `calls` edge of weight [`CALL_CONFIDENCE`]. Several → NO
/// edge: the ambiguity is preserved as evidence on the `references` edges,
/// never collapsed into a guess. None → nothing.
fn resolve_calls(
    embedded: &Embedded,
    pending: &BTreeMap<u128, (String, Vec<CallSite>)>,
    indexes: &SymbolIndexes,
) -> Result<(), IndexError> {
    for (caller_id, (caller_name, calls)) in pending {
        let container = caller_name
            .rsplit_once("::")
            .map(|(container, _)| container);
        // target → first line that called it: one edge per pair, span stable.
        let mut targets: BTreeMap<u128, u64> = BTreeMap::new();
        for call in calls {
            let mut candidates = call_candidates(call, container, indexes);
            candidates.retain(|candidate| candidate != caller_id);
            match candidates.len() {
                1 => {
                    targets.entry(candidates[0]).or_insert(call.line as u64);
                }
                0 => {}
                _ => record_ambiguous_call(embedded, *caller_id, call, &candidates)?,
            }
        }
        write_calls(embedded, *caller_id, &targets)?;
    }
    Ok(())
}

/// One `calls` edge of weight [`CALL_CONFIDENCE`] plus its evidence per target.
fn write_calls(
    embedded: &Embedded,
    caller_id: u128,
    targets: &BTreeMap<u128, u64>,
) -> Result<(), IndexError> {
    for (target, line) in targets {
        embedded
            .add_edge(caller_id, *target, EDGE_CALLS, Some(CALL_CONFIDENCE), None)
            .map_err(IndexError::Engine)?;
        embedded
            .put_edge_evidence(caller_id, *target, EDGE_CALLS, call_evidence(*line))
            .map_err(IndexError::Engine)?;
    }
    Ok(())
}

/// Candidate targets of one call, sorted and deduplicated.
fn call_candidates(call: &CallSite, container: Option<&str>, indexes: &SymbolIndexes) -> Vec<u128> {
    let mut candidates: Vec<u128> = qualified_callee(call, container)
        .and_then(|name| indexes.qualified.get(&name).cloned())
        .unwrap_or_default();
    if candidates.is_empty() {
        if let Some(ids) = indexes.bare.get(&call.callee) {
            candidates.extend(ids);
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
}

/// Qualified name a call's receiver implies, when the syntax names one:
/// `self`/`Self`/`this`/`cls` is the caller's container, `Foo` is a type path.
fn qualified_callee(call: &CallSite, container: Option<&str>) -> Option<String> {
    let receiver = call.receiver.as_deref()?;
    match receiver {
        "self" | "Self" | "this" | "cls" => {
            container.map(|container| format!("{container}::{}", call.callee))
        }
        other if other.starts_with(|c: char| c.is_uppercase()) => {
            Some(format!("{other}::{}", call.callee))
        }
        _ => None,
    }
}

/// Evidence of a resolved `calls` edge: the AST proved the call, the unique
/// name match chose the target.
fn call_evidence(line: u64) -> EdgeEvidence {
    EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some("call_expression".into()),
        confidence: Some(CALL_CONFIDENCE),
        reported_weight: Some(CALL_CONFIDENCE),
        span: Some(EvidenceSpan {
            start_line: line,
            end_line: line,
        }),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    }
}

/// Preserve an ambiguous call in the evidence of the `references` edges that
/// already exist for its candidates: no `calls` edge is invented, and the
/// competing targets stay readable instead of being collapsed into a weight.
fn record_ambiguous_call(
    embedded: &Embedded,
    caller_id: u128,
    call: &CallSite,
    candidates: &[u128],
) -> Result<(), IndexError> {
    if candidates.len() > MAX_EVIDENCE_CANDIDATES {
        return Ok(());
    }
    let evidence = EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some("call_site_ambiguous".into()),
        candidates: candidates
            .iter()
            .map(|target| EvidenceCandidate {
                target: *target,
                reason: Some("same_bare_name".into()),
                score: None,
            })
            .collect(),
        span: Some(EvidenceSpan {
            start_line: call.line as u64,
            end_line: call.line as u64,
        }),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    };
    for target in candidates {
        match embedded.put_edge_evidence(caller_id, *target, EDGE_REFERENCES, evidence.clone()) {
            // No `references` edge for this candidate (its name was not in the
            // payload text): nothing to attach to, and nothing is invented.
            Err(vantadb::error::Error::Validation { .. })
            | Err(vantadb::error::Error::NodeNotFound(_)) => {}
            Err(error) => return Err(IndexError::Engine(error)),
            Ok(()) => {}
        }
    }
    Ok(())
}

/// Drop every outgoing `calls` edge of a symbol (both halves): the symbol owns
/// them and they are rebuilt from the current call sites.
fn remove_outgoing_calls(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_CALLS])
}

/// Drop every outgoing `implements`/`extends` edge of a symbol (both halves):
/// the derived symbol owns them and they are rebuilt from the current
/// declarations (FIND-1098).
fn remove_outgoing_inheritance(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_IMPLEMENTS, EDGE_EXTENDS])
}

/// Resolve and write the `implements`/`extends` edges of the declarations
/// collected this pass (FIND-1098).
///
/// Deterministic by construction: targets collapse per derived symbol in a
/// `BTreeMap` (one edge per pair, first line wins), derived symbols are
/// visited in id order, and each derived symbol's previous generation is
/// dropped before its edges are rewritten — the same ownership rule as
/// `calls`, applied here because the derived symbol may live in a file this
/// pass did not rewrite (cross-file Rust `impl`).
///
/// Resolution of one site: the derived end is the symbol matched in its own
/// file, else the unique bare-name candidate; the base end is the unique
/// bare-name candidate. Anything else (missing or ambiguous) writes nothing:
/// an invented supertype is worse than a missing edge.
fn resolve_inheritance(
    embedded: &Embedded,
    pending: &[(Option<u128>, InheritanceSite)],
    indexes: &SymbolIndexes,
) -> Result<(), IndexError> {
    // derived id → (target id, label) → first declaration line.
    let mut by_derived: BTreeMap<u128, BTreeMap<(u128, &'static str), u64>> = BTreeMap::new();
    for (derived_id, site) in pending {
        let src = match derived_id {
            Some(id) => *id,
            None => match unique_candidate(&indexes.bare, &site.derived) {
                Some(id) => id,
                None => continue,
            },
        };
        let Some(dst) = unique_candidate(&indexes.bare, &site.base) else {
            continue;
        };
        if dst == src {
            continue;
        }
        let label = match site.kind {
            InheritanceKind::Implements => EDGE_IMPLEMENTS,
            InheritanceKind::Extends => EDGE_EXTENDS,
        };
        by_derived
            .entry(src)
            .or_default()
            .entry((dst, label))
            .or_insert(site.line as u64);
    }
    for (src, targets) in by_derived {
        remove_outgoing_inheritance(embedded, src)?;
        for ((dst, label), line) in targets {
            embedded
                .add_edge(src, dst, label, Some(INHERITANCE_CONFIDENCE), None)
                .map_err(IndexError::Engine)?;
            embedded
                .put_edge_evidence(src, dst, label, inheritance_evidence(line))
                .map_err(IndexError::Engine)?;
        }
    }
    Ok(())
}

/// The single node id registered under `name`, or `None` when the name is
/// missing or ambiguous (the resolver never guesses a target).
fn unique_candidate(index: &SymbolNameIndex, name: &str) -> Option<u128> {
    let mut ids = index.get(name)?.clone();
    ids.sort_unstable();
    ids.dedup();
    match ids.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

/// Evidence of a resolved inheritance edge: the AST proved the declaration,
/// the unique name matches chose both ends.
fn inheritance_evidence(line: u64) -> EdgeEvidence {
    EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some("inheritance_decl".into()),
        confidence: Some(INHERITANCE_CONFIDENCE),
        reported_weight: Some(INHERITANCE_CONFIDENCE),
        span: Some(EvidenceSpan {
            start_line: line,
            end_line: line,
        }),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    }
}

// ── Tests (test → code, projected from the resolved `calls`) ──────────────

/// Whether the language is one of the JS/TS family (TS conventions apply).
fn is_ts_lang(lang: &str) -> bool {
    matches!(lang, "typescript" | "tsx" | "javascript" | "jsx")
}

/// Everything the test detector needs from one indexed file.
struct TestDetector<'a> {
    /// Source lines (1-based line N is `lines[N - 1]`).
    lines: &'a [&'a str],
    /// Line spans of the `#[cfg(test)] mod` symbols of the file.
    test_mods: Vec<(usize, usize)>,
    /// Symbol indexes that register `it(`/`test(` calls (TS/JS).
    test_call_owners: HashSet<usize>,
    /// Language id: the conventions are language-specific.
    lang: &'a str,
}

impl TestDetector<'_> {
    /// Whether the symbol at `index` is test code.
    ///
    /// Signals, all syntactic and deterministic:
    /// - a test name (`test_*`/`it_*`; `test*` for TS/JS functions);
    /// - a test attribute on the item (`#[test]`, `#[tokio::test]`, …) or, for
    ///   Rust, containment in a `#[cfg(test)] mod`;
    /// - a TS/JS symbol that registers `it(`/`test(` calls.
    ///
    /// Only function-like symbols can be tests: a `mod tests` or a struct that
    /// merely lives in a test module is not one.
    fn is_test(&self, sym: &SymbolChunk, index: usize) -> bool {
        if !matches!(sym.kind, "fn" | "method" | "def" | "function") {
            return false;
        }
        let bare = bare_symbol_name(&sym.name);
        if bare.starts_with("test_") || bare.starts_with("it_") {
            return true;
        }
        if sym.kind == "function"
            && bare.strip_prefix("test").is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with('_')
                    || rest.starts_with(|c: char| c.is_uppercase())
            })
        {
            return true;
        }
        if self.lang == "rust" {
            if item_has_attribute(self.lines, sym, is_test_attribute) {
                return true;
            }
            if self
                .test_mods
                .iter()
                .any(|(start, end)| sym.line_start >= *start && sym.line_end <= *end)
            {
                return true;
            }
        }
        self.test_call_owners.contains(&index)
    }
}

/// Line spans of the file's test modules: every `mod` carrying `#[cfg(test)]`
/// (the name is irrelevant: the attribute is what confines it to tests).
/// Containment of a symbol in one of them marks it as test code (e.g. the
/// helpers of a test module).
fn test_module_spans(keyed: &[(String, SymbolChunk)], lines: &[&str]) -> Vec<(usize, usize)> {
    keyed
        .iter()
        .filter(|(_, sym)| sym.kind == "mod")
        .filter(|(_, sym)| item_has_attribute(lines, sym, is_cfg_test_attribute))
        .map(|(_, sym)| (sym.line_start, sym.line_end))
        .collect()
}

/// Whether the item of `sym` carries an attribute accepted by `matches`.
///
/// Attributes are not part of the emitted symbol (the chunker skips them and
/// the payload starts at the item keyword): they are read from the source
/// lines, both above the span (no doc comment) and inside it (a doc comment
/// starts the span before the attribute), stopping at the item header.
fn item_has_attribute(lines: &[&str], sym: &SymbolChunk, matches: impl Fn(&str) -> bool) -> bool {
    if sym.line_start >= 2 {
        let mut index = sym.line_start - 2;
        let mut budget = MAX_ATTRIBUTE_SCAN_LINES;
        while let Some(raw) = lines.get(index) {
            let line = raw.trim();
            if matches(line) {
                return true;
            }
            if !(line.is_empty() || line.starts_with("//") || line.starts_with("#["))
                || index == 0
                || budget == 0
            {
                break;
            }
            index -= 1;
            budget -= 1;
        }
    }
    for raw in lines
        .iter()
        .skip(sym.line_start - 1)
        .take(sym.line_end - sym.line_start + 1)
    {
        let line = raw.trim();
        if matches(line) {
            return true;
        }
        if !(line.is_empty() || line.starts_with("//") || line.starts_with("#[")) {
            break; // the item header: attributes live above it
        }
    }
    false
}

/// Whether an attribute line is a test marker: its path is `test` or ends in
/// `::test` (`#[test]`, `#[tokio::test]`, `#[async_std::test]`). `#[cfg(test)]`
/// is deliberately NOT one: it marks a test MODULE, not a test item.
fn is_test_attribute(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("#[") else {
        return false;
    };
    let path = rest.split(['(', ']']).next().unwrap_or("").trim();
    path == "test" || path.ends_with("::test")
}

/// Whether an attribute line is `#[cfg(test)]` (whitespace-insensitive), the
/// marker of a test module. `#[cfg(all(test, …))]` is accepted; `not(test)` is
/// not (it is the opposite).
fn is_cfg_test_attribute(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact.starts_with("#[cfg(test)]") || compact.starts_with("#[cfg(all(test")
}

/// Project the resolved `calls` of every test into `tested_by` edges (test →
/// code, one hop).
///
/// Reads the forward `calls` edges the call pass wrote: the AST proved the call
/// and the resolver chose a unique target, so this pass never re-resolves a
/// name nor invents a target. Targets are collected in a `BTreeSet` (stable
/// write order) and one edge per pair is added (`add_edge` does not
/// deduplicate).
fn link_tested_by(embedded: &Embedded, test_ids: &BTreeSet<u128>) -> Result<(), IndexError> {
    for test_id in test_ids {
        let Some(node) = embedded.get_node(*test_id)? else {
            continue;
        };
        let targets: BTreeSet<u128> = node
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == EDGE_CALLS)
            .map(|edge| edge.target)
            .collect();
        for target in targets {
            embedded
                .add_edge(
                    *test_id,
                    target,
                    EDGE_TESTED_BY,
                    Some(TESTED_BY_CONFIDENCE),
                    None,
                )
                .map_err(IndexError::Engine)?;
            embedded
                .put_edge_evidence(*test_id, target, EDGE_TESTED_BY, tested_by_evidence())
                .map_err(IndexError::Engine)?;
        }
    }
    Ok(())
}

/// Evidence of a `tested_by` edge: the test marker is syntactic and the target
/// is the `calls` resolution it inherits.
fn tested_by_evidence() -> EdgeEvidence {
    EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some(EDGE_TESTED_BY.into()),
        confidence: Some(TESTED_BY_CONFIDENCE),
        reported_weight: Some(TESTED_BY_CONFIDENCE),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    }
}

/// Drop every outgoing `tested_by` edge of a symbol (both halves): the test
/// owns them and they are rebuilt from the current resolved calls.
fn remove_outgoing_tested_by(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_TESTED_BY])
}

// ── Routes (route → handler, resolved from literal registrations) ─────────

/// Resolve and write the `handles` edges of the route symbols (re)indexed this
/// pass.
///
/// Deterministic by construction (the call resolver's strategy, FIND-1076):
/// route nodes are visited in `BTreeMap` order and the candidates of a handler
/// are sorted and deduplicated. The handler name is looked up in the namespace
/// name index; one candidate → an edge of weight [`ROUTE_CONFIDENCE`], several
/// → NO edge (the ambiguity is never collapsed into a guess), none → nothing.
fn resolve_handlers(
    embedded: &Embedded,
    pending: &BTreeMap<u128, (String, usize)>,
    indexes: &SymbolIndexes,
) -> Result<(), IndexError> {
    for (route_id, (handler, line)) in pending {
        let mut candidates = indexes.bare.get(handler).cloned().unwrap_or_default();
        candidates.retain(|candidate| candidate != route_id);
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.len() != 1 {
            continue;
        }
        let target = candidates[0];
        embedded
            .add_edge(
                *route_id,
                target,
                EDGE_HANDLES,
                Some(ROUTE_CONFIDENCE),
                None,
            )
            .map_err(IndexError::Engine)?;
        embedded
            .put_edge_evidence(*route_id, target, EDGE_HANDLES, route_evidence(*line))
            .map_err(IndexError::Engine)?;
    }
    Ok(())
}

/// Evidence of a `handles` edge: the AST proves the registration, the unique
/// name match chose the handler.
fn route_evidence(line: usize) -> EdgeEvidence {
    EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some("route_literal".into()),
        confidence: Some(ROUTE_CONFIDENCE),
        reported_weight: Some(ROUTE_CONFIDENCE),
        span: Some(EvidenceSpan {
            start_line: line as u64,
            end_line: line as u64,
        }),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    }
}

/// Drop every outgoing `handles` edge of a route symbol (both halves): the
/// route owns them and they are rebuilt from the current registration.
fn remove_outgoing_handles(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_HANDLES])
}

// ── Tauri bridge (TS invoke → Rust command, resolved from literal names) ──

/// Resolve and write the `invokes` edges of the `invoke('name')` sites found
/// this pass.
///
/// Deterministic by construction (the call resolver's strategy, FIND-1076):
/// invokers are visited in `BTreeMap` order and the candidates of a command are
/// sorted and deduplicated. The command name is looked up in the namespace-wide
/// registry of `#[tauri::command]` symbols; one candidate → an edge of weight
/// [`TAURI_CONFIDENCE`], several → NO edge (an ambiguous command name is never
/// collapsed into a guess), none → nothing.
fn resolve_tauri_invokes(
    embedded: &Embedded,
    pending: &BTreeMap<u128, Vec<TauriInvokeSite>>,
    commands: &SymbolNameIndex,
) -> Result<(), IndexError> {
    for (invoker_id, sites) in pending {
        // target → first line that invoked it: one edge per pair, span stable.
        let mut targets: BTreeMap<u128, u64> = BTreeMap::new();
        for site in sites {
            let mut candidates = commands.get(&site.command).cloned().unwrap_or_default();
            candidates.retain(|candidate| candidate != invoker_id);
            candidates.sort_unstable();
            candidates.dedup();
            if candidates.len() == 1 {
                targets.entry(candidates[0]).or_insert(site.line as u64);
            }
        }
        for (target, line) in targets {
            embedded
                .add_edge(
                    *invoker_id,
                    target,
                    EDGE_INVOKES,
                    Some(TAURI_CONFIDENCE),
                    None,
                )
                .map_err(IndexError::Engine)?;
            embedded
                .put_edge_evidence(*invoker_id, target, EDGE_INVOKES, tauri_evidence(line))
                .map_err(IndexError::Engine)?;
        }
    }
    Ok(())
}

/// Evidence of an `invokes` edge: the AST proved the literal `invoke` call and
/// the unique command name chose the target.
fn tauri_evidence(line: u64) -> EdgeEvidence {
    EdgeEvidence {
        origin: EvidenceOrigin::Ast,
        strategy: Some("tauri_invoke".into()),
        confidence: Some(TAURI_CONFIDENCE),
        reported_weight: Some(TAURI_CONFIDENCE),
        span: Some(EvidenceSpan {
            start_line: line,
            end_line: line,
        }),
        producer: Some(format!("vantadb-code/{CHUNKER_VERSION}")),
        ..Default::default()
    }
}

/// Drop every outgoing `invokes` edge of a symbol (both halves): the invoker
/// owns them and they are rebuilt from the current invoke sites.
fn remove_outgoing_invokes(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_INVOKES])
}

/// Drop every outgoing `imports` edge of a file record (both halves): the file
/// owns its import edges and they are rebuilt from the current extraction.
fn remove_outgoing_imports(embedded: &Embedded, src_id: u128) -> Result<(), IndexError> {
    remove_outgoing_edges(embedded, src_id, &[EDGE_IMPORTS])
}

/// Drop every outgoing edge of the given `labels` from `src_id` (both halves).
fn remove_outgoing_edges(
    embedded: &Embedded,
    src_id: u128,
    labels: &[&str],
) -> Result<(), IndexError> {
    let Some(node) = embedded.get_node(src_id)? else {
        return Ok(());
    };
    for edge in &node.edges {
        if edge.reverse || !labels.contains(&edge.label.as_str()) {
            continue;
        }
        if let Err(e) = embedded.remove_edge(src_id, edge.target, edge.label.as_str()) {
            // The target may already be gone: its half has nothing to clean,
            // and the source half is removed before the target is read.
            if !matches!(e, vantadb::error::Error::NodeNotFound(_)) {
                return Err(IndexError::Engine(e));
            }
        }
    }
    Ok(())
}

/// Drop the incoming `imports` halves other files hold on `target_id` before it
/// is deleted: the forward edge lives on the source node, so the pair must be
/// removed from (source, target) or the survivor keeps a dangling half.
fn remove_incoming_imports(embedded: &Embedded, target_id: u128) -> Result<(), IndexError> {
    let Some(node) = embedded.get_node(target_id)? else {
        return Ok(());
    };
    let sources: Vec<u128> = node
        .edges
        .iter()
        .filter(|edge| edge.reverse && edge.label == EDGE_IMPORTS)
        .map(|edge| edge.target)
        .collect();
    for source in sources {
        if let Err(e) = embedded.remove_edge(source, target_id, EDGE_IMPORTS) {
            if !matches!(e, vantadb::error::Error::NodeNotFound(_)) {
                return Err(IndexError::Engine(e));
            }
        }
    }
    Ok(())
}

/// Whether a repo-relative path is a Django URLconf: the conventional
/// `urls.py` at the root or in a package (`app/urls.py`), matched exactly so
/// `my_urls.py`/`not_urls.py` are not mistaken for one.
fn is_urlconf(rel: &str) -> bool {
    rel == "urls.py" || rel.ends_with("/urls.py")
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

/// Whether a metadata value is the boolean `true` (absent/other type → false).
fn metadata_bool(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> bool {
    matches!(meta.get(key), Some(SdkValue::Bool(true)))
}

/// Read a `ListString` metadata value (empty when absent/another type).
fn metadata_strings(meta: &vantadb::sdk::MemoryMetadata, key: &str) -> Vec<String> {
    match meta.get(key) {
        Some(SdkValue::ListString(values)) => values.clone(),
        _ => Vec::new(),
    }
}

/// Whether `existing` already holds every value of `desired` (keys it does not
/// own are other writers' business).
fn metadata_matches(
    existing: &vantadb::sdk::MemoryMetadata,
    desired: &vantadb::sdk::MemoryMetadata,
) -> bool {
    desired
        .iter()
        .all(|(key, value)| existing.get(key) == Some(value))
}

/// Absolute form of the index root recorded in the repo-map: a relative root
/// would resolve against whatever cwd the reader (`code_status`) runs in.
fn absolute_root(root: &Path) -> String {
    std::path::absolute(root)
        .unwrap_or_else(|_| root.to_path_buf())
        .to_string_lossy()
        .into_owned()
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

/// Route registration as an indexable symbol: kind `route`, name = URL (the
/// URL also rides in the record metadata; see `index_repo`).
fn route_symbol(route: &RouteSite) -> SymbolChunk {
    SymbolChunk {
        name: route.url.clone(),
        kind: "route",
        line_start: route.line_start,
        line_end: route.line_end,
        text: route.text.clone(),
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

/// One extraction for a source file: symbols plus the references the
/// tree-sitter path sees (imports, call sites, route registrations and Tauri
/// bridge sites). The fallback scanner fills only `symbols`: an unparseable
/// file has no reliable module, call, route or bridge references.
struct FileExtraction {
    symbols: Vec<SymbolChunk>,
    imports: Vec<ImportSpec>,
    calls: Vec<CallSite>,
    routes: Vec<RouteSite>,
    tauri_commands: Vec<TauriCommandSite>,
    tauri_invokes: Vec<TauriInvokeSite>,
    inheritance: Vec<InheritanceSite>,
}

/// Extract symbols for the specified programming language.
///
/// The tree-sitter chunker (MGR-22 v1) runs first; the legacy line scanners
/// below are the fallback for languages without a bundled grammar and for
/// sources that do not parse (they are kept tested on their own).
#[cfg(test)]
pub(crate) fn extract_symbols_for_lang(source: &str, lang: &str) -> Vec<SymbolChunk> {
    extract_for_lang(source, lang).symbols
}

fn extract_for_lang(source: &str, lang: &str) -> FileExtraction {
    if let Some(extraction) = chunker::extract_ts(source, lang) {
        return FileExtraction {
            symbols: extraction.symbols,
            imports: extraction.imports,
            calls: extraction.calls,
            routes: extraction.routes,
            tauri_commands: extraction.tauri_commands,
            tauri_invokes: extraction.tauri_invokes,
            inheritance: extraction.inheritance,
        };
    }
    let symbols = match lang {
        "rust" => extract_symbols(source),
        "python" => extract_symbols_python(source),
        "typescript" | "tsx" | "javascript" | "jsx" => extract_symbols_typescript(source),
        _ => extract_symbols(source),
    };
    FileExtraction {
        symbols,
        imports: Vec::new(),
        calls: Vec::new(),
        routes: Vec::new(),
        tauri_commands: Vec::new(),
        tauri_invokes: Vec::new(),
        // The line scanners read no declaration structure: a fallback file
        // contributes no inheritance sites (same degradation as calls).
        inheritance: Vec::new(),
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
    fn go_files_are_walked_and_indexed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::write(
            root.join("main.go"),
            "package main\n\nfunc Hello() {}\n\ntype Server struct{}\n",
        )
        .unwrap();
        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let rep = index_repo(&embedded, "go_ns", root, 100).expect("index");
        assert_eq!(rep.indexed_files, 1, "the .go file is walked: {rep:?}");
        assert!(
            embedded.get("go_ns", "file:main.go").unwrap().is_some(),
            "file record for the Go source"
        );
        assert!(rep.symbols_indexed >= 1, "Go symbols extracted: {rep:?}");
    }

    #[test]
    fn virtualenv_directories_are_not_walked() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".venv/lib")).unwrap();
        std::fs::write(
            root.join(".venv/lib/pkg.py"),
            "def third_party():\n    pass\n",
        )
        .unwrap();
        std::fs::write(root.join("app.py"), "def ours():\n    pass\n").unwrap();
        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let rep = index_repo(&embedded, "venv_ns", root, 100).expect("index");
        assert_eq!(
            rep.indexed_files, 1,
            "only app.py; the virtualenv is skipped"
        );
        assert!(
            embedded
                .get("venv_ns", "file:.venv/lib/pkg.py")
                .unwrap()
                .is_none(),
            "no record for a file inside the virtualenv"
        );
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

    // ── `calls` edges: real call sites, deterministic resolution ────────────

    /// `(target, weight)` of the forward `calls` edges of symbol `key`.
    fn call_targets(embedded: &Embedded, ns: &str, key: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == EDGE_CALLS)
            .map(|e| (e.target, e.weight))
            .collect()
    }

    /// Outgoing `(target, weight)` edges of `key` under `label` (FIND-1098 tests).
    fn labeled_targets(embedded: &Embedded, ns: &str, key: &str, label: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == label)
            .map(|e| (e.target, e.weight))
            .collect()
    }

    #[test]
    fn rust_impl_trait_for_type_creates_an_implements_edge_with_evidence() {
        use std::fs;
        use vantadb::sdk::EdgeEvidenceStatus;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(
            root.join("a.rs"),
            "pub struct Foo;\npub trait Bar {}\nimpl Bar for Foo {}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_rust_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let foo = embedded
            .get(ns, "sym:a.rs#struct:Foo")
            .unwrap()
            .expect("Foo struct");
        let bar = embedded
            .get(ns, "sym:a.rs#trait:Bar")
            .unwrap()
            .expect("Bar trait is now a symbol");
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.rs#struct:Foo", EDGE_IMPLEMENTS),
            vec![(bar.node_id, INHERITANCE_CONFIDENCE)],
            "impl Bar for Foo resolves to one implements edge"
        );
        let evidence = embedded
            .get_edge_evidence(foo.node_id, bar.node_id, EDGE_IMPLEMENTS)
            .expect("get evidence")
            .expect("the implements edge declares its resolution");
        assert_eq!(evidence.status, EdgeEvidenceStatus::Attached);
        assert_eq!(
            evidence.evidence.strategy.as_deref(),
            Some("inheritance_decl")
        );
        assert_eq!(
            evidence.evidence.span.map(|span| span.start_line),
            Some(3),
            "the evidence points at the impl line"
        );
    }

    #[test]
    fn cross_file_rust_impl_resolves_the_derived_type_by_unique_name() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub struct Foo;\npub trait Bar {}\n").unwrap();
        // The impl lives in a file that declares neither end.
        fs::write(root.join("b.rs"), "impl Bar for Foo {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_cross_file_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let bar = embedded
            .get(ns, "sym:a.rs#trait:Bar")
            .unwrap()
            .expect("Bar trait");
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.rs#struct:Foo", EDGE_IMPLEMENTS),
            vec![(bar.node_id, INHERITANCE_CONFIDENCE)],
            "a cross-file impl still resolves both ends by unique name"
        );
    }

    #[test]
    fn ts_class_extends_and_implements_create_edges() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(
            root.join("a.ts"),
            "interface Shape { area(): number }\n\
             class Circle implements Shape { area(): number { return 1; } }\n\
             class Square extends Circle {}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_ts_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let shape = embedded
            .get(ns, "sym:a.ts#interface:Shape")
            .unwrap()
            .expect("Shape interface");
        let circle = embedded
            .get(ns, "sym:a.ts#class:Circle")
            .unwrap()
            .expect("Circle class");
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.ts#class:Circle", EDGE_IMPLEMENTS),
            vec![(shape.node_id, INHERITANCE_CONFIDENCE)],
            "implements resolves to the interface symbol"
        );
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.ts#class:Square", EDGE_EXTENDS),
            vec![(circle.node_id, INHERITANCE_CONFIDENCE)],
            "extends resolves to the base class symbol"
        );
    }

    #[test]
    fn python_class_bases_create_extends_edges() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(
            root.join("a.py"),
            "class Base:\n    pass\n\n\nclass Mixin:\n    pass\n\n\nclass Child(Base, Mixin):\n    pass\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_py_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let base = embedded
            .get(ns, "sym:a.py#class:Base")
            .unwrap()
            .expect("Base class");
        let mixin = embedded
            .get(ns, "sym:a.py#class:Mixin")
            .unwrap()
            .expect("Mixin class");
        let mut targets = labeled_targets(&embedded, ns, "sym:a.py#class:Child", EDGE_EXTENDS);
        targets.sort_by_key(|(id, _)| *id);
        let mut expected = vec![
            (base.node_id, INHERITANCE_CONFIDENCE),
            (mixin.node_id, INHERITANCE_CONFIDENCE),
        ];
        expected.sort_by_key(|(id, _)| *id);
        assert_eq!(targets, expected, "each superclass is one extends edge");
    }

    #[test]
    fn ambiguous_base_name_creates_no_inheritance_edge() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // Two different traits share the bare name `Dup`: the impl in c.rs
        // cannot choose between them, so it must invent nothing.
        fs::write(root.join("a.rs"), "pub trait Dup {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub trait Dup {}\n").unwrap();
        fs::write(root.join("c.rs"), "pub struct Foo;\nimpl Dup for Foo {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_ambiguous_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        assert_eq!(
            labeled_targets(&embedded, ns, "sym:c.rs#struct:Foo", EDGE_IMPLEMENTS),
            Vec::<(u128, f32)>::new(),
            "an ambiguous base name never becomes a guessed edge"
        );
    }

    #[test]
    fn inheritance_edges_are_owned_rebuilt_and_never_duplicated() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        let file = root.join("a.rs");
        fs::write(
            &file,
            "pub struct Foo;\npub trait Bar {}\nimpl Bar for Foo {}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_inheritance_ownership_ns";
        index_repo(&embedded, ns, root, 100).expect("index");
        index_repo(&embedded, ns, root, 100).expect("index again (hash skip)");
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.rs#struct:Foo", EDGE_IMPLEMENTS).len(),
            1,
            "re-indexing an unchanged file does not duplicate the edge"
        );

        // Remove the impl: the derived symbol is rewritten, its outgoing
        // inheritance edges are dropped and rebuilt (to none).
        fs::write(&file, "pub struct Foo;\npub trait Bar {}\n").unwrap();
        index_repo(&embedded, ns, root, 100).expect("index after removing the impl");
        assert_eq!(
            labeled_targets(&embedded, ns, "sym:a.rs#struct:Foo", EDGE_IMPLEMENTS),
            Vec::<(u128, f32)>::new(),
            "a removed impl removes its edge (the derived symbol owns it)"
        );
    }

    #[test]
    fn a_mention_in_a_comment_or_a_string_creates_no_calls_edge() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // `ghost` is only MENTIONED (comment + string); `real` is CALLED.
        fs::write(root.join("a.rs"), "pub fn ghost() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn real() {}\n").unwrap();
        fs::write(
            root.join("c.rs"),
            "pub fn caller() {\n    // ghost();\n    let _ = \"ghost()\";\n    real();\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_mention_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let real = embedded.get(ns, "sym:b.rs#fn:real").unwrap().expect("real");
        assert_eq!(
            call_targets(&embedded, ns, "sym:c.rs#fn:caller"),
            vec![(real.node_id, CALL_CONFIDENCE)],
            "the real call is the only `calls` edge: the comment and the string are not calls"
        );
        assert!(
            !reference_targets(&embedded, ns, "sym:c.rs#fn:caller").is_empty(),
            "`references` stays as the textual fallback (the split is the point)"
        );
    }

    #[test]
    fn a_real_cross_file_call_creates_a_calls_edge_with_evidence() {
        use std::fs;
        use vantadb::sdk::EdgeEvidenceStatus;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn callee() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn caller() {\n    callee();\n}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_cross_file_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let callee = embedded
            .get(ns, "sym:a.rs#fn:callee")
            .unwrap()
            .expect("callee");
        let caller = embedded
            .get(ns, "sym:b.rs#fn:caller")
            .unwrap()
            .expect("caller");
        assert_eq!(
            call_targets(&embedded, ns, "sym:b.rs#fn:caller"),
            vec![(callee.node_id, CALL_CONFIDENCE)],
            "the call is resolved across files (the name index spans the namespace)"
        );

        let evidence = embedded
            .get_edge_evidence(caller.node_id, callee.node_id, EDGE_CALLS)
            .expect("get evidence")
            .expect("the calls edge declares its resolution");
        assert_eq!(evidence.status, EdgeEvidenceStatus::Attached);
        assert_eq!(
            evidence.evidence.strategy.as_deref(),
            Some("call_expression")
        );
        assert_eq!(evidence.evidence.confidence, Some(CALL_CONFIDENCE));
        assert_eq!(
            evidence.evidence.span.map(|span| span.start_line),
            Some(2),
            "the evidence points at the call line"
        );
    }

    #[test]
    fn self_method_calls_resolve_to_the_impl_type() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(
            root.join("a.rs"),
            "pub struct Foo;\nimpl Foo {\n    pub fn bar(&self) {\n        self.baz();\n    }\n    pub fn baz(&self) {}\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_self_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let baz = embedded
            .get(ns, "sym:a.rs#method:Foo::baz")
            .unwrap()
            .expect("baz");
        assert_eq!(
            call_targets(&embedded, ns, "sym:a.rs#method:Foo::bar"),
            vec![(baz.node_id, CALL_CONFIDENCE)],
            "`self.baz()` inside `impl Foo` resolves to `Foo::baz`, not to a bare-name guess"
        );
    }

    #[test]
    fn ambiguous_names_create_no_calls_edge_and_keep_their_candidates() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn dup() {}\n").unwrap();
        fs::write(root.join("c.rs"), "pub fn dup() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn caller() {\n    dup();\n}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_ambiguous_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let caller = embedded
            .get(ns, "sym:b.rs#fn:caller")
            .unwrap()
            .expect("caller");
        assert!(
            call_targets(&embedded, ns, "sym:b.rs#fn:caller").is_empty(),
            "two candidates: no edge is invented"
        );
        let mut dup_ids = vec![
            embedded
                .get(ns, "sym:a.rs#fn:dup")
                .unwrap()
                .expect("a dup")
                .node_id,
            embedded
                .get(ns, "sym:c.rs#fn:dup")
                .unwrap()
                .expect("c dup")
                .node_id,
        ];
        dup_ids.sort_unstable();
        let mut referenced: Vec<u128> = reference_targets(&embedded, ns, "sym:b.rs#fn:caller")
            .into_iter()
            .map(|(target, _)| target)
            .collect();
        referenced.sort_unstable();
        assert_eq!(referenced, dup_ids, "references keeps both candidates");
        for candidate in dup_ids {
            let evidence = embedded
                .get_edge_evidence(caller.node_id, candidate, EDGE_REFERENCES)
                .expect("get evidence")
                .expect("the ambiguity is registered on the existing reference edge");
            assert_eq!(
                evidence.evidence.strategy.as_deref(),
                Some("call_site_ambiguous")
            );
            assert_eq!(evidence.evidence.candidates.len(), 2);
            assert_eq!(
                evidence.evidence.confidence, None,
                "an ambiguous call declares no confidence"
            );
        }
    }

    #[test]
    fn macro_invocations_create_no_calls_edge() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn mac() {}\npub fn real() {}\n").unwrap();
        fs::write(
            root.join("b.rs"),
            "pub fn caller() {\n    mac!();\n    real();\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_macro_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let real = embedded.get(ns, "sym:a.rs#fn:real").unwrap().expect("real");
        assert_eq!(
            call_targets(&embedded, ns, "sym:b.rs#fn:caller"),
            vec![(real.node_id, CALL_CONFIDENCE)],
            "a macro invocation is not a resolved call; the real call in the same body is"
        );
        assert!(
            !reference_targets(&embedded, ns, "sym:b.rs#fn:caller").is_empty(),
            "the textual fallback still covers what the AST cannot resolve"
        );
    }

    #[test]
    fn calls_edges_are_owned_rebuilt_and_never_duplicated() {
        use std::fs;
        use vantadb::sdk::EdgeEvidenceStatus;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn callee() {}\n").unwrap();
        fs::write(
            root.join("b.rs"),
            "pub fn caller() {\n    callee();\n    callee();\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_calls_owned_ns";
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
        assert_eq!(
            call_targets(&embedded, ns, "sym:b.rs#fn:caller").len(),
            1,
            "two call sites of the same pair collapse into one edge"
        );

        fs::write(root.join("b.rs"), "pub fn caller() {}\n").unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");
        assert!(
            call_targets(&embedded, ns, "sym:b.rs#fn:caller").is_empty(),
            "the symbol owns its calls: the previous generation is dropped"
        );
        let evidence = embedded
            .get_edge_evidence(caller_id, callee.node_id, EDGE_CALLS)
            .expect("get evidence")
            .expect("the sidecar keeps the evidence until reconciled");
        assert_eq!(
            evidence.status,
            EdgeEvidenceStatus::Orphaned,
            "a removed edge is reported orphaned, never silently dropped"
        );
    }

    #[test]
    fn calls_resolution_is_deterministic_across_runs() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn dup() {}\npub struct Foo;\n").unwrap();
        fs::write(root.join("c.rs"), "pub fn dup() {}\n").unwrap();
        fs::write(
            root.join("b.rs"),
            "impl Foo {\n    pub fn m(&self) {\n        self.n();\n        dup();\n    }\n    pub fn n(&self) {}\n}\n",
        )
        .unwrap();

        // Two independent stores index the same tree: every id is derived from
        // its key, so the whole graph must be byte-identical.
        // One symbol row: key + its sorted forward edges (label, target, weight bits).
        type EdgeRow = (String, Vec<(String, u128, u32)>);
        let snapshot = |embedded: &Embedded| {
            let mut rows: Vec<EdgeRow> = symbol_records(embedded, "det_ns")
                .iter()
                .map(|record| {
                    let node = embedded.get_node(record.node_id).unwrap().unwrap();
                    let mut edges: Vec<(String, u128, u32)> = node
                        .edges
                        .iter()
                        .filter(|edge| !edge.reverse)
                        .map(|edge| (edge.label.clone(), edge.target, edge.weight.to_bits()))
                        .collect();
                    edges.sort();
                    (record.key.clone(), edges)
                })
                .collect();
            rows.sort();
            rows
        };
        let first = open_in_memory();
        index_repo(&first, "det_ns", root, 100).expect("first run");
        let second = open_in_memory();
        index_repo(&second, "det_ns", root, 100).expect("second run");
        let rows = snapshot(&first);
        assert!(
            rows.iter()
                .any(|(_, edges)| edges.iter().any(|(label, _, _)| label == EDGE_CALLS)),
            "the fixture must resolve at least one call, or this test proves nothing"
        );
        assert_eq!(rows, snapshot(&second));
    }

    // ── `tested_by` edges: tests linked to what they call ───────────────────

    /// `(target, weight)` of the forward `tested_by` edges of symbol `key`.
    fn tested_by_targets(embedded: &Embedded, ns: &str, key: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == EDGE_TESTED_BY)
            .map(|e| (e.target, e.weight))
            .collect()
    }

    #[test]
    fn tested_by_edges_link_tests_to_called_symbols() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // Rust: the `#[test]` attribute is the marker; `ghost` is only
        // MENTIONED (comment + string) while `parse` is CALLED.
        fs::write(
            root.join("a.rs"),
            "pub fn parse() {}\npub fn ghost() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn parses() {\n        parse();\n    }\n\n    #[test]\n    fn mentions_only() {\n        // ghost();\n        let _ = \"ghost()\";\n    }\n\n    #[tokio::test]\n    async fn async_case() {\n        parse();\n    }\n\n    // No attribute and no `test_` name: the `#[cfg(test)] mod` context is the\n    // only marker (a helper of a test module is test code).\n    fn assert_parsed() {\n        parse();\n    }\n}\n",
        )
        .unwrap();
        // Python: the `test_` name is the marker.
        fs::write(
            root.join("app.py"),
            "def compute():\n    return 1\n\n\ndef test_compute():\n    assert compute() == 1\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tested_by_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let parse = embedded
            .get(ns, "sym:a.rs#fn:parse")
            .unwrap()
            .expect("parse");
        let parses = embedded
            .get(ns, "sym:a.rs#fn:parses")
            .unwrap()
            .expect("parses");
        let targets = tested_by_targets(&embedded, ns, "sym:a.rs#fn:parses");
        assert_eq!(
            targets,
            vec![(parse.node_id, TESTED_BY_CONFIDENCE)],
            "a #[test] fn is linked to the symbol it calls"
        );
        assert!(
            targets[0].1 < 1.0,
            "a name-resolved heuristic must never claim full confidence"
        );
        assert!(
            tested_by_targets(&embedded, ns, "sym:a.rs#fn:mentions_only").is_empty(),
            "a mention in a comment or a string is not a call: no tested_by"
        );
        assert_eq!(
            tested_by_targets(&embedded, ns, "sym:a.rs#fn:async_case"),
            vec![(parse.node_id, TESTED_BY_CONFIDENCE)],
            "`#[tokio::test]` is a test attribute too"
        );
        assert_eq!(
            tested_by_targets(&embedded, ns, "sym:a.rs#fn:assert_parsed"),
            vec![(parse.node_id, TESTED_BY_CONFIDENCE)],
            "a helper inside `#[cfg(test)] mod` is test code (context signal)"
        );
        assert!(
            tested_by_targets(&embedded, ns, "sym:a.rs#fn:parse").is_empty(),
            "the direction is test → code: the tested symbol gains no out-edge"
        );

        let compute = embedded
            .get(ns, "sym:app.py#def:compute")
            .unwrap()
            .expect("compute");
        assert_eq!(
            tested_by_targets(&embedded, ns, "sym:app.py#def:test_compute"),
            vec![(compute.node_id, TESTED_BY_CONFIDENCE)],
            "a pytest-style def test_ is linked to the symbol it calls"
        );
        assert!(
            tested_by_targets(&embedded, ns, "sym:app.py#def:compute").is_empty(),
            "compute is the tested code, not a test"
        );

        let evidence = embedded
            .get_edge_evidence(parses.node_id, parse.node_id, EDGE_TESTED_BY)
            .expect("get evidence")
            .expect("the tested_by edge declares its evidence");
        assert_eq!(evidence.evidence.strategy.as_deref(), Some("tested_by"));
        assert_eq!(evidence.evidence.confidence, Some(TESTED_BY_CONFIDENCE));
    }

    #[test]
    fn tested_by_edges_are_rebuilt_not_accumulated() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn callee() {}\n").unwrap();
        fs::write(
            root.join("test.rs"),
            "#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn checks() {\n        callee();\n    }\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tested_by_owned_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        assert_eq!(
            tested_by_targets(&embedded, ns, "sym:test.rs#fn:checks").len(),
            1
        );

        // Unchanged pass: skipped by hash, the edge stays exactly once.
        index_repo(&embedded, ns, root, 100).expect("second index");
        assert_eq!(
            tested_by_targets(&embedded, ns, "sym:test.rs#fn:checks").len(),
            1,
            "an unchanged pass must not duplicate the edge"
        );

        // The call disappears: the test owns its tested_by edges and rebuilds
        // them from the current calls (no ghost).
        fs::write(
            root.join("test.rs"),
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn checks() {}\n}\n",
        )
        .unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");
        assert!(
            tested_by_targets(&embedded, ns, "sym:test.rs#fn:checks").is_empty(),
            "a removed call removes its tested_by edge"
        );
    }

    // ── `handles` edges: route → handler ────────────────────────────────────

    /// `(target, weight)` of the forward `handles` edges of symbol `key`.
    fn handle_targets(embedded: &Embedded, ns: &str, key: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == EDGE_HANDLES)
            .map(|e| (e.target, e.weight))
            .collect()
    }

    #[test]
    fn axum_route_symbol_handles_its_handler() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/app.rs"),
            "pub fn list_users() {}\n\npub fn app() {\n    Router::new().route(\"/users\", get(list_users));\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_axum_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let route = embedded
            .get(ns, "sym:src/app.rs#route:/users")
            .unwrap()
            .expect("route symbol");
        assert_eq!(
            metadata_str(&route.metadata, "url").as_deref(),
            Some("/users")
        );
        assert_eq!(
            metadata_str(&route.metadata, "symbol_kind").as_deref(),
            Some("route")
        );
        let handler = embedded
            .get(ns, "sym:src/app.rs#fn:list_users")
            .unwrap()
            .expect("handler symbol");
        assert_eq!(
            handle_targets(&embedded, ns, "sym:src/app.rs#route:/users"),
            vec![(handler.node_id, ROUTE_CONFIDENCE)],
            "the route dispatches to the unique handler symbol"
        );
        let evidence = embedded
            .get_edge_evidence(route.node_id, handler.node_id, EDGE_HANDLES)
            .expect("get evidence")
            .expect("the handles edge declares its resolution");
        assert_eq!(evidence.evidence.strategy.as_deref(), Some("route_literal"));
        assert_eq!(evidence.evidence.confidence, Some(ROUTE_CONFIDENCE));
        assert_eq!(
            evidence.evidence.span.map(|span| span.start_line),
            Some(4),
            "the evidence points at the registration line"
        );
    }

    #[test]
    fn express_route_symbol_handles_its_handler() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("web")).unwrap();
        fs::write(
            root.join("web/routes.ts"),
            "const app = express();\n\nexport function listUsers() {}\n\napp.get(\"/users\", listUsers);\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_express_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let handler = embedded
            .get(ns, "sym:web/routes.ts#function:listUsers")
            .unwrap()
            .expect("handler symbol");
        let route = embedded
            .get(ns, "sym:web/routes.ts#route:/users")
            .unwrap()
            .expect("route symbol");
        assert_eq!(
            metadata_str(&route.metadata, "url").as_deref(),
            Some("/users")
        );
        assert_eq!(
            metadata_str(&route.metadata, "symbol_kind").as_deref(),
            Some("route")
        );
        assert_eq!(
            handle_targets(&embedded, ns, "sym:web/routes.ts#route:/users"),
            vec![(handler.node_id, ROUTE_CONFIDENCE)],
            "app.get(\"/users\", listUsers) registers the handler"
        );
    }

    #[test]
    fn route_symbols_take_no_call_sites_from_their_enclosing_function() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // The `.patch(patch)` call sits INSIDE the route arguments: the route
        // span contains it, so a route included in call assignment would steal
        // the call from the function that really makes it.
        fs::write(
            root.join("a.rs"),
            "pub fn patch() {}\npub fn app() {\n    Router::new()\n        .route(\n            \"/x\",\n            get(patch)\n                .patch(patch),\n        );\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_no_calls_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let patch = embedded
            .get(ns, "sym:a.rs#fn:patch")
            .unwrap()
            .expect("patch symbol");
        assert!(
            call_targets(&embedded, ns, "sym:a.rs#route:/x").is_empty(),
            "a route is an endpoint, not a caller: it owns no calls"
        );
        assert_eq!(
            call_targets(&embedded, ns, "sym:a.rs#fn:app"),
            vec![(patch.node_id, CALL_CONFIDENCE)],
            "the call on the registration line stays with the enclosing function"
        );
    }

    #[test]
    fn handles_edges_are_owned_rebuilt_and_never_duplicated() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(
            root.join("a.ts"),
            "const app = express();\nexport function h() {}\napp.get(\"/x\", h);\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_owned_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        assert_eq!(handle_targets(&embedded, ns, "sym:a.ts#route:/x").len(), 1);

        // Unchanged pass: skipped by hash, the edge stays exactly once.
        index_repo(&embedded, ns, root, 100).expect("second index");
        assert_eq!(
            handle_targets(&embedded, ns, "sym:a.ts#route:/x").len(),
            1,
            "an unchanged pass must not duplicate the edge"
        );

        // The route disappears: the route owns its handles edges and rebuilds
        // them from the current registration (no ghost).
        fs::write(
            root.join("a.ts"),
            "const app = express();\nexport function h() {}\n",
        )
        .unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");
        assert!(
            embedded.get(ns, "sym:a.ts#route:/x").unwrap().is_none(),
            "the vanished route record is reconciled"
        );
    }

    #[test]
    fn django_urlconf_route_symbol_handles_its_view() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("app")).unwrap();
        fs::write(
            root.join("app/urls.py"),
            "from django.urls import path\n\nfrom . import views\n\nurlpatterns = [\n    path(\"users/\", views.user_list),\n]\n",
        )
        .unwrap();
        fs::write(
            root.join("app/views.py"),
            "def user_list(request):\n    return None\n",
        )
        .unwrap();
        // `path()` outside a URLconf is an ordinary call, not a route.
        fs::write(
            root.join("app/routes.py"),
            "def build():\n    return path(\"x/\", handler)\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_django_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let route = embedded
            .get(ns, "sym:app/urls.py#route:users/")
            .unwrap()
            .expect("route symbol");
        assert_eq!(
            metadata_str(&route.metadata, "url").as_deref(),
            Some("users/")
        );
        let view = embedded
            .get(ns, "sym:app/views.py#def:user_list")
            .unwrap()
            .expect("view symbol");
        assert_eq!(
            handle_targets(&embedded, ns, "sym:app/urls.py#route:users/"),
            vec![(view.node_id, ROUTE_CONFIDENCE)],
            "path(\"users/\", views.user_list) dispatches to user_list"
        );
        assert!(
            embedded
                .get(ns, "sym:app/routes.py#route:x/")
                .unwrap()
                .is_none(),
            "path() outside a URLconf must not become a route"
        );
    }

    #[test]
    fn ambiguous_route_handler_creates_no_handles_edge() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.ts"), "export function handle() {}\n").unwrap();
        fs::write(root.join("b.ts"), "export function handle() {}\n").unwrap();
        fs::write(
            root.join("routes.ts"),
            "const app = express();\napp.get(\"/x\", handle);\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_route_ambiguous_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        assert!(
            embedded
                .get(ns, "sym:routes.ts#route:/x")
                .unwrap()
                .is_some(),
            "the route node exists"
        );
        assert!(
            handle_targets(&embedded, ns, "sym:routes.ts#route:/x").is_empty(),
            "two symbols named handle: no edge is invented"
        );
    }

    #[test]
    fn symbol_cap_truncation_does_not_break_call_assignment() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        // More walked symbols than the per-file cap (300): the capped list is
        // shorter than the walked count, so the call-assignment bound must be
        // clamped, not sliced blindly (and the route is truncated away with the
        // tail: a declared truncation, not a panic).
        let mut src = String::new();
        for i in 0..MAX_SYMBOLS_PER_FILE + 5 {
            src.push_str(&format!("pub fn f{i}() {{}}\n"));
        }
        src.push_str("pub fn app() {\n    Router::new().route(\"/x\", get(f0));\n}\n");
        fs::write(root.join("big.rs"), src).unwrap();

        let embedded = open_in_memory();
        let report = index_repo(&embedded, "test_cap_ns", root, 100).expect("index");
        assert!(
            report.symbols_truncated,
            "the cap must be declared: {report:?}"
        );
        assert!(
            embedded
                .get("test_cap_ns", "sym:big.rs#fn:f0")
                .unwrap()
                .is_some(),
            "the prefix survives the cap"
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

    // ── `imports` file→file edges ───────────────────────────────────────────

    /// Targets of the forward `imports` edges of a node.
    fn import_targets(embedded: &Embedded, node_id: u128) -> Vec<u128> {
        embedded
            .get_node(node_id)
            .expect("get node")
            .expect("node exists")
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == EDGE_IMPORTS)
            .map(|edge| edge.target)
            .collect()
    }

    #[test]
    fn imports_edges_resolve_to_indexed_files() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg/sub")).unwrap();
        fs::write(root.join("pkg/a.py"), "from pkg.b import thing\n").unwrap();
        fs::write(root.join("pkg/b.py"), "def thing():\n    return 1\n").unwrap();
        fs::write(root.join("pkg/c.py"), "import nowhere_at_all\n").unwrap();
        // Relative import: `from . import sibling` inside a package.
        fs::write(root.join("pkg/sub/mod.py"), "from . import sibling\n").unwrap();
        fs::write(
            root.join("pkg/sub/sibling.py"),
            "def helper():\n    return 1\n",
        )
        .unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_imports_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        let b = embedded.get(ns, "file:pkg/b.py").unwrap().expect("b");
        let c = embedded.get(ns, "file:pkg/c.py").unwrap().expect("c");

        let targets = import_targets(&embedded, a.node_id);
        assert_eq!(
            targets,
            vec![b.node_id],
            "`from pkg.b import thing` must resolve to the unique pkg/b.py"
        );
        assert!(
            import_targets(&embedded, c.node_id).is_empty(),
            "an unresolvable import creates no edge (never a guessed one)"
        );

        let module = embedded
            .get(ns, "file:pkg/sub/mod.py")
            .unwrap()
            .expect("mod");
        let sibling = embedded
            .get(ns, "file:pkg/sub/sibling.py")
            .unwrap()
            .expect("sibling");
        assert_eq!(
            import_targets(&embedded, module.node_id),
            vec![sibling.node_id],
            "`from . import sibling` resolves in the importer's package"
        );
    }

    #[test]
    fn js_relative_imports_resolve_with_extension_swap() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("web")).unwrap();
        // `./b` has no extension; `./c.js` names a `.ts` file (ESM convention).
        fs::write(
            root.join("web/a.ts"),
            "import { start } from \"./b\";\nimport \"./c.js\";\n",
        )
        .unwrap();
        fs::write(root.join("web/b.ts"), "export function start() {}\n").unwrap();
        fs::write(root.join("web/c.ts"), "export const value = 1;\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_js_imports_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let a = embedded.get(ns, "file:web/a.ts").unwrap().expect("a");
        let b = embedded.get(ns, "file:web/b.ts").unwrap().expect("b");
        let c = embedded.get(ns, "file:web/c.ts").unwrap().expect("c");
        let mut targets = import_targets(&embedded, a.node_id);
        targets.sort_unstable();
        let mut expected = vec![b.node_id, c.node_id];
        expected.sort_unstable();
        assert_eq!(
            targets, expected,
            "extensionless and `.js`→`.ts` specifiers both resolve"
        );
    }

    #[test]
    fn rust_mod_and_use_edges_resolve_to_indexed_files() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/lib.rs"),
            "pub mod helper;\npub use crate::helper::run;\n",
        )
        .unwrap();
        fs::write(root.join("src/helper.rs"), "pub fn run() {}\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_rust_imports_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let lib = embedded.get(ns, "file:src/lib.rs").unwrap().expect("lib");
        let helper = embedded
            .get(ns, "file:src/helper.rs")
            .unwrap()
            .expect("helper");
        let targets = import_targets(&embedded, lib.node_id);
        assert_eq!(
            targets,
            vec![helper.node_id],
            "`mod helper;` and `use crate::helper::run` are one resolved target, not two edges"
        );
    }

    #[test]
    fn imports_are_rebuilt_not_accumulated() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg")).unwrap();
        fs::write(root.join("pkg/a.py"), "from pkg.b import thing\n").unwrap();
        fs::write(root.join("pkg/b.py"), "def thing():\n    return 1\n").unwrap();
        fs::write(root.join("pkg/c.py"), "def other():\n    return 2\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_imports_rebuild_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        let b = embedded.get(ns, "file:pkg/b.py").unwrap().expect("b");
        assert_eq!(import_targets(&embedded, a.node_id), vec![b.node_id]);

        // The import moves to another module: the old edge must be gone, not
        // accumulated (the file owns its out-edges).
        fs::write(root.join("pkg/a.py"), "from pkg.c import other\n").unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        let c = embedded.get(ns, "file:pkg/c.py").unwrap().expect("c");
        assert_eq!(
            import_targets(&embedded, a.node_id),
            vec![c.node_id],
            "the previous import generation must be dropped"
        );
    }

    #[test]
    fn imports_re_resolve_when_the_target_appears_in_a_later_pass() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg")).unwrap();
        fs::write(root.join("pkg/a.py"), "import pkg.b\n").unwrap();

        let embedded = open_in_memory();
        let ns = "test_imports_retry_ns";
        let first = index_repo(&embedded, ns, root, 100).expect("first index");
        assert_eq!(first.indexed_files, 1);
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        let a_version = a.version;
        assert!(
            import_targets(&embedded, a.node_id).is_empty(),
            "pkg/b.py does not exist yet"
        );
        assert_eq!(
            metadata_strings(&a.metadata, "unresolved_imports"),
            vec!["python:0:pkg.b".to_string()],
            "the unresolved spec must be stored for a later pass"
        );

        // An unrelated file arrives: still unresolved, and a.py is skipped.
        fs::write(root.join("pkg/c.py"), "def other():\n    return 2\n").unwrap();
        let second = index_repo(&embedded, ns, root, 100).expect("second index");
        assert_eq!(second.indexed_files, 1, "only c.py: {second:?}");
        assert_eq!(
            second.skipped_unchanged, 1,
            "a.py is skipped by hash: {second:?}"
        );
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        assert!(import_targets(&embedded, a.node_id).is_empty());
        assert_eq!(
            a.version, a_version,
            "a retry that resolves nothing must not rewrite the record"
        );

        // The target arrives: a.py does not change, yet its edge appears.
        fs::write(root.join("pkg/b.py"), "def thing():\n    return 1\n").unwrap();
        let third = index_repo(&embedded, ns, root, 100).expect("third index");
        assert_eq!(third.indexed_files, 1, "only b.py: {third:?}");
        assert_eq!(
            third.skipped_unchanged, 2,
            "a.py and c.py are skipped: {third:?}"
        );
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        let b = embedded.get(ns, "file:pkg/b.py").unwrap().expect("b");
        assert_eq!(
            import_targets(&embedded, a.node_id),
            vec![b.node_id],
            "the unchanged importer must retry its stored unresolved import"
        );
        assert!(
            metadata_strings(&a.metadata, "unresolved_imports").is_empty(),
            "a resolved spec must be dropped from the list"
        );

        // A further pass changes nothing: the edge is not duplicated.
        let fourth = index_repo(&embedded, ns, root, 100).expect("fourth index");
        assert_eq!(fourth.indexed_files, 0, "{fourth:?}");
        let a = embedded.get(ns, "file:pkg/a.py").unwrap().expect("a");
        assert_eq!(import_targets(&embedded, a.node_id), vec![b.node_id]);
    }

    #[test]
    fn unresolved_imports_retry_stays_incremental_at_scale() {
        use std::fs;

        const FILES: usize = 120;
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg")).unwrap();
        for f in 0..FILES {
            fs::write(root.join(format!("pkg/f{f}.py")), "import pkg.missing\n").unwrap();
        }

        let embedded = open_in_memory();
        let ns = "test_imports_retry_scale_ns";
        let first = index_repo(&embedded, ns, root, 500).expect("first index");
        assert_eq!(first.indexed_files, FILES);

        fs::write(
            root.join("pkg/missing.py"),
            "def missing():\n    return 1\n",
        )
        .unwrap();
        let started = std::time::Instant::now();
        let second = index_repo(&embedded, ns, root, 500).expect("second index");
        let elapsed = started.elapsed();
        eprintln!(
            "unresolved_imports_retry_stays_incremental_at_scale: {FILES} importers re-resolved in {elapsed:?}"
        );
        assert_eq!(second.indexed_files, 1, "only the new target: {second:?}");
        assert_eq!(
            second.skipped_unchanged, FILES,
            "the retry must not re-index the importers: {second:?}"
        );
        let missing = embedded
            .get(ns, "file:pkg/missing.py")
            .unwrap()
            .expect("missing");
        for f in 0..FILES {
            let importer = embedded
                .get(ns, &format!("file:pkg/f{f}.py"))
                .unwrap()
                .expect("importer");
            assert_eq!(
                import_targets(&embedded, importer.node_id),
                vec![missing.node_id],
                "f{f} must gain its edge from the retry"
            );
        }
    }

    // ── PageRank ranking ───────────────────────────────────────────────────

    #[test]
    fn pagerank_ranks_a_hub_higher() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg")).unwrap();
        fs::write(root.join("pkg/hub.py"), "def hub():\n    return 1\n").unwrap();
        for name in ["a", "b", "c"] {
            fs::write(
                root.join(format!("pkg/{name}.py")),
                "from pkg.hub import hub\n",
            )
            .unwrap();
        }

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_pagerank_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let rank = |key: &str| {
            let record = embedded.get(ns, key).unwrap().expect("file record");
            metadata_float(&record.metadata, "rank")
                .unwrap_or_else(|| panic!("{key} must carry a persisted rank"))
        };
        let hub = rank("file:pkg/hub.py");
        for leaf in ["file:pkg/a.py", "file:pkg/b.py", "file:pkg/c.py"] {
            assert!(
                hub > rank(leaf),
                "the module imported by many ranks higher: hub {hub} vs {leaf} {}",
                rank(leaf)
            );
        }
    }

    #[test]
    fn reindex_with_imports_keeps_ranks_and_versions_stable() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("pkg")).unwrap();
        fs::write(root.join("pkg/hub.py"), "def hub():\n    return 1\n").unwrap();
        fs::write(root.join("pkg/a.py"), "from pkg.hub import hub\n").unwrap();

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_pagerank_idem_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        let before = embedded.get(ns, "file:pkg/hub.py").unwrap().expect("hub");
        let rank_before = metadata_float(&before.metadata, "rank").expect("rank persisted");

        let second = index_repo(&embedded, ns, root, 100).expect("second index");
        assert_eq!(second.indexed_files, 0);
        assert_eq!(second.skipped_unchanged, 2);

        let after = embedded.get(ns, "file:pkg/hub.py").unwrap().expect("hub");
        assert_eq!(
            after.version, before.version,
            "an unchanged pass must not rewrite file records for rank"
        );
        assert_eq!(
            metadata_float(&after.metadata, "rank"),
            Some(rank_before),
            "the rank is a fixed point of the same graph"
        );
        let map = embedded
            .get(&repo_map::repo_map_namespace(ns), repo_map::REPO_MAP_KEY)
            .unwrap()
            .expect("repo-map");
        assert_eq!(
            map.version, 1,
            "the repo-map is only written when its document changes"
        );
    }

    // ── Repo-map document ─────────────────────────────────────────────────

    #[test]
    fn repo_map_document_under_budget() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        let dir = root.join("src/generated/deeply/nested");
        fs::create_dir_all(&dir).unwrap();
        // 120 long paths: the unbounded file list alone exceeds 1k tokens.
        for i in 0..120 {
            fs::write(
                dir.join(format!("module_{i:03}.rs")),
                format!("pub fn symbol_{i}() {{}}\n"),
            )
            .unwrap();
        }

        let embedded =
            Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db");
        let ns = "test_repomap_ns";
        index_repo(&embedded, ns, root, 200).expect("index");

        let map_ns = repo_map::repo_map_namespace(ns);
        let record = embedded
            .get(&map_ns, repo_map::REPO_MAP_KEY)
            .expect("get repo-map")
            .expect("repo-map record must exist after a complete pass");
        assert_eq!(
            record.metadata.get("kind"),
            Some(&SdkValue::String("repo_map".into()))
        );
        let token_estimate = match record.metadata.get("token_estimate") {
            Some(SdkValue::Int(tokens)) => *tokens as usize,
            other => panic!("token_estimate must be an Int, got {other:?}"),
        };
        assert!(
            token_estimate <= 1000,
            "repo-map must stay under the 1k budget, got {token_estimate}"
        );
        assert_eq!(
            token_estimate,
            repo_map::estimate_tokens(record.payload.chars().count()),
            "the declared estimate must match the document"
        );
        assert_eq!(
            record.metadata.get("truncated"),
            Some(&SdkValue::Bool(true)),
            "120 long paths cannot fit in the budget"
        );
        assert!(
            record.payload.contains("… truncated"),
            "truncation must be declared in the document, never silent"
        );
        assert!(
            record.payload.contains("files by rank:"),
            "the file list is the section that gets cut: {}",
            record.payload
        );
    }

    // ── Layer-1 freshness (stat) ───────────────────────────────────────────

    /// `(key, version)` of every record: a rewrite bumps the version, so an
    /// equal snapshot proves the namespace was not written.
    fn namespace_snapshot(embedded: &Embedded, ns: &str) -> Vec<(String, u64)> {
        let mut records: Vec<(String, u64)> = embedded
            .list(
                ns,
                MemoryListOptions {
                    limit: 100_000,
                    include_quarantined: true,
                    ..MemoryListOptions::default()
                },
            )
            .expect("list")
            .records
            .iter()
            .map(|r| (r.key.clone(), r.version))
            .collect();
        records.sort();
        records
    }

    /// Move the mtime of `path` one hour forward: same-size edits made inside
    /// one timestamp tick still look like changes, on every filesystem.
    fn touch_forward(path: &Path) {
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .expect("open for touch");
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        file.set_times(std::fs::FileTimes::new().set_modified(later))
            .expect("set mtime");
    }

    fn open_in_memory() -> Embedded {
        Embedded::open_with_config(vantadb::config::Config::in_memory()).expect("open db")
    }

    /// The checked report of `ns` (panics on unknown/unreachable).
    fn checked(embedded: &Embedded, ns: &str) -> DiskFreshness {
        match check_disk_freshness(embedded, ns).expect("check") {
            DiskCheck::Checked(report) => report,
            other => panic!("expected a checked report, got {other:?}"),
        }
    }

    #[test]
    fn disk_freshness_reports_changed_files_without_writing() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn b() {}\n").unwrap();
        fs::write(root.join("c.rs"), "pub fn c() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        // The file record carries the disk stamp of the file it indexed.
        let record = embedded.get(ns, "file:a.rs").unwrap().expect("a record");
        let meta = fs::metadata(root.join("a.rs")).unwrap();
        assert_eq!(
            record_stamp(&record.metadata),
            file_stamp(&meta),
            "the file record must carry size+mtime of the indexed file"
        );

        let before = namespace_snapshot(&embedded, ns);
        let before_map = namespace_snapshot(&embedded, &repo_map::repo_map_namespace(ns));
        fs::write(root.join("b.rs"), "pub fn b() {\n    let _ = 1;\n}\n").unwrap();

        let report = checked(&embedded, ns);
        assert_eq!(report.changed, vec!["b.rs".to_string()], "{report:?}");
        assert!(report.missing.is_empty(), "{report:?}");
        assert_eq!(report.unchanged, 2);
        assert_eq!(report.stale_count(), 1);
        assert!(!report.truncated);
        assert_eq!(
            namespace_snapshot(&embedded, ns),
            before,
            "the freshness check must never write the namespace"
        );
        assert_eq!(
            namespace_snapshot(&embedded, &repo_map::repo_map_namespace(ns)),
            before_map,
            "nor the repo-map it reads the root from"
        );
    }

    #[test]
    fn disk_freshness_sees_a_same_size_edit_by_mtime() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_mtime_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        // Same byte length, different content: only the mtime can tell.
        fs::write(root.join("a.rs"), "pub fn b() {}\n").unwrap();
        touch_forward(&root.join("a.rs"));

        let report = checked(&embedded, ns);
        assert_eq!(
            report.changed,
            vec!["a.rs".to_string()],
            "a same-size edit is caught by mtime: {report:?}"
        );
    }

    #[test]
    fn disk_freshness_reports_missing_records() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();
        fs::write(root.join("b.rs"), "pub fn b() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_missing_ns";
        index_repo(&embedded, ns, root, 100).expect("index");
        fs::remove_file(root.join("b.rs")).unwrap();

        let report = checked(&embedded, ns);
        assert!(report.changed.is_empty(), "{report:?}");
        assert_eq!(report.missing, vec!["b.rs".to_string()]);
        assert_eq!(report.stale_count(), 1, "missing files are stale too");
    }

    #[test]
    fn disk_freshness_is_unknown_without_a_recorded_root() {
        let embedded = open_in_memory();
        assert_eq!(
            check_disk_freshness(&embedded, "never_indexed_ns").expect("check"),
            DiskCheck::Unknown,
            "no recorded root: no freshness claim (never a false fresh)"
        );
    }

    #[test]
    fn sync_re_stamps_a_hash_skipped_file() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_heal_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        // mtime-only change: the content is rewritten identically.
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();
        touch_forward(&root.join("a.rs"));
        let before = checked(&embedded, ns);
        assert_eq!(before.changed, vec!["a.rs".to_string()]);

        // The sync verifies the content by hash (unchanged) and re-stamps.
        let sync = index_repo(&embedded, ns, root, 100).expect("sync");
        assert_eq!(sync.skipped_unchanged, 1);
        assert_eq!(sync.indexed_files, 0);

        let after = checked(&embedded, ns);
        assert!(
            after.changed.is_empty(),
            "the hash-verified file must stop warning: {after:?}"
        );
    }

    #[test]
    fn disk_freshness_reports_an_unreachable_root_instead_of_failing() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_unreachable_ns";
        index_repo(&embedded, ns, &root, 100).expect("index");
        drop(tmp); // the indexed tree disappears

        match check_disk_freshness(&embedded, ns).expect("the status check must not fail") {
            DiskCheck::Unreachable {
                root: reported,
                error,
            } => {
                assert_eq!(reported, root.to_string_lossy().into_owned());
                assert!(
                    error.contains("cannot read directory"),
                    "the error names the problem: {error}"
                );
            }
            other => panic!("expected Unreachable, got {other:?}"),
        }
    }

    #[test]
    fn disk_freshness_never_calls_an_unstamped_record_fresh() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();

        let embedded = open_in_memory();
        let ns = "disk_fresh_unstamped_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        // A record written by a generation that predates the stamp.
        let record = embedded.get(ns, "file:a.rs").unwrap().expect("record");
        let mut metadata = record.metadata.clone();
        metadata.remove("size");
        metadata.remove("mtime_ns");
        let mut input = MemoryInput::new(ns, record.key.clone(), record.payload.clone());
        input.metadata = metadata;
        embedded.put(input).unwrap();

        let report = checked(&embedded, ns);
        assert_eq!(
            report.changed,
            vec!["a.rs".to_string()],
            "without a stamp freshness cannot be proven: {report:?}"
        );
    }

    // ── `invokes` edges: Tauri command bridge ───────────────────────────────

    /// `(target, weight)` of the forward `invokes` edges of symbol `key`.
    fn invoke_targets(embedded: &Embedded, ns: &str, key: &str) -> Vec<(u128, f32)> {
        let record = embedded.get(ns, key).expect("get").expect("symbol record");
        let node = embedded
            .get_node(record.node_id)
            .expect("node")
            .expect("node exists");
        node.edges
            .iter()
            .filter(|e| !e.reverse && e.label == "invokes")
            .map(|e| (e.target, e.weight))
            .collect()
    }

    #[test]
    fn tauri_invoke_bridges_to_the_command_symbol() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src-tauri/src")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src-tauri/src/lib.rs"),
            "#[tauri::command]\nfn greet(name: String) -> String {\n    name\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export function callGreet() {\n    invoke('greet', { name: 'x' });\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tauri_bridge_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        let command = embedded
            .get(ns, "sym:src-tauri/src/lib.rs#fn:greet")
            .unwrap()
            .expect("greet command");
        let invoker = embedded
            .get(ns, "sym:src/main.ts#function:callGreet")
            .unwrap()
            .expect("callGreet invoker");
        let targets = invoke_targets(&embedded, ns, "sym:src/main.ts#function:callGreet");
        assert_eq!(targets.len(), 1, "one bridge edge: {targets:?}");
        assert_eq!(
            targets[0].0, command.node_id,
            "invoke('greet') in TS must point at the Rust #[tauri::command] greet"
        );
        assert!(
            targets[0].1 < 1.0,
            "a name-resolved bridge must never claim full confidence"
        );
        let evidence = embedded
            .get_edge_evidence(invoker.node_id, command.node_id, "invokes")
            .expect("get evidence")
            .expect("the invokes edge declares its resolution");
        assert_eq!(evidence.evidence.strategy.as_deref(), Some("tauri_invoke"));
    }

    #[test]
    fn tauri_bridge_resolves_a_command_from_an_unchanged_file() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src-tauri/src")).unwrap();
        fs::write(
            root.join("src-tauri/src/lib.rs"),
            "#[tauri::command]\nfn greet() {}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tauri_cross_pass_ns";
        index_repo(&embedded, ns, root, 100).expect("index the command alone");

        // The TS invoker arrives in a LATER pass: the Rust file is unchanged
        // and skipped by hash, so the command registry must span the namespace.
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export function callGreet() {\n    invoke('greet');\n}\n",
        )
        .unwrap();
        let second = index_repo(&embedded, ns, root, 100).expect("index the invoker");
        assert_eq!(second.skipped_unchanged, 1, "{second:?}");

        let command = embedded
            .get(ns, "sym:src-tauri/src/lib.rs#fn:greet")
            .unwrap()
            .expect("greet command");
        let targets = invoke_targets(&embedded, ns, "sym:src/main.ts#function:callGreet");
        assert_eq!(
            targets
                .into_iter()
                .map(|(target, _)| target)
                .collect::<Vec<_>>(),
            vec![command.node_id],
            "the command of an unchanged file must still resolve"
        );
    }

    #[test]
    fn dynamic_unknown_or_ambiguous_invokes_create_no_edge() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src-tauri/src")).unwrap();
        fs::write(
            root.join("src-tauri/src/lib.rs"),
            "#[tauri::command]\nfn greet() {}\n\n#[tauri::command]\nfn dup() {}\n\npub fn plain() {}\n",
        )
        .unwrap();
        fs::write(
            root.join("src-tauri/src/other.rs"),
            "#[tauri::command]\nfn dup() {}\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export function ok() {\n    invoke('greet');\n}\n\nexport function dynamic() {\n    invoke(cmd);\n    invoke(`greet`);\n}\n\nexport function unknown() {\n    invoke('missing');\n}\n\nexport function not_a_command() {\n    invoke('plain');\n}\n\nexport function ambiguous() {\n    invoke('dup');\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tauri_negative_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        assert_eq!(
            invoke_targets(&embedded, ns, "sym:src/main.ts#function:ok").len(),
            1,
            "the positive case must resolve, or the negatives prove nothing"
        );
        for caller in ["dynamic", "unknown", "not_a_command", "ambiguous"] {
            assert!(
                invoke_targets(&embedded, ns, &format!("sym:src/main.ts#function:{caller}"))
                    .is_empty(),
                "{caller} must not invent a bridge (dynamic string, missing command, \
                 non-command symbol or ambiguous command name)"
            );
        }
    }

    #[test]
    fn nested_command_attribute_does_not_mark_the_enclosing_function() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src-tauri/src")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        // The inner fn is not a symbol (the chunker does not descend into a
        // function body): its attribute must not mark the enclosing `outer`.
        fs::write(
            root.join("src-tauri/src/lib.rs"),
            "fn outer() {\n    #[tauri::command]\n    fn inner() {}\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export function call() {\n    invoke('outer');\n    invoke('inner');\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tauri_nested_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        assert!(
            invoke_targets(&embedded, ns, "sym:src/main.ts#function:call").is_empty(),
            "neither the enclosing fn nor the non-symbol inner fn is a Tauri command"
        );
    }

    #[test]
    fn invokes_edges_are_owned_rebuilt_and_never_duplicated() {
        use std::fs;

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        fs::create_dir_all(root.join("src-tauri/src")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src-tauri/src/lib.rs"),
            "#[tauri::command]\nfn greet() {}\n",
        )
        .unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export function callGreet() {\n    invoke('greet');\n    invoke('greet');\n}\n",
        )
        .unwrap();

        let embedded = open_in_memory();
        let ns = "test_tauri_owned_ns";
        index_repo(&embedded, ns, root, 100).expect("first index");
        assert_eq!(
            invoke_targets(&embedded, ns, "sym:src/main.ts#function:callGreet").len(),
            1,
            "two invoke sites of the same pair collapse into one edge"
        );

        // Unchanged pass: skipped by hash, the edge stays exactly once.
        index_repo(&embedded, ns, root, 100).expect("second index");
        assert_eq!(
            invoke_targets(&embedded, ns, "sym:src/main.ts#function:callGreet").len(),
            1,
            "an unchanged pass must not duplicate the edge"
        );

        // The invocation disappears: the invoker owns its edge and rebuilds it.
        fs::write(
            root.join("src/main.ts"),
            "export function callGreet() {\n    const x = 1;\n}\n",
        )
        .unwrap();
        index_repo(&embedded, ns, root, 100).expect("re-index");
        assert!(
            invoke_targets(&embedded, ns, "sym:src/main.ts#function:callGreet").is_empty(),
            "a removed invoke removes its bridge edge"
        );
    }
}
