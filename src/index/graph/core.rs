//! CPIndex: HNSW core graph (construct, insert, neighbors, maintenance).
//! Split from graph.rs (FIND-48) — re-exported via graph/mod.rs.

use super::types::*;
use crate::index::distance::f32_l2_norm;
use crate::index::distance::*;
use ahash::RandomState;
use dashmap::DashMap;
use portable_atomic::AtomicU128;
use rand::{Rng, SeedableRng};
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Atomically published lazy IVF snapshot (FIND-1046): index and the node
/// count it was built over travel in a single `Arc`, so they can never
/// desynchronize the way a separate `built_at` atomic could. `index: None`
/// = never built.
pub(crate) struct IvfSnapshot {
    pub(crate) index: Option<crate::index::ivf::IvfIndex>,
    pub(crate) built_at_node_count: usize,
}

impl IvfSnapshot {
    pub(crate) fn empty() -> Self {
        Self {
            index: None,
            built_at_node_count: 0,
        }
    }
}

/// Atomically published lazy SCANN snapshot (FIND-1046); same single-`Arc`
/// publication rule as [`IvfSnapshot`].
pub(crate) struct ScannSnapshot {
    pub(crate) index: Option<crate::index::scann::ScannIndex>,
    pub(crate) built_at_node_count: usize,
}

impl ScannSnapshot {
    pub(crate) fn empty() -> Self {
        Self {
            index: None,
            built_at_node_count: 0,
        }
    }
}

pub struct CPIndex {
    pub nodes: DashMap<u128, HnswNode>,
    pub max_layer: AtomicUsize,
    pub entry_point: AtomicU128,
    pub backend: IndexBackend,
    pub config: HnswConfig,
    pub total_nodes: AtomicU64,
    /// RNG for HNSW level assignment (`random_layer`).
    ///
    /// # Contention note (REV-012)
    /// Parking lot Mutex is fast (no syscall uncontested), hold time ≈2-5µs
    /// (one `random_range` call). Micro-batching (HNSW_BATCH_SIZE=64) means
    /// 64 acquisitions per batch → ~128-320µs serialized insert_lock time.
    ///
    /// DashMap sharding (`nodes`) is adequate — default shard count is
    /// `num_cpus * 4`, so concurrent inserts to different shards see no
    /// contention. `search_layer` only holds shard read locks briefly.
    ///
    /// ponytail: Not a measured bottleneck. If profiling later shows this
    /// as hot, switch to `thread_local! { static RNG: RefCell<SmallRng> }`
    /// seeded from `seed_from_u64(42 ^ thread_id)` — eliminates the Mutex
    /// entirely (~20 line change, no correctness impact on HNSW topology
    /// since layer assignment is idempotent across runs).
    pub(crate) rng: parking_lot::Mutex<rand::rngs::StdRng>,
    /// Lazy-built IVF index, published as an atomic snapshot (FIND-1046).
    /// `None` until first search with `config.index_type == IndexType::Ivf`.
    /// Fresh readers load the `Arc` lock-free; only a stale snapshot
    /// (node count diverged since the build, AUDREP-09) takes
    /// `ivf_rebuild_lock`.
    pub(crate) ivf_index: arc_swap::ArcSwap<IvfSnapshot>,
    /// Serializes IVF rebuilds only — never held by a fresh reader.
    pub(crate) ivf_rebuild_lock: parking_lot::Mutex<()>,
    /// Lazy-built SCANN (SQ8) index as an atomic snapshot (FIND-1046);
    /// same freshness rule as `ivf_index`.
    pub(crate) scann_index: arc_swap::ArcSwap<ScannSnapshot>,
    /// Serializes SCANN rebuilds only — never held by a fresh reader.
    pub(crate) scann_rebuild_lock: parking_lot::Mutex<()>,
    /// Flat, lock-friendly neighbor list index.
    /// `pub(crate)` because `HnswNeighborIndex` is only `pub(crate)`.
    pub(crate) neighbor_index: crate::index::neighbor_index::HnswNeighborIndex,
    /// Cached vector dimension of the index (`0` = not established yet).
    ///
    /// FIND-411 (R4): a vector index holds vectors of **one** dimension. The
    /// dimension is established by the first vector written and never changes
    /// (one dimension per base). It is cached here so the write/search path
    /// does not scan the whole node set on every call.
    pub vector_dim: AtomicUsize,
    /// The encryption context of the `hnsw` artefact (ADR-0057 W5).
    ///
    /// Resolved **once** — at the cold start of the image or, for a fresh
    /// index, at the first write — and then kept for the life of the index:
    /// the nonce counter lives in it (ADR-0057 D3). `None` means "no key
    /// resolved": the image stays plaintext, byte-identical to the layout
    /// before this change.
    #[cfg_attr(not(feature = "encryption"), allow(dead_code))]
    pub(crate) crypto: crate::index::serialize::crypto::HnswImageCryptoSlot,
}
#[inline]
pub(crate) fn cached_norms_for_metric(
    metric: DistanceMetric,
    vec_data: &VectorRepresentations,
) -> (f32, f32) {
    if metric == DistanceMetric::Euclidean || metric == DistanceMetric::Cosine {
        vec_data
            .as_f32_slice()
            .map(|s| {
                let norm = f32_l2_norm(s);
                if norm.is_finite() && norm > f32::EPSILON {
                    (1.0 / norm, norm * norm)
                } else {
                    (0.0, 0.0)
                }
            })
            .unwrap_or((0.0, 0.0))
    } else {
        (0.0, 0.0)
    }
}
/// Outcome of [`CPIndex::validate_node`]: what the caller must do next.
enum NodeWrite {
    /// The id already existed and its payload was overwritten in place
    /// (FIND-831). `relink` is true when the vector changed, so the graph
    /// edges selected for the old vector must be re-selected (FIND-1127).
    Overwritten { relink: bool },
    /// An absent id with a `None` vector was stored without graph links.
    StoredWithoutLinks,
    /// An absent id: the HNSW insert path must run.
    NeedsInsert,
}

impl CPIndex {
    fn init(config: HnswConfig, backend: IndexBackend) -> Self {
        Self {
            nodes: Default::default(),
            max_layer: AtomicUsize::new(0),
            entry_point: AtomicU128::new(ENTRY_POINT_NONE),
            backend,
            config,
            total_nodes: AtomicU64::new(0),
            rng: parking_lot::Mutex::new(rand::rngs::StdRng::seed_from_u64(42)),
            ivf_index: arc_swap::ArcSwap::from_pointee(IvfSnapshot::empty()),
            ivf_rebuild_lock: parking_lot::Mutex::new(()),
            scann_index: arc_swap::ArcSwap::from_pointee(ScannSnapshot::empty()),
            scann_rebuild_lock: parking_lot::Mutex::new(()),
            neighbor_index: crate::index::neighbor_index::HnswNeighborIndex::new(),
            vector_dim: AtomicUsize::new(0),
            crypto: Default::default(),
        }
    }

    pub fn new() -> Self {
        Self::init(HnswConfig::default(), IndexBackend::InMemory)
    }

    pub fn new_with_config(config: HnswConfig) -> Self {
        Self::init(config, IndexBackend::InMemory)
    }

    pub fn with_backend(backend: IndexBackend) -> Self {
        Self::init(HnswConfig::default(), backend)
    }

    /// Dimension of the vectors held by the index (`None` = the index holds
    /// no vector yet).
    ///
    /// FIND-411 (R4): this is the **canonical** rule — the dimension of the
    /// vectors the index actually holds. It deliberately does NOT depend on
    /// the entry point: an entry point quantized to SQ8 carries no `f32`
    /// slice, so an entry-point-derived dimension silently resolves to
    /// `None` and disables the dimension validation for the whole base.
    ///
    /// The value is cached: it is established by the first vector written
    /// and never changes (one dimension per base). An index populated
    /// outside the write path (deserialized from disk, rebuilt) derives it
    /// from the node set on the first call.
    pub fn vector_dimension(&self) -> Option<usize> {
        let cached = self.vector_dim.load(Ordering::Relaxed);
        if cached != 0 {
            return Some(cached);
        }
        let derived = self.nodes.iter().find_map(|r| {
            let dim = r.value().vec_data.dimensions();
            (dim > 0).then_some(dim)
        });
        if let Some(dim) = derived {
            self.vector_dim.store(dim, Ordering::Relaxed);
        }
        derived
    }

    /// Record the dimension of a vector written to the index.
    ///
    /// The first vector written establishes the dimension of the base; a
    /// later write of a different dimension is rejected by the SDK before it
    /// reaches the index.
    pub(crate) fn note_vector_dimension(&self, vec_data: &VectorRepresentations) {
        let dim = vec_data.dimensions();
        if dim == 0 {
            return;
        }
        let _ = self
            .vector_dim
            .compare_exchange(0, dim, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub fn estimate_memory_bytes(&self) -> usize {
        let mut total = 0usize;
        for r in self.nodes.iter() {
            let node = r.value();
            match &node.vec_data {
                VectorRepresentations::Full(v) => total += v.len() * std::mem::size_of::<f32>(),
                VectorRepresentations::MmapFull(_) => {}
                VectorRepresentations::Binary(b) => total += b.len() * std::mem::size_of::<u64>(),
                VectorRepresentations::Turbo(t) => total += t.len(),
                VectorRepresentations::SQ8(d, _) => total += d.len() + 4,
                VectorRepresentations::None => {}
            }
            total += std::mem::size_of::<HnswNode>();
        }
        total += self.total_nodes.load(Ordering::Relaxed) as usize * 60;
        // Rough estimate for neighbor index storage (DashMap entries)
        for entry in self.neighbor_index.id_to_meta.iter() {
            let num_layers = *entry.value();
            total += num_layers
                * (std::mem::size_of::<(u128, usize)>() + std::mem::size_of::<NeighborVec>());
        }
        total
    }

    pub(crate) fn random_layer(&self) -> usize {
        let mut rng = self.rng.lock();
        // ERR-018: the previous `random_range(0.0001..1.0)` clamped the
        // geometric tail — with the default ml = 1/ln(32) the max achievable
        // level was floor(-ln(0.0001) * ml) = 2, so no node could ever live
        // above layer 2 and sparse/low-degree graphs lost recall. Sample the
        // full unit interval instead: `-(1-u).ln()` is the standard log
        // transform (identical to -ln(u) over (0,1]) but cannot hit `inf` on
        // an exact-zero draw, so the tail is unbounded and follows the
        // intended geometric distribution P(level >= k) = M^-k.
        let u: f64 = rng.random(); // [0.0, 1.0)
        (-(1.0 - u).ln() * self.config.ml).floor() as usize
    }

    #[inline]
    pub fn get_entry_point(&self) -> Option<u128> {
        let ep = self.entry_point.load(Ordering::Relaxed);
        if ep == ENTRY_POINT_NONE {
            None
        } else {
            Some(ep)
        }
    }

    pub fn find_new_entry_point(&self) -> Option<u128> {
        self.nodes
            .iter()
            .max_by_key(|kv| self.neighbor_index.num_layers(*kv.key()).unwrap_or(0))
            .map(|kv| *kv.key())
    }

    #[inline]
    pub fn set_entry_point(&self, id: u128) {
        self.entry_point.store(id, Ordering::Relaxed);
    }

    /// Remove a node from the graph (ERR-012).
    ///
    /// Calls `neighbor_index.remove_node(id)`, so the deletion is NOT a leak:
    /// the node's outbound lists leave the index and every neighbor's
    /// `inbound` counter is decremented, plus all inbound references to the
    /// deleted id are scrubbed from other nodes' lists. Mirrors the HNSW
    /// removal that `StorageEngine` performs on delete; the engine must call
    /// this (instead of only `nodes.remove`) to keep the neighbor index
    /// consistent.
    pub fn remove_node(&self, id: u128) {
        if self.nodes.remove(&id).is_none() {
            tracing::debug!(node = id, "remove_node: id not found in graph");
        }
        // PERF-23: promote a replacement entry point if we just removed the
        // current one — same logic as `StorageEngine::remove_hnsw_entry`.
        if self.entry_point.load(Ordering::Relaxed) == id {
            let new_ep = self.find_new_entry_point().unwrap_or(ENTRY_POINT_NONE);
            self.entry_point.store(new_ep, Ordering::Relaxed);
        }
        self.neighbor_index.remove_node(id);
        self.forget_vector_dimension_if_empty();
    }

    /// FIND-411 (R4): an index that no longer holds any node has no vector
    /// dimension — a base whose records were all deleted can adopt a new one
    /// (the cached dimension would keep rejecting it).
    pub(crate) fn forget_vector_dimension_if_empty(&self) {
        if self.nodes.is_empty() {
            self.vector_dim.store(0, Ordering::Relaxed);
        }
    }

    #[inline(always)]
    pub(crate) fn fast_similarity(
        &self,
        query_vec: &[f32],
        query_norm: Option<f32>,
        query_inv_norm: Option<f32>,
        node: &HnswNode,
        metric: DistanceMetric,
    ) -> f32 {
        // FIND-411 — scoring semantics shared by the three index paths
        // (flat scan, HNSW over the vector store, HNSW over the inline
        // vector data): a candidate whose dimension differs from the query
        // scores `NaN` in every path, so a malformed vector can never
        // outrank a valid one and the three paths always agree.
        //
        // Euclidean uses the cached-norms identity
        // `‖a‖² + ‖b‖² - 2·dot(a,b)` instead of the per-element difference
        // — algebraically the same squared distance (up to FP rounding),
        // and `euclidean_distance_sq_with_norms` returns `NaN` for a
        // dimension mismatch instead of the bogus `-(‖q‖² + ‖n‖²)`.
        match metric {
            DistanceMetric::Cosine => {
                if let Some(q_inv_norm) = query_inv_norm {
                    let node_inv_norm = node.inv_cached_norm;
                    if node_inv_norm > f32::EPSILON {
                        if let Some(node_slice) = node.vec_data.as_f32_slice() {
                            return cosine_sim_cached_norms(
                                query_vec,
                                q_inv_norm,
                                node_slice,
                                node_inv_norm,
                            );
                        }
                    }
                }
                calculate_similarity(query_vec, query_norm, None, None, &node.vec_data, metric)
            }
            DistanceMetric::Euclidean => {
                if let Some(node_slice) = node.vec_data.as_f32_slice() {
                    if node.norm_sq > f32::EPSILON {
                        if let Some(qn) = query_norm {
                            let query_norm_sq = qn * qn;
                            return -euclidean_distance_sq_with_norms(
                                query_vec,
                                query_norm_sq,
                                node_slice,
                                node.norm_sq,
                            );
                        }
                    }
                    -euclidean_distance_squared_f32(query_vec, node_slice)
                } else {
                    calculate_similarity(query_vec, query_norm, None, None, &node.vec_data, metric)
                }
            }
            // Sparse vectors are searched via a dedicated brute-force path (see
            // Embedded::sparse_memory_search), never through the dense HNSW.
            DistanceMetric::SparseDot => 0.0,
        }
    }

    fn validate_node(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: &VectorRepresentations,
        storage_offset: u64,
    ) -> NodeWrite {
        // FIND-411 (R4): the first vector written establishes the dimension
        // of the base — the index is the authority for it.
        self.note_vector_dimension(vec_data);
        if let Some(mut node) = self.nodes.get_mut(&id) {
            // FIND-1127: an update keeps the payload in place (FIND-831), so
            // the graph edges must be re-selected when the vector moved the
            // node. Compare the graph view: a fast zero-copy path for f32
            // payloads, and the decoded view otherwise (SQ8 joins the graph
            // through `to_f32`; Binary/Turbo decode to `None` and never do).
            let relink = match (node.vec_data.as_f32_slice(), vec_data.as_f32_slice()) {
                (Some(old), Some(new)) => old != new,
                _ => node.vec_data.to_f32() != vec_data.to_f32(),
            };
            node.bitset = bitset;
            node.vec_data = vec_data.clone();
            node.storage_offset = storage_offset;
            (node.inv_cached_norm, node.norm_sq) = self.compute_cached_norms(&node.vec_data);
            return NodeWrite::Overwritten { relink };
        }

        if vec_data.is_none() {
            self.neighbor_index.allocate(id, 1);
            self.nodes.insert(
                id,
                HnswNode {
                    id,
                    bitset,
                    vec_data: vec_data.clone(),
                    storage_offset,
                    inv_cached_norm: 0.0,
                    norm_sq: 0.0,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
            self.total_nodes.fetch_add(1, Ordering::Relaxed);
            return NodeWrite::StoredWithoutLinks;
        }

        NodeWrite::NeedsInsert
    }

    /// Add or update a node.
    ///
    /// An existing id is updated **in place** (FIND-831: the entry never
    /// leaves the index, so a txn rollback restores the KV bytes with the
    /// entry still present) and, when its vector changed, re-connected to
    /// the graph by [`Self::relink_node`] (FIND-1127).
    #[tracing::instrument(skip(self, vec_data), level = "debug")]
    pub fn add(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
    ) -> Result<(), crate::error::Error> {
        match self.validate_node(id, bitset.clone(), &vec_data, storage_offset) {
            NodeWrite::Overwritten { relink } => {
                if relink {
                    self.relink_node(id);
                }
                Ok(())
            }
            NodeWrite::StoredWithoutLinks => Ok(()),
            NodeWrite::NeedsInsert => self.insert_hnsw(id, bitset, vec_data, storage_offset),
        }
    }

    /// Add a node with a pre-computed HNSW layer level (avoids `random_layer()`).
    /// Used for parallel rebuild where each thread computes its own levels
    /// to avoid contention on the shared RNG mutex.
    ///
    /// An existing id is updated in place and re-linked exactly like
    /// [`Self::add`]; the given `level` is ignored for it (the node keeps the
    /// level it was inserted with).
    pub fn add_with_level(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
        level: usize,
    ) -> Result<(), crate::error::Error> {
        match self.validate_node(id, bitset.clone(), &vec_data, storage_offset) {
            NodeWrite::Overwritten { relink } => {
                if relink {
                    self.relink_node(id);
                }
                Ok(())
            }
            NodeWrite::StoredWithoutLinks => Ok(()),
            NodeWrite::NeedsInsert => {
                self.insert_hnsw_with_level(id, bitset, vec_data, storage_offset, level)
            }
        }
    }

    #[inline]
    pub(crate) fn compute_cached_norms(&self, vec_data: &VectorRepresentations) -> (f32, f32) {
        cached_norms_for_metric(self.config.distance_metric, vec_data)
    }

    fn insert_hnsw(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
    ) -> Result<(), crate::error::Error> {
        self.note_vector_dimension(&vec_data);
        let level = self.random_layer();
        let ef_cons = self.config.ef_construction;

        let (inv_cached_norm, norm_sq) = self.compute_cached_norms(&vec_data);

        let query_f32 = match vec_data.to_f32() {
            Some(v) => v,
            // Binary (and any other non-F32-indexable, non-None) vectors must
            // remain retrievable by get() (insert→get contract) even though
            // they are not part of the similarity graph. Mirror the
            // vec_data.is_none() branch of validate_node: allocate, insert the
            // HnswNode with empty neighbor lists, count it — but do not touch
            // the entry point or any HNSW layers. `vec_data` can only reach
            // here when validate_node returned false (i.e. non-None), the
            // is_none() guard is defensive only.
            None => {
                if !vec_data.is_none() {
                    self.neighbor_index.allocate(id, 1);
                    self.nodes.insert(
                        id,
                        HnswNode {
                            id,
                            bitset,
                            vec_data,
                            storage_offset,
                            inv_cached_norm,
                            norm_sq,
                            flags: 0,
                            neighbor_lists: Vec::new(),
                        },
                    );
                    self.total_nodes.fetch_add(1, Ordering::Relaxed);
                }
                return Ok(());
            }
        };

        // AUDREP-27: reject zero-norm vectors up-front, before any graph
        // mutation. Cosine similarity is undefined for a zero vector; the old
        // code inserted the node and then silently removed it, leaving the
        // caller believing the insert succeeded (and occasionally leaking an
        // entry point / neighbour allocation). Fail loudly instead.
        if self.config.distance_metric == DistanceMetric::Cosine {
            let norm = f32_l2_norm(&query_f32);
            if !norm.is_finite() || norm < f32::EPSILON {
                return Err(crate::error::Error::InvalidInput(format!(
                    "cannot index node {id}: zero-norm vector is undefined under \
                     cosine similarity"
                )));
            }
        }

        self.neighbor_index.allocate(id, level + 1);
        let empty_layers = vec![NeighborVec::new(); level + 1];

        let node = HnswNode {
            id,
            bitset,
            vec_data,
            storage_offset,
            inv_cached_norm,
            norm_sq,
            flags: 0,
            neighbor_lists: empty_layers,
        };

        let ep = match self.get_entry_point() {
            None => {
                self.set_entry_point(id);
                self.max_layer.store(level, Ordering::Release);
                self.nodes.insert(id, node);
                self.total_nodes.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            Some(entry) => entry,
        };

        self.nodes.insert(id, node);
        self.total_nodes.fetch_add(1, Ordering::Relaxed);

        let (query_norm, query_inv_norm) = match self.config.distance_metric {
            DistanceMetric::Cosine => {
                // Zero-norm was rejected up-front (AUDREP-27).
                let norm = f32_l2_norm(&query_f32);
                (Some(norm), Some(1.0 / norm))
            }
            DistanceMetric::Euclidean => {
                let norm = f32_l2_norm(&query_f32);
                (Some(norm), None)
            }
            // SparseDot has its own brute-force search path; unused here.
            DistanceMetric::SparseDot => (None, None),
        };

        let mut curr_entry_points = vec![ep];
        let mut visited: std::collections::HashSet<u128, RandomState> =
            std::collections::HashSet::with_capacity_and_hasher(
                ef_cons.saturating_mul(3),
                RandomState::new(),
            );
        let top_layer = self.max_layer.load(Ordering::Acquire);

        for layer in (level + 1..=top_layer).rev() {
            visited.clear();
            let mut w = self.search_layer_insert(
                &query_f32,
                query_norm,
                query_inv_norm,
                &curr_entry_points,
                1,
                layer,
                self.config.distance_metric,
                &mut visited,
            );
            if let Some(NodeSimMin(_, best_id)) = w.pop() {
                curr_entry_points = vec![best_id];
            }
        }

        let start_layer = std::cmp::min(level, top_layer);
        for layer in (0..=start_layer).rev() {
            visited.clear();
            let w = self.search_layer_insert(
                &query_f32,
                query_norm,
                query_inv_norm,
                &curr_entry_points,
                ef_cons,
                layer,
                self.config.distance_metric,
                &mut visited,
            );

            let m_max = if layer == 0 {
                self.config.m_max0
            } else {
                self.config.m
            };

            curr_entry_points = w.iter().map(|ns| ns.1).collect();
            let selected_neighbors = self.select_neighbors(w, m_max, |_| false);

            // Connect reverse links first (reads &selected_neighbors by ref),
            // then store the pruned list — avoids cloning for set_neighbors.
            self.connect_layer_neighbors(id, &selected_neighbors, layer, m_max);

            // Populate both neighbor_index and inline cache.
            // Inline cache avoids a 2nd DashMap fallback in search_layer during rebuild.
            let inline_cache = selected_neighbors.clone();
            self.neighbor_index
                .set_neighbors(id, layer, selected_neighbors);
            if let Some(mut node_ref) = self.nodes.get_mut(&id) {
                if node_ref.neighbor_lists.len() > layer {
                    node_ref.neighbor_lists[layer] = inline_cache;
                }
            }
        }

        self.update_metadata(level, id);

        Ok(())
    }

    fn insert_hnsw_with_level(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
        level: usize,
    ) -> Result<(), crate::error::Error> {
        self.note_vector_dimension(&vec_data);
        let ef_cons = self.config.ef_construction;

        let (inv_cached_norm, norm_sq) = self.compute_cached_norms(&vec_data);

        let query_f32 = match vec_data.to_f32() {
            Some(v) => v,
            // Binary (and any other non-F32-indexable, non-None) vectors must
            // remain retrievable by get() (insert→get contract) even though
            // they are not part of the similarity graph. Mirror the
            // vec_data.is_none() branch of validate_node: allocate, insert the
            // HnswNode with empty neighbor lists, count it — but do not touch
            // the entry point or any HNSW layers. `vec_data` can only reach
            // here when validate_node returned false (i.e. non-None), the
            // is_none() guard is defensive only.
            None => {
                if !vec_data.is_none() {
                    self.neighbor_index.allocate(id, 1);
                    self.nodes.insert(
                        id,
                        HnswNode {
                            id,
                            bitset,
                            vec_data,
                            storage_offset,
                            inv_cached_norm,
                            norm_sq,
                            flags: 0,
                            neighbor_lists: Vec::new(),
                        },
                    );
                    self.total_nodes.fetch_add(1, Ordering::Relaxed);
                }
                return Ok(());
            }
        };

        // AUDREP-27: reject zero-norm up-front, before any graph mutation.
        if self.config.distance_metric == DistanceMetric::Cosine {
            let norm = f32_l2_norm(&query_f32);
            if !norm.is_finite() || norm < f32::EPSILON {
                return Err(crate::error::Error::InvalidInput(format!(
                    "cannot index node {id}: zero-norm vector is undefined under \
                     cosine similarity"
                )));
            }
        }

        self.neighbor_index.allocate(id, level + 1);
        let empty_layers = vec![NeighborVec::new(); level + 1];

        let node = HnswNode {
            id,
            bitset,
            vec_data,
            storage_offset,
            inv_cached_norm,
            norm_sq,
            flags: 0,
            neighbor_lists: empty_layers,
        };

        let ep = match self.get_entry_point() {
            None => {
                self.set_entry_point(id);
                self.max_layer.store(level, Ordering::Release);
                self.nodes.insert(id, node);
                self.total_nodes.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            Some(entry) => entry,
        };

        self.nodes.insert(id, node);
        self.total_nodes.fetch_add(1, Ordering::Relaxed);

        let (query_norm, query_inv_norm) = match self.config.distance_metric {
            DistanceMetric::Cosine => {
                // Zero-norm was rejected up-front (AUDREP-27).
                let norm = f32_l2_norm(&query_f32);
                (Some(norm), Some(1.0 / norm))
            }
            DistanceMetric::Euclidean => {
                let norm = f32_l2_norm(&query_f32);
                (Some(norm), None)
            }
            // SparseDot has its own brute-force search path; unused here.
            DistanceMetric::SparseDot => (None, None),
        };

        let mut curr_entry_points = vec![ep];
        let mut visited: std::collections::HashSet<u128, RandomState> =
            std::collections::HashSet::with_capacity_and_hasher(
                ef_cons.saturating_mul(3),
                RandomState::new(),
            );
        let top_layer = self.max_layer.load(Ordering::Acquire);

        for layer in (level + 1..=top_layer).rev() {
            visited.clear();
            let mut w = self.search_layer_insert(
                &query_f32,
                query_norm,
                query_inv_norm,
                &curr_entry_points,
                1,
                layer,
                self.config.distance_metric,
                &mut visited,
            );
            if let Some(NodeSimMin(_, best_id)) = w.pop() {
                curr_entry_points = vec![best_id];
            }
        }

        let start_layer = std::cmp::min(level, top_layer);
        for layer in (0..=start_layer).rev() {
            visited.clear();
            let w = self.search_layer_insert(
                &query_f32,
                query_norm,
                query_inv_norm,
                &curr_entry_points,
                ef_cons,
                layer,
                self.config.distance_metric,
                &mut visited,
            );

            let m_max = if layer == 0 {
                self.config.m_max0
            } else {
                self.config.m
            };

            curr_entry_points = w.iter().map(|ns| ns.1).collect();
            let selected_neighbors = self.select_neighbors(w, m_max, |_| false);

            // Connect reverse links first (reads &selected_neighbors by ref),
            // then store the pruned list — avoids cloning for set_neighbors.
            self.connect_layer_neighbors(id, &selected_neighbors, layer, m_max);

            // Populate both neighbor_index and inline cache.
            let inline_cache = selected_neighbors.clone();
            self.neighbor_index
                .set_neighbors(id, layer, selected_neighbors);
            if let Some(mut node_ref) = self.nodes.get_mut(&id) {
                if node_ref.neighbor_lists.len() > layer {
                    node_ref.neighbor_lists[layer] = inline_cache;
                }
            }
        }

        self.update_metadata(level, id);

        Ok(())
    }

    /// Re-select the graph edges of a node whose vector was just overwritten
    /// in place (FIND-1127).
    ///
    /// The entry must never leave the index (FIND-831: a txn rollback
    /// restores the KV bytes and expects the index entry to still be
    /// there), so the node cannot be removed and re-inserted. Instead this
    /// replays the connection half of an insert on the node's own layers
    /// with the NEW vector: greedy descent from the entry point,
    /// `search_layer_insert`, top-M selection, reverse links, and finally
    /// `set_neighbors` on the node's list. The node is never absent from
    /// `nodes` (a lock-free reader may observe stale edges, never a missing
    /// node) and `total_nodes`, `max_layer`, the entry point and the node's
    /// level stay untouched.
    fn relink_node(&self, id: u128) {
        // Quantized/binary payloads are not part of the similarity graph.
        let query_f32 = match self.nodes.get(&id).and_then(|n| n.vec_data.to_f32()) {
            Some(v) => v,
            None => return,
        };
        let metric = self.config.distance_metric;
        let (query_norm, query_inv_norm) = match metric {
            DistanceMetric::Cosine => {
                let norm = f32_l2_norm(&query_f32);
                // Zero-norm under cosine is undefined: `validate_node` already
                // accepted the overwrite, but connecting it would poison the
                // graph with NaN scores. Leave the node where it was.
                if !norm.is_finite() || norm < f32::EPSILON {
                    return;
                }
                (Some(norm), Some(1.0 / norm))
            }
            DistanceMetric::Euclidean => (Some(f32_l2_norm(&query_f32)), None),
            // SparseDot has its own brute-force search path.
            DistanceMetric::SparseDot => (None, None),
        };
        let Some(ep) = self.get_entry_point() else {
            return;
        };
        let top_layer = self.max_layer.load(Ordering::Acquire);
        let num_layers = self.neighbor_index.num_layers(id).unwrap_or(1);
        let start_layer = std::cmp::min(num_layers.saturating_sub(1), top_layer);
        let ef_cons = self.config.ef_construction;

        let mut curr_entry_points = vec![ep];
        if ep == id {
            // The node being re-linked is the entry point: the only in-graph
            // seeds that are not the node itself are its own neighbours. Its
            // top layer can be EMPTY (insert connects only up to the previous
            // top, then promotes), so do not bail out here: the per-layer loop
            // below re-seeds each layer from that layer's own neighbours.
            curr_entry_points = self
                .neighbor_index
                .get_neighbors(id, start_layer)
                .map(|v| v.to_vec())
                .unwrap_or_default();
            curr_entry_points.retain(|&n| n != id);
        } else {
            for layer in (start_layer + 1..=top_layer).rev() {
                let mut visited: std::collections::HashSet<u128, RandomState> =
                    std::collections::HashSet::with_capacity_and_hasher(
                        ef_cons.saturating_mul(3),
                        RandomState::new(),
                    );
                let mut w = self.search_layer_insert(
                    &query_f32,
                    query_norm,
                    query_inv_norm,
                    &curr_entry_points,
                    1,
                    layer,
                    metric,
                    &mut visited,
                );
                if let Some(NodeSimMin(_, best_id)) = w.pop() {
                    curr_entry_points = vec![best_id];
                }
            }
        }

        let mut visited: std::collections::HashSet<u128, RandomState> =
            std::collections::HashSet::with_capacity_and_hasher(
                ef_cons.saturating_mul(3),
                RandomState::new(),
            );
        for layer in (0..=start_layer).rev() {
            // Seed with the node's previous neighbours at this layer: they
            // live in this layer's graph, so the search stays localised.
            let previous = self
                .neighbor_index
                .get_neighbors(id, layer)
                .unwrap_or_default();
            let mut seeds = curr_entry_points.clone();
            seeds.extend(previous.iter().copied());
            seeds.retain(|&n| n != id);
            seeds.sort_unstable();
            seeds.dedup();
            if seeds.is_empty() {
                continue;
            }

            visited.clear();
            let w: BinaryHeap<NodeSimMin> = self
                .search_layer_insert(
                    &query_f32,
                    query_norm,
                    query_inv_norm,
                    &seeds,
                    ef_cons,
                    layer,
                    metric,
                    &mut visited,
                )
                .into_iter()
                // The node is still in the graph: it is its own nearest
                // candidate and must not become its own neighbour.
                .filter(|ns| ns.1 != id)
                .collect();

            let m_max = if layer == 0 {
                self.config.m_max0
            } else {
                self.config.m
            };

            curr_entry_points = w.iter().map(|ns| ns.1).collect();
            if curr_entry_points.is_empty() {
                continue;
            }
            let mut selected = self.select_neighbors(w, m_max, |_| false);
            self.keep_last_inbound(&previous, &mut selected);
            self.connect_layer_neighbors(id, &selected, layer, m_max);

            let inline_cache = selected.clone();
            self.neighbor_index.set_neighbors(id, layer, selected);
            if let Some(mut node_ref) = self.nodes.get_mut(&id) {
                if node_ref.neighbor_lists.len() > layer {
                    node_ref.neighbor_lists[layer] = inline_cache;
                }
            }
        }
    }

    /// Never drop a node's last remaining incoming link when replacing a list
    /// (INV-024 M-8, the same rule `shrink_neighbors` applies). `previous` is
    /// the list about to be replaced, so `inbound_count(old) <= 1` means the
    /// link `set_neighbors` is about to unlink is `old`'s only one.
    fn keep_last_inbound(&self, previous: &NeighborVec, selected: &mut NeighborVec) {
        for &old in previous {
            // `previous` may name a node deleted through the port-level
            // `remove_node` (which leaves inbound links behind, FIND-1177):
            // never re-add a target that is no longer in the graph.
            if !selected.contains(&old)
                && self.nodes.contains_key(&old)
                && self.neighbor_index.inbound_count(old) <= 1
            {
                selected.push(old);
            }
        }
    }

    fn connect_layer_neighbors(
        &self,
        id: u128,
        selected_neighbors: &NeighborVec,
        layer: usize,
        m_max: usize,
    ) {
        for &neighbor_id in selected_neighbors {
            // Single DashMap access: try-add reverse link + check if shrink needed.
            // Replaces the old 3-access pattern (add_neighbor + len_neighbors + get_neighbors).
            let (_added, maybe_full_list) =
                self.neighbor_index
                    .try_add_and_get_if_full(neighbor_id, layer, id, m_max);

            if let Some(full_list) = maybe_full_list {
                self.shrink_neighbors(neighbor_id, m_max, &full_list, layer);
            }
        }
    }

    #[inline]
    pub(crate) fn shrink_neighbors(
        &self,
        neighbor_id: u128,
        m_max: usize,
        current_neighbors: &[u128],
        layer: usize,
    ) {
        if let Some(pruned) = self.compute_shrunk_neighbors(neighbor_id, m_max, current_neighbors) {
            // Populate both neighbor_index and inline cache.
            let inline_cache = pruned.clone();
            self.neighbor_index
                .set_neighbors(neighbor_id, layer, pruned);
            if let Some(mut node_ref) = self.nodes.get_mut(&neighbor_id) {
                if node_ref.neighbor_lists.len() > layer {
                    node_ref.neighbor_lists[layer] = inline_cache;
                }
            }
        }
    }

    /// ERR-043: select the survivors list for a saturated neighbor list.
    ///
    /// The source node's vector is read once as a borrowed slice instead of
    /// cloning it per shrink (`as_f32_slice().map(|s| s.to_vec())` was an
    /// O(vec_len) alloc). The DashMap guard lives only inside this helper, so
    /// the caller's subsequent `get_mut` on the same id never contends with it.
    #[inline]
    fn compute_shrunk_neighbors(
        &self,
        neighbor_id: u128,
        m_max: usize,
        current_neighbors: &[u128],
    ) -> Option<NeighborVec> {
        let n = self.nodes.get(&neighbor_id)?;
        let nb_v = n.vec_data.as_f32_slice()?;
        let nb_inv_norm = n.inv_cached_norm;

        let mut cand_heap = BinaryHeap::new();
        let q_norm = if nb_inv_norm > f32::EPSILON {
            Some(1.0 / nb_inv_norm)
        } else {
            None
        };
        let q_inv_norm = if nb_inv_norm > f32::EPSILON {
            Some(nb_inv_norm)
        } else {
            None
        };
        for &n_target in current_neighbors {
            if let Some(nt) = self.nodes.get(&n_target) {
                let d = self.fast_similarity(
                    nb_v,
                    q_norm,
                    q_inv_norm,
                    &nt,
                    self.config.distance_metric,
                );
                cand_heap.push(NodeSimMin(d, n_target));
            }
        }
        // INV-024 M-8 (reachability): never drop the last remaining
        // incoming link of a node. The just-added reverse link
        // (neighbor_id → new_node) carries inbound_count == 1 right after
        // connect_layer_neighbors pushed it, so it survives the prune; the
        // more important case is later prunes: an old node X that sits at
        // the bottom of a saturated list must NOT be evicted if it is X's
        // only remaining incoming edge, otherwise X loses ALL in-edges and
        // becomes an island (unreachable from the entry point by directed
        // BFS) while still being present in `self.nodes`.
        // The scan MUST cover every candidate: an early exit once
        // `pruned.len() >= m_max` would silently drop last-inbound nodes
        // ranked after the cutoff. Over-capacity lists are the accepted
        // price for the invariant.
        //
        // AUD-014: delegate selection to the canonical `select_neighbors`
        // (NodeSimMin::Ord tie-break: id ascending) — previously this block
        // re-implemented top-M with a pure-sim comparator, producing a
        // different (arbitrary) tie order than the insert path.
        Some(self.select_neighbors(cand_heap, m_max, |cand| {
            self.neighbor_index.inbound_count(cand) <= 1
        }))
    }

    fn update_metadata(&self, level: usize, id: u128) {
        let current_max = self.max_layer.load(Ordering::Acquire);
        if level > current_max {
            self.max_layer.fetch_max(level, Ordering::Release);
            self.set_entry_point(id);
        }
    }

    pub(crate) fn serialization_order(&self) -> Vec<u128> {
        use std::collections::{HashSet, VecDeque};

        let mut order = Vec::with_capacity(self.nodes.len());
        let mut seen = HashSet::new();

        if let Some(ep) = self.get_entry_point() {
            let mut queue = VecDeque::new();
            queue.push_back(ep);
            seen.insert(ep);

            while let Some(node_id) = queue.pop_front() {
                order.push(node_id);
                if self.nodes.contains_key(&node_id) {
                    let num_layers = self.neighbor_index.num_layers(node_id).unwrap_or(0);
                    for layer in (0..num_layers).rev() {
                        // ERR-045: borrow the list instead of cloning it. This
                        // BFS walks every node's lists during compaction, so
                        // get_neighbors() here would be O(N×M) allocations.
                        if let Some(neighbors) =
                            self.neighbor_index.get_neighbors_ref(node_id, layer)
                        {
                            for &neighbor_id in neighbors.iter() {
                                if seen.insert(neighbor_id) {
                                    queue.push_back(neighbor_id);
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut orphans: Vec<u128> = self
            .nodes
            .iter()
            .map(|r| *r.key())
            .filter(|id| !seen.contains(id))
            .collect();
        orphans.sort_unstable();
        order.extend(orphans);
        order
    }

    /// Scans all nodes in the graph and removes neighbor links that point
    /// to node IDs that no longer exist in `self.nodes` (orphan links).
    ///
    /// Orphan links accumulate when nodes are removed via `apply_delete`
    /// (which removes the node from `self.nodes` but does not update the
    /// neighbor lists of surviving nodes). This degrades search quality
    /// over time because the graph becomes less navigable.
    ///
    /// # ponytail
    /// O(n × m × layers) scan. For ~10M nodes with M=32, that is ~320M
    /// `contains_key` checks. Do not optimize prematuramente.
    ///
    /// # Deadlock avoidance
    /// DashMap's `iter()` locks **all** shards. Calling `contains_key()` or
    /// `get_mut()` while the iter lock is held would deadlock. This method
    /// uses a three-phase approach:
    ///   1. Snapshot all existing node IDs into a local HashSet.
    ///   2. Scan neighbor lists under the iter lock (read-only, using the
    ///      snapshot for existence checks). Record (node_id, layer) pairs
    ///      that need repair.
    ///   3. Repair each recorded pair with `get_mut()` — iter lock is
    ///      released, so only one shard is locked at a time.
    pub fn repair_orphan_links(&self) -> FreshHnswReport {
        let start = web_time::Instant::now();

        // Phase 1: Snapshot all existing node IDs into a local HashSet.
        let active_nodes: std::collections::HashSet<u128> =
            self.nodes.iter().map(|kv| *kv.key()).collect();

        // Phase 2: Scan neighbor lists via neighbor_index.for_each(), identify
        // orphan links (neighbor IDs not in active_nodes). Record (node_id, layer)
        // pairs that need repair and count all individual orphan links found.
        let mut scanned_nodes: u64 = 0;
        let mut total_layers: u64 = 0;
        let mut orphan_count: u64 = 0;
        let mut to_repair: Vec<(u128, usize)> = Vec::new();

        self.neighbor_index.for_each(|node_id, layers| {
            scanned_nodes += 1;
            for (layer_idx, neighbors) in layers.iter().enumerate() {
                total_layers += 1;
                let mut layer_has_orphan = false;
                for &nid in neighbors {
                    if !active_nodes.contains(&nid) {
                        orphan_count += 1;
                        layer_has_orphan = true;
                    }
                }
                if layer_has_orphan {
                    to_repair.push((node_id, layer_idx));
                }
            }
        });

        // Phase 3: Repair each recorded layer — retain only links whose
        // target ID exists in active_nodes. Keep the node's inline
        // `neighbor_lists` cache in sync: `search_layer` (including the
        // ACORN second-hop expansion) reads the inline cache first and falls
        // back to `neighbor_index` only when it is empty, so a stale inline
        // list would keep walking the just-removed orphan edges (ERR-020).
        for (node_id, layer) in &to_repair {
            self.neighbor_index
                .retain_neighbors(*node_id, *layer, |nid| active_nodes.contains(nid));
            if let Some(repaired) = self.neighbor_index.get_neighbors(*node_id, *layer) {
                if let Some(mut node_ref) = self.nodes.get_mut(node_id) {
                    if node_ref.neighbor_lists.len() > *layer {
                        node_ref.neighbor_lists[*layer] = repaired;
                    }
                }
            }
        }

        let duration_ms = start.elapsed().as_millis() as u64;

        FreshHnswReport {
            scanned_nodes,
            total_layers,
            repaired_links: orphan_count,
            duration_ms,
            success: true,
        }
    }
}

impl Default for CPIndex {
    fn default() -> Self {
        Self::new()
    }
}
/// Compute a random HNSW layer level from a generic RNG.
/// Used by parallel rebuild to avoid contention on `CPIndex::rng` mutex.
pub fn random_layer_from_config<R: rand::Rng>(config: &HnswConfig, rng: &mut R) -> usize {
    // ERR-018: same fix as `CPIndex::random_layer` — draw from the full unit
    // interval so the geometric tail is not truncated at
    // floor(-ln(0.0001) * ml) = 2 (with the default ml = 1/ln(32)).
    let u: f64 = rng.random(); // [0.0, 1.0)
    (-(1.0 - u).ln() * config.ml).floor() as usize
}
