//! StorageEngine initialization: opening, backend setup, index loading, WAL recovery.

use std::fs::{File as StdFile, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::info;
use web_time::Instant;

use crate::backend::{BackendPartition, StorageBackend};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::index_port::IndexPort;
use crate::lsm::SegmentLevel;
use crate::node::{FilterBitset, LabelIntern, VectorRepresentations};
use crate::storage::engine::StorageEngine;
use crate::storage::engine::{BackendKind, GIB, MIB, STORAGE_ALIGNMENT};
use crate::storage::ops;
#[cfg(unix)]
use crate::storage::vfile::install_sigbus_handler;
use crate::storage::vfile::File;

impl StorageEngine {
    /// Open with default configuration (backward-compatible).
    pub fn open(path: &str) -> Result<Self> {
        Self::open_with_config(path, None)
    }

    /// Open with explicit configuration for memory budgets and mode overrides.
    pub fn open_with_config(path: &str, config: Option<Config>) -> Result<Self> {
        let startup_started = Instant::now();
        let config = config.unwrap_or_default();
        let caps = crate::hardware::HardwareCapabilities::global();
        let effective_memory = config.memory_limit.unwrap_or(caps.total_memory);
        // FIND-598 (Paso 0): the decrypted-node cache of every segment is
        // sized from the **effective** memory limit (the budget the operator
        // declared, or the total RAM). Rule 4 of `memory-budget.md`: a
        // resident structure declares its cap.
        crate::storage::vfile::set_decrypt_cache_memory_limit(effective_memory);

        let base_path = Self::storage_root(path)?;
        let lock_file = if matches!(config.backend_kind, BackendKind::InMemory) {
            None
        } else {
            let file = Self::acquire_db_lock(&base_path, &config)?;
            Self::check_restore_staging(&base_path)?;
            // Without fs2 this guard is wasm32-only: on native a writable
            // open already failed closed in `acquire_db_lock` (FIND-1122).
            if !config.read_only && !cfg!(feature = "fs2") {
                match std::fs::symlink_metadata(base_path.join(".restore_pending")) {
                    Ok(_) => return Err(crate::storage::engine::restore_requires_fs2()),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => return Err(Error::Io(err)),
                }
            }
            if !config.read_only {
                let _ = crate::storage::lock::write_lock_metadata(
                    &file,
                    &crate::storage::lock::LockMetadata::current(),
                );
                #[cfg(feature = "fs2")]
                {
                    let _pending_lock = Self::acquire_pending_restore_lock(&base_path)?;
                    Self::cleanup_pending_restore_temps(&base_path);
                    Self::apply_pending_restore(&base_path, false, config.backend_kind)?;
                }
            } else {
                Self::apply_pending_restore(&base_path, true, config.backend_kind)?;
            }
            Some(file)
        };

        // ADR-0057 W6: resolve **one** encryption context for this process,
        // from the `Config`, and decide the database's mode from the
        // artefacts themselves. The context is handed down to the four
        // artefacts (WAL, VantaFile, backend KV, HNSW image): the DEK and the
        // nonce space belong to the **database**, not to the artefact's file.
        // The lock and pending restore precede this disk inspection. A busy
        // database therefore reports DatabaseBusy before a missing key.
        #[cfg(feature = "encryption")]
        let mut encryption = DbEncryption::resolve(path, &config)?;

        let (lock_file, backend, data_dir) =
            Self::init_storage(path, &base_path, &config, lock_file)?;

        // The backend may have created the registry (a brand-new database
        // with a key is encrypted from its first byte), so the mode is
        // decided **again**, now that the registry exists.
        #[cfg(feature = "encryption")]
        encryption.after_open(&data_dir)?;

        // ADR-0057 W3: the encryption context of the `vfile` artefact. It is
        // resolved **once** here, at open, and handed down to every segment:
        // the DEK and the nonce space belong to the artefact, not to the file.
        // Without a key the context is `None` and every segment stays
        // plaintext (byte-identical to the layout before this change).
        //
        // The in-memory backend has no `data_dir` (and nothing at rest): the
        // context is not resolved for it — the registry must never be written
        // outside a real storage root.
        let vfile_crypto: crate::storage::vfile_crypto::VFileCryptoSlot = {
            #[cfg(feature = "encryption")]
            {
                use crate::crypto::registry::Artifact;
                if data_dir.as_os_str().is_empty()
                    || encryption.mode != EncryptionMode::Encrypted
                    || !encryption.encrypted.contains(&Artifact::VantaFile)
                {
                    // A plaintext database (or one whose segments were never
                    // encrypted): the segments stay plaintext, byte-identical
                    // to the layout before the at-rest wiring.
                    None
                } else {
                    crate::storage::vfile_crypto::vfile_crypto_from_config(&data_dir, &config)?
                }
            }
            #[cfg(not(feature = "encryption"))]
            {
                None
            }
        };

        let (hnsw, vector_store, segment_registry, wal_writer, wal_replay_ms, wal_records_replayed) =
            if matches!(config.backend_kind, BackendKind::InMemory) {
                let hnsw = crate::index::port_impl::new_in_memory_port();
                // FIND-597: `create_in_memory` eagerly allocates its
                // buffer — real RSS, unlike the mmap'd on-disk segments
                // whose reservation is only address space — so it must
                // fit inside `Config::memory_limit`. The reservation
                // keeps the historical 64 MiB while the budget allows
                // and shrinks to a quarter of the effective limit below
                // that: the HNSW index is 100 % RAM-resident
                // (`.opencode/rules/memory-budget.md` R-1) and the rest
                // of the engine needs headroom. `0` effective memory =
                // "limit undetected" (Miri) keeps the historical size;
                // the floor is the segment header (FIND-517: a smaller
                // buffer cannot hold the VFLE header + cursor).
                let initial_vstore = if effective_memory == 0 {
                    64 * MIB
                } else {
                    (effective_memory / 4).clamp(STORAGE_ALIGNMENT, 64 * MIB)
                };
                let mut vs = File::create_in_memory(initial_vstore);
                // FIND-597: a declared `memory_limit` also installs a
                // hard growth cap on the segment — a single vstore can
                // never eat the whole budget (a write that cannot fit
                // returns `ResourceLimit`, not an OOM abort).
                if let Some(limit) = config.memory_limit {
                    vs = vs.with_mem_growth_cap(limit);
                }
                let vstore = vec![parking_lot::RwLock::new(vs)];
                let reg = crate::lsm::SegmentRegistry::new();
                let wal_writer = None;
                (hnsw, vstore, reg, wal_writer, 0u64, 0u64)
            } else {
                // ADR-0057 W6: the write context of the index image, resolved
                // at the open (outside every engine lock — ADR-0057 D5).
                #[cfg(feature = "encryption")]
                let image_crypto = encryption.hnsw_context(&data_dir)?;
                #[cfg(not(feature = "encryption"))]
                let image_crypto: Option<
                    crate::index::serialize::crypto::HnswImageCryptoContext,
                > = None;
                let (mut hnsw, vector_store, segment_registry) = Self::init_indexes(
                    &data_dir,
                    &config,
                    caps,
                    effective_memory,
                    vfile_crypto,
                    image_crypto,
                )?;
                // The read side of the WAL: the engine resolved the key
                // once, so the reader uses the same DEK as the writer.
                #[cfg(feature = "encryption")]
                let wal_key_material = encryption.wal_key()?;
                #[cfg(not(feature = "encryption"))]
                let wal_key_material: Option<&[u8]> = None;
                let (wal_replay_ms, wal_records_replayed) = Self::recover_state(
                    &data_dir,
                    &config,
                    backend.as_ref(),
                    &mut *hnsw,
                    &vector_store,
                    wal_key_material,
                )?;
                // ADR-0057 W2: the WAL context comes from the **same** one
                // the engine resolved: one DEK, one nonce space, one
                // registry for the whole database.
                let wal_writer = Self::init_wal(
                    &data_dir,
                    &config,
                    #[cfg(feature = "encryption")]
                    encryption.wal_context(&data_dir)?,
                )?;
                (
                    hnsw,
                    vector_store,
                    segment_registry,
                    wal_writer,
                    wal_replay_ms,
                    wal_records_replayed,
                )
            };

        crate::metrics::record_startup(
            startup_started.elapsed().as_millis() as u64,
            wal_replay_ms,
            wal_records_replayed,
        );

        let estimated_hnsw_bytes = hnsw.estimate_memory_bytes() as u64;
        let resident_bytes: Option<u64> = {
            let mut total: Option<u64> = None;
            for vs in &vector_store {
                let guard = vs.read();
                if let Some(rb) = guard.mmap_resident_bytes() {
                    total = Some(total.unwrap_or(0) + rb);
                }
            }
            if let Some(rb) = hnsw.mmap_resident_bytes() {
                total = Some(total.unwrap_or(0) + rb);
            }
            total
        };
        crate::metrics::record_memory_breakdown(
            hnsw.node_count() as u64,
            estimated_hnsw_bytes,
            resident_bytes,
            0,
            0,
        );

        if hnsw.node_count() > 10_000 && estimated_hnsw_bytes > effective_memory / 2 {
            tracing::warn!(
                hnsw_nodes = hnsw.node_count(),
                estimated_mb = estimated_hnsw_bytes / MIB,
                effective_mb = effective_memory / MIB,
                "HNSW index exceeds 50% of memory budget",
            );
        }

        let cardinality_stats = Self::initialize_cardinality_stats(backend.as_ref());

        // FIND-829: the key of the index blind tags, resolved **once** per open
        // from the same mode record as the other artefacts (see
        // `DbEncryption::tag_key`). A plaintext database gets `Unkeyed` — the
        // byte-identical layout of today, so no existing base pays a rebuild.
        #[cfg(feature = "encryption")]
        let tag_key = encryption.tag_key(&data_dir)?;
        #[cfg(not(feature = "encryption"))]
        let tag_key = crate::text_index::TagKey::Unkeyed;

        let engine = Self {
            config: config.clone(),
            read_only: config.read_only,
            insert_lock: parking_lot::FairMutex::new(()),
            sdk_purge_lock: std::sync::Arc::new(parking_lot::RwLock::new(())),
            // FIND-661: engine-owned SDK locks — every `Embedded` wrapper
            // (and `ThreadStore`/`SkillStore`) over this engine shares them,
            // closing the per-wrapper read-modify-write races.
            sdk_supersede_lock: std::sync::Arc::new(parking_lot::Mutex::new(())),
            sdk_merge_lock: std::sync::Arc::new(parking_lot::Mutex::new(())),
            sdk_thread_message_lock: std::sync::Arc::new(parking_lot::Mutex::new(())),
            sdk_thread_index_lock: std::sync::Arc::new(parking_lot::Mutex::new(())),
            sdk_skill_write_lock: std::sync::Arc::new(parking_lot::Mutex::new(())),
            sdk_dedup_filter: std::sync::Arc::new(
                crate::utils::duplicate_prevention::DuplicatePreventionFilter::default(),
            ),
            cache: super::cache::CacheLayer::new(cardinality_stats),
            last_query_timestamp: std::sync::atomic::AtomicU64::new(0),
            txn: super::txn::TxnManager::new(),
            emergency_maintenance_trigger: std::sync::atomic::AtomicBool::new(false),
            persistence: super::PersistenceState {
                data_dir,
                vector_store,
                segment_registry,
                wal: wal_writer.map(std::sync::Arc::new),
                active_snapshot_pins: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            },
            _lock_file: lock_file,
            #[cfg(feature = "encryption")]
            _crypto_guard: encryption.take_guard(),
            backend: backend.clone(),
            governors: super::GovernorsState {
                memory_governor: Some(std::sync::Arc::new(
                    crate::memory_governor::MemoryGovernor::new(&config),
                )),
                quantization_governor: std::sync::Arc::new(
                    crate::vector::governor::QuantizationGovernor::new(
                        crate::vector::governor::QuantizationConfig::default(),
                    ),
                ),
            },
            indexes: super::SecondaryIndexes {
                hnsw: arc_swap::ArcSwap::new(Arc::new(hnsw)),
                pending_hnsw_batch: parking_lot::Mutex::new(Vec::new()),
                edge_index: Some(std::sync::Arc::new(crate::edge_index::EdgeIndex::new())),
                scalar_index: Some(std::sync::Arc::new(crate::scalar_index::ScalarIndex::new())),
                label_intern: parking_lot::Mutex::new(
                    match backend.get(BackendPartition::InternalMetadata, super::LABEL_INTERN_KEY) {
                        Ok(Some(bytes)) => match LabelIntern::from_bytes(&bytes) {
                            Ok(intern) => intern,
                            Err(e) => {
                                tracing::warn!(error = %e, "failed to deserialize label intern, starting empty");
                                LabelIntern::new()
                            }
                        },
                        Ok(None) => LabelIntern::new(),
                        Err(e) => {
                            tracing::warn!(error = %e, "failed to read label intern from metadata, starting empty");
                            LabelIntern::new()
                        }
                    },
                ),
                tag_key,
            },
        };

        // OLD-20: Warm HNSW top-layer nodes on startup so the first search
        // doesn't pay a cold-start penalty reading entry-point nodes from disk.
        engine.warm_hnsw_top_layer();

        // MOD-04: rebuild the scalar index from backend metadata on open —
        // `recover_state` writes directly (replay_write_node) and never
        // maintains the index, so a reopen would otherwise start with an
        // empty index and TTL purge would miss every pre-existing expired
        // record. `edge_index` shares the same one-time rebuild pattern.
        engine.rebuild_scalar_index()?;

        Ok(engine)
    }

    fn storage_root(path: &str) -> Result<PathBuf> {
        ops::prevent_path_traversal(path)?;
        Ok(PathBuf::from(path))
    }

    pub(super) fn acquire_db_lock(base_path: &Path, config: &Config) -> Result<StdFile> {
        if config.read_only && !base_path.exists() {
            return Err(Error::NotFound {
                kind: "database_path".into(),
                id: base_path.display().to_string(),
            });
        }
        // FIND-1122: fail closed when the exclusive writer lock cannot be
        // taken because `fs2` is not compiled in. A silent `Ok(())` let two
        // processes write the same database with no lock at all. The
        // exemptions are deliberate and narrow:
        // - `read_only` takes no writer path, and its missing shared lock is a
        //   declared decision (the lock is advisory, never a guarantee);
        // - wasm32: no `fs2` support and no OS process model to exclude
        //   (browser storage mediates access between contexts);
        // - InMemory never reaches here (no lock file at all, `open_with_config`).
        #[cfg(not(any(feature = "fs2", target_arch = "wasm32")))]
        if !config.read_only {
            return Err(Error::Validation {
                field: "file_lock".into(),
                reason: format!(
                    "the multi-process lock of '{}' requires the fs2 feature: build with \
                     --features fs2, or open the database read-only / in-memory",
                    base_path.display()
                ),
            });
        }
        let lock_path = base_path.join(".vanta.lock");
        if !config.read_only {
            std::fs::create_dir_all(base_path).map_err(Error::Io)?;
        }

        let file_result = OpenOptions::new()
            .read(true)
            .write(!config.read_only)
            .create(!config.read_only)
            .open(&lock_path);

        let file = match file_result {
            Ok(f) => f,
            Err(e) => {
                if config.read_only {
                    return Err(Error::NotFound {
                        kind: "lock_file".into(),
                        id: base_path.join(".vanta.lock").display().to_string(),
                    });
                } else {
                    return Err(Error::Io(e));
                }
            }
        };

        let mut delay = std::time::Duration::from_millis(5);
        let total_limit = std::time::Duration::from_millis(config.file_lock_timeout_ms);
        let start_time = Instant::now();
        let mut acquired = false;

        while start_time.elapsed() < total_limit {
            let lock_res: std::io::Result<()> = if config.read_only {
                #[cfg(feature = "fs2")]
                {
                    fs2::FileExt::try_lock_shared(&file)
                }
                #[cfg(not(feature = "fs2"))]
                {
                    // FIND-1122: read_only keeps the cooperative-free open
                    // (declared decision: no writer path, advisory lock).
                    Ok(())
                }
            } else {
                #[cfg(feature = "fs2")]
                {
                    fs2::FileExt::try_lock_exclusive(&file)
                }
                #[cfg(not(feature = "fs2"))]
                {
                    // FIND-1122: only wasm32 reaches this arm (a native
                    // writable open already failed closed above): single
                    // process, nothing to lock against.
                    Ok(())
                }
            };

            if lock_res.is_ok() {
                acquired = true;
                break;
            }

            // wasm32: single-threaded, no other process can release the
            // lock between retries and std::thread::sleep panics there
            // (condvar::no_threads) — one pass suffices; a miss surfaces
            // as DatabaseBusy after the loop, no hot spin.
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::sleep(delay);
            delay = std::cmp::min(delay * 2, std::time::Duration::from_millis(100));
        }

        if !acquired {
            let holder_detail = crate::storage::lock::read_lock_metadata(&lock_path)
                .map(|meta| {
                    format!(
                        " (held by '{}', PID {} on host '{}')",
                        meta.process_name, meta.pid, meta.hostname
                    )
                })
                .unwrap_or_default();

            let msg = if config.read_only {
                format!(
                        "Database at '{}' is locked exclusively by another process (writer){holder_detail}. \
                         Cannot acquire shared read-only lock within timeout.",
                        base_path.display()
                    )
            } else {
                format!(
                    "Database at '{}' is locked by another process{holder_detail}. \
                         Cannot acquire exclusive writer lock within timeout.",
                    base_path.display()
                )
            };
            return Err(Error::DatabaseBusy(msg));
        }

        Ok(file)
    }

    fn init_storage(
        path: &str,
        base_path: &Path,
        config: &Config,
        lock_file: Option<StdFile>,
    ) -> Result<(Option<StdFile>, Arc<dyn StorageBackend>, PathBuf)> {
        if matches!(config.backend_kind, BackendKind::InMemory) {
            let backend: Arc<dyn StorageBackend> =
                Arc::new(crate::backends::in_memory::InMemoryBackend::new());
            return Ok((None, backend, PathBuf::new()));
        }

        #[cfg(unix)]
        {
            if let Err(e) = install_sigbus_handler() {
                tracing::warn!("Failed to install SIGBUS handler: {}", e);
            }
        }

        if !config.read_only {
            crate::schema::load_or_create_schema(base_path)?;
            info!(
                "Storage schema: version={} flags={}",
                crate::schema::CURRENT_SCHEMA_VERSION,
                0
            );
        } else {
            crate::schema::check_schema_compatibility(base_path)?;
        }

        // C2S2 (OCP): construction goes through `BackendRegistry` — a new
        // backend registers its factory there; this function never grows
        // another `match` arm.
        let backend: Arc<dyn StorageBackend> =
            crate::backends::registry::BackendRegistry::default_registry().create(
                config.backend_kind,
                path,
                config,
            )?;

        let data_dir = base_path.join("data");
        if config.read_only && !data_dir.exists() {
            return Err(Error::NotFound {
                kind: "data_directory".into(),
                id: data_dir.display().to_string(),
            });
        }
        if !config.read_only {
            std::fs::create_dir_all(&data_dir).map_err(Error::Io)?;
        }

        Ok((lock_file, backend, data_dir))
    }

    /// Open the write-ahead log, encrypted when the database is encrypted.
    ///
    /// ADR-0057 W2: the context is the engine's **one** resolved context, so
    /// the WAL shares the database's DEK, nonce space and registry with the
    /// other three artefacts. A plaintext database keeps the plaintext WAL,
    /// byte-identical to the layout before the at-rest wiring.
    fn init_wal(
        data_dir: &Path,
        config: &Config,
        #[cfg(feature = "encryption")] crypto: Option<crate::wal::WalCrypto>,
    ) -> Result<Option<crate::wal_sharded::ShardedWal>> {
        if config.read_only {
            return Ok(None);
        }
        #[cfg(feature = "encryption")]
        if let Some(crypto) = crypto {
            let wal_path = data_dir.join("vanta.wal");
            return Ok(Some(crate::wal_sharded::ShardedWal::new_encrypted(
                &wal_path,
                config.wal_shards,
                config.sync_mode,
                config.wal_buffer_size.unwrap_or(64 * 1024),
                config.flush_threshold,
                crypto,
            )?));
        }
        crate::storage::wal::init_wal(data_dir, config)
    }

    fn init_indexes(
        data_dir: &Path,
        config: &Config,
        caps: &crate::hardware::HardwareCapabilities,
        effective_memory: u64,
        crypto: crate::storage::vfile_crypto::VFileCryptoSlot,
        // ADR-0057 W6 / D5: the write context of the index image, resolved
        // at the open of the engine (outside every engine lock).
        image_crypto: Option<crate::index::serialize::crypto::HnswImageCryptoContext>,
    ) -> Result<(
        Box<dyn IndexPort>,
        Vec<parking_lot::RwLock<File>>,
        crate::lsm::SegmentRegistry,
    )> {
        let index_path = data_dir.join("vector_index.bin");
        if !config.read_only {
            let tmp = crate::utils::fs::tmp_path_for(&index_path);
            if tmp.exists() {
                tracing::warn!(path = %tmp.display(), "Removing stale HNSW index temporary file");
                std::fs::remove_file(tmp).map_err(Error::Io)?;
            }
        }

        let use_mmap = config.mmap_hnsw
            && (config.force_mmap
                || caps.profile == crate::hardware::HardwareProfile::LowResource
                || effective_memory < 16 * GIB);

        let mut hnsw: Box<dyn IndexPort> = match crate::index::port_impl::open_index_port(
            &index_path,
            // ADR-0001: a `read_only` open loads the image with `fs::read`
            // — never an RW handle + writable `MmapMut` (which also fails
            // on read-only filesystems, forcing a spurious rebuild). The
            // loaded index then keeps no file-backed write surface.
            use_mmap && !config.read_only,
            image_crypto,
        ) {
            Ok(loaded) => {
                if loaded.is_mmap() {
                    info!(
                        backend = "mmap",
                        "HNSW Resource Governance: MMap backend activated (cold-start)"
                    );
                }
                loaded
            }
            Err(_) => {
                if config.read_only {
                    // ADR-0001 residual: a fresh index under `read_only`
                    // must be RAM-resident — `new_mmap_port` is lazy
                    // (creates nothing today), but it records the image
                    // path a future ungated `persist_*` call would write
                    // to. `recover_state` rebuilds the graph in memory.
                    info!(
                        backend = "in-memory",
                        "HNSW read-only: no persisted image — in-memory rebuild"
                    );
                    crate::index::port_impl::new_in_memory_port()
                } else if use_mmap {
                    info!(
                        backend = "mmap",
                        "HNSW Resource Governance: MMap backend activated (fresh)"
                    );
                    crate::index::port_impl::new_mmap_port(index_path.clone())
                } else {
                    info!(
                        backend = "in-memory",
                        "HNSW Performance Mode: InMemory backend"
                    );
                    crate::index::port_impl::new_in_memory_port()
                }
            }
        };

        if let Some(threshold) = config.flat_threshold {
            hnsw.set_flat_threshold(Some(threshold));
        }

        // Multi-level: open or create L0..L3 VantaFiles via SegmentRegistry
        let (segment_registry, vfiles) = if config.read_only {
            // Read-only: open each level if it exists
            let mut reg = crate::lsm::SegmentRegistry::new();
            let mut vfs = Vec::new();
            for level in &[
                SegmentLevel::L0,
                SegmentLevel::L1,
                SegmentLevel::L2,
                SegmentLevel::L3,
            ] {
                let path = data_dir.join(level.file_name());
                if path.exists() {
                    let vf = File::open_with_crypto(path.clone(), 0, true, crypto.clone())?;
                    reg.register(level.as_u8(), level.as_u8(), path);
                    vfs.push(parking_lot::RwLock::new(vf));
                }
            }
            // Fallback: if no levels exist, open legacy path (may fail)
            if vfs.is_empty() {
                let legacy = data_dir.join("vector_store.vanta");
                let vf = File::open_with_crypto(legacy, 0, true, crypto.clone())?;
                let path = data_dir.join(SegmentLevel::L0.file_name());
                reg.register(0, 0, path);
                vfs.push(parking_lot::RwLock::new(vf));
            }
            (reg, vfs)
        } else {
            crate::lsm::SegmentRegistry::open_or_create(
                data_dir,
                &config.segment_optimizer,
                crypto,
            )?
        };

        Ok((hnsw, vfiles, segment_registry))
    }

    fn recover_state(
        data_dir: &Path,
        config: &Config,
        backend: &dyn StorageBackend,
        hnsw: &mut dyn IndexPort,
        vector_store: &[parking_lot::RwLock<File>],
        // ADR-0057 W2: the key of the WAL artefact — an encrypted WAL needs
        // it to replay; a plaintext WAL ignores it.
        #[cfg_attr(not(feature = "encryption"), allow(unused_variables))] wal_key: Option<&[u8]>,
    ) -> Result<(u64, u64)> {
        let index_path = data_dir.join("vector_index.bin");

        // The read side of the WAL: the engine resolved the key once, so the
        // reader uses the same DEK as the writer.
        #[cfg(feature = "encryption")]
        let wal_key = match wal_key {
            Some(material) => Some(crate::wal::WalKey::open(data_dir, material)?),
            None => None,
        };
        // Without the encryption feature the WAL is plaintext: the shared
        // replay takes the stub key slot as `None` (it is never read).
        #[cfg(not(feature = "encryption"))]
        let wal_key: Option<crate::wal::WalKey> = None;

        if hnsw.is_empty() {
            // Rebuild from L0 (and eventually all levels) — for now L0 is
            // primary. An empty `vector_store` means there is nothing to
            // rebuild from; skip instead of panicking on a raw index (ERR-003).
            if let Some(l0) = vector_store.first() {
                let report = {
                    let l0_vf = l0.write();
                    crate::storage::archive::rebuild_hnsw_from_vstore(hnsw, &l0_vf, index_path)?
                };
                crate::metrics::record_ann_rebuild(report.duration_ms, report.scanned_nodes);
                if report.scanned_nodes > 0 {
                    info!(
                        scanned_nodes = report.scanned_nodes,
                        indexed_vectors = report.indexed_vectors,
                        skipped_tombstones = report.skipped_tombstones,
                        duration_ms = report.duration_ms,
                        "Index reconstructed from File"
                    );
                }
            }
        }

        let wal_path = data_dir.join("vanta.wal");
        let mut wal_replay_ms = 0u64;
        let mut wal_records_replayed = 0u64;
        let checkpoint_seq: u64 = backend
            .get(BackendPartition::InternalMetadata, b"checkpoint_seq")?
            .and_then(|bytes| postcard::from_bytes::<u64>(&bytes).ok())
            .unwrap_or(0);

        if !config.read_only && config.wal_shards > 0 {
            // AUDREP-16 / FIND-1121: one shard-count resolution shared with
            // the CLI, the SDK and the WAL writer. The persisted sidecar keeps
            // N deterministic when a shard file disappears, so a hole aborts
            // instead of replaying over a smaller N.
            let num_shards = crate::wal_sharded::resolve_shard_count_with_default(
                &wal_path,
                config.wal_shards.max(1),
            );

            // With multi-shard WAL the base vanta.wal never exists; check all shard active or rotated segments.
            let has_wal_files = (0..num_shards).any(|idx| {
                let p = crate::wal_sharded::salvage_shard_path(&wal_path, idx, num_shards);
                p.exists() || !crate::wal_sharded::enumerate_rotated_segments(&p).is_empty()
            });
            if has_wal_files {
                let wal_replay_started = Instant::now();

                // FIND-1121: THE recovery read path (shared with
                // `ShardedWal::recover`): rotated segments in order, checkpoint
                // skip, ERR-011 abort before any callback and FIND-354 causal
                // sort. `read_only` never reaches here: it must not write the
                // stores (semantics pinned by
                // `read_only_open_does_not_replay_wal_records`).
                let mut pending: Vec<crate::wal::WalRecord> = Vec::new();
                crate::wal_sharded::ShardedWal::replay_records(
                    &wal_path,
                    num_shards,
                    checkpoint_seq,
                    wal_key,
                    |record| {
                        pending.push(record);
                        Ok(())
                    },
                )?;
                let mut skip_mask = vec![false; pending.len()];
                let mut record_txn_id = vec![0u64; pending.len()];
                // MOD-02: track the currently-open txn batch by (txn_id, start
                // position). A txn's batch is [Begin, ops…, Commit] written by a
                // single `batch_append`, so its records occupy contiguous
                // global-seq slots. A crash mid-append leaves a durable prefix of
                // the batch with the Commit lost; recovery must discard that
                // prefix (no Commit → ops never applied) WITHOUT dropping records
                // of later, complete batches — a new `Begin` marks that boundary.
                let mut open_txn: Option<(u64, usize)> = None;
                for (i, record) in pending.iter().enumerate() {
                    match record {
                        crate::wal::WalRecord::Begin(txn_id) => {
                            // A new batch starts at `i`; any batch still open here
                            // never got its Commit (contiguous slots mean its
                            // Commit would have appeared before this Begin).
                            // Discard the incomplete batch's own extent.
                            if let Some((_, start)) = open_txn {
                                skip_mask[start..i].fill(true);
                            }
                            open_txn = Some((*txn_id, i));
                            record_txn_id[i] = *txn_id;
                        }
                        crate::wal::WalRecord::Commit(txn_id) => {
                            // Only the matching txn's Commit closes its batch; a
                            // bare Commit from another txn must not resurrect
                            // ops that never committed.
                            if let Some((open_id, _)) = open_txn {
                                if open_id == *txn_id {
                                    open_txn = None;
                                }
                            }
                            record_txn_id[i] = *txn_id;
                        }
                        crate::wal::WalRecord::Abort(txn_id) => {
                            if let Some((open_id, start)) = open_txn {
                                if open_id == *txn_id {
                                    skip_mask[start..=i].fill(true);
                                    open_txn = None;
                                }
                            }
                            record_txn_id[i] = *txn_id;
                        }
                        _ => {
                            if let Some((open_id, _)) = open_txn {
                                record_txn_id[i] = open_id;
                            }
                        }
                    }
                }
                if let Some((_, start)) = open_txn {
                    // Trailing incomplete batch at EOF: nothing after it can be
                    // attributed to a different writer, so discard it fail-safe.
                    skip_mask[start..].fill(true);
                }

                // ── TXN-01 Capa B: Physical Crash Recovery Undo Pass ──
                // Purge dirty uncommitted data left in the KV backend / stores if a crash occurred
                // between store application (step 5) and WAL Commit marker persistence (step 6).
                for (i, record) in pending.iter().enumerate() {
                    if !skip_mask[i] {
                        continue;
                    }
                    let uncommitted_txn_id = record_txn_id[i];
                    if uncommitted_txn_id == 0 {
                        continue;
                    }
                    match record {
                        crate::wal::WalRecord::Insert(node) => {
                            let key = node.id.to_le_bytes();
                            if let Ok(Some(bytes)) = backend.get(BackendPartition::Default, &key) {
                                if let Ok(meta) =
                                    crate::storage::ops::deserialize_node_payload::<
                                        crate::storage::ops::NodeMetadata,
                                    >(&bytes, "node metadata")
                                {
                                    if meta.created_by_txn == uncommitted_txn_id {
                                        let _ = backend.delete(BackendPartition::Default, &key);
                                        let packed = hnsw.storage_offset_of(node.id);
                                        hnsw.remove_node(node.id);
                                        if hnsw.entry_point() == Some(node.id) {
                                            let new_ep =
                                                hnsw.find_new_entry_point().unwrap_or(u128::MAX);
                                            hnsw.set_entry_point(new_ep);
                                        }
                                        if let Some(packed) = packed {
                                            let (seg_id, local_off) =
                                                crate::lsm::unpack_offset(packed);
                                            if let Some(vs) = vector_store.get(seg_id as usize) {
                                                let mut vstore = vs.write();
                                                let _ = vstore.set_tombstone(local_off, true);
                                            }
                                        } else {
                                            for vs in vector_store {
                                                let mut vstore = vs.write();
                                                let mut cursor =
                                                    crate::storage::engine::STORAGE_ALIGNMENT;
                                                let header_size = std::mem::size_of::<
                                                    crate::node::DiskNodeHeader,
                                                >(
                                                )
                                                    as u64;
                                                while cursor + header_size <= vstore.write_cursor {
                                                    if let Some(hdr) = vstore.read_header(cursor) {
                                                        if hdr.id == node.id {
                                                            let _ =
                                                                vstore.set_tombstone(cursor, true);
                                                            break;
                                                        }
                                                        cursor += vstore.node_stride(
                                                            header_size,
                                                            crate::storage::vfile::payload_len_for_header(&hdr),
                                                        );
                                                    } else {
                                                        break;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        crate::wal::WalRecord::Update { id, node: _ } => {
                            let node_id = *id;
                            let key = node_id.to_le_bytes();
                            if let Ok(Some(bytes)) = backend.get(BackendPartition::Default, &key) {
                                if let Ok(meta) =
                                    crate::storage::ops::deserialize_node_payload::<
                                        crate::storage::ops::NodeMetadata,
                                    >(&bytes, "node metadata")
                                {
                                    if meta.created_by_txn == uncommitted_txn_id {
                                        let _ = backend.delete(BackendPartition::Default, &key);
                                        let packed = hnsw.storage_offset_of(node_id);
                                        hnsw.remove_node(node_id);
                                        if hnsw.entry_point() == Some(node_id) {
                                            let new_ep =
                                                hnsw.find_new_entry_point().unwrap_or(u128::MAX);
                                            hnsw.set_entry_point(new_ep);
                                        }
                                        if let Some(packed) = packed {
                                            let (seg_id, local_off) =
                                                crate::lsm::unpack_offset(packed);
                                            if let Some(vs) = vector_store.get(seg_id as usize) {
                                                let mut vstore = vs.write();
                                                let _ = vstore.set_tombstone(local_off, true);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        crate::wal::WalRecord::Delete { id } => {
                            let key = id.to_le_bytes();
                            if let Ok(Some(bytes)) = backend.get(BackendPartition::Default, &key) {
                                if let Ok(mut meta) =
                                    crate::storage::ops::deserialize_node_payload::<
                                        crate::storage::ops::NodeMetadata,
                                    >(&bytes, "node metadata")
                                {
                                    if meta.deleted_by_txn == Some(uncommitted_txn_id) {
                                        meta.deleted_by_txn = None;
                                        if let Ok(val) = postcard::to_allocvec(&meta) {
                                            let _ =
                                                backend.put(BackendPartition::Default, &key, &val);
                                        }
                                        let mut found_offset = hnsw.storage_offset_of(*id);
                                        if let Some(packed) = found_offset {
                                            let (seg_id, local_off) =
                                                crate::lsm::unpack_offset(packed);
                                            if let Some(vs) = vector_store.get(seg_id as usize) {
                                                let mut vstore = vs.write();
                                                let _ = vstore.set_tombstone(local_off, false);
                                            }
                                        } else {
                                            for (seg_idx, vs) in vector_store.iter().enumerate() {
                                                let mut vstore = vs.write();
                                                let mut cursor =
                                                    crate::storage::engine::STORAGE_ALIGNMENT;
                                                let header_size = std::mem::size_of::<
                                                    crate::node::DiskNodeHeader,
                                                >(
                                                )
                                                    as u64;
                                                while cursor + header_size <= vstore.write_cursor {
                                                    if let Some(hdr) = vstore.read_header(cursor) {
                                                        if hdr.id == *id {
                                                            let _ =
                                                                vstore.set_tombstone(cursor, false);
                                                            let packed = crate::lsm::pack_offset(
                                                                seg_idx as u8,
                                                                cursor,
                                                            );
                                                            found_offset = Some(packed);
                                                            if !hnsw.contains_node(*id) {
                                                                let kind = crate::node::NodeFlags::vector_kind(hdr.flags);
                                                                let vec_data = if let Ok(
                                                                    node_bytes,
                                                                ) =
                                                                    vstore.node_bytes(cursor)
                                                                {
                                                                    crate::storage::engine::get::decode_vector_by_kind(
                                                                        kind,
                                                                        hdr.vector_len,
                                                                        hdr.vector_offset,
                                                                        node_bytes.as_slice(),
                                                                    ).unwrap_or(VectorRepresentations::None)
                                                                } else {
                                                                    VectorRepresentations::None
                                                                };
                                                                let _ = hnsw.add_node(
                                                                    *id,
                                                                    FilterBitset::from_u128(
                                                                        hdr.bitset,
                                                                    ),
                                                                    vec_data,
                                                                    packed,
                                                                );
                                                            }
                                                            break;
                                                        }
                                                        cursor += vstore.node_stride(
                                                            header_size,
                                                            crate::storage::vfile::payload_len_for_header(&hdr),
                                                        );
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                if found_offset.is_some() {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }

                for (i, record) in pending.into_iter().enumerate() {
                    if skip_mask[i] {
                        continue;
                    }
                    wal_records_replayed += 1;
                    match record {
                        crate::wal::WalRecord::Insert(node) => {
                            StorageEngine::replay_write_node(
                                vector_store,
                                hnsw,
                                backend,
                                node.id,
                                &node,
                            )?;
                        }
                        crate::wal::WalRecord::Update { id, node } => {
                            StorageEngine::replay_write_node(
                                vector_store,
                                hnsw,
                                backend,
                                id,
                                &node,
                            )?;
                        }
                        crate::wal::WalRecord::Delete { id } => {
                            if let Some(packed_offset) = hnsw.storage_offset_of(id) {
                                let (seg_id, local_off) = crate::lsm::unpack_offset(packed_offset);
                                if let Some(vs) = vector_store.get(seg_id as usize) {
                                    let mut vstore = vs.write();
                                    // ADR-0057 W3: in an encrypted segment the
                                    // header lives inside the ciphertext, so
                                    // the node is re-sealed instead of being
                                    // patched in place.
                                    vstore.set_tombstone(local_off, true)?;
                                }
                            }
                            // PERF-23/28: Remove from HNSW graph to prevent zombie nodes
                            hnsw.remove_node(id);
                            // If this was the entry point, promote a replacement
                            if hnsw.entry_point() == Some(id) {
                                let new_ep = hnsw.find_new_entry_point().unwrap_or(u128::MAX);
                                hnsw.set_entry_point(new_ep);
                            }
                            let _ = backend.delete(BackendPartition::Default, &id.to_le_bytes());
                        }
                        crate::wal::WalRecord::Checkpoint { .. } => {}
                        crate::wal::WalRecord::Begin(_)
                        | crate::wal::WalRecord::Commit(_)
                        | crate::wal::WalRecord::Abort(_)
                        // WAL v2 (RES-01): Prepare is a two-phase marker. Replay
                        // semantics are unchanged (slice-mask still drops ops whose
                        // Commit never became durable).
                        | crate::wal::WalRecord::Prepare { .. } => {}
                    }
                }
                wal_replay_ms = wal_replay_started.elapsed().as_millis() as u64;
                if wal_records_replayed > 0 {
                    info!(
                        replayed = wal_records_replayed,
                        duration_ms = wal_replay_ms,
                        checkpoint_seq,
                        "WAL replay: recovered un-flushed mutations"
                    );
                }
            }
        }
        Ok((wal_replay_ms, wal_records_replayed))
    }
}

// ─── ADR-0057 W6: the activation ─────────────────────────────────
//
// The engine resolves **one** encryption context per process, from the
// `Config`, and hands it to the four artefacts. The mode of the database is
// decided from the artefacts themselves (ADR-0057 D1 rule 2: the reader
// decides by the bytes on disk, never by the configuration).

/// The encryption mode of a database.
#[cfg(feature = "encryption")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EncryptionMode {
    /// No artefact of this database is encrypted: the bytes on disk are the
    /// plaintext layout.
    Plaintext,
    /// At least one artefact is encrypted: the database needs the key.
    Encrypted,
}

/// ADR-0057 W6: the encryption context of one database.
///
/// The engine resolves it **once**, at the open, and hands it to the four
/// artefacts: the DEK and the nonce space belong to the **database**, not to
/// the artefact's file. The registry behind it is **shared** by the four
/// artefacts — one in-memory state, one `persist` path (FIND-514).
#[cfg(feature = "encryption")]
pub(crate) struct DbEncryption {
    /// The mode of the database.
    mode: EncryptionMode,
    /// The artefacts the registry records as encrypted — the **mode record**
    /// of the database (ADR-0057 D1 rule 3: no mixed mode).
    encrypted: std::collections::BTreeSet<crate::crypto::registry::Artifact>,
    /// Whether the open is read-only: an epoch is never allocated then, and
    /// the registry is never written.
    read_only: bool,
    /// Whether the backend is in-memory: there is nothing at rest, so the
    /// key is not used and nothing is said about it.
    in_memory: bool,
    /// The process-wide registration of this database (FIND-1107): the typed
    /// context that owns `root`'s entries in the process tables, holds the
    /// master key material and purges only its own generation. It moves to
    /// the [`StorageEngine`] at the end of the open, so the entries live
    /// exactly as long as the engine handle.
    context: Option<crate::crypto::EncryptionContext>,
}

#[cfg(feature = "encryption")]
impl DbEncryption {
    /// Resolve the context of the database at `path`.
    ///
    /// The master key comes from the `Config` first — a programmatic
    /// `Config::encryption_key` is invisible to the environment, and the
    /// artefacts that resolve their own context must see the **same** key
    /// (ADR-0057 D2 lists the environment first, but the engine's decision
    /// is the authoritative one for the at-rest path).
    fn resolve(path: &str, config: &Config) -> Result<Self> {
        let root = Path::new(path);
        let data_dir = root.join("data");
        let mode = detect_encryption_mode(&data_dir);
        let new_database = is_new_database(root, &data_dir);

        // FIND-585 / ADR-0057 R-7: encrypted artefacts exist on disk (the
        // mode is decided by their headers) but `encryption.registry` is
        // gone — the DEKs it wrapped are unrecoverable. Fail closed instead
        // of re-initialising a fresh registry (new salt, new DEKs) over
        // existing ciphertext, which would silently corrupt every later
        // read. Recovery is manual: restore `encryption.registry` (or
        // `encryption.registry.bak`) from a snapshot.
        if mode == EncryptionMode::Encrypted
            && !crate::crypto::registry::KeyRegistry::path_in(&data_dir).exists()
        {
            return Err(Error::EncryptionKeyRequired {
                artifact: "database".to_string(),
            });
        }

        let env_key = config
            .encryption_key
            .clone()
            .or_else(|| std::env::var("VANTADB_ENCRYPTION_KEY").ok());
        let material = match crate::crypto::resolve_master_key_material_strict(
            env_key.as_deref(),
            config.encryption_key_file.as_deref(),
            config.encryption_key_cmd.as_deref(),
        ) {
            Ok(material) => Some(std::sync::Arc::new(material)),
            Err(crate::crypto::CryptoError::KeyNotSet) => None,
            Err(err) => return Err(crypto_error(err)),
        };

        // An encrypted database opened without a key: refuse, loudly. The
        // backend must never be opened in that state — it would hand the
        // ciphertext back as if it were plaintext (FIND-516).
        if mode == EncryptionMode::Encrypted && material.is_none() {
            return Err(Error::EncryptionKeyRequired {
                artifact: "database".to_string(),
            });
        }

        // The decision, registered process-wide: the artefacts that resolve
        // their own context (the backend, the HNSW image) must use the
        // engine's key — and must use **no** key when the database stays
        // plaintext (a plaintext database is never migrated implicitly —
        // ADR-0057 D7). An in-memory backend has nothing at rest: the key
        // is not used at all.
        let in_memory = matches!(config.backend_kind, BackendKind::InMemory);
        let encrypt = match mode {
            EncryptionMode::Encrypted => true,
            EncryptionMode::Plaintext => new_database && material.is_some() && !in_memory,
        };
        // FIND-1107: the typed registration of this open. It owns the entries
        // in the process tables and the material, and its `Drop` purges only
        // its own generation.
        let mut context = crate::crypto::EncryptionContext::acquire(root);
        context.set_material(material);
        // FIND-585: the detection record says *why* the verdict was taken —
        // the backend needs to tell an "encrypt" verdict backed by ciphertext
        // on disk from a brand-new one, so a registry lost mid-open fails
        // closed even on an empty backend.
        context.register(encrypt, mode == EncryptionMode::Encrypted);

        Ok(Self {
            mode,
            encrypted: Default::default(),
            read_only: config.read_only,
            in_memory,
            context: Some(context),
        })
    }

    /// Transfer ownership of the process crypto registration to the
    /// constructed [`StorageEngine`].
    fn take_guard(&mut self) -> Option<crate::crypto::EncryptionContext> {
        self.context.take()
    }

    /// The master key material of this database, if one resolved.
    ///
    /// The material lives on the [`crate::crypto::EncryptionContext`]: it is
    /// only taken away by [`DbEncryption::take_guard`] at the very end of the
    /// open, after every artefact context was resolved.
    fn material(&self) -> Option<&std::sync::Arc<crate::crypto::Zeroizing<Vec<u8>>>> {
        debug_assert!(
            self.context.is_some(),
            "the material lives in the context: it is only taken at the end of the open"
        );
        self.context
            .as_ref()
            .and_then(crate::crypto::EncryptionContext::material)
    }

    /// Re-confirm this database's key decision in the process tables.
    fn refresh(&mut self) {
        if let Some(context) = self.context.as_mut() {
            context.refresh();
        }
    }

    /// Re-decide the mode now that the backend is open (it may have created
    /// the registry of a brand-new database) and record which artefacts are
    /// encrypted.
    fn after_open(&mut self, data_dir: &Path) -> Result<()> {
        self.mode = detect_encryption_mode(data_dir);
        if self.mode != EncryptionMode::Encrypted {
            // A plaintext database with a key configured: say it out loud.
            if self.material().is_some() && !self.in_memory {
                warn_encryption_not_applied();
            }
            return Ok(());
        }
        let Some(material) = self.material().cloned() else {
            return Err(Error::EncryptionKeyRequired {
                artifact: "database".to_string(),
            });
        };
        // FIND-585: the same fail-closed guard as `resolve`, repeated here
        // because the registry could have been deleted between the two
        // checks — `open_or_create` below would otherwise mint a fresh
        // registry over existing ciphertext (ADR-0057 R-7).
        if !crate::crypto::registry::KeyRegistry::path_in(data_dir).exists() {
            return Err(Error::EncryptionKeyRequired {
                artifact: "database".to_string(),
            });
        }
        // FIND-508 / ADR-0001 (Read-Only Barrier): a `read_only` open reads
        // the registry — the **mode record** of the database — and stops
        // there. `open_existing` never creates nor persists the file, and
        // `ensure_dek` is skipped: a missing entry cannot be repaired
        // without writing, so the artefact stays out of `self.encrypted`
        // (the mode record governs what reads as encrypted).
        if self.read_only {
            let registry =
                crate::crypto::registry::KeyRegistry::open_existing(data_dir, &material[..])
                    .map_err(crypto_error)?;
            self.encrypted = registry.artifacts();
            self.refresh();
            return Ok(());
        }
        // The registry is the **mode record**: it says which artefacts are
        // encrypted. A brand-new database gets the four entries, so every
        // artefact is encrypted from its first byte (ADR-0057 D7). The
        // entries are created **here**, at open — outside every engine lock
        // (ADR-0057 D5).
        let mut registry =
            crate::crypto::registry::KeyRegistry::open_or_create(data_dir, &material[..])
                .map_err(crypto_error)?;
        // The four DEKs are ensured **whenever the mode is encrypted**, not
        // only for a brand-new database. A crash between the backend opening
        // (which creates the registry with a single `BackendKv` entry) and this
        // point left the registry saying "encrypted" while the WAL, the
        // segments and the HNSW image were still in plaintext — a silent
        // mixed mode (ADR-0057 D1 rule 3 forbids it) with no warning.
        //
        // `ensure_dek` is a no-op for an artefact that already has an entry
        // (it returns the existing DEK, it never re-derives one), so this
        // cannot invalidate a single existing ciphertext.
        for artifact in [
            crate::crypto::registry::Artifact::Wal,
            crate::crypto::registry::Artifact::VantaFile,
            crate::crypto::registry::Artifact::HnswImage,
            crate::crypto::registry::Artifact::BackendKv,
        ] {
            registry.ensure_dek(artifact).map_err(crypto_error)?;
        }
        self.encrypted = registry.artifacts();
        self.refresh();
        Ok(())
    }

    /// The write-side context of the `wal` artefact — `None` for a plaintext
    /// database.
    fn wal_context(&self, data_dir: &Path) -> Result<Option<crate::wal::WalCrypto>> {
        use crate::crypto::registry::Artifact;
        // FIND-508 / ADR-0001: a read-only open has no WAL writer — and
        // `WalCrypto::open` allocates a fresh nonce epoch, which persists
        // the registry. The read side uses `wal_key` instead.
        if self.read_only {
            return Ok(None);
        }
        if self.mode != EncryptionMode::Encrypted || !self.encrypted.contains(&Artifact::Wal) {
            return Ok(None);
        }
        let Some(material) = self.material() else {
            return Ok(None);
        };
        Ok(Some(crate::wal::WalCrypto::open(data_dir, &material[..])?))
    }

    /// The read-side key of the `wal` artefact (the recovery path).
    fn wal_key(&self) -> Result<Option<&[u8]>> {
        use crate::crypto::registry::Artifact;
        if self.mode != EncryptionMode::Encrypted || !self.encrypted.contains(&Artifact::Wal) {
            return Ok(None);
        }
        Ok(self.material().map(|material| &material[..]))
    }

    /// The **write** context of the `hnsw` artefact — `None` for a plaintext
    /// database.
    ///
    /// It is resolved **here**, at the open of the engine, so the nonce epoch
    /// of the image is allocated (and the registry written) **outside every
    /// engine lock** (ADR-0057 D5). Without it, the image would resolve its
    /// context at its first write — which happens under the `insert_lock`.
    fn hnsw_context(
        &self,
        data_dir: &Path,
    ) -> Result<Option<crate::index::serialize::crypto::HnswImageCryptoContext>> {
        use crate::crypto::registry::Artifact;
        if self.mode != EncryptionMode::Encrypted || !self.encrypted.contains(&Artifact::HnswImage)
        {
            return Ok(None);
        }
        let Some(material) = self.material() else {
            return Ok(None);
        };
        let image_path = data_dir.join("vector_index.bin");
        let identifier = crate::index::serialize::crypto::image_identifier(data_dir, &image_path);
        let crypto = if self.read_only {
            crate::index::serialize::crypto::HnswImageCrypto::open_read(
                data_dir,
                &material[..],
                identifier,
            )?
        } else {
            crate::index::serialize::crypto::HnswImageCrypto::open(
                data_dir,
                &material[..],
                identifier,
            )?
        };
        Ok(Some(std::sync::Arc::new(crypto)))
    }

    /// The key of the index blind tags (`FIND-829`).
    ///
    /// The index follows the **backend**: the text/derived/sparse keyspaces are
    /// partitions inside the backend KV (ADR-0057 §1.2), they have no artefact
    /// of their own, and a fifth `Artifact` would break [`Artifact::from_code`]
    /// for older builds — the registry would fail to parse (`RegistryInvalid`)
    /// and even the rollback path with `encryption.registry.bak` would refuse
    /// the open. HKDF with a distinct `info` buys the same independence.
    ///
    /// Three properties, on purpose:
    ///
    /// 1. the "encrypted" predicate is **read** from the same snapshot the other
    ///    artefacts use (`self.mode` + `self.encrypted`) — not re-derived from
    ///    the files on disk, so the two can never disagree;
    /// 2. the only dangerous branch is **fail-closed**: a database that says
    ///    "encrypted" without a usable DEK is an error, never a silent
    ///    [`TagKey::Unkeyed`] (a keyless tag in a keyed index is the `R1`
    ///    failure of `FIND-830`);
    /// 3. no lock and no write: `open_existing` never persists, so a read-only
    ///    open stays read-only (ADR-0001) and the key table of ADR-0057 D5 is
    ///    untouched.
    fn tag_key(&self, data_dir: &Path) -> Result<crate::text_index::TagKey> {
        use crate::crypto::registry::Artifact;
        use crate::text_index::TagKey;
        // Nothing at rest: there is no index to protect.
        if self.in_memory
            || self.mode != EncryptionMode::Encrypted
            || !self.encrypted.contains(&Artifact::BackendKv)
        {
            return Ok(TagKey::Unkeyed);
        }
        let Some(material) = self.material() else {
            return Err(Error::EncryptionKeyRequired {
                artifact: "text-index".to_string(),
            });
        };
        let registry = crate::crypto::registry::KeyRegistry::open_existing(data_dir, &material[..])
            .map_err(crypto_error)?;
        let Some(dek) = registry.dek(Artifact::BackendKv) else {
            return Err(Error::EncryptionKeyRequired {
                artifact: "text-index".to_string(),
            });
        };
        let key = TagKey::blind(&dek[..], &registry.db_salt())?;
        debug_assert!(
            key.is_keyed(),
            "the index must be keyed exactly when the backend is: mode={:?}",
            self.mode
        );
        Ok(key)
    }
}

/// The format version of an on-disk artefact header, if the file exists.
#[cfg(feature = "encryption")]
fn header_version(path: &Path) -> Option<u16> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; crate::binary_header::Header::SIZE];
    file.read_exact(&mut head).ok()?;
    let header = crate::binary_header::Header::deserialize(&head).ok()?;
    Some(header.format_version)
}

/// The WAL files of a database (the single-shard one and the shards).
#[cfg(feature = "encryption")]
fn wal_paths(data_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut paths = vec![data_dir.join("vanta.wal")];
    if let Ok(entries) = std::fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("vanta.shard") && name.ends_with(".wal") {
                paths.push(entry.path());
            }
        }
    }
    paths
}

/// The VantaFile segments of a database (`L0..L3` plus the legacy name).
#[cfg(feature = "encryption")]
fn vfile_paths(data_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<std::path::PathBuf> = (0..4)
        .map(|level| data_dir.join(format!("vstore_L{level}.vanta")))
        .collect();
    paths.push(data_dir.join("vector_store.vanta"));
    paths
}

/// Decide the encryption mode of the database from the artefacts themselves
/// (ADR-0057 D1 rule 2: the reader decides by the bytes on disk, never by
/// the configuration).
#[cfg(feature = "encryption")]
fn detect_encryption_mode(data_dir: &Path) -> EncryptionMode {
    // The registry only exists for an encrypted database: it holds the
    // wrapped DEKs, and it is created only when a key resolved.
    if crate::crypto::registry::KeyRegistry::path_in(data_dir).exists() {
        return EncryptionMode::Encrypted;
    }
    // The WAL: format v4 is the encrypted one.
    for path in wal_paths(data_dir) {
        if header_version(&path).is_some_and(|v| v >= crate::wal::WAL_ENCRYPTED_FORMAT_VERSION) {
            return EncryptionMode::Encrypted;
        }
    }
    // The VantaFile segments: format v3 is the encrypted one.
    for path in vfile_paths(data_dir) {
        if header_version(&path)
            .is_some_and(|v| v >= crate::storage::vfile::VFILE_ENCRYPTED_VERSION)
        {
            return EncryptionMode::Encrypted;
        }
    }
    // The HNSW image: format v9 is the encrypted one.
    let image = data_dir.join("vector_index.bin");
    if header_version(&image)
        .is_some_and(|v| v >= crate::index::graph::VECTOR_INDEX_ENCRYPTED_VERSION)
    {
        return EncryptionMode::Encrypted;
    }
    EncryptionMode::Plaintext
}

/// Whether the database is **brand new**: it holds no data at all.
///
/// A brand-new database with a key is encrypted from its first byte
/// (ADR-0057 D7); an existing database — even one that was only *opened* —
/// stays plaintext: a key never migrates it (no implicit migration, no
/// mixed mode).
///
/// FIND-585: this is the **authoritative** half of the "brand new"
/// predicate — the artefact half (registry, WAL, segments, index image,
/// storage-root files). Its counterpart is the backend's `is_empty()` —
/// the data half — which `backend_kv_crypto_from_config` uses only as a
/// *consistency guard* against the decision this function feeds (via
/// `register_process_key`), never as a competing predicate.
#[cfg(feature = "encryption")]
fn is_new_database(root: &Path, data_dir: &Path) -> bool {
    if crate::crypto::registry::KeyRegistry::path_in(data_dir).exists() {
        return false;
    }
    if wal_paths(data_dir).iter().any(|path| path.exists()) {
        return false;
    }
    if vfile_paths(data_dir).iter().any(|path| path.exists()) {
        return false;
    }
    if data_dir.join("vector_index.bin").exists() {
        return false;
    }
    // Engine lock and pending-restore bookkeeping are not database artefacts.
    // Any other root file means the database has been opened before (the
    // schema, the backend files).
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == ".vanta.lock"
                || name == ".restore_pending.lock"
                || name == ".restore_pending"
                || super::is_pending_restore_tmp(&name)
                || entry.path().is_dir()
            {
                continue;
            }
            return false;
        }
    }
    true
}

/// ADR-0057 D7: a plaintext database opened with a key configured stays
/// plaintext — the key is ignored for it, and the mismatch is said out loud.
#[cfg(feature = "encryption")]
fn warn_encryption_not_applied() {
    tracing::warn!(
        "encryption key configured but this database is PLAINTEXT: the WAL, the \
         VantaFile segments, the HNSW image and the backend key-value store stay \
         in cleartext. VantaDB never migrates a database implicitly (ADR-0057 D7) \
         — to encrypt an existing database, export it and import it into a new \
         database created with the key configured. The key is ignored for this \
         database."
    );
}

/// Map a crypto failure onto the crate error surface (ADR-0057 D6).
#[cfg(feature = "encryption")]
fn crypto_error(err: crate::crypto::CryptoError) -> Error {
    crate::crypto::map_database_crypto_error(err)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod t32_tests {
    use super::*;

    #[test]
    fn test_in_memory_zero_memory_limit_means_unlimited() {
        let engine = StorageEngine::open_with_config(
            ":memory:",
            Some(Config {
                backend_kind: BackendKind::InMemory,
                memory_limit: Some(0),
                ..Config::default()
            }),
        )
        .expect("open :memory: with memory_limit: Some(0)");

        let mut vstore = engine.vstore0().expect("vstore0");
        // Some(0) means unconfigured/unlimited: growth past initial 64 MiB must succeed,
        // not fail with ResourceLimit("capped at 0 bytes").
        let target = vstore.size + 4096;
        vstore
            .ensure_capacity(target, target)
            .expect("memory_limit: Some(0) must mean unlimited, not 0-byte cap");
    }

    #[test]
    fn test_in_memory_tiny_memory_limit_coherence() {
        let engine = StorageEngine::open_with_config(
            ":memory:",
            Some(Config {
                backend_kind: BackendKind::InMemory,
                memory_limit: Some(32),
                ..Config::default()
            }),
        )
        .expect("open :memory: with tiny memory_limit: Some(32)");

        let mut vstore = engine.vstore0().expect("vstore0");
        assert_eq!(vstore.size, STORAGE_ALIGNMENT);
        // Existing header capacity (STORAGE_ALIGNMENT) is coherent with the cap.
        vstore
            .ensure_capacity(STORAGE_ALIGNMENT, STORAGE_ALIGNMENT)
            .expect("header floor must remain coherent");
        // Any growth above the floor still fails with ResourceLimit.
        let err = vstore
            .ensure_capacity(STORAGE_ALIGNMENT + 64, STORAGE_ALIGNMENT + 64)
            .expect_err("growth above tiny limit must fail with ResourceLimit");
        assert!(matches!(err, Error::ResourceLimit(_)), "got {err:?}");
    }
}

/// FIND-1122: without `fs2` the writer lock cannot be taken, so a writable
/// open fails closed while `read_only` and InMemory stay exempt.
#[cfg(all(
    test,
    feature = "fjall",
    not(any(feature = "fs2", target_arch = "wasm32"))
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod no_fs2_lock_tests {
    use super::*;

    #[test]
    fn writable_open_without_fs2_fails_closed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let config = Config {
            backend_kind: BackendKind::Fjall,
            ..Config::default()
        };
        let err =
            match StorageEngine::open_with_config(dir.path().to_str().expect("path"), Some(config))
            {
                Ok(_) => panic!("a writable open without fs2 must fail closed"),
                Err(err) => err,
            };
        assert!(
            matches!(err, Error::Validation { ref field, .. } if field == "file_lock"),
            "got {err:?}"
        );
        assert!(
            !dir.path().join(".vanta.lock").exists(),
            "the refusal precedes any filesystem side effect"
        );
    }

    #[test]
    fn read_only_open_without_fs2_does_not_hit_the_fs2_gate() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::create_dir_all(dir.path().join("data")).expect("data dir");
        std::fs::write(dir.path().join(".vanta.lock"), b"").expect("lock file");
        let config = Config {
            backend_kind: BackendKind::Fjall,
            read_only: true,
            ..Config::default()
        };
        let err =
            match StorageEngine::open_with_config(dir.path().to_str().expect("path"), Some(config))
            {
                Ok(_) => panic!("there is no database to open"),
                Err(err) => err,
            };
        assert!(
            !matches!(&err, Error::Validation { field, .. } if field == "file_lock"),
            "read_only must not hit the fs2 gate: {err:?}"
        );
    }

    #[test]
    fn in_memory_open_without_fs2_is_exempt() {
        let engine = StorageEngine::open_with_config(
            ":memory:",
            Some(Config {
                backend_kind: BackendKind::InMemory,
                ..Config::default()
            }),
        )
        .expect("in-memory needs no lock file");
        drop(engine);
    }
}

/// FIND-1121: `read_only` never replays the WAL (pinned contract).
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod read_only_wal_tests {
    use super::*;
    use crate::config::SyncMode;
    use crate::node::UnifiedNode;
    use crate::wal::{WalRecord, WalWriter};

    /// A durable WAL record that was never checkpointed is invisible to a
    /// read-only open: replay would have to write the backend, the vector
    /// store and the HNSW graph, and a read-only handle promises none of
    /// that (`init_wal` returns no writer and `recover_state` skips the
    /// replay). The same record IS applied by a writable open. The read-only
    /// open also leaves the WAL bytes untouched.
    ///
    /// Pinned so a future change that starts replaying in `read_only` is a
    /// deliberate contract change (docs/api/CERTIFIED_DELETE.md § Durability
    /// documents the semantics).
    #[test]
    fn read_only_open_does_not_replay_wal_records() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().to_str().expect("temp path");
        let config = Config {
            backend_kind: BackendKind::Fjall,
            wal_shards: 1,
            mmap_hnsw: false,
            ..Config::default()
        };
        let id = 0x1121_0000_0000_0001u128;
        {
            let engine = StorageEngine::open_with_config(path, Some(config.clone())).expect("open");
            engine.insert(&UnifiedNode::new(1)).expect("insert");
            engine.flush().expect("flush");
        }

        // A record that is durable in the WAL but was never applied to the
        // backend: the crash window the replay exists for. Appended after the
        // engine closed, so the checkpoint cannot cover it.
        let wal_path = dir.path().join("data").join("vanta.wal");
        let len_before = std::fs::metadata(&wal_path).expect("wal").len();
        {
            let mut writer = WalWriter::open(&wal_path, SyncMode::Periodic).expect("wal open");
            writer
                .append(&WalRecord::Insert(UnifiedNode::new(id)))
                .expect("append");
            writer.sync().expect("sync");
        }
        let wal_bytes = std::fs::read(&wal_path).expect("wal");
        assert!(
            wal_bytes.len() as u64 > len_before,
            "the record must be on disk"
        );

        let read_only = Config {
            read_only: true,
            ..config.clone()
        };
        {
            let engine =
                StorageEngine::open_with_config(path, Some(read_only)).expect("read-only open");
            assert!(
                engine.get(id).expect("get").is_none(),
                "read_only must not replay the WAL"
            );
        }
        assert_eq!(
            std::fs::read(&wal_path).expect("wal"),
            wal_bytes,
            "the read-only open must not modify the WAL (byte-identical)"
        );

        // The same record is applied by a writable open.
        {
            let engine = StorageEngine::open_with_config(path, Some(config)).expect("reopen");
            assert!(
                engine.get(id).expect("get").is_some(),
                "a writable open replays the durable record"
            );
        }
    }
}
