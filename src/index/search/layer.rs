//! HNSW layer traversal — the core greedy beam-search loop. Hot path.

use ahash::RandomState;
use std::collections::BinaryHeap;

use super::pool::{give_nl, take_nl};
use super::SearchProfile;
use crate::index::distance::{
    cosine_sim_cached_norms, euclidean_distance_squared_f32, f32_slice_similarity,
};
use crate::index::graph::{self, CPIndex, NeighborVec, NodeSim, NodeSimMin};
use crate::node::{DistanceMetric, FilterBitset, NodeFlags};

/// Test-only counter: distance scores served by the `INSERT` specialization.
/// Proves the insert path routes through `search_layer_insert`; it does NOT
/// claim anything about shard locks (those still guard every access).
#[cfg(test)]
static INSERT_FAST_PATH_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(test)]
pub(crate) fn tests_insert_fast_path_hits() -> u64 {
    INSERT_FAST_PATH_HITS.load(std::sync::atomic::Ordering::Relaxed)
}

impl CPIndex {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn search_layer(
        &self,
        query_vec: &[f32],
        query_norm: Option<f32>,
        query_inv_norm: Option<f32>,
        entry_points: &[u128],
        ef: usize,
        layer: usize,
        query_mask: &FilterBitset,
        acorn_expansion: bool,
        vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        metric: DistanceMetric,
        visited: &mut std::collections::HashSet<u128, RandomState>,
        profile: &mut SearchProfile,
    ) -> BinaryHeap<NodeSimMin> {
        self.search_layer_impl::<false>(
            query_vec,
            query_norm,
            query_inv_norm,
            entry_points,
            ef,
            layer,
            query_mask,
            acorn_expansion,
            vector_store,
            metric,
            visited,
            profile,
        )
    }

    /// Insert-path specialization of [`Self::search_layer`].
    ///
    /// FIND-1111: the insert path always runs with `vector_store = None`, an
    /// all-set query mask and ACORN disabled (see `insert_hnsw*`), so those
    /// three runtime branches are compile-time constants here. The body is the
    /// same single implementation (`search_layer_impl::<true>`): identical
    /// traversal order, heaps and tie-breaks as the generic path with those
    /// arguments, only the dead branches are eliminated by monomorphization.
    /// It must stay result-equivalent to
    /// `search_layer(..., None, ALL_BITSET, false, ...)`.
    pub(crate) fn search_layer_insert(
        &self,
        query_vec: &[f32],
        query_norm: Option<f32>,
        query_inv_norm: Option<f32>,
        entry_points: &[u128],
        ef: usize,
        layer: usize,
        metric: DistanceMetric,
        visited: &mut std::collections::HashSet<u128, RandomState>,
    ) -> BinaryHeap<NodeSimMin> {
        self.search_layer_impl::<true>(
            query_vec,
            query_norm,
            query_inv_norm,
            entry_points,
            ef,
            layer,
            &crate::node::ALL_BITSET,
            false,
            None,
            metric,
            visited,
            &mut SearchProfile::new(),
        )
    }

    /// `INSERT = true` is the insert specialization (see
    /// [`Self::search_layer_insert`]): `vector_store` is never read, the query
    /// mask is all-set and ACORN is off. `INSERT = false` is the general path
    /// used by search and tests, byte-for-byte the pre-FIND-1111 behavior.
    #[allow(clippy::too_many_arguments)]
    fn search_layer_impl<const INSERT: bool>(
        &self,
        query_vec: &[f32],
        query_norm: Option<f32>,
        query_inv_norm: Option<f32>,
        entry_points: &[u128],
        ef: usize,
        layer: usize,
        query_mask: &FilterBitset,
        acorn_expansion: bool,
        vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        metric: DistanceMetric,
        visited: &mut std::collections::HashSet<u128, RandomState>,
        profile: &mut SearchProfile,
    ) -> BinaryHeap<NodeSimMin> {
        let mut candidates = BinaryHeap::new();
        let mut results = BinaryHeap::new();

        // AUD-047: metric scoring for the disk path is identical for entry
        // points and neighbor candidates — single helper, zero-cost (Fn,
        // inlined in release). Dead code in the INSERT specialization.
        let metric_score = |vec: &[f32], inv_cached_norm: f32| -> f32 {
            match metric {
                DistanceMetric::Cosine => {
                    if let Some(q_inv_norm) = query_inv_norm {
                        if inv_cached_norm > f32::EPSILON {
                            cosine_sim_cached_norms(query_vec, q_inv_norm, vec, inv_cached_norm)
                        } else {
                            f32_slice_similarity(query_vec, query_norm, vec, metric)
                        }
                    } else {
                        f32_slice_similarity(query_vec, query_norm, vec, metric)
                    }
                }
                DistanceMetric::Euclidean => -euclidean_distance_squared_f32(query_vec, vec),
                // SparseDot has its own brute-force path.
                DistanceMetric::SparseDot => 0.0,
            }
        };

        for &ep in entry_points {
            if let Some(node) = self.nodes.get(&ep) {
                // ERR-042: read the disk header once per entry point and reuse
                // it for both the distance computation and the tombstone
                // eligibility check below (was 2x read_header per entry point).
                let node_header = if INSERT {
                    None
                } else {
                    vector_store.and_then(|vs| vs.read_header(node.storage_offset))
                };
                let d = if INSERT {
                    #[cfg(test)]
                    INSERT_FAST_PATH_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    self.fast_similarity(query_vec, query_norm, query_inv_norm, &node, metric)
                } else if let Some(vs) = vector_store {
                    // ADR-032: quantized vectors (Binary/Turbo/SQ8) are not scored from vstore
                    // f32 bytes — they delegate to fast_similarity which already knows
                    // how to handle their in-memory HNSW representation. Only FULL
                    // (and legacy kind==0 with len>0) is scored via the vstore f32 path.
                    let kind = node_header.map(|h| NodeFlags::vector_kind(h.flags));
                    let is_full = matches!(
                        kind,
                        Some(k) if k == NodeFlags::VECTOR_KIND_FULL
                            || (k == 0 && node_header.map(|h| h.vector_len > 0).unwrap_or(false))
                    );
                    if !is_full {
                        self.fast_similarity(query_vec, query_norm, query_inv_norm, &node, metric)
                    } else {
                        profile.record_vfile_entry(node.storage_offset);
                        profile.start_compute();
                        let result = if let Some(header) = node_header {
                            // ADR-0057 W3: the store answers with the FULL
                            // vector of the node — a borrowed view of the
                            // mapping in a plaintext segment, the decrypted
                            // payload (shared, not copied) in an encrypted one.
                            match vs.read_full_vector_shared(node.storage_offset, &header) {
                                Some(f32_vec) if f32_vec.len() == header.vector_len as usize => {
                                    metric_score(&f32_vec, node.inv_cached_norm)
                                }
                                _ => 0.0,
                            }
                        } else {
                            0.0
                        };
                        profile.end_compute();
                        result
                    }
                } else {
                    self.fast_similarity(query_vec, query_norm, query_inv_norm, &node, metric)
                };

                let eligible = if INSERT {
                    (node.flags & NodeFlags::TOMBSTONE) == 0
                } else if vector_store.is_some() {
                    node_header
                        .map(|h| (h.flags & NodeFlags::TOMBSTONE) == 0)
                        .unwrap_or(false)
                } else {
                    (node.flags & NodeFlags::TOMBSTONE) == 0
                };
                if !eligible {
                    continue;
                }

                candidates.push(NodeSim(d, ep));
                // FIND-411: a dimension-mismatched candidate scores `NaN`. It
                // may still be traversed (its neighbours stay reachable) but
                // it is never a result — and it must not enter the result
                // heap, where `NodeSimMin` would rank it as the worst entry
                // and starve the `ef` budget.
                if !d.is_nan()
                    && (INSERT || query_mask.is_all_set() || node.bitset.matches_mask(query_mask))
                {
                    results.push(NodeSimMin(d, ep));
                }
                visited.insert(ep);
            }
        }

        while let Some(NodeSim(d_cand, cand_id)) = candidates.pop() {
            if results.len() >= ef {
                if let Some(worst) = results.peek() {
                    if d_cand < worst.0 {
                        break;
                    }
                }
            }

            // Inline neighbor cache: try the node's own neighbor_lists first
            // (avoids a separate DashMap read on neighbor_index).
            // Only use inline cache if the list is non-empty — empty lists mean
            // the node hasn't had neighbors set yet (e.g. first node, or during
            // concurrent insert), so fall back to neighbor_index.
            // ERR-047: borrow the inline list instead of copying it into the
            // per-thread pool (one O(M) alloc saved per expanded candidate).
            // The nodes guard above stays alive for the whole expansion below,
            // so the Cow borrow is valid while the neighbor_index fallback maps
            // to an owned copy.
            let node_guard = self.nodes.get(&cand_id);
            let neighbors: Option<std::borrow::Cow<'_, NeighborVec>> = match &node_guard {
                Some(n) => n
                    .neighbor_lists
                    .get(layer)
                    .filter(|l| !l.is_empty())
                    .map(std::borrow::Cow::Borrowed),
                None => None,
            };
            let neighbors = match neighbors {
                Some(c) => Some(c),
                None => {
                    // E2: take the neighbor buffer from the per-thread pool
                    // instead of allocating a fresh one. The pool used to be
                    // write-only (nothing ever took from it), so the O(M)
                    // allocation this fallback pays was paid on every access
                    // and the pooled buffers were dead weight.
                    let mut buf = take_nl();
                    if self
                        .neighbor_index
                        .get_neighbors_into(cand_id, layer, &mut buf)
                    {
                        Some(std::borrow::Cow::Owned(buf))
                    } else {
                        None
                    }
                }
            };

            if let Some(neighbors_list) = neighbors {
                if !INSERT && graph::should_prefetch() {
                    // FIND-509: an encrypted segment keeps `vector_offset` as an
                    // **in-blob** index (`ENCRYPTED_PAYLOAD_OFFSET`, 64), not a
                    // file address (FIND-545) — the hint would touch the
                    // cleartext header block instead of the payload, so the
                    // store is filtered out and nothing is paid for it.
                    if let Some(vs) = vector_store.filter(|vs| !vs.is_encrypted()) {
                        let mmap_base = vs.mmap_bytes().as_ptr();
                        let mmap_len = vs.mmap_bytes().len();
                        for &pf_neighbor_id in neighbors_list.iter() {
                            if !visited.contains(&pf_neighbor_id) {
                                if let Some(pf_node) = self.nodes.get(&pf_neighbor_id) {
                                    if let Some(h) = vs.read_header(pf_node.storage_offset) {
                                        let kind = NodeFlags::vector_kind(h.flags);
                                        let payload_len: u64 = match kind {
                                            NodeFlags::VECTOR_KIND_FULL => {
                                                (h.vector_len as u64).checked_mul(4).unwrap_or(0)
                                            }
                                            NodeFlags::VECTOR_KIND_BINARY => {
                                                (h.vector_len as u64).checked_mul(8).unwrap_or(0)
                                            }
                                            NodeFlags::VECTOR_KIND_TURBO => h.vector_len as u64,
                                            NodeFlags::VECTOR_KIND_SQ8 => h.vector_len as u64 + 4,
                                            NodeFlags::VECTOR_KIND_NONE => 0,
                                            _ => {
                                                if h.vector_len == 0 {
                                                    0
                                                } else {
                                                    (h.vector_len as u64)
                                                        .checked_mul(4)
                                                        .unwrap_or(0)
                                                }
                                            }
                                        };
                                        let Some(vec_end) =
                                            h.vector_offset.checked_add(payload_len)
                                        else {
                                            continue;
                                        };
                                        if vec_end <= mmap_len as u64 && payload_len > 0 {
                                            graph::prefetch_mmap_vector(
                                                mmap_base,
                                                h.vector_offset as usize,
                                                payload_len as usize,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                for &neighbor_id in neighbors_list.iter() {
                    // ERR-048: single hash lookup — insert() returns true if the
                    // id was not already present, replacing contains + insert.
                    if visited.insert(neighbor_id) {
                        if let Some(neighbor) = self.nodes.get(&neighbor_id) {
                            // ERR-042: read the disk header once per candidate
                            // and reuse it for both the distance computation and
                            // the tombstone eligibility check below (was 2x
                            // read_header per candidate in this hot loop).
                            let node_header = if INSERT {
                                None
                            } else {
                                vector_store.and_then(|vs| vs.read_header(neighbor.storage_offset))
                            };
                            let kind = node_header.map(|h| NodeFlags::vector_kind(h.flags));
                            let is_full = matches!(
                                kind,
                                Some(k) if k == NodeFlags::VECTOR_KIND_FULL
                                    || (k == 0 && node_header.map(|h| h.vector_len > 0).unwrap_or(false))
                            );
                            let d = if INSERT {
                                #[cfg(test)]
                                INSERT_FAST_PATH_HITS
                                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                self.fast_similarity(
                                    query_vec,
                                    query_norm,
                                    query_inv_norm,
                                    &neighbor,
                                    metric,
                                )
                            } else if let Some(vs) = vector_store {
                                if !is_full {
                                    self.fast_similarity(
                                        query_vec,
                                        query_norm,
                                        query_inv_norm,
                                        &neighbor,
                                        metric,
                                    )
                                } else {
                                    profile.record_vfile_candidate(neighbor.storage_offset);
                                    profile.start_compute();
                                    let result = if let Some(h) = node_header {
                                        // ADR-0057 W3: the store answers with
                                        // the FULL vector of the node — a
                                        // borrowed view of the mapping in a
                                        // plaintext segment, the decrypted
                                        // payload (shared, not copied) in an
                                        // encrypted one.
                                        match vs
                                            .read_full_vector_shared(neighbor.storage_offset, &h)
                                        {
                                            Some(f32_v) if f32_v.len() == h.vector_len as usize => {
                                                metric_score(&f32_v, neighbor.inv_cached_norm)
                                            }
                                            _ => 0.0,
                                        }
                                    } else {
                                        0.0
                                    };
                                    profile.end_compute();
                                    result
                                }
                            } else {
                                self.fast_similarity(
                                    query_vec,
                                    query_norm,
                                    query_inv_norm,
                                    &neighbor,
                                    metric,
                                )
                            };

                            let eligible = if INSERT {
                                (neighbor.flags & NodeFlags::TOMBSTONE) == 0
                            } else if vector_store.is_some() {
                                node_header
                                    .map(|h| (h.flags & NodeFlags::TOMBSTONE) == 0)
                                    .unwrap_or(false)
                            } else {
                                (neighbor.flags & NodeFlags::TOMBSTONE) == 0
                            };
                            if !eligible {
                                continue;
                            }

                            // FIND-411: a `NaN` score means the candidate's
                            // dimension differs from the query. It is pushed
                            // to the candidate heap (so the graph is still
                            // traversable through it) but never to the result
                            // heap — a `NaN` in `NodeSimMin` would rank as
                            // the worst entry and starve the `ef` budget.
                            if d.is_nan()
                                || results.len() < ef
                                || results.peek().is_some_and(|worst| d > worst.0)
                            {
                                candidates.push(NodeSim(d, neighbor_id));
                                // FIND-411: `NaN` = dimension mismatch — the
                                // neighbour is traversed but never reported.
                                if !d.is_nan()
                                    && (INSERT
                                        || query_mask.is_all_set()
                                        || neighbor.bitset.matches_mask(query_mask))
                                {
                                    results.push(NodeSimMin(d, neighbor_id));
                                    if results.len() > ef {
                                        results.pop();
                                    }
                                }

                                // ── ACORN-1: second-hop expansion ──
                                // When a neighbor fails the filter, immediately expand to its
                                // neighbors to maintain filtered subgraph connectivity through
                                // sparse non-matching regions.
                                // Uses inline neighbor cache (neighbor is already loaded from
                                // nodes.get above — no extra DashMap access).
                                if !INSERT && acorn_expansion && !query_mask.is_all_set() {
                                    let passes_filter = query_mask.is_all_set()
                                        || neighbor.bitset.matches_mask(query_mask);
                                    if !passes_filter {
                                        let second_hop: Option<std::borrow::Cow<'_, NeighborVec>> =
                                            neighbor
                                                .neighbor_lists
                                                .get(layer)
                                                .filter(|l| !l.is_empty())
                                                .map(std::borrow::Cow::Borrowed)
                                                .or_else(|| {
                                                    // E2: same pool as the main
                                                    // fallback path (the buffer is
                                                    // returned to the pool below).
                                                    let mut buf = take_nl();
                                                    if self.neighbor_index.get_neighbors_into(
                                                        neighbor_id,
                                                        layer,
                                                        &mut buf,
                                                    ) {
                                                        Some(std::borrow::Cow::Owned(buf))
                                                    } else {
                                                        None
                                                    }
                                                });
                                        if let Some(second_list) = second_hop {
                                            let budget = ef.saturating_sub(results.len()).max(16);
                                            for &second_id in second_list.iter().take(budget) {
                                                // ERR-048: single hash lookup via insert().
                                                if visited.insert(second_id) {
                                                    if let Some(second_node) =
                                                        self.nodes.get(&second_id)
                                                    {
                                                        let d2 = self.fast_similarity(
                                                            query_vec,
                                                            query_norm,
                                                            query_inv_norm,
                                                            &second_node,
                                                            metric,
                                                        );
                                                        let eligible2 = (second_node.flags
                                                            & NodeFlags::TOMBSTONE)
                                                            == 0;
                                                        if !eligible2 {
                                                            continue;
                                                        }
                                                        if d2.is_nan()
                                                            || results.len() < ef
                                                            || results
                                                                .peek()
                                                                .is_some_and(|worst| d2 > worst.0)
                                                        {
                                                            candidates.push(NodeSim(d2, second_id));
                                                            // FIND-411: `NaN` = dimension
                                                            // mismatch — traversed, never
                                                            // reported.
                                                            if !d2.is_nan()
                                                                && second_node
                                                                    .bitset
                                                                    .matches_mask(query_mask)
                                                            {
                                                                results.push(NodeSimMin(
                                                                    d2, second_id,
                                                                ));
                                                                if results.len() > ef {
                                                                    results.pop();
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            // E2: Return second_hop to pool (owned only —
                                            // borrowed inline cache must not be pooled).
                                            if let std::borrow::Cow::Owned(v) = second_list {
                                                give_nl(v);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // E2: Return the NeighborVec to the thread-local pool for reuse
                // (owned only — borrowed inline cache must not be pooled).
                if let std::borrow::Cow::Owned(v) = neighbors_list {
                    give_nl(v);
                }
            }
        }
        results
    }
}

#[cfg(test)]
mod t1111_tests {
    use crate::index::graph::{CPIndex, HnswConfig};
    use crate::node::{DistanceMetric, FilterBitset, VectorRepresentations};
    use ahash::RandomState;
    use std::collections::HashSet;

    fn tiny_index(metric: DistanceMetric) -> CPIndex {
        let idx = CPIndex::new_with_config(HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 32,
            ef_search: 32,
            distance_metric: metric,
            ..HnswConfig::default()
        });
        for i in 0..64u128 {
            let v: Vec<f32> = (0..16)
                .map(|d| ((i as usize * 7 + d) % 23) as f32 / 23.0)
                .collect();
            idx.add(
                i,
                FilterBitset::all_set(),
                VectorRepresentations::Full(v),
                0,
            )
            .expect("insert");
        }
        idx
    }

    /// Prove-It: the insert specialization must return EXACTLY the same result
    /// heap as the generic path with the arguments the insert path uses
    /// (`vector_store = None`, all-set mask, no ACORN). Same traversal, same
    /// tie-breaks, same `ef` budget. Runs for both dense metrics (Cosine,
    /// Euclidean) so the metric-dependent scoring branches are covered.
    #[test]
    fn search_layer_insert_is_result_equivalent_to_generic() {
        for metric in [DistanceMetric::Cosine, DistanceMetric::Euclidean] {
            let idx = tiny_index(metric);
            let q: Vec<f32> = (0..16).map(|d| (d % 5) as f32 / 5.0).collect();
            let ep = [0u128];
            let mut visited_generic: HashSet<u128, RandomState> =
                HashSet::with_capacity_and_hasher(96, RandomState::new());
            let mut profile = crate::index::search::SearchProfile::new();
            let generic = idx.search_layer(
                &q,
                None,
                None,
                &ep,
                32,
                0,
                &crate::node::ALL_BITSET,
                false,
                None,
                metric,
                &mut visited_generic,
                &mut profile,
            );
            let mut visited_fast: HashSet<u128, RandomState> =
                HashSet::with_capacity_and_hasher(96, RandomState::new());
            let fast =
                idx.search_layer_insert(&q, None, None, &ep, 32, 0, metric, &mut visited_fast);

            let mut a: Vec<(u128, u32)> =
                generic.into_iter().map(|c| (c.1, c.0.to_bits())).collect();
            let mut b: Vec<(u128, u32)> = fast.into_iter().map(|c| (c.1, c.0.to_bits())).collect();
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(
                a, b,
                "insert specialization diverged from the generic path ({metric:?})"
            );
            // visited must agree too (same traversal set).
            let mut va: Vec<u128> = visited_generic.into_iter().collect();
            let mut vb: Vec<u128> = visited_fast.into_iter().collect();
            va.sort_unstable();
            vb.sort_unstable();
            assert_eq!(va, vb, "visited set diverged ({metric:?})");
        }
    }

    /// The insert HNSW path actually routes through the specialization: a
    /// counter in the `INSERT` branch proves the fast scoring branch ran, and
    /// the graph is unchanged versus the generic decision sequence (golden
    /// determinism is covered by `hnsw_recall_snapshot`).
    ///
    /// The counter is a process-wide static: sound under nextest (one process
    /// per test), and only ever a monotonic `fetch_add`.
    #[test]
    fn insert_path_uses_specialized_search() {
        let idx = tiny_index(DistanceMetric::Cosine);
        let before = super::tests_insert_fast_path_hits();
        idx.add(
            999,
            FilterBitset::all_set(),
            VectorRepresentations::Full(vec![0.25; 16]),
            0,
        )
        .expect("insert");
        let after = super::tests_insert_fast_path_hits();
        assert!(
            after > before,
            "the insert path did not use search_layer_insert"
        );
    }
}
