use super::super::builder::Embedded;
use super::super::serialization::{
    matches_memory_filters, record_from_node, validate_vector_dimension,
};
use super::super::types::*;
use crate::cost_estimator::{CostEstimator, FilterStrategy};
use crate::error::Result;
use crate::index::cosine_sim_f32;
use crate::node::UnifiedNode;
use std::sync::atomic::{AtomicU64, Ordering};

static TOTAL_VECTOR_SEARCHES: AtomicU64 = AtomicU64::new(0);
static BRUTE_FALLBACK_SEARCHES: AtomicU64 = AtomicU64::new(0);
static LAST_WARNED_TOTAL: AtomicU64 = AtomicU64::new(0);

/// Diagnostic function returning `(total_searches, brute_fallbacks, brute_fallback_ratio)` (TEC-04).
#[allow(dead_code)]
pub fn vector_search_fallback_stats() -> (u64, u64, f64) {
    let total = TOTAL_VECTOR_SEARCHES.load(Ordering::Relaxed);
    let fallbacks = BRUTE_FALLBACK_SEARCHES.load(Ordering::Relaxed);
    let ratio = if total > 0 {
        fallbacks as f64 / total as f64
    } else {
        0.0
    };
    (total, fallbacks, ratio)
}

/// Reset fallback statistics (useful for tests) (TEC-04).
#[allow(dead_code)]
pub fn reset_vector_search_fallback_stats() {
    TOTAL_VECTOR_SEARCHES.store(0, Ordering::Relaxed);
    BRUTE_FALLBACK_SEARCHES.store(0, Ordering::Relaxed);
    LAST_WARNED_TOTAL.store(0, Ordering::Relaxed);
}

/// Checks if fallback ratio > 5% after minimum 20 queries and logs a warning with rate limiting (TEC-04).
fn check_fallback_warning() {
    let total = TOTAL_VECTOR_SEARCHES.load(Ordering::Relaxed);
    let fallbacks = BRUTE_FALLBACK_SEARCHES.load(Ordering::Relaxed);
    if total >= 20 {
        let ratio = fallbacks as f64 / total as f64;
        if ratio > 0.05 {
            let last = LAST_WARNED_TOTAL.load(Ordering::Relaxed);
            if total.saturating_sub(last) >= 20 {
                LAST_WARNED_TOTAL.store(total, Ordering::Relaxed);
                tracing::warn!(
                    total,
                    fallbacks,
                    ratio,
                    "High brute-force fallback ratio in vector search: {:.2}% ({}/{} searches) exceeds 5% threshold; consider tuning HNSW ef_search or filters (TEC-04)",
                    ratio * 100.0,
                    fallbacks,
                    total
                );
            }
        }
    }
}

/// Safety factor on the commutation bound: the skip only happens when the
/// estimated match count exceeds `top_k.max(32)` by this margin (FIND-906).
///
/// The estimate is a measurement of the same population (see
/// [`CostEstimator::single_namespace_stats_population`]) but not a proof about
/// `records.len()`: `records_for_namespace` also drops nodes it cannot rebuild
/// into a record, and a `forget` that lands between the stats update and the
/// query moves the real count down. A 4x margin keeps the claim "the probe
/// could not have commuted" true against those residuals while still opening
/// for any corpus where the filter matches a meaningful slice.
const PROBE_SKIP_MARGIN: usize = 4;

/// Is the O(namespace) selectivity probe of `vector_memory_search` provably
/// unable to change the outcome? (FIND-906)
///
/// The probe (`records_for_namespace`) hydrates and sorts EVERY record of the
/// namespace on every filtered query. It exists only to decide two things:
/// commute to `exact_scan` when the filtered set is tiny, and feed the
/// *measured* selectivity to `adaptive_ef_search`. Both are impossible — so the
/// hydration is pure loss — when all of these hold:
///
/// * `strategy == PostFilter`: that budget is `(top_k * 10).min(500)` and never
///   reads the measured selectivity, so the second use does not exist.
/// * `stats_population` is `Some`: the cardinality stats describe EXACTLY the
///   population the probe would count (one namespace, one tracked scalar
///   field), so `est_sel * population` is a count of that same set.
/// * `est_sel >= EXACT_SCAN_SELECTIVITY_THRESHOLD`: the commutation needs the
///   ratio below that, and the estimate is at or above it.
/// * `est_sel * population > top_k.max(32) * PROBE_SKIP_MARGIN`: the estimated
///   match count clears the commutation's cardinality bound with margin.
///
/// Under those the probe would have found `real_sel >= 0.005` **and**
/// `records.len() > top_k.max(32)` — exactly the case in which the code does NOT
/// commute — and a non-empty namespace. Skipping it returns the same `top_k`,
/// in the same order, with the same scores. Any other combination keeps the
/// probe.
///
/// Ceiling (declared, not silent): the empty-result early return is not
/// re-checked. A stale stat (a `forget` that did not decrement, a TTL-expired
/// record that nobody purged, a graph node whose field happens to share the
/// filter's name — `bump_cardinality` counts those, `record_from_node` does
/// not) can make `est_sel` OVERSTATE the namespace's matching count, so a
/// query that the old code answered with `exact_scan` may take the ANN path.
/// Below `flat_threshold` the scan is exact and the `FIND-596` short-page
/// fallback still rescues the page, so recall is unchanged; above it, on a real
/// HNSW, the window is narrow (all four conditions plus a stale stat) but not
/// empty: cost and telemetry are always the worst case, recall below
/// `flat_threshold` only.
fn filter_probe_is_wasteful(
    strategy: FilterStrategy,
    est_sel: f32,
    stats_population: Option<usize>,
    top_k: usize,
) -> bool {
    let Some(population) = stats_population else {
        return false;
    };
    strategy == FilterStrategy::PostFilter
        && est_sel >= crate::cost_estimator::EXACT_SCAN_SELECTIVITY_THRESHOLD
        && est_sel * population as f32 > (top_k.max(32) * PROBE_SKIP_MARGIN) as f32
}

impl Embedded {
    /// Exact distance scan over a pre-filtered set of records (TEC-11 / Q11).
    ///
    /// Evaluates vector distance directly without traversing the HNSW graph,
    /// guaranteeing recall@k = 1.0 when candidate selectivity is very high (< 0.5%)
    /// or when candidate set is small (<= top_k.max(32)).
    fn exact_scan(
        &self,
        records: Vec<MemoryRecord>,
        query_vector: &[f32],
        top_k: usize,
        distance_metric: crate::node::DistanceMetric,
    ) -> Result<Vec<MemorySearchHit>> {
        let mut hits = Vec::with_capacity(top_k.min(records.len()));
        for record in records {
            let Some(vector) = record.vector.as_ref() else {
                continue;
            };
            if vector.len() != query_vector.len() {
                continue;
            }
            let score = match distance_metric {
                crate::node::DistanceMetric::Cosine => cosine_sim_f32(query_vector, vector),
                crate::node::DistanceMetric::Euclidean => {
                    -crate::index::euclidean_distance_squared_f32(query_vector, vector)
                }
                // Sparse search has its own brute-force path over sparse_vectors.
                crate::node::DistanceMetric::SparseDot => 0.0,
            };
            hits.push(MemorySearchHit {
                score,
                record,
                explanation: None,
            });
        }
        super::fusion::sort_hits(&mut hits);
        hits.truncate(top_k);

        // Feed search results into cache warmer co-access tracking
        if hits.len() >= 2 {
            let node_ids: Vec<u128> = hits.iter().map(|h| h.record.node_id).collect();
            if let Ok(cw_engine) = self.engine_handle() {
                cw_engine.cache.warmer.record_co_access(&node_ids);
            }
        }

        if distance_metric == crate::node::DistanceMetric::Euclidean {
            for hit in hits.iter_mut() {
                hit.score = -(-hit.score).max(0.0).sqrt();
            }
        }
        Ok(hits)
    }

    /// Pre-filter path: use `records_for_namespace` to fetch only records
    /// matching the filters, then brute-force vector similarity on the
    /// (typically small) result set.
    fn vector_memory_search_prefilter(
        &self,
        namespace: &str,
        query_vector: &[f32],
        filters: &MemoryMetadata,
        top_k: usize,
        distance_metric: crate::node::DistanceMetric,
    ) -> Result<Vec<MemorySearchHit>> {
        let records = self.records_for_namespace(namespace, filters)?;
        self.exact_scan(records, query_vector, top_k, distance_metric)
    }
    pub(super) fn vector_memory_search(
        &self,
        namespace: &str,
        query_vector: &[f32],
        filters: &MemoryMetadata,
        top_k: usize,
        distance_metric: crate::node::DistanceMetric,
        method: Option<crate::index::IndexType>,
    ) -> Result<Vec<MemorySearchHit>> {
        if query_vector.is_empty() || top_k == 0 {
            return Ok(Vec::new());
        }

        TOTAL_VECTOR_SEARCHES.fetch_add(1, Ordering::Relaxed);

        let engine = self.engine_handle()?;

        // FIND-411: the query vector must match the dimension of the vectors
        // held by the index. A mismatch used to be scored as a *perfect*
        // match (the distance kernels returned 0.0 for two vectors of
        // different lengths), so a malformed query silently returned the
        // worst candidates as the best ones.
        validate_vector_dimension(self.index_vector_dimension(&engine), query_vector.len())?;

        if !filters.is_empty() {
            crate::metrics::record_filtered_vector_query();
        }

        // ---- Selectivity-based strategy ----
        let estimator = CostEstimator::new(&engine);
        let strategy = estimator.select_filter_strategy(filters);

        // PreFilter: skip HNSW entirely, brute-force on the filtered subset.
        if strategy == FilterStrategy::PreFilter {
            return self.vector_memory_search_prefilter(
                namespace,
                query_vector,
                filters,
                top_k,
                distance_metric,
            );
        }

        // Active filters: inspect precalculated matching candidates and real selectivity.
        // If matching_ids.len() / total_population < 0.005 (0.5%) or matching_ids.len() <= top_k.max(32),
        // commute automatically to exact_scan without walking the HNSW graph (TEC-11 / Q11 Opción B+C).
        //
        // FIND-906: that inspection is O(namespace) — `records_for_namespace`
        // hydrates and sorts every record — and it ran on EVERY filtered query,
        // which is what made search linear in the corpus (85 % of a hybrid query
        // at 2 000 keys; the flat scan it was blamed on is 1 %). When the
        // planner's cardinality stats are a measurement of THIS namespace they
        // settle the decision for free; otherwise the probe is paid as always.
        let probe_is_wasteful = !filters.is_empty()
            && filter_probe_is_wasteful(
                strategy,
                estimator.joint_selectivity(filters),
                estimator.single_namespace_stats_population(filters),
                top_k,
            );
        let (matching_records, real_selectivity) = if !filters.is_empty() && !probe_is_wasteful {
            let records = self.records_for_namespace(namespace, filters)?;
            if records.is_empty() {
                return Ok(Vec::new());
            }

            let total_population = engine.hnsw.load().node_count();
            let real_sel = if total_population > 0 {
                records.len() as f32 / total_population as f32
            } else {
                0.0
            };

            if real_sel < crate::cost_estimator::EXACT_SCAN_SELECTIVITY_THRESHOLD
                || records.len() <= top_k.max(32)
            {
                return self.exact_scan(records, query_vector, top_k, distance_metric);
            }

            (Some(records), real_sel)
        } else {
            (None, 1.0)
        };

        // InFilter: build bitset from matching records → pass as query_mask.
        // PostFilter: keep ALL_BITSET (no pre-filter).
        let query_mask = match strategy {
            FilterStrategy::InFilter => self.bitset_from_filters(namespace, filters)?,
            _ => crate::node::ALL_BITSET.clone(),
        };

        // Short-circuit: no records match the filter → empty result.
        if query_mask.is_empty() {
            return Ok(Vec::new());
        }

        // InFilter uses adaptive ef_search tuned by selectivity; PostFilter uses standard budget.
        let budget = if strategy == FilterStrategy::InFilter {
            let base_ef = (top_k.saturating_mul(15)).min(750).max(top_k);
            let est_sel = estimator.joint_selectivity(filters);
            let selectivity = if real_selectivity < 1.0 {
                real_selectivity
            } else {
                est_sel
            };
            CostEstimator::adaptive_ef_search(base_ef, top_k, selectivity)
        } else {
            (top_k.saturating_mul(10)).min(500).max(top_k)
        };

        let candidates = {
            let index = engine.vec_index();
            // OLD-21: decide which index backend this query should route through
            // (Flat / IVF / HNSW). `select_index_strategy` returns the single
            // authority for the decision; the metric lets operators observe it.
            // A per-search `method` override (FEAT-04) takes precedence; without
            // one, `search_nearest` executes the matching backend internally via
            // the index's `flat_threshold` + `index_type`.
            let routing =
                method.unwrap_or_else(|| CostEstimator::new(&engine).select_index_strategy());
            crate::metrics::record_vector_index_routing(routing);
            // After LSM compaction, nodes may reside on any level (L0..L3).
            // Pass `None` to force HNSW to use inline vec_data for distance
            // computation — this is correct for all levels since `get()` later
            // resolves the packed offset to the right segment.
            match method {
                Some(m) => index.search_with_method(
                    m,
                    query_vector,
                    &query_mask,
                    budget,
                    distance_metric,
                )?,
                None => index.search(query_vector, &query_mask, budget, None, distance_metric),
            }
        };

        let mut hits = Vec::with_capacity(top_k);
        {
            let candidate_ids: Vec<u128> = candidates.iter().map(|(id, _)| *id).collect();
            let mut node_map: std::collections::HashMap<u128, UnifiedNode> =
                std::collections::HashMap::with_capacity(candidate_ids.len());
            for n in engine.get_many(&candidate_ids)? {
                node_map.insert(n.id, n);
            }
            for (node_id, raw_score) in candidates {
                if hits.len() >= top_k {
                    break;
                }
                if let Some(node) = node_map.get(&node_id) {
                    if let Some(record) = record_from_node(node) {
                        // For both InFilter and PostFilter, check namespace and exact filters.
                        // InFilter's Bloom bitset prunes non-matching nodes during graph search,
                        // while matches_memory_filters eliminates Bloom false positives.
                        let passes = record.namespace == *namespace
                            && matches_memory_filters(&record, filters);
                        if passes {
                            let score = raw_score;
                            hits.push(MemorySearchHit {
                                score,
                                record,
                                explanation: None,
                            });
                        }
                    }
                }
            }
        }

        // Brute-force fallback for PostFilter and InFilter.
        // PreFilter already handled above (no HNSW call).
        // When index pruning or strict query mask filtering yielded zero candidates,
        // ensure high recall by scanning the namespace directly.
        // Fall through to records_for_namespace + brute-force vector scan to guarantee recall.
        if hits.is_empty() && strategy != FilterStrategy::PreFilter && !query_vector.is_empty() {
            BRUTE_FALLBACK_SEARCHES.fetch_add(1, Ordering::Relaxed);
            if !filters.is_empty() {
                crate::metrics::record_brute_fallback_query();
            }
            crate::index::auto_tune::AutoTune::report_brute_fallback();
            check_fallback_warning();
            let records = match matching_records {
                Some(r) => r,
                None => self.records_for_namespace(namespace, filters)?,
            };
            hits = self.exact_scan(records, query_vector, top_k, distance_metric)?;
        // FIND-596: the index window can also come back *partial* — the
        // PostFilter (or InFilter bitset) discards most of the `budget`
        // candidates and `hits` lands short of `top_k` while more matching
        // records exist in the store. The old `is_empty()` trigger let that
        // short page through silently, dropping the rest of the recall.
        // Bound: the same cardinality/budget guard as the `is_empty()` path —
        // the scan runs over the filtered candidate space only
        // (`matching_records` when the selectivity probe already materialized
        // it, otherwise `records_for_namespace`) and `exact_scan` truncates
        // to `top_k`.
        } else if hits.len() < top_k
            && strategy != FilterStrategy::PreFilter
            && !query_vector.is_empty()
        {
            let records = match matching_records {
                Some(r) => r,
                None => self.records_for_namespace(namespace, filters)?,
            };
            // Cardinality guard: every ANN hit already belongs to the
            // filtered candidate space (same namespace + filter predicates),
            // so the exact scan is a deterministic superset of `hits`. When
            // vector-bearing candidates <= `hits.len()`, text-only records
            // cannot top the ANN window up — skip the scan and the fallback
            // telemetry: the short page is exhausted, not approximate.
            let vector_candidates = records.iter().filter(|r| r.vector.is_some()).count();
            if vector_candidates > hits.len() {
                BRUTE_FALLBACK_SEARCHES.fetch_add(1, Ordering::Relaxed);
                if !filters.is_empty() {
                    crate::metrics::record_brute_fallback_query();
                }
                crate::index::auto_tune::AutoTune::report_brute_fallback();
                check_fallback_warning();
                // Replace — do not merge: the exact top-k over the full
                // candidate space subsumes the partial ANN result, which
                // also deduplicates node IDs for free.
                hits = self.exact_scan(records, query_vector, top_k, distance_metric)?;
            } else {
                check_fallback_warning();
                crate::index::auto_tune::AutoTune::report_success();
            }
        } else if !hits.is_empty() {
            check_fallback_warning();
            crate::index::auto_tune::AutoTune::report_success();
        }

        // Feed search results into cache warmer co-access tracking
        if hits.len() >= 2 {
            let node_ids: Vec<u128> = hits.iter().map(|h| h.record.node_id).collect();
            engine.cache.warmer.record_co_access(&node_ids);
        }

        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::DistanceMetric;
    use crate::sdk::connect::connect;

    #[test]
    fn test_filtered_vector_search_exact_scan_low_selectivity() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "test_exact_scan";

        // Insert 500 records. Exactly 2 records have target metadata (`tag = "rare"`),
        // giving real selectivity 2 / 500 = 0.004 (0.4% < 0.5% threshold).
        let query_vec = vec![1.0, 0.0, 0.0, 0.0];

        // Target record 1: very close to query_vec
        let mut target_meta_1 = MemoryMetadata::new();
        target_meta_1.insert("tag".into(), Value::String("rare".into()));
        db.put(MemoryInput {
            namespace: namespace.into(),
            key: "target_1".into(),
            payload: "target document 1".into(),
            metadata: target_meta_1,
            vector: Some(vec![0.99, 0.01, 0.0, 0.0]),
            ..Default::default()
        })
        .expect("put target 1");

        // Target record 2: also close to query_vec
        let mut target_meta_2 = MemoryMetadata::new();
        target_meta_2.insert("tag".into(), Value::String("rare".into()));
        db.put(MemoryInput {
            namespace: namespace.into(),
            key: "target_2".into(),
            payload: "target document 2".into(),
            metadata: target_meta_2,
            vector: Some(vec![0.95, 0.05, 0.0, 0.0]),
            ..Default::default()
        })
        .expect("put target 2");

        // 498 distractor records with `tag = "common"` and orthogonal/different vectors
        for i in 0..498 {
            let mut common_meta = MemoryMetadata::new();
            common_meta.insert("tag".into(), Value::String("common".into()));
            let angle = (i as f32) * 0.01;
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("distractor_{i}"),
                payload: format!("distractor {i}"),
                metadata: common_meta,
                vector: Some(vec![0.0, 1.0, angle.sin(), angle.cos()]),
                ..Default::default()
            })
            .expect("put distractor");
        }

        // Verify total population in index is 500
        let engine = db.engine_handle().expect("engine handle");
        assert_eq!(engine.hnsw.load().node_count(), 500);

        // Search with filter for `tag = "rare"`
        let mut filters = MemoryMetadata::new();
        filters.insert("tag".into(), Value::String("rare".into()));

        let hits = db
            .vector_memory_search(
                namespace,
                &query_vec,
                &filters,
                5,
                DistanceMetric::Cosine,
                None,
            )
            .expect("vector search should succeed");

        // Selectivity is 2/500 = 0.4% (< 0.5% EXACT_SCAN_SELECTIVITY_THRESHOLD),
        // and matching candidate count (2) <= top_k.max(32) (32).
        // It must commute to exact_scan and return all matching records (recall@5 = 1.0).
        assert_eq!(hits.len(), 2, "must find exactly the 2 target records");
        let found_keys: std::collections::HashSet<String> =
            hits.iter().map(|h| h.record.key.clone()).collect();
        assert!(found_keys.contains("target_1"));
        assert!(found_keys.contains("target_2"));

        // All returned records must pass the filter
        for hit in &hits {
            assert_eq!(
                hit.record.metadata.get("tag"),
                Some(&Value::String("rare".into()))
            );
        }

        // Check ranking: target_1 is closer to query_vec than target_2
        assert_eq!(hits[0].record.key, "target_1");
        assert_eq!(hits[1].record.key, "target_2");
        assert!(hits[0].score > hits[1].score);
    }

    /// FIND-596: a PostFilter query whose ANN window comes back *partial*
    /// (non-empty but < top_k) must fall back to the exact scan over the
    /// filtered candidate space, not return the short page silently.
    ///
    /// Setup is tuned to make the window truncation deterministic:
    /// - 40 records match `tag = "rare"` in the namespace: 5 carry vectors,
    ///   35 are text-only. The 40-strong candidate set defeats the early
    ///   `exact_scan` gate (`records.len() <= top_k.max(32)`), and the
    ///   selectivity 40/140 = 0.29 (>= 0.10) picks PostFilter.
    /// - Of the 5 vector targets only `target_1` sits near the query; the
    ///   other 4 are orthogonal/opposite, so the budget-50 window fills with
    ///   `target_1` + 49 of 100 closer `tag = "other"` distractors.
    /// - With 105 indexed nodes (< flat_threshold 10k) the default route is
    ///   the Flat backend — an exact top-50 window — so the ANN stage yields
    ///   exactly 1 post-filtered hit on every run.
    #[test]
    fn test_post_filter_partial_ann_window_triggers_exact_fallback() {
        reset_vector_search_fallback_stats();

        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "test_postfilter_partial";
        let query_vec = vec![1.0, 0.0, 0.0, 0.0];

        let rare_meta = || {
            let mut meta = MemoryMetadata::new();
            meta.insert("tag".into(), Value::String("rare".into()));
            meta
        };

        // target_1: identical to the query — always the best ANN candidate.
        db.put(MemoryInput {
            namespace: namespace.into(),
            key: "target_1".into(),
            payload: "near target".into(),
            metadata: rare_meta(),
            vector: Some(vec![1.0, 0.0, 0.0, 0.0]),
            ..Default::default()
        })
        .expect("put target_1");

        // targets 2..5: orthogonal/opposite to the query (cosine <= 0), so
        // every distractor outranks them inside the budget-50 window.
        let far_vectors = [
            vec![0.0, 1.0, 0.0, 0.0],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
            vec![-1.0, 0.0, 0.0, 0.0],
        ];
        for (i, vector) in far_vectors.iter().enumerate() {
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("target_{}", i + 2),
                payload: format!("far target {}", i + 2),
                metadata: rare_meta(),
                vector: Some(vector.clone()),
                ..Default::default()
            })
            .expect("put far target");
        }

        // 35 text-only records also matching the filter: they inflate the
        // filtered candidate space past the early exact-scan gate but can
        // never be vector hits.
        for i in 0..35 {
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("rare_text_{i}"),
                payload: format!("rare text-only {i}"),
                metadata: rare_meta(),
                vector: None,
                ..Default::default()
            })
            .expect("put text-only rare");
        }

        // 100 distractors that fail the filter but sit inside the ANN window
        // (cosine ~0.998 — below target_1, above every far target).
        for i in 0..100 {
            let mut other_meta = MemoryMetadata::new();
            other_meta.insert("tag".into(), Value::String("other".into()));
            let skew = 0.05 + (i as f32) * 0.001;
            let norm = (1.0f32 + skew * skew).sqrt();
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("distractor_{i}"),
                payload: format!("distractor {i}"),
                metadata: other_meta,
                vector: Some(vec![1.0 / norm, skew / norm, 0.0, 0.0]),
                ..Default::default()
            })
            .expect("put distractor");
        }

        let mut filters = MemoryMetadata::new();
        filters.insert("tag".into(), Value::String("rare".into()));

        // Sanity: the query must actually take the PostFilter route — the
        // fallback under test only exists off that path.
        let engine = db.engine_handle().expect("engine handle");
        let strategy = CostEstimator::new(&engine).select_filter_strategy(&filters);
        assert_eq!(
            strategy,
            FilterStrategy::PostFilter,
            "test setup must select PostFilter (selectivity 40/140 ~ 0.29)"
        );

        let hits = db
            .vector_memory_search(
                namespace,
                &query_vec,
                &filters,
                5,
                DistanceMetric::Cosine,
                None,
            )
            .expect("vector search should succeed");

        // Without the fallback the ANN window surfaces only target_1.
        assert_eq!(
            hits.len(),
            5,
            "exact fallback must recover all 5 vector targets, not the partial window"
        );
        let found_keys: std::collections::HashSet<String> =
            hits.iter().map(|h| h.record.key.clone()).collect();
        for i in 1..=5 {
            assert!(
                found_keys.contains(&format!("target_{i}")),
                "missing target_{i} in {found_keys:?}"
            );
        }
        assert_eq!(hits[0].record.key, "target_1");
        for hit in &hits {
            assert_eq!(
                hit.record.metadata.get("tag"),
                Some(&Value::String("rare".into()))
            );
        }

        // TEC-04: the fallback must be counted.
        let (_, fallbacks, _) = vector_search_fallback_stats();
        assert_eq!(
            fallbacks, 1,
            "partial-window fallback must be telemetry-visible"
        );
    }

    #[test]
    fn test_vector_search_fallback_telemetry() {
        reset_vector_search_fallback_stats();

        let (total, fallbacks, ratio) = vector_search_fallback_stats();
        assert_eq!(total, 0);
        assert_eq!(fallbacks, 0);
        assert_eq!(ratio, 0.0);

        // Simulate recording 25 searches, with 2 falling back to brute-force
        // (ratio = 2 / 25 = 0.08 = 8% > 5%)
        for _ in 0..23 {
            TOTAL_VECTOR_SEARCHES.fetch_add(1, Ordering::Relaxed);
        }
        for _ in 0..2 {
            TOTAL_VECTOR_SEARCHES.fetch_add(1, Ordering::Relaxed);
            BRUTE_FALLBACK_SEARCHES.fetch_add(1, Ordering::Relaxed);
        }

        let (total, fallbacks, ratio) = vector_search_fallback_stats();
        assert_eq!(total, 25);
        assert_eq!(fallbacks, 2);
        assert!((ratio - 0.08).abs() < 1e-6);

        // Calling check_fallback_warning() executes rate-limited warning without panic
        check_fallback_warning();
        assert_eq!(LAST_WARNED_TOTAL.load(Ordering::Relaxed), 25);

        // Reset cleans it up
        reset_vector_search_fallback_stats();
        let (total_after, fallbacks_after, ratio_after) = vector_search_fallback_stats();
        assert_eq!(total_after, 0);
        assert_eq!(fallbacks_after, 0);
        assert_eq!(ratio_after, 0.0);
    }

    /// FIND-906: the skip is conservative, not "equivalent". Every shape where
    /// the estimate is not a count of THIS namespace must keep the probe.
    #[test]
    fn test_filter_probe_is_wasteful_is_conservative() {
        // The measured shape: one namespace, 10 000 rows, filter matches all,
        // top_k 10 → the probe cannot commute and PostFilter never reads the
        // measured ratio. 10 000 > 32 * 4 margin.
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(10_000),
            10
        ));

        // Multi-namespace store (or untracked/list-valued/single-field-mismatch
        // filter): the estimate is namespace-blind, so it is NOT a count of the
        // namespace → the probe is never skipped (H1 of the P2-01 review).
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            None,
            10
        ));

        // InFilter reads the measured selectivity for `adaptive_ef_search`.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::InFilter,
            0.05,
            Some(10_000),
            10
        ));

        // Below the exact-scan threshold the commutation must stay reachable.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            0.004,
            Some(100_000),
            10
        ));

        // The margin is what protects the bound: at top_k 10 the bound is 128,
        // so 128 rows are NOT enough and 129 are (4x margin over 32).
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(128),
            10
        ));
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(129),
            10
        ));

        // A tiny corpus never qualifies, whatever the selectivity.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(30),
            10
        ));

        // The bound tracks `top_k`: with top_k 50 the floor is 50 and the
        // margin puts the bound at 200, so 128 rows no longer clear it.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(128),
            50
        ));
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            1.0,
            Some(201),
            50
        ));
    }

    /// FIND-906: with the probe skipped, the returned page must still be the
    /// exact top-k of the filtered set (the invariant the equivalence claim
    /// rests on, asserted end-to-end against brute force).
    #[test]
    fn test_filter_probe_skip_returns_the_exact_top_k_of_the_filtered_set() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "probe_skip_topk";
        let dims = 8;
        let n = 300;
        let query: Vec<f32> = (0..dims).map(|d| 0.1 * (d as f32 + 1.0)).collect();

        // 250 rows carry the filtered value (0.83 selectivity → PostFilter),
        // 50 do not. Vectors are deterministic and distinct, so the top-k is
        // unique and a tie cannot hide a wrong answer.
        let mut truth: Vec<(String, f32)> = Vec::new();
        for i in 0..n {
            let wide = i < 250;
            let mut meta = MemoryMetadata::new();
            meta.insert(
                "tag".into(),
                Value::String(if wide { "wide" } else { "narrow" }.into()),
            );
            let v: Vec<f32> = (0..dims)
                .map(|d| {
                    let x = (i as f32) * 0.017 + (d as f32) * 0.271;
                    x.sin() + 0.5 * x.cos()
                })
                .collect();
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("k{i:04}"),
                payload: format!("doc {i}"),
                metadata: meta,
                vector: Some(v.clone()),
                ..Default::default()
            })
            .expect("put record");
            if wide {
                truth.push((format!("k{i:04}"), cosine_sim_f32(&query, &v)));
            }
        }

        let mut filters = MemoryMetadata::new();
        filters.insert("tag".into(), Value::String("wide".into()));

        // The test only covers the skip if the stats really describe this
        // namespace (otherwise the probe is kept and the search is the old
        // path, which would pass this assertion vacuously).
        let engine = db.engine_handle().expect("engine handle");
        let estimator = CostEstimator::new(&engine);
        assert_eq!(
            estimator.single_namespace_stats_population(&filters),
            Some(300),
            "cardinality stats must describe the single namespace of this store"
        );

        let hits = db
            .vector_memory_search(namespace, &query, &filters, 5, DistanceMetric::Cosine, None)
            .expect("filtered search");

        truth.sort_by(|a, b| b.1.total_cmp(&a.1));
        let expected: Vec<&str> = truth.iter().take(5).map(|(k, _)| k.as_str()).collect();
        let got: Vec<&str> = hits.iter().map(|h| h.record.key.as_str()).collect();

        assert_eq!(got, expected, "top-5 must be the exact top-5 of the filter");
        for (hit, (_, score)) in hits.iter().zip(truth.iter()) {
            assert!(
                (hit.score - score).abs() < 1e-5,
                "score of {} must match brute force",
                hit.record.key
            );
        }
        assert!(hits
            .iter()
            .all(|h| h.record.metadata.get("tag") == Some(&Value::String("wide".into()))));
    }
}
