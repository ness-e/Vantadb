//! Local filesystem wiki sources (MEM-29 — D36: local paths only, no network).
//!
//! Recursively discovers the files accepted by the document-ingestor registry
//! ([`super::ingestors::default_ingestors`]) under a root directory, enforcing:
//! - **Path traversal guard**: every file is canonicalized and must remain
//!   inside the canonicalized root (`starts_with`) — symlink escapes and
//!   `..`-crafted paths are rejected/skipped.
//! - **Traversal denylist**: dependency/build trees (`node_modules`, `dist`,
//!   `target`, …) and lock files are never walked (`SKIP_DIRS`,
//!   `SKIP_FILES`). Without it, widening acceptance to the registry would
//!   index `package-lock.json`, which is json.
//! - **`.gitignore`-aware**: the `.gitignore` of the scanned root *and* of every
//!   nested directory decide what is walked, so a repo's own `generated/` or
//!   `*.min.json` is honored (`FIND-120`). The supported subset and the measured
//!   losses live in the private `wiki::gitignore` module.
//! - **SOURCE_CHAR_BUDGET**: at most [`SOURCE_CHAR_BUDGET`] characters of
//!   rendered text are returned per scan (Vanta memory engine ingest-v2/index.ts:78); the
//!   file that crosses the budget is truncated to fit.
//! - Unreadable files are skipped with a trace log; non-UTF-8 files are
//!   skipped by the text consumers (pre-mortem: binary files mixed into the
//!   tree). The walker itself delivers raw bytes since `FIND-1108`, so binary
//!   formats (pdf/docx) can be ingested by [`super::ingestors`].
//!
//! The traversal itself (`collect_text_files`, `pub(crate)`) is shared with
//! the document ingestors (MEMG-08, `super::ingestors`) so the traversal guard
//! lives exactly once.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

use super::gitignore;
use super::ingestors::{default_ingestors, extension_of};

/// Total character budget for scanned sources (Vanta memory engine ingest-v2/index.ts:78).
pub const SOURCE_CHAR_BUDGET: usize = 28_000;

/// Directories the traversal never enters: dependency trees, build output and
/// VCS metadata. Matched on the directory **name** at any depth.
///
/// This is the floor, not the policy: a repo's own `.gitignore` is honored on
/// top of it ([`super::gitignore`]). The hardcoded list exists because
/// `node_modules`/`target`/`dist` are noise in every repo *and* because a
/// container directory scanned without a `.gitignore` still has to behave.
const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".next",
    ".turbo",
    ".venv",
    "__pycache__",
    "build",
    "dist",
    "node_modules",
    "target",
    "venv",
    "vendor",
];

/// File names never accepted, lowercased. Lock files are generated, huge, and
/// carry no knowledge a reader would want back.
const SKIP_FILES: &[&str] = &[
    "cargo.lock",
    "composer.lock",
    "gemfile.lock",
    "package-lock.json",
    "pipfile.lock",
    "poetry.lock",
    "pnpm-lock.yaml",
    "yarn.lock",
];

/// One discovered source.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceFile {
    /// Path relative to the scan root, forward-slash separated (stable across OS).
    pub rel_path: String,
    /// Plain-text content (markup rendered away by the registry's ingestor,
    /// possibly truncated to respect [`SOURCE_CHAR_BUDGET`]).
    pub content: String,
}

/// Recursively collect the sources the ingestor registry accepts under `root`,
/// oldest-budget-first in lexicographic path order. Errors with
/// [`Error::InvalidInput`] when the root does not exist / is not a directory.
///
/// The registry's ingestor for each extension renders the file to plain text
/// before it is handed over ([`super::ingestors::Ingestor::render`]): html
/// arrives without markup, and [`SOURCE_CHAR_BUDGET`] counts the rendered
/// text, not the markup that produced it.
pub fn scan_local_sources(root: &Path) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    let mut budget = SOURCE_CHAR_BUDGET;
    let registry = default_ingestors();
    collect_text_files(
        root,
        &|ext| registry.iter().any(|i| i.extensions().contains(&ext)),
        &mut |rel_path, bytes| {
            // FIND-1108: the walker delivers raw bytes so binary formats can
            // reach their ingestor; this text-only path keeps its contract by
            // decoding UTF-8 here and skipping anything else (same skip the
            // walker used to do with `read_to_string`).
            let Ok(content) = std::str::from_utf8(&bytes) else {
                tracing::debug!(path = %rel_path, "wiki scan: non-UTF-8 file skipped");
                return true;
            };
            // FIND-1109: deliver plain text to the chunker/LLM. The ingestor
            // that accepts the extension decides how (html strips tags and
            // script/style/comment bodies); the identity default leaves
            // already-plain formats untouched.
            let ext = extension_of(&rel_path);
            let rendered = match registry.iter().find(|i| i.extensions().contains(&ext)) {
                Some(ingestor) => ingestor.render(content),
                // `accept` above already filtered by the registry; defensive only.
                None => content.to_string(),
            };
            if rendered.is_empty() {
                // Pure markup (e.g. an html page with only script/style)
                // renders to nothing, and a parser panic renders to nothing
                // too: skip it like an empty file, but say so — every other
                // skip in this walk logs.
                tracing::warn!(
                    path = %rel_path,
                    "wiki scan: source rendered empty (pure markup or parser failure), skipped"
                );
                return true;
            }
            let char_count = rendered.chars().count();
            if char_count >= budget {
                // Budget exhausted: include the truncation that fits, then stop.
                files.push(SourceFile {
                    rel_path,
                    content: rendered.chars().take(budget).collect(),
                });
                budget = 0;
                return false;
            }
            budget -= char_count;
            files.push(SourceFile {
                rel_path,
                content: rendered,
            });
            true
        },
    )?;
    Ok(files)
}

/// Guard: `path` (already canonicalized) must stay inside canonicalized
/// `root`. Trust-boundary check against `..`/symlink escape.
fn ensure_within_root(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

/// Recursively collect files under `root` in deterministic (lexicographic
/// path) order, applying the shared traversal guard ([`ensure_within_root`]).
///
/// `accept` decides by file extension (no dot, as reported by `Path::extension`)
/// whether a file is eligible; `visit` receives `(rel_path, bytes)` for every
/// readable, non-empty accepted file and returns `false` to stop the walk
/// (callers use this for budget exhaustion). Bytes, not text: text-only
/// consumers decode UTF-8 themselves ([`scan_local_sources`]) while the
/// document ingestors hand them to their format parser. Only a missing/invalid
/// root is an error — unreadable files and escaping paths are skipped with a
/// trace log (pre-mortem: binary files mixed into the tree).
///
/// This is the single traversal implementation shared by the wiki scanner
/// ([`scan_local_sources`]) and the document ingestors (`super::ingestors`) —
/// the path-traversal guard must not be duplicated.
pub(crate) fn collect_text_files(
    root: &Path,
    accept: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(String, Vec<u8>) -> bool,
) -> Result<()> {
    let canon_root = root.canonicalize().map_err(|e| {
        Error::InvalidInput(format!(
            "wiki source root `{}` is not accessible: {e}",
            root.display()
        ))
    })?;
    if !canon_root.is_dir() {
        return Err(Error::InvalidInput(format!(
            "wiki source root `{}` is not a directory",
            root.display()
        )));
    }
    let mut rules = Vec::new();
    walk_files(&canon_root, &canon_root, &mut rules, accept, visit);
    Ok(())
}

/// Walk body of [`collect_text_files`]. Returns `false` when the walk must stop
/// (a `visit` callback signalled it); recursion propagates the stop.
///
/// `rules` is the `.gitignore` stack: each directory appends its own rules
/// before being walked and truncates back to its mark on exit, so a rule only
/// applies to the subtree below the file that declared it.
fn walk_files(
    root: &Path,
    dir: &Path,
    rules: &mut Vec<gitignore::Rule>,
    accept: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(String, Vec<u8>) -> bool,
) -> bool {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // Unreadable subtree: skip, do not fail the whole scan.
        Err(_) => return true,
    };
    let mark = rules.len();
    rules.extend(gitignore::read_rules(dir));
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort(); // deterministic discovery order
    for path in paths {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if meta.is_dir() {
            // FIND-120: `node_modules`, `dist`, `target` and friends are noise
            // in every repo; walking them costs I/O and pollutes the index.
            if SKIP_DIRS.contains(&name.as_str()) {
                tracing::debug!(path = %path.display(), "wiki scan: denylisted directory");
                continue;
            }
            if gitignore::is_ignored(rules, &path, true) {
                tracing::debug!(path = %path.display(), "wiki scan: directory ignored by .gitignore");
                continue;
            }
            if !walk_files(root, &path, rules, accept, visit) {
                rules.truncate(mark);
                return false;
            }
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        if gitignore::is_ignored(rules, &path, false) {
            tracing::debug!(path = %path.display(), "wiki scan: file ignored by .gitignore");
            continue;
        }
        if SKIP_FILES.contains(&name.as_str()) {
            tracing::debug!(path = %path.display(), "wiki scan: lock/generated file skipped");
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !accept(ext) {
            // FIND-1108: pdf/docx are document formats the default registry
            // accepts where a parser exists (host builds). When this registry
            // does not accept them (wasm: no pdf parser; custom registries),
            // say so instead of silently discarding them; everything else
            // stays a debug skip.
            if ext.eq_ignore_ascii_case("pdf") || ext.eq_ignore_ascii_case("docx") {
                tracing::warn!(
                    path = %path.display(),
                    "wiki scan: pdf/docx not accepted by this ingestor registry; file skipped"
                );
            } else {
                tracing::debug!(path = %path.display(), "wiki scan: skipped non-accepted entry");
            }
            continue;
        }
        // Traversal guard: resolve symlinks/`..` and require containment.
        let Ok(canon) = path.canonicalize() else {
            continue;
        };
        if !ensure_within_root(root, &canon) {
            tracing::warn!(
                path = %path.display(),
                "wiki scan: source escapes root, skipped"
            );
            continue;
        }
        let bytes = match std::fs::read(&canon) {
            Ok(bytes) => bytes,
            Err(_) => {
                tracing::debug!(path = %path.display(), "wiki scan: unreadable file skipped");
                continue;
            }
        };
        if bytes.is_empty() {
            continue;
        }
        if !visit(rel_path(root, &canon), bytes) {
            rules.truncate(mark);
            return false;
        }
    }
    rules.truncate(mark);
    true
}

/// Forward-slash relative path from `root` to `path` (both canonicalized).
fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn write(root: &Path, rel: &str, content: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, content).expect("write");
    }

    // ── (a) scanner descubre .md en path local recursivo ──

    #[test]
    fn scanner_discovers_md_files_recursively() {
        let root = temp_root();
        write(root.path(), "a.md", "root doc");
        write(root.path(), "sub/b.md", "nested doc");
        write(root.path(), "sub/deep/c.md", "deep doc");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["a.md", "sub/b.md", "sub/deep/c.md"]);
        assert_eq!(files[0].content, "root doc");
    }

    #[test]
    fn scanner_filters_non_registry_and_empty_files() {
        let root = temp_root();
        write(root.path(), "keep.md", "real");
        write(root.path(), "skip.png", "not text");
        write(root.path(), "empty.md", "");

        let files = scan_local_sources(root.path()).expect("scan");

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].rel_path, "keep.md");
    }

    /// FIND-120: the `.md`-only predicate was a relic — a multi-format registry
    /// (`ingestors::default_ingestors`) has decided acceptance since `42fb7c86a`.
    /// A scanner that answers a narrower format set than the registry is a second
    /// source of truth for the same decision.
    ///
    /// Scope: the text formats. Binary formats (pdf/docx) are accepted by the
    /// registry but not UTF-8 text, so this text-only scan skips them by design
    /// (`tests/wiki_ingestors.rs` covers that split).
    #[test]
    fn scanner_accepts_every_text_registry_format() {
        let root = temp_root();
        write(root.path(), "a.md", "doc");
        write(root.path(), "b.txt", "plain");
        write(root.path(), "c.json", "{}");
        write(root.path(), "d.csv", "x,y\n1,2\n");
        write(root.path(), "e.markdown", "doc");
        write(root.path(), "f.jsonl", "{}\n");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            rels,
            vec!["a.md", "b.txt", "c.json", "d.csv", "e.markdown", "f.jsonl"],
            "every extension the registry declares must be collected"
        );
    }

    /// The widening above is only safe with the traversal denylist: `json` is a
    /// registry format and `package-lock.json` is a json file. Measured against
    /// the widened predicate *without* the denylist, this test goes red — that
    /// is the whole point of keeping them in one commit.
    #[test]
    fn scanner_skips_dependency_noise() {
        let root = temp_root();
        write(root.path(), "keep.md", "real");
        write(root.path(), "node_modules/pkg/readme.md", "vendor noise");
        write(root.path(), "node_modules/pkg/data.json", "{}");
        write(root.path(), "dist/bundle.txt", "build output");
        write(root.path(), ".git/config.json", "{}");
        write(root.path(), "package-lock.json", "{}");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            rels,
            vec!["keep.md"],
            "node_modules/dist/.git and lock files must not be indexed"
        );
    }

    /// FIND-120 (a) — the population that decides whether a hand-rolled reader
    /// is enough: a real `.gitignore` with a negated rule, an ignored directory,
    /// a `**` globstar, and an anchored pattern — plus the two files that must
    /// survive **next to** a matching pattern (`keep.draft.md` re-included by
    /// `!keep.draft.md`, `docs/today.md` untouched by `docs/*.tmp.md`).
    ///
    /// The negations sit at the same level as their rule on purpose: git cannot
    /// re-include a file whose parent directory is excluded, so a negation
    /// *inside* `generated/` would be wrong to assert (see
    /// `negation_inside_an_ignored_directory_does_not_resurrect`).
    #[test]
    fn scanner_respects_gitignore_patterns() {
        let root = temp_root();
        write(
            root.path(),
            ".gitignore",
            concat!(
                "# build output\n",
                "\n",
                "generated/\n",
                "*.draft.md\n",
                "!keep.draft.md\n",
                "**/logs/**\n",
                "docs/*.tmp.md\n",
            ),
        );
        write(root.path(), "keep.md", "real");
        write(root.path(), "keep.draft.md", "re-included by the negation");
        write(root.path(), "other.draft.md", "ignored by *.draft.md");
        write(root.path(), "generated/out.md", "ignored directory");
        write(root.path(), "sub/logs/today.md", "ignored by **/logs/**");
        write(root.path(), "docs/today.tmp.md", "ignored by docs/*.tmp.md");
        write(root.path(), "docs/today.md", "near a pattern, must survive");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            rels,
            vec!["docs/today.md", "keep.draft.md", "keep.md"],
            "the .gitignore decides: ignored dir/globstar/anchored skip, negation and near-miss kept"
        );
    }

    /// A `.gitignore` in a subdirectory applies to that subtree only, and a
    /// later (deeper) rule overrides an earlier (parent) one — git's "last
    /// matching pattern decides", extended across the file stack.
    #[test]
    fn nested_gitignore_overrides_parent() {
        let root = temp_root();
        write(root.path(), ".gitignore", "*.log.md\n");
        write(root.path(), "sub/.gitignore", "!special.log.md\n");
        write(root.path(), "root.log.md", "ignored by the parent rule");
        write(
            root.path(),
            "sub/other.log.md",
            "ignored by the parent rule",
        );
        write(
            root.path(),
            "sub/special.log.md",
            "re-included by the deeper rule",
        );

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["sub/special.log.md"]);
    }

    /// Paridad con git, documentada: "It is not possible to re-include a file if
    /// a parent directory of that file is excluded". The walker prunes the
    /// ignored directory, so a negation inside it can never resurrect a file —
    /// which is exactly what git does. Not a bug; asserted so nobody "fixes" it.
    #[test]
    fn negation_inside_an_ignored_directory_does_not_resurrect() {
        let root = temp_root();
        write(root.path(), ".gitignore", "generated/\n");
        write(root.path(), "generated/.gitignore", "!keep.md\n");
        write(root.path(), "generated/keep.md", "cannot be re-included");
        write(root.path(), "outside.md", "real");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(rels, vec!["outside.md"]);
    }

    /// The gap this reader accepts, measured rather than assumed: character
    /// classes (`[abc]`, `[!abc]`) are matched **literally**, so a class pattern
    /// matches nothing. Pinned here so the day it is implemented the test says
    /// so, and so the limitation is visible in the suite instead of in a doc
    /// nobody reads. Upgrade path: `ignore`/`globset` if a repo needs classes.
    #[test]
    fn character_classes_are_a_documented_gap() {
        let root = temp_root();
        write(root.path(), ".gitignore", "docs/[ab].md\n");
        write(root.path(), "docs/a.md", "git would ignore this");
        write(root.path(), "docs/c.md", "neither matches the class");

        let files = scan_local_sources(root.path()).expect("scan");

        let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
        assert_eq!(
            rels,
            vec!["docs/a.md", "docs/c.md"],
            "unsupported class syntax matches nothing (documented loss, not a crash)"
        );
    }

    #[test]
    fn nonexistent_root_is_a_clear_error() {
        let err = scan_local_sources(Path::new("Z:/definitely/not/here")).unwrap_err();
        assert!(matches!(err, Error::InvalidInput(_)), "got {err:?}");
        let msg = err.to_string();
        assert!(msg.contains("not accessible"), "message: {msg}");
    }

    // ── (c) SOURCE_CHAR_BUDGET 28000 respeta ──

    #[test]
    fn total_content_respects_char_budget() {
        let root = temp_root();
        let big = "x".repeat(15_000);
        write(root.path(), "one.md", &big);
        write(root.path(), "two.md", &big);
        write(root.path(), "three.md", &big);

        let files = scan_local_sources(root.path()).expect("scan");

        let total: usize = files.iter().map(|f| f.content.chars().count()).sum();
        assert_eq!(total, SOURCE_CHAR_BUDGET, "budget consumed exactly");
        assert_eq!(files.len(), 2, "scan stops once the budget is exhausted");
        assert_eq!(files[0].content.chars().count(), 15_000, "first fits whole");
        assert_eq!(
            files[1].content.chars().count(),
            13_000,
            "second truncated to remaining budget"
        );
    }

    #[test]
    fn small_sources_stay_well_under_budget() {
        let root = temp_root();
        for i in 0..5 {
            write(root.path(), &format!("doc{i}.md"), &"y".repeat(100));
        }
        let files = scan_local_sources(root.path()).expect("scan");
        assert_eq!(files.len(), 5);
        let total: usize = files.iter().map(|f| f.content.chars().count()).sum();
        assert_eq!(total, 500);
    }

    // ── FIND-1109: el scan entrega texto plano al chunker ──

    /// The registry's ingestor renders each accepted format to plain text:
    /// html drops tags, script/style bodies and comments, and decodes entities.
    /// `SourceFile` carries no metadata, so the `<title>` does not travel here.
    #[test]
    fn scanner_renders_html_to_plain_text() {
        let root = temp_root();
        write(
            root.path(),
            "page.html",
            concat!(
                "<!DOCTYPE html><html><head><title>T</title>",
                "<style>body { color: red; }</style></head><body>",
                "<h1>Visible heading</h1>",
                "<script>var hidden = 'script-body';</script>",
                "<!-- comment-body -->",
                "<p>Visible &amp; paragraph</p></body></html>",
            ),
        );

        let files = scan_local_sources(root.path()).expect("scan");

        assert_eq!(files.len(), 1);
        let content = &files[0].content;
        assert!(content.contains("Visible heading"), "{content}");
        assert!(content.contains("Visible & paragraph"), "{content}");
        assert!(
            !content.contains("script-body"),
            "script bodies are stripped: {content}"
        );
        assert!(
            !content.contains("color: red"),
            "style bodies are stripped: {content}"
        );
        assert!(
            !content.contains("comment-body"),
            "comments are stripped: {content}"
        );
        assert!(!content.contains('<'), "no markup survives: {content}");
    }

    /// The budget counts the rendered text, not the markup that produced it:
    /// a file whose markup alone would exhaust it is delivered whole.
    #[test]
    fn html_markup_does_not_consume_the_budget() {
        let root = temp_root();
        let html = format!(
            "<script>{}</script><p>tiny</p>",
            "x".repeat(SOURCE_CHAR_BUDGET * 2)
        );
        write(root.path(), "big.html", &html);

        let files = scan_local_sources(root.path()).expect("scan");

        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].content, "tiny",
            "markup is not charged to the budget"
        );
    }

    /// ... and the other half of the contract: the rendered text IS charged.
    /// A `.md` file fills the budget minus ten; an html whose markup is 2x the
    /// budget but whose text is exactly ten chars fits whole, and one more char
    /// is truncated to the remaining budget. The total never exceeds 28k.
    #[test]
    fn html_text_is_charged_to_the_budget() {
        let fill = "a".repeat(SOURCE_CHAR_BUDGET - 10);
        let html = |text_chars: usize| {
            format!(
                "<style>{}</style><p>{}</p>",
                "x".repeat(SOURCE_CHAR_BUDGET * 2),
                "y".repeat(text_chars)
            )
        };

        let fits = temp_root();
        write(fits.path(), "a.md", &fill);
        write(fits.path(), "b.html", &html(10));
        let files = scan_local_sources(fits.path()).expect("scan");
        assert_eq!(files.len(), 2, "both files delivered");
        assert_eq!(files[1].content, "y".repeat(10), "rendered text fits whole");
        let total: usize = files.iter().map(|f| f.content.chars().count()).sum();
        assert_eq!(total, SOURCE_CHAR_BUDGET, "budget consumed exactly");

        let overflows = temp_root();
        write(overflows.path(), "a.md", &fill);
        write(overflows.path(), "b.html", &html(11));
        let files = scan_local_sources(overflows.path()).expect("scan");
        assert_eq!(files.len(), 2);
        assert_eq!(
            files[1].content,
            "y".repeat(10),
            "one char over the remaining budget is truncated to fit"
        );
        let total: usize = files.iter().map(|f| f.content.chars().count()).sum();
        assert_eq!(total, SOURCE_CHAR_BUDGET, "the 28k ceiling holds");
    }

    // ── (e) path traversal guard ──

    #[test]
    fn traversal_guard_rejects_paths_outside_root() {
        let root = temp_root();
        let outside = root.path().join("..").join("outside-target");
        fs::create_dir_all(&outside).expect("mkdir outside");

        let canon_outside = outside.canonicalize().expect("canonicalize outside");
        let canon_root = root.path().canonicalize().expect("canonicalize root");

        assert!(!ensure_within_root(&canon_root, &canon_outside));
        assert!(ensure_within_root(
            &canon_root,
            &canon_root.join("sub").join("page.md")
        ));
    }

    #[test]
    fn symlink_escaping_root_is_skipped() {
        let root = temp_root();
        write(root.path(), "inside.md", "inside content");
        let external = temp_root();
        write(external.path(), "secret.md", "should not leak");

        let link = root.path().join("escape.md");
        // Symlink creation may be unavailable on Windows without privileges —
        // only assert when the link could actually be created.
        let target = external.path().join("secret.md");
        let linked;
        #[cfg(unix)]
        {
            linked = std::os::unix::fs::symlink(&target, &link).is_ok();
        }
        #[cfg(windows)]
        {
            linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
        }
        if linked {
            let files = scan_local_sources(root.path()).expect("scan");
            let rels: Vec<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
            assert!(
                !rels.iter().any(|r| r.contains("escape")),
                "escaped symlink must not be collected: {rels:?}"
            );
            assert_eq!(files.len(), 1, "only inside.md survives");
        }
    }
}
