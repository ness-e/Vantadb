//! Neutral index-port leaf (F3X): breaks the `storage ↔ index` module cycle.
//!
//! Consumers depend DOWNWARD on this leaf (`std` + external crates + `crate::node`
//! + `crate::error` only — same profile as `search_profile.rs`). The leaf names NO
//!   concrete `storage`/`index` type, so `storage → index_port ← index` edges cannot cycle.
//!
//! `pub` (not `pub(crate)`) is load-bearing: `dyn IndexPort` still appears in
//! `pub` signatures (`storage::archive::{traverse_graph, reindex_nodes, …}`)
//! and external targets cannot name `pub(crate)` traits. Note (FIND-655) that
//! `pub` visibility of the trait does NOT hand out the live index anymore:
//! `StorageEngine::hnsw` is `pub(crate)` and `vec_index()` returns the
//! read-only `IndexReader` facade, so external code cannot obtain a `dyn
//! IndexPort` that points at the engine's index.
//! New surface is additive; breaking `pub` signature changes are covered by ADR-042.
//! Plain-data index types (`IndexType`, `FreshHnswReport`) live here so both sides
//! name the leaf instead of each other (re-exported at their old paths for compat).

use std::borrow::Cow;
use std::path::{Path, PathBuf};
#[cfg(feature = "encryption")]
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::node::{DiskNodeHeader, DistanceMetric, FilterBitset, VectorRepresentations};

/// Sealed-trait machinery (H3 review): implementors live in OTHER modules
/// (`port_impl`, `vfile`), so a fully-private seal module is unusable here
/// (impls couldn't name it; `pub(crate)` bounds trip `private_bounds` under
/// `-D warnings`). `#[doc(hidden)] pub` is the workable seal: external crates
/// can call the traits but cannot implement them without naming hidden
/// internals (explicitly unsupported).
#[doc(hidden)]
pub mod sealed {
    /// Marker supertrait: implement only inside this crate.
    pub trait Sealed {}
}

/// Supported vector index types.
///
/// Moved from `crate::index` (F3X): plain data (std + serde only), re-exported at
/// the old path for compat. The port needs it for `search_with_method` routing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndexType {
    /// Hierarchical Navigable Small World graph index (default).
    #[default]
    Hnsw,
    /// Inverted File index with flat (brute-force) encoding.
    Ivf,
    /// Brute-force flat scan — O(n) on every search.
    Flat,
    /// DiskANN-style Vamana graph (in-memory, no disk I/O).
    DiskAnn,
    /// SCANN-style scalar quantization (SQ8) with re-ranking.
    Scann,
}

/// Report from a single FreshHNSW repair pass.
///
/// Moved from `crate::index::graph::types` (F3X): plain data (std only),
/// re-exported at the old paths for compat. FreshHNSW scans all nodes in the
/// HNSW graph and removes neighbor links that point to node IDs no longer
/// present in the index ("orphan links" left behind by delete operations).
#[derive(Debug, Clone, Copy, Default)]
pub struct FreshHnswReport {
    /// Number of HNSW nodes scanned.
    pub scanned_nodes: u64,
    /// Total number of layers (across all nodes) checked.
    pub total_layers: u64,
    /// Number of orphan neighbor links removed.
    pub repaired_links: u64,
    /// Duration of the repair pass in milliseconds.
    pub duration_ms: u64,
    /// Whether the pass completed successfully.
    pub success: bool,
}

/// Read-only view of the vector store that search needs (B1 + firmas FQ H1).
pub trait VectorStoreRef: Send + Sync {
    /// Read a node header at `offset` (`None` = out of range / corrupt).
    fn read_header(&self, offset: u64) -> Option<DiskNodeHeader>;
    /// Whether this store keeps its segment **encrypted** (ADR-0057).
    ///
    /// Search uses it to skip the `madvise` prefetch hint: in an encrypted
    /// segment `DiskNodeHeader::vector_offset` is an **in-blob** offset
    /// (`ENCRYPTED_PAYLOAD_OFFSET`, 64), not a file address, so the hint would
    /// prefetch the cleartext file header instead of the payload — useless, and
    /// it costs the header read (FIND-509). Default `false` keeps every
    /// unencrypted implementor unchanged.
    fn is_encrypted(&self) -> bool {
        false
    }
    /// Whole backing mapping (search rescans it for disk-resident vectors).
    fn mmap_bytes(&self) -> &[u8];
    /// The **FULL** vector payload of the node at `offset`, as `f32`s.
    ///
    /// A plaintext store answers with a **borrowed** view of the mapping
    /// (zero-copy). An encrypted store materialises the payload instead: the
    /// ciphertext is not a `&[f32]`, so the zero-copy tier is forfeited
    /// there (ADR-0057 §5.2).
    ///
    /// `None` = the node has no readable FULL vector at that offset.
    fn read_full_vector(&self, offset: u64, header: &DiskNodeHeader) -> Option<Cow<'_, [f32]>> {
        let _ = offset;
        full_vector_from_bytes(self.mmap_bytes(), header)
    }

    /// The **FULL** vector payload of the node at `offset`, as a [`NodeVector`]
    /// the caller **owns**.
    ///
    /// Same contract as [`Self::read_full_vector`], one difference: the words
    /// come with their owner, so a store whose vector is *not* borrowed from a
    /// mapping (an encrypted one: the payload lives in a decrypted buffer) can
    /// hand over the **refcount** of that buffer instead of copying it.
    ///
    /// `read_full_vector` stays in place — it is the zero-copy path for a
    /// plaintext store and the default here delegates to it, so every existing
    /// implementor keeps working unchanged. Prefer this method when the store
    /// may be encrypted: it is the one that does not `memcpy` (FIND-598).
    fn read_full_vector_shared(
        &self,
        offset: u64,
        header: &DiskNodeHeader,
    ) -> Option<NodeVector<'_>> {
        self.read_full_vector(offset, header)
            .map(NodeVector::from_cow)
    }
}

/// The words of a node's FULL vector, with an owner behind them.
///
/// A plaintext store answers with a borrow of the mapping; an encrypted store
/// cannot — its words live in a decrypted buffer that a bounded LRU may evict,
/// so a `&[f32]` tied to `&self` is not expressible. The only legal answer used
/// to be a `Vec`: one `memcpy` of the payload **per read**, 9 % of the encrypted
/// p99 (FIND-598). This type carries the refcount of the buffer instead, so the
/// copy disappears and the words stay valid as long as the caller holds them.
///
/// The variants are private: callers only need a `&[f32]`, while the owning
/// variant names `AlignedBlob` (crate-internal). `Deref` keeps every
/// `&node_vector` usable wherever a `&[f32]` was.
pub struct NodeVector<'a> {
    inner: NodeVectorInner<'a>,
}

enum NodeVectorInner<'a> {
    /// Zero-copy view of a plaintext mapping.
    Borrowed(&'a [f32]),
    /// Materialised words (an implementor that cannot do better).
    Owned(Vec<f32>),
    /// Words inside a decrypted, 8-byte-aligned buffer held by the store.
    #[cfg(feature = "encryption")]
    Leased {
        /// The decrypted node buffer — the refcount is the owner.
        blob: Arc<AlignedBlob>,
        /// Byte offset of the payload inside `blob`.
        start: usize,
        /// Word count of the payload.
        words: usize,
    },
}

impl<'a> NodeVector<'a> {
    /// Wrap a `Cow` answer of the legacy method (its `Owned` half is a copy the
    /// implementor already made).
    pub(crate) fn from_cow(cow: Cow<'a, [f32]>) -> Self {
        let inner = match cow {
            Cow::Borrowed(words) => NodeVectorInner::Borrowed(words),
            Cow::Owned(words) => NodeVectorInner::Owned(words),
        };
        Self { inner }
    }

    /// Lease `words` words of `blob`, starting at byte `start`.
    ///
    /// `None` when the range is not inside the buffer — the caller's header
    /// disagrees with the blob it decrypted.
    #[cfg(feature = "encryption")]
    pub(crate) fn from_lease(blob: Arc<AlignedBlob>, start: usize, words: usize) -> Option<Self> {
        // Reject the range here so `as_slice` never has to: the words are
        // validated once, at the boundary.
        let _ = blob.words(start, words)?;
        Some(Self {
            inner: NodeVectorInner::Leased { blob, start, words },
        })
    }

    /// The words.
    pub fn as_slice(&self) -> &[f32] {
        match &self.inner {
            NodeVectorInner::Borrowed(words) => words,
            NodeVectorInner::Owned(words) => words,
            #[cfg(feature = "encryption")]
            NodeVectorInner::Leased { blob, start, words } => blob
                .words(*start, *words)
                // Unreachable: `from_lease` validated this exact `(start, words)`
                // pair against this blob, and the blob never changes afterwards.
                // Falling back to the empty slice keeps a hot read path free of
                // a panic site either way.
                .unwrap_or_default(),
        }
    }
}

impl std::ops::Deref for NodeVector<'_> {
    type Target = [f32];

    fn deref(&self) -> &[f32] {
        self.as_slice()
    }
}

/// A byte buffer whose base pointer is guaranteed to be **8-byte aligned**.
///
/// The engine reads `f32`/`u64` payloads out of the node bytes with
/// `align_to`, which needs an aligned base: 8 bytes for the `u64` (BINARY)
/// payloads, 4 for the `f32` (FULL) ones. A `Vec<u8>` is only 1-byte
/// aligned, so the blob lives in a `Vec<u64>` (whose alignment is 8) and is
/// viewed as bytes.
///
/// Lives in this leaf (it used to live in `storage::vfile`) because
/// [`NodeVector`] names it and storage and index must both be able to: the
/// leaf is the only module both sides may depend on. The `Zeroize`/`Drop`
/// wipe stays in `storage::vfile` — it is an encryption concern, not a
/// layout one.
#[cfg(feature = "encryption")]
pub(crate) struct AlignedBlob {
    words: Vec<u64>,
    len: usize,
}

#[cfg(feature = "encryption")]
impl std::fmt::Debug for AlignedBlob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AlignedBlob")
            .field("len", &self.len)
            .finish()
    }
}

#[cfg(feature = "encryption")]
impl AlignedBlob {
    /// Copy `bytes` into an 8-byte aligned buffer.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Self {
        let words = vec![0u64; bytes.len().div_ceil(8)];
        let mut blob = Self {
            words,
            len: bytes.len(),
        };
        blob.as_mut_slice().copy_from_slice(bytes);
        blob
    }

    /// The bytes of the blob.
    pub(crate) fn as_slice(&self) -> &[u8] {
        // SAFETY: `align_to` is a transmute of the middle slice's elements.
        // `u8` has no invalid bit patterns and its alignment (1) is weaker
        // than the source's (8), so the prefix and the suffix are empty and
        // the byte view covers the whole buffer.
        let (_, bytes, _) = unsafe { self.words.align_to::<u8>() };
        &bytes[..self.len]
    }

    /// The length of the blob in bytes.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// `count` `f32` words of the blob, starting at byte `start`.
    ///
    /// `None` = the range does not fit the blob exactly.
    pub(crate) fn words(&self, start: usize, count: usize) -> Option<&[f32]> {
        let end = start.checked_add(count.checked_mul(4)?)?;
        let bytes = self.as_slice().get(start..end)?;
        // SAFETY: `align_to` is a transmute of the middle slice's elements and
        // every bit pattern is a valid `f32`. The base of the blob is 8-byte
        // aligned (it lives in a `Vec<u64>`) and callers pass a `start` that is
        // a multiple of 4 (`ENCRYPTED_PAYLOAD_OFFSET` = 64), so the slice is
        // 4-byte aligned and the prefix and suffix of `align_to` are empty —
        // the `words.len() != count` guard below turns any violated
        // assumption into `None` instead of a misaligned read.
        let (_, words, _) = unsafe { bytes.align_to::<f32>() };
        if words.len() != count {
            return None;
        }
        Some(words)
    }

    /// The bytes of the blob, mutably.
    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: same as `as_slice`, on the mutable variant: `u8` has no
        // invalid bit patterns and the prefix/suffix are empty.
        let (_, bytes, _) = unsafe { self.words.align_to_mut::<u8>() };
        &mut bytes[..self.len]
    }

    /// The whole backing buffer, padding included (test-only).
    ///
    /// The zeroize test asserts that the wipe covers the *padding* of the last
    /// word too — `as_slice` stops at `len` and would not see those bytes.
    #[cfg(test)]
    pub(crate) fn words_raw(&self) -> &[u64] {
        &self.words
    }
}

/// The FULL vector payload of a node, read out of a plaintext mapping.
///
/// The payload lives at `header.vector_offset` and holds `vector_len` `f32`
/// words. The mapping base is page-aligned and `vector_offset` is 4-byte
/// aligned (the central guard of `File::read_header`), so the words can be
/// viewed in place — zero-copy.
pub fn full_vector_from_bytes<'a>(
    bytes: &'a [u8],
    header: &DiskNodeHeader,
) -> Option<Cow<'a, [f32]>> {
    const _: () = assert!(
        cfg!(target_endian = "little"),
        "VantaDB vector layout requires little-endian architecture"
    );
    let kind = header.flags & crate::node::NodeFlags::VECTOR_KIND_MASK;
    let is_full = kind
        == (crate::node::NodeFlags::VECTOR_KIND_FULL << crate::node::NodeFlags::VECTOR_KIND_SHIFT)
        || (kind == 0 && header.vector_len > 0);
    if !is_full {
        return None;
    }
    let start = header.vector_offset as usize;
    let end = start.checked_add((header.vector_len as usize).checked_mul(4)?)?;
    let slice = bytes.get(start..end)?;
    // SAFETY: `align_to` is a transmute of the middle slice's elements. Every
    // bit pattern is a valid `f32`, and the middle slice is by construction
    // 4-byte aligned (the mapping base is page-aligned and `vector_offset` is
    // 4-byte aligned — the central guard of `File::read_header`).
    let (_, words, _) = unsafe { slice.align_to::<f32>() };
    if words.len() != header.vector_len as usize {
        return None;
    }
    Some(Cow::Borrowed(words))
}

/// Scoped access to a [`VectorStoreRef`], allowing HNSW search to acquire
/// the store's read guard per candidate batch instead of holding it for the
/// entire graph traversal (FIND-1179).
///
/// Implementors MUST NOT hold any `DashMap` / graph shard guard when calling
/// [`Self::with_store`] — writers acquire `vstore.write()` before mutating the
/// graph, so acquiring `vstore.read()` under a graph lock risks AB-BA deadlock.
pub trait VectorStoreAccess: Send + Sync {
    /// Invoke `f` with a shared reference to the underlying vector store.
    fn with_store(&self, f: &mut dyn FnMut(&dyn VectorStoreRef));
}

/// Zero-overhead adapter wrapping an already-borrowed [`VectorStoreRef`] as a
/// [`VectorStoreAccess`] so legacy callers share the single search engine.
pub(crate) struct DirectVectorStore<'a>(pub(crate) &'a dyn VectorStoreRef);

impl VectorStoreAccess for DirectVectorStore<'_> {
    #[inline]
    fn with_store(&self, f: &mut dyn FnMut(&dyn VectorStoreRef)) {
        f(self.0);
    }
}

/// Mmap role behind which the `storage::vfile` calls in `graph/types.rs` hide (B2/B3).
pub trait MmapBackend: sealed::Sealed + Send + Sync {
    /// Whether the backend is file-mapped (vs in-memory).
    fn is_mmap(&self) -> bool;
    /// Path of the mapped file, if any.
    fn mmap_path(&self) -> Option<&Path>;
    /// Resident mmap bytes, if measurable.
    fn mmap_resident_bytes(&self) -> Option<u64>;
    /// Flush live state into the mapping (no-op when nothing is mapped).
    fn sync_to_mmap(&mut self) -> std::io::Result<()>;
}

/// Port the engine consumes and the index implements (A1–A4 + H4 surface).
/// Idempotent on rebuild; atomic where the backend supports it (documented per impl).
/// Errors: ONLY `crate::error::Error` — no `panic`/`Option`/ad-hoc strings at the boundary.
///
/// Every method is object-safe (`&self`/`&mut self` receivers, no `Self` in
/// argument/return position except `Sized`-bound statics) so `dyn IndexPort`
/// works as the cycle-breaking handle. Creation goes through the `port_impl`
/// factories (a `dyn` handle cannot call `Sized`-bound statics).
pub trait IndexPort: MmapBackend + sealed::Sealed + Send + Sync {
    /// Open an existing index file (factory-called; `None` file → `NotFound` io error).
    fn open_index(path: &Path, use_mmap: bool) -> Result<Self, Error>
    where
        Self: Sized;
    /// Deserialize from bytes, attaching an (initially lazy) mmap backend when
    /// `mmap_path` is `Some` (factory-called).
    fn rebuild_from_bytes(data: &[u8], mmap_path: Option<PathBuf>) -> Result<Self, Error>
    where
        Self: Sized;
    /// Dyn-compatible copy with the same backend kind (replaces `fresh_index_like`).
    fn fresh_box(&self, index_path: PathBuf) -> Result<Box<dyn IndexPort>, Error>;
    /// Stream-persist to `path` (used by the non-mmap save path).
    fn persist_to_file(&self, path: &Path) -> std::io::Result<()>;
    /// Atomically persist to `path` with a live mmap backend and return the
    /// re-mapped index (moved `save_vector_index` dance; RCU-friendly: no `&mut`).
    fn persist_mmap(&self, path: &Path) -> Result<Box<dyn IndexPort>, Error>;
    /// HNSW search entry point (also serves benches/SDK through the `dyn` handle).
    fn search_nearest(
        &self,
        query_vec: &[f32],
        q_1bit: Option<&[u64]>,
        q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn VectorStoreRef>,
    ) -> Vec<(u128, f32)>;
    /// HNSW search accepting a scoped [`VectorStoreAccess`] so the read guard
    /// is acquired per candidate batch instead of for the whole search (FIND-1179).
    ///
    /// Note: this default fallback holds `with_store` for the full `search`
    /// call. `IndexPort` is `Sealed` and `CPIndex` overrides it with per-batch
    /// locking; any future implementor should override this method too.
    #[allow(clippy::too_many_arguments)]
    fn search_nearest_with_access(
        &self,
        query_vec: &[f32],
        q_1bit: Option<&[u64]>,
        q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn VectorStoreAccess>,
        distance_metric: DistanceMetric,
    ) -> Vec<(u128, f32)> {
        let mut out = Vec::new();
        if let Some(access) = vector_store {
            access.with_store(&mut |vs| {
                out = self.search(query_vec, query_mask, top_k, Some(vs), distance_metric);
            });
        } else {
            out = self.search(query_vec, query_mask, top_k, None, distance_metric);
        }
        let _ = (q_1bit, q_3bit);
        out
    }
    /// Backend-routed search (Flat / IVF / HNSW / SCANN).
    fn search_with_method(
        &self,
        method: IndexType,
        query_vec: &[f32],
        query_mask: &FilterBitset,
        top_k: usize,
        metric: DistanceMetric,
    ) -> Result<Vec<(u128, f32)>, Error>;
    /// Pluggable-backend search (mirrors `VecIndex::search`; the `dyn`-compatible
    /// spelling so `vec_index()` callers keep working through the port).
    fn search(
        &self,
        query_vec: &[f32],
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn VectorStoreRef>,
        distance_metric: DistanceMetric,
    ) -> Vec<(u128, f32)>;
    /// Scan all nodes and remove orphan neighbor links.
    fn repair_orphan_links(&self) -> FreshHnswReport;
    /// Storage offset of a node, if present.
    fn storage_offset_of(&self, id: u128) -> Option<u64>;
    /// Cloned vector payload of a node (rare legacy-rescue path only — not hot).
    fn stored_vector(&self, id: u128) -> Option<VectorRepresentations>;
    /// Single-lookup entry view as `(storage_offset, cloned vector)` for legacy
    /// rescue paths that need both fields from the same instant.
    fn node_view(&self, id: u128) -> Option<(u64, VectorRepresentations)>;
    /// Whether the node's vector is SQ8-quantized (`None` = absent; mirrors the
    /// `collect_actions` predicate shape exactly).
    fn is_sq8_vector(&self, id: u128) -> Option<bool>;
    /// Presence probe.
    fn contains_node(&self, id: u128) -> bool;
    /// Dimension of the vectors held by the index (`None` = the index holds
    /// no vector yet).
    ///
    /// FIND-411 (R4): the **canonical** rule for the vector dimension of a
    /// base — the dimension of the vectors the index actually holds. It is
    /// deliberately independent of the entry point (a quantized entry point
    /// carries no `f32` slice) and it is the single source of truth for
    /// every consumer (SDK, MCP, server).
    fn vector_dimension(&self) -> Option<usize>;
    /// Number of indexed nodes.
    fn node_count(&self) -> usize;
    /// Whether the index has no nodes.
    fn is_empty(&self) -> bool;
    /// Monotonic insert counter (paired decrements happen ONLY in vacuum — legacy pairing preserved).
    fn total_nodes(&self) -> u64;
    /// Decrement the insert counter (vacuum path only — see `total_nodes`).
    fn decrement_total_nodes(&self, by: u64);
    /// Current entry point, if any.
    fn entry_point(&self) -> Option<u128>;
    /// Replace the entry point (Relaxed ordering, as before).
    fn set_entry_point(&self, id: u128);
    /// Replacement entry point after a delete, if any node remains.
    fn find_new_entry_point(&self) -> Option<u128>;
    /// Highest occupied layer (cache-warmer top-layer walk).
    fn max_layer(&self) -> usize;
    /// All indexed node IDs (snapshot order; callers hold `insert_lock`, so no live-mutation skew).
    fn all_node_ids(&self) -> Vec<u128>;
    /// Neighbor IDs of a node at `layer` (empty when absent).
    fn layer_neighbors(&self, id: u128, layer: usize) -> Vec<u128>;
    /// Inline per-layer neighbor list of a node (no `neighbor_index` fallback;
    /// mirrors the `neighbor_lists` fast path exactly).
    fn inline_neighbors(&self, id: u128, layer: usize) -> Vec<u128>;
    /// Full scan as `(id, storage_offset, flags)` triples (maintenance/vacuum/stats paths).
    fn scan_entries(&self) -> Vec<(u128, u64, u32)>;
    /// Full integrity validation (test/maintenance topology checks).
    fn validate_index(&self) -> Result<(), Vec<String>>;
    /// Number of layers occupied by a node (0 when absent).
    fn node_layers(&self, id: u128) -> usize;
    /// Estimated heap usage in bytes.
    fn estimate_memory_bytes(&self) -> usize;
    /// Random level draw for inserts (same distribution as `random_layer_from_config`).
    fn random_level(&self) -> usize;
    /// Deterministic level draws sharing one RNG stream (seed, n draws) —
    /// replicates the pre-split single-`StdRng` loop exactly (bulk rebuilds).
    fn bulk_levels_seeded(&self, seed: u64, n: usize) -> Vec<usize>;
    /// Configured flat-scan threshold (routing reads).
    fn flat_threshold(&self) -> Option<usize>;
    /// Set the flat-scan threshold (init path only).
    fn set_flat_threshold(&mut self, threshold: Option<usize>);
    /// Configured distance metric (routing reads).
    fn distance_metric(&self) -> DistanceMetric;
    /// Configured backend kind (routing reads).
    fn index_kind(&self) -> IndexType;
    /// Overwrite an entry's storage offset, `false` when absent.
    fn set_storage_offset(&self, id: u128, offset: u64) -> bool;
    /// Remove a node, `false` when absent (does NOT touch `total_nodes` — legacy pairing).
    fn remove_node(&self, id: u128) -> bool;
    /// Insert or replace a node entry.
    fn add_node(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
    ) -> Result<(), Error>;
    /// Insert or replace a node entry at an explicit level.
    fn add_node_with_level(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
        level: usize,
    ) -> Result<(), Error>;
}
