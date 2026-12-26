//! In-memory implementation of `StorageBackend`.
//!
//! Provides a fully functional KV store backed by `BTreeMap`s in memory.
//! Intended for:
//! - Fast, isolated unit tests that don't need disk I/O.
//! - Decoupling `StorageEngine` logic from the persistence layer during testing.
//!
//! ## Important clarification
//!
//! "InMemoryBackend" means **in-memory KV backend only**. When used with
//! `StorageEngine`, File (vector store) and WAL are still initialized
//! on disk at the provided path. This backend replaces only the RocksDB
//! key-value layer, not the entire storage stack.

use crate::backend::{BackendPartition, BackendWriteOp, Scannable, StorageBackend};
use crate::error::Result;
use parking_lot::RwLock;
use std::collections::{BTreeMap, HashMap};

/// In-memory `StorageBackend` implementation backed by a `BTreeMap` per partition.
///
/// Thread-safe via `RwLock`. All data is lost when the backend is dropped.
pub(crate) struct InMemoryBackend {
    #[allow(clippy::type_complexity)]
    partitions: RwLock<HashMap<BackendPartition, BTreeMap<Vec<u8>, Vec<u8>>>>,
}

impl InMemoryBackend {
    /// Create a new in-memory backend with all partitions initialized empty.
    pub(crate) fn new() -> Self {
        let mut map = HashMap::new();
        map.insert(BackendPartition::Default, BTreeMap::new());
        map.insert(BackendPartition::TombstoneStorage, BTreeMap::new());
        map.insert(BackendPartition::CompressedArchive, BTreeMap::new());
        map.insert(BackendPartition::Tombstones, BTreeMap::new());
        map.insert(BackendPartition::NamespaceIndex, BTreeMap::new());
        map.insert(BackendPartition::PayloadIndex, BTreeMap::new());
        map.insert(BackendPartition::TextIndex, BTreeMap::new());
        map.insert(BackendPartition::SparseIndex, BTreeMap::new());
        map.insert(BackendPartition::InternalMetadata, BTreeMap::new());
        map.insert(BackendPartition::Versions, BTreeMap::new());
        Self {
            partitions: RwLock::new(map),
        }
    }
}

impl StorageBackend for InMemoryBackend {
    fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()> {
        let mut parts = self.partitions.write();
        let btree = parts.entry(partition).or_default();
        btree.insert(key.to_vec(), value.to_vec());
        Ok(())
    }

    fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let parts = self.partitions.read();
        Ok(parts
            .get(&partition)
            .and_then(|btree| btree.get(key).cloned()))
    }

    fn get_many(
        &self,
        partition: BackendPartition,
        keys: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let parts = self.partitions.read();
        let Some(btree) = parts.get(&partition) else {
            return Ok(Vec::new());
        };
        Ok(keys
            .iter()
            .filter_map(|k| btree.get(*k).map(|v| (k.to_vec(), v.clone())))
            .collect())
    }

    fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
        let mut parts = self.partitions.write();
        if let Some(btree) = parts.get_mut(&partition) {
            btree.remove(key);
        }
        Ok(())
    }

    fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()> {
        let mut parts = self.partitions.write();
        for op in ops {
            match op {
                BackendWriteOp::Put {
                    partition,
                    key,
                    value,
                } => {
                    let btree = parts.entry(partition).or_default();
                    btree.insert(key, value);
                }
                BackendWriteOp::Delete { partition, key } => {
                    if let Some(btree) = parts.get_mut(&partition) {
                        btree.remove(&key);
                    }
                }
            }
        }
        Ok(())
    }

    fn capabilities(&self) -> crate::backend::BackendCapabilities {
        crate::backend::BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: false,
            kind: crate::backend::BackendKind::InMemory,
        }
    }
}

/// InMemory serves the scan role (every backend does). Snapshot and
/// compaction roles are NOT implemented: non-support is declared via
/// `as_*() == None` + `capabilities()`, not via runtime-only discovery.
impl Scannable for InMemoryBackend {
    fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let parts = self.partitions.read();
        Ok(parts
            .get(&partition)
            .map(|btree| btree.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default())
    }

    fn scan_page(
        &self,
        partition: BackendPartition,
        after_key: Option<&[u8]>,
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let parts = self.partitions.read();
        let Some(btree) = parts.get(&partition) else {
            return Ok(Vec::new());
        };
        let collected = match after_key {
            Some(cursor) => btree
                .range::<[u8], _>((
                    std::ops::Bound::Excluded(cursor),
                    std::ops::Bound::Unbounded,
                ))
                .take(limit)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            None => btree
                .iter()
                .take(limit)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        };
        Ok(collected)
    }

    fn scan_prefix_iter<'a>(
        &'a self,
        partition: BackendPartition,
        prefix: &'a [u8],
    ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>> {
        // InMemory materializes: data is already in the BTreeMap, and the
        // RwLock guard can't be held across a returned Iterator. Collect
        // while the lock is held, then stream the owned results.
        let parts = self.partitions.read();
        let Some(btree) = parts.get(&partition) else {
            return Ok(Box::new(std::iter::empty()));
        };
        let prefix = prefix.to_vec();
        let collected: Vec<(Vec<u8>, Vec<u8>)> = btree
            .range(prefix.clone()..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Ok(Box::new(collected.into_iter().map(Ok)))
    }
}

//
// These tests validate InMemoryBackend directly through the trait.
// They live here (inside the crate) because StorageBackend is pub(crate).

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::{BackendPartition, BackendWriteOp};

    #[test]
    fn test_backend_in_memory_basic_crud() {
        let backend = InMemoryBackend::new();

        backend
            .put(BackendPartition::Default, b"key1", b"value1")
            .unwrap();

        let val = backend
            .get(BackendPartition::Default, b"key1")
            .unwrap()
            .expect("key1 should exist");
        assert_eq!(val, b"value1");

        // Get non-existent
        assert!(backend
            .get(BackendPartition::Default, b"missing")
            .unwrap()
            .is_none());

        backend.delete(BackendPartition::Default, b"key1").unwrap();
        assert!(backend
            .get(BackendPartition::Default, b"key1")
            .unwrap()
            .is_none());

        // Scan on different partition
        backend
            .put(BackendPartition::Tombstones, b"t1", b"tombval")
            .unwrap();
        let entries = backend.scan(BackendPartition::Tombstones).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, b"t1");
    }

    #[test]
    fn test_backend_in_memory_batch() {
        let backend = InMemoryBackend::new();

        // Seed a value that will be deleted in the batch
        backend
            .put(BackendPartition::Default, b"to_delete", b"val")
            .unwrap();

        let ops = vec![
            BackendWriteOp::Put {
                partition: BackendPartition::Default,
                key: b"batch_key1".to_vec(),
                value: b"batch_val1".to_vec(),
            },
            BackendWriteOp::Put {
                partition: BackendPartition::TombstoneStorage,
                key: b"batch_key2".to_vec(),
                value: b"batch_val2".to_vec(),
            },
            BackendWriteOp::Delete {
                partition: BackendPartition::Default,
                key: b"to_delete".to_vec(),
            },
        ];

        backend.write_batch(ops).unwrap();

        assert!(backend
            .get(BackendPartition::Default, b"batch_key1")
            .unwrap()
            .is_some());
        assert!(backend
            .get(BackendPartition::TombstoneStorage, b"batch_key2")
            .unwrap()
            .is_some());
        assert!(backend
            .get(BackendPartition::Default, b"to_delete")
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_backend_in_memory_scan_page_cursor_progression_and_limits() {
        let backend = InMemoryBackend::new();
        assert!(backend
            .scan_page(BackendPartition::Default, None, 2)
            .unwrap()
            .is_empty());

        for i in 0..5u8 {
            let k = format!("k{i}");
            let v = format!("v{i}");
            backend
                .put(BackendPartition::Default, k.as_bytes(), v.as_bytes())
                .unwrap();
        }
        assert!(backend
            .scan_page(BackendPartition::Default, None, 0)
            .unwrap()
            .is_empty());

        let page1 = backend
            .scan_page(BackendPartition::Default, None, 2)
            .unwrap();
        let cursor1 = page1.last().unwrap().0.clone();
        assert_eq!(
            page1.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k0".as_slice(), b"k1".as_slice()]
        );

        // Delete the cursor key between pages; next page must still exclude it and progress.
        backend.delete(BackendPartition::Default, b"k1").unwrap();
        let page2 = backend
            .scan_page(BackendPartition::Default, Some(&cursor1), 2)
            .unwrap();
        let cursor2 = page2.last().unwrap().0.clone();
        assert_eq!(
            page2.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k2".as_slice(), b"k3".as_slice()]
        );

        let page3 = backend
            .scan_page(BackendPartition::Default, Some(&cursor2), 2)
            .unwrap();
        assert_eq!(
            page3.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k4".as_slice()]
        );
        assert!(backend
            .scan_page(BackendPartition::Default, Some(&page3[0].0), 2)
            .unwrap()
            .is_empty());
    }
}
