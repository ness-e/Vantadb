//! Neighbor selection (Malkov & Yashunin 2016 Algorithm 4 diversity
//! heuristic) and the flat-search threshold check.

use std::collections::BinaryHeap;

use crate::index::distance::{cosine_sim_cached_norms, euclidean_distance_squared_f32};
use crate::index::graph::{CPIndex, NeighborVec, NodeSimMin};
use crate::node::DistanceMetric;

/// Snapshot of candidate f32 vectors packed into a single contiguous buffer
/// so the O(M²) diversity loop never acquires nested DashMap shard locks and
/// stays cache-friendly (U-28 / PERF-27).
struct CandidateVecs {
    /// Flat storage: candidate `i` lives at `data[offsets[i]..offsets[i+1]]`
    /// when `has_vec[i]` is true.
    data: Vec<f32>,
    offsets: Vec<usize>,
    inv_norms: Vec<f32>,
}

impl CandidateVecs {
    #[inline]
    fn slice(&self, idx: usize) -> Option<(&[f32], f32)> {
        let start = self.offsets[idx];
        let end = self.offsets[idx + 1];
        if start == end {
            None
        } else {
            Some((&self.data[start..end], self.inv_norms[idx]))
        }
    }

    #[inline]
    fn pairwise_similarity(&self, a: usize, b: usize, metric: DistanceMetric) -> Option<f32> {
        let (va, inv_a) = self.slice(a)?;
        let (vb, inv_b) = self.slice(b)?;
        if va.len() != vb.len() {
            return None;
        }
        match metric {
            DistanceMetric::Cosine => {
                if inv_a > f32::EPSILON && inv_b > f32::EPSILON {
                    Some(cosine_sim_cached_norms(va, inv_a, vb, inv_b))
                } else {
                    None
                }
            }
            DistanceMetric::Euclidean => Some(-euclidean_distance_squared_f32(va, vb)),
            DistanceMetric::SparseDot => None,
        }
    }
}

impl CPIndex {
    /// Diversity-aware neighbor selection — Algorithm 4
    /// (`SELECT-NEIGHBORS-HEURISTIC`, Malkov & Yashunin 2016 §4.1) with
    /// `keepPrunedConnections = true` (AUD-014, U-28 / PERF-27).
    ///
    /// Ordering is the canonical `NodeSimMin::Ord`: similarity DESCENDING, ties
    /// broken by node id ASCENDING — deterministic across every call path
    /// (insert, relink, shrink prune).
    ///
    /// A candidate `e` is added to the selected set `R` iff no already-selected
    /// neighbor `r ∈ R` is strictly closer to `e` than the base node is
    /// (`sim(e, r) > sim(e, base)`). Pruned candidates are buffered in
    /// `discarded` in rank order and used to backfill remaining slots up to `m`
    /// so graph degree never collapses on clustered data.
    ///
    /// `should_keep` is the post-filter evaluated only for candidates not
    /// already selected in `R`: when it returns true the candidate is kept
    /// anyway (over-capacity list, capped at `2 * m` per INV-024 M-8).
    ///
    /// Callers MUST NOT hold a DashMap shard guard on `self.nodes` when
    /// calling this method: candidate vectors are copied once into a flat
    /// buffer (releasing each shard read guard immediately), eliminating
    /// nested lock acquisitions inside the O(M²) diversity loop.
    pub(crate) fn select_neighbors<F>(
        &self,
        candidates: BinaryHeap<NodeSimMin>,
        m: usize,
        should_keep: F,
    ) -> NeighborVec
    where
        F: Fn(u128) -> bool,
    {
        if m == 0 {
            return NeighborVec::new();
        }
        let mut vec = candidates.into_vec();
        vec.sort_unstable();
        if vec.len() <= m {
            return vec.into_iter().map(|c| c.1).collect();
        }

        let metric = self.config.distance_metric;
        let cap = m.saturating_mul(2);

        // Snapshot candidate vectors once into a flat buffer (no nested locks
        // during the O(M²) heuristic loop).
        let mut offsets = Vec::with_capacity(vec.len() + 1);
        let mut inv_norms = Vec::with_capacity(vec.len());
        let mut data: Vec<f32> = Vec::new();
        offsets.push(0);
        if metric != DistanceMetric::SparseDot {
            for cand in &vec {
                if let Some(node) = self.nodes.get(&cand.1) {
                    if let Some(slice) = node.vec_data.as_f32_slice() {
                        if data.is_empty() {
                            data.reserve(slice.len().saturating_mul(vec.len()));
                        }
                        data.extend_from_slice(slice);
                        inv_norms.push(node.inv_cached_norm);
                    } else {
                        inv_norms.push(0.0);
                    }
                } else {
                    inv_norms.push(0.0);
                }
                offsets.push(data.len());
            }
        } else {
            inv_norms.resize(vec.len(), 0.0);
            offsets.resize(vec.len() + 1, 0);
        }
        let vecs = CandidateVecs {
            data,
            offsets,
            inv_norms,
        };

        // Pass 1: Algorithm 4 diversity selection.
        let mut selected_indices: Vec<usize> = Vec::with_capacity(m);
        let mut discarded_indices: Vec<usize> = Vec::new();
        for (i, cand) in vec.iter().enumerate() {
            if selected_indices.len() >= m {
                discarded_indices.push(i);
                continue;
            }
            let cand_sim_to_base = cand.0;
            let mut is_diverse = true;
            for &sel_idx in &selected_indices {
                if let Some(sim_between) = vecs.pairwise_similarity(i, sel_idx, metric) {
                    if sim_between > cand_sim_to_base {
                        is_diverse = false;
                        break;
                    }
                }
            }
            if is_diverse {
                selected_indices.push(i);
            } else {
                discarded_indices.push(i);
            }
        }

        // Pass 2: materialize R and backfill from discarded (keepPrunedConnections = true),
        // then apply `should_keep` post-filter up to `cap = 2 * m` (INV-024 M-8).
        let mut pruned: NeighborVec = selected_indices.iter().map(|&i| vec[i].1).collect();
        for idx in discarded_indices {
            let id = vec[idx].1;
            if pruned.len() < m || (should_keep(id) && pruned.len() < cap) {
                pruned.push(id);
            }
        }
        pruned
    }

    pub(super) fn use_flat_search(&self) -> bool {
        self.config
            .flat_threshold
            .map(|t| self.nodes.len() <= t)
            .unwrap_or(false)
    }
}
