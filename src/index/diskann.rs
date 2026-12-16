// ponytail: every `expect` here unwraps invariant ops on fixed-size memory
// layouts (sorted arrays, .pop() of pre-validated vectors, atomic load of
// u128-from-AtomicU64). Documented per-call. Blanket allow avoids 14 noise
// attributes for zero behavior change.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! In-memory Vamana graph index (DiskANN-inspired, **not disk-backed**).
//!
//! Implements a simplified Vamana graph: greedy search with a bounded
//! priority queue, and insert with robust pruning.
//!
//! # Honesty note (FEAT-02)
//! The name is "DiskANN" but this index is **purely in-memory**: it performs
//! no disk I/O, no mmap, and no SSD-optimized page layout. It reuses the
//! Vamana graph structure from the DiskANN paper (greedy search + robust
//! pruning) but stores all vectors and edges in RAM. A real DiskANN would
//! spill nodes to disk and load on demand; that is future work.
//!
//! This module is `pub(crate)`; the public
//! [`IndexType::DiskAnn`](crate::index::IndexType::DiskAnn) variant
//! (in `crate::index`) keeps its name for API/serde stability but is
//! documented as in-memory.
//!
//! # Concurrency (FIND-1055)
//!
//! All mutable state (`graph`, `vectors`, `bitsets`, `medoid`) lives behind a
//! single [`RwLock`] (`DiskAnnInner`):
//!
//! - **Reads** (`search`, `len`, `estimate_memory_bytes`) take the read guard
//!   and run concurrently with other reads. Before FIND-1055 a search held
//!   the graph and vectors mutexes for its whole computation, so two searches
//!   excluded each other.
//! - **Writes** (`add`) take the write guard: bitset, vector, graph entry and
//!   medoid are published together or not at all (no orphan bitset, no vector
//!   without its graph entry).
//! - **Lock order:** there is a single lock, so no acquisition order can be
//!   inverted. Readers do wait for an in-flight writer (no snapshot
//!   isolation) — `ponytail:` accepted ceiling until a contention measurement
//!   asks for an `ArcSwap` snapshot. `std::sync::RwLock` makes no fairness
//!   guarantee (platform-dependent): a stream of readers may delay a writer.
//! - **Poison:** reads recover with `into_inner` (the `VecIndex` signatures
//!   return plain values and cannot fail); writes return a typed error.

use crate::index::distance::calculate_similarity;
use crate::node::{DistanceMetric, FilterBitset, VectorRepresentations};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::RwLock;

/// Configuration for the DiskANN index.
#[derive(Clone, Debug)]
pub struct DiskAnnConfig {
    /// Search list size (L). Larger = more accurate but slower.
    pub search_list_size: usize,
    /// Construction list size (R). Larger = better recall, more edges.
    pub search_list_size_construction: usize,
    /// Pruning parameter (>1 = more aggressive, <1 = denser graph).
    pub alpha: f32,
    /// Distance metric.
    pub distance_metric: DistanceMetric,
}

impl Default for DiskAnnConfig {
    fn default() -> Self {
        Self {
            search_list_size: 50,
            search_list_size_construction: 50,
            alpha: 1.2,
            distance_metric: DistanceMetric::Cosine,
        }
    }
}

/// Every piece of mutable index state, owned by ONE lock (FIND-1055).
///
/// `graph`, `vectors`, `bitsets` and `medoid` used to be four independent
/// `Mutex`es: two searches excluded each other, and a failed insert could
/// leave an orphan bitset or a vector without its graph entry. With one owner
/// every multi-structure update is atomic by construction and there is no
/// lock order to invert.
#[derive(Default)]
struct DiskAnnInner {
    graph: HashMap<u128, Vec<u128>>,
    vectors: HashMap<u128, Vec<f32>>,
    bitsets: HashMap<u128, FilterBitset>,
    medoid: Option<u128>,
}

/// In-memory Vamana graph index.
pub struct DiskAnnIndex {
    /// Single owner of all mutable state (FIND-1055). Concurrency contract:
    /// readers (`search`, `len`, `estimate_memory_bytes`) share the read
    /// guard; the writer (`add`) is exclusive. One lock ⇒ no order to invert.
    inner: RwLock<DiskAnnInner>,
    config: DiskAnnConfig,
}

#[allow(dead_code)]
impl DiskAnnIndex {
    pub fn new(config: DiskAnnConfig) -> Self {
        Self {
            inner: RwLock::new(DiskAnnInner::default()),
            config,
        }
    }

    /// Greedy search: returns `L` nearest neighbors from the graph.
    ///
    /// Uses a bounded max-heap for candidates (by similarity, descending)
    /// and a result set that holds the top results.
    fn greedy_search(
        &self,
        inner: &DiskAnnInner,
        query: &[f32],
        start: u128,
        l_size: usize,
        visited: &mut HashSet<u128>,
    ) -> Vec<(u128, f32)> {
        let graph = &inner.graph;
        let vectors = &inner.vectors;

        // Max-heap: best similarity first
        let mut candidates: BinaryHeap<OrderedSim> = BinaryHeap::new();
        // Min-heap for results (worst at top, for bounded pruning)
        let mut results: Vec<(u128, f32)> = Vec::new();

        if let Some(sim) = vectors.get(&start).map(|v| {
            calculate_similarity(
                query,
                None,
                None,
                None,
                &VectorRepresentations::Full(v.clone()),
                self.config.distance_metric,
            )
        }) {
            candidates.push(OrderedSim(sim, start));
            visited.insert(start);
            results.push((start, sim));
        }

        while let Some(OrderedSim(d_cand, cand_id)) = candidates.pop() {
            // Prune: if the worst result is already better than candidate, stop
            if results.len() >= l_size {
                results.sort_unstable_by(|a, b| {
                    b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                });
                results.truncate(l_size);
                if let Some(&(_, worst_sim)) = results.last() {
                    if d_cand < worst_sim {
                        // Check if all unseen neighbors could be worse
                        // (simplification: break early)
                        break;
                    }
                }
            }

            if let Some(neighbors) = graph.get(&cand_id) {
                for &nid in neighbors.iter() {
                    if visited.contains(&nid) {
                        continue;
                    }
                    visited.insert(nid);

                    if let Some(v) = vectors.get(&nid) {
                        let sim = calculate_similarity(
                            query,
                            None,
                            None,
                            None,
                            &VectorRepresentations::Full(v.clone()),
                            self.config.distance_metric,
                        );
                        candidates.push(OrderedSim(sim, nid));
                        results.push((nid, sim));
                    }
                }
            }
        }

        // Final sort and truncate
        results.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(l_size);
        results
    }

    /// Insert a vector into the Vamana graph.
    ///
    /// 1. Find nearest neighbors via greedy search (L=R)
    /// 2. Build neighbor set from search results (up to R)
    /// 3. Apply robust pruning: keep only diverse neighbors
    /// 4. Update reverse edges
    ///
    /// The caller holds the single write guard. All fallible work runs before
    /// the first mutation, so an `Err` leaves the index untouched (FIND-1055).
    // B2b: returns `Result` so missing vectors fail the insert with a typed
    // error instead of panicking (called once, from `add`, which propagates
    // with `?`). Re-adding an existing id is not a supported operation: the
    // traversal sees its previous vector.
    fn insert_vector(
        &self,
        inner: &mut DiskAnnInner,
        id: u128,
        vec: Vec<f32>,
    ) -> crate::error::Result<()> {
        let config = &self.config;

        let Some(medoid) = inner.medoid else {
            // First node: becomes the medoid. Infallible.
            inner.graph.insert(id, Vec::new());
            inner.vectors.insert(id, vec);
            inner.medoid = Some(id);
            return Ok(());
        };

        // Everything fallible happens BEFORE any mutation: on `Err` the index
        // is untouched (FIND-1055 atomicity under the write guard).
        let mut visited = HashSet::new();
        let candidates = self.do_greedy_search_internal(
            inner,
            &vec,
            medoid,
            config.search_list_size_construction,
            &mut visited,
        );

        // Apply robust pruning: select up to R diverse neighbors
        let pruned = self.robust_prune(
            candidates,
            config.search_list_size_construction,
            config.alpha,
            &inner.graph,
            &inner.vectors,
        );

        // Plan the reverse-edge updates without mutating: the only fallible
        // work left is the similarity lookup, and it must fail before the
        // graph is half-updated.
        let cap = 2 * config.search_list_size_construction;
        // `None` = plain push of `id`; `Some(list)` = trimmed replacement.
        let mut reverse_updates: Vec<(u128, Option<Vec<u128>>)> = Vec::new();
        for &neighbor_id in &pruned {
            if neighbor_id == id {
                // Reverse edges only: re-adding an existing id is unsupported,
                // so the forward list may still reference it (:300).
                continue;
            }
            let existing = inner
                .graph
                .get(&neighbor_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if existing.len() + 1 > cap {
                // B2b: similarities are precomputed fallibly. Every listed id
                // has a vector (or is the one being inserted), so `Err` here
                // signals index corruption, not a routine miss.
                let mut entry: Vec<u128> = existing.to_vec();
                entry.push(id);
                let mut sims: HashMap<u128, f32> = HashMap::with_capacity(entry.len());
                for &nid in entry.iter() {
                    let v = if nid == id {
                        &vec
                    } else {
                        inner
                            .vectors
                            .get(&nid)
                            .ok_or(crate::error::Error::NodeNotFound(nid))?
                    };
                    sims.insert(
                        nid,
                        calculate_similarity(
                            &vec,
                            None,
                            None,
                            None,
                            &VectorRepresentations::Full(v.clone()),
                            config.distance_metric,
                        ),
                    );
                }
                entry.sort_unstable_by(|&a, &b| {
                    sims.get(&b)
                        .partial_cmp(&sims.get(&a))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                entry.truncate(cap);
                reverse_updates.push((neighbor_id, Some(entry)));
            } else {
                reverse_updates.push((neighbor_id, None));
            }
        }

        // Apply phase: infallible and all-or-nothing under the write guard.
        for (neighbor_id, replacement) in reverse_updates {
            match replacement {
                Some(list) => {
                    inner.graph.insert(neighbor_id, list);
                }
                None => inner.graph.entry(neighbor_id).or_default().push(id),
            }
        }
        inner.graph.insert(id, pruned);
        // The vector lands last: graph edges never point at a missing vector.
        inner.vectors.insert(id, vec);
        Ok(())
    }

    /// Perform greedy search on a borrowed inner state (internal helper).
    fn do_greedy_search_internal(
        &self,
        inner: &DiskAnnInner,
        query: &[f32],
        start: u128,
        l_size: usize,
        visited: &mut HashSet<u128>,
    ) -> Vec<(u128, f32)> {
        let graph = &inner.graph;
        let vectors = &inner.vectors;
        let mut candidates: BinaryHeap<OrderedSim> = BinaryHeap::new();
        let mut results: Vec<(u128, f32)> = Vec::new();

        if let Some(sim) = vectors.get(&start).map(|v| {
            calculate_similarity(
                query,
                None,
                None,
                None,
                &VectorRepresentations::Full(v.clone()),
                self.config.distance_metric,
            )
        }) {
            candidates.push(OrderedSim(sim, start));
            visited.insert(start);
            results.push((start, sim));
        }

        while let Some(OrderedSim(_d_cand, cand_id)) = candidates.pop() {
            if let Some(neighbors) = graph.get(&cand_id) {
                for &nid in neighbors.iter() {
                    if visited.contains(&nid) {
                        continue;
                    }
                    visited.insert(nid);
                    if let Some(v) = vectors.get(&nid) {
                        let sim = calculate_similarity(
                            query,
                            None,
                            None,
                            None,
                            &VectorRepresentations::Full(v.clone()),
                            self.config.distance_metric,
                        );
                        candidates.push(OrderedSim(sim, nid));
                        results.push((nid, sim));
                    }
                }
            }
        }

        results.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(l_size);
        results
    }

    /// Robust pruning: given a list of candidates (sorted descending by sim),
    /// select up to R diverse neighbors such that no selected neighbor has
    /// similarity `alpha * sim(a, b)` greater than the query-to-neighbor sim.
    fn robust_prune(
        &self,
        mut candidates: Vec<(u128, f32)>,
        r: usize,
        alpha: f32,
        _graph: &HashMap<u128, Vec<u128>>,
        vectors: &HashMap<u128, Vec<f32>>,
    ) -> Vec<u128> {
        candidates
            .sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut selected: Vec<u128> = Vec::new();
        let mut remaining: Vec<(u128, f32)> = candidates;

        while let Some((p, _)) = remaining.first().copied() {
            selected.push(p);
            if selected.len() >= r {
                break;
            }
            let p_vec = match vectors.get(&p) {
                Some(v) => v,
                None => {
                    remaining.remove(0);
                    continue;
                }
            };
            remaining.remove(0);

            // Filter: keep q only if sim(p, q) * alpha < sim(query, q)
            remaining.retain(|&(q, sim_q)| {
                match vectors.get(&q) {
                    Some(q_vec) => {
                        let sim_pq = calculate_similarity(
                            p_vec,
                            None,
                            None,
                            None,
                            &VectorRepresentations::Full(q_vec.clone()),
                            self.config.distance_metric,
                        );
                        // Keep q if p is not too close to q
                        sim_pq * alpha < sim_q
                    }
                    None => false,
                }
            });
        }

        selected.truncate(r);
        selected
    }
}

/// Ordered similarity for max-heap (larger sim = higher priority).
#[derive(Clone, Debug, PartialEq)]
struct OrderedSim(f32, u128);

impl Eq for OrderedSim {}

impl PartialOrd for OrderedSim {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedSim {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self
            .0
            .partial_cmp(&other.0)
            .unwrap_or(std::cmp::Ordering::Equal)
        {
            std::cmp::Ordering::Equal => other.1.cmp(&self.1),
            cmp => cmp,
        }
    }
}

impl crate::index::VecIndex for DiskAnnIndex {
    fn search(
        &self,
        query_vec: &[f32],
        query_mask: &FilterBitset,
        top_k: usize,
        _vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        _distance_metric: DistanceMetric,
    ) -> Vec<(u128, f32)> {
        if top_k == 0 {
            return Vec::new();
        }

        // One read guard for the whole search: graph, vectors, medoid and
        // bitsets come from the SAME consistent state, and other searches run
        // concurrently (FIND-1055). INVARIANT (B2b): `search` returns `Vec`
        // (trait `VecIndex`) — recover from poison via `into_inner`, don't
        // panic. Hot read path, zero-cost happy path.
        let inner = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let Some(medoid) = inner.medoid else {
            return Vec::new();
        };

        let mut visited = HashSet::new();
        let mut candidates = self.greedy_search(
            &inner,
            query_vec,
            medoid,
            self.config.search_list_size.max(top_k),
            &mut visited,
        );

        // Filter by bitset
        if !query_mask.is_all_set() {
            candidates.retain(|(id, _)| {
                inner
                    .bitsets
                    .get(id)
                    .map(|bs| bs.matches_mask(query_mask))
                    .unwrap_or(false)
            });
        }

        candidates.truncate(top_k);
        candidates
    }

    fn add(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        _storage_offset: u64,
    ) -> crate::error::Result<()> {
        let vec = match &vec_data {
            VectorRepresentations::Full(v) => v.clone(),
            _ => {
                return Err(crate::error::Error::Validation {
                    field: "vec_data".into(),
                    reason: "DiskAnnIndex::add only accepts full vectors (ERR-031)".into(),
                })
            }
        };

        // One write guard for the whole insert: bitset, vector, graph entry
        // and medoid are published together or not at all (FIND-1055).
        // B2b: poisoned lock fails the insert (don't persist torn state).
        let mut inner = self.inner.write().map_err(|_| {
            crate::error::Error::Runtime(crate::error::ChainedError::msg(
                "DiskAnnIndex lock poisoned",
            ))
        })?;
        self.insert_vector(&mut inner, id, vec)?;
        // Infallible: nothing can fail between the graph update and this line.
        inner.bitsets.insert(id, bitset);
        Ok(())
    }

    fn estimate_memory_bytes(&self) -> usize {
        // INVARIANT (B2b): non-`Result` introspection — recover, don't panic.
        let inner = self.inner.read().unwrap_or_else(|e| e.into_inner());

        let graph_bytes: usize = inner
            .graph
            .values()
            .map(|neighbors| {
                neighbors.len() * std::mem::size_of::<u128>() + std::mem::size_of::<u128>()
            })
            .sum();

        let vec_bytes: usize = inner.vectors.values().map(|v| v.len() * 4 + 16).sum();

        graph_bytes + vec_bytes + std::mem::size_of::<DiskAnnConfig>()
    }

    fn len(&self) -> usize {
        // INVARIANT (B2b): non-`Result` introspection — recover, don't panic.
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .vectors
            .len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::VecIndex;
    use crate::node::ALL_BITSET;

    #[test]
    fn test_diskann_empty() {
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        let results = idx.search(&[1.0, 0.0], &ALL_BITSET, 5, None, DistanceMetric::Cosine);
        assert!(results.is_empty());
        assert_eq!(idx.len(), 0);
    }

    #[test]
    fn test_diskann_single_node() {
        let idx = DiskAnnIndex::new(DiskAnnConfig {
            search_list_size: 10,
            search_list_size_construction: 10,
            alpha: 1.2,
            distance_metric: DistanceMetric::Cosine,
        });
        let _ = idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0, 0.0]),
            0,
        );

        assert_eq!(idx.len(), 1);
        let results = idx.search(
            &[1.0, 0.0, 0.0],
            &ALL_BITSET,
            5,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, 1);
    }

    #[test]
    fn test_diskann_search_multiple() {
        let idx = DiskAnnIndex::new(DiskAnnConfig {
            search_list_size: 20,
            search_list_size_construction: 20,
            alpha: 1.2,
            distance_metric: DistanceMetric::Cosine,
        });
        // Insert 5 points on a circle
        for i in 0u128..5 {
            let angle = (i as f32) * std::f32::consts::TAU / 5.0;
            let _ = idx.add(
                i,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![angle.cos(), angle.sin()]),
                0,
            );
        }

        let query = vec![1.0, 0.0];
        let results = idx.search(&query, &ALL_BITSET, 3, None, DistanceMetric::Cosine);
        assert_eq!(results.len(), 3, "should return top_k=3");
        // Top-1 should be id=0 (angle=0 -> (1,0))
        assert_eq!(results[0].0, 0, "closest to (1,0) should be id=0");
    }

    #[test]
    fn test_diskann_bitset_filter() {
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        let mut bs_a = FilterBitset::new();
        bs_a.set_bit(0);
        let mut bs_b = FilterBitset::new();
        bs_b.set_bit(1);

        let _ = idx.add(1, bs_a, VectorRepresentations::Full(vec![1.0, 0.0]), 0);
        let _ = idx.add(2, bs_b, VectorRepresentations::Full(vec![0.0, 1.0]), 0);

        let mut mask = FilterBitset::new();
        mask.set_bit(0);
        let results = idx.search(&[1.0, 0.0], &mask, 5, None, DistanceMetric::Cosine);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, 1);
    }

    #[test]
    fn test_diskann_rejects_non_full_vector() {
        // ERR-031: a rejected insert (non-full vector) must surface as Err,
        // not be silently dropped.
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        let result = idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Binary(Box::new([0u64; 2])),
            0,
        );
        assert!(result.is_err(), "non-full vector must be rejected");
        assert_eq!(idx.len(), 0, "rejected insert must not be stored");
    }

    /// Poison the single owner lock: panic while holding the write guard.
    fn poison_lock(idx: &DiskAnnIndex) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = idx.inner.write().unwrap();
            panic!("poison the diskann lock");
        }));
    }

    // B2b + FIND-1055: a poisoned lock surfaces as `Err` on the write path
    // (`add`), not a panic; and the failed add publishes NOTHING (before the
    // fix the bitset was inserted before the vector/graph, so a failure in
    // between left it orphaned).
    #[test]
    fn failed_add_is_all_or_nothing_on_poisoned_lock() {
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        poison_lock(&idx);
        assert!(idx.inner.is_poisoned());
        let err = idx
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![1.0, 0.0]),
                0,
            )
            .unwrap_err();
        assert!(
            matches!(err, crate::error::Error::Runtime(_)),
            "expected Runtime, got {err:?}"
        );
        let inner = idx.inner.read().unwrap_or_else(|e| e.into_inner());
        assert!(
            !inner.bitsets.contains_key(&1),
            "a failed add must not leave an orphan bitset"
        );
        assert!(!inner.vectors.contains_key(&1));
        assert!(!inner.graph.contains_key(&1));
    }

    // FIND-1055 (review Medium): force an `Err` from the planning phase (not
    // from lock acquisition) and assert nothing was published. A graph edge to
    // an id without a vector, on a node whose reverse list is at the cap, makes
    // the similarity precompute return `NodeNotFound` after traversal.
    #[test]
    fn insert_error_leaves_index_untouched() {
        let idx = DiskAnnIndex::new(DiskAnnConfig {
            search_list_size: 4,
            search_list_size_construction: 1, // reverse-edge cap = 2
            ..DiskAnnConfig::default()
        });
        idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0]),
            0,
        )
        .unwrap();
        idx.add(
            2,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![0.0, 1.0]),
            0,
        )
        .unwrap();
        {
            let mut inner = idx.inner.write().unwrap();
            // Corrupt on purpose: 99 has no vector, and node 1 is at the cap.
            inner.graph.insert(1, vec![2, 99]);
        }

        // Node 3 is identical to node 1, so the prune keeps node 1 and the
        // reverse-edge trim has to look up 99.
        let err = idx
            .add(
                3,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![1.0, 0.0]),
                0,
            )
            .unwrap_err();
        assert!(
            matches!(err, crate::error::Error::NodeNotFound(99)),
            "expected NodeNotFound(99), got {err:?}"
        );

        let inner = idx.inner.read().unwrap();
        assert!(!inner.vectors.contains_key(&3), "no half-inserted vector");
        assert!(
            !inner.graph.contains_key(&3),
            "no half-inserted graph entry"
        );
        assert!(!inner.bitsets.contains_key(&3), "no orphan bitset");
        assert_eq!(
            inner.graph.get(&1),
            Some(&vec![2, 99]),
            "existing edges untouched"
        );
    }

    // FIND-1055: reads must not exclude each other. Before the fix a search
    // held `graph`+`vectors` for its whole computation, so two searches were
    // mutually exclusive. Cross-thread on purpose: recursive same-thread reads
    // have platform-dependent semantics.
    #[test]
    fn two_readers_do_not_exclude_each_other() {
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0]),
            0,
        )
        .unwrap();
        let first = idx.inner.read().unwrap();
        let second = std::thread::scope(|scope| {
            scope.spawn(|| idx.inner.try_read().is_ok()).join().unwrap()
        });
        assert!(
            second,
            "a second reader on another thread must not wait for a reader"
        );
        drop(first);
    }

    // FIND-1055: the writer is exclusive in both directions. Documented
    // semantics: readers wait for an in-flight writer (no snapshot isolation).
    #[test]
    fn writer_excludes_readers() {
        let idx = DiskAnnIndex::new(DiskAnnConfig::default());
        let writer = idx.inner.write().unwrap();
        assert!(
            idx.inner.try_read().is_err(),
            "a reader must wait for the writer"
        );
        drop(writer);

        let reader = idx.inner.read().unwrap();
        assert!(
            idx.inner.try_write().is_err(),
            "a writer must wait for readers"
        );
        drop(reader);
        assert!(idx.inner.try_write().is_ok());
    }

    // FIND-1055: readers and inserts running concurrently neither deadlock nor
    // leave the structures inconsistent.
    #[test]
    fn concurrent_searches_and_inserts_keep_structures_consistent() {
        let idx = DiskAnnIndex::new(DiskAnnConfig {
            search_list_size: 16,
            search_list_size_construction: 16,
            ..DiskAnnConfig::default()
        });
        for i in 0..8u128 {
            idx.add(
                i,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![i as f32, 1.0]),
                0,
            )
            .unwrap();
        }

        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        let hits =
                            idx.search(&[1.0, 0.0], &ALL_BITSET, 5, None, DistanceMetric::Cosine);
                        assert!(hits.len() <= 5);
                    }
                });
            }
            scope.spawn(|| {
                for i in 8..16u128 {
                    idx.add(
                        i,
                        FilterBitset::new(),
                        VectorRepresentations::Full(vec![i as f32, 1.0]),
                        0,
                    )
                    .unwrap();
                }
            });
        });

        let inner = idx.inner.read().unwrap();
        assert_eq!(inner.vectors.len(), 16, "every vector published");
        assert_eq!(inner.graph.len(), 16, "every graph entry published");
        assert_eq!(inner.bitsets.len(), 16, "every bitset published");
        assert!(inner.medoid.is_some());
    }
}
