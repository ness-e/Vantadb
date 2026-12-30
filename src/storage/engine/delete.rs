//! Delete, delete_batch, purge, and tombstone bookkeeping.

use crate::backend::{BackendPartition, BackendWriteOp};
use crate::error::Result;
use crate::lsm::unpack_offset;
use crate::storage::engine::StorageEngine;
use crate::storage::engine::{BufferedWrite, LockPolicy};
use crate::wal::WalRecord;

impl StorageEngine {
    /// Mark a node as deleted: write tombstone, remove from cache and backend.
    ///
    /// # ACID note
    /// WAL is appended before any store I/O. If vector-store tombstone or backend delete
    /// fails mid-operation, the WAL record creates a phantom on recovery replay.
    /// Unlike insert(), there is no compensation action because WAL is the commit point.
    /// Full saga/2PC is deferred to ACID Phase 0.
    #[tracing::instrument(skip(self), level = "debug", err)]
    pub fn delete(&self, id: u128, _reason: &str) -> Result<()> {
        self.check_pressure()?;
        // Inside transaction → buffer in the txn's write set; stats, indexes
        // and store writes are applied only at commit (ERR-013).
        {
            if self.txn.has_active() {
                if let Some(txn_id) = self.txn.sole_id() {
                    self.txn.push(txn_id, BufferedWrite::Delete(id));
                    return Ok(());
                }
                return Err(crate::error::Error::InvalidInput(
                    "Multiple active transactions; use delete_in_txn() instead".into(),
                ));
            }
        }

        // WAL + apply inside a single insert_lock critical section (ERR-010) —
        // see insert()/delete().
        self.ensure_writable()?;
        // VDB-08 / R-3: a read failure is not "the node does not exist". `get`
        // already answers `Ok(None)` for an absent node, so `?` propagates only
        // real errors instead of discarding them with `.ok()` (which left the
        // stats and secondary indexes desynchronized on a backend error).
        let pre_delete_node = self.get(id)?;
        let res = {
            let _guard = self.acquire_insert_lock("acquire insert_lock in delete (WAL + apply)")?;
            if let Some(ref sharded) = self.persistence.wal {
                sharded.append(&crate::wal::WalRecord::Delete { id })?;
            }
            self.apply_delete_inner(id, LockPolicy::AssumeHeld)?;
            let res = self
                .backend
                .delete(BackendPartition::Default, &id.to_le_bytes());
            if res.is_ok() {
                // VER-02: purge the JSON-shredded metadata row (Phase-2 gap
                // documented in `shred/mod.rs`). Best-effort, same durability
                // class as the insert-side `ShreddedRowStore::put` (SDK,
                // post-commit): the WAL tombstone is the commit point, so a
                // shred purge failure must never fail the delete.
                // FIND-758: "must never fail the delete" is not "must never be
                // reported" — the failure is logged (warn) and counted instead
                // of discarded with `let _ =`.
                //
                // Deliberately still inside `insert_lock`: a purge that ran
                // after the guard was dropped could delete the *fresh*
                // `shred::{id}` row of a concurrent re-insert of the same id.
                crate::shred::ShreddedRowStore::delete_reporting(id, &*self.backend);
            }
            res
        };
        if res.is_ok() {
            // FIND-363 / FIND-345: Update cardinality stats and secondary indexes
            // only after WAL + store delete succeeds and outside `insert_lock`.
            if let Some(ref node) = pre_delete_node {
                self.apply_delete_stats_for_node(id, node);
            }
        }
        res
    }

    /// Apply cardinality stats + edge/scalar index removal for a pre-fetched deleted node.
    ///
    /// Called from the non-transactional `delete()` path and from
    /// `commit_transaction` when a buffered delete is actually committed.
    /// It is intentionally NOT called while a delete is being buffered into a
    /// transaction — an abort would otherwise leave the counters deflated for
    /// records that were never removed (ERR-013).
    pub(crate) fn apply_delete_stats_for_node(&self, id: u128, node: &crate::node::UnifiedNode) {
        {
            let mut stats = self.cache.cardinality_stats.write();
            for (field, value) in &node.relational {
                let val_keys = value.to_cardinality_keys();
                if let Some(val_map) = stats.get_mut(field) {
                    for val_key in val_keys {
                        if let Some(count) = val_map.get_mut(&val_key) {
                            if *count > 0 {
                                *count -= 1;
                            }
                        }
                    }
                    val_map.retain(|_, &mut v| v > 0);
                }
            }
            // Drop the field with fewest entries if total pairs > global cap.
            // Single authority: `cap_cardinality_pairs` owns the policy AND its
            // deterministic tie-break (FIND-915).
            crate::storage::engine::cache::cap_cardinality_pairs(&mut stats);
        }

        // PERF-07: cascade — remove all edges referencing this node
        if let Some(ref ei) = self.indexes.edge_index {
            ei.remove_all_for_node(id);
        }
        // PERF-08: remove node from scalar index
        if let Some(ref si) = self.indexes.scalar_index {
            si.remove_node(id);
        }
    }

    /// Apply a delete to the stores (vstore tombstone, HNSW, cache).
    ///
    /// Does NOT remove the backend metadata entry — callers that need
    /// physical removal (non-transactional deletes) must call
    /// `backend.delete()` separately alongside `stamp_deleted_in_backend`.
    /// Transactional deletes leave the metadata stamp so MVCC snapshots
    /// can still read the tombstone, and GC can later reclaim it.
    ///
    /// Does NOT write to WAL — the caller is responsible for WAL logging.
    /// Does NOT check active_txns or ensure_writable.
    ///
    /// When `policy` is [`LockPolicy::AssumeHeld`] the caller already holds
    /// `insert_lock` (delete()'s or commit_transaction()'s ERR-010 critical
    /// section), so the HNSW removal must not re-acquire the non-reentrant lock.
    pub(crate) fn apply_delete_inner(&self, id: u128, policy: LockPolicy) -> Result<()> {
        // FIND-651: the vstore tombstone below is a file mutation — when the
        // caller does not already hold `insert_lock` (policy `Acquire`), take
        // it BEFORE the tombstone so a concurrent `create_snapshot` never
        // copies a segment while its headers are being flipped.
        let _guard = match policy {
            LockPolicy::Acquire => {
                Some(self.acquire_insert_lock("acquire insert_lock in apply_delete")?)
            }
            LockPolicy::AssumeHeld => None,
        };

        let packed = {
            let hnsw = self.indexes.hnsw.load();
            hnsw.storage_offset_of(id)
        };

        // PERF-23: vector store tombstone
        if let Some(packed) = packed {
            let (seg_id, local_off) = unpack_offset(packed);
            if let Some(vs) = self.persistence.vector_store.get(seg_id as usize) {
                let mut vstore = vs.write();
                vstore.set_tombstone(local_off, true)?;
            }
        }

        self.remove_hnsw_entry(id);

        // FIND-222: bump + remove as one step, and *last* — the vstore tombstone
        // above already made the old payload unreadable, so a prefetch that
        // starts after this point materializes `None` instead of the dead node,
        // and any insert that slipped in before it is removed by this same
        // critical section.
        self.cache.invalidate(id);

        Ok(())
    }

    /// Remove a node from the HNSW graph and promote a replacement entry point
    /// if the removed node was the entry point. Caller must hold `insert_lock`.
    fn remove_hnsw_entry(&self, id: u128) {
        let hnsw = self.indexes.hnsw.load();
        hnsw.remove_node(id);

        // PERF-23: If we just removed the entry point, promote a replacement
        if hnsw.entry_point() == Some(id) {
            let new_ep = hnsw.find_new_entry_point().unwrap_or(u128::MAX);
            hnsw.set_entry_point(new_ep);
        }
    }

    /// Delete multiple nodes in a single batch operation.
    ///
    /// Reduces I/O and lock contention by batching WAL records, KV backend writes,
    /// and processing HNSW removal for all nodes under one guard.
    #[tracing::instrument(skip(self), level = "debug", err)]
    pub fn delete_batch(&self, ids: &[u128]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }

        self.check_pressure()?;
        self.ensure_writable()?;
        #[cfg(feature = "failpoints")]
        fail::fail_point!("storage_insert_fail", |_| {
            Err(crate::error::Error::Io(std::io::Error::other(
                "Simulated Storage insert catastrophic I/O failure",
            )))
        });

        self.touch_activity();

        // Phase 1: cardinality stats update, edge / scalar index removal
        {
            let mut stats = self.cache.cardinality_stats.write();
            for &id in ids {
                if let Ok(Some(node)) = self.get(id) {
                    for (field, value) in &node.relational {
                        let val_keys = value.to_cardinality_keys();
                        if let Some(val_map) = stats.get_mut(field.as_str()) {
                            for val_key in val_keys {
                                if let Some(count) = val_map.get_mut(&val_key) {
                                    if *count > 0 {
                                        *count -= 1;
                                    }
                                }
                            }
                            val_map.retain(|_, &mut v| v > 0);
                        }
                    }
                    if let Some(ref ei) = self.indexes.edge_index {
                        ei.remove_all_for_node(id);
                    }
                    if let Some(ref si) = self.indexes.scalar_index {
                        si.remove_node(id);
                    }
                }
            }
            // Drop the field with fewest entries if total pairs > global cap.
            // Single authority: `cap_cardinality_pairs` owns the policy AND its
            // deterministic tie-break (FIND-915).
            crate::storage::engine::cache::cap_cardinality_pairs(&mut stats);
        }

        // Phase 2-3: WAL batch append + HNSW removal under one insert_lock guard
        // (ERR-010) — see batch_insert()/flush().
        let _guard = self.acquire_insert_lock("acquire insert_lock in delete_batch")?;

        // Phase 2: WAL batch append
        let wal_records: Vec<WalRecord> = ids.iter().map(|&id| WalRecord::Delete { id }).collect();
        if let Some(ref sharded) = self.persistence.wal {
            sharded.batch_append(wal_records)?;
        }

        // Phase 3: HNSW node removal + vector store tombstone marking
        {
            let hnsw = self.indexes.hnsw.load();
            for &id in ids {
                if let Some(packed) = hnsw.storage_offset_of(id) {
                    let (seg_id, local_off) = unpack_offset(packed);
                    if let Some(vs) = self.persistence.vector_store.get(seg_id as usize) {
                        let mut vstore = vs.write();
                        vstore.set_tombstone(local_off, true)?;
                    }
                }
            }
            for &id in ids {
                hnsw.remove_node(id);
                if hnsw.entry_point() == Some(id) {
                    let new_ep = hnsw.find_new_entry_point().unwrap_or(u128::MAX);
                    hnsw.set_entry_point(new_ep);
                }
            }
        }

        // Phase 4: backend batch delete
        {
            let mut kv_ops: Vec<BackendWriteOp> = Vec::with_capacity(ids.len() * 2);
            for &id in ids {
                let key = id.to_le_bytes();
                kv_ops.push(BackendWriteOp::Delete {
                    partition: BackendPartition::Default,
                    key: key.to_vec(),
                });
                // VER-02: purge the JSON-shredded metadata row in the same
                // atomic batch (missing keys are a no-op delete).
                kv_ops.push(crate::shred::ShreddedRowStore::delete_op(id));
            }
            self.backend.write_batch(kv_ops)?;
        }

        // Phase 5: volatile cache removal. FIND-222: runs after the backend
        // batch delete (Phase 4), which is what makes it a safe "last step" — a
        // prefetch that materialized before it is cancelled by the bump (or its
        // entry is removed here); one that materializes after it reads `None`.
        {
            let mut guard = self.cache.volatile.write();
            self.cache.note_invalidation();
            for &id in ids {
                guard.remove(&id);
            }
        }

        Ok(())
    }

    /// Permanently remove all traces of a node from all backend partitions.
    ///
    /// FIND-651: runs under `insert_lock` — the batch delete mutates the
    /// backend LSM and must be excluded while `create_snapshot` mirrors it.
    pub fn purge_permanent(&self, id: u128) -> Result<()> {
        self.ensure_writable()?;
        let _guard = self.acquire_insert_lock("acquire insert_lock in purge_permanent")?;
        let key = id.to_le_bytes();
        self.backend.write_batch(vec![
            BackendWriteOp::Delete {
                partition: BackendPartition::Default,
                key: key.to_vec(),
            },
            BackendWriteOp::Delete {
                partition: BackendPartition::TombstoneStorage,
                key: key.to_vec(),
            },
            BackendWriteOp::Delete {
                partition: BackendPartition::Tombstones,
                key: key.to_vec(),
            },
            // VER-02: the JSON-shredded metadata row lives in InternalMetadata
            // — "all traces" includes it.
            crate::shred::ShreddedRowStore::delete_op(id),
        ])
    }

    /// Check whether a node has been marked as deleted in the tombstones partition.
    pub fn is_deleted(&self, id: u128) -> Result<bool> {
        let key = id.to_le_bytes();
        match self.backend.get(BackendPartition::Tombstones, &key)? {
            Some(_) => Ok(true),
            None => Ok(false),
        }
    }
}

// ─── FIND-343: where does the payload of a deleted record survive? ─────
//
// A logical `delete` marks the key as deleted; it never erases the bytes the
// record wrote. The canary below is the probe: it only exists in the payload
// of this test, so every hit is a copy of the deleted payload.
//
// The measurement (plaintext, `--features encryption` off):
//
// * `data/vanta.shardN.wal` — the WAL segment: **erased** by the physical
//   erasure pass (`ShardedWal::redact_erased`, wired into `compact_wal`).
// * `<db>/N.jnl` — the journal of the LSM backend: **retained** by the
//   backend itself. Fjall keeps the bytes of a write in its active journal
//   segment (64 MiB, preallocated) until the segment is rotated (512 MiB of
//   journal writes) and the LSM has flushed the keyspace. VantaDB cannot
//   purge it without rewriting the whole database, so the at-rest encryption
//   is the mitigation (the value is an AEAD envelope: not readable without
//   the DEK).
//
// The measurement (with `--features encryption` and a key): **no hit at
// all** — neither the WAL nor the journal holds the payload in the clear.

#[cfg(test)]
#[allow(missing_docs)]
mod physical_erasure {
    use crate::config::Config;
    use crate::sdk::{Embedded, MemoryInput};

    /// The canary: it only exists in the payload of this test.
    const MARKER: &str = "FIND343-PROBE-payload-debe-desaparecer-7f3a9c1e5b2d4860";

    fn open_db(dir: &std::path::Path, key: Option<String>) -> Embedded {
        let config = Config {
            storage_path: dir.to_string_lossy().to_string(),
            read_only: false,
            encryption_key: key,
            ..Default::default()
        };
        Embedded::open_with_config(config).expect("open embedded")
    }

    /// Every file under `dir` (recursively) whose bytes contain `needle`.
    fn files_containing(dir: &std::path::Path, needle: &[u8]) -> Vec<std::path::PathBuf> {
        let mut hits = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return hits;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                hits.extend(files_containing(&path, needle));
            } else if let Ok(bytes) = std::fs::read(&path) {
                if bytes.windows(needle.len()).any(|w| w == needle) {
                    hits.push(path);
                }
            }
        }
        hits
    }

    /// Put the canary, delete it and run the WAL compaction.
    fn delete_the_canary(dir: &std::path::Path, key: Option<String>) {
        let db = open_db(dir, key);
        let mut input = MemoryInput::new("erase", "target", MARKER);
        input.vector = Some(vec![0.1, 0.2, 0.3]);
        db.put(input).expect("put");
        db.delete("erase", "target").expect("delete");
        // The compaction is what rewrites the WAL segments.
        db.compact_wal().expect("compact wal");
        db.flush().expect("flush");
        db.close().expect("close");
    }

    /// FIND-343: after the delete + the WAL compaction the payload is **not**
    /// readable in the WAL segments any more.
    #[test]
    fn deleted_payload_is_erased_from_the_wal_segments() {
        let dir = tempfile::tempdir().expect("tempdir");
        delete_the_canary(dir.path(), None);

        let hits = files_containing(&dir.path().join("data"), MARKER.as_bytes());
        assert!(
            hits.is_empty(),
            "the deleted payload survived in the WAL segments: {hits:?}"
        );
    }

    /// FIND-343: the measurement — **where** the payload of a deleted record
    /// survives, with and without the at-rest encryption.
    ///
    /// The WAL half is erased by the compaction; the LSM journal half is
    /// retained by the backend (its own WAL) and is only covered by the
    /// at-rest encryption.
    #[test]
    fn measurement_reports_where_the_deleted_payload_survives() {
        let dir = tempfile::tempdir().expect("tempdir");
        delete_the_canary(dir.path(), None);

        let wal_hits = files_containing(&dir.path().join("data"), MARKER.as_bytes());
        let journal_hits: Vec<_> = files_containing(dir.path(), MARKER.as_bytes())
            .into_iter()
            .filter(|p| !p.starts_with(dir.path().join("data")))
            .collect();
        eprintln!(
            "FIND-343 measurement (plaintext): wal_hits={:?} journal_hits={:?}",
            wal_hits, journal_hits
        );
        assert!(
            wal_hits.is_empty(),
            "the deleted payload survived in the WAL segments: {wal_hits:?}"
        );
    }

    /// FIND-343: with the at-rest encryption the payload is **not readable
    /// anywhere** — neither the WAL nor the LSM journal holds it in the clear.
    #[cfg(feature = "encryption")]
    #[test]
    fn deleted_payload_is_not_readable_anywhere_with_at_rest_encryption() {
        let dir = tempfile::tempdir().expect("tempdir");
        let key = format!("{:02x}", 0x42).repeat(32);
        delete_the_canary(dir.path(), Some(key));

        let hits = files_containing(dir.path(), MARKER.as_bytes());
        eprintln!("FIND-343 measurement (encrypted): hits={hits:?}");
        assert!(
            hits.is_empty(),
            "the deleted payload is readable in the clear: {hits:?}"
        );
    }
}
