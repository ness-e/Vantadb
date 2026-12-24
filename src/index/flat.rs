// ponytail: distance invariants / sorted-candidate unwraps; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::index::distance::calculate_similarity;
use crate::node::{DistanceMetric, FilterBitset, NodeFlags, VectorRepresentations};
use std::sync::Mutex;

/// ponytail: full DashMap O(n) scan is by design — only called when
/// `flat_threshold` (default 10000) bounds the node count. For larger
/// datasets the HNSW path handles search without iterating all nodes.
pub(crate) fn flat_search(
    nodes: &dashmap::DashMap<u128, super::graph::HnswNode>,
    query_vec: &[f32],
    query_mask: &FilterBitset,
    top_k: usize,
    metric: crate::node::DistanceMetric,
) -> Vec<(u128, f32)> {
    let query_inv_norm = if metric == DistanceMetric::Cosine {
        let norm = crate::index::f32_l2_norm(query_vec);
        if norm > f32::EPSILON {
            Some(1.0 / norm)
        } else {
            None
        }
    } else {
        None
    };

    let mut results: Vec<(u128, f32)> = nodes
        .iter()
        .filter(|entry| {
            let node = entry.value();
            (node.flags & NodeFlags::TOMBSTONE) == 0
                && (query_mask.is_all_set() || node.bitset.matches_mask(query_mask))
                && !node.vec_data.is_none()
        })
        .map(|entry| {
            let id = *entry.key();
            let node = entry.value();
            let sim = match (&node.vec_data, metric, query_inv_norm) {
                (VectorRepresentations::Full(v), DistanceMetric::Cosine, Some(q_inv))
                    if node.inv_cached_norm > f32::EPSILON =>
                {
                    crate::index::cosine_sim_cached_norms(query_vec, q_inv, v, node.inv_cached_norm)
                }
                _ => calculate_similarity(query_vec, None, None, None, &node.vec_data, metric),
            };
            (id, sim)
        })
        .collect();

    finalize_flat_results(&mut results, metric, top_k);
    results
}

/// Canonical order of the flat-scan results: higher score first, ties broken
/// by node id ascending.
///
/// FIND-1130: the id tie-break is what makes the top-k deterministic. The old
/// full `sort_unstable_by` left equal scores in an arbitrary order (and the
/// input order comes from a `DashMap` iteration, so it changed run to run).
/// This is the same order `NodeSimMin::Ord` gives the HNSW path
/// (`src/index/graph/types.rs`), so both paths now agree even on ties.
#[inline]
fn rank_flat_results(a: &(u128, f32), b: &(u128, f32)) -> std::cmp::Ordering {
    match super::graph::total_cmp_sim(b.1, a.1) {
        std::cmp::Ordering::Equal => a.0.cmp(&b.0),
        ord => ord,
    }
}

/// Order + trim the flat-scan results so they match the HNSW path exactly.
///
/// FIND-411:
/// - A candidate whose dimension differs from the query scores `NaN`; it is
///   not a candidate and is dropped (it used to score `0.0` — the *best*
///   possible Euclidean score — and outranked every valid candidate).
/// - Euclidean scores are converted from "negative squared distance" to
///   "negative distance", the same scale `search_nearest_with_metric`
///   returns for the HNSW path, so both paths report the same score for the
///   same candidate. The conversion is monotone, so it is applied before the
///   selection without changing which candidates survive.
/// - The ordering uses `total_cmp_sim` (NaN-aware) instead of `partial_cmp`
///   so a NaN can never be sorted to the front.
///
/// FIND-1130: only the best `top_k` are ordered (`select_nth_unstable_by`,
/// average O(n), then a sort of k elements) instead of sorting every score
/// (O(n log n)). "Identical results" means: the same score multiset as the
/// old full sort (which ids landed on a tie at the top-k boundary was never
/// specified), returned in a total order pinned by [`rank_flat_results`]
/// (score DESC, id ASC) instead of the old unspecified order.
/// `top_k == 0` yields an empty result on every call path.
fn finalize_flat_results(
    results: &mut Vec<(u128, f32)>,
    metric: crate::node::DistanceMetric,
    top_k: usize,
) {
    results.retain(|(_, score)| !score.is_nan());
    if metric == crate::node::DistanceMetric::Euclidean {
        for entry in results.iter_mut() {
            entry.1 = crate::index::euclidean_score_from_similarity(entry.1);
        }
    }
    if top_k == 0 {
        // Same answer as the selection below, without partitioning for it.
        results.clear();
        return;
    }
    if top_k < results.len() {
        // After the partial selection, [0..top_k] holds the top_k best under
        // the total order; the rest is discarded. The element at `top_k`
        // itself is the (top_k+1)-th best and is dropped by the truncate.
        results.select_nth_unstable_by(top_k, rank_flat_results);
        results.truncate(top_k);
    }
    results.sort_unstable_by(rank_flat_results);
}

/// A simple brute-force (flat) index that stores vectors in a `Vec` and
/// linearly scans all entries on every search.
///
/// Used for small datasets where index construction overhead outweighs
/// the benefit of approximate search.
pub struct FlatIndex {
    nodes: Mutex<Vec<FlatEntry>>,
    config: FlatConfig,
}

#[derive(Clone, Debug)]
pub struct FlatConfig {
    pub distance_metric: DistanceMetric,
}

#[derive(Clone)]
struct FlatEntry {
    id: u128,
    bitset: FilterBitset,
    vec: VectorRepresentations,
    inv_cached_norm: f32,
    #[allow(dead_code)]
    storage_offset: u64,
}

#[allow(dead_code)]
impl FlatIndex {
    pub fn new(distance_metric: DistanceMetric) -> Self {
        Self {
            nodes: Mutex::new(Vec::new()),
            config: FlatConfig { distance_metric },
        }
    }
}

impl crate::index::VecIndex for FlatIndex {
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
        // INVARIANT (B2b): `search` returns `Vec`, not `Result` (trait
        // `VecIndex`), so a poisoned lock recovers via `into_inner` instead of
        // panicking — same policy as `sync_ext`. Hot read path: zero-cost on
        // the happy path, no signature change.
        let nodes = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        let metric = self.config.distance_metric;

        let query_inv_norm = if metric == DistanceMetric::Cosine {
            let norm = crate::index::f32_l2_norm(query_vec);
            if norm > f32::EPSILON {
                Some(1.0 / norm)
            } else {
                None
            }
        } else {
            None
        };

        let mut results: Vec<(u128, f32)> = nodes
            .iter()
            .filter(|e| query_mask.is_all_set() || e.bitset.matches_mask(query_mask))
            .map(|e| {
                let sim = match (&e.vec, metric, query_inv_norm) {
                    (VectorRepresentations::Full(v), DistanceMetric::Cosine, Some(q_inv))
                        if e.inv_cached_norm > f32::EPSILON =>
                    {
                        crate::index::cosine_sim_cached_norms(
                            query_vec,
                            q_inv,
                            v,
                            e.inv_cached_norm,
                        )
                    }
                    _ => calculate_similarity(query_vec, None, None, None, &e.vec, metric),
                };
                (e.id, sim)
            })
            .collect();

        finalize_flat_results(&mut results, metric, top_k);
        results
    }

    fn add(
        &self,
        id: u128,
        bitset: FilterBitset,
        vec_data: VectorRepresentations,
        storage_offset: u64,
    ) -> crate::error::Result<()> {
        let inv_cached_norm = match &vec_data {
            VectorRepresentations::Full(v) => {
                let norm = crate::index::f32_l2_norm(v);
                if norm > f32::EPSILON {
                    1.0 / norm
                } else {
                    1.0
                }
            }
            _ => 1.0,
        };
        // B2b: poisoned lock is a real error on the write path — fail the
        // insert with `Runtime` so callers propagate with `?` instead of
        // persisting possibly-torn state under a panic.
        let mut nodes = self.nodes.lock().map_err(|_| {
            crate::error::Error::Runtime(crate::error::ChainedError::msg(
                "FlatIndex nodes lock poisoned",
            ))
        })?;
        if vec_data.is_none() {
            nodes.retain(|e| e.id != id);
            return Ok(());
        }
        if let Some(entry) = nodes.iter_mut().find(|e| e.id == id) {
            entry.bitset = bitset;
            entry.vec = vec_data;
            entry.inv_cached_norm = inv_cached_norm;
            entry.storage_offset = storage_offset;
        } else {
            nodes.push(FlatEntry {
                id,
                bitset,
                vec: vec_data,
                inv_cached_norm,
                storage_offset,
            });
        }
        Ok(())
    }

    fn estimate_memory_bytes(&self) -> usize {
        // INVARIANT (B2b): non-`Result` introspection — recover, don't panic.
        let nodes = self.nodes.lock().unwrap_or_else(|e| e.into_inner());
        let vec_bytes: usize = nodes
            .iter()
            .map(|e| match &e.vec {
                VectorRepresentations::Full(v) => v.len() * 4,
                VectorRepresentations::MmapFull(Some(m)) => m.len(),
                VectorRepresentations::Binary(b) => b.len() * 8,
                VectorRepresentations::Turbo(t) => t.len(),
                VectorRepresentations::SQ8(d, _) => d.len() + 4,
                VectorRepresentations::None => 0,
                VectorRepresentations::MmapFull(None) => 0,
            })
            .sum();
        nodes.len() * (16 + std::mem::size_of::<FilterBitset>() + std::mem::size_of::<u64>())
            + vec_bytes
            + std::mem::size_of::<FlatConfig>()
    }

    fn len(&self) -> usize {
        // INVARIANT (B2b): non-`Result` introspection — recover, don't panic.
        self.nodes.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    fn is_empty(&self) -> bool {
        // INVARIANT (B2b): non-`Result` introspection — recover, don't panic.
        self.nodes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    }
}

#[cfg(test)]
mod flat_tests {
    use super::*;
    use crate::index::VecIndex;

    /// FIND-1130 measurement control: the pre-change pipeline, verbatim (full
    /// sort of every score, then truncate). Kept only so the harness below can
    /// time both pipelines on the same data in the same run.
    fn finalize_full_sort_reference(
        results: &mut Vec<(u128, f32)>,
        metric: DistanceMetric,
        top_k: usize,
    ) {
        results.retain(|(_, score)| !score.is_nan());
        if metric == DistanceMetric::Euclidean {
            for entry in results.iter_mut() {
                entry.1 = crate::index::euclidean_score_from_similarity(entry.1);
            }
        }
        results.sort_unstable_by(|a, b| crate::index::graph::total_cmp_sim(b.1, a.1));
        results.truncate(top_k);
    }

    /// Refill the scratch buffer outside the timed region, run `f` `reps`
    /// times and return the mean.
    fn time_reps(
        base: &[(u128, f32)],
        reps: u32,
        mut f: impl FnMut(&mut Vec<(u128, f32)>),
    ) -> std::time::Duration {
        let mut scratch = base.to_vec();
        for _ in 0..2 {
            scratch.clear();
            scratch.extend_from_slice(base);
            f(&mut scratch);
        }
        let mut total = std::time::Duration::ZERO;
        for _ in 0..reps {
            scratch.clear();
            scratch.extend_from_slice(base);
            let start = std::time::Instant::now();
            f(&mut scratch);
            total += start.elapsed();
        }
        total / reps
    }

    /// FIND-1130 harness (ignored, release-only timing, not part of any gate).
    ///
    /// N is far above the default `flat_threshold` (10 000): below it the full
    /// sort is noise next to the distance computations, above it the sort is
    /// exactly what this task removes. Both columns run on the same scores in
    /// the same process, alternating order, min over rounds, so the delta is
    /// the bounded selection alone and not warm-cache bias.
    ///
    /// `cargo test --release -p vantadb --lib -- flat_topk_measurement --ignored --nocapture`
    #[test]
    #[ignore = "measurement harness (release-only timing): run with --release --ignored --nocapture"]
    fn flat_topk_measurement_large_n() {
        const N: usize = 1_000_000;
        const K: usize = 10;
        const REPS: u32 = 5;

        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        // 10k buckets -> heavy ties, like quantised similarities; every 97th
        // score is NaN so the retain is part of both pipelines.
        let scores: Vec<(u128, f32)> = (0..N as u128)
            .map(|id| {
                let raw = (next() % 10_000) as f32 / 10_000.0;
                (id, if id % 97 == 0 { f32::NAN } else { raw })
            })
            .collect();

        let (mut old, mut new) = (std::time::Duration::MAX, std::time::Duration::MAX);
        for round in 0..3 {
            let time_old = || {
                time_reps(&scores, REPS, |results| {
                    finalize_full_sort_reference(results, DistanceMetric::Cosine, K)
                })
            };
            let time_new = || {
                time_reps(&scores, REPS, |results| {
                    finalize_flat_results(results, DistanceMetric::Cosine, K)
                })
            };
            // Alternate which column runs first so warm caches do not favour
            // one of them.
            let (round_old, round_new) = if round % 2 == 0 {
                (time_old(), time_new())
            } else {
                let new_first = time_new();
                (time_old(), new_first)
            };
            old = old.min(round_old);
            new = new.min(round_new);
        }

        // Same score multiset: the selection changes only the order among
        // equal scores, never which candidates survive (the old order among
        // ties was arbitrary, so the ids are not comparable).
        let mut old_results = scores.clone();
        finalize_full_sort_reference(&mut old_results, DistanceMetric::Cosine, K);
        let mut new_results = scores.clone();
        finalize_flat_results(&mut new_results, DistanceMetric::Cosine, K);
        assert_eq!(
            sorted_score_bits(&old_results),
            sorted_score_bits(&new_results)
        );

        println!("\nFIND-1130 flat top-k: N={N} k={K} reps={REPS} (min over 3 rounds)");
        println!("  full sort (before):    {old:?}");
        println!(
            "  bounded top-k (after): {new:?}  ({:.2}x)",
            old.as_secs_f64() / new.as_secs_f64()
        );
    }

    #[test]
    fn test_flat_index_empty() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        let results = idx.search(
            &[1.0, 0.0],
            &FilterBitset::all_set(),
            5,
            None,
            DistanceMetric::Cosine,
        );
        assert!(results.is_empty());
        assert!(idx.is_empty());
        assert_eq!(idx.len(), 0);
    }

    #[test]
    fn test_flat_index_basic_search() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        let _ = idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0, 0.0]),
            0,
        );
        let _ = idx.add(
            2,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![0.0, 1.0, 0.0]),
            0,
        );

        let results = idx.search(
            &[1.0, 0.0, 0.0],
            &FilterBitset::all_set(),
            5,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 1, "most similar should be id=1");
        assert!(results[0].1 > results[1].1, "scores descending");
    }

    #[test]
    fn test_flat_index_topk_limits() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        for i in 0..10u128 {
            let _ = idx.add(
                i,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![i as f32, 0.0, 0.0]),
                0,
            );
        }
        let results = idx.search(
            &[0.0, 0.0, 0.0],
            &FilterBitset::all_set(),
            3,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_flat_index_bitset_filter() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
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
    fn test_flat_index_euclidean() {
        let idx = FlatIndex::new(DistanceMetric::Euclidean);
        let _ = idx.add(
            0,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![0.0, 0.0]),
            0,
        );
        let _ = idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![10.0, 10.0]),
            0,
        );

        let results = idx.search(
            &[0.0, 0.0],
            &FilterBitset::all_set(),
            2,
            None,
            DistanceMetric::Euclidean,
        );
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 0);
        for &(_, s) in &results {
            assert!(s <= 0.0, "Euclidean scores should be <= 0");
        }
    }

    // B2b RED: a poisoned `nodes` lock must surface as `Err` on the write
    // path (not a panic), so callers can propagate with `?`.
    #[test]
    fn add_returns_error_on_poisoned_lock() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = idx.nodes.lock().unwrap();
            panic!("poison the flat index lock");
        }));
        assert!(idx.nodes.is_poisoned());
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
    }

    #[test]
    fn test_find374_add_updates_existing_entry_deduplicating_id() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        let bs = FilterBitset::new();
        idx.add(
            1,
            bs.clone(),
            VectorRepresentations::Full(vec![1.0, 0.0]),
            0,
        )
        .unwrap();
        assert_eq!(idx.len(), 1);

        // Add again with the same id and a new vector: must update in-place, len() remains 1.
        idx.add(
            1,
            bs.clone(),
            VectorRepresentations::Full(vec![0.0, 1.0]),
            0,
        )
        .unwrap();
        assert_eq!(idx.len(), 1);

        // Searching should find id=1 with high similarity to [0.0, 1.0].
        let results = idx.search(
            &[0.0, 1.0],
            &FilterBitset::all_set(),
            5,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, 1);
        assert!((results[0].1 - 1.0).abs() < 1e-4);

        // Adding with VectorRepresentations::None should remove the entry.
        idx.add(1, bs, VectorRepresentations::None, 0).unwrap();
        assert_eq!(idx.len(), 0);
        assert!(idx.is_empty());
    }

    /// FIND-1130: the top-k used to be whatever `sort_unstable` left among
    /// equal scores (input order, which comes from a DashMap iteration). It is
    /// now pinned: score DESC, id ASC.
    #[test]
    fn finalize_pins_ties_by_id_ascending() {
        let mut results = vec![(5, 0.9), (3, 0.9), (9, 0.5), (1, 0.9), (7, 0.5)];
        finalize_flat_results(&mut results, DistanceMetric::Cosine, 2);
        assert_eq!(results, vec![(1, 0.9), (3, 0.9)]);
    }

    /// FIND-1130: end-to-end through `FlatIndex::search` with the ids added in
    /// DESCENDING order, so the old arbitrary order among ties (insertion
    /// order) differs from the pinned one.
    #[test]
    fn top_k_keeps_the_lowest_ids_when_scores_tie() {
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        for id in (1..=10u128).rev() {
            let vector = if id % 2 == 0 {
                vec![1.0, 0.0]
            } else {
                vec![0.0, 1.0]
            };
            idx.add(
                id,
                FilterBitset::new(),
                VectorRepresentations::Full(vector),
                0,
            )
            .unwrap();
        }
        let results = idx.search(
            &[1.0, 0.0],
            &FilterBitset::all_set(),
            3,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(
            results.iter().map(|r| r.0).collect::<Vec<_>>(),
            vec![2, 4, 6],
            "ties at 1.0 must be ordered by id ascending"
        );
        assert!(results.iter().all(|r| r.1 == 1.0));
    }

    /// Deterministic tie-heavy corpus with NaN, negative and signed-zero
    /// scores, so both metrics and every edge of the comparator are covered.
    fn deterministic_scores(n: usize) -> Vec<(u128, f32)> {
        let mut state = 0x0123_4567_89AB_CDEFu64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        (0..n as u128)
            .map(|id| {
                let raw = (next() % 1_000) as f32 / 1_000.0;
                let score = match id % 17 {
                    0 => f32::NAN,
                    1 => -raw,                // Euclidean-style negative scores
                    2 if id % 2 == 0 => -0.0, // total_cmp orders -0.0 before 0.0
                    2 => 0.0,
                    _ => raw,
                };
                (id, score)
            })
            .collect()
    }

    fn score_bits(results: &[(u128, f32)]) -> Vec<(u128, u32)> {
        results.iter().map(|&(id, s)| (id, s.to_bits())).collect()
    }

    /// Score multiset (ids ignored), ordered by the f32 total order.
    fn sorted_score_bits(results: &[(u128, f32)]) -> Vec<u32> {
        let mut scores: Vec<f32> = results.iter().map(|&(_, s)| s).collect();
        scores.sort_unstable_by(f32::total_cmp);
        scores.iter().map(|s| s.to_bits()).collect()
    }

    /// FIND-1130 acceptance: the bounded selection returns exactly the same
    /// scores as the full sort, and exactly the canonical top-k (score DESC,
    /// id ASC) for every top_k shape (0, 1, k<n, k==n, k>n) and both metrics.
    #[test]
    fn bounded_top_k_matches_the_full_sort_reference() {
        let input = deterministic_scores(1_013);
        for metric in [DistanceMetric::Cosine, DistanceMetric::Euclidean] {
            for top_k in [0usize, 1, 3, 10, 512, 1_012, 1_013, 1_014] {
                // The old pipeline: its score multiset is the contract, its
                // order among equal scores was arbitrary (unstable sort).
                let mut old = input.clone();
                finalize_full_sort_reference(&mut old, metric, top_k);

                let mut actual = input.clone();
                finalize_flat_results(&mut actual, metric, top_k);

                assert_eq!(
                    sorted_score_bits(&actual),
                    sorted_score_bits(&old),
                    "metric {metric:?} top_k {top_k}: same score multiset as the full sort"
                );

                // The exact top-k under the pinned total order (NaN dropped
                // and Euclidean converted first, as the pipeline does).
                let mut canonical = input.clone();
                finalize_full_sort_reference(&mut canonical, metric, usize::MAX);
                canonical.sort_unstable_by(rank_flat_results);
                canonical.truncate(top_k);
                assert_eq!(
                    score_bits(&actual),
                    score_bits(&canonical),
                    "metric {metric:?} top_k {top_k}: canonical order, ties by id ascending"
                );
            }
        }
    }

    /// FIND-1130: `top_k == 0` was short-circuited in `FlatIndex::search` but
    /// not in `flat_search` (which sorted every score to return nothing).
    /// Both call sites now return empty without the sort.
    #[test]
    fn top_k_zero_is_empty_on_both_flat_call_sites() {
        let index =
            crate::index::graph::CPIndex::new_with_config(crate::index::graph::HnswConfig {
                distance_metric: DistanceMetric::Euclidean,
                flat_threshold: None,
                ..Default::default()
            });
        index
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![1.0, 0.0]),
                0,
            )
            .unwrap();
        assert!(
            flat_search(
                &index.nodes,
                &[1.0, 0.0],
                &FilterBitset::all_set(),
                0,
                DistanceMetric::Euclidean,
            )
            .is_empty(),
            "flat_search must not do the work for top_k == 0"
        );

        let idx = FlatIndex::new(DistanceMetric::Cosine);
        idx.add(
            1,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0]),
            0,
        )
        .unwrap();
        assert!(idx
            .search(
                &[1.0, 0.0],
                &FilterBitset::all_set(),
                0,
                None,
                DistanceMetric::Cosine
            )
            .is_empty());
    }

    /// FIND-1130: N above the default `flat_threshold` (10 000, the point at
    /// which the engine starts preferring the HNSW path, `search/nearest.rs`):
    /// the bounded top-k must be exactly the prefix of the full ranking, ties
    /// included.
    #[test]
    fn flat_top_k_is_the_prefix_of_the_full_ranking_above_the_default_threshold() {
        const N: u128 = 20_000;
        let idx = FlatIndex::new(DistanceMetric::Cosine);
        {
            let mut nodes = idx.nodes.lock().unwrap();
            for id in 0..N {
                // 50 score buckets -> heavy ties.
                let x = ((id * 37) % 50) as f32 + 1.0;
                nodes.push(FlatEntry {
                    id,
                    bitset: FilterBitset::new(),
                    vec: VectorRepresentations::Full(vec![x, 1.0]),
                    inv_cached_norm: 1.0 / (x * x + 1.0).sqrt(),
                    storage_offset: 0,
                });
            }
        }
        let query = [1.0, 0.0];
        let full = idx.search(
            &query,
            &FilterBitset::all_set(),
            N as usize,
            None,
            DistanceMetric::Cosine,
        );
        assert_eq!(full.len(), N as usize);
        for top_k in [1usize, 10, 1_000] {
            let top = idx.search(
                &query,
                &FilterBitset::all_set(),
                top_k,
                None,
                DistanceMetric::Cosine,
            );
            assert_eq!(top.as_slice(), &full[..top_k], "top_k={top_k}");
        }
    }
}

/// FIND-411 — the vector dimension was never validated.
///
/// The distance kernels returned `0.0` for two vectors of different lengths,
/// which is the **best** possible Euclidean score: the mismatched candidate
/// outranked every valid one. The three index paths (flat scan, HNSW over
/// the vector store, HNSW over the inline vector data) also disagreed on
/// the score of the same candidate.
#[cfg(test)]
mod dimension_mismatch_tests {
    use super::*;
    use crate::index::graph::{CPIndex, HnswConfig};
    use crate::node::{DiskNodeHeader, NodeFlags};

    /// Tolerance for comparing two Euclidean scores.
    ///
    /// FIND-411 (O2): the three index paths score a candidate with
    /// **different** formulas — the flat scan and the HNSW traversal over the
    /// vector store use the per-element difference kernel, the HNSW
    /// traversal over the inline vector data uses the cached-norms identity.
    /// They are algebraically the same distance, so they must agree within
    /// the floating-point rounding, not bit-for-bit.
    const SCORE_TOLERANCE: f32 = 1e-5;

    /// Build an index holding one 3d node (id 1) and one 5d node (id 2).
    fn mixed_dimension_index() -> CPIndex {
        let index = CPIndex::new_with_config(HnswConfig {
            distance_metric: DistanceMetric::Euclidean,
            // force the HNSW path (the flat path is exercised separately)
            flat_threshold: None,
            ..HnswConfig::default()
        });
        index
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![0.0, 1.0, 0.0]),
                0,
            )
            .expect("3d node");
        index
            .add(
                2,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![1.0, 0.0, 0.0, 0.0, 0.0]),
                0,
            )
            .expect("5d node");
        index
    }

    #[test]
    fn flat_scan_drops_the_dimension_mismatched_candidate() {
        let index = mixed_dimension_index();
        let query = vec![1.0, 0.0, 0.0];

        let results = flat_search(
            &index.nodes,
            &query,
            &FilterBitset::all_set(),
            5,
            DistanceMetric::Euclidean,
        );

        assert_eq!(
            results.len(),
            1,
            "the 5d node is not a candidate for a 3d query"
        );
        assert_eq!(results[0].0, 1, "the 3d node must win");
        assert!(
            !results[0].1.is_nan(),
            "the surviving score must be a real number"
        );
    }

    #[test]
    fn flat_scan_and_hnsw_agree_on_the_same_corpus() {
        let index = mixed_dimension_index();
        let query = vec![1.0, 0.0, 0.0];
        let mask = FilterBitset::all_set();

        let flat = flat_search(&index.nodes, &query, &mask, 5, DistanceMetric::Euclidean);
        let hnsw = index.search_nearest(&query, None, None, &mask, 5, None);

        assert_eq!(
            flat.iter().map(|r| r.0).collect::<Vec<_>>(),
            hnsw.iter().map(|r| r.0).collect::<Vec<_>>(),
            "the flat scan and the HNSW traversal must rank the same candidates in the same order"
        );
        assert_eq!(flat.len(), hnsw.len());
        for (f, h) in flat.iter().zip(hnsw.iter()) {
            assert!(
                (f.1 - h.1).abs() <= SCORE_TOLERANCE,
                "the flat scan ({}) and the HNSW traversal ({}) must score the same candidate alike",
                f.1,
                h.1
            );
        }
    }

    /// Minimal in-memory `VectorStoreRef`: it serves the FULL vectors of the
    /// index as raw f32 bytes, the way the vector file does.
    struct TestVectorStore {
        bytes: Vec<u8>,
        headers: Vec<(u64, DiskNodeHeader)>,
    }

    impl crate::index_port::sealed::Sealed for TestVectorStore {}

    impl crate::index_port::VectorStoreRef for TestVectorStore {
        fn read_header(&self, offset: u64) -> Option<DiskNodeHeader> {
            self.headers
                .iter()
                .find(|(off, _)| *off == offset)
                .map(|(_, header)| *header)
        }

        fn mmap_bytes(&self) -> &[u8] {
            &self.bytes
        }
    }

    fn test_store(entries: &[(u128, u64, Vec<f32>)]) -> TestVectorStore {
        let mut bytes: Vec<u8> = Vec::new();
        let mut headers = Vec::new();
        for (id, offset, vector) in entries {
            let start = bytes.len();
            for value in vector {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            let mut header = DiskNodeHeader::new(*id);
            header.vector_offset = start as u64;
            header.vector_len = vector.len() as u32;
            header.flags = NodeFlags::VECTOR_KIND_FULL << NodeFlags::VECTOR_KIND_SHIFT;
            headers.push((*offset, header));
        }
        TestVectorStore { bytes, headers }
    }

    /// FIND-411 (O2): the HNSW traversal over the **vector store** is the
    /// third scoring formula (`src/index/search/layer.rs`) — it must agree
    /// with the flat scan and drop the dimension-mismatched candidate too.
    #[test]
    fn the_over_store_path_agrees_with_the_flat_scan() {
        let index = CPIndex::new_with_config(HnswConfig {
            distance_metric: DistanceMetric::Euclidean,
            flat_threshold: None,
            ..HnswConfig::default()
        });
        index
            .add(
                1,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![0.0, 1.0, 0.0]),
                0,
            )
            .expect("3d node");
        index
            .add(
                2,
                FilterBitset::new(),
                VectorRepresentations::Full(vec![1.0, 0.0, 0.0, 0.0, 0.0]),
                64,
            )
            .expect("5d node");

        let store = test_store(&[
            (1, 0, vec![0.0, 1.0, 0.0]),
            (2, 64, vec![1.0, 0.0, 0.0, 0.0, 0.0]),
        ]);

        let query = vec![1.0, 0.0, 0.0];
        let mask = FilterBitset::all_set();

        let flat = flat_search(&index.nodes, &query, &mask, 5, DistanceMetric::Euclidean);
        let over_store = index.search_nearest(&query, None, None, &mask, 5, Some(&store));

        assert_eq!(
            flat.iter().map(|r| r.0).collect::<Vec<_>>(),
            over_store.iter().map(|r| r.0).collect::<Vec<_>>(),
            "the over-store path must rank the same candidates in the same order"
        );
        assert_eq!(flat.len(), over_store.len());
        for (f, o) in flat.iter().zip(over_store.iter()) {
            assert!(
                (f.1 - o.1).abs() <= SCORE_TOLERANCE,
                "the flat scan ({}) and the over-store path ({}) must score the same candidate alike",
                f.1,
                o.1
            );
        }
    }
}
