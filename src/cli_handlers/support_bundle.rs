//! `support-bundle` (FIND-630): one anonymised JSON file a maintainer can read.
//!
//! ## Why it exists
//!
//! VantaDB ships **zero telemetry**, and a database holds private data. That
//! leaves a bug report about someone else's install with two shapes: "it does
//! not work" (undiagnosable) or a zip of the `.vanta` directory (a data
//! export). This command is the third option: engine facts, counts and
//! platform, in one file that is safe to paste into an issue.
//!
//! ## The privacy contract — what is *not* in the bundle, and why
//!
//! The list is an allowlist, and it is repeated inside the bundle itself
//! (`excluded`) so the person sharing it can check rather than trust.
//!
//! | Never included | Why |
//! |---|---|
//! | Record payloads (text, JSON, blobs) | The user's data. Only their *byte count* is reported. |
//! | Vectors and embeddings | Invertible enough to reconstruct content; and useless for a bug report. |
//! | Raw namespace and key names | They name the user's tenants, projects and accounts. A SHA-256 prefix is reported instead — correlatable, not readable. |
//! | The absolute database path, hostname, username, environment | The path alone identifies a person and a machine. |
//! | Database files, WAL segments, snapshots | Copying them is a backup, not a diagnostic — the opposite of the point. |
//! | API keys, JWT secrets, connection strings | Configured credentials, never diagnostics. |
//! | Per-record timestamps, heat and last-access | Behavioural metadata: who used what, when. |
//!
//! **Declared ceiling of the hash:** a *guessable* namespace (a domain, a
//! project name) is recoverable from its SHA-256 prefix by dictionary. The
//! prefix protects names that are not already public knowledge; it is not a
//! confidentiality guarantee for `acme-corp`. The bundle says so in `notes`.

use crate::cli_handlers::{
    human_readable_size, open_database, print_json, print_success, FIELD_NAMESPACE, FIELD_PAYLOAD,
};
use crate::error::{ChainedError, Error, Result};
use crate::node::{FieldValue, NodeFlags};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use web_time::{SystemTime, UNIX_EPOCH};

/// Schema of the emitted document. Bumped when a key changes meaning.
const BUNDLE_FORMAT: u32 = 1;

/// Hex chars kept from the namespace SHA-256 (64 bits): enough to correlate
/// two bundles, short enough that the digest is not a fingerprint corpus.
const HASH_PREFIX_CHARS: usize = 16;

/// Depth cap for the on-disk footprint walk.
const MAX_WALK_DEPTH: usize = 4;

/// Compile-time feature flags a maintainer asks about first.
const MEANINGFUL_FEATURES: &[(&str, bool)] = &[
    ("cli", cfg!(feature = "cli")),
    ("fjall", cfg!(feature = "fjall")),
    ("rocksdb", cfg!(feature = "rocksdb")),
    ("server", cfg!(feature = "server")),
    ("tui", cfg!(feature = "tui")),
    ("encryption", cfg!(feature = "encryption")),
    ("prometheus", cfg!(feature = "prometheus")),
    ("embed-local", cfg!(feature = "embed-local")),
    ("remote-inference", cfg!(feature = "remote-inference")),
    ("rayon", cfg!(feature = "rayon")),
];

/// What is deliberately absent, emitted with the bundle.
const EXCLUDED: &[&str] = &[
    "record payloads — only their byte count is reported",
    "vectors and embeddings — invertible, and not needed to diagnose",
    "raw namespace and key names — SHA-256 prefix only",
    "absolute database path, hostname, username, environment variables",
    "database files, WAL segments and snapshots — never copied, never read as bytes",
    "API keys, JWT secrets and connection strings",
    "per-record timestamps, heat and last-access patterns",
];

/// Write an anonymised diagnostic bundle for the database at `db_path`.
///
/// Never fails because the database is broken — that is the case it exists for.
/// It fails only if the destination cannot be written.
pub fn cmd_support_bundle(db_path: &str, out: Option<&str>, json_output: bool) -> Result<()> {
    let bundle = build_bundle(db_path);
    let path = out
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("vanta-support-{}.json", now_ms())));
    let body = serde_json::to_string_pretty(&bundle)
        .map_err(|e| Error::Cli(ChainedError::msg(format!("bundle serialization: {e}"))))?;
    std::fs::write(&path, &body).map_err(|e| {
        Error::Cli(ChainedError::msg(format!(
            "cannot write support bundle to '{}': {e}",
            path.display()
        )))
    })?;

    if json_output {
        print_json(&bundle)?;
    } else {
        print_success(&format!(
            "support bundle written to {} ({})",
            path.display(),
            human_readable_size(body.len() as u64)
        ));
    }
    Ok(())
}

/// Assemble the document. Every value here is derived, never copied.
fn build_bundle(db_path: &str) -> serde_json::Value {
    let path = Path::new(db_path);
    let path_present = path.exists();
    let (file_count, disk_bytes) = disk_footprint(path);
    let database = database_section(db_path, path_present);

    serde_json::json!({
        "bundle_format": BUNDLE_FORMAT,
        "generated_at_ms": now_ms(),
        "engine": {
            "version": env!("CARGO_PKG_VERSION"),
            "features": MEANINGFUL_FEATURES
                .iter()
                .map(|(name, on)| serde_json::json!({ "name": name, "enabled": on }))
                .collect::<Vec<_>>(),
        },
        "platform": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "family": std::env::consts::FAMILY,
            "cpus": std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(0),
        },
        "database": database,
        "disk": {
            "path_present": path_present,
            "file_count": file_count,
            "bytes": disk_bytes,
        },
        "excluded": EXCLUDED,
        "notes": [
            "namespace labels are SHA-256 prefixes: correlatable across bundles, \
             not reversible — but a guessable namespace is recoverable by dictionary",
            "no payload, vector or key content is read into the bundle",
            "a database that cannot be opened still yields a bundle (opened=false)",
            "a store open for writing holds an EXCLUSIVE lock, so a second — even \
             read-only — open cannot take its SHARED lock: with a live writer the \
             database section is opened=false (Database busy) and only the build, \
             platform and disk sections are populated",
            "scan_ok=false means the scan failed; records can still be lower than \
             node_count when individual nodes could not be decoded (pre-existing \
             engine behaviour), so compare the two rather than trusting scan_ok",
        ],
    })
}

/// Engine facts for the store at `db_path`, or the reason it could not open.
fn database_section(db_path: &str, path_present: bool) -> serde_json::Value {
    if !path_present {
        return serde_json::json!({
            "path_present": false,
            "opened": false,
            "open_error": "database directory does not exist",
            "scan_ok": false,
            "scan_error": null,
        });
    }

    // Read-only: a support bundle must not mutate the store it is diagnosing.
    let engine = match open_database(db_path, true) {
        Ok(engine) => engine,
        Err(e) => {
            return serde_json::json!({
                "path_present": true,
                "opened": false,
                "open_error": redact(&e.to_string(), db_path),
                "scan_ok": false,
                "scan_error": null,
            })
        }
    };

    let stats = engine.stats();
    // ponytail: full scan, same cost as `stats` (`engine.scan_nodes`); a
    // streaming count would matter past ~10^6 nodes and is not built yet.
    //
    // A failed scan must NOT read as an empty database: `records: 0` with no
    // marker is indistinguishable from "no records", and a broken store is the
    // case this command exists for.
    let (nodes, scan_error) = match engine.scan_nodes() {
        Ok(nodes) => (nodes, None),
        Err(e) => (Vec::new(), Some(redact(&e.to_string(), db_path))),
    };

    let mut buckets: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut vector_records = 0u64;
    let mut payload_bytes = 0u64;
    for node in &nodes {
        let has_vector = node.flags.is_set(NodeFlags::HAS_VECTOR);
        if has_vector {
            vector_records += 1;
        }
        if let Some(FieldValue::String(payload)) = node.relational.get(FIELD_PAYLOAD) {
            payload_bytes += payload.len() as u64;
        }
        let label = match node.relational.get(FIELD_NAMESPACE) {
            Some(FieldValue::String(ns)) => hash_name(ns),
            // Records written outside the memory API carry no namespace field.
            _ => hash_name(""),
        };
        let entry = buckets.entry(label).or_insert((0, 0));
        entry.0 += 1;
        if has_vector {
            entry.1 += 1;
        }
    }

    let namespaces: Vec<serde_json::Value> = buckets
        .into_iter()
        .map(|(sha256, (records, vectors))| {
            serde_json::json!({ "sha256": sha256, "records": records, "vector_records": vectors })
        })
        .collect();

    let config = engine.config();
    serde_json::json!({
        "path_present": true,
        "opened": true,
        "read_only": true,
        "node_count": stats.node_count,
        "cache_entries": stats.cache_entries,
        "logical_bytes": stats.logical_bytes,
        "physical_rss": stats.physical_rss,
        "scan_ok": scan_error.is_none(),
        "scan_error": scan_error,
        "records": nodes.len(),
        "vector_records": vector_records,
        "payload_bytes": payload_bytes,
        "namespace_count": namespaces.len(),
        "namespaces": namespaces,
        "config": {
            "backend": format!("{:?}", config.backend_kind),
            "max_k": crate::config::MAX_K,
            "encryption": config.encryption_key.is_some() || config.encryption_key_file.is_some(),
        },
    })
}

/// Sum of file sizes and file count under `path`, names discarded.
///
/// Iterative-free recursion with a depth cap: a broken store can contain a
/// pathological tree, and the footprint is a convenience, not a contract.
fn disk_footprint(path: &Path) -> (u64, u64) {
    fn walk(dir: &Path, depth: usize, files: &mut u64, bytes: &mut u64) {
        if depth > MAX_WALK_DEPTH {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                walk(&entry.path(), depth + 1, files, bytes);
            } else if meta.is_file() {
                *files += 1;
                *bytes += meta.len();
            }
        }
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    if path.is_dir() {
        walk(path, 0, &mut files, &mut bytes);
    } else if path.is_file() {
        files = 1;
        bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
    }
    (files, bytes)
}

/// `SHA-256(name)` hex, first [`HASH_PREFIX_CHARS`] chars.
fn hash_name(name: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(name.as_bytes());
    format!("{digest:x}")[..HASH_PREFIX_CHARS].to_string()
}

/// Keep the absolute path (and with it the username) out of an engine error.
///
/// The engine may report the **canonical** form even when the caller passed a
/// relative path, so both spellings are substituted — including the Windows
/// verbatim prefix (`\\?\C:\…`), which is not a string prefix of `C:\…`.
fn redact(message: &str, db_path: &str) -> String {
    let mut out = message.replace(db_path, "<db-path>");
    if let Ok(canonical) = std::fs::canonicalize(db_path) {
        let canonical = canonical.to_string_lossy();
        out = out.replace(canonical.as_ref(), "<db-path>");
        out = out.replace(strip_verbatim(canonical.as_ref()), "<db-path>");
    }
    out
}

/// Drop the Windows verbatim prefix, if present. A no-op elsewhere, which is
/// why it is a named function: the test can exercise the transformation on any
/// platform instead of only on the one whose `canonicalize` adds the prefix.
fn strip_verbatim(path: &str) -> &str {
    path.strip_prefix(r"\\?\").unwrap_or(path)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `strip_verbatim` is pure, so the branch the Windows `canonicalize` adds is
    /// exercised on every platform — the `redact` test below cannot, because on
    /// Linux the canonical form has no prefix and the first replacement already
    /// satisfies the assertion.
    #[test]
    fn strip_verbatim_drops_only_the_windows_prefix() {
        assert_eq!(strip_verbatim(r"\\?\C:\data\db"), r"C:\data\db");
        assert_eq!(strip_verbatim("/var/lib/vantadb"), "/var/lib/vantadb");
        assert_eq!(strip_verbatim(r"C:\data\db"), r"C:\data\db");
    }

    /// The engine reports the **canonical** path even when the caller passed a
    /// relative one, so redacting only the argument would leave the absolute
    /// path (and the username inside it) in `open_error`.
    #[test]
    fn redact_covers_the_verbatim_and_canonical_spellings() {
        let canonical = std::fs::canonicalize(".").expect("canonicalize cwd");
        let canonical = canonical.to_string_lossy().into_owned();
        // The spelling an engine error is most likely to carry: the same path
        // without the Windows verbatim prefix (`\\?\`).
        let plain = canonical
            .strip_prefix(r"\\?\")
            .unwrap_or(&canonical)
            .to_string();

        let message = format!("open failed: {plain}\\data\\.vanta.lock");
        let redacted = redact(&message, &canonical);

        assert!(
            !redacted.contains(&plain),
            "absolute path survived redaction: {redacted}"
        );
        assert!(redacted.contains("<db-path>"), "{redacted}");
    }
}
