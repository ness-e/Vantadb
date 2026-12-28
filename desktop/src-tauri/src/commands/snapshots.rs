//! Snapshot commands (P2-7 snapshots family): create, list, restore.
//!
//! Restore is DESTRUCTIVE (replaces the live directory) and requires
//! `confirm: true`, mirroring the MCP `snapshot_restore` guard. The native
//! adapter closes, swaps, reopens and replaces its own handle, so restore
//! needs no app restart — the returned message states what happened.

use tauri::State;

use crate::connections::SnapshotInfo;
use crate::error::VantaError;
use crate::AppState;

/// Snapshot names become path segments under `<data_dir>/snapshots`, so the
/// trust boundary is validated HERE (same rule as the MCP tool): non-empty,
/// max 128 chars, charset `[A-Za-z0-9._-]`, never `.` or `..`. The engine is
/// the last line, not the first.
pub fn validate_snapshot_name(name: &str) -> Result<(), VantaError> {
    if name.is_empty() || name.len() > 128 {
        return Err(VantaError::Other(
            "invalid snapshot name: must be 1..=128 chars".into(),
        ));
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(VantaError::Other(
            "invalid snapshot name: path separators and . / .. are rejected".into(),
        ));
    }
    let ok = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    if !ok {
        return Err(VantaError::Other(
            "invalid snapshot name: charset [A-Za-z0-9._-]".into(),
        ));
    }
    Ok(())
}

/// Create a point-in-time filesystem snapshot of the active database.
#[tauri::command]
pub async fn vanta_snapshot_create(
    state: State<'_, AppState>,
    name: String,
) -> Result<SnapshotInfo, VantaError> {
    validate_snapshot_name(&name)?;
    state.manager.snapshot_create(&name).await
}

/// List existing snapshots, oldest-first when mtimes are reportable.
#[tauri::command]
pub async fn vanta_snapshot_list(state: State<'_, AppState>) -> Result<Vec<SnapshotInfo>, VantaError> {
    state.manager.list_snapshots().await
}

/// Restore the live database from a snapshot. Requires `confirm: true`.
#[tauri::command]
pub async fn vanta_snapshot_restore(
    state: State<'_, AppState>,
    name: String,
    confirm: bool,
) -> Result<String, VantaError> {
    validate_snapshot_name(&name)?;
    state.manager.snapshot_restore(&name, confirm).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_names_pass() {
        for n in ["snap-1", "pre_migration.v2", "A", &"x".repeat(128)] {
            assert!(validate_snapshot_name(n).is_ok(), "{n}");
        }
    }

    #[test]
    fn invalid_names_fail() {
        for n in ["", &"x".repeat(129), ".", "..", "a/b", "a\\b", "../x", "has space", "á"] {
            assert!(validate_snapshot_name(n).is_err(), "{n}");
        }
    }

    /// Full roundtrip on a real native connection in a temp dir:
    /// put → snapshot → put-more → restore (confirm) → original back,
    /// addition gone. This exercises close/swap/reopen for real.
    ///
    /// Boundary (engine contract FIND-287, canaried in
    /// `vanta-memory/tests/backup_snapshot.rs`): `snapshot_restore` swaps
    /// `data/` only — the live backend KV is intentionally left in place, so
    /// post-snapshot DELETES are NOT rolled back. The test asserts additions
    /// (data state), never deletes.
    #[tokio::test]
    async fn roundtrip_create_list_restore() {
        use crate::connections::{ConnectionManager, NativeConnection, VantaConnection};
        use std::path::PathBuf;

        let dir: PathBuf = std::env::temp_dir().join(format!(
            "vantadb-desktop-snap-{}-{}",
            std::process::id(),
            // Millis suffix: parallel tests share the process id.
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manager = ConnectionManager::new();
        let conn = NativeConnection::open(dir.clone()).expect("open temp db");
        let id = conn.info().id.clone();
        manager.add(Box::new(conn)).await.expect("add");
        manager.set_active(&id).await.expect("activate");

        // Seed one record through the manager (same path the UI uses).
        let item = crate::connections::IngestItem {
            id: Some("snap-k1".into()),
            namespace: "snap-ns".into(),
            text: "snapshot me".into(),
            embedding: None,
            sparse_vector: None,
            metadata: Default::default(),
        };
        manager.ingest_batch(vec![item]).await.expect("seed");

        let created = manager.snapshot_create("roundtrip").await.expect("create");
        assert_eq!(created.name, "roundtrip");
        assert!(created.path.contains("roundtrip"), "{}", created.path);

        let listed = manager.list_snapshots().await.expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "roundtrip");

        // Post-snapshot addition — must NOT survive the restore.
        let item2 = crate::connections::IngestItem {
            id: Some("snap-k2".into()),
            namespace: "snap-ns".into(),
            text: "after snapshot".into(),
            embedding: None,
            sparse_vector: None,
            metadata: Default::default(),
        };
        manager.ingest_batch(vec![item2]).await.expect("seed k2");

        // Refuse without confirm — disk untouched.
        assert!(manager.snapshot_restore("roundtrip", false).await.is_err());

        let msg = manager
            .snapshot_restore("roundtrip", true)
            .await
            .expect("restore");
        assert!(msg.contains("roundtrip"), "{msg}");
        let back = manager
            .get("snap-k1", Some("snap-ns"))
            .await
            .expect("record back after restore");
        assert_eq!(back.text, "snapshot me");
        assert!(
            manager.get("snap-k2", Some("snap-ns")).await.is_err(),
            "post-snapshot addition must be gone after restore"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
