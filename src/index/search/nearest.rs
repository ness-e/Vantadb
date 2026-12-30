//! Index-level search entry point: `search_nearest` — the public HNSW
//! search over the layered graph, with IVF/SCANN/flat routing.

use ahash::RandomState;

use super::profile::SearchProfile;
use crate::index::distance::f32_l2_norm;
use crate::index::graph::{CPIndex, NodeSimMin};
use crate::index::IndexType;
use crate::node::{DistanceMetric, FilterBitset};

/// Defensive upper bound for the pre-allocated capacity of the per-query
/// `visited` set (U-34). Reuses [`crate::config::MAX_K`] (10 000) so an
/// extreme `ef_search` or `top_k` cannot trigger an OOM abort inside
/// `HashSet::reserve`. The set can still grow dynamically if a real traversal
/// visits more nodes.
#[inline]
pub(super) fn visited_reserve_capacity(ef_search: usize, top_k: usize) -> usize {
    ef_search
        .max(top_k)
        .min(crate::config::MAX_K)
        .saturating_mul(3)
}

impl CPIndex {
    /// Search the HNSW graph for the `top_k` nearest neighbors using the
    /// index's configured distance metric. Config-driven entry point kept for
    /// direct callers (tests, benches, physical plan); bindings that need a
    /// per-request metric go through `VecIndex::search` →
    /// `Self::search_nearest_with_metric` instead.
    ///
    /// FIND-1128: `q_1bit`/`q_3bit` are a reserved API slot. No caller
    /// supplies them (`rg 'search_nearest\(' src | rg -v 'None, None'` → only
    /// definitions and forwards), `Binary`/`Turbo` payloads never join the
    /// graph (`graph/core.rs::insert_hnsw` keeps them storage-only), and the
    /// engine does not derive the codes (that would allocate + O(D) per query
    /// on the hot path, with score scales that no caller validates). They are
    /// ignored; retiring them is a public-API change pending the deprecation
    /// cycle (`docs/api/DEPRECATIONS.md`).
    #[tracing::instrument(skip(self, query_vec, vector_store), level = "debug")]
    pub fn search_nearest(
        &self,
        query_vec: &[f32],
        _q_1bit: Option<&[u64]>,
        _q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
    ) -> Vec<(u128, f32)> {
        let direct = vector_store.map(crate::index_port::DirectVectorStore);
        self.search_nearest_inner(
            query_vec,
            _q_1bit,
            _q_3bit,
            query_mask,
            top_k,
            direct
                .as_ref()
                .map(|d| d as &dyn crate::index_port::VectorStoreAccess),
            self.config.distance_metric,
            None,
        )
    }

    /// Scoped-lock variant of [`Self::search_nearest`] (FIND-1179).
    ///
    /// Acquires `vector_store`'s read guard per candidate batch instead of
    /// holding it across the entire HNSW traversal, preventing writer
    /// starvation while preserving zero-copy mmap reads (`FIND-598`).
    #[allow(clippy::too_many_arguments)]
    #[tracing::instrument(skip(self, query_vec, vector_store), level = "debug")]
    pub fn search_nearest_with_access(
        &self,
        query_vec: &[f32],
        _q_1bit: Option<&[u64]>,
        _q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn crate::index_port::VectorStoreAccess>,
        metric: DistanceMetric,
    ) -> Vec<(u128, f32)> {
        self.search_nearest_inner(
            query_vec,
            _q_1bit,
            _q_3bit,
            query_mask,
            top_k,
            vector_store,
            metric,
            None,
        )
    }

    /// Internal per-request `ef_search` override (U-30). Overrides the index's
    /// configured `ef_search` for this call only, without mutating `self.config`
    /// or altering the public `CPIndex` API surface.
    #[allow(dead_code, clippy::too_many_arguments)]
    pub(crate) fn search_nearest_with_ef(
        &self,
        query_vec: &[f32],
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        metric: DistanceMetric,
        ef_search: usize,
    ) -> Vec<(u128, f32)> {
        let direct = vector_store.map(crate::index_port::DirectVectorStore);
        self.search_nearest_inner(
            query_vec,
            None,
            None,
            query_mask,
            top_k,
            direct
                .as_ref()
                .map(|d| d as &dyn crate::index_port::VectorStoreAccess),
            metric,
            Some(ef_search),
        )
    }

    /// Search honoring a per-request `metric` (MCP-02). The `VecIndex::search`
    /// trait passes the request's `distance_metric` here so it reaches the
    /// actual scoring (flat + HNSW). The metric may differ from the build
    /// metric: every distance function is metric-parametric and scores
    /// exactly; the build metric only influences ANN approximation quality
    /// (graph edges, IVF centroids, SCANN codebooks), never correctness.
    /// A mismatch on the HNSW path is **warned** (the graph edges were
    /// selected under the build metric), never rejected.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn search_nearest_with_metric(
        &self,
        query_vec: &[f32],
        _q_1bit: Option<&[u64]>,
        _q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        metric: DistanceMetric,
    ) -> Vec<(u128, f32)> {
        let direct = vector_store.map(crate::index_port::DirectVectorStore);
        self.search_nearest_inner(
            query_vec,
            _q_1bit,
            _q_3bit,
            query_mask,
            top_k,
            direct
                .as_ref()
                .map(|d| d as &dyn crate::index_port::VectorStoreAccess),
            metric,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn search_nearest_inner(
        &self,
        query_vec: &[f32],
        _q_1bit: Option<&[u64]>,
        _q_3bit: Option<(&[u8], f32)>,
        query_mask: &FilterBitset,
        top_k: usize,
        vector_store: Option<&dyn crate::index_port::VectorStoreAccess>,
        metric: DistanceMetric,
        ef_override: Option<usize>,
    ) -> Vec<(u128, f32)> {
        // AUDREP-55: a zero-norm query is undefined under cosine similarity
        // (the cosine of a zero vector is 0/0). Historically this silently
        // fell back to Euclidean scoring, which swaps the score range
        // (cosine ∈ [-1, 1] vs euclidean ∈ (-∞, 0]) so the caller's score
        // thresholds become meaningless across calls. This function (and the
        // VecIndex::search trait) return a plain Vec, so an error cannot be
        // propagated cleanly at this boundary; instead we fail loudly and
        // return no results, keeping the cosine metric pure — consistent with
        // AUDREP-27, which rejects zero-norm inserts under cosine.
        if metric == DistanceMetric::Cosine && f32_l2_norm(query_vec) < f32::EPSILON {
            tracing::warn!(
                "zero-norm cosine query is undefined; returning no results \
                 (AUDREP-55, was silently re-scored with euclidean)"
            );
            return Vec::new();
        }

        // IVF path: lazy-build on first search, then search. AUDREP-09:
        // rebuild whenever the node count changed since the last build, so
        // vectors added after a cached IVF was built become candidates.
        if self.config.index_type == IndexType::Ivf {
            if metric != self.config.distance_metric {
                tracing::warn!(
                    request_metric = ?metric,
                    config_metric = ?self.config.distance_metric,
                    "ivf backend is metric-bound to the configured metric; per-request distance_metric ignored on this config-driven path (MCP-02)"
                );
            }
            return self.search_ivf(query_vec, query_mask, top_k);
        }

        // SCANN (SQ8) path: same lazy-build pattern as IVF. Without this the
        // configured `index_type = Scann` would silently fall through to the
        // HNSW graph, ignoring the selected backend entirely.
        if self.config.index_type == IndexType::Scann {
            if metric != self.config.distance_metric {
                tracing::warn!(
                    request_metric = ?metric,
                    config_metric = ?self.config.distance_metric,
                    "scann backend is metric-bound to the configured metric; per-request distance_metric ignored on this config-driven path (MCP-02)"
                );
            }
            return self.search_scann(query_vec, query_mask, top_k);
        }

        if self.use_flat_search() {
            return crate::index::flat::flat_search(
                &self.nodes,
                query_vec,
                query_mask,
                top_k,
                metric,
            );
        }

        // MCP-02: the graph was built with `config.distance_metric`, but a
        // request may carry another metric. Scoring is exact under the request
        // metric; the mismatch only degrades ANN quality (the edges were
        // selected under the build metric) — warn, never reject. IVF and SCANN
        // warn in their own branches above (they are metric-bound).
        if metric != self.config.distance_metric {
            tracing::warn!(
                request_metric = ?metric,
                config_metric = ?self.config.distance_metric,
                "hnsw graph was built with the configured metric; the per-request \
                 distance_metric is honored for scoring but ANN quality may degrade (MCP-02)"
            );
        }

        let ep = match self.get_entry_point() {
            Some(id) => id,
            None => return Vec::new(),
        };

        let static_ef = ef_override.unwrap_or(self.config.ef_search);
        let ef_search = if ef_override.is_some() {
            static_ef.max(top_k)
        } else if self.config.auto_tune {
            // U-30: prefer per-instance state once activated; otherwise fall
            // back to the legacy process-global `AutoTune` so `AutoTune::set_ef`
            // and `src/sdk/search/vector.rs` keep working without regressions.
            let tuned_ef = self
                .auto_tune_state
                .ef_if_active()
                .unwrap_or_else(crate::index::auto_tune::AutoTune::current_ef);
            static_ef.max(tuned_ef).max(top_k)
        } else {
            static_ef.max(top_k)
        };
        let (effective_metric, query_norm, query_inv_norm) = match metric {
            DistanceMetric::Cosine => {
                // AUDREP-55 guard at the top of search_nearest guarantees
                // norm >= f32::EPSILON here, so 1/norm is finite and the
                // metric stays Cosine — no silent Euclidean fallback remains.
                let norm = f32_l2_norm(query_vec);
                debug_assert!(
                    norm >= f32::EPSILON,
                    "zero-norm cosine query must be rejected up-front (AUDREP-55)"
                );
                (DistanceMetric::Cosine, Some(norm), Some(1.0 / norm))
            }
            DistanceMetric::Euclidean => {
                let norm = f32_l2_norm(query_vec);
                (DistanceMetric::Euclidean, Some(norm), None)
            }
            DistanceMetric::SparseDot => {
                // Sparse has its own brute-force search path; never routed through
                // the dense HNSW query. Degenerate norm pair if reached.
                (DistanceMetric::SparseDot, None, None)
            }
        };
        let mut curr_entry_points = vec![ep];
        // FIND-1059: recycled from the per-thread pool (capacity survives).
        // U-34: clamp initial reservation using MAX_K to prevent OOM on extreme ef/top_k.
        let mut visited: std::collections::HashSet<u128, RandomState> = super::pool::take_visited();
        visited.reserve(visited_reserve_capacity(ef_search, top_k));

        let mut profile = SearchProfile::new();
        let max_l = self.max_layer.load(std::sync::atomic::Ordering::Acquire);
        for layer in (1..=max_l).rev() {
            visited.clear();
            let mut w = self.search_layer_with_access(
                query_vec,
                query_norm,
                query_inv_norm,
                &curr_entry_points,
                1,
                layer,
                &crate::node::ALL_BITSET,
                false, // no ACORN on coarse layers
                vector_store,
                effective_metric,
                &mut visited,
                &mut profile,
            );
            if let Some(NodeSimMin(_, best_id)) = w.pop() {
                curr_entry_points = vec![best_id];
            }
        }

        visited.clear();
        let w = self.search_layer_with_access(
            query_vec,
            query_norm,
            query_inv_norm,
            &curr_entry_points,
            ef_search,
            0,
            query_mask,
            !query_mask.is_all_set(), // ACORN enabled for non-trivial masks
            vector_store,
            effective_metric,
            &mut visited,
            &mut profile,
        );
        profile.log(ef_search, top_k);
        // FIND-1059: return the set to the pool before leaving the hot path.
        super::pool::give_visited(visited);

        let mut result: Vec<NodeSimMin> = w.into_sorted_vec();
        result.retain(|ns| !ns.0.is_nan());

        result.truncate(top_k);

        let mut final_results = Vec::with_capacity(result.len());
        for NodeSimMin(score, id) in result {
            let adjusted_score = match effective_metric {
                DistanceMetric::Euclidean => -(-score).max(0.0).sqrt(),
                DistanceMetric::Cosine => score,
                DistanceMetric::SparseDot => score,
            };
            final_results.push((id, adjusted_score));
        }
        final_results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::graph::HnswConfig;
    use crate::node::VectorRepresentations;

    fn hnsw_index(metric: DistanceMetric) -> CPIndex {
        CPIndex::new_with_config(HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 50,
            ef_search: 50,
            ml: 1.0 / (8_f64).ln(),
            distance_metric: metric,
            flat_threshold: None, // force the real HNSW graph
            ..HnswConfig::default()
        })
    }

    /// MCP-02: the graph is built with the config metric, but a request may
    /// carry its own. Scoring follows the request metric (the mismatch only
    /// warns): a cosine-built index queried with Euclidean returns
    /// Euclidean-scale scores (≤ 0), not cosine ones.
    #[test]
    fn hnsw_search_honors_request_metric() {
        let index = hnsw_index(DistanceMetric::Cosine);
        for i in 0u128..8 {
            let angle = i as f32 * std::f32::consts::TAU / 8.0;
            index
                .add(
                    i,
                    FilterBitset::new(),
                    VectorRepresentations::Full(vec![angle.cos(), angle.sin()]),
                    0,
                )
                .expect("fixture vectors are non-zero-norm");
        }
        let query = [1.0, 0.0];
        let all = FilterBitset::all_set();

        // The config-driven entry point uses the build metric.
        let cosine = index.search_nearest(&query, None, None, &all, 8, None);
        assert_eq!(cosine.len(), 8, "the HNSW path must return every node");
        assert!(
            cosine.iter().all(|(_, s)| (-1.0..=1.0).contains(s)),
            "cosine scores live in [-1, 1]"
        );

        // A request metric different from the build metric: warned (not
        // rejected), and the scores are on the Euclidean scale.
        let euclidean = index.search_nearest_with_metric(
            &query,
            None,
            None,
            &all,
            8,
            None,
            DistanceMetric::Euclidean,
        );
        assert_eq!(euclidean.len(), 8);
        assert!(
            euclidean.iter().all(|(_, s)| s.is_finite() && *s <= 0.0),
            "Euclidean scores are returned on the distance scale (≤ 0)"
        );
        // Both metrics pick the identical vector for this query.
        assert_eq!(cosine[0].0, euclidean[0].0);
    }

    /// FIND-1128: `Binary`/`Turbo` are storage-only representations.
    /// `insert_hnsw` stores them with empty neighbour lists and never touches
    /// the entry point or the layers (`graph/core.rs`), so they are not graph
    /// candidates at all: the reserved `q_1bit`/`q_3bit` slot cannot make them
    /// searchable. This pins the decision (retire the parameters, never wire
    /// them) so a future change that claims to "fix" them must address the
    /// graph exclusion first.
    #[test]
    fn binary_node_is_not_a_graph_candidate_even_with_a_quantized_query() {
        use crate::vector::quantization::rabitq_quantize;

        let index = hnsw_index(DistanceMetric::Cosine);
        let v = vec![1.0, -2.0, 3.0, -4.0, 5.0, -6.0, 7.0, -8.0];
        index
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(v.clone()),
                0,
            )
            .expect("full insert");
        // Accepted (get() must still retrieve it) but kept out of the graph.
        index
            .add(
                2,
                FilterBitset::new(),
                VectorRepresentations::Binary(rabitq_quantize(&v)),
                0,
            )
            .expect("binary insert is storage-only");

        let all = FilterBitset::all_set();
        let q1 = rabitq_quantize(&v);
        let with_query = index.search_nearest(&v, Some(&q1), None, &all, 8, None);
        let without_query = index.search_nearest(&v, None, None, &all, 8, None);

        assert!(
            with_query.iter().all(|&(id, _)| id != 2),
            "the Binary node must not be a candidate: it never joins the graph, \
             so no quantized query can reach it (got {with_query:?})"
        );
        assert!(!without_query.is_empty(), "the Full node stays searchable");
        assert_eq!(
            with_query, without_query,
            "the reserved quantized-query slot must not change results while unwired"
        );
    }

    /// U-34: extreme `ef_search` or `top_k` values must clamp the pre-allocated
    /// `visited` reservation to `MAX_K * 3` instead of attempting a multi-GB reserve.
    #[test]
    fn visited_reserve_capacity_clamps_extreme_values() {
        let max_k = crate::config::MAX_K;
        assert_eq!(visited_reserve_capacity(100, 10), 300);
        assert_eq!(visited_reserve_capacity(10, 50), 150);
        assert_eq!(visited_reserve_capacity(max_k, 10), max_k * 3);
        assert_eq!(visited_reserve_capacity(usize::MAX, 10), max_k * 3);
        assert_eq!(visited_reserve_capacity(10, usize::MAX), max_k * 3);
        assert_eq!(visited_reserve_capacity(usize::MAX, usize::MAX), max_k * 3);
    }

    /// U-34: calling `search_nearest` with an extreme `top_k` must return the
    /// available nodes without panicking or OOM-aborting in `visited.reserve`.
    #[test]
    fn search_nearest_extreme_top_k_does_not_oom() {
        let index = hnsw_index(DistanceMetric::Cosine);
        for i in 0u128..8 {
            let angle = i as f32 * std::f32::consts::TAU / 8.0;
            index
                .add(
                    i,
                    FilterBitset::new(),
                    VectorRepresentations::Full(vec![angle.cos(), angle.sin()]),
                    0,
                )
                .expect("fixture insert");
        }
        let all = FilterBitset::all_set();
        let results = index.search_nearest(&[1.0, 0.0], None, None, &all, usize::MAX / 2, None);
        assert_eq!(results.len(), 8);
    }

    /// U-30: per-instance auto_tune_state isolates sibling indexes, and
    /// `search_nearest_with_ef` overrides ef without mutating config.
    #[test]
    fn per_instance_auto_tune_and_ef_override() {
        let mut cfg = HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 50,
            ef_search: 10,
            ml: 1.0 / (8_f64).ln(),
            distance_metric: DistanceMetric::Cosine,
            flat_threshold: None,
            auto_tune: true,
            ..HnswConfig::default()
        };
        let a = CPIndex::new_with_config(cfg.clone());
        cfg.auto_tune = true;
        let b = CPIndex::new_with_config(cfg);

        a.auto_tune_state.set_ef_instance(300);
        b.auto_tune_state.set_ef_instance(20);
        assert_eq!(a.auto_tune_state.ef(), 300);
        assert_eq!(b.auto_tune_state.ef(), 20);

        for i in 0u128..6 {
            let angle = i as f32 * std::f32::consts::TAU / 6.0;
            a.add(
                i,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![angle.cos(), angle.sin()]),
                0,
            )
            .expect("insert");
        }
        let all = FilterBitset::all_set();
        let res = a.search_nearest_with_ef(&[1.0, 0.0], &all, 3, None, DistanceMetric::Cosine, 32);
        assert_eq!(res.len(), 3);
        assert_eq!(a.config.ef_search, 10, "ef override must not mutate config");

        // Regression guard: an un-activated instance still honors global
        // `AutoTune::set_ef`, and mutating instance A never affects B.
        let prev_global = crate::index::auto_tune::AutoTune::current_ef();
        crate::index::auto_tune::AutoTune::set_ef(77);
        assert_eq!(a.auto_tune_state.ef_if_active(), Some(300));
        assert_eq!(b.auto_tune_state.ef_if_active(), Some(20));
        let c = CPIndex::new_with_config(HnswConfig {
            auto_tune: true,
            ef_search: 10,
            ..HnswConfig::default()
        });
        assert_eq!(c.auto_tune_state.ef_if_active(), None);
        assert_eq!(
            c.auto_tune_state
                .ef_if_active()
                .unwrap_or_else(crate::index::auto_tune::AutoTune::current_ef),
            77
        );
        crate::index::auto_tune::AutoTune::set_ef(prev_global);
    }
}
