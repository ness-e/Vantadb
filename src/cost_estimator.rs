//! Unified semantic cost estimation for query plans (COMP-028).
//!
//! Consolidates the cost/selectivity estimation logic that was previously
//! scattered across `governor.rs`, `planner.rs`, and `sdk/search/mod.rs` into a
//! single module. All estimates are derived from data already in memory
//! (`cardinality_stats`, `hnsw.nodes.len()`) — never from scans or index walks.
//!
//! Public API surface is unchanged: [`StorageEngine::get_estimated_selectivity`]
//! keeps its signature and delegates here (see `src/storage/engine/stats.rs`).
//! `FilterStrategy` moved from `sdk/search/mod.rs` as a `pub(crate)` type and is
//! not re-exported through any public API.

use crate::index::IndexType;
use crate::node::FieldValue;
use crate::query::{LogicalOperator, LogicalPlan, RelOp};
use crate::sdk::types::MemoryMetadata;
use crate::storage::StorageEngine;
use std::collections::HashMap;

/// Selectivity threshold below which **PreFilter** is chosen:
/// scan metadata → build bitset → brute-force vector search on the small subset.
/// Filters with selectivity below this value match < 1 % of rows.
const PREFILTER_THRESHOLD: f32 = 0.01;

/// Selectivity threshold below which direct **exact_scan** is chosen (TEC-11 / Q11):
/// linear exact distance evaluation on the candidate set bypassing HNSW traversal.
/// Filters with selectivity below this value match < 0.5 % of rows.
pub(crate) const EXACT_SCAN_SELECTIVITY_THRESHOLD: f32 = 0.005;

/// Dynamic ef_search auto-tuning based on filter selectivity (TEC-11 / Q11 Opción B+C).
///
/// - `s < EXACT_SCAN_SELECTIVITY_THRESHOLD` (< 0.5%): PreFilter / exact_scan path is optimal;
///   avoids HNSW graph traversal. Returns floor `top_k.max(16)`.
/// - `0.005 <= s < 0.10` (InFilter): Scales ef_search with sqrt(s / 0.10) to reduce sterile
///   graph walks while preserving recall, bounded by floor `top_k.max(16)` and ceiling `base_ef.max(top_k)`.
/// - `s >= 0.10` (PostFilter): Maintains `base_ef.max(top_k)` for full graph exploration.
pub(crate) fn adaptive_ef_search(base_ef: usize, top_k: usize, selectivity: f32) -> usize {
    let s = selectivity.clamp(0.0, 1.0);
    let floor = top_k.max(16);
    let ceiling = base_ef.max(top_k);

    if s < EXACT_SCAN_SELECTIVITY_THRESHOLD {
        floor.min(ceiling)
    } else if s < 0.10 {
        let scaled = (base_ef as f32 * (0.5 + 0.5 * (s / 0.10).sqrt())).round() as usize;
        scaled.max(floor).min(ceiling)
    } else {
        ceiling
    }
}

/// Fixed per-row cost that is not the vector payload: the `UnifiedNode`
/// struct, its relational map and its edge buffer.
///
/// FIND-562: the old constant was a flat 1024 B/row, while a real node is
/// ~6.5 KB — a 1536-d f32 vector is 6144 B on its own. That 6.4× underestimate
/// (measured: 1024 B vs 6560 B in `f562_scan_estimate_tracks_the_measured_node_size`)
/// is why the 2 GiB admission guard (`governor.rs`) admitted plans whose real
/// peak was an order of magnitude larger.
const NODE_FIXED_BYTES: usize = 2048;

/// Fallback embedding dimension when the index reports none (empty index).
const DEFAULT_EMBEDDING_DIMS: usize = 128;

/// Node-count threshold above which IVF lazy-build is preferred over HNSW.
///
/// Below this, HNSW graph traversal is the cheapest correct path; at scale the
/// inverted-file (clustering) index wins on latency. Only consulted when the
/// engine has no explicit non-HNSW `index_type` configured.
const IVF_NODE_THRESHOLD: usize = 10_000;

/// Population (in RECORDS) the cardinality stats represent.
///
/// FIND-554: the numerator of a selectivity estimate (`freq`) counts
/// KV-store records, so the denominator must count records too. The old
/// denominator was `hnsw.node_count()` — the VECTOR INDEX population, a
/// different set (an index that was never recovered, a store whose records
/// are not all indexed) — so the ratio could exceed 1.0.
///
/// The population is the largest per-field population: the field present on
/// the most records is the closest proxy for the table size (a field carried
/// by every record has exactly the table population). `0` when the stats are
/// empty — the population is then unknown.
fn stats_population(stats: &HashMap<String, HashMap<String, usize>>) -> usize {
    stats
        .values()
        .map(|value_map| value_map.values().sum::<usize>())
        .max()
        .unwrap_or(0)
}

/// Estimated cost of a single logical operator.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OperatorCost {
    /// Estimated rows produced by this operator.
    pub estimated_rows: f64,
    /// Estimated bytes materialized by this operator.
    pub estimated_bytes: usize,
}

/// Estimated cost of a full logical plan.
#[derive(Debug, Clone, Copy)]
// COMP-028: estimated_bytes feeds the OLD-21 admission guard in executor.rs;
// estimated_rows is read only by unit tests (kept for future cardinality use).
pub(crate) struct PlanCost {
    /// Estimated rows produced by the final operator.
    #[allow(dead_code)] // read only by CostEstimator unit tests today.
    pub estimated_rows: f64,
    /// Estimated peak bytes (largest intermediate materialization).
    pub estimated_bytes: usize,
}

/// 3 filtering strategies ordered by increasing selectivity.
///
/// The optimizer picks one based on the estimated joint selectivity of all
/// query filters — how many rows survive the filter before vector search.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::enum_variant_names)]
pub(crate) enum FilterStrategy {
    /// Highly selective (joint_sel < 1 %): pre-filter metadata first, then
    /// vector-search only the matching records (brute-force on a tiny set).
    PreFilter,
    /// Moderately selective (1 % ≤ joint_sel < 10 %): build a bitset of
    /// matching node IDs and pass it as `query_mask` during HNSW traversal
    /// so the graph walk only visits candidates that survive the filter.
    InFilter,
    /// Low selectivity (joint_sel ≥ 10 %): let HNSW see everything, then
    /// post-filter results. Current default.
    PostFilter,
}

/// Semantic cost estimator over live engine statistics (COMP-028).
///
/// All estimates are derived from data that is already in memory
/// (`cardinality_stats`, `hnsw.nodes.len()`) — no scans, no index walks.
pub(crate) struct CostEstimator<'a> {
    storage: &'a StorageEngine,
}

impl<'a> CostEstimator<'a> {
    /// Create an estimator over the given engine.
    pub(crate) fn new(storage: &'a StorageEngine) -> Self {
        Self { storage }
    }

    /// Estimate the selectivity of a relational filter based on cached
    /// cardinality statistics.
    ///
    /// COMP-028: implementation of `StorageEngine::get_estimated_selectivity`
    /// (src/storage/engine/stats.rs), which delegates here.
    ///
    /// FIND-554: the numerator (`freq`) counts KV-store RECORDS and the
    /// denominator must count the SAME population. The old denominator was
    /// `hnsw.node_count()` — the VECTOR INDEX population, a different (and
    /// usually smaller) set — so the ratio could exceed 1.0 and the CBO
    /// dropped the predicate from the plan. The denominator is now the
    /// population the cardinality stats represent, and the result is clamped
    /// to [0, 1].
    ///
    /// FIND-554 / FIND-560: a field the stats do not track is UNKNOWN
    /// (0.5). It used to be 0.0 for `Eq`, which collapsed the joint
    /// selectivity to 0 and flipped the plan shape — the result of a query
    /// then depended on an internal artifact.
    pub(crate) fn selectivity(&self, field: &str, op: &RelOp, value: &FieldValue) -> f32 {
        let stats = self.storage.cache.cardinality_stats.read();
        let population = stats_population(&stats);

        let val_keys = value.to_cardinality_keys();
        let val_key = val_keys
            .first()
            .cloned()
            .unwrap_or_else(|| "null".to_string());

        let Some(val_map) = stats.get(field) else {
            // The field is not tracked → UNKNOWN (0.5): not 0.0 (which made
            // the joint selectivity collapse to 0) and not 1.0 (which claimed
            // "matches everything" and made the CBO drop the predicate).
            return 0.5;
        };

        let freq = *val_map.get(&val_key).unwrap_or(&0) as f32;
        // `population` is the largest per-field population, so it is >= the
        // population of this field; `max(1)` only guards the division.
        let eq_sel = match op {
            RelOp::Eq => {
                if freq > 0.0 {
                    freq / population.max(1) as f32
                } else if val_map.len() >= 100 {
                    // The value map is truncated (100 distinct values max):
                    // the value may exist but is not tracked → rare, not absent.
                    1.0 / population.max(1) as f32
                } else {
                    // The field is tracked and the value is absent → matches
                    // nothing (precise: the stats know every value it holds).
                    0.0
                }
            }
            RelOp::Neq => {
                let eq = if freq > 0.0 {
                    freq / population.max(1) as f32
                } else if val_map.len() >= 100 {
                    1.0 / population.max(1) as f32
                } else {
                    0.0
                };
                1.0 - eq
            }
            RelOp::Gt | RelOp::Gte | RelOp::Lt | RelOp::Lte => 0.33,
        };
        // FIND-554: a selectivity is a probability. The estimate is fed to a
        // product of selectivities, so a value above 1.0 would inflate it.
        eq_sel.clamp(0.0, 1.0)
    }

    /// Calculate estimated joint selectivity across all filters in `filters`.
    pub(crate) fn joint_selectivity(&self, filters: &MemoryMetadata) -> f32 {
        if filters.is_empty() {
            return 1.0;
        }

        let mut joint_selectivity = 1.0f32;
        for (field, value) in filters.iter() {
            let fv = FieldValue::from(value.clone());
            let sel = self.selectivity(field, &RelOp::Eq, &fv);
            joint_selectivity *= sel;
        }
        joint_selectivity.clamp(0.0, 1.0)
    }

    /// Dynamic ef_search auto-tuning based on filter selectivity (TEC-11 / Q11 Opción B+C).
    pub(crate) fn adaptive_ef_search(base_ef: usize, top_k: usize, selectivity: f32) -> usize {
        adaptive_ef_search(base_ef, top_k, selectivity)
    }

    /// Estimate the joint selectivity of all query filters against the
    /// engine's cardinality statistics, then pick the best filtering strategy.
    ///
    /// COMP-028: moved from `sdk/search/mod.rs` (logic unchanged).
    pub(crate) fn select_filter_strategy(&self, filters: &MemoryMetadata) -> FilterStrategy {
        if filters.is_empty() {
            return FilterStrategy::PostFilter;
        }

        let joint_selectivity = self.joint_selectivity(filters);

        if joint_selectivity < PREFILTER_THRESHOLD {
            FilterStrategy::PreFilter
        } else if joint_selectivity < crate::planner::HIGH_SELECTIVITY_THRESHOLD {
            FilterStrategy::InFilter
        } else {
            FilterStrategy::PostFilter
        }
    }

    /// Dimension the live index reports (fallback: the default embedding size).
    ///
    /// Single lookup for both byte estimates (Scan and VectorSearch) so they
    /// cannot diverge (P2-01 R2, FIND-562).
    fn live_dims(&self) -> usize {
        self.storage
            .indexes
            .hnsw
            .load()
            .vector_dimension()
            .unwrap_or(DEFAULT_EMBEDDING_DIMS)
    }

    /// Bytes one materialized node costs at the index's dimension (FIND-562).
    ///
    /// Reads `vector_dimension()` from the live index — data already in memory,
    /// so no scan is needed (the module contract). The fallback keeps the
    /// estimate stable before the first vector is indexed.
    fn node_bytes(&self) -> usize {
        NODE_FIXED_BYTES + self.live_dims() * std::mem::size_of::<f32>()
    }

    /// Estimate the cost of a single operator given the incoming row count.
    ///
    /// Rows flow top-down through the operator chain; `in_rows` is the output
    /// row estimate of the previous operator (0 for the first operator).
    fn estimate_operator(&self, op: &LogicalOperator, in_rows: f64) -> OperatorCost {
        let row_bytes = self.node_bytes() as f64;
        match op {
            LogicalOperator::Scan { .. } => {
                let rows = self.storage.indexes.hnsw.load().node_count() as f64;
                // Floor at 1 row so a scan always yields a positive byte cost.
                let bytes = (rows.max(1.0) * row_bytes) as usize;
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: bytes,
                }
            }
            LogicalOperator::FilterRelational {
                field,
                op: rel_op,
                value,
            } => {
                let sel = self.selectivity(field, rel_op, value) as f64;
                let rows = in_rows * sel;
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: (rows * row_bytes) as usize,
                }
            }
            LogicalOperator::VectorSearch { .. } => {
                // No top-k on the operator itself (Limit follows); assume a
                // default candidate pool capped by the index size.
                let rows = (self.storage.indexes.hnsw.load().node_count() as f64).min(100.0);
                let bytes =
                    (rows * self.live_dims() as f64 * std::mem::size_of::<f32>() as f64) as usize;
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: bytes,
                }
            }
            LogicalOperator::TextFilter { .. } => {
                // Lexical text filter: assume ~10% selectivity heuristic; the
                // filter scans a string field, so bytes scale with row count.
                let rows = in_rows * 0.1;
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: (rows * row_bytes) as usize,
                }
            }
            LogicalOperator::Limit { top_k } => {
                let rows = in_rows.min(*top_k as f64);
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: (rows * row_bytes) as usize,
                }
            }
            LogicalOperator::Traverse { max_depth, .. } => {
                // BFS fanout heuristic: each level expands by ~max_depth edges.
                let rows = in_rows * (*max_depth as f64).powi(2);
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: (rows * row_bytes) as usize,
                }
            }
            // Sort/Project pass rows through; Join/SubqueryFilter are estimated
            // as pass-through of the current row count (sub-plan costs are not
            // materialized here — OLD-21 will refine this).
            LogicalOperator::Sort { .. }
            | LogicalOperator::Project { .. }
            | LogicalOperator::Join { .. }
            | LogicalOperator::SubqueryFilter { .. } => OperatorCost {
                estimated_rows: in_rows,
                estimated_bytes: (in_rows * row_bytes) as usize,
            },
            // C2S6: the extension exemplar costs through its registered model
            // (today: passthrough — see `DedupCost`). Single authority, no
            // formula duplicated here. (Compiler-forced arm: new enum variants
            // MUST appear in this exhaustive match; the arm delegates instead
            // of inventing a formula.)
            LogicalOperator::Dedup { .. } => {
                let (rows, bytes) =
                    crate::operator_registry::OperatorRegistry::new().estimate(op, in_rows);
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: bytes,
                }
            }
            // WIRE-12: `Offset` is the second registry extension; same
            // compiler-forced delegation (its model shrinks rows by the skip).
            LogicalOperator::Offset { .. } => {
                let (rows, bytes) =
                    crate::operator_registry::OperatorRegistry::new().estimate(op, in_rows);
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: bytes,
                }
            }
            // WIRE-13: `Aggregate` is the third registry extension; same
            // compiler-forced delegation (its model is passthrough).
            LogicalOperator::Aggregate { .. } => {
                let (rows, bytes) =
                    crate::operator_registry::OperatorRegistry::new().estimate(op, in_rows);
                OperatorCost {
                    estimated_rows: rows,
                    estimated_bytes: bytes,
                }
            }
        }
    }

    /// Choose which vector index backend to route a search through (OLD-21).
    ///
    /// Heuristic, not an optimizer:
    /// - An explicitly configured non-HNSW `index_type` (Ivf/Flat/DiskAnn/…) is
    ///   always honored — a user who asked for IVF gets IVF.
    /// - Otherwise: Flat when `nodes <= flat_threshold` (matches
    ///   [`CPIndex::use_flat_search`](crate::index::graph::CPIndex)), IVF once
    ///   the dataset is large enough to amortize clustering, HNSW in between.
    ///
    /// The engine's [`search_nearest`](crate::index::search) performs the actual
    /// routing identically (flat_threshold + config.index_type); this is the
    /// single authority for the decision so callers can record/EXPLAIN it.
    pub(crate) fn select_index_strategy(&self) -> IndexType {
        let index = self.storage.indexes.hnsw.load();
        if index.index_kind() != IndexType::Hnsw {
            return index.index_kind();
        }
        let nodes = index.node_count();
        if index.flat_threshold().is_some_and(|t| nodes <= t) {
            return IndexType::Flat;
        }
        if nodes >= IVF_NODE_THRESHOLD {
            return IndexType::Ivf;
        }
        IndexType::Hnsw
    }

    /// Estimate the cost of a full logical plan by chaining operator estimates
    /// in plan order. Rows flow between operators; bytes are accounted by the
    /// peak (largest intermediate materialization) operator.
    pub(crate) fn estimate_plan(&self, plan: &LogicalPlan) -> PlanCost {
        let mut rows = 0.0f64;
        let mut peak_bytes = 0usize;
        for op in &plan.operators {
            let oc = self.estimate_operator(op, rows);
            rows = oc.estimated_rows;
            peak_bytes = peak_bytes.max(oc.estimated_bytes);
        }
        PlanCost {
            estimated_rows: rows,
            estimated_bytes: peak_bytes,
        }
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::BackendKind;
    use crate::config::Config;
    use crate::index::graph::CPIndex;
    use crate::node::{UnifiedNode, VectorRepresentations};
    use crate::sdk::types::Value;

    /// Open an empty in-memory engine for estimation tests.
    fn in_memory_engine() -> StorageEngine {
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Config::default()
        };
        StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory engine")
    }

    fn node_with_color(id: u128, color: &str) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.vector = VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);
        node.relational
            .insert("color".into(), FieldValue::String(color.into()));
        node
    }

    #[test]
    fn test_estimate_plan_scan_bytes_positive() {
        let engine = in_memory_engine();
        engine.insert(&node_with_color(1, "red")).expect("insert");
        let plan = LogicalPlan {
            operators: vec![LogicalOperator::Scan {
                entity: "test".into(),
            }],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };
        let cost = CostEstimator::new(&engine).estimate_plan(&plan);
        assert!(
            cost.estimated_bytes > 0,
            "plan with >= 1 operator must have positive bytes, got {}",
            cost.estimated_bytes
        );
        assert_eq!(cost.estimated_rows, 1.0);
    }

    /// FIND-562: the scan estimate must track the **measured** size of a real
    /// node within a factor of 2, including the vector payload. The old flat
    /// `1024` B/row understated a 1536-d node 6.4× (measured).
    #[test]
    fn f562_scan_estimate_tracks_the_measured_node_size() {
        let engine = in_memory_engine();
        let mut node = UnifiedNode::new(1);
        node.vector = VectorRepresentations::Full(vec![0.25; 1536]);
        node.relational
            .insert("type".into(), FieldValue::String("Doc".into()));
        node.relational
            .insert("title".into(), FieldValue::String("x".repeat(512)));
        engine.insert(&node).expect("insert");

        let measured = node.size();
        let plan = LogicalPlan {
            operators: vec![LogicalOperator::Scan {
                entity: "Doc".into(),
            }],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };
        let estimated = CostEstimator::new(&engine)
            .estimate_plan(&plan)
            .estimated_bytes;

        assert!(
            estimated >= measured / 2 && estimated <= measured * 2,
            "estimate {estimated} B must be within factor 2 of the measured {measured} B"
        );
        assert!(
            estimated > 4 * 1024,
            "the old flat 1024 B/row understated a 1536-d node 6.4x (1024 vs 6560 measured), got {estimated} B"
        );
    }

    /// FIND-562: the per-row estimate follows the index dimension instead of a
    /// constant, so a 1536-d store is not costed like a 128-d one.
    #[test]
    fn f562_estimate_scales_with_the_index_dimension() {
        fn one_node_engine(dims: usize) -> StorageEngine {
            let engine = in_memory_engine();
            let mut node = UnifiedNode::new(1);
            node.vector = VectorRepresentations::Full(vec![0.1; dims]);
            engine.insert(&node).expect("insert");
            engine
        }
        fn scan_bytes(engine: &StorageEngine) -> usize {
            let plan = LogicalPlan {
                operators: vec![LogicalOperator::Scan { entity: "*".into() }],
                temperature: 0.0,
                enforce_role: None,
                search_profile: None,
            };
            CostEstimator::new(engine)
                .estimate_plan(&plan)
                .estimated_bytes
        }

        let low = scan_bytes(&one_node_engine(128));
        let high = scan_bytes(&one_node_engine(1536));
        assert!(
            high > low + 5_000,
            "a 1536-d row must cost ~6 KB more than a 128-d one (low {low}, high {high})"
        );
    }

    #[test]
    fn test_selectivity_eq_freq_over_total() {
        let engine = in_memory_engine();
        // 10 nodes, 3 with color=red → selectivity 0.3.
        for i in 0..10 {
            let color = if i < 3 { "red" } else { "blue" };
            engine.insert(&node_with_color(i, color)).expect("insert");
        }
        let est = CostEstimator::new(&engine);
        let sel = est.selectivity("color", &RelOp::Eq, &FieldValue::String("red".into()));
        assert!((sel - 0.3).abs() < 1e-6, "expected 3/10 = 0.3, got {sel}");
    }

    #[test]
    fn test_select_filter_strategy_bands() {
        let engine = in_memory_engine();
        // 1000 nodes: 1 rare → sel 0.001 → PreFilter; 50 common → 0.05 → InFilter;
        // 949 bulk → 0.949 → PostFilter.
        for i in 0..1000 {
            let color = match i {
                0 => "rare",
                1..=50 => "common",
                _ => "bulk",
            };
            engine.insert(&node_with_color(i, color)).expect("insert");
        }
        let est = CostEstimator::new(&engine);

        // joint_sel < 0.01 → PreFilter
        let mut filters = MemoryMetadata::new();
        filters.insert("color".into(), Value::String("rare".into()));
        assert_eq!(
            est.select_filter_strategy(&filters),
            FilterStrategy::PreFilter
        );

        // 0.01 ≤ joint_sel < 0.10 → InFilter
        let mut filters = MemoryMetadata::new();
        filters.insert("color".into(), Value::String("common".into()));
        assert_eq!(
            est.select_filter_strategy(&filters),
            FilterStrategy::InFilter
        );

        // joint_sel ≥ 0.10 → PostFilter
        let mut filters = MemoryMetadata::new();
        filters.insert("color".into(), Value::String("bulk".into()));
        assert_eq!(
            est.select_filter_strategy(&filters),
            FilterStrategy::PostFilter
        );

        // empty filters → PostFilter
        let empty = MemoryMetadata::new();
        assert_eq!(
            est.select_filter_strategy(&empty),
            FilterStrategy::PostFilter
        );
    }

    #[test]
    fn test_estimate_operator_limit_trims_rows() {
        let engine = in_memory_engine();
        let est = CostEstimator::new(&engine);
        let cost = est.estimate_operator(&LogicalOperator::Limit { top_k: 5 }, 100.0);
        assert_eq!(cost.estimated_rows, 5.0, "Limit trims rows to top_k");
    }

    #[test]
    fn test_estimate_operator_offset_skips_rows() {
        // WIRE-12: `Offset` delegates to its registered cost model (C2S6
        // pattern) — rows shrink by the skip and floor at zero.
        let engine = in_memory_engine();
        let est = CostEstimator::new(&engine);
        let cost = est.estimate_operator(&LogicalOperator::Offset { skip: 4 }, 10.0);
        assert_eq!(cost.estimated_rows, 6.0, "Offset drops the skipped rows");
        let cost = est.estimate_operator(&LogicalOperator::Offset { skip: 12 }, 10.0);
        assert_eq!(cost.estimated_rows, 0.0, "skip beyond input floors at zero");
    }

    /// Build a CPIndex with `n` nodes (level-0 only, fast for tests) using `cfg`.
    fn index_with_n(
        n: usize,
        mut cfg: crate::index::graph::HnswConfig,
    ) -> Box<dyn crate::index_port::IndexPort> {
        cfg.m = 8;
        cfg.m_max0 = 8;
        cfg.ef_construction = 4;
        cfg.ef_search = 8;
        cfg.ml = 1.0 / (8_f64).ln();
        let idx = CPIndex::new_with_config(cfg);
        for i in 0..n as u128 {
            idx.add_with_level(
                i,
                crate::node::FilterBitset::new(),
                crate::node::VectorRepresentations::Full(vec![0.1, 0.2, 0.3]),
                0,
                0,
            )
            .expect("test vectors are non-zero-norm");
        }
        Box::new(idx)
    }

    #[test]
    fn test_select_index_strategy_small_dataset_flat() {
        let engine = in_memory_engine();
        // 0 nodes <= flat_threshold (default 10_000) → Flat.
        assert_eq!(
            CostEstimator::new(&engine).select_index_strategy(),
            IndexType::Flat
        );
    }

    #[test]
    fn test_select_index_strategy_medium_dataset_defaults_to_hnsw() {
        let engine = in_memory_engine();
        // Flat disabled, 100 nodes < IVF_NODE_THRESHOLD → HNSW.
        let cfg = crate::index::graph::HnswConfig {
            flat_threshold: None,
            ..Default::default()
        };
        engine
            .indexes
            .hnsw
            .store(std::sync::Arc::new(index_with_n(100, cfg)));
        assert_eq!(
            CostEstimator::new(&engine).select_index_strategy(),
            IndexType::Hnsw
        );
    }

    #[test]
    fn test_select_index_strategy_large_dataset_ivf() {
        let engine = in_memory_engine();
        // 10_000 nodes, flat disabled → at/above IVF_NODE_THRESHOLD → IVF.
        let cfg = crate::index::graph::HnswConfig {
            flat_threshold: None,
            ..Default::default()
        };
        engine
            .indexes
            .hnsw
            .store(std::sync::Arc::new(index_with_n(IVF_NODE_THRESHOLD, cfg)));
        assert_eq!(
            CostEstimator::new(&engine).select_index_strategy(),
            IndexType::Ivf
        );
    }

    #[test]
    fn test_select_index_strategy_respects_explicit_config() {
        let engine = in_memory_engine();
        // Explicit IVF on a tiny dataset overrides the flat/hnsw heuristics.
        let cfg = crate::index::graph::HnswConfig {
            index_type: IndexType::Ivf,
            ..Default::default()
        };
        engine
            .indexes
            .hnsw
            .store(std::sync::Arc::new(index_with_n(3, cfg)));
        assert_eq!(
            CostEstimator::new(&engine).select_index_strategy(),
            IndexType::Ivf
        );
    }

    // ── FIND-554 / FIND-560: the selectivity estimate ──────────────────────

    /// FIND-554: the estimate must be a probability AND must not depend on
    /// the VECTOR INDEX population — the index and the store the stats
    /// describe are different sets. Before the fix the denominator was
    /// `hnsw.node_count()` while the numerator counted store records, so
    /// the ratio could exceed 1.0 and the CBO dropped the predicate.
    #[test]
    fn f554_selectivity_is_bounded_and_ignores_the_index_population() {
        let engine = in_memory_engine();
        for i in 0..10 {
            engine.insert(&node_with_color(i, "red")).expect("insert");
        }
        // The index holds 1 node while the store holds 10.
        engine.indexes.hnsw.store(std::sync::Arc::new(index_with_n(
            1,
            crate::index::graph::HnswConfig::default(),
        )));

        let est = CostEstimator::new(&engine);
        let sel = est.selectivity("color", &RelOp::Eq, &FieldValue::String("red".into()));

        assert!(
            (0.0..=1.0).contains(&sel),
            "selectivity must be a probability, got {sel}"
        );
        assert_eq!(
            sel, 1.0,
            "10 of 10 records are red → selectivity 1.0 (population of the stats)"
        );
    }

    /// FIND-554 / FIND-560: a field the stats do not track is UNKNOWN
    /// (0.5) — not 0.0 (which collapsed the joint selectivity to 0 and
    /// flipped the plan shape) and not 1.0 (which claimed "matches
    /// everything").
    #[test]
    fn f554_untracked_field_is_unknown() {
        let engine = in_memory_engine();
        engine.insert(&node_with_color(0, "red")).expect("insert");

        let est = CostEstimator::new(&engine);
        let eq = est.selectivity("untracked", &RelOp::Eq, &FieldValue::String("x".into()));
        let neq = est.selectivity("untracked", &RelOp::Neq, &FieldValue::String("x".into()));

        assert_eq!(
            eq, 0.5,
            "an untracked field is unknown, not 0.0 and not 1.0"
        );
        assert_eq!(
            neq, 0.5,
            "an untracked field is unknown, not 0.0 and not 1.0"
        );
    }

    /// FIND-915 (premise, mechanical): once `cardinality_stats` holds more than
    /// `MAX_CARDINALITY_PAIRS` pairs, the cap evicts the field with the fewest
    /// distinct values — `FIELD_NAMESPACE` has exactly one and sorts first, so
    /// it goes on every round and is absent at the end.
    ///
    /// This is WHY the probe-skip gate no longer reads the stats: it is not a
    /// namespace-scoped population, it is a capped global map. If this assertion
    /// ever fails, the cap changed and the numbers in FIND-915 must be re-measured.
    ///
    /// The cap counts PAIRS, not keys, and a field stops growing at 100 distinct
    /// values — so crossing it needs a WIDE record shape (>100 distinct fields),
    /// not a large store: 110 fields × 100 values ≈ 11 000 pairs.
    ///
    /// The fixture carries `FIELD_NAMESPACE` because a real memory record does;
    /// without it the first assertion would pass on a map that never held the
    /// field (it did, until the review that caught this test depending on
    /// `HashMap` iteration order — see `cap_cardinality_pairs`' tie-break).
    #[test]
    fn f915_the_cap_evicts_the_namespace_and_the_filter_field() {
        let engine = in_memory_engine();
        const WIDE_FIELDS: usize = 110;
        for i in 0..2_000u128 {
            let mut node = node_with_color(i, "red");
            node.relational.insert(
                crate::sdk::serialization::FIELD_NAMESPACE.into(),
                FieldValue::String("ns".into()),
            );
            node.relational
                .insert("session_id".into(), FieldValue::String("s1".into()));
            for f in 0..WIDE_FIELDS {
                node.relational.insert(
                    format!("f{f:03}"),
                    FieldValue::String(format!("v{:02}", i % 100)),
                );
            }
            engine.insert(&node).expect("insert");
        }

        let stats = engine.cache.cardinality_stats.read();
        let total_pairs: usize = stats.values().map(|m| m.len()).sum();
        assert!(
            total_pairs > crate::config::MAX_CARDINALITY_PAIRS,
            "the fixture must exceed the cap, got {total_pairs} pairs"
        );
        assert!(
            !stats.contains_key(crate::sdk::serialization::FIELD_NAMESPACE),
            "cap_cardinality must have evicted FIELD_NAMESPACE (1 distinct value)"
        );
        // The cap evicts ONE field per insert and the next insert re-adds it, so
        // the alphabetically-first minimum (`__vanta_namespace`) absorbs every
        // round: the other one-value fields are never reached. That is the
        // deterministic consequence of `cap_cardinality_pairs`' tie-break — and
        // it is why this test asserted the filter field was gone and failed.
        assert!(
            stats.contains_key("session_id"),
            "the namespace field absorbs every eviction round, so the filter \
             field survives (this is the steady state, not a race)"
        );
    }

    #[test]
    fn test_adaptive_ef_search_three_regimes() {
        let base_ef = 100;
        let top_k = 10;

        // Regime 1: s < EXACT_SCAN_SELECTIVITY_THRESHOLD (0.005 / 0.5%)
        // Optimal strategy is exact_scan/PreFilter; returns floor top_k.max(16) = 16
        let ef_r1_zero = adaptive_ef_search(base_ef, top_k, 0.0);
        assert_eq!(ef_r1_zero, 16, "selectivity 0.0 returns floor 16");

        let ef_r1_low = adaptive_ef_search(base_ef, top_k, 0.002);
        assert_eq!(ef_r1_low, 16, "selectivity 0.2% (< 0.5%) returns floor 16");

        let ef_r1_boundary = adaptive_ef_search(base_ef, top_k, 0.0049);
        assert_eq!(
            ef_r1_boundary, 16,
            "selectivity 0.49% (< 0.5%) returns floor 16"
        );

        // Regime 2: 0.005 <= s < 0.10 (InFilter scaled curve)
        // Scaled as (base_ef as f32 * (0.5 + 0.5 * (s / 0.10).sqrt())).round() as usize
        let ef_r2_start = adaptive_ef_search(base_ef, top_k, 0.005);
        assert_eq!(ef_r2_start, 61, "selectivity 0.5% scales to 61");

        let ef_r2_mid = adaptive_ef_search(base_ef, top_k, 0.025);
        assert_eq!(ef_r2_mid, 75, "selectivity 2.5% scales to 75");

        let ef_r2_high = adaptive_ef_search(base_ef, top_k, 0.09);
        assert_eq!(ef_r2_high, 97, "selectivity 9.0% scales to 97");

        assert!(ef_r2_start < ef_r2_mid);
        assert!(ef_r2_mid < ef_r2_high);

        // Regime 3: s >= 0.10 (PostFilter full exploration)
        // Maintains base_ef.max(top_k) = 100
        let ef_r3_boundary = adaptive_ef_search(base_ef, top_k, 0.10);
        assert_eq!(ef_r3_boundary, 100, "selectivity 10% returns base_ef");

        let ef_r3_common = adaptive_ef_search(base_ef, top_k, 0.50);
        assert_eq!(ef_r3_common, 100, "selectivity 50% returns base_ef");

        let ef_r3_full = adaptive_ef_search(base_ef, top_k, 1.0);
        assert_eq!(ef_r3_full, 100, "selectivity 100% returns base_ef");
    }

    #[test]
    fn test_adaptive_ef_search_large_top_k() {
        let base_ef = 30;
        let top_k = 50;
        let ef = adaptive_ef_search(base_ef, top_k, 0.05);
        assert_eq!(ef, 50, "must preserve top_k candidate floor");
    }
}
