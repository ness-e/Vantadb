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
    #[cfg(test)]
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
        let direct = vector_store.map(crate::index_port::DirectVectorStore);
        self.search_layer_with_access(
            query_vec,
            query_norm,
            query_inv_norm,
            entry_points,
            ef,
            layer,
            query_mask,
            acorn_expansion,
            direct
                .as_ref()
                .map(|d| d as &dyn crate::index_port::VectorStoreAccess),
            metric,
            visited,
            profile,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn search_layer_with_access(
        &self,
        query_vec: &[f32],
        query_norm: Option<f32>,
        query_inv_norm: Option<f32>,
        entry_points: &[u128],
        ef: usize,
        layer: usize,
        query_mask: &FilterBitset,
        acorn_expansion: bool,
        vector_store: Option<&dyn crate::index_port::VectorStoreAccess>,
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
        vector_store: Option<&dyn crate::index_port::VectorStoreAccess>,
        metric: DistanceMetric,
        visited: &mut std::collections::HashSet<u128, RandomState>,
        profile: &mut SearchProfile,
    ) -> BinaryHeap<NodeSimMin> {
        struct CandidateMeta {
            id: u128,
            storage_offset: u64,
            inv_cached_norm: f32,
            matches_mask: bool,
            header: Option<crate::node::DiskNodeHeader>,
            header_checked: bool,
            stale: bool,
            eligible: bool,
            is_full: bool,
            score: f32,
        }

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

        let is_full_header = |hdr: Option<crate::node::DiskNodeHeader>| -> bool {
            let kind = hdr.map(|h| NodeFlags::vector_kind(h.flags));
            matches!(
                kind,
                Some(k) if k == NodeFlags::VECTOR_KIND_FULL
                    || (k == 0 && hdr.map(|h| h.vector_len > 0).unwrap_or(false))
            )
        };

        let prefetch_batch = |vs: &dyn crate::index_port::VectorStoreRef,
                              batch: &mut [CandidateMeta]| {
            if !graph::should_prefetch() || vs.is_encrypted() {
                return;
            }
            let mmap_base = vs.mmap_bytes().as_ptr();
            let mmap_len = vs.mmap_bytes().len();
            for m in batch.iter_mut() {
                let hdr = vs.read_header(m.storage_offset);
                m.header = hdr;
                m.header_checked = true;
                if let Some(h) = hdr {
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
                                (h.vector_len as u64).checked_mul(4).unwrap_or(0)
                            }
                        }
                    };
                    let Some(vec_end) = h.vector_offset.checked_add(payload_len) else {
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
        };

        let score_batch_with_store = |vs: &dyn crate::index_port::VectorStoreRef,
                                      batch: &mut [CandidateMeta],
                                      is_entry: bool,
                                      profile: &mut SearchProfile,
                                      do_prefetch: bool| {
            if do_prefetch {
                prefetch_batch(vs, batch);
            }
            for m in batch.iter_mut() {
                let hdr = if m.header_checked {
                    m.header
                } else {
                    let h = vs.read_header(m.storage_offset);
                    m.header = h;
                    m.header_checked = true;
                    h
                };
                // FIND-1179: guard against stale `storage_offset` aliasing if
                // `compact_layout_bfs` / `compact_level(0)` rewrote L0 between
                // DashMap lookup and `with_store`.
                if let Some(h) = hdr {
                    if h.id != m.id {
                        m.stale = true;
                        m.eligible = false;
                        m.is_full = false;
                        continue;
                    }
                    m.eligible = (h.flags & NodeFlags::TOMBSTONE) == 0;
                    m.is_full = is_full_header(Some(h));
                } else {
                    m.eligible = false;
                    m.is_full = false;
                    continue;
                }
                if !m.eligible {
                    continue;
                }
                if m.is_full {
                    if is_entry {
                        profile.record_vfile_entry(m.storage_offset);
                    } else {
                        profile.record_vfile_candidate(m.storage_offset);
                    }
                    profile.start_compute();
                    // ADR-0057 W3 / FIND-598: score zero-copy inside `with_store`.
                    m.score = if let Some(header) = hdr {
                        match vs.read_full_vector_shared(m.storage_offset, &header) {
                            Some(f32_vec) if f32_vec.len() == header.vector_len as usize => {
                                metric_score(&f32_vec, m.inv_cached_norm)
                            }
                            _ => 0.0,
                        }
                    } else {
                        0.0
                    };
                    profile.end_compute();
                }
            }
        };

        if !INSERT {
            if let Some(access) = vector_store {
                // FIND-1179: extract metadata and drop EVERY DashMap guard BEFORE
                // calling `access.with_store(...)` (prevents AB-BA deadlock with
                // writers taking `vstore.write()` → `hnsw.remove_node`).
                let mut entry_batch: Vec<CandidateMeta> = Vec::with_capacity(entry_points.len());
                for &ep in entry_points {
                    if let Some(node) = self.nodes.get(&ep) {
                        entry_batch.push(CandidateMeta {
                            id: ep,
                            storage_offset: node.storage_offset,
                            inv_cached_norm: node.inv_cached_norm,
                            matches_mask: query_mask.is_all_set()
                                || node.bitset.matches_mask(query_mask),
                            header: None,
                            header_checked: false,
                            stale: false,
                            eligible: false,
                            is_full: false,
                            score: 0.0,
                        });
                    }
                }
                access.with_store(&mut |vs| {
                    score_batch_with_store(vs, &mut entry_batch, true, profile, false);
                });
                for m in entry_batch {
                    let d = if m.eligible && m.is_full {
                        m.score
                    } else if m.stale || (!m.eligible && m.header.is_none()) {
                        if let Some(node) = self.nodes.get(&m.id) {
                            let moved = m.stale || node.storage_offset != m.storage_offset;
                            if !moved || (node.flags & NodeFlags::TOMBSTONE) != 0 {
                                continue;
                            }
                            self.fast_similarity(
                                query_vec,
                                query_norm,
                                query_inv_norm,
                                &node,
                                metric,
                            )
                        } else {
                            continue;
                        }
                    } else if !m.eligible {
                        continue;
                    } else if let Some(node) = self.nodes.get(&m.id) {
                        self.fast_similarity(query_vec, query_norm, query_inv_norm, &node, metric)
                    } else {
                        continue;
                    };
                    candidates.push(NodeSim(d, m.id));
                    if !d.is_nan() && m.matches_mask {
                        results.push(NodeSimMin(d, m.id));
                    }
                    visited.insert(m.id);
                }
            } else {
                for &ep in entry_points {
                    if let Some(node) = self.nodes.get(&ep) {
                        let d = self.fast_similarity(
                            query_vec,
                            query_norm,
                            query_inv_norm,
                            &node,
                            metric,
                        );
                        if (node.flags & NodeFlags::TOMBSTONE) != 0 {
                            continue;
                        }
                        candidates.push(NodeSim(d, ep));
                        if !d.is_nan()
                            && (query_mask.is_all_set() || node.bitset.matches_mask(query_mask))
                        {
                            results.push(NodeSimMin(d, ep));
                        }
                        visited.insert(ep);
                    }
                }
            }
        } else {
            for &ep in entry_points {
                if let Some(node) = self.nodes.get(&ep) {
                    #[cfg(test)]
                    INSERT_FAST_PATH_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let d =
                        self.fast_similarity(query_vec, query_norm, query_inv_norm, &node, metric);
                    if (node.flags & NodeFlags::TOMBSTONE) != 0 {
                        continue;
                    }
                    candidates.push(NodeSim(d, ep));
                    if !d.is_nan() {
                        results.push(NodeSimMin(d, ep));
                    }
                    visited.insert(ep);
                }
            }
        }

        let mut neighbor_batch: Vec<CandidateMeta> = Vec::new();

        while let Some(NodeSim(d_cand, cand_id)) = candidates.pop() {
            if results.len() >= ef {
                if let Some(worst) = results.peek() {
                    if d_cand < worst.0 {
                        break;
                    }
                }
            }

            if !INSERT {
                if let Some(access) = vector_store {
                    // Copy neighbor IDs into a pooled buffer and drop `node_guard`
                    // immediately so no DashMap guard is held across `with_store`.
                    let mut cand_neighbors = take_nl();
                    let found_inline = {
                        let node_guard = self.nodes.get(&cand_id);
                        if let Some(n) = &node_guard {
                            if let Some(l) = n.neighbor_lists.get(layer).filter(|l| !l.is_empty()) {
                                cand_neighbors.extend_from_slice(l);
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    };
                    let has_neighbors = if found_inline {
                        true
                    } else {
                        self.neighbor_index
                            .get_neighbors_into(cand_id, layer, &mut cand_neighbors)
                    };
                    if !has_neighbors {
                        give_nl(cand_neighbors);
                        continue;
                    }

                    // Collect unvisited neighbor metadata, dropping every DashMap guard.
                    neighbor_batch.clear();
                    for &neighbor_id in cand_neighbors.iter() {
                        if visited.insert(neighbor_id) {
                            if let Some(neighbor) = self.nodes.get(&neighbor_id) {
                                neighbor_batch.push(CandidateMeta {
                                    id: neighbor_id,
                                    storage_offset: neighbor.storage_offset,
                                    inv_cached_norm: neighbor.inv_cached_norm,
                                    matches_mask: query_mask.is_all_set()
                                        || neighbor.bitset.matches_mask(query_mask),
                                    header: None,
                                    header_checked: false,
                                    stale: false,
                                    eligible: false,
                                    is_full: false,
                                    score: 0.0,
                                });
                            }
                        }
                    }
                    give_nl(cand_neighbors);

                    if neighbor_batch.is_empty() {
                        continue;
                    }

                    // Single `with_store` acquisition per expanded candidate:
                    // prefetch + header read + zero-copy FULL vector scoring.
                    access.with_store(&mut |vs| {
                        score_batch_with_store(vs, &mut neighbor_batch, false, profile, true);
                    });

                    // `vstore.read()` is now released: safe to touch `self.nodes`.
                    for m in &neighbor_batch {
                        let d = if m.eligible && m.is_full {
                            m.score
                        } else if m.stale || (!m.eligible && m.header.is_none()) {
                            if let Some(neighbor) = self.nodes.get(&m.id) {
                                let moved = m.stale || neighbor.storage_offset != m.storage_offset;
                                if !moved || (neighbor.flags & NodeFlags::TOMBSTONE) != 0 {
                                    continue;
                                }
                                self.fast_similarity(
                                    query_vec,
                                    query_norm,
                                    query_inv_norm,
                                    &neighbor,
                                    metric,
                                )
                            } else {
                                continue;
                            }
                        } else if !m.eligible {
                            continue;
                        } else if let Some(neighbor) = self.nodes.get(&m.id) {
                            self.fast_similarity(
                                query_vec,
                                query_norm,
                                query_inv_norm,
                                &neighbor,
                                metric,
                            )
                        } else {
                            continue;
                        };

                        if d.is_nan()
                            || results.len() < ef
                            || results.peek().is_some_and(|worst| d > worst.0)
                        {
                            candidates.push(NodeSim(d, m.id));
                            if !d.is_nan() && m.matches_mask {
                                results.push(NodeSimMin(d, m.id));
                                if results.len() > ef {
                                    results.pop();
                                }
                            }

                            if acorn_expansion && !query_mask.is_all_set() && !m.matches_mask {
                                let mut second_buf = take_nl();
                                let found_second = {
                                    let n_guard = self.nodes.get(&m.id);
                                    if let Some(n) = &n_guard {
                                        if let Some(l) =
                                            n.neighbor_lists.get(layer).filter(|l| !l.is_empty())
                                        {
                                            second_buf.extend_from_slice(l);
                                            true
                                        } else {
                                            false
                                        }
                                    } else {
                                        false
                                    }
                                };
                                let has_second = if found_second {
                                    true
                                } else {
                                    self.neighbor_index.get_neighbors_into(
                                        m.id,
                                        layer,
                                        &mut second_buf,
                                    )
                                };
                                if has_second {
                                    let budget = ef.saturating_sub(results.len()).max(16);
                                    for &second_id in second_buf.iter().take(budget) {
                                        if visited.insert(second_id) {
                                            if let Some(second_node) = self.nodes.get(&second_id) {
                                                let d2 = self.fast_similarity(
                                                    query_vec,
                                                    query_norm,
                                                    query_inv_norm,
                                                    &second_node,
                                                    metric,
                                                );
                                                if (second_node.flags & NodeFlags::TOMBSTONE) != 0 {
                                                    continue;
                                                }
                                                if d2.is_nan()
                                                    || results.len() < ef
                                                    || results
                                                        .peek()
                                                        .is_some_and(|worst| d2 > worst.0)
                                                {
                                                    candidates.push(NodeSim(d2, second_id));
                                                    if !d2.is_nan()
                                                        && second_node
                                                            .bitset
                                                            .matches_mask(query_mask)
                                                    {
                                                        results.push(NodeSimMin(d2, second_id));
                                                        if results.len() > ef {
                                                            results.pop();
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                give_nl(second_buf);
                            }
                        }
                    }
                    continue;
                }
            }

            // Fast path when `INSERT` or no external `vector_store` is attached:
            // inline borrow of neighbor list, zero batching overhead.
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
                for &neighbor_id in neighbors_list.iter() {
                    if visited.insert(neighbor_id) {
                        if let Some(neighbor) = self.nodes.get(&neighbor_id) {
                            #[cfg(test)]
                            if INSERT {
                                INSERT_FAST_PATH_HITS
                                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            let d = self.fast_similarity(
                                query_vec,
                                query_norm,
                                query_inv_norm,
                                &neighbor,
                                metric,
                            );
                            if (neighbor.flags & NodeFlags::TOMBSTONE) != 0 {
                                continue;
                            }
                            if d.is_nan()
                                || results.len() < ef
                                || results.peek().is_some_and(|worst| d > worst.0)
                            {
                                candidates.push(NodeSim(d, neighbor_id));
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
                                                        if (second_node.flags
                                                            & NodeFlags::TOMBSTONE)
                                                            != 0
                                                        {
                                                            continue;
                                                        }
                                                        if d2.is_nan()
                                                            || results.len() < ef
                                                            || results
                                                                .peek()
                                                                .is_some_and(|worst| d2 > worst.0)
                                                        {
                                                            candidates.push(NodeSim(d2, second_id));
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
