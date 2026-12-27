// ponytail: planner invariants on join_spec Some/None flow above the call site; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Search planner for VantaDB hybrid retrieval.
//!
//! This module owns the routing logic, RRF fusion constants, and candidate
//! budget derivation that drive `Embedded::search`. Extracting these
//! here keeps `sdk.rs` focused on orchestration while making the planner
//! independently testable.
//!
//! # Route classification
//!
//! Given a `(text_query, has_vector)` pair the planner selects one of:
//! - `hybrid`      — text + vector; candidates fused with Reciprocal Rank Fusion
//! - `text-only`   — BM25 lexical search only
//! - `vector-only` — HNSW approximate nearest neighbour only
//! - `empty`       — neither input provided; returns zero results

use crate::node::{FieldValue, UnifiedNode};
use crate::query::RelOp;
use crate::search_profile::SearchProfileMode;
use std::sync::atomic::{AtomicU64, Ordering};

// ── RRF arm health (FIND-490) ─────────────────────────────────────────────
// A hybrid query degrades — it does not fail — when ONE arm dies: the other
// arms still answer. The degradation is never silent (a fusion missing an arm
// returns worse results and the caller must be able to tell): every failed
// arm logs a WARN with its name and reason, and bumps this counter.

static RRF_ARM_FAILURES: AtomicU64 = AtomicU64::new(0);

/// Number of hybrid arms that failed and were degraded away (FIND-490).
///
/// Process-wide, monotonic; [`reset_rrf_arm_failure_stats`] clears it (tests).
pub fn rrf_arm_failure_stats() -> u64 {
    RRF_ARM_FAILURES.load(Ordering::Relaxed)
}

/// Clear [`rrf_arm_failure_stats`] (tests).
pub fn reset_rrf_arm_failure_stats() {
    RRF_ARM_FAILURES.store(0, Ordering::Relaxed);
}

/// Publish one degraded arm: WARN with arm + reason, plus the counter.
fn note_arm_failure(arm: &str, error: &crate::error::Error) {
    RRF_ARM_FAILURES.fetch_add(1, Ordering::Relaxed);
    tracing::warn!(
        op = "rrf_fusion",
        arm,
        error = %error,
        "hybrid arm failed; fusing the remaining arms (FIND-490)"
    );
}

// ── Planner constants ─────────────────────────────────────────────────────
// RRF / candidate-budget consts live in the neutral `crate::search_profile`
// leaf (C2M3); fusion helpers live in `crate::sdk::search::fusion.

/// Selectivity threshold below which filters are considered highly selective.
///
/// Consumed by the SDK's filter strategy
/// (`CostEstimator::select_filter_strategy`, in the `pub(crate)` module
/// `crate::cost_estimator`):
/// below it the vector search prefilters instead of post-filtering. A filter
/// with selectivity 0.1 means it prunes ~90 % of rows.
///
/// It no longer shapes the IQL physical plan: `FIND-521` showed that choosing
/// the vector order from an estimate made the ROWS depend on the estimate, so
/// filtered vector queries take one order (scan → filter → refine) and
/// unfiltered ones take the other (ANN → filter).
pub const HIGH_SELECTIVITY_THRESHOLD: f32 = 0.1;

/// ANN candidate window for the IQL vector arm (FIND-313).
///
/// `PhysicalVectorSearch` used to ask the index for a hardcoded 5
/// candidates, so `LIMIT 10` on a vector-only query could never return more
/// than 5 rows — and post-filters (the entity scope, tombstones, relational
/// predicates, the later `~` conditions of FIND-563) starved it further.
/// The window now oversamples the plan's `LIMIT` (×4, clamped to
/// `[16, 4096]`) and defaults to 64 when the plan carries no `LIMIT`.
///
/// `pub(crate)`: the planner contract the tests pin — a pure derivation,
/// not an operator, so it stays out of the public API surface.
pub(crate) fn vector_candidate_window(limit: Option<usize>) -> usize {
    limit.map_or(64, |k| k.saturating_mul(4).clamp(16, 4096))
}

/// ANN candidate window for the IQL vector arm, honouring `PROFILE candidate_k`
/// (FIND-527).
///
/// `candidate_k` was parsed by the grammar and consumed by the SDK search path,
/// but the IQL planner never read it — while `docs/api/IQL.md` promised a
/// "candidate budget" the query could not spend. An explicit value now **is**
/// the window (never below the requested page, capped at 4096 like the derived
/// one); without it the window keeps its `LIMIT` derivation
/// ([`vector_candidate_window`]).
pub(crate) fn candidate_window(
    profile: Option<crate::search_profile::SearchProfileConfig>,
    limit: Option<usize>,
) -> usize {
    profile.and_then(|profile| profile.candidate_k).map_or_else(
        || vector_candidate_window(limit),
        // FIND-527 review C1: an explicit value is capped at the same 4096 the
        // derived window uses. Without the cap, `candidate_k 4294967295`
        // (`parse_number` is u32) makes `search_nearest` allocate a HashSet of
        // hundreds of GB (~256 GB at 2^32 capacity) BEFORE any data-dependent
        // bound — the executor's cost model does not see `candidate_k`
        // (VectorSearch is estimated as min(nodes,100) rows), so admission
        // cannot stop it.
        |k| k.max(limit.unwrap_or(1)).min(4096),
    )
}

// ── Route enum ────────────────────────────────────────────────────────────

/// The retrieval strategy selected by the planner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchRoute {
    /// BM25 and vector rankings executed independently, fused with RRF.
    Hybrid,
    /// BM25 lexical retrieval only.
    TextOnly,
    /// HNSW approximate nearest-neighbour only.
    VectorOnly,
    /// No usable input; zero results will be returned immediately.
    Empty,
}

impl SearchRoute {
    /// Human-readable label used in debug reports.
    pub fn label(self) -> &'static str {
        match self {
            SearchRoute::Hybrid => "hybrid",
            SearchRoute::TextOnly => "text-only",
            SearchRoute::VectorOnly => "vector-only",
            SearchRoute::Empty => "empty",
        }
    }
}

// ── Routing ───────────────────────────────────────────────────────────────

/// Classify the retrieval strategy for a search request.
///
/// The `text_query` parameter should be the pre-trimmed, non-empty query
/// string (or `None`).
pub fn classify(text_query: Option<&str>, has_vector: bool) -> SearchRoute {
    let route = match (text_query, has_vector) {
        (Some(_), true) => SearchRoute::Hybrid,
        (Some(_), false) => SearchRoute::TextOnly,
        (None, true) => SearchRoute::VectorOnly,
        (None, false) => SearchRoute::Empty,
    };
    tracing::debug!("Classified search route: {:?}", route);
    route
}

// ── RRF fusion operator (WIRE-08) ─────────────────────────────────────────

/// Volcano operator that fuses the ranked outputs of its arms with Reciprocal
/// Rank Fusion (WIRE-08): each arm contributes `1 / (rrf_k + rank + 1)` per
/// node, with `rank` starting at 0 in the arm's natural output order. Nodes
/// appearing in several arms accumulate contributions. Output order is
/// `score desc, node id asc` (deterministic).
///
/// Local to the planner on purpose: the extension registry
/// (`OperatorRegistry`) dispatches on `LogicalOperator` variants and stays
/// untouched — no new variant, no consumer `match` edits (WIRE-08 stop
/// condition: extend by operator, never rewrite the planner).
///
/// ponytail: arms are drained eagerly into memory at `open()` (rank fusion
/// needs complete ranked lists). Streaming fusion with bounded windows is a
/// later optimization if profiles ever show it as a bottleneck.
///
/// FIND-490: an arm that fails to open (dead provider, missing index) is
/// DEGRADED, not fatal — the remaining arms still fuse and the failure is
/// published (WARN with arm + reason, `rrf_arm_failure_stats`). Degrading is
/// only allowed while at least one arm survives: with every arm down the
/// query fails with the arm's own error instead of returning a silent zero.
struct PhysicalRrfFusion<'a> {
    arms: Vec<Box<dyn crate::query::PhysicalOperator + 'a>>,
    /// Position-matched arm names used by the degradation log (FIND-490).
    labels: Vec<&'static str>,
    rrf_k: f32,
    fused: Vec<UnifiedNode>,
    cursor: usize,
}

impl<'a> PhysicalRrfFusion<'a> {
    fn new(arms: Vec<Box<dyn crate::query::PhysicalOperator + 'a>>, rrf_k: f32) -> Self {
        Self {
            arms,
            labels: Vec::new(),
            rrf_k,
            fused: Vec::new(),
            cursor: 0,
        }
    }

    /// Name the arms so a degraded one is identifiable in the log (FIND-490).
    /// Unnamed positions fall back to `"arm"`.
    fn with_arm_labels(mut self, labels: &[&'static str]) -> Self {
        self.labels = labels.to_vec();
        self
    }
}

impl crate::query::PhysicalOperator for PhysicalRrfFusion<'_> {
    fn open(&mut self) -> crate::error::Result<()> {
        use std::collections::BTreeMap;
        self.fused.clear();
        self.cursor = 0;
        let mut scores: BTreeMap<u128, f32> = BTreeMap::new();
        let mut nodes: BTreeMap<u128, UnifiedNode> = BTreeMap::new();
        let mut fused_bytes = 0usize;
        let mut failures = 0usize;
        let mut first_failure: Option<crate::error::Error> = None;
        for (index, arm) in self.arms.iter_mut().enumerate() {
            // FIND-490: one dead arm must not drop the query (nor stay
            // silent). The error is published and the arm contributes nothing.
            if let Err(error) = arm.open() {
                note_arm_failure(self.labels.get(index).copied().unwrap_or("arm"), &error);
                failures += 1;
                first_failure.get_or_insert(error);
                continue;
            }
            let mut rank = 0usize;
            while let Some(node) = arm.next()? {
                let contribution = 1.0 / (self.rrf_k + rank as f32 + 1.0);
                *scores.entry(node.id).or_insert(0.0) += contribution;
                // FIND-561: the fused map is data-dependent. The lexical arm is
                // a full entity scan, so without a ceiling this re-materialized
                // every matching node in RAM — the cap fails the query with an
                // actionable `ResourceLimit` instead.
                if !nodes.contains_key(&node.id) {
                    fused_bytes =
                        fused_bytes.saturating_add(crate::physical_plan::resident_bytes(&node));
                    crate::physical_plan::ensure_materialization_cap("RRF fusion", fused_bytes)?;
                }
                nodes.entry(node.id).or_insert(node);
                rank += 1;
            }
            arm.close()?;
        }
        // No surviving arm ⇒ nothing to fuse: fail with the arm's own reason
        // rather than returning rows for a query that never ran.
        if failures == self.arms.len() {
            if let Some(error) = first_failure {
                return Err(error);
            }
        }
        let mut ids: Vec<u128> = scores.keys().copied().collect();
        ids.sort_by(|a, b| {
            scores[b]
                .partial_cmp(&scores[a])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(b))
        });
        self.fused = ids.into_iter().filter_map(|id| nodes.remove(&id)).collect();
        Ok(())
    }

    fn next(&mut self) -> crate::error::Result<Option<UnifiedNode>> {
        if self.cursor < self.fused.len() {
            let node = self.fused[self.cursor].clone();
            self.cursor += 1;
            return Ok(Some(node));
        }
        Ok(None)
    }

    fn close(&mut self) -> crate::error::Result<()> {
        self.fused.clear();
        self.cursor = 0;
        Ok(())
    }
}

// ── Cost-Based Optimizer (CBO) & Volcano Compiler ─────────────────────────

/// Optimise a logical plan and compile it into a physical operator.
///
/// Handles two plan shapes:
/// 1. **Traditional** (FROM/MATCH): Scan → filters → vector → sort → project → limit
/// 2. **SELECT/JOIN**: Join(recursive) | Scan → post-join filters → subquery → project
pub fn optimize_and_compile<'a>(
    plan: &crate::query::LogicalPlan,
    storage: &'a crate::storage::StorageEngine,
) -> crate::error::Result<Box<dyn crate::query::PhysicalOperator + 'a>> {
    optimize_and_compile_with(plan, storage, None)
}

/// Compile the `~` predicates of a plan into a vector operator chain
/// (FIND-563).
///
/// The FIRST predicate drives the ANN search ([`PhysicalVectorSearch`],
/// scoped by `entity` — FIND-553 — and widened by `candidate_k` — FIND-313);
/// every later predicate wraps the chain in a
/// [`PhysicalVectorRefine`](crate::physical_plan::PhysicalVectorRefine)
/// (brute-force cosine over the stream). The row set is the INTERSECTION of
/// the conditions — the AND semantics of `WHERE p ~ "x" AND q ~ "y"` — and
/// each operator embeds its own query text via `embedder` (`None` → the
/// env-selected provider).
///
/// Series composition was chosen over running N independent ANN searches
/// and intersecting the hit lists: the refinement predicates are exact
/// (brute-force cosine on every streamed node), so recall is bounded by ONE
/// candidate window instead of the overlap of N windows.
///
/// [`PhysicalVectorSearch`]: crate::physical_plan::PhysicalVectorSearch
fn compile_vector_chain<'a>(
    vector_searches: &[(String, String, f32)],
    storage: &'a crate::storage::StorageEngine,
    entity: &str,
    candidate_k: usize,
    embedder: &Option<crate::physical_plan::QueryEmbedder>,
) -> crate::error::Result<Box<dyn crate::query::PhysicalOperator + 'a>> {
    let mut iter = vector_searches.iter();
    let Some((_field, query_text, min_score)) = iter.next() else {
        // INVARIANT (B2b pattern): callers only invoke this on a non-empty
        // list (`else if !vector_searches.is_empty()`); `Err` keeps a
        // hypothetical inconsistency loud instead of panicking.
        return Err(crate::error::Error::Schema(
            "vector operator chain requires at least one predicate".into(),
        ));
    };
    let mut search =
        crate::physical_plan::PhysicalVectorSearch::new(storage, query_text.clone(), *min_score)
            .with_entity(Some(entity.to_string()))
            .with_top_k(candidate_k);
    if let Some(e) = embedder {
        search = search.with_embedder(e.clone());
    }
    let mut chain: Box<dyn crate::query::PhysicalOperator + 'a> = Box::new(search);
    for (_field, query_text, min_score) in iter {
        let mut refine =
            crate::physical_plan::PhysicalVectorRefine::new(chain, query_text.clone(), *min_score);
        if let Some(e) = embedder {
            refine = refine.with_embedder(e.clone());
        }
        chain = Box::new(refine);
    }
    Ok(chain)
}

/// Compile a plan with an explicit query embedder (FIND-413 test seam).
///
/// `embedder = None` → every vector operator resolves the env-selected
/// provider (production). `Some(e)` → `e` embeds the query text of every
/// vector operator in the plan (join sides and subqueries included), so a test
/// can reproduce "this build has no embedding capability" (`Ok(None)`)
/// without a live provider.
fn optimize_and_compile_with<'a>(
    plan: &crate::query::LogicalPlan,
    storage: &'a crate::storage::StorageEngine,
    embedder: Option<crate::physical_plan::QueryEmbedder>,
) -> crate::error::Result<Box<dyn crate::query::PhysicalOperator + 'a>> {
    // ---- First pass: collect metadata and detect plan shape ----
    let mut entity = "*".to_string();
    let mut relational_filters = Vec::new();
    // FIND-563: collect EVERY `~` predicate — the `Option` slot used to
    // overwrite on each `VectorSearch`, so only the LAST condition survived
    // the plan and the earlier ones silently vanished from the `WHERE`.
    let mut vector_searches: Vec<(String, String, f32)> = Vec::new();
    let mut limit = None;
    let mut project = None;
    let mut sort = None;
    let mut text_matches: Vec<(String, String)> = Vec::new();

    // JOIN and SubqueryFilter produce their own sub-plans that wrap the chain
    let mut has_join = false;
    let mut join_spec: Option<(
        crate::query::LogicalPlan,
        crate::query::LogicalPlan,
        String,
        String,
    )> = None;
    let mut subquery_filters: Vec<(String, RelOp, crate::query::LogicalPlan)> = Vec::new();
    // C2S6: extension operators (e.g. `Dedup`) never get a named arm here —
    // they collect below and compile through `OperatorRegistry` by name.
    // FIND-316: each extension keeps its plan position so a `Limit` that
    // follows an `Aggregate` in the plan wraps AFTER it (pagination over
    // groups) instead of capping the aggregate's input rows.
    let mut pending_extensions: Vec<(usize, crate::query::LogicalOperator)> = Vec::new();
    let mut limit_pos: Option<usize> = None;

    for (op_idx, op) in plan.operators.iter().enumerate() {
        match op {
            crate::query::LogicalOperator::Scan { entity: ent } => {
                entity = ent.clone();
            }
            crate::query::LogicalOperator::Join {
                left_plan,
                right_plan,
                left_field,
                right_field,
            } => {
                has_join = true;
                join_spec = Some((
                    *left_plan.clone(),
                    *right_plan.clone(),
                    left_field.clone(),
                    right_field.clone(),
                ));
            }
            crate::query::LogicalOperator::SubqueryFilter {
                field,
                op,
                subquery_plan,
            } => {
                subquery_filters.push((field.clone(), op.clone(), *subquery_plan.clone()));
            }
            crate::query::LogicalOperator::FilterRelational {
                field,
                op: rel_op,
                value,
            } => {
                relational_filters.push((field.clone(), rel_op.clone(), value.clone()));
            }
            crate::query::LogicalOperator::VectorSearch {
                field,
                query_vec,
                min_score,
            } => {
                vector_searches.push((field.clone(), query_vec.clone(), *min_score));
            }
            crate::query::LogicalOperator::TextFilter { field, query } => {
                text_matches.push((field.clone(), query.clone()));
            }
            crate::query::LogicalOperator::Limit { top_k } => {
                limit = Some(*top_k);
                limit_pos = Some(op_idx);
            }
            crate::query::LogicalOperator::Project { fields } => {
                project = Some(fields.clone());
            }
            crate::query::LogicalOperator::Sort { field, desc } => {
                sort = Some((field.clone(), *desc));
            }
            // C2S6 legacy: `Traverse` has no physical operator; keep the
            // historical ignore (governor still reads it). Turning this into
            // an error without a physical impl would be a breaking change —
            // explicitly out of scope (design §4: no `Traverse` physical).
            crate::query::LogicalOperator::Traverse { .. } => {}
            // C2S6: anything else (today: `Dedup`; tomorrow: new operators)
            // compiles via the registry — this match never names extensions.
            _ => {
                pending_extensions.push((op_idx, op.clone()));
            }
        }
    }

    // MEM-01: el perfil de búsqueda puede forzar el modo en el plan físico.
    // Keyword descarta el vector search (queda solo el filtro léxico);
    // Vector descarta los filtros de texto (queda solo el vector search).
    // WIRE-08: en modo Hybrid con ambos brazos presentes, `rrf_k` del profile
    // SÍ afecta el path IQL — alimenta el operador `PhysicalRrfFusion` de abajo.
    // FIND-527: `candidate_k` también — fija la ventana del brazo ANN del plan
    // IQL vía `candidate_window` (antes se parseaba y se ignoraba aquí).
    if let Some(profile) = plan.search_profile {
        match profile.mode {
            SearchProfileMode::Keyword => {
                if !vector_searches.is_empty() {
                    tracing::warn!(
                        op = "iql_profile",
                        mode = "keyword",
                        dropped_vector_clauses = vector_searches.len(),
                        "PROFILE keyword discarded vector (~, min = ...) WHERE clause(s)"
                    );
                    vector_searches.clear();
                }
            }
            SearchProfileMode::Vector => {
                if !text_matches.is_empty() {
                    tracing::warn!(
                        op = "iql_profile",
                        mode = "vector",
                        dropped_text_clauses = text_matches.len(),
                        "PROFILE vector discarded lexical (~) WHERE clause(s)"
                    );
                    text_matches.clear();
                }
            }
            SearchProfileMode::Hybrid => {}
        }
    }

    // ---- CBO filter reordering (FIND-554) ----
    //
    // The ESTIMATE never removes a predicate from the plan. The estimate
    // comes from internal statistics — a different population than the rows
    // the query scans — so "sel >= 1.0" is an estimate, not a proof: a
    // filter whose value was present in the data used to vanish from the
    // plan, and the result of the query then depended on an internal
    // artifact (FIND-554).
    let mut with_sel: Vec<(f32, String, RelOp, FieldValue)> = relational_filters
        .drain(..)
        .map(|(f, op, v)| {
            let sel = storage.get_estimated_selectivity(&f, &op, &v);
            (sel, f, op, v)
        })
        .collect();
    with_sel.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    // A predicate the entity scope already implies is a NO-OP: it must not
    // shape the plan (the same query with and without it must return the
    // same rows — FIND-553) and it must not be applied either (applying it
    // would drop the typeless nodes the scope admits).
    let mut sorted_filters = Vec::with_capacity(with_sel.len());
    for (_sel, field, rel_op, value) in with_sel {
        // FIND-554 (revision P2-01, R2): the CBO **never** drops a predicate.
        // `type = <entity>` looked "implied" by the scope, but the entity can
        // also be a **namespace table** (MCP-29), whose records carry no
        // `type` at all: dropping the user's predicate there returned **more**
        // rows than the query asked for.
        sorted_filters.push((field, rel_op, value));
    }

    // ---- Build the physical operator chain ----
    // ponytail: predicate pushdown across joins not yet implemented.
    // All WHERE filters apply post-join. Push filters into join children
    // when alias is resolvable for better performance.

    // Determine the base operator (scan or join) and apply sorted_filters
    let mut rrf_fused = false;
    let mut current_operator: Box<dyn crate::query::PhysicalOperator + 'a> = if has_join {
        if !vector_searches.is_empty() {
            return Err(crate::error::Error::Iql(crate::error::ChainedError::msg(
                "vector similarity (~) predicates cannot be combined with JOIN at the top level",
            )));
        }
        // INVARIANT (B2b): `has_join` is set true only in the `Join` arm above,
        // which always sets `join_spec` in the same statement — `None` here is
        // unreachable via the public API. `ok_or_else` keeps E1 green and turns
        // a hypothetical inconsistency into `Schema` instead of a panic.
        let (left_plan, right_plan, left_field, right_field) = join_spec
            .ok_or_else(|| crate::error::Error::Schema("JOIN operator without join spec".into()))?;
        let left_op = optimize_and_compile_with(&left_plan, storage, embedder.clone())?;
        let right_op = optimize_and_compile_with(&right_plan, storage, embedder.clone())?;
        let mut join_op: Box<dyn crate::query::PhysicalOperator + 'a> =
            Box::new(crate::physical_plan::PhysicalNestedLoopJoin::new(
                left_op,
                right_op,
                left_field,
                right_field,
            ));
        // Apply post-join relational filters
        for (field, rel_op, value) in sorted_filters {
            join_op = Box::new(crate::physical_plan::PhysicalFilter::new(
                join_op, field, rel_op, value,
            ));
        }
        join_op
    } else if !vector_searches.is_empty() {
        // WIRE-08: RRF fusion operator — opt-in via `search_profile`. With a
        // profile, the vector arm and the lexical arm are fused (union
        // semantics, same shape as the SDK hybrid path); without one, the
        // proven vector-then-filter path below is byte-identical.
        let fuse_rrf = plan.search_profile.is_some() && !text_matches.is_empty();
        // FIND-313: the ANN candidate window oversamples the plan's LIMIT so
        // the entity scope, tombstones and downstream filters cannot starve
        // the page (the window used to be a hardcoded 5).
        // FIND-527: `PROFILE candidate_k` overrides that window.
        let candidate_k = candidate_window(plan.search_profile, limit);
        if fuse_rrf {
            // FIND-553: the vector arm is scoped by the queried entity too —
            // the fusion is a UNION, an out-of-scope node would leak into it.
            // FIND-563: with several `~` predicates the arm is their
            // intersection (see `compile_vector_chain`).
            let vector_arm =
                compile_vector_chain(&vector_searches, storage, &entity, candidate_k, &embedder)?;
            let mut lexical_arm: Box<dyn crate::query::PhysicalOperator + 'a> =
                Box::new(crate::physical_plan::PhysicalScan::new(storage, entity));
            for (field, query) in &text_matches {
                lexical_arm = Box::new(crate::physical_plan::PhysicalTextFilter::new(
                    lexical_arm,
                    field.clone(),
                    query.clone(),
                ));
            }
            let rrf_k = plan
                .search_profile
                .and_then(|profile| profile.rrf_k)
                .map(|k| k as f32)
                .unwrap_or(crate::search_profile::RRF_K);
            let mut fused: Box<dyn crate::query::PhysicalOperator + 'a> = Box::new(
                PhysicalRrfFusion::new(vec![vector_arm, lexical_arm], rrf_k)
                    .with_arm_labels(&["vector", "lexical"]),
            );
            for (field, rel_op, value) in sorted_filters {
                fused = Box::new(crate::physical_plan::PhysicalFilter::new(
                    fused, field, rel_op, value,
                ));
            }
            rrf_fused = true;
            fused
        } else if !sorted_filters.is_empty() {
            // FIND-521: a relational filter forces the EXHAUSTIVE order
            // (scan → filter → refine over the full stream). The ANN order
            // (top-k → post-filter) starves the page whenever a matching row
            // ranks below a non-matching one, so choosing between the two by
            // an estimate — which moves with the store's population — made the
            // ROWS a function of the estimate instead of the data. One order
            // for filtered vector queries: the plan decides HOW, never WHAT.
            //
            // ponytail: filtered vector queries lose the ANN shortcut (they
            // scan the entity). Ceiling + upgrade path: filtered ANN once the
            // index carries per-node label bitsets, so the predicates ride
            // `query_mask` instead of post-filtering.
            let mut chain: Box<dyn crate::query::PhysicalOperator + 'a> =
                Box::new(crate::physical_plan::PhysicalScan::new(storage, entity));
            for (field, rel_op, value) in sorted_filters {
                chain = Box::new(crate::physical_plan::PhysicalFilter::new(
                    chain, field, rel_op, value,
                ));
            }
            // FIND-563: EVERY `~` predicate refines the filtered stream —
            // the AND must apply all of them, not just the last one.
            //
            // FIND-1132: this path has NO `PhysicalVectorSearch` in the plan,
            // so the refine operator is the only entry point left to enforce
            // the canonical index dimension (FIND-411) on the embedded query.
            for (_field, query_text, min_score) in &vector_searches {
                let mut refine_op = crate::physical_plan::PhysicalVectorRefine::new(
                    chain,
                    query_text.clone(),
                    *min_score,
                )
                .with_index_dimension(storage.vec_index().vector_dimension());
                if let Some(e) = &embedder {
                    refine_op = refine_op.with_embedder(e.clone());
                }
                chain = Box::new(refine_op);
            }
            chain
        } else {
            // FIND-553: the vector arm is scoped by the queried entity — the
            // search runs over the whole index, so without the scope it
            // returned the neighbours of the ENTIRE store.
            // FIND-563: with several `~` predicates the chain is their
            // intersection (see `compile_vector_chain`).
            let mut vs_op =
                compile_vector_chain(&vector_searches, storage, &entity, candidate_k, &embedder)?;
            for (field, rel_op, value) in sorted_filters {
                vs_op = Box::new(crate::physical_plan::PhysicalFilter::new(
                    vs_op, field, rel_op, value,
                ));
            }
            vs_op
        }
    } else {
        let mut scan_op: Box<dyn crate::query::PhysicalOperator + 'a> =
            Box::new(crate::physical_plan::PhysicalScan::new(storage, entity));
        for (field, rel_op, value) in sorted_filters {
            scan_op = Box::new(crate::physical_plan::PhysicalFilter::new(
                scan_op, field, rel_op, value,
            ));
        }
        scan_op
    };

    // Apply SubqueryFilter operators on top of the chain
    for (field, op, subq_plan) in subquery_filters {
        // FIND-558: the scalar is the first field the subplan projects
        // (`SELECT price, name` ⇒ `price`), not the alphabetically-first
        // stored key. No `Project` op (e.g. `SELECT *`) ⇒ the operator
        // keeps its legacy fallback.
        let scalar_field = subq_plan.operators.iter().find_map(|lop| match lop {
            crate::query::LogicalOperator::Project { fields } => fields.first().cloned(),
            _ => None,
        });
        let subq_op = optimize_and_compile_with(&subq_plan, storage, embedder.clone())?;
        current_operator = Box::new(
            crate::physical_plan::PhysicalSubqueryFilter::new(current_operator, subq_op, field, op)
                .with_scalar_field(scalar_field),
        );
    }

    // Apply lexical text filters (phrase-aware) on top of the chain. With RRF
    // fusion the text condition is already an arm of the fused operator.
    if !rrf_fused {
        for (field, query) in text_matches {
            current_operator = Box::new(crate::physical_plan::PhysicalTextFilter::new(
                current_operator,
                field,
                query,
            ));
        }
    }

    if let Some((field, desc)) = sort {
        current_operator = Box::new(crate::physical_plan::PhysicalSort::new(
            current_operator,
            field,
            desc,
        ));
    }

    if let Some(fields) = project {
        current_operator = Box::new(crate::physical_plan::PhysicalProject::new(
            current_operator,
            fields,
        ));
    }

    // FIND-316: when the plan carries an `Aggregate` extension, `Limit`
    // must wrap at its plan position relative to the extensions (after
    // `Aggregate`, before `Offset`) — applying it in the fixed slot below
    // would cap the aggregate's INPUT rows and silently change every
    // aggregate value. Without an aggregate the historical fixed order
    // (sort → project → limit → extensions) is preserved untouched.
    let has_aggregate = pending_extensions
        .iter()
        .any(|(_, op)| matches!(op, crate::query::LogicalOperator::Aggregate { .. }));
    if has_aggregate {
        let registry = crate::operator_registry::OperatorRegistry::new();
        let mut limit_applied = limit.is_none();
        for (ext_pos, ext) in &pending_extensions {
            if !limit_applied && limit_pos.is_some_and(|lp| *ext_pos > lp) {
                current_operator = Box::new(crate::physical_plan::PhysicalLimit::new(
                    current_operator,
                    limit.unwrap_or(0),
                ));
                limit_applied = true;
            }
            current_operator = registry.compile(ext, current_operator)?;
        }
        if !limit_applied {
            current_operator = Box::new(crate::physical_plan::PhysicalLimit::new(
                current_operator,
                limit.unwrap_or(0),
            ));
        }
    } else {
        if let Some(lim) = limit {
            current_operator = Box::new(crate::physical_plan::PhysicalLimit::new(
                current_operator,
                lim,
            ));
        }

        // C2S6: wrap extension operators last (dispatch by name — adding an
        // operator means a new variant + `register`, never an arm above).
        // Extensions apply post-chain in plan order; like `sort/project/limit`
        // they wrap whatever the base chain produced.
        if !pending_extensions.is_empty() {
            let registry = crate::operator_registry::OperatorRegistry::new();
            for (_, ext) in &pending_extensions {
                current_operator = registry.compile(ext, current_operator)?;
            }
        }
    }

    Ok(current_operator)
}

// ── Unit tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Route classification ──────────────────────────────────────────────

    #[test]
    fn classify_hybrid_when_both_inputs_present() {
        assert_eq!(classify(Some("query"), true), SearchRoute::Hybrid);
    }

    #[test]
    fn classify_text_only_when_no_vector() {
        assert_eq!(classify(Some("query"), false), SearchRoute::TextOnly);
    }

    #[test]
    fn classify_vector_only_when_no_text() {
        assert_eq!(classify(None, true), SearchRoute::VectorOnly);
    }

    #[test]
    fn classify_empty_when_no_inputs() {
        assert_eq!(classify(None, false), SearchRoute::Empty);
    }

    // ── Route labels ─────────────────────────────────────────────────────

    #[test]
    fn route_labels_match_debug_report_strings() {
        assert_eq!(SearchRoute::Hybrid.label(), "hybrid");
        assert_eq!(SearchRoute::TextOnly.label(), "text-only");
        assert_eq!(SearchRoute::VectorOnly.label(), "vector-only");
        assert_eq!(SearchRoute::Empty.label(), "empty");
    }

    // ── optimize_and_compile ─────────────────────────────────────────────

    use crate::query::{LogicalOperator, LogicalPlan};

    #[test]
    fn optimize_and_compile_scan_only_produces_working_operator() {
        use crate::config::Config;
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let plan = LogicalPlan {
            operators: vec![LogicalOperator::Scan { entity: "*".into() }],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        assert!(op.next().unwrap().is_none(), "empty storage yields no rows");
        op.close().unwrap();
    }

    #[test]
    fn optimize_and_compile_scan_with_filter() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::query::RelOp;
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut node = UnifiedNode::new(1);
        node.relational
            .insert("type".into(), FieldValue::String("doc".into()));
        storage.insert(&node).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::FilterRelational {
                    field: "type".into(),
                    op: RelOp::Eq,
                    value: FieldValue::String("doc".into()),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        let result = op.next().unwrap();
        assert!(result.is_some(), "filter matching node should be returned");
        assert_eq!(result.unwrap().id, 1);
        assert!(op.next().unwrap().is_none(), "no more rows");
        op.close().unwrap();
    }

    #[test]
    fn optimize_and_compile_scan_filter_no_match() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::query::RelOp;
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut node = UnifiedNode::new(1);
        node.relational
            .insert("type".into(), FieldValue::String("doc".into()));
        storage.insert(&node).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::FilterRelational {
                    field: "type".into(),
                    op: RelOp::Eq,
                    value: FieldValue::String("note".into()),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        assert!(
            op.next().unwrap().is_none(),
            "filter excludes the only node"
        );
        op.close().unwrap();
    }

    #[test]
    fn optimize_and_compile_keeps_identity_filter() {
        // FIND-554: the CBO no longer eliminates a predicate because its
        // ESTIMATED selectivity is ≈ 1.0 — the estimate is not a proof. The
        // filter is kept in the plan; the row set is unchanged (the single
        // node matches it).
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::query::RelOp;
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut node = UnifiedNode::new(42);
        node.relational
            .insert("type".into(), FieldValue::String("doc".into()));
        storage.insert(&node).unwrap();

        // Plan: scan + filter on `type = doc` (identity — matches 100 % rows)
        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::FilterRelational {
                    field: "type".into(),
                    op: RelOp::Eq,
                    value: FieldValue::String("doc".into()),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        let result = op.next().unwrap();
        assert!(
            result.is_some(),
            "the kept identity filter still matches: the node must be returned"
        );
        assert_eq!(result.unwrap().id, 42);
        // No more rows
        assert!(op.next().unwrap().is_none());
        op.close().unwrap();
    }

    /// FIND-553 / FIND-554 / FIND-560 — the CBO and the vector-path scope.
    ///
    /// The invariant under test: the row set of a query must not depend on
    /// an internal artifact (the vector index population, the cardinality
    /// stats) and must not depend on whether a REDUNDANT predicate is
    /// present.
    mod find553 {
        use super::*;
        use crate::config::Config;
        use crate::node::{FieldValue, NodeFlags, UnifiedNode, VectorRepresentations};
        use crate::query::{LogicalOperator, LogicalPlan, RelOp};
        use crate::storage::{BackendKind, StorageEngine};
        use std::sync::Arc;
        use tempfile::tempdir;

        fn in_memory_storage() -> (StorageEngine, tempfile::TempDir) {
            let dir = tempdir().unwrap();
            let config = Config {
                backend_kind: BackendKind::InMemory,
                ..Default::default()
            };
            let storage =
                StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
                    .expect("Failed to open StorageEngine");
            (storage, dir)
        }

        /// Embedder seam: every query text maps to the same unit vector, so
        /// the HNSW ranks the candidates by their type, not by their vector.
        fn fixed_embedder() -> crate::physical_plan::QueryEmbedder {
            Arc::new(|_text: &str| -> crate::error::Result<Option<Vec<f32>>> {
                Ok(Some(vec![1.0, 0.0]))
            })
        }

        /// A node with a `type`, a `content` and a `tier`, plus a vector so
        /// the HNSW can find it.
        fn node_with_type(id: u128, type_name: &str) -> UnifiedNode {
            let mut node = UnifiedNode::new(id);
            node.relational
                .insert("type".into(), FieldValue::String(type_name.into()));
            node.relational
                .insert("content".into(), FieldValue::String("hello".into()));
            node.relational
                .insert("tier".into(), FieldValue::String("hot".into()));
            node.vector = VectorRepresentations::Full(vec![1.0, 0.0]);
            node.flags.set(NodeFlags::HAS_VECTOR);
            node
        }

        /// A node with NO `type` field and no namespace.
        ///
        /// The scope is an **OR** (type **or** namespace) exactly as the
        /// scan's is, so a node with neither is **out of every scope** — the
        /// same fallback as `scan.rs:94` (revision P2-01, R1).
        fn typeless_node(id: u128) -> UnifiedNode {
            let mut node = UnifiedNode::new(id);
            node.relational
                .insert("content".into(), FieldValue::String("hello".into()));
            node.vector = VectorRepresentations::Full(vec![1.0, 0.0]);
            node.flags.set(NodeFlags::HAS_VECTOR);
            node
        }

        /// An EMPTY vector index: the index population and the store
        /// population are different sets (FIND-554) — a store opened without
        /// its vector index, for instance.
        fn empty_index() -> Box<dyn crate::index_port::IndexPort> {
            Box::new(crate::index::graph::CPIndex::new_with_config(
                crate::index::graph::HnswConfig::default(),
            ))
        }

        fn drain(op: &mut dyn crate::query::PhysicalOperator) -> Vec<u128> {
            let mut ids = Vec::new();
            while let Some(node) = op.next().unwrap() {
                ids.push(node.id);
            }
            ids
        }

        fn plan_of(operators: Vec<LogicalOperator>) -> LogicalPlan {
            LogicalPlan {
                operators,
                temperature: 0.0,
                enforce_role: None,
                search_profile: None,
            }
        }

        fn run(storage: &StorageEngine, operators: Vec<LogicalOperator>) -> Vec<u128> {
            let plan = plan_of(operators);
            let mut op =
                optimize_and_compile_with(&plan, storage, Some(fixed_embedder())).expect("compile");
            op.open().expect("open");
            let ids = drain(op.as_mut());
            op.close().expect("close");
            ids
        }

        fn vector_search() -> LogicalOperator {
            LogicalOperator::VectorSearch {
                field: "content".into(),
                query_vec: "x".into(),
                min_score: -10.0,
            }
        }

        /// FIND-553: the vector path must return ONLY the nodes of the
        /// queried entity. Before the fix the search ran with `ALL_BITSET`
        /// over the whole index, so `FROM Doc` returned the neighbours of the
        /// ENTIRE store.
        #[test]
        fn f553_vector_path_is_scoped_by_the_entity() {
            let (storage, _dir) = in_memory_storage();
            storage.insert(&node_with_type(1, "Doc")).unwrap();
            storage.insert(&node_with_type(2, "Note")).unwrap();

            let ids = run(
                &storage,
                vec![
                    LogicalOperator::Scan {
                        entity: "Doc".into(),
                    },
                    vector_search(),
                    LogicalOperator::Limit { top_k: 5 },
                ],
            );

            assert_eq!(
                ids,
                vec![1],
                "the vector path must not return a node of another type"
            );
        }

        /// FIND-553: adding a relational filter that matches the scope must
        /// not change the row set. `FROM Doc WHERE content ~ "x"` and
        /// `FROM Doc WHERE content ~ "x", type = "Doc"` return the same rows.
        ///
        /// The filter is **applied** (the CBO never drops a predicate —
        /// revision P2-01, R2); it just does not remove anything here,
        /// because the node it matches is the one the scope already admits.
        #[test]
        fn f553_redundant_type_filter_returns_the_same_rows() {
            let (storage, _dir) = in_memory_storage();
            storage.insert(&node_with_type(1, "Doc")).unwrap();
            storage.insert(&node_with_type(2, "Note")).unwrap();

            let without = run(
                &storage,
                vec![
                    LogicalOperator::Scan {
                        entity: "Doc".into(),
                    },
                    vector_search(),
                    LogicalOperator::Limit { top_k: 5 },
                ],
            );
            let with = run(
                &storage,
                vec![
                    LogicalOperator::Scan {
                        entity: "Doc".into(),
                    },
                    LogicalOperator::FilterRelational {
                        field: "type".into(),
                        op: RelOp::Eq,
                        value: FieldValue::String("Doc".into()),
                    },
                    vector_search(),
                    LogicalOperator::Limit { top_k: 5 },
                ],
            );

            // Sorted: the ANN tie order is not part of the contract.
            let mut without = without;
            let mut with = with;
            without.sort_unstable();
            with.sort_unstable();
            assert_eq!(
                without, with,
                "a redundant predicate must not change the row set"
            );
        }

        /// FIND-553 (revision P2-01, R1): the vector scope must **replicate**
        /// the scan's: an **OR** of `type` and namespace, and a node with
        /// neither is **out of the scope** (the scan excludes it too).
        #[test]
        fn f553_typeless_node_is_out_of_scope() {
            let (storage, _dir) = in_memory_storage();
            storage.insert(&typeless_node(1)).unwrap();
            storage.insert(&node_with_type(2, "Note")).unwrap();

            let ids = run(
                &storage,
                vec![
                    LogicalOperator::Scan {
                        entity: "Doc".into(),
                    },
                    vector_search(),
                    LogicalOperator::Limit { top_k: 5 },
                ],
            );

            assert_eq!(
                ids,
                Vec::<u128>::new(),
                "a node with neither a type nor a namespace is out of every scope (the scan excludes it too)"
            );
        }

        /// FIND-553 (revision P2-01, R1): a node whose `type` does **not**
        /// match the entity but whose **namespace** does must be admitted —
        /// the scan admits it (the scope is an OR), so the vector path has to
        /// agree. Checking the type first and excluding on a mismatch made
        /// the two paths of the same query return different rows.
        #[test]
        fn f553_namespace_match_admits_a_node_with_another_type() {
            let (storage, _dir) = in_memory_storage();
            let mut node = node_with_type(1, "Note");
            node.relational.insert(
                crate::sdk::serialization::FIELD_NAMESPACE.into(),
                FieldValue::String("doc".into()),
            );
            storage.insert(&node).unwrap();

            let ids = run(
                &storage,
                vec![
                    LogicalOperator::Scan {
                        entity: "doc".into(),
                    },
                    vector_search(),
                    LogicalOperator::Limit { top_k: 5 },
                ],
            );

            assert_eq!(
                ids,
                vec![1],
                "a node whose namespace maps to the entity's table must be in scope, exactly as in the scan path"
            );
        }

        /// FIND-554: the CBO must not drop a predicate because its ESTIMATED
        /// selectivity is >= 1.0. The estimate comes from internal
        /// statistics — a different population than the rows the query scans
        /// — so "sel == 1.0" is an estimate, not a proof.
        #[test]
        fn f554_cbo_keeps_a_filter_whose_estimate_is_one() {
            let (storage, _dir) = in_memory_storage();
            for i in 0..10u128 {
                let type_name = if i == 0 { "doc" } else { "note" };
                let mut node = node_with_type(i + 1, type_name);
                // Hot tier → the record is served from the volatile cache, so
                // it stays readable even with an empty vector index.
                node.tier = crate::node::NodeTier::Hot;
                storage.insert(&node).unwrap();
            }
            // The vector index is a DIFFERENT population than the store: it
            // holds no node while the store holds ten (an index that was
            // never recovered, for instance).
            storage.indexes.hnsw.store(Arc::new(empty_index()));

            let ids = run(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    LogicalOperator::FilterRelational {
                        field: "type".into(),
                        op: RelOp::Eq,
                        value: FieldValue::String("doc".into()),
                    },
                ],
            );

            assert_eq!(
                ids,
                vec![1],
                "the predicate must survive the CBO: only the `doc` row matches"
            );
        }

        /// FIND-560: the result of a query must not depend on an internal
        /// statistics artifact. The same query, run with and without the
        /// cardinality stats, returns the SAME rows.
        #[test]
        fn f560_result_does_not_depend_on_the_cardinality_stats() {
            let (storage, _dir) = in_memory_storage();
            for i in 0..8u128 {
                storage.insert(&node_with_type(i + 1, "Doc")).unwrap();
            }
            let operators = vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::FilterRelational {
                    field: "tier".into(),
                    op: RelOp::Eq,
                    value: FieldValue::String("hot".into()),
                },
                vector_search(),
                LogicalOperator::Limit { top_k: 5 },
            ];

            let with_stats = run(&storage, operators.clone());

            // Drop the internal artifact: the field is no longer tracked.
            storage.cache.cardinality_stats.write().clear();

            let without_stats = run(&storage, operators);

            // Sorted: the ANN tie order is not part of the contract.
            let mut with_stats = with_stats;
            let mut without_stats = without_stats;
            with_stats.sort_unstable();
            without_stats.sort_unstable();
            assert_eq!(
                with_stats, without_stats,
                "the row set must not depend on the cardinality stats"
            );
        }
    }

    /// FIND-563 / FIND-313 — multiple `~` predicates and the candidate window.
    ///
    /// The invariant under test: every vector predicate the user wrote is
    /// part of the plan (the `WHERE` is an AND, so the row set is the
    /// INTERSECTION of the conditions), and the ANN candidate window is
    /// derived from the plan's `LIMIT`, not clamped to a hardcoded 5.
    ///
    /// FIND-527: `PROFILE candidate_k` overrides that derivation — it is the
    /// window the IQL vector arm actually asks the index for.
    #[test]
    fn f527_profile_candidate_k_sets_the_iql_candidate_window() {
        let limit = Some(10);
        assert_eq!(
            candidate_window(None, limit),
            vector_candidate_window(limit),
            "without a profile the window keeps its LIMIT derivation"
        );
        let explicit = crate::search_profile::SearchProfileConfig {
            candidate_k: Some(96),
            ..Default::default()
        };
        assert_eq!(
            candidate_window(Some(explicit), limit),
            96,
            "PROFILE candidate_k is the window, not a parsed-and-ignored value"
        );
        // Mirror `hybrid_candidate_budget`: never below the requested page.
        let starved = crate::search_profile::SearchProfileConfig {
            candidate_k: Some(2),
            ..Default::default()
        };
        assert_eq!(
            candidate_window(Some(starved), limit),
            10,
            "a candidate budget below LIMIT would starve the page"
        );
        // Review C1: the explicit value shares the derived window's 4096 cap.
        let absurd = crate::search_profile::SearchProfileConfig {
            candidate_k: Some(usize::MAX),
            ..Default::default()
        };
        assert_eq!(
            candidate_window(Some(absurd), limit),
            4096,
            "an unbounded candidate_k would make the ANN allocate gigabytes"
        );
    }

    // FIND-527's end-to-end test lives in `find563` below, where the storage
    // and embedder helpers already exist.
    mod find563 {
        use super::*;
        use crate::config::Config;
        use crate::node::{FieldValue, NodeFlags, UnifiedNode, VectorRepresentations};
        use crate::query::{LogicalOperator, LogicalPlan, RelOp};
        use crate::storage::{BackendKind, StorageEngine};
        use std::sync::Arc;
        use tempfile::tempdir;

        fn in_memory_storage() -> (StorageEngine, tempfile::TempDir) {
            let dir = tempdir().unwrap();
            let config = Config {
                backend_kind: BackendKind::InMemory,
                ..Default::default()
            };
            let storage =
                StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
                    .expect("Failed to open StorageEngine");
            (storage, dir)
        }

        /// Embedder seam that maps each query text to a DIFFERENT vector, so
        /// the two `~` predicates discriminate (a single fixed vector would
        /// make them indistinguishable and the tests vacuous).
        fn text_map_embedder() -> crate::physical_plan::QueryEmbedder {
            Arc::new(|text: &str| -> crate::error::Result<Option<Vec<f32>>> {
                Ok(Some(match text {
                    "y" => vec![0.0, 1.0],
                    _ => vec![1.0, 0.0], // "x" and anything else
                }))
            })
        }

        /// Fixed embedder: every query text embeds to the same unit vector.
        fn fixed_embedder() -> crate::physical_plan::QueryEmbedder {
            Arc::new(|_text: &str| -> crate::error::Result<Option<Vec<f32>>> {
                Ok(Some(vec![1.0, 0.0]))
            })
        }

        fn node_with_vec(id: u128, vec: Vec<f32>) -> UnifiedNode {
            let mut node = UnifiedNode::new(id);
            node.vector = VectorRepresentations::Full(vec);
            node.flags.set(NodeFlags::HAS_VECTOR);
            node
        }

        fn drain(op: &mut dyn crate::query::PhysicalOperator) -> Vec<u128> {
            let mut ids = Vec::new();
            while let Some(node) = op.next().unwrap() {
                ids.push(node.id);
            }
            ids
        }

        fn run_with(
            storage: &StorageEngine,
            operators: Vec<LogicalOperator>,
            embedder: crate::physical_plan::QueryEmbedder,
        ) -> Vec<u128> {
            let plan = LogicalPlan {
                operators,
                temperature: 0.0,
                enforce_role: None,
                search_profile: None,
            };
            let mut op =
                optimize_and_compile_with(&plan, storage, Some(embedder)).expect("compile");
            op.open().expect("open");
            let ids = drain(op.as_mut());
            op.close().expect("close");
            ids
        }

        fn vector_sim(text: &str, min_score: f32) -> LogicalOperator {
            LogicalOperator::VectorSearch {
                field: "content".into(),
                query_vec: text.into(),
                min_score,
            }
        }

        /// FIND-563: the `WHERE` is an AND — two `~` predicates must yield the
        /// INTERSECTION of the conditions. Before the fix the planner kept
        /// only the LAST `VectorSearch` in an `Option` slot, so the first
        /// condition silently vanished (this test then returned `{2, 3}`).
        #[test]
        fn f563_two_vector_predicates_intersect() {
            let (storage, _dir) = in_memory_storage();
            // Near "x" only (cos 1.0 / 0.0).
            storage.insert(&node_with_vec(1, vec![1.0, 0.0])).unwrap();
            // Near "y" only (cos 0.0 / 1.0).
            storage.insert(&node_with_vec(2, vec![0.0, 1.0])).unwrap();
            // Near both (cos ≈ 0.707 to each).
            storage.insert(&node_with_vec(3, vec![0.8, 0.8])).unwrap();

            let ids = run_with(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    vector_sim("x", 0.6),
                    vector_sim("y", 0.6),
                    LogicalOperator::Limit { top_k: 10 },
                ],
                text_map_embedder(),
            );

            assert_eq!(
                ids,
                vec![3],
                "WHERE ~x AND ~y must keep only the node satisfying BOTH predicates"
            );
        }

        /// FIND-527: the profile must reach the ANN **operator**, not just the
        /// helper — reverting the wiring to `vector_candidate_window(limit)`
        /// leaves the helper test green and this one red (five rows instead of
        /// two).
        #[test]
        fn f527_candidate_k_is_observed_end_to_end() {
            let (storage, _dir) = in_memory_storage();
            for id in 1..=5u128 {
                storage.insert(&node_with_vec(id, vec![1.0, 0.0])).unwrap();
            }
            let operators = vec![
                LogicalOperator::Scan { entity: "*".into() },
                vector_sim("x", 0.0),
                // No LIMIT: the default window is 64, so all five nodes flow.
            ];
            let plan_with = LogicalPlan {
                operators: operators.clone(),
                temperature: 0.0,
                enforce_role: None,
                search_profile: Some(crate::search_profile::SearchProfileConfig {
                    candidate_k: Some(2),
                    ..Default::default()
                }),
            };
            let plan_without = LogicalPlan {
                operators,
                temperature: 0.0,
                enforce_role: None,
                search_profile: None,
            };
            let rows = |plan: &LogicalPlan| {
                let mut op = optimize_and_compile_with(plan, &storage, Some(fixed_embedder()))
                    .expect("compile");
                op.open().expect("open");
                let ids = drain(op.as_mut());
                op.close().expect("close");
                ids
            };
            assert_eq!(
                rows(&plan_with).len(),
                2,
                "PROFILE candidate_k is the window the ANN is asked for"
            );
            assert_eq!(
                rows(&plan_without).len(),
                5,
                "without a profile the LIMIT-derived window (64) admits every node"
            );
        }

        /// FIND-563: a disjoint intersection is empty — with the bug only the
        /// last predicate survived and the query returned `{2}`.
        #[test]
        fn f563_disjoint_vector_predicates_yield_no_rows() {
            let (storage, _dir) = in_memory_storage();
            storage.insert(&node_with_vec(1, vec![1.0, 0.0])).unwrap();
            storage.insert(&node_with_vec(2, vec![0.0, 1.0])).unwrap();

            let ids = run_with(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    vector_sim("x", 0.9),
                    vector_sim("y", 0.9),
                    LogicalOperator::Limit { top_k: 10 },
                ],
                text_map_embedder(),
            );

            assert!(
                ids.is_empty(),
                "no node is within 0.9 of BOTH query vectors — the AND must be empty, got {ids:?}"
            );
        }

        /// FIND-563: the intersection also holds on the CBO's
        /// filter-before-vector path (high selectivity → scan → filter →
        /// refines). A predicate that survives only the last arm must not
        /// decide the row set.
        #[test]
        fn f563_intersection_holds_on_the_selective_path() {
            let (storage, _dir) = in_memory_storage();
            // Skew the `type` stats so `type = "doc"` estimates < 0.1.
            for i in 0..30u128 {
                let mut node = node_with_vec(100 + i, vec![0.0, 1.0]);
                node.relational
                    .insert("type".into(), FieldValue::String("note".into()));
                storage.insert(&node).unwrap();
            }
            for (id, vec) in [
                (1u128, vec![0.8, 0.8]), // doc near both
                (2u128, vec![1.0, 0.0]), // doc near "x" only
                (3u128, vec![0.0, 1.0]), // doc near "y" only
            ] {
                let mut node = node_with_vec(id, vec);
                node.relational
                    .insert("type".into(), FieldValue::String("doc".into()));
                storage.insert(&node).unwrap();
            }

            let ids = run_with(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    LogicalOperator::FilterRelational {
                        field: "type".into(),
                        op: RelOp::Eq,
                        value: FieldValue::String("doc".into()),
                    },
                    vector_sim("x", 0.6),
                    vector_sim("y", 0.6),
                    LogicalOperator::Limit { top_k: 10 },
                ],
                text_map_embedder(),
            );

            assert_eq!(
                ids,
                vec![1],
                "the selective path must apply BOTH vector predicates, not just the last"
            );
        }

        /// FIND-1132 (review P2-01 round 1): the filtered vector path is
        /// `Scan → Filter → Refine` (no ANN operator), so the dimension guard
        /// has to live in the refine. A mismatched query vector used to be
        /// dropped node by node by `cosine_similarity` → 0 rows silently.
        #[test]
        fn vector_filtered_path_rejects_mismatched_query_dimension() {
            let (storage, _dir) = in_memory_storage();
            for i in 0..30u128 {
                let mut node = node_with_vec(100 + i, vec![0.0, 1.0]);
                node.relational
                    .insert("type".into(), FieldValue::String("note".into()));
                storage.insert(&node).unwrap();
            }
            let mut doc = node_with_vec(1, vec![0.8, 0.8]);
            doc.relational
                .insert("type".into(), FieldValue::String("doc".into()));
            storage.insert(&doc).unwrap();
            assert_eq!(
                storage.vec_index().vector_dimension(),
                Some(2),
                "precondition: the index holds 2d vectors"
            );

            let operators = || {
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    LogicalOperator::FilterRelational {
                        field: "type".into(),
                        op: RelOp::Eq,
                        value: FieldValue::String("doc".into()),
                    },
                    vector_sim("x", 0.0),
                ]
            };

            // Control: the matching 2d embedder runs the same plan and finds the doc.
            assert_eq!(
                run_with(&storage, operators(), text_map_embedder()),
                vec![1],
                "control: the filtered path returns the matching doc"
            );

            // The mismatch must be an error, not an empty page.
            let three_d: crate::physical_plan::QueryEmbedder =
                Arc::new(|_text: &str| Ok(Some(vec![1.0, 0.0, 0.0])));
            let plan = LogicalPlan {
                operators: operators(),
                temperature: 0.0,
                enforce_role: None,
                search_profile: None,
            };
            let mut op =
                optimize_and_compile_with(&plan, &storage, Some(three_d)).expect("compile");
            match op
                .open()
                .expect_err("a 3d query against a 2d index must be an error")
            {
                crate::error::Error::DimensionMismatch { expected, got } => {
                    assert_eq!((expected, got), (2, 3))
                }
                other => panic!("expected DimensionMismatch, got {other:?}"),
            }
        }

        /// FIND-521: the SAME predicate over the SAME rows must return the SAME
        /// rows, whatever the CBO's selectivity estimate decides about HOW to
        /// fetch them (index vs scan). The estimate is derived from the
        /// population, so a store that grew unrelated rows used to change the
        /// answer: ANN top-k → post-filter starves the page, while the
        /// scan → filter → refine path is exhaustive.
        #[test]
        fn f521_selectivity_estimate_does_not_change_the_rows() {
            /// The three rows the query is about (cosine to `[1, 0]`: .8/.7/.6).
            fn matching_rows() -> [(u128, Vec<f32>); 3] {
                [
                    (1, vec![0.8, 0.6]),
                    (2, vec![0.7, 0.714]),
                    (3, vec![0.6, 0.8]),
                ]
            }

            fn run(extra_rows: usize) -> Vec<u128> {
                let (storage, _dir) = in_memory_storage();
                for (id, vec) in matching_rows() {
                    let mut node = node_with_vec(id, vec);
                    node.relational
                        .insert("type".into(), FieldValue::String("doc".into()));
                    storage.insert(&node).unwrap();
                }
                // Unrelated rows that carry NO `type` (they must not move the
                // cardinality estimate) but DO outrank the matches in the ANN:
                // they are the exact rows a post-filter throws away.
                for i in 0..extra_rows as u128 {
                    let mut node = node_with_vec(100 + i, vec![1.0, 0.0]);
                    node.flags.set(NodeFlags::HAS_VECTOR);
                    storage.insert(&node).unwrap();
                }

                run_with(
                    &storage,
                    vec![
                        LogicalOperator::Scan { entity: "*".into() },
                        LogicalOperator::FilterRelational {
                            field: "type".into(),
                            op: RelOp::Eq,
                            value: FieldValue::String("doc".into()),
                        },
                        vector_sim("x", 0.5),
                        LogicalOperator::Limit { top_k: 4 },
                    ],
                    text_map_embedder(),
                )
            }

            let mut only_matches = run(0);
            let mut crowded = run(30);
            only_matches.sort_unstable();
            crowded.sort_unstable();

            assert_eq!(only_matches, vec![1, 2, 3], "setup: all three rows match");
            assert_eq!(
                crowded, only_matches,
                "the same query over the same matching rows must not change because \
                 unrelated rows were added (the plan chooses HOW, never WHAT)"
            );
        }

        /// FIND-313: the ANN candidate window is derived from the plan's
        /// `LIMIT` (×4, clamped to [16, 4096]; 64 without a LIMIT).
        #[test]
        fn f313_candidate_window_is_limit_derived() {
            assert_eq!(crate::planner::vector_candidate_window(None), 64);
            assert_eq!(crate::planner::vector_candidate_window(Some(0)), 16);
            assert_eq!(crate::planner::vector_candidate_window(Some(3)), 16);
            assert_eq!(crate::planner::vector_candidate_window(Some(16)), 64);
            assert_eq!(crate::planner::vector_candidate_window(Some(100)), 400);
            assert_eq!(
                crate::planner::vector_candidate_window(Some(usize::MAX)),
                4096
            );
        }

        /// FIND-313: `LIMIT 10` on a vector-only query used to return at most
        /// 5 rows — the candidate window was a hardcoded 5 applied BEFORE the
        /// plan's `Limit`. The window now oversamples the limit.
        #[test]
        fn f313_limit_larger_than_five_is_honored() {
            let (storage, _dir) = in_memory_storage();
            for i in 1..=10u128 {
                storage.insert(&node_with_vec(i, vec![1.0, 0.0])).unwrap();
            }

            let ids = run_with(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    vector_sim("x", -10.0),
                    LogicalOperator::Limit { top_k: 10 },
                ],
                fixed_embedder(),
            );

            assert_eq!(
                ids.len(),
                10,
                "the vector arm must feed the LIMIT, not starve it at 5 rows"
            );
        }

        /// FIND-313: oversampling exists because post-filters remove hits —
        /// a relational filter after the vector search must still see enough
        /// candidates to fill the requested page.
        #[test]
        fn f313_oversampling_survives_post_filters() {
            let (storage, _dir) = in_memory_storage();
            // 10 candidates; only 8 carry `tier = hot`.
            for i in 1..=10u128 {
                let mut node = node_with_vec(i, vec![1.0, 0.0]);
                let tier = if i <= 8 { "hot" } else { "cold" };
                node.relational
                    .insert("tier".into(), FieldValue::String(tier.into()));
                storage.insert(&node).unwrap();
            }

            let ids = run_with(
                &storage,
                vec![
                    LogicalOperator::Scan { entity: "*".into() },
                    LogicalOperator::FilterRelational {
                        field: "tier".into(),
                        op: RelOp::Eq,
                        value: FieldValue::String("hot".into()),
                    },
                    vector_sim("x", -10.0),
                    LogicalOperator::Limit { top_k: 8 },
                ],
                fixed_embedder(),
            );

            assert_eq!(
                ids.len(),
                8,
                "the window must oversample so post-filters do not starve the page"
            );
        }
    }

    #[test]
    fn optimize_and_compile_with_sort_limit_project() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        for i in 0..5 {
            let mut node = UnifiedNode::new(i);
            node.relational
                .insert("val".into(), FieldValue::Int(i as i64));
            node.relational
                .insert("name".into(), FieldValue::String(format!("n_{}", i)));
            storage.insert(&node).unwrap();
        }

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::Sort {
                    field: "val".into(),
                    desc: true,
                },
                LogicalOperator::Project {
                    fields: vec!["val".into()],
                },
                LogicalOperator::Limit { top_k: 3 },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        let mut values = Vec::new();
        while let Some(node) = op.next().unwrap() {
            values.push(node.relational.get("val").cloned());
            // Project should remove the "name" field
            assert!(
                !node.relational.contains_key("name"),
                "project should remove non-projected fields"
            );
        }
        assert_eq!(values.len(), 3, "limit caps to 3");
        assert_eq!(values[0], Some(FieldValue::Int(4)), "highest first (desc)");
        assert_eq!(values[1], Some(FieldValue::Int(3)));
        assert_eq!(values[2], Some(FieldValue::Int(2)));
        op.close().unwrap();
    }
}

#[cfg(test)]
mod wire08_rrf_tests {
    use super::*;
    use crate::query::PhysicalOperator as _;
    use crate::query::{LogicalOperator, LogicalPlan};

    // ── WIRE-08: RRF fusion operator ─────────────────────────────────────────

    /// Minimal in-memory arm for RRF operator tests (rank order = vec order).
    struct MockRrfArm {
        nodes: Vec<UnifiedNode>,
        cursor: usize,
    }

    impl crate::query::PhysicalOperator for MockRrfArm {
        fn open(&mut self) -> crate::error::Result<()> {
            self.cursor = 0;
            Ok(())
        }
        fn next(&mut self) -> crate::error::Result<Option<UnifiedNode>> {
            if self.cursor < self.nodes.len() {
                let node = self.nodes[self.cursor].clone();
                self.cursor += 1;
                return Ok(Some(node));
            }
            Ok(None)
        }
        fn close(&mut self) -> crate::error::Result<()> {
            self.cursor = 0;
            Ok(())
        }
    }

    fn rrf_node(id: u128) -> UnifiedNode {
        UnifiedNode::new(id)
    }

    fn drain(op: &mut dyn crate::query::PhysicalOperator) -> Vec<u128> {
        let mut ids = Vec::new();
        while let Some(node) = op.next().unwrap() {
            ids.push(node.id);
        }
        ids
    }

    /// Embedding seam standing in for "this build has no embedding capability"
    /// (neither `remote-inference` nor `embed-local`): the vector arm stays
    /// empty — a build-time fact, not a provider failure.
    ///
    /// Injecting it keeps the premise of the `rrf_cbo_*` tests true in EVERY
    /// feature combination: without it, a build with `remote-inference` would
    /// embed the query (and fail, or filter) instead of leaving the arm empty.
    fn no_embedding_capability() -> crate::physical_plan::QueryEmbedder {
        std::sync::Arc::new(|_text: &str| -> crate::error::Result<Option<Vec<f32>>> { Ok(None) })
    }

    /// Embedding seam standing in for a provider OUTAGE (FIND-490): the vector
    /// arm cannot even open. Distinct from [`no_embedding_capability`], which
    /// is a build-time fact and leaves the arm empty instead of failing.
    fn failing_embedder() -> crate::physical_plan::QueryEmbedder {
        std::sync::Arc::new(|_text: &str| -> crate::error::Result<Option<Vec<f32>>> {
            Err(crate::error::Error::generic_error(
                "embedding provider down (FIND-490 test)".to_string(),
            ))
        })
    }

    /// An arm that cannot even `open` — stands in for a dead provider/index.
    struct FailingRrfArm;

    impl crate::query::PhysicalOperator for FailingRrfArm {
        fn open(&mut self) -> crate::error::Result<()> {
            Err(crate::error::Error::generic_error(
                "arm unavailable (FIND-490 test)".to_string(),
            ))
        }
        fn next(&mut self) -> crate::error::Result<Option<UnifiedNode>> {
            Ok(None)
        }
        fn close(&mut self) -> crate::error::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn rrf_fusion_scores_by_rank_and_dedups_overlap() {
        // arm1 = [1, 2], arm2 = [2, 3] with rrf_k = 60:
        // 2 → 1/61 + 1/61 = 0.03279; 1 → 1/61 = 0.01639; 3 → 1/62 = 0.01613.
        let arm1: Box<dyn crate::query::PhysicalOperator> = Box::new(MockRrfArm {
            nodes: vec![rrf_node(1), rrf_node(2)],
            cursor: 0,
        });
        let arm2: Box<dyn crate::query::PhysicalOperator> = Box::new(MockRrfArm {
            nodes: vec![rrf_node(2), rrf_node(3)],
            cursor: 0,
        });
        let mut fused = PhysicalRrfFusion::new(vec![arm1, arm2], 60.0);
        fused.open().unwrap();
        let ids = drain(&mut fused);
        fused.close().unwrap();
        assert_eq!(ids, vec![2, 1, 3], "overlap wins, ranks order the rest");
    }

    #[test]
    fn rrf_fusion_handles_empty_and_single_arms() {
        let empty: Box<dyn crate::query::PhysicalOperator> = Box::new(MockRrfArm {
            nodes: Vec::new(),
            cursor: 0,
        });
        let single: Box<dyn crate::query::PhysicalOperator> = Box::new(MockRrfArm {
            nodes: vec![rrf_node(7), rrf_node(8)],
            cursor: 0,
        });
        let mut fused = PhysicalRrfFusion::new(vec![empty, single], 60.0);
        fused.open().unwrap();
        let ids = drain(&mut fused);
        fused.close().unwrap();
        assert_eq!(ids, vec![7, 8], "empty arm contributes nothing");
    }

    #[test]
    #[serial_test::serial]
    fn rrf_cbo_fuses_arms_when_profile_is_present() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut alpha = UnifiedNode::new(1);
        alpha
            .relational
            .insert("content".into(), FieldValue::String("alpha beta".into()));
        storage.insert(&alpha).unwrap();
        let mut gamma = UnifiedNode::new(2);
        gamma
            .relational
            .insert("content".into(), FieldValue::String("gamma delta".into()));
        storage.insert(&gamma).unwrap();

        let operators = vec![
            LogicalOperator::Scan { entity: "*".into() },
            LogicalOperator::VectorSearch {
                field: "content".into(),
                query_vec: "alpha".into(),
                min_score: 0.0,
            },
            LogicalOperator::TextFilter {
                field: "content".into(),
                query: "alpha".into(),
            },
            LogicalOperator::Limit { top_k: 5 },
        ];

        // Without a profile: proven intersection path — the (empty, no embedding
        // capability) vector arm is post-filtered by text → zero rows.
        let plan_no_profile = LogicalPlan {
            operators: operators.clone(),
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };
        let mut op =
            optimize_and_compile_with(&plan_no_profile, &storage, Some(no_embedding_capability()))
                .unwrap();
        op.open().unwrap();
        assert!(
            op.next().unwrap().is_none(),
            "no profile keeps the pre-WIRE-08 intersection semantics"
        );
        op.close().unwrap();

        // With a Hybrid profile: RRF operator fuses the text arm (vector arm is
        // empty without embedding capability) → the text-only match survives.
        reset_rrf_arm_failure_stats();
        let plan_profile = LogicalPlan {
            operators,
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Hybrid,
                rrf_k: Some(60),
                candidate_k: None,
                ..Default::default()
            }),
        };
        let mut op =
            optimize_and_compile_with(&plan_profile, &storage, Some(no_embedding_capability()))
                .unwrap();
        op.open().unwrap();
        let row = op.next().unwrap().expect("fused row");
        assert_eq!(row.id, 1, "lexical arm match is returned by the fusion");
        assert!(op.next().unwrap().is_none());
        op.close().unwrap();
        assert_eq!(
            rrf_arm_failure_stats(),
            0,
            "healthy arms must never be counted as degraded (FIND-490 no-regression)"
        );
    }

    /// FIND-490: a dead vector arm must not take the hybrid query down. The
    /// lexical arm still answers, and the degradation is published — one WARN
    /// per failed arm plus the `rrf_arm_failure_stats` counter (a silent
    /// degrade would be the "0 hits" lie FIND-413 removed).
    #[test]
    #[serial_test::serial]
    fn f490_vector_arm_failure_degrades_to_the_lexical_arm() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut alpha = UnifiedNode::new(1);
        alpha
            .relational
            .insert("content".into(), FieldValue::String("alpha beta".into()));
        storage.insert(&alpha).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::VectorSearch {
                    field: "content".into(),
                    query_vec: "alpha".into(),
                    min_score: 0.0,
                },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "alpha".into(),
                },
                LogicalOperator::Limit { top_k: 5 },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Hybrid,
                rrf_k: Some(60),
                candidate_k: None,
                ..Default::default()
            }),
        };

        reset_rrf_arm_failure_stats();
        let mut op = optimize_and_compile_with(&plan, &storage, Some(failing_embedder()))
            .expect("compile with a dead embedding provider");
        op.open()
            .expect("a dead vector arm must not fail the hybrid query (FIND-490)");
        let mut ids = drain(op.as_mut());
        op.close().unwrap();
        ids.sort_unstable();
        assert_eq!(
            ids,
            vec![1],
            "the lexical arm must still answer when the vector arm is down"
        );
        assert_eq!(
            rrf_arm_failure_stats(),
            1,
            "the degraded arm must be observable (metric), not silent"
        );
    }

    /// FIND-490: with NO surviving arm the query must fail loudly. Degrading
    /// to an empty fusion would be the silent "0 hits" lie the finding bans.
    #[test]
    #[serial_test::serial]
    fn f490_all_arms_failing_stays_an_error() {
        reset_rrf_arm_failure_stats();
        let a: Box<dyn crate::query::PhysicalOperator> = Box::new(FailingRrfArm);
        let b: Box<dyn crate::query::PhysicalOperator> = Box::new(FailingRrfArm);
        let mut fused = PhysicalRrfFusion::new(vec![a, b], 60.0);
        let error = fused
            .open()
            .expect_err("no surviving arm must surface an error, never zero rows");
        assert!(
            error.to_string().contains("arm unavailable"),
            "the arm's own reason must reach the caller, got: {error}"
        );
    }

    #[test]
    fn rrf_cbo_applies_relational_filters_after_fusion() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::query::RelOp;
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut keep = UnifiedNode::new(1);
        keep.relational
            .insert("content".into(), FieldValue::String("alpha beta".into()));
        keep.relational
            .insert("tier".into(), FieldValue::String("hot".into()));
        storage.insert(&keep).unwrap();
        let mut drop = UnifiedNode::new(2);
        drop.relational
            .insert("content".into(), FieldValue::String("alpha gamma".into()));
        drop.relational
            .insert("tier".into(), FieldValue::String("cold".into()));
        storage.insert(&drop).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::VectorSearch {
                    field: "content".into(),
                    query_vec: "alpha".into(),
                    min_score: 0.0,
                },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "alpha".into(),
                },
                LogicalOperator::FilterRelational {
                    field: "tier".into(),
                    op: RelOp::Eq,
                    value: FieldValue::String("hot".into()),
                },
                LogicalOperator::Limit { top_k: 5 },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Hybrid,
                rrf_k: None,
                candidate_k: None,
                ..Default::default()
            }),
        };
        let mut op =
            optimize_and_compile_with(&plan, &storage, Some(no_embedding_capability())).unwrap();
        op.open().unwrap();
        let rows = drain(op.as_mut());
        op.close().unwrap();
        assert_eq!(rows, vec![1], "relational filter applies over fused rows");
    }

    #[test]
    fn rrf_cbo_keyword_profile_keeps_text_only_path() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut alpha = UnifiedNode::new(1);
        alpha
            .relational
            .insert("content".into(), FieldValue::String("alpha beta".into()));
        storage.insert(&alpha).unwrap();

        // Keyword mode clears the vector arm → plain scan + text filter path.
        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::VectorSearch {
                    field: "content".into(),
                    query_vec: "alpha".into(),
                    min_score: 0.0,
                },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "alpha".into(),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Keyword,
                rrf_k: None,
                candidate_k: None,
                ..Default::default()
            }),
        };
        let mut op = optimize_and_compile(&plan, &storage).unwrap();
        op.open().unwrap();
        let rows = drain(op.as_mut());
        op.close().unwrap();
        assert_eq!(rows, vec![1], "keyword mode keeps the text filter path");
    }

    #[test]
    fn join_combined_with_vector_search_returns_explicit_error() {
        use crate::config::Config;
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Join {
                    left_plan: Box::new(LogicalPlan {
                        operators: vec![LogicalOperator::Scan {
                            entity: "Person".into(),
                        }],
                        temperature: 0.0,
                        enforce_role: None,
                        search_profile: None,
                    }),
                    right_plan: Box::new(LogicalPlan {
                        operators: vec![LogicalOperator::Scan {
                            entity: "Address".into(),
                        }],
                        temperature: 0.0,
                        enforce_role: None,
                        search_profile: None,
                    }),
                    left_field: "p.addr_id".into(),
                    right_field: "a.id".into(),
                },
                LogicalOperator::VectorSearch {
                    field: "bio".into(),
                    query_vec: "engineer".into(),
                    min_score: 0.5,
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        let err = match optimize_and_compile(&plan, &storage) {
            Err(e) => e,
            Ok(_) => {
                panic!("JOIN + VectorSearch must fail loudly rather than dropping vector search")
            }
        };
        assert!(
            matches!(err, crate::error::Error::Iql(_)),
            "expected Error::Iql, got {err:?}"
        );
    }

    fn capture_planner_warnings<F: FnOnce()>(f: F) -> String {
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

        impl std::io::Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0
                    .lock()
                    .expect("capture buffer")
                    .extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CaptureWriter {
            type Writer = CaptureWriter;
            fn make_writer(&'a self) -> Self::Writer {
                self.clone()
            }
        }

        let sink = CaptureWriter::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(sink.clone())
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let bytes = sink.0.lock().expect("capture buffer").clone();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[test]
    fn profile_keyword_warns_when_discarding_vector_clauses() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut alpha = UnifiedNode::new(1);
        alpha
            .relational
            .insert("content".into(), FieldValue::String("alpha beta".into()));
        storage.insert(&alpha).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::VectorSearch {
                    field: "content".into(),
                    query_vec: "alpha".into(),
                    min_score: 0.5,
                },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "alpha".into(),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Keyword,
                rrf_k: None,
                candidate_k: None,
                ..Default::default()
            }),
        };

        let mut rows = Vec::new();
        let warnings = capture_planner_warnings(|| {
            let mut op = optimize_and_compile(&plan, &storage).unwrap();
            op.open().unwrap();
            rows = drain(op.as_mut());
            op.close().unwrap();
        });

        assert_eq!(rows, vec![1], "keyword mode keeps the lexical arm");
        assert!(
            warnings.contains("PROFILE keyword discarded vector"),
            "expected warn log for dropped vector clause, got: {warnings:?}"
        );
        assert!(
            warnings.contains("dropped_vector_clauses=1"),
            "expected dropped clause count in warn log, got: {warnings:?}"
        );
    }

    #[test]
    fn profile_vector_warns_when_discarding_text_clauses() {
        use crate::config::Config;
        use crate::node::{FieldValue, UnifiedNode};
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let mut node = UnifiedNode::new(1);
        node.relational.insert(
            "content".into(),
            FieldValue::String("unrelated text".into()),
        );
        storage.insert(&node).unwrap();

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::VectorSearch {
                    field: "content".into(),
                    query_vec: "alpha".into(),
                    min_score: 0.0,
                },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "must-not-match".into(),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Vector,
                rrf_k: None,
                candidate_k: None,
                ..Default::default()
            }),
        };

        // FIND-1156: el embedder del entorno por defecto es Ollama
        // (localhost:11434); el seam de test evita depender de un servicio vivo.
        let embedder: crate::physical_plan::QueryEmbedder =
            std::sync::Arc::new(|_text: &str| -> crate::error::Result<Option<Vec<f32>>> {
                Ok(Some(vec![1.0, 0.0]))
            });
        let warnings = capture_planner_warnings(|| {
            let mut op = optimize_and_compile_with(&plan, &storage, Some(embedder)).unwrap();
            op.open().unwrap();
            let _ = drain(op.as_mut());
            op.close().unwrap();
        });

        assert!(
            warnings.contains("PROFILE vector discarded lexical"),
            "expected warn log for dropped text clause, got: {warnings:?}"
        );
        assert!(
            warnings.contains("dropped_text_clauses=1"),
            "expected dropped clause count in warn log, got: {warnings:?}"
        );
    }

    #[test]
    fn profile_keyword_does_not_warn_without_vector_clauses() {
        use crate::config::Config;
        use crate::search_profile::{SearchProfileConfig, SearchProfileMode};
        use crate::storage::{BackendKind, StorageEngine};
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");

        let plan = LogicalPlan {
            operators: vec![
                LogicalOperator::Scan { entity: "*".into() },
                LogicalOperator::TextFilter {
                    field: "content".into(),
                    query: "alpha".into(),
                },
            ],
            temperature: 0.0,
            enforce_role: None,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Keyword,
                rrf_k: None,
                candidate_k: None,
                ..Default::default()
            }),
        };

        let warnings = capture_planner_warnings(|| {
            let mut op = optimize_and_compile(&plan, &storage).unwrap();
            op.open().unwrap();
            let _ = drain(op.as_mut());
            op.close().unwrap();
        });

        assert!(
            !warnings.contains("PROFILE keyword discarded"),
            "must not warn when no vector clauses are dropped, got: {warnings:?}"
        );
    }
}
