//! `code_watch` — freshness reporting and incremental sync (MGR-22 §3.3/§3.4).
//!
//! There is no daemon and no in-process watcher: the MCP server speaks stdio
//! and must keep its event loop free (spec §4 decision 4). This module is the
//! on-demand half of the contract that host hooks (git `post-commit`,
//! `post-merge`, `post-checkout`) call:
//!
//! - [`watch_repo`] reports freshness: it walks `root` with the same filters,
//!   denylist and caps as [`index_repo`], hashes every file with the same
//!   [`content_hash`] (chunker-version bound) and compares against the `hash`
//!   of the namespace's `file:` records. It writes nothing.
//! - [`watch_repo_sync`] runs that pass and then the incremental indexing pass
//!   (which already skips by hash and reconciles), reporting how many files
//!   were changed before it ran.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use vantadb::sdk::Value as SdkValue;
use vantadb::sdk::{Embedded, FilterOp, MemoryFilterItem, MemoryListOptions};

use super::{
    collect_source_files, content_hash, index_repo, metadata_str, rel_path, IndexError,
    IndexReport, KEY_FILE_PREFIX, MAX_FILE_BYTES, MAX_MAX_FILES,
};

/// Freshness of one namespace against the tree at `root` (read-only).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct WatchReport {
    /// Namespace inspected.
    pub namespace: String,
    /// Root directory walked.
    pub root: String,
    /// Files on disk whose content hash differs from their `file:` record, or
    /// that have no record in the namespace yet (sorted, `/`-separated).
    pub changed: Vec<String>,
    /// Walked files whose content hash matches their record.
    pub unchanged: usize,
    /// `file:` records whose path left the walked tree (rename/delete), the
    /// same set the sync sweeps. Empty when the walk was truncated: unvisited
    /// files are not missing (same rule as the orphan sweep).
    pub missing: Vec<String>,
    /// Newest `updated_at_ms` among the `file:` records, `None` when the
    /// namespace holds none.
    pub last_indexed: Option<u64>,
    /// The walk hit its cap and stopped collecting files.
    pub truncated: bool,
}

/// Outcome of `code_watch {sync: true}`: the indexing pass plus the number of
/// files the freshness pass had found changed before it ran.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct WatchSyncReport {
    /// The incremental indexing pass (hash-skipped, reconciled).
    #[serde(flatten)]
    pub index: IndexReport,
    /// `changed` count of the freshness pass that ran before the sync.
    pub changed_before: usize,
}

/// Report freshness of `namespace` against `root` without writing anything.
pub fn watch_repo(
    embedded: &Embedded,
    namespace: &str,
    root: &Path,
) -> Result<WatchReport, IndexError> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut truncated = false;
    if let Err(e) = std::fs::read_dir(root) {
        return Err(IndexError::Path(format!(
            "cannot read directory {root:?}: {e}"
        )));
    }
    // Same walk and filters as the indexing pass. The tool takes no
    // `max_files` (spec §3.4 contract), so the walk runs under the hard cap and
    // the sync below uses the same one: every file the report counted is a file
    // the pass can index. `truncated` tells the client when the cap was hit.
    collect_source_files(root, &mut files, &mut truncated, MAX_MAX_FILES);
    let walked: HashSet<String> = files.iter().map(|abs| rel_path(root, abs)).collect();

    // Existing manifests: path → declared hash, and the newest write stamp.
    // `path` metadata is the record's identity; a record without it falls
    // back to its key (same degradation as `code_files`).
    let mut records: HashMap<String, String> = HashMap::new();
    let mut last_indexed: Option<u64> = None;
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
                    limit: 500,
                    cursor,
                    include_quarantined: true,
                    ..MemoryListOptions::default()
                },
            )
            .map_err(IndexError::Engine)?;
        for record in &page.records {
            if !record.key.starts_with(KEY_FILE_PREFIX) {
                continue;
            }
            let path = metadata_str(&record.metadata, "path")
                .unwrap_or_else(|| record.key[KEY_FILE_PREFIX.len()..].to_string());
            records.insert(
                path,
                metadata_str(&record.metadata, "hash").unwrap_or_default(),
            );
            last_indexed =
                Some(last_indexed.map_or(record.updated_at_ms, |t| t.max(record.updated_at_ms)));
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }

    let mut changed: Vec<String> = Vec::new();
    let mut unchanged = 0usize;
    for abs in &files {
        // Mirror `index_repo`'s per-file skips: an oversized or unreadable
        // file is never indexed, so it is not claimed changed either.
        let Ok(meta) = std::fs::metadata(abs) else {
            continue;
        };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(abs) else {
            continue;
        };
        let rel = rel_path(root, abs);
        if records.get(&rel) == Some(&content_hash(&source)) {
            unchanged += 1;
        } else {
            changed.push(rel);
        }
    }
    changed.sort();

    // With a truncated walk, unvisited files are not missing (they would be
    // reported as orphans and the sync would keep them: same guard).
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

    Ok(WatchReport {
        namespace: namespace.to_string(),
        root: root.to_string_lossy().into_owned(),
        changed,
        unchanged,
        missing,
        last_indexed,
        truncated,
    })
}

/// Report freshness, then run the incremental indexing pass for `root`.
pub fn watch_repo_sync(
    embedded: &Embedded,
    namespace: &str,
    root: &Path,
) -> Result<WatchSyncReport, IndexError> {
    let freshness = watch_repo(embedded, namespace, root)?;
    let changed_before = freshness.changed.len();
    let index = index_repo(embedded, namespace, root, MAX_MAX_FILES)?;
    Ok(WatchSyncReport {
        index,
        changed_before,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vantadb::config::Config;

    fn open() -> Embedded {
        Embedded::open_with_config(Config::in_memory()).expect("open db")
    }

    fn write(root: &Path, rel: &str, content: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// `(key, version)` of every record: a rewrite bumps the version, so an
    /// equal snapshot proves the namespace was not written.
    fn snapshot(embedded: &Embedded, ns: &str) -> Vec<(String, u64)> {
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

    #[test]
    fn watch_reports_changed_unchanged_and_missing_without_writing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "a.rs", "pub fn a() {}\n");
        write(root, "b.rs", "pub fn b() {}\n");
        write(root, "sub/c.rs", "pub fn c() {}\n");

        let embedded = open();
        let ns = "watch_read_ns";
        index_repo(&embedded, ns, root, 100).expect("index");
        let before = snapshot(&embedded, ns);
        let file_records = before
            .iter()
            .filter(|(key, _)| key.starts_with("file:"))
            .count();
        assert_eq!(file_records, 3, "three file records: {before:?}");

        // One modified, one new, one deleted.
        write(root, "a.rs", "pub fn a() {\n    let _ = 1;\n}\n");
        write(root, "d.rs", "pub fn d() {}\n");
        std::fs::remove_file(root.join("sub/c.rs")).unwrap();

        let report = watch_repo(&embedded, ns, root).expect("watch");
        assert_eq!(
            report.changed,
            vec!["a.rs".to_string(), "d.rs".to_string()],
            "modified + never indexed"
        );
        assert_eq!(report.unchanged, 1, "b.rs only");
        assert_eq!(report.missing, vec!["sub/c.rs".to_string()]);
        assert!(report.last_indexed.is_some());
        assert!(!report.truncated);

        assert_eq!(
            snapshot(&embedded, ns),
            before,
            "code_watch without sync must not write the namespace"
        );
    }

    #[test]
    fn watch_sync_rewrites_only_changed_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "a.rs", "pub fn a() {}\n");
        write(root, "b.rs", "pub fn b() {}\n");
        write(root, "c.rs", "pub fn c() {}\n");

        let embedded = open();
        let ns = "watch_sync_ns";
        index_repo(&embedded, ns, root, 100).expect("index");

        write(root, "a.rs", "pub fn a() {\n    let _ = 1;\n}\n");
        write(root, "c.rs", "pub fn c() {\n    let _ = 2;\n}\n");

        let synced = watch_repo_sync(&embedded, ns, root).expect("sync");
        assert_eq!(synced.changed_before, 2);
        assert_eq!(
            synced.index.indexed_files, synced.changed_before,
            "the sync rewrites exactly the changed files: {:?}",
            synced.index
        );
        assert_eq!(synced.index.skipped_unchanged, 1, "b.rs is skipped by hash");

        // The freshness pass is clean afterwards.
        let after = watch_repo(&embedded, ns, root).expect("watch after sync");
        assert!(after.changed.is_empty(), "{after:?}");
        assert!(after.missing.is_empty(), "{after:?}");
        assert_eq!(after.unchanged, 3);
    }

    #[test]
    fn watch_reports_unknown_freshness_for_an_empty_namespace() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "a.rs", "pub fn a() {}\n");

        let embedded = open();
        let report = watch_repo(&embedded, "watch_empty_ns", root).expect("watch");
        assert_eq!(report.changed, vec!["a.rs".to_string()]);
        assert_eq!(report.unchanged, 0);
        assert!(report.missing.is_empty());
        assert!(report.last_indexed.is_none(), "no file record, no claim");
    }
}
