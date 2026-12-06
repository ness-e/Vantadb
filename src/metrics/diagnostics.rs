//! Inspectable diagnostics snapshot (FIND-220).
//!
//! # Policy: local-on, remote-off
//!
//! - **Local** is always on. [`dump_diagnostics`] needs no flag and no feature
//!   gate: it reads the counters the engine already keeps in memory
//!   ([`operational_metrics_snapshot`], [`memory_breakdown_snapshot`]) and
//!   [`write_diagnostics_snapshot`] writes them to a local file. No socket is
//!   opened anywhere in this module.
//! - **Remote** is off unless explicitly opted in. The only anonymous upload
//!   lives in [`crate::telemetry`], gated on `VANTADB_TELEMETRY=1` with
//!   `DO_NOT_TRACK=1` overriding it. This module never sends; it only *reports*
//!   which path is live, so a snapshot can be inspected before anyone shares it.
//!   Declared limit: "no egress" is proven *for this module* (no client, no
//!   socket) and *for the remote default* (opt-in, tested). It is not a
//!   repo-wide proof — that claim needs an audit of every module, not a unit
//!   test here.
//! - `local_metrics_enabled` stays `true` under `DO_NOT_TRACK=1` on purpose:
//!   DNT governs *tracking* (sending identifiers somewhere), and these are
//!   in-process counters that never leave the machine.
//!
//! # Privacy: allowlist, by construction
//!
//! The snapshot is an allowlist, not a filtered dump: schema/version/OS/arch,
//! the two existing numeric snapshots, and the policy flags. There are no
//! payloads, vectors, namespaces, metadata keys, file paths, config values or
//! identifiers — and `test_diagnostics_snapshot_is_allowlisted` walks the whole
//! JSON tree, so any field added later with free-form content fails the test.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::core::{
    memory_breakdown_snapshot, operational_metrics_snapshot, MemoryBreakdownSnapshot,
    OperationalMetricsSnapshot,
};
use crate::error::{Error, Result};

/// Wire schema of [`DiagnosticsSnapshot`].
///
/// Bumped when a key is renamed or a section is removed; adding a numeric field
/// is not a schema change.
pub const DIAGNOSTICS_SCHEMA_VERSION: &str = "1.0.0";

/// Which telemetry paths are live for this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DiagnosticsPolicy {
    /// Local counters and the local snapshot file. Always `true`: it is
    /// in-memory, needs no flag and has no egress.
    pub local_metrics_enabled: bool,
    /// Anonymous remote upload. `false` unless explicitly opted in.
    pub remote_upload_enabled: bool,
}

/// Inspectable point-in-time snapshot of what the engine counts, plus which
/// telemetry paths are live.
///
/// Safe to paste into an issue: no payloads, no vectors, no metadata keys, no
/// namespaces, no file paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DiagnosticsSnapshot {
    /// Wire schema (see [`DIAGNOSTICS_SCHEMA_VERSION`]).
    pub schema_version: &'static str,
    /// `vantadb` crate version.
    pub engine_version: &'static str,
    /// Host operating system.
    pub os: &'static str,
    /// Host CPU architecture.
    pub arch: &'static str,
    /// Local/remote telemetry state.
    pub policy: DiagnosticsPolicy,
    /// Operational counters and latency high-water marks.
    pub operational: OperationalMetricsSnapshot,
    /// Per-subsystem memory breakdown at snapshot time.
    pub memory: MemoryBreakdownSnapshot,
}

impl DiagnosticsSnapshot {
    fn collect(remote_upload_enabled: bool) -> Self {
        Self {
            schema_version: DIAGNOSTICS_SCHEMA_VERSION,
            engine_version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            policy: DiagnosticsPolicy {
                local_metrics_enabled: true,
                remote_upload_enabled,
            },
            operational: operational_metrics_snapshot(),
            memory: memory_breakdown_snapshot(),
        }
    }
}

/// Snapshot resolved against the current process environment.
///
/// Always available and always local: reading counters and building this value
/// touches nothing outside the process.
pub fn dump_diagnostics() -> DiagnosticsSnapshot {
    DiagnosticsSnapshot::collect(crate::telemetry::is_telemetry_enabled())
}

/// Deterministic variant of [`dump_diagnostics`] for callers (and tests) that
/// already hold the telemetry environment values.
///
/// Mirrors [`crate::telemetry::is_telemetry_enabled_from`] so the opt-in rule
/// lives in exactly one place.
pub fn dump_diagnostics_from(
    do_not_track: Option<&str>,
    vantadb_telemetry: Option<&str>,
) -> DiagnosticsSnapshot {
    DiagnosticsSnapshot::collect(crate::telemetry::is_telemetry_enabled_from(
        do_not_track,
        vantadb_telemetry,
    ))
}

/// Write [`dump_diagnostics`] to `path` as pretty JSON.
///
/// Local file only: this is the "inspect before sharing" step, and it never
/// opens a socket.
///
/// # Errors
///
/// Returns [`Error::Io`] if serialization or the write fails.
pub fn write_diagnostics_snapshot(path: &Path) -> Result<()> {
    let json = serde_json::to_string_pretty(&dump_diagnostics())
        .map_err(|e| Error::Io(std::io::Error::other(format!("diagnostics snapshot: {e}"))))?;
    std::fs::write(path, json)?;
    Ok(())
}

/// File name of the startup snapshot inside the database data directory.
///
/// `pub(crate)`: the name is an implementation detail (the contract is "inside
/// the data dir"), and `pub` would turn renaming the file into a breaking
/// change.
pub(crate) const DIAGNOSTICS_SNAPSHOT_FILE: &str = "diagnostics.json";

/// [`write_diagnostics_snapshot_rotated`] with the previous file moved to
/// `diagnostics.json.1` — **one** backup, never a growing set of files.
///
/// This is the primitive behind the startup write: the caller owns the
/// directory decision, this owns the rotation. Rotate-then-write, so a failed
/// write still leaves the previous snapshot readable as `.1`.
///
/// `dir` must already exist — it is the engine's data dir, created at open;
/// this never creates it.
///
/// Declared limit: `remove_file` + `rename` is not atomic, so a crash between
/// the two loses the `.1` backup. It never loses the file being written (that
/// one is written last), and `fs::write` is not fsynced on purpose: this is a
/// file for a human to read, not a durability artefact.
///
/// # Errors
///
/// Returns [`Error::Io`] if the rotation or the write fails.
pub fn write_diagnostics_snapshot_rotated(dir: &Path) -> Result<PathBuf> {
    let path = dir.join(DIAGNOSTICS_SNAPSHOT_FILE);
    if path.exists() {
        let backup = rotated_path(&path);
        // Windows refuses to rename onto an existing file, so the backup is
        // unlinked first. A missing backup is the normal first-rotation case.
        match std::fs::remove_file(&backup) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        std::fs::rename(&path, &backup)?;
    }
    write_diagnostics_snapshot(&path)?;
    Ok(path)
}

/// `diagnostics.json` → `diagnostics.json.1` (append, do not replace the
/// extension — the file keeps its `.json` name so a human can still open it).
fn rotated_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".1");
    PathBuf::from(name)
}

/// Write the startup snapshot into `data_dir`, logging and continuing on
/// failure (permissions, full disk).
///
/// The empty `()` return type is the contract: a diagnostics write can never
/// fail a database open.
pub(crate) fn autowrite_startup_snapshot(data_dir: &Path) {
    if let Err(e) = write_diagnostics_snapshot_rotated(data_dir) {
        tracing::warn!(
            dir = %data_dir.display(),
            error = %e,
            "diagnostics snapshot skipped: could not write it"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use serde_json::Value;

    /// Every top-level key the snapshot may carry.
    const ALLOWED_TOP_LEVEL: [&str; 7] = [
        "schema_version",
        "engine_version",
        "os",
        "arch",
        "policy",
        "operational",
        "memory",
    ];

    /// Every key the policy block may carry.
    const ALLOWED_POLICY: [&str; 2] = ["local_metrics_enabled", "remote_upload_enabled"];

    /// Substrings that must never appear in a key. Each names a class of user
    /// data or an egress surface. Deliberately **not** included: `vector` and
    /// `key` — both are legitimate counter vocabulary
    /// (`planner_vector_only_queries`), and a *content* leak is caught by the
    /// leaf-type rule below, which is exact instead of a substring guess.
    const FORBIDDEN_KEY_FRAGMENTS: [&str; 8] = [
        "payload",
        "namespace",
        "secret",
        "token",
        "embedding",
        "path",
        "url",
        "host",
    ];

    /// Identifier words forbidden as a **whole `_`-separated token**.
    ///
    /// Strings and arrays are rejected exactly by the leaf rules below, so the
    /// remaining hole is a *numeric* identifier (`node_id: u128`,
    /// `tenant_hash: u64`). Matching whole tokens instead of substrings is what
    /// lets `hybrid_query_ms` and `planner_vector_only_queries` through while
    /// still catching `..._id`, `..._ids` and friends.
    ///
    /// Declared limit: this list only catches identifier names someone thought
    /// of. It is a tripwire for review, not a proof of completeness — the proof
    /// is "no free string, no array, exact key set".
    const FORBIDDEN_KEY_TOKENS: [&str; 17] = [
        "id",
        "ids",
        "key",
        "keys",
        "user",
        "tenant",
        "session",
        "collection",
        "file",
        "dir",
        "db",
        "ip",
        "uri",
        "table",
        "bucket",
        "owner",
        "actor",
    ];

    fn tree() -> Value {
        serde_json::to_value(dump_diagnostics_from(None, None)).expect("snapshot serializes")
    }

    /// Collect every object key, every leaf, and whether any array exists.
    fn walk(value: &Value, keys: &mut Vec<String>, leaves: &mut Vec<Value>, arrays: &mut usize) {
        match value {
            Value::Object(map) => {
                for (k, child) in map {
                    keys.push(k.clone());
                    walk(child, keys, leaves, arrays);
                }
            }
            Value::Array(items) => {
                *arrays += 1;
                for child in items {
                    walk(child, keys, leaves, arrays);
                }
            }
            leaf => leaves.push(leaf.clone()),
        }
    }

    fn keys_of(value: &Value) -> Vec<String> {
        value
            .as_object()
            .expect("must be a JSON object")
            .keys()
            .cloned()
            .collect()
    }

    #[test]
    fn test_diagnostics_snapshot_is_allowlisted() {
        let snapshot = tree();

        // Exact key set, both directions: nothing missing, nothing extra.
        let mut top = keys_of(&snapshot);
        top.sort();
        let mut expected = ALLOWED_TOP_LEVEL.map(str::to_string).to_vec();
        expected.sort();
        assert_eq!(
            top, expected,
            "top-level key set drifted from the allowlist"
        );

        let mut policy = keys_of(&snapshot["policy"]);
        policy.sort();
        let mut expected_policy = ALLOWED_POLICY.map(str::to_string).to_vec();
        expected_policy.sort();
        assert_eq!(
            policy, expected_policy,
            "policy key set drifted from the allowlist"
        );

        let mut keys = Vec::new();
        let mut leaves = Vec::new();
        let mut arrays = 0usize;
        walk(&snapshot, &mut keys, &mut leaves, &mut arrays);

        for key in &keys {
            let lower = key.to_ascii_lowercase();
            for fragment in FORBIDDEN_KEY_FRAGMENTS {
                assert!(
                    !lower.contains(fragment),
                    "key `{key}` names user data or an egress surface (`{fragment}`)"
                );
            }
            for token in lower.split('_') {
                assert!(
                    !FORBIDDEN_KEY_TOKENS.contains(&token),
                    "key `{key}` is an identifier-shaped field (`{token}`); a numeric id is \
                     exactly what the leaf-type rule cannot reject"
                );
            }
        }

        // A vector is a JSON array; the snapshot must carry none. This is what
        // makes "no vectors" mechanical instead of a naming convention.
        assert_eq!(
            arrays, 0,
            "snapshot must be flat scalars: a JSON array is how a vector would look"
        );

        // A payload, a metadata key name or an identifier is a `String`. The
        // snapshot may carry only the four metadata constants, so "no other
        // string anywhere in the tree" is what makes the allowlist mechanical
        // rather than a review promise.
        let allowed = [
            DIAGNOSTICS_SCHEMA_VERSION,
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
        ];
        for leaf in &leaves {
            match leaf {
                Value::String(s) => assert!(
                    allowed.contains(&s.as_str()),
                    "free-form string leaked into the snapshot: {s}"
                ),
                // `Option<u64>` serializes to a number or null; everything else
                // here is a counter or a policy flag.
                Value::Null | Value::Bool(_) | Value::Number(_) => {}
                other => panic!("unexpected leaf shape in the snapshot: {other}"),
            }
        }
    }

    #[test]
    fn test_local_on_remote_off_by_default() {
        let default = dump_diagnostics_from(None, None);
        assert!(
            default.policy.local_metrics_enabled,
            "local collection must work with no flag"
        );
        assert!(
            !default.policy.remote_upload_enabled,
            "no egress without an explicit opt-in"
        );

        let opted_in = dump_diagnostics_from(None, Some("1"));
        assert!(opted_in.policy.local_metrics_enabled);
        assert!(
            opted_in.policy.remote_upload_enabled,
            "an explicit opt-in must still be honoured"
        );

        let do_not_track = dump_diagnostics_from(Some("1"), Some("1"));
        assert!(
            !do_not_track.policy.remote_upload_enabled,
            "DO_NOT_TRACK overrides the opt-in"
        );
        assert!(
            do_not_track.policy.local_metrics_enabled,
            "DO_NOT_TRACK is about tracking, not about local counters"
        );
    }

    #[test]
    fn test_write_diagnostics_snapshot_roundtrips() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("diagnostics.json");

        write_diagnostics_snapshot(&path).expect("write snapshot");

        let text = std::fs::read_to_string(&path).expect("read snapshot");
        let parsed: Value = serde_json::from_str(&text).expect("snapshot must be valid JSON");
        assert_eq!(parsed["schema_version"], DIAGNOSTICS_SCHEMA_VERSION);
    }

    // ─── FIND-220 (option B): snapshot at startup ──────────────────────
    //
    // Three faces of the same wiring: it writes, it rotates, and it can be
    // switched off — plus the one that matters most, that a failed write never
    // takes the open down with it.

    fn open_db(root: &Path, autowrite: bool) {
        let config = crate::config::Config {
            storage_path: root.to_string_lossy().into_owned(),
            diagnostics_autowrite: autowrite,
            ..Default::default()
        };
        crate::Embedded::open_with_config(config)
            .expect("open database")
            .close()
            .expect("close database");
    }

    fn snapshot_path(root: &Path) -> PathBuf {
        root.join("data").join(DIAGNOSTICS_SNAPSHOT_FILE)
    }

    /// Face (a): opening the database leaves the snapshot in **its** data dir
    /// (never in the process CWD) and the file is the allowlisted snapshot.
    #[test]
    fn test_startup_autowrite_writes_the_snapshot_into_the_data_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        open_db(dir.path(), true);

        let path = snapshot_path(dir.path());
        assert!(path.exists(), "the open must leave {}", path.display());
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read snapshot"))
                .expect("snapshot must be valid JSON");
        assert_eq!(parsed["schema_version"], DIAGNOSTICS_SCHEMA_VERSION);
        assert!(
            !dir.path().join(DIAGNOSTICS_SNAPSHOT_FILE).exists(),
            "the snapshot belongs in the data dir, not next to it"
        );
    }

    /// Face (b): the previous snapshot moves to `.1` — one backup, never a
    /// growing set of files.
    #[test]
    fn test_autowrite_rotates_the_previous_snapshot_to_one_backup() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = snapshot_path(dir.path());
        let backup = dir.path().join("data").join("diagnostics.json.1");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("data dir");

        std::fs::write(&path, r#"{"sentinel":true}"#).expect("seed previous snapshot");
        write_diagnostics_snapshot_rotated(path.parent().expect("parent")).expect("first write");

        assert_eq!(
            std::fs::read_to_string(&backup).expect("read backup"),
            r#"{"sentinel":true}"#,
            "the previous snapshot is the one that rotates to .1"
        );
        let first: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read snapshot"))
                .expect("valid JSON");
        assert_eq!(first["schema_version"], DIAGNOSTICS_SCHEMA_VERSION);

        // A second run rotates what the first one wrote — still exactly one backup.
        write_diagnostics_snapshot_rotated(path.parent().expect("parent")).expect("second write");
        let second: Value =
            serde_json::from_str(&std::fs::read_to_string(&backup).expect("read backup"))
                .expect("valid JSON");
        assert_eq!(second["schema_version"], DIAGNOSTICS_SCHEMA_VERSION);

        let kept = std::fs::read_dir(path.parent().expect("parent"))
            .expect("read data dir")
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("diagnostics.json")
            })
            .count();
        assert_eq!(kept, 2, "one snapshot + one backup, never an accumulation");
    }

    /// Face (c): `diagnostics_autowrite = false` writes nothing.
    #[test]
    fn test_autowrite_disabled_writes_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        open_db(dir.path(), false);

        let path = snapshot_path(dir.path());
        assert!(
            !path.exists(),
            "diagnostics_autowrite=false must not leave {}",
            path.display()
        );
    }

    /// A write failure (permissions / ENOSPC stand-in) must not abort the open.
    ///
    /// `autowrite_startup_snapshot` returns `()`, so it cannot propagate by
    /// signature; this test proves it also does not panic and that the open
    /// still succeeds with the previous snapshot untouched. The second half
    /// clears the poison and reopens: that is what proves the first open
    /// really *tried* to write (a green "nothing changed" would otherwise also
    /// hold if the gate were deleted) — and it exercises rotation through two
    /// real opens, not just the primitive.
    #[test]
    fn test_a_failed_autowrite_does_not_abort_the_open() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = snapshot_path(dir.path());
        let data = path.parent().expect("parent");
        let backup = data.join("diagnostics.json.1");
        std::fs::create_dir_all(data).expect("data dir");
        std::fs::write(&path, r#"{"sentinel":true}"#).expect("seed previous snapshot");
        // Rotation removes `.1` before renaming onto it; a *directory* there
        // makes that removal fail on Windows (access denied) and on Unix
        // (EISDIR) — the same fail path ENOSPC takes, without a full disk.
        std::fs::create_dir_all(&backup).expect("poison rotation");

        open_db(dir.path(), true);

        assert_eq!(
            std::fs::read_to_string(&path).expect("read snapshot"),
            r#"{"sentinel":true}"#,
            "a failed rotation must not clobber the previous snapshot"
        );

        // Clear the poison: the next open rotates that very sentinel, which is
        // only possible if the previous one reached the rotation step.
        std::fs::remove_dir(&backup).expect("clear poison");
        open_db(dir.path(), true);

        assert_eq!(
            std::fs::read_to_string(&backup).expect("read backup"),
            r#"{"sentinel":true}"#,
            "the second open must rotate the snapshot the first one could not"
        );
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read snapshot"))
                .expect("snapshot must be valid JSON");
        assert_eq!(parsed["schema_version"], DIAGNOSTICS_SCHEMA_VERSION);
    }
}
