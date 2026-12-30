use super::super::builder::Embedded;
use super::super::serialization::{
    is_scalar_indexable, matches_memory_filters, record_from_node, validate_vector_dimension,
    FIELD_EXPIRES_AT_MS,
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
/// measured match count exceeds `top_k.max(32)` by this margin (FIND-906).
///
/// The count is a measurement of the same namespace (see
/// [`Embedded::probe_candidates`]) but not a proof about `records.len()`:
/// `records_for_namespace` also drops nodes it cannot rebuild into a record. A
/// 4x margin keeps the claim "the probe could not have commuted" true against
/// that residual while still opening for any corpus where the filter matches a
/// meaningful slice.
const PROBE_SKIP_MARGIN: usize = 4;

/// What the derived payload index says about one namespace's filtered set —
/// the facts the probe would establish, read without hydrating a record
/// (FIND-915, FIND-916).
#[derive(Default)]
struct ProbeCandidates {
    /// Lower bound of records in THIS namespace carrying `(field, value)`.
    /// `>= window` when the scan stopped early, exact when it ran out.
    count: usize,
    /// The derived payload index exists, so `count` is a measurement rather
    /// than the zero that an absent index reports.
    index_ready: bool,
    /// Some record in the store carries a deadline. `record_from_node` drops a
    /// lazily-expired record (`is_alive`), while the index still holds its
    /// entry, so a count taken under a TTL overstates the live set.
    store_has_ttl: bool,
    /// The node ids behind `count`, present ONLY when the prefix scan ran out
    /// (so the set is complete, not truncated). For a single scalar `Eq` field
    /// the prefix is `namespace ‖ field ‖ value ‖ tag(key)` and its entries are
    /// written from the record's own metadata, so membership in this set IS
    /// `matches_memory_filters` — that is what lets the hydration loop skip a
    /// discarded candidate instead of materializing it (FIND-917).
    exact_ids: Option<Vec<u128>>,
}

/// How many index entries the gate may read to settle the decision.
///
/// Enough to clear BOTH commutation bounds — the cardinality one
/// (`top_k.max(32) * PROBE_SKIP_MARGIN`) and the selectivity one
/// (`EXACT_SCAN_SELECTIVITY_THRESHOLD * node_count`) — plus one, because both
/// are strict. Bounded by `max(128, 0.5 % of the corpus)`: at 10 000 nodes the
/// gate reads at most 129 entries, at 1 M at most 5 001. It never reads the
/// whole namespace, and an exhausted prefix reports an exact (small) count.
fn probe_scan_window(top_k: usize, node_count: usize) -> usize {
    let cardinality_bound = top_k.max(32) * PROBE_SKIP_MARGIN;
    let selectivity_bound = (crate::cost_estimator::EXACT_SCAN_SELECTIVITY_THRESHOLD
        * node_count as f32)
        .ceil() as usize;
    cardinality_bound.max(selectivity_bound) + 1
}

/// Is the O(namespace) selectivity probe of `vector_memory_search` provably
/// unable to change the outcome? (FIND-906, FIND-915, FIND-916)
///
/// The probe (`records_for_namespace`) hydrates and sorts EVERY record of the
/// namespace on every filtered query. It exists only to decide two things:
/// commute to `exact_scan` when the filtered set is tiny, and feed the
/// *measured* selectivity to `adaptive_ef_search`. Both are impossible — so the
/// hydration is pure loss — when all of these hold:
///
/// * `strategy == PostFilter`: that budget is `(top_k * 10).min(500)` and never
///   reads the measured selectivity, so the second use does not exist.
/// * the derived payload index is present and MEASURES this namespace: its
///   prefix is `namespace ‖ field ‖ value`, so the count is scoped to one
///   namespace by construction.
/// * no record carries a deadline: a lazily-expired record is still indexed but
///   is no longer rebuilt by `record_from_node`.
/// * `count > top_k.max(32) * PROBE_SKIP_MARGIN` and
///   `count >= EXACT_SCAN_SELECTIVITY_THRESHOLD * node_count`: the probe would
///   have found a set that clears both commutation bounds, so it would NOT have
///   commuted, and the namespace is not empty.
///
/// Skipping it then returns the same `top_k`, in the same order, with the same
/// scores.
///
/// Ceiling (declared, not silent): `count` is a count of INDEX ENTRIES, and an
/// entry can outlive the record it points at. Two sources, both narrow: a node
/// that carries `FIELD_NAMESPACE` but cannot be rebuilt into a record (the
/// entity case is excluded by the namespace prefix, this one is not), and — only
/// if `cardinality_stats` itself lost `FIELD_EXPIRES_AT_MS` to the cap of
/// `FIND-915`, which needs >100 distinct fields — a lazily-expired record. The
/// 4x margin absorbs the first; the second needs a store that is both very wide
/// and TTL-driven. Both cost recall only below `flat_threshold`, where the scan
/// is exact and the `FIND-596` short-page fallback still rescues the page.
fn filter_probe_is_wasteful(
    strategy: FilterStrategy,
    candidates: &ProbeCandidates,
    node_count: usize,
    top_k: usize,
) -> bool {
    strategy == FilterStrategy::PostFilter
        && candidates.index_ready
        && !candidates.store_has_ttl
        && candidates.count > top_k.max(32) * PROBE_SKIP_MARGIN
        && candidates.count as f32
            >= crate::cost_estimator::EXACT_SCAN_SELECTIVITY_THRESHOLD * node_count as f32
}

/// Reorder a ranked candidate window so the candidates the filter can keep come
/// first — or `None` when the probe could not settle which ones those are
/// (FIND-917).
///
/// The ANN window is ranked by score; a `PostFilter` then discards most of it,
/// but only after `get_many` has materialized it, so filling a page costs
/// `~1/selectivity` times the page in hydration. When the probe measured this
/// filter's exact id set, membership in that set IS `matches_memory_filters`
/// (one scalar `Eq` field, and the index prefix is namespace-scoped and written
/// from the record's own metadata), so the partition is a pure reordering of
/// WORK, not of the answer: every member keeps its rank order, and the
/// non-members follow in theirs, so the loop stops inside the head instead of
/// walking the window.
///
/// The tail is not decoration. The index is a measurement, not a proof — an
/// entry can outlive its record (the residual the `4x` margin covers). That
/// direction only yields false POSITIVES, which are hydrated and then dropped by
/// `matches_memory_filters` exactly as before. A false NEGATIVE would starve the
/// head, so the non-members are kept behind it and the result is `None`
/// whenever the set cannot fill the page on its own (`ids.len() < top_k`), which
/// leaves the caller on the un-partitioned rank order.
fn rank_by_filter_membership(
    candidates: &[(u128, f32)],
    probe: &ProbeCandidates,
    strategy: FilterStrategy,
    filter_count: usize,
    top_k: usize,
) -> Option<Vec<(u128, f32)>> {
    if strategy != FilterStrategy::PostFilter || filter_count != 1 {
        return None;
    }
    let ids = probe.exact_ids.as_ref()?;
    if ids.len() < top_k || candidates.len() <= top_k {
        return None;
    }
    let members: std::collections::HashSet<u128> = ids.iter().copied().collect();
    let mut ordered: Vec<(u128, f32)> = Vec::with_capacity(candidates.len());
    ordered.extend(
        candidates
            .iter()
            .copied()
            .filter(|(id, _)| members.contains(id)),
    );
    ordered.extend(
        candidates
            .iter()
            .copied()
            .filter(|(id, _)| !members.contains(id)),
    );
    Some(ordered)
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

    /// Measure one namespace's filtered set in the derived payload index — the
    /// same source `records_for_namespace` starts from — without hydrating or
    /// sorting a single record (FIND-915, FIND-916).
    ///
    /// The index key is `namespace ‖ field ‖ value ‖ tag(key)`, so a count taken
    /// here is scoped to ONE namespace by construction: a graph/entity node
    /// carries no namespace and can never sit under a namespace prefix
    /// (`PayloadIndex` is written only from `MemoryRecord`s), which is the
    /// condition `stats[FIELD_NAMESPACE].len() == 1` could only infer.
    ///
    /// An empty `ProbeCandidates` (count 0, `index_ready` false) means "this
    /// filter shape cannot be settled from the index" — multi-field filters
    /// multiply non-independent estimates, and a list value has no scalar
    /// prefix. The caller then keeps paying the probe.
    fn probe_candidates(
        &self,
        engine: &crate::storage::StorageEngine,
        namespace: &str,
        filters: &MemoryMetadata,
        window: usize,
    ) -> Result<ProbeCandidates> {
        let mut candidates = ProbeCandidates::default();
        if filters.len() != 1 {
            return Ok(candidates);
        }
        let Some((field, value)) = filters.iter().next() else {
            return Ok(candidates);
        };
        if !is_scalar_indexable(value) {
            return Ok(candidates);
        }
        candidates.store_has_ttl = engine
            .cache
            .cardinality_stats
            .read()
            .contains_key(FIELD_EXPIRES_AT_MS);
        let (ids, index_ready) =
            self.indexed_ids_by_filter(engine, namespace, field, value, 0, Some(window))?;
        candidates.count = ids.len();
        candidates.index_ready = index_ready;
        // FIND-917: a scan that stopped at `window` is truncated (the caller
        // only knows `count >= window`); a scan that ran out is the whole set,
        // and reusing it costs nothing — it is the same measurement the gate
        // already made.
        if index_ready && ids.len() < window {
            candidates.exact_ids = Some(ids);
        }
        Ok(candidates)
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
        // at 2 000 keys; the flat scan it was blamed on is 1 %). When the derived
        // payload index can settle the same decision it does so for free.
        //
        // FIND-915 / FIND-916: the decision used to be read from
        // `cardinality_stats`, which is (a) capped — `cap_cardinality` evicts the
        // field with the fewest distinct values, and `FIELD_NAMESPACE` has one,
        // so a store wide enough to cross 10 000 pairs lost the gate forever
        // (measured: 2 590 ms vs 18.8 ms at 10 000 keys) — and (b) namespace
        // blind, so "one namespace" had to be inferred from a field's presence,
        // an inference that entity nodes and lazily-expired records break. The
        // index answers both with a measurement instead.
        let node_count = engine.indexes.hnsw.load().node_count();
        // FIND-917: one probe, two readers. The gate below reads `count`; the
        // hydration loop further down reads `exact_ids` when the scan ran out.
        // Evaluating it twice would be a second prefix scan for the same answer.
        let probe = if filters.is_empty() {
            ProbeCandidates::default()
        } else {
            self.probe_candidates(
                &engine,
                namespace,
                filters,
                probe_scan_window(top_k, node_count),
            )?
        };
        let probe_is_wasteful =
            !filters.is_empty() && filter_probe_is_wasteful(strategy, &probe, node_count, top_k);
        let (matching_records, real_selectivity) = if !filters.is_empty() && !probe_is_wasteful {
            let records = self.records_for_namespace(namespace, filters)?;
            if records.is_empty() {
                return Ok(Vec::new());
            }

            let total_population = node_count;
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
            // FIND-917: `candidates` is already ranked by score, but the old
            // loop hydrated ALL of them (`get_many` over the whole budget
            // window — 40x the page once the x4 fusion and the x10 PostFilter
            // multiply) and then kept `top_k`. Measured on the soak shape:
            // 7.40 ms of 10.61 ms (70 %) went to `get_many` at window 400 to
            // return 10 rows. Hydrating in rank order and stopping as soon as
            // the page is full cannot change the result — the candidates are
            // visited in the same order, only the ones after the fill point are
            // no longer read — and it caps the hydration at what the page
            // actually needs.
            //
            // FIND-917 (residue): rank order alone still hydrates ~1/selectivity
            // times the page, because a PostFilter discards most of the window
            // AFTER paying to materialize it. When the probe measured this
            // filter's exact id set, membership in it IS the predicate, so the
            // discarded candidates can be skipped instead of hydrated: the same
            // candidates pass, in the same order, and only the ones the page
            // never reaches are left unread.
            const HYDRATE_CHUNK_MIN: usize = 8;
            let chunk = top_k.max(HYDRATE_CHUNK_MIN);
            let ordered =
                rank_by_filter_membership(&candidates, &probe, strategy, filters.len(), top_k);
            let ranked: &[(u128, f32)] = ordered.as_deref().unwrap_or(candidates.as_slice());
            let mut cursor = 0;
            while hits.len() < top_k && cursor < ranked.len() {
                let end = (cursor + chunk).min(ranked.len());
                let chunk_ids: Vec<u128> = ranked[cursor..end].iter().map(|(id, _)| *id).collect();
                let node_map: std::collections::HashMap<u128, UnifiedNode> = engine
                    .get_many(&chunk_ids)?
                    .into_iter()
                    .map(|n| (n.id, n))
                    .collect();
                for (node_id, raw_score) in &ranked[cursor..end] {
                    if hits.len() >= top_k {
                        break;
                    }
                    if let Some(node) = node_map.get(node_id) {
                        if let Some(record) = record_from_node(node) {
                            // For both InFilter and PostFilter, check namespace and exact filters.
                            // InFilter's Bloom bitset prunes non-matching nodes during graph search,
                            // while matches_memory_filters eliminates Bloom false positives.
                            let passes = record.namespace == *namespace
                                && matches_memory_filters(&record, filters);
                            if passes {
                                hits.push(MemorySearchHit {
                                    score: *raw_score,
                                    record,
                                    explanation: None,
                                });
                            }
                        }
                    }
                }
                cursor = end;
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
    use crate::node::{DistanceMetric, FieldValue};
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
        assert_eq!(engine.indexes.hnsw.load().node_count(), 500);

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

    /// FIND-906/915/916: the skip is conservative, not "equivalent". Every
    /// shape where the count is not a measurement of THIS namespace must keep
    /// the probe.
    #[test]
    fn test_filter_probe_is_wasteful_is_conservative() {
        let ready = |count: usize| ProbeCandidates {
            count,
            index_ready: true,
            store_has_ttl: false,
            ..Default::default()
        };

        // The measured shape: one namespace, 10 000 rows, filter matches all,
        // top_k 10 → the probe cannot commute and PostFilter never reads the
        // measured ratio. 10 000 > 32 * 4 margin.
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(10_000),
            10_000,
            10
        ));

        // No derived index (or an unmaintained one): nothing was measured, so
        // the probe is never skipped (H1 of the P2-01 review still holds).
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ProbeCandidates {
                count: 10_000,
                index_ready: false,
                store_has_ttl: false,
                ..Default::default()
            },
            10_000,
            10
        ));

        // Any record with a deadline: a lazily-expired record is still indexed
        // but no longer rebuilt, so the count overstates the live set.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ProbeCandidates {
                count: 10_000,
                index_ready: true,
                store_has_ttl: true,
                ..Default::default()
            },
            10_000,
            10
        ));

        // InFilter reads the measured selectivity for `adaptive_ef_search`.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::InFilter,
            &ready(10_000),
            10_000,
            10
        ));

        // Below the exact-scan threshold the commutation must stay reachable:
        // 0.4 % of 100 000 is 400 rows, so 399 keep the probe and 500 clear it.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(399),
            100_000,
            10
        ));
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(500),
            100_000,
            10
        ));

        // The margin is what protects the bound: at top_k 10 the bound is 128,
        // so 128 rows are NOT enough and 129 are (4x margin over 32).
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(128),
            300,
            10
        ));
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(129),
            300,
            10
        ));

        // A tiny corpus never qualifies, whatever the selectivity.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(30),
            30,
            10
        ));

        // The bound tracks `top_k`: with top_k 50 the floor is 50 and the
        // margin puts the bound at 200, so 128 rows no longer clear it.
        assert!(!filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(128),
            300,
            50
        ));
        assert!(filter_probe_is_wasteful(
            FilterStrategy::PostFilter,
            &ready(201),
            300,
            50
        ));
    }

    /// FIND-915/916: the window the gate pays for is bounded and tracks what it
    /// must prove — enough entries to clear both commutation bounds, never the
    /// whole namespace.
    #[test]
    fn test_probe_scan_window_is_bounded() {
        // Small store: the cardinality bound dominates (32 * 4 + 1).
        assert_eq!(probe_scan_window(10, 300), 129);
        // 10 000 rows: 0.5 % is 50, still under the cardinality bound.
        assert_eq!(probe_scan_window(10, 10_000), 129);
        // 1 M rows: the selectivity bound dominates (0.5 % = 5 000).
        assert_eq!(probe_scan_window(10, 1_000_000), 5_001);
        // The window is always strictly above the cardinality bound, or the
        // gate could never see `count > bound`.
        for top_k in [1usize, 10, 32, 50, 500] {
            for nodes in [0usize, 1, 1_000, 100_000] {
                assert!(
                    probe_scan_window(top_k, nodes) > top_k.max(32) * PROBE_SKIP_MARGIN,
                    "window must clear the cardinality bound (top_k={top_k}, nodes={nodes})"
                );
            }
        }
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

        // The test only covers the skip if the gate really opens for this
        // shape (otherwise the probe is kept and the search is the old path,
        // which would pass this assertion vacuously).
        assert!(
            gate_is_open(&db, namespace, &filters, 5),
            "the gate must open for 250 matching records of one namespace"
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

    // ── FIND-915 / FIND-916: the gate reads the index, not the capped stats ──

    /// Is the probe-skip gate open for this namespace+filter? Mirrors the call
    /// `vector_memory_search` makes, so a test can assert the decision instead
    /// of inferring it from latency.
    fn gate_is_open(
        db: &Embedded,
        namespace: &str,
        filters: &MemoryMetadata,
        top_k: usize,
    ) -> bool {
        let engine = db.engine_handle().expect("engine handle");
        let node_count = engine.indexes.hnsw.load().node_count();
        let candidates = db
            .probe_candidates(
                &engine,
                namespace,
                filters,
                probe_scan_window(top_k, node_count),
            )
            .expect("index count");
        filter_probe_is_wasteful(FilterStrategy::PostFilter, &candidates, node_count, top_k)
    }

    /// Insert `n` records in one namespace; `matching` of them carry the filter.
    fn fill_tagged(db: &Embedded, namespace: &str, n: usize, matching: usize) {
        for i in 0..n {
            let mut meta = MemoryMetadata::new();
            meta.insert(
                "tag".into(),
                Value::String(if i < matching { "wide" } else { "narrow" }.into()),
            );
            let v: Vec<f32> = (0..8)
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
                vector: Some(v),
                ..Default::default()
            })
            .expect("put record");
        }
    }

    fn wide_filter() -> MemoryMetadata {
        let mut filters = MemoryMetadata::new();
        filters.insert("tag".into(), Value::String("wide".into()));
        filters
    }

    /// FIND-915: `cap_cardinality` evicts `FIELD_NAMESPACE` once the store
    /// crosses 10 000 pairs, which closed the gate forever. The gate must not
    /// read that map, so poisoning it must not move the decision OR the page.
    #[test]
    fn f915_evicting_field_namespace_does_not_close_the_gate() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "f915_cap";
        fill_tagged(&db, namespace, 300, 250);

        let engine = db.engine_handle().expect("engine handle");
        assert!(
            gate_is_open(&db, namespace, &wide_filter(), 10),
            "sanity: the gate opens for 250 matching records"
        );

        // The cap's exact effect, applied by hand (deterministic, no 11 000
        // pairs needed): the namespace field leaves the map.
        engine
            .cache
            .cardinality_stats
            .write()
            .remove(crate::sdk::serialization::FIELD_NAMESPACE);
        assert!(!engine
            .cache
            .cardinality_stats
            .read()
            .contains_key(crate::sdk::serialization::FIELD_NAMESPACE));

        assert!(
            gate_is_open(&db, namespace, &wide_filter(), 10),
            "FIND-915: the eviction must not close the gate — it no longer reads it"
        );

        // And the page is still the exact top-10 of the filtered set.
        let query: Vec<f32> = (0..8).map(|d| 0.1 * (d as f32 + 1.0)).collect();
        let hits = db
            .vector_memory_search(
                namespace,
                &query,
                &wide_filter(),
                10,
                DistanceMetric::Cosine,
                None,
            )
            .expect("filtered search");
        assert_eq!(hits.len(), 10);
        assert!(hits
            .iter()
            .all(|h| h.record.metadata.get("tag") == Some(&Value::String("wide".into()))));
    }

    /// FIND-916 (hole 1): an entity node shares the filter's field name but has
    /// no namespace, so `bump_cardinality` counted it while `record_from_node`
    /// discarded it — the old gate saw 150 matches where 100 records exist and
    /// opened, skipping a probe that would have commuted to `exact_scan`.
    #[test]
    fn f916_entity_nodes_sharing_the_filter_field_do_not_open_the_gate() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "f916_entity";
        // 100 matching records: below the 128 bound, so the probe would have
        // commuted to exact_scan.
        fill_tagged(&db, namespace, 100, 100);

        let engine = db.engine_handle().expect("engine handle");
        // 50 entity nodes (no FIELD_NAMESPACE, no vector) carrying tag=wide.
        for i in 0..50u128 {
            let mut node = UnifiedNode::new(900_000 + i);
            node.relational
                .insert("tag".into(), FieldValue::String("wide".into()));
            engine.insert(&node).expect("entity insert");
        }

        // The OLD input: the capped stats sum the entities in.
        let stats = engine.cache.cardinality_stats.read();
        let freq = *stats
            .get("tag")
            .and_then(|m| m.get("wide"))
            .expect("tag=wide is tracked");
        assert!(
            freq > 32 * PROBE_SKIP_MARGIN,
            "the fixture must reproduce the defect: stats see {freq} matches"
        );
        drop(stats);

        assert!(
            !gate_is_open(&db, namespace, &wide_filter(), 10),
            "FIND-916: entity nodes must not open the gate — the index prefix is \
             namespace-scoped and they are not in it"
        );
    }

    /// FIND-916 (hole 2): `record_from_node` applies lazy TTL, so the probe
    /// never counts an expired record; the stats never decrement, so `freq`
    /// did. A store where most matches are expired must keep the gate closed.
    #[test]
    fn f916_expired_records_do_not_open_the_gate() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "f916_ttl";
        // 150 matches, all with a 1 ms deadline: expired by the time we search.
        for i in 0..150 {
            let mut meta = MemoryMetadata::new();
            meta.insert("tag".into(), Value::String("wide".into()));
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("k{i:04}"),
                payload: format!("doc {i}"),
                metadata: meta,
                vector: Some(vec![0.1 * (i as f32 + 1.0), 0.2, 0.3]),
                ttl_ms: Some(1),
                ..Default::default()
            })
            .expect("put record");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));

        let engine = db.engine_handle().expect("engine handle");
        assert!(
            engine
                .cache
                .cardinality_stats
                .read()
                .contains_key(FIELD_EXPIRES_AT_MS),
            "the fixture must carry a deadline, or the TTL condition is moot"
        );
        assert!(
            !gate_is_open(&db, namespace, &wide_filter(), 10),
            "FIND-916: expired records overstate the count, so the gate stays closed"
        );
    }

    /// FIND-917: with a single scalar `Eq` filter the probe has already measured
    /// the exact id set, and membership in it IS the predicate — so the hydration
    /// loop partitions the window instead of materializing all of it. The page
    /// must NOT move: this asserts it against the exact top-k of the filtered set,
    /// key by key, score by score, in rank order.
    #[test]
    fn f917_membership_partition_keeps_the_page_identical() {
        let db = connect(":memory:").expect("in-memory db open");
        let namespace = "f917_partition";
        let tags = ["s1", "s2", "s3", "s4", "s5"];
        let query = vec![1.0, 0.0, 0.0, 0.0];
        let mut expected: Vec<(String, f32)> = Vec::new();

        // 100 records over 5 tags: `s1` matches 20 (selectivity 0.2, the
        // PostFilter band) and 20 < probe_scan_window, so the probe's prefix
        // scan exhausts and its id set is complete.
        for i in 0..100usize {
            let tag = tags[i % tags.len()];
            let vector = vec![
                1.0 - (i as f32) * 0.001,
                (i as f32) * 0.01,
                ((i % 7) as f32) * 0.05,
                0.25,
            ];
            let mut meta = MemoryMetadata::new();
            meta.insert("tag".into(), Value::String(tag.into()));
            db.put(MemoryInput {
                namespace: namespace.into(),
                key: format!("k{i:03}"),
                payload: format!("doc {i}"),
                metadata: meta,
                vector: Some(vector.clone()),
                ..Default::default()
            })
            .expect("put record");
            if tag == "s1" {
                expected.push((format!("k{i:03}"), cosine_sim_f32(&query, &vector)));
            }
        }
        expected.sort_by(|a, b| b.1.partial_cmp(&a.1).expect("finite scores"));

        let mut filters = MemoryMetadata::new();
        filters.insert("tag".into(), Value::String("s1".into()));

        let top_k = 10;
        let engine = db.engine_handle().expect("engine handle");
        let node_count = engine.indexes.hnsw.load().node_count();
        let probe = db
            .probe_candidates(
                &engine,
                namespace,
                &filters,
                probe_scan_window(top_k, node_count),
            )
            .expect("probe");
        let members: std::collections::HashSet<u128> = probe
            .exact_ids
            .as_ref()
            .expect("the prefix scan must exhaust: 20 < window")
            .iter()
            .copied()
            .collect();
        assert_eq!(members.len(), 20, "the filter matches 20 records");

        // The partition must put the whole member set in front, in the SAME
        // relative order, with the non-members behind it — the tail is what
        // keeps a starved head from losing hits.
        let ranked_window: Vec<(u128, f32)> = members.iter().copied().map(|id| (id, 0.0)).collect();
        assert!(ranked_window.len() >= top_k);
        let ordered =
            rank_by_filter_membership(&ranked_window, &probe, FilterStrategy::PostFilter, 1, top_k)
                .expect("the partition must engage for a scalar PostFilter");
        assert_eq!(
            ordered.len(),
            ranked_window.len(),
            "the tail is kept, never dropped"
        );

        // The page itself, against ground truth.
        let hits = db
            .vector_memory_search(
                namespace,
                &query,
                &filters,
                top_k,
                DistanceMetric::Cosine,
                None,
            )
            .expect("search");
        assert_eq!(hits.len(), top_k, "a full page");
        for (rank, hit) in hits.iter().enumerate() {
            assert_eq!(
                hit.record.key, expected[rank].0,
                "rank {rank}: same key (the partition must not reorder the page)"
            );
            assert!(
                (hit.score - expected[rank].1).abs() < 1e-5,
                "rank {rank}: score {} vs exact {}",
                hit.score,
                expected[rank].1
            );
        }
    }

    /// FIND-917: the partition only reorders work, so it must decline whenever it
    /// could starve the head — an index that cannot fill the page on its own, a
    /// window no bigger than the page, a multi-field filter with no single prefix,
    /// or a truncated scan that knows a lower bound rather than the set.
    #[test]
    fn f917_membership_partition_declines_when_it_cannot_help() {
        let probe = ProbeCandidates {
            count: 5,
            index_ready: true,
            store_has_ttl: false,
            exact_ids: Some(vec![1, 2, 3, 4, 5]),
        };
        let window: Vec<(u128, f32)> = (0..100u128).map(|id| (id, 0.0)).collect();

        assert!(
            rank_by_filter_membership(&window, &probe, FilterStrategy::PostFilter, 1, 10).is_none(),
            "5 ids cannot fill a page of 10: the head would be starved"
        );
        assert!(
            rank_by_filter_membership(&window, &probe, FilterStrategy::InFilter, 1, 5).is_none(),
            "InFilter already prunes during the walk"
        );
        assert!(
            rank_by_filter_membership(&window, &probe, FilterStrategy::PostFilter, 2, 5).is_none(),
            "a multi-field filter has no single prefix to test membership against"
        );
        assert!(
            rank_by_filter_membership(&window[..5], &probe, FilterStrategy::PostFilter, 1, 5)
                .is_none(),
            "a window no bigger than the page gains nothing"
        );

        let no_ids = ProbeCandidates {
            count: 60,
            index_ready: true,
            store_has_ttl: false,
            exact_ids: None,
        };
        assert!(
            rank_by_filter_membership(&window, &no_ids, FilterStrategy::PostFilter, 1, 5).is_none(),
            "a truncated prefix scan knows a lower bound, not the set"
        );
    }
}
