//! Fusion + profile helpers for hybrid retrieval (C2M3).
//!
//! Pure move of the planner-owned helpers that `sdk/search/*` already called
//! (`resolve_search_profile`, `search_mode`, `trimmed_text_query`,
//! `hybrid_candidate_budget`, `fuse_rrf*`, `sort_hits`). They operate purely
//! on SDK types, so `sdk` is their natural owner — this inversion removes the
//! `sdk/search → planner` edge while `planner` no longer imports `sdk` at
//! all. No semantic change: bodies and tests are verbatim moves.

use std::collections::BTreeMap;

use super::super::serialization::vector_types::{MemorySearchHit, MemorySearchRequest};
use super::super::types::HybridFusionReport;
use crate::search_profile::{
    SearchProfileMode, CANDIDATE_MULTIPLIER, MAX_CANDIDATE_BUDGET, MIN_CANDIDATE_BUDGET, RRF_K,
};

/// Derive the per-arm candidate budget for hybrid retrieval.
///
/// The budget is clamped to `[MIN_CANDIDATE_BUDGET, MAX_CANDIDATE_BUDGET]`
/// and never falls below `top_k` so that `fuse_rrf` always has enough
/// candidates to fill the requested result set.
pub fn hybrid_candidate_budget(top_k: usize, candidate_k: Option<usize>) -> usize {
    match candidate_k {
        Some(k) => k.max(top_k),
        None => top_k
            .saturating_mul(CANDIDATE_MULTIPLIER)
            .clamp(MIN_CANDIDATE_BUDGET, MAX_CANDIDATE_BUDGET)
            .max(top_k),
    }
}

/// Valores efectivos de fusión para un request con profile opcional (MEM-01).
///
/// Devuelve `(rrf_k, candidate_k)` efectivos: los valores del
/// [`SearchProfileConfig`](crate::search_profile::SearchProfileConfig) si están presentes,
/// o las constantes core (`RRF_K`, `hybrid_candidate_budget`) en caso contrario.
pub fn resolve_search_profile(request: &MemorySearchRequest) -> (f32, Option<usize>) {
    let profile = request.search_profile;
    let rrf_k = profile
        .and_then(|p| p.rrf_k)
        .map(|k| k as f32)
        .unwrap_or(RRF_K);
    let candidate_k = profile.and_then(|p| p.candidate_k);
    (rrf_k, candidate_k)
}

/// Pesos efectivos por modalidad para un request con profile opcional.
/// Devuelve `(dense_weight, lexical_weight, sparse_weight)` (fallback a 1.0 cada uno).
pub fn resolve_weights(request: &MemorySearchRequest) -> (f32, f32, f32) {
    match request.search_profile {
        Some(ref p) => (p.dense_weight(), p.lexical_weight(), p.sparse_weight()),
        None => (1.0, 1.0, 1.0),
    }
}

/// Modo de búsqueda efectivo de un request (default `Hybrid`, MEM-01).
///
/// FIND-122: cuando el caller no pasa `search_profile` y el router opt-in
/// (`VANTADB_SEARCH_ROUTER`) está activo, el modo sale de la tabla de features
/// de [`crate::search_profile::route_search_mode`]. Con el flag apagado la
/// expresión es la de siempre: `profile.mode` o `Hybrid`.
pub fn search_mode(request: &MemorySearchRequest) -> SearchProfileMode {
    // Fast path: the caller already decided — do not even read the env.
    if let Some(profile) = request.search_profile {
        return profile.mode;
    }
    search_mode_with_router(request, router_enabled())
}

/// [`search_mode`] con el flag del router explícito (seam de test: el env es
/// global al proceso y no se toca desde los tests).
pub(crate) fn search_mode_with_router(
    request: &MemorySearchRequest,
    router: bool,
) -> SearchProfileMode {
    if let Some(profile) = request.search_profile {
        return profile.mode;
    }
    if !router {
        return SearchProfileMode::default();
    }
    let features = crate::search_profile::QueryFeatures::from_query(
        trimmed_text_query(request),
        !request.query_vector.is_empty(),
    );
    crate::search_profile::route_search_mode(features)
}

/// `true` when the opt-in router is enabled: `VANTADB_SEARCH_ROUTER` is one of
/// `1`/`true`/`yes`/`on` (case-insensitive). Unset or off values leave it off;
/// an unrecognised value warns and stays off (core-engine R-5: env prefix
/// `VANTADB_*`, unknown value → warn + documented default, never panic).
fn router_enabled() -> bool {
    // Test builds never read the process env: it is global and would leak into
    // every search test. Routing is exercised through `search_mode_with_router`.
    if cfg!(test) {
        return false;
    }
    let Some(raw) = std::env::var_os("VANTADB_SEARCH_ROUTER") else {
        return false;
    };
    let Some(value) = raw.to_str() else {
        tracing::warn!("VANTADB_SEARCH_ROUTER is not valid Unicode; the search router stays off");
        return false;
    };
    let Some(enabled) = parse_router_flag(value) else {
        tracing::warn!(
            value,
            "unrecognised VANTADB_SEARCH_ROUTER value; the search router stays off"
        );
        return false;
    };
    enabled
}

/// `Some(true)` for the documented on values (`1`, `true`, `yes`, `on`),
/// `Some(false)` for the off ones (empty, `0`, `false`, `no`, `off`), `None`
/// for anything else. Case-insensitive, trimmed; pure (tested without the env).
pub(crate) fn parse_router_flag(value: &str) -> Option<bool> {
    let value = value.trim();
    if ["1", "true", "yes", "on"]
        .iter()
        .any(|on| value.eq_ignore_ascii_case(on))
    {
        Some(true)
    } else if ["", "0", "false", "no", "off"]
        .iter()
        .any(|off| value.eq_ignore_ascii_case(off))
    {
        Some(false)
    } else {
        None
    }
}

// ── Normalised request fields ─────────────────────────────────────────────

/// Extract the trimmed, non-empty text query from a search request.
pub fn trimmed_text_query(request: &MemorySearchRequest) -> Option<&str> {
    request
        .text_query
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

// ── RRF fusion ────────────────────────────────────────────────────────────

/// Fuse lexical and vector hit lists using Reciprocal Rank Fusion.
///
/// Each ranked hit contributes `1 / (RRF_K + rank + 1)` to its score in
/// the merged result. Hits appearing in both lists receive contributions
/// from both rankings. The returned list is sorted descending by score,
/// with ties broken by `key` then `node_id` for determinism.
#[cfg(any(debug_assertions, test))]
pub fn fuse_rrf(
    lexical_hits: Vec<MemorySearchHit>,
    vector_hits: Vec<MemorySearchHit>,
    rrf_k: f32,
) -> Vec<MemorySearchHit> {
    fuse_rrf_impl(lexical_hits, vector_hits, rrf_k, None).0
}

/// Same as [`fuse_rrf`] with an opt-in deterministic entity-cluster boost
/// (WIRE-05) and per-hit provenance.
///
/// `boost = None` is byte-identical to [`fuse_rrf`] (the base function
/// delegates here). With `Some(boost)`, fused hits that share an entity
/// cluster with at least one other fused candidate receive an additive
/// `weight × peers × 1/(rrf_k+1)` score delta before the final sort — so
/// co-occurring records of the same entity reinforce each other. The boost is
/// reversible: `score − delta == base_score` for every reported entry, and no
/// stored data is mutated.
#[allow(dead_code)]
pub fn fuse_rrf_with_entity_boost(
    lexical_hits: Vec<MemorySearchHit>,
    vector_hits: Vec<MemorySearchHit>,
    rrf_k: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, EntityBoostReport) {
    let (hits, _report, boost_report) = fuse_rrf_impl(lexical_hits, vector_hits, rrf_k, boost);
    (hits, boost_report)
}

/// Full RRF fusion with custom weights (hits + hybrid report + entity boost provenance).
pub(crate) fn fuse_rrf_impl_weighted(
    lexical_hits: Vec<MemorySearchHit>,
    vector_hits: Vec<MemorySearchHit>,
    rrf_k: f32,
    lexical_weight: f32,
    dense_weight: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, HybridFusionReport, EntityBoostReport) {
    tracing::debug!(
        "Fusing lexical candidates ({}) [w={}] and vector candidates ({}) [w={}] with RRF_K = {}",
        lexical_hits.len(),
        lexical_weight,
        vector_hits.len(),
        dense_weight,
        rrf_k
    );
    let text_candidates = lexical_hits.len();
    let vector_candidates = vector_hits.len();
    let mut fused: BTreeMap<(String, String), MemorySearchHit> = BTreeMap::new();
    apply_rrf_contributions_weighted(&mut fused, lexical_hits, rrf_k, lexical_weight);
    apply_rrf_contributions_weighted(&mut fused, vector_hits, rrf_k, dense_weight);

    let mut hits: Vec<_> = fused.into_values().collect();
    let boost_report = apply_entity_boost(&mut hits, boost, rrf_k);
    sort_hits(&mut hits);
    tracing::debug!("Fused candidates count: {}", hits.len());
    let report = HybridFusionReport {
        text_candidates,
        vector_candidates,
        fused_candidates: hits.len(),
        rrf_k: rrf_k as usize,
    };
    (hits, report, boost_report)
}

/// Full RRF fusion (hits + hybrid report + entity boost provenance).
/// Crate-internal entry used by the explain path so counts, boost provenance
/// and the fusion report come from the same pass.
pub(crate) fn fuse_rrf_impl(
    lexical_hits: Vec<MemorySearchHit>,
    vector_hits: Vec<MemorySearchHit>,
    rrf_k: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, HybridFusionReport, EntityBoostReport) {
    fuse_rrf_impl_weighted(lexical_hits, vector_hits, rrf_k, 1.0, 1.0, boost)
}

/// Fuse an arbitrary number of ranked candidate lists (lexical, dense, sparse,
/// ...) via reciprocal rank fusion. Each channel contributes RRF score by rank;
/// hits appearing in several channels accumulate contributions. Sorted
/// descending by score with deterministic tie-breaking (see `sort_hits`).
pub fn fuse_rrf_many(channels: Vec<Vec<MemorySearchHit>>, rrf_k: f32) -> Vec<MemorySearchHit> {
    fuse_rrf_many_impl(channels, rrf_k, None).0
}

/// Same as [`fuse_rrf_many`] with an opt-in entity-cluster boost (WIRE-05).
/// `boost = None` is byte-identical to [`fuse_rrf_many`].
#[allow(dead_code)]
pub fn fuse_rrf_many_with_entity_boost(
    channels: Vec<Vec<MemorySearchHit>>,
    rrf_k: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, EntityBoostReport) {
    fuse_rrf_many_impl(channels, rrf_k, boost)
}

/// Fuse ranked candidate lists with per-channel weights and entity boost.
pub fn fuse_rrf_many_weighted_with_entity_boost(
    channels: Vec<(Vec<MemorySearchHit>, f32)>,
    rrf_k: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, EntityBoostReport) {
    let mut fused: BTreeMap<(String, String), MemorySearchHit> = BTreeMap::new();
    for (channel, weight) in channels {
        apply_rrf_contributions_weighted(&mut fused, channel, rrf_k, weight);
    }
    let mut hits: Vec<_> = fused.into_values().collect();
    let boost_report = apply_entity_boost(&mut hits, boost, rrf_k);
    sort_hits(&mut hits);
    (hits, boost_report)
}

fn fuse_rrf_many_impl(
    channels: Vec<Vec<MemorySearchHit>>,
    rrf_k: f32,
    boost: Option<&EntityBoost>,
) -> (Vec<MemorySearchHit>, EntityBoostReport) {
    let weighted = channels.into_iter().map(|c| (c, 1.0)).collect();
    fuse_rrf_many_weighted_with_entity_boost(weighted, rrf_k, boost)
}

pub fn fuse_rrf_with_report(
    lexical_hits: Vec<MemorySearchHit>,
    vector_hits: Vec<MemorySearchHit>,
    rrf_k: f32,
) -> (Vec<MemorySearchHit>, HybridFusionReport) {
    let (hits, report, _boost_report) = fuse_rrf_impl(lexical_hits, vector_hits, rrf_k, None);
    (hits, report)
}

pub(crate) fn apply_rrf_contributions_weighted(
    fused: &mut BTreeMap<(String, String), MemorySearchHit>,
    hits: Vec<MemorySearchHit>,
    rrf_k: f32,
    weight: f32,
) {
    let effective_weight = if weight.is_finite() && weight > 0.0 {
        weight
    } else {
        1.0
    };
    for (rank, hit) in hits.into_iter().enumerate() {
        let contribution = effective_weight / (rrf_k + rank as f32 + 1.0);
        let identity = (hit.record.namespace.clone(), hit.record.key.clone());
        fused
            .entry(identity)
            .and_modify(|existing| existing.score += contribution)
            .or_insert_with(|| MemorySearchHit {
                record: hit.record,
                score: contribution,
                explanation: None,
            });
    }
}

// ── Entity boost (WIRE-05) ────────────────────────────────────────────────

/// Opt-in deterministic entity-cluster boost for RRF fusion (WIRE-05).
///
/// Maps fused-record identities `(namespace, key)` to a canonical entity
/// cluster label (typically produced by
/// [`crate::entity::linking`]). When two or more hits of the same cluster
/// co-occur in one fused candidate set, each of them receives an additive
/// `weight × (peers) × 1/(rrf_k+1)` delta — expressed as a fraction of the
/// strongest possible single-channel contribution, so the boost scales with
/// the configured `rrf_k`.
///
/// The boost is opt-in (`None`/empty → no-op) and reversible: it only reorders
/// scores at fusion time and every applied delta is reported in
/// [`EntityBoostReport`] together with the pre-boost score.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityBoost {
    links: BTreeMap<(String, String), String>,
    weight: f32,
}

impl EntityBoost {
    /// Default weight: a quarter of the strongest single-channel RRF
    /// contribution (`0.25 / (rrf_k + 1)`).
    pub const DEFAULT_WEIGHT: f32 = 0.25;

    /// Build an empty boost (no links; [`Self::DEFAULT_WEIGHT`]).
    pub fn new() -> Self {
        Self {
            links: BTreeMap::new(),
            weight: Self::DEFAULT_WEIGHT,
        }
    }

    /// Link one record identity to a cluster label (builder style).
    pub fn link(
        mut self,
        namespace: impl Into<String>,
        key: impl Into<String>,
        cluster: impl Into<String>,
    ) -> Self {
        self.links
            .insert((namespace.into(), key.into()), cluster.into());
        self
    }

    /// Override the boost weight (must be finite and positive to have effect;
    /// other values make the boost a documented no-op).
    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Effective boost weight.
    pub fn weight(&self) -> f32 {
        self.weight
    }

    /// `true` when no record is linked (the boost is a no-op).
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// Cluster label of one record identity, if linked.
    pub fn cluster_of(&self, namespace: &str, key: &str) -> Option<&str> {
        self.links
            .get(&(namespace.to_string(), key.to_string()))
            .map(String::as_str)
    }
}

impl Default for EntityBoost {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-hit provenance of an applied entity boost (WIRE-05).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityBoostProvenance {
    /// Canonical entity cluster label shared by the boosted hits.
    pub cluster: String,
    /// Identities (`"namespace\0key"`) of the other fused hits in the same
    /// cluster, sorted (the same convention as `debug::hit_identities`).
    pub peers: Vec<String>,
    /// Score before the boost (exact — recoverable via `base_score`; `score − delta ≈ base_score` within f32 rounding).
    pub base_score: f32,
    /// Additive delta applied to the hit score.
    pub delta: f32,
}

/// Per-hit provenance of one boost application, keyed by record identity.
///
/// Computed over the fused candidate set BEFORE `top_k` truncation and
/// `exclude_superseded` filtering: it may reference identities that are not
/// present in the returned `hits` (their peers still influence the ranking).
///
/// Empty when the boost is `None`, empty, or ineffective (no cluster has two
/// or more co-occurring hits).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EntityBoostReport {
    entries: BTreeMap<(String, String), EntityBoostProvenance>,
}

impl EntityBoostReport {
    /// `true` when no hit was boosted.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of boosted hits.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Provenance of one boosted hit, if any.
    pub fn get(&self, namespace: &str, key: &str) -> Option<&EntityBoostProvenance> {
        self.entries.get(&(namespace.to_string(), key.to_string()))
    }

    /// Iterate `((namespace, key), provenance)` pairs in identity order.
    pub fn iter(&self) -> impl Iterator<Item = (&(String, String), &EntityBoostProvenance)> {
        self.entries.iter()
    }
}

/// Result of [`crate::sdk::Embedded::search_with_entity_boost`] (WIRE-05).
///
/// `hits` is the final ranked list (with the opt-in entity boost applied when
/// a cluster had two or more co-occurring candidates); `boost_report` carries
/// the per-hit provenance of every applied delta (empty when the boost was a
/// no-op, e.g. an empty index or no co-occurring cluster members).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityBoostedSearch {
    /// Final ranked hits.
    pub hits: Vec<MemorySearchHit>,
    /// Per-hit provenance of the applied boost.
    pub boost_report: EntityBoostReport,
}

/// Apply the entity-cluster boost to already-fused hits and collect
/// per-hit provenance. A documented no-op (empty report) when the boost is
/// `None`, empty, its weight is not finite-positive, or `rrf_k` is invalid.
fn apply_entity_boost(
    hits: &mut [MemorySearchHit],
    boost: Option<&EntityBoost>,
    rrf_k: f32,
) -> EntityBoostReport {
    let mut report = EntityBoostReport::default();
    let Some(boost) = boost else {
        return report;
    };
    let denominator = rrf_k + 1.0;
    if boost.is_empty()
        || boost.weight <= 0.0
        || !boost.weight.is_finite()
        || !denominator.is_finite()
        || denominator <= 0.0
    {
        return report;
    }

    // Group hit positions by cluster label (BTreeMap → deterministic order).
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, hit) in hits.iter().enumerate() {
        if let Some(cluster) = boost.cluster_of(&hit.record.namespace, &hit.record.key) {
            groups.entry(cluster).or_default().push(index);
        }
    }

    let top_contribution = 1.0 / denominator;
    for (cluster, indices) in groups {
        if indices.len() < 2 {
            continue;
        }
        let delta = boost.weight * (indices.len() - 1) as f32 * top_contribution;
        for &index in &indices {
            let peers = indices
                .iter()
                .filter(|&&other| other != index)
                .map(|&other| {
                    format!(
                        "{}\0{}",
                        hits[other].record.namespace, hits[other].record.key
                    )
                })
                .collect();
            let base_score = hits[index].score;
            hits[index].score = base_score + delta;
            report.entries.insert(
                (
                    hits[index].record.namespace.clone(),
                    hits[index].record.key.clone(),
                ),
                EntityBoostProvenance {
                    cluster: cluster.to_string(),
                    peers,
                    base_score,
                    delta,
                },
            );
        }
    }
    report
}

// ── Sorting ───────────────────────────────────────────────────────────────

/// Score order shared by both sorts: descending, with `NaN` last.
///
/// `NaN` is unordered (`partial_cmp` → `None`); treating that as "equal" (the
/// old `unwrap_or(Equal)`) let the key tie-break promote a non-finite score to
/// rank 1. ±∞ keep their natural order (they compare).
fn cmp_score(a: &MemorySearchHit, b: &MemorySearchHit) -> std::cmp::Ordering {
    match (a.score.is_nan(), b.score.is_nan()) {
        (true, false) => return std::cmp::Ordering::Greater,
        (false, true) => return std::cmp::Ordering::Less,
        _ => {}
    }
    b.score
        .partial_cmp(&a.score)
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Sort hits descending by score; ties broken by `key` then `node_id`.
pub fn sort_hits(hits: &mut [MemorySearchHit]) {
    hits.sort_by(|a, b| {
        cmp_score(a, b)
            .then(a.record.key.cmp(&b.record.key))
            .then(a.record.node_id.cmp(&b.record.node_id))
    });
}

/// Sort hits of an explicit valid-time view (MGR-11): same order as
/// [`sort_hits`], except that hits with **equal** score are ordered by
/// `valid_at_ms` descending before the key.
///
/// A caller only reaches this after setting `as_of_ms`/`valid_window`, i.e. it
/// already opted into a temporal view. Two hits that tie on relevance are two
/// beliefs valid at the same instant; the one that became valid most recently
/// is the more current state (`valid_at_ms <= as_of_ms` is guaranteed by the
/// filter). No weights, no formula: an ordinal signal. Scores are never
/// changed and the default view (no temporal params) never calls this.
pub(crate) fn sort_hits_temporal(hits: &mut [MemorySearchHit]) {
    hits.sort_by(|a, b| {
        cmp_score(a, b)
            .then(b.record.valid_at_ms.cmp(&a.record.valid_at_ms))
            .then(a.record.key.cmp(&b.record.key))
            .then(a.record.node_id.cmp(&b.record.node_id))
    });
}

// ── Unit tests (verbatim move from planner.rs) ────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::{MemoryMetadata, MemoryRecord};
    use crate::search_profile::SearchProfileConfig;

    // ── Candidate budget ─────────────────────────────────────────────────

    #[test]
    fn budget_is_clamped_at_min() {
        assert_eq!(hybrid_candidate_budget(1, None), MIN_CANDIDATE_BUDGET);
    }

    #[test]
    fn budget_is_clamped_at_max_for_mid_range_top_k() {
        // top_k=64 → 64*4=256 = MAX_CANDIDATE_BUDGET; max(256, 64)=256
        let budget = hybrid_candidate_budget(64, None);
        assert_eq!(budget, MAX_CANDIDATE_BUDGET);
    }

    #[test]
    fn budget_returns_top_k_when_top_k_exceeds_max() {
        // top_k=10_000 → 10_000*4 clamped to 256; but max(256, 10_000)=10_000
        // The guardrail ensures we always fetch at least top_k candidates.
        let budget = hybrid_candidate_budget(10_000, None);
        assert!(budget >= 10_000);
    }

    #[test]
    fn budget_is_at_least_top_k() {
        // top_k=50 → 50*4=200 which is within [32,256]
        let budget = hybrid_candidate_budget(50, None);
        assert!(budget >= 50);
        assert_eq!(budget, 200);
    }

    #[test]
    fn budget_never_below_top_k_for_large_top_k() {
        // top_k=200 → 200*4=800 clamped to 256; but max(256, 200)=256 ≥ top_k
        let budget = hybrid_candidate_budget(200, None);
        assert!(budget >= 200);
    }

    // ── RRF fusion ───────────────────────────────────────────────────────

    fn make_hit(ns: &str, key: &str, score: f32, node_id: u128) -> MemorySearchHit {
        MemorySearchHit {
            record: MemoryRecord {
                namespace: ns.to_string(),
                key: key.to_string(),
                payload: String::new(),
                metadata: MemoryMetadata::new(),
                created_at_ms: 0,
                updated_at_ms: 0,
                expires_at_ms: Some(0),
                version: 0,
                node_id,
                vector: None,
                sparse_vector: None,
                superseded_by: None,
                superseded_at_ms: None,
                ..Default::default()
            },
            score,
            explanation: None,
        }
    }

    #[test]
    fn fuse_rrf_returns_deterministic_order() {
        let lex = vec![make_hit("ns", "a", 0.9, 1), make_hit("ns", "b", 0.8, 2)];
        let vec = vec![make_hit("ns", "b", 0.95, 2), make_hit("ns", "c", 0.7, 3)];
        let result = fuse_rrf(lex, vec, RRF_K);
        // "b" appears in both lists → highest combined RRF score
        assert_eq!(result[0].record.key, "b");
    }

    #[test]
    fn fuse_rrf_scores_are_positive() {
        let lex = vec![make_hit("ns", "x", 0.5, 10)];
        let vec = vec![make_hit("ns", "x", 0.5, 10)];
        let result = fuse_rrf(lex, vec, RRF_K);
        assert_eq!(result.len(), 1);
        assert!(result[0].score > 0.0);
    }

    #[test]
    fn fuse_rrf_deduplicates_same_namespace_key() {
        let lex = vec![make_hit("ns", "dup", 0.9, 99)];
        let vec = vec![make_hit("ns", "dup", 0.9, 99)];
        let result = fuse_rrf(lex, vec, RRF_K);
        assert_eq!(result.len(), 1, "same (namespace, key) must be merged");
    }

    #[test]
    fn sort_hits_is_deterministic_on_equal_scores() {
        let mut hits = vec![make_hit("ns", "z", 0.5, 20), make_hit("ns", "a", 0.5, 10)];
        sort_hits(&mut hits);
        assert_eq!(hits[0].record.key, "a", "ties broken alphabetically by key");
    }

    // ── trimmed_text_query ───────────────────────────────────────────────

    #[test]
    fn trimmed_text_query_none() {
        let req = MemorySearchRequest {
            text_query: None,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        assert_eq!(trimmed_text_query(&req), None);
    }

    #[test]
    fn trimmed_text_query_empty() {
        let req = MemorySearchRequest {
            text_query: Some(String::new()),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        assert_eq!(trimmed_text_query(&req), None);
    }

    #[test]
    fn trimmed_text_query_whitespace() {
        let req = MemorySearchRequest {
            text_query: Some("   ".into()),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        assert_eq!(trimmed_text_query(&req), None);
    }

    #[test]
    fn trimmed_text_query_valid() {
        let req = MemorySearchRequest {
            text_query: Some("hello world".into()),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        assert_eq!(trimmed_text_query(&req), Some("hello world"));
    }

    #[test]
    fn trimmed_text_query_trims_input() {
        let req = MemorySearchRequest {
            text_query: Some("  query  ".into()),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        assert_eq!(trimmed_text_query(&req), Some("query"));
    }

    // ── fuse_rrf_with_report ────────────────────────────────────────────

    #[test]
    fn fuse_rrf_with_report_counts() {
        let lex = vec![make_hit("ns", "a", 0.9, 1)];
        let vec = vec![make_hit("ns", "b", 0.8, 2)];
        let (_hits, report) = fuse_rrf_with_report(lex.clone(), vec.clone(), RRF_K);
        assert_eq!(report.text_candidates, 1);
        assert_eq!(report.vector_candidates, 1);
        assert_eq!(report.rrf_k, RRF_K as usize);
    }

    #[test]
    fn fuse_rrf_with_report_fused_results() {
        let lex = vec![make_hit("ns", "a", 0.9, 1)];
        let vec = vec![make_hit("ns", "a", 0.8, 1)];
        let (hits, _report) = fuse_rrf_with_report(lex, vec, RRF_K);
        assert_eq!(hits.len(), 1, "same key merged into one");
        let expected = 2.0 / (RRF_K + 1.0);
        assert!((hits[0].score - expected).abs() < 1e-6);
    }

    #[test]
    fn fuse_rrf_with_report_reports_custom_k() {
        let lex = vec![make_hit("ns", "a", 0.9, 1)];
        let vec = vec![make_hit("ns", "b", 0.8, 2)];
        let (_hits, report) = fuse_rrf_with_report(lex, vec, 100.0);
        assert_eq!(report.rrf_k, 100);
    }

    #[test]
    fn fuse_rrf_custom_k_changes_scores() {
        let lex = vec![make_hit("ns", "b", 0.8, 2)];
        let vec = vec![make_hit("ns", "b", 0.95, 2)];
        let default = fuse_rrf(lex.clone(), vec.clone(), RRF_K);
        let custom = fuse_rrf(lex, vec, 1.0);
        assert_eq!(default[0].record.key, "b");
        assert!(
            custom[0].score > default[0].score,
            "k menor => contribuciones mayores"
        );
    }

    #[test]
    fn resolve_search_profile_defaults_to_core_constants() {
        let req = MemorySearchRequest::default();
        let (rrf_k, candidate_k) = resolve_search_profile(&req);
        assert_eq!(rrf_k, RRF_K);
        assert_eq!(candidate_k, None);
    }

    #[test]
    fn resolve_search_profile_uses_profile_values() {
        let req = MemorySearchRequest {
            search_profile: Some(SearchProfileConfig {
                rrf_k: Some(100),
                candidate_k: Some(128),
                ..Default::default()
            }),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        };
        let (rrf_k, candidate_k) = resolve_search_profile(&req);
        assert_eq!(rrf_k, 100.0);
        assert_eq!(candidate_k, Some(128));
    }

    #[test]
    fn hybrid_candidate_budget_with_explicit_candidate_k() {
        assert_eq!(hybrid_candidate_budget(5, Some(50)), 50);
        assert_eq!(
            hybrid_candidate_budget(100, Some(50)),
            100,
            "nunca por debajo de top_k"
        );
    }

    // ── sort_hits edge cases ────────────────────────────────────────────

    #[test]
    fn sort_hits_descending_order() {
        let mut hits = vec![
            make_hit("ns", "a", 0.3, 1),
            make_hit("ns", "b", 0.9, 2),
            make_hit("ns", "c", 0.5, 3),
        ];
        sort_hits(&mut hits);
        assert_eq!(hits[0].record.key, "b", "highest score first");
        assert_eq!(hits[1].record.key, "c", "middle score second");
        assert_eq!(hits[2].record.key, "a", "lowest score last");
    }

    #[test]
    fn sort_hits_ties_broken_by_key_then_node_id() {
        let mut hits = vec![
            make_hit("ns", "c", 0.5, 3),
            make_hit("ns", "a", 0.5, 1),
            make_hit("ns", "b", 0.5, 2),
        ];
        sort_hits(&mut hits);
        assert_eq!(hits[0].record.key, "a", "ties broken alphabetically");
        assert_eq!(hits[1].record.key, "b");
        assert_eq!(hits[2].record.key, "c");
    }

    #[test]
    fn sort_hits_ties_same_key_different_node_id() {
        let mut hits = vec![make_hit("ns", "x", 0.5, 2), make_hit("ns", "x", 0.5, 1)];
        sort_hits(&mut hits);
        assert_eq!(hits[0].record.node_id, 1, "lower node_id first on tie");
        assert_eq!(hits[1].record.node_id, 2);
    }

    #[test]
    fn sort_hits_empty_list() {
        let mut hits: Vec<MemorySearchHit> = vec![];
        sort_hits(&mut hits);
        assert!(hits.is_empty());
    }

    #[test]
    fn sort_hits_puts_nan_last() {
        // A NaN score is unordered: `partial_cmp` returns None. Treating that
        // as "equal" let the key tie-break promote it to rank 1 (here "a"
        // would win over 0.9). It must sort last, never first.
        let mut hits = vec![
            make_hit("ns", "a", f32::NAN, 1),
            make_hit("ns", "b", 0.9, 2),
            make_hit("ns", "c", f32::INFINITY, 3),
        ];
        sort_hits(&mut hits);
        assert_eq!(hits[0].record.key, "c", "infinite keeps its natural order");
        assert_eq!(hits[1].record.key, "b");
        assert_eq!(hits[2].record.key, "a", "NaN must never win a ranking");
    }

    // ── Temporal ordering (MGR-11) ─────────────────────────────────────

    #[test]
    fn sort_hits_temporal_prefers_newer_valid_at_on_equal_scores() {
        let mut older = make_hit("ns", "a", 0.5, 1);
        older.record.valid_at_ms = 1_000;
        let mut newer = make_hit("ns", "b", 0.5, 2);
        newer.record.valid_at_ms = 2_000;

        let mut baseline = vec![older.clone(), newer.clone()];
        sort_hits(&mut baseline);
        assert_eq!(
            baseline[0].record.key, "a",
            "baseline (relevance only): alphabetical on ties"
        );

        let mut hits = vec![older, newer];
        sort_hits_temporal(&mut hits);
        assert_eq!(
            hits[0].record.key, "b",
            "equal relevance: the state that became valid most recently leads"
        );
    }

    #[test]
    fn sort_hits_temporal_keeps_score_primary() {
        let mut low = make_hit("ns", "a", 0.4, 1);
        low.record.valid_at_ms = 9_000;
        let mut high = make_hit("ns", "b", 0.9, 2);
        high.record.valid_at_ms = 1_000;
        let mut hits = vec![low, high];
        sort_hits_temporal(&mut hits);
        assert_eq!(
            hits[0].record.key, "b",
            "a newer valid_at never overtakes a higher score"
        );
    }

    #[test]
    fn sort_hits_temporal_is_deterministic_on_full_ties() {
        let mut z = make_hit("ns", "z", 0.5, 20);
        z.record.valid_at_ms = 1_000;
        let mut a = make_hit("ns", "a", 0.5, 10);
        a.record.valid_at_ms = 1_000;
        let mut hits = vec![z, a];
        sort_hits_temporal(&mut hits);
        assert_eq!(hits[0].record.key, "a", "full tie falls back to key order");
        assert_eq!(hits[1].record.key, "z");
    }

    #[test]
    fn sort_hits_temporal_puts_nan_last_even_when_newest() {
        let mut nan = make_hit("ns", "a", f32::NAN, 1);
        nan.record.valid_at_ms = 9_000;
        let finite = make_hit("ns", "b", 0.1, 2);
        let mut hits = vec![nan, finite];
        sort_hits_temporal(&mut hits);
        assert_eq!(hits[0].record.key, "b", "valid_at never rescues a NaN");
        assert_eq!(hits[1].record.key, "a");
    }

    // ── Entity boost (WIRE-05) ──────────────────────────────────────────

    /// x and y share a cluster; z is unlinked.
    fn linked_boost() -> EntityBoost {
        EntityBoost::new()
            .link("ns", "x", "cluster-x")
            .link("ns", "y", "cluster-x")
    }

    fn boosted_fixture() -> (Vec<MemorySearchHit>, Vec<MemorySearchHit>) {
        let lexical = vec![make_hit("ns", "x", 0.9, 1), make_hit("ns", "z", 0.8, 3)];
        let vector = vec![make_hit("ns", "y", 0.95, 2), make_hit("ns", "z", 0.7, 3)];
        (lexical, vector)
    }

    fn position(hits: &[MemorySearchHit], key: &str) -> usize {
        hits.iter()
            .position(|hit| hit.record.key == key)
            .expect("hit present")
    }

    #[test]
    fn fuse_rrf_with_entity_boost_off_is_byte_identical() {
        let (lexical, vector) = boosted_fixture();
        let plain = fuse_rrf(lexical.clone(), vector.clone(), RRF_K);
        let (boosted, report) = fuse_rrf_with_entity_boost(lexical, vector, RRF_K, None);
        assert_eq!(plain, boosted, "None boost must be byte-identical");
        assert!(report.is_empty());
    }

    #[test]
    fn fuse_rrf_with_entity_boost_empty_index_is_noop() {
        let (lexical, vector) = boosted_fixture();
        let plain = fuse_rrf(lexical.clone(), vector.clone(), RRF_K);
        let empty = EntityBoost::new();
        let (boosted, report) = fuse_rrf_with_entity_boost(lexical, vector, RRF_K, Some(&empty));
        assert_eq!(plain, boosted, "empty boost index must be a no-op");
        assert!(report.is_empty());
    }

    #[test]
    fn fuse_rrf_with_entity_boost_promotes_cluster_peers() {
        let (lexical, vector) = boosted_fixture();

        // OFF: z accumulates contributions from both channels and leads.
        let plain = fuse_rrf(lexical.clone(), vector.clone(), RRF_K);
        assert_eq!(
            plain
                .iter()
                .map(|h| h.record.key.as_str())
                .collect::<Vec<_>>(),
            vec!["z", "x", "y"],
            "baseline ranking before the boost"
        );

        // ON (weight = 1 top contribution): x and y overtake z.
        let boost = linked_boost().with_weight(1.0);
        let (boosted, report) = fuse_rrf_with_entity_boost(lexical, vector, RRF_K, Some(&boost));
        assert!(
            position(&boosted, "x") < position(&boosted, "z")
                && position(&boosted, "y") < position(&boosted, "z"),
            "cluster peers x and y must overtake unlinked z"
        );

        // Provenance: every boosted hit is reversible and explains itself.
        let x = report.get("ns", "x").expect("x boosted");
        assert_eq!(x.cluster, "cluster-x");
        assert_eq!(x.peers, vec!["ns\0y".to_string()]);
        assert!(
            report.get("ns", "z").is_none(),
            "unlinked hits carry no edge"
        );
        for (key, base) in [("x", 1.0 / (RRF_K + 1.0)), ("y", 1.0 / (RRF_K + 1.0))] {
            let provenance = report.get("ns", key).expect("peers boosted");
            let (score, delta) = boosted
                .iter()
                .find(|h| h.record.key == key)
                .map(|h| (h.score, provenance.delta))
                .expect("hit present");
            assert!((score - delta - base).abs() < 1e-6, "reversible score");
            assert!((provenance.base_score - base).abs() < 1e-6);
        }
    }

    #[test]
    fn fuse_rrf_with_entity_boost_is_deterministic() {
        let boost = linked_boost().with_weight(0.5);
        let (lexical, vector) = boosted_fixture();
        let first =
            fuse_rrf_with_entity_boost(lexical.clone(), vector.clone(), RRF_K, Some(&boost));
        let second = fuse_rrf_with_entity_boost(lexical, vector, RRF_K, Some(&boost));
        assert_eq!(first, second, "same inputs → same ranking + provenance");
    }

    #[test]
    fn fuse_rrf_with_entity_boost_singleton_cluster_is_noop() {
        // x is linked to y, but only x appears among the candidates.
        let lexical = vec![make_hit("ns", "x", 0.9, 1)];
        let vector = vec![make_hit("ns", "z", 0.7, 3)];
        let boost = linked_boost();
        let (boosted, report) =
            fuse_rrf_with_entity_boost(lexical.clone(), vector.clone(), RRF_K, Some(&boost));
        let plain = fuse_rrf(lexical, vector, RRF_K);
        assert_eq!(plain, boosted, "a lone cluster member gets no boost");
        assert!(report.is_empty());
    }

    #[test]
    fn fuse_rrf_with_entity_boost_non_finite_weight_is_noop() {
        let (lexical, vector) = boosted_fixture();
        let plain = fuse_rrf(lexical.clone(), vector.clone(), RRF_K);
        let bad = linked_boost().with_weight(f32::NAN);
        let (boosted, report) = fuse_rrf_with_entity_boost(lexical, vector, RRF_K, Some(&bad));
        assert_eq!(plain, boosted, "non-finite weight must not corrupt scores");
        assert!(report.is_empty());
    }

    #[test]
    fn fuse_rrf_many_with_entity_boost_off_is_byte_identical() {
        let (lexical, vector) = boosted_fixture();
        let plain = fuse_rrf_many(vec![lexical.clone(), vector.clone()], RRF_K);
        let (boosted, report) = fuse_rrf_many_with_entity_boost(vec![lexical, vector], RRF_K, None);
        assert_eq!(plain, boosted, "None boost must be byte-identical");
        assert!(report.is_empty());
    }

    #[test]
    fn fuse_rrf_many_with_entity_boost_promotes_cluster_peers() {
        let (lexical, vector) = boosted_fixture();
        let boost = linked_boost().with_weight(1.0);
        let (boosted, report) =
            fuse_rrf_many_with_entity_boost(vec![lexical, vector], RRF_K, Some(&boost));
        assert!(position(&boosted, "x") < position(&boosted, "z"));
        assert!(position(&boosted, "y") < position(&boosted, "z"));
        assert_eq!(report.len(), 2);
    }

    // ── Retrieval router (FIND-122) ─────────────────────────────────────

    fn request_with_text(text: &str) -> MemorySearchRequest {
        MemorySearchRequest {
            text_query: Some(text.into()),
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
            ..Default::default()
        }
    }

    #[test]
    fn router_flag_parses_only_documented_values() {
        for on in ["1", "true", "YES", " on "] {
            assert_eq!(
                parse_router_flag(on),
                Some(true),
                "{on:?} enables the router"
            );
        }
        for off in ["", "0", "false", "No", " off "] {
            assert_eq!(parse_router_flag(off), Some(false), "{off:?} disables it");
        }
        assert_eq!(
            parse_router_flag("maybe"),
            None,
            "unknown values are reported, never guessed"
        );
    }

    #[test]
    fn search_mode_without_router_is_byte_identical_to_the_profile_or_default() {
        let requests = [
            MemorySearchRequest::default(),
            request_with_text("hello world"),
            MemorySearchRequest {
                query_vector: vec![1.0, 0.0],
                ..Default::default()
            },
            MemorySearchRequest {
                text_query: Some("cat".into()),
                query_vector: vec![1.0, 0.0],
                ..Default::default()
            },
            MemorySearchRequest {
                search_profile: Some(SearchProfileConfig {
                    mode: SearchProfileMode::Keyword,
                    ..Default::default()
                }),
                ..Default::default()
            },
            MemorySearchRequest {
                search_profile: Some(SearchProfileConfig {
                    mode: SearchProfileMode::Vector,
                    ..Default::default()
                }),
                text_query: Some("cat".into()),
                ..Default::default()
            },
        ];
        for request in requests {
            let legacy = request
                .search_profile
                .map(|profile| profile.mode)
                .unwrap_or_default();
            assert_eq!(
                search_mode_with_router(&request, false),
                legacy,
                "router off must be byte-identical to the pre-FIND-122 expression"
            );
            // Test builds never read the env (`router_enabled` is forced off),
            // so the public entry is safe to assert against the same expression.
            assert_eq!(
                search_mode(&request),
                legacy,
                "search_mode under test must equal the legacy expression"
            );
        }
    }

    #[test]
    fn cjk_routes_vector_through_the_seam() {
        let request = MemorySearchRequest {
            text_query: Some("数据库".into()),
            query_vector: vec![1.0, 0.0],
            ..Default::default()
        };
        assert_eq!(
            search_mode_with_router(&request, true),
            SearchProfileMode::Vector
        );
    }

    #[test]
    fn search_mode_router_never_overrides_an_explicit_profile() {
        let request = MemorySearchRequest {
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Vector,
                ..Default::default()
            }),
            text_query: Some("wal fsync".into()),
            ..Default::default()
        };
        assert_eq!(
            search_mode_with_router(&request, true),
            SearchProfileMode::Vector,
            "an explicit profile is the caller's decision: the router never rewrites it"
        );
    }

    #[test]
    fn search_mode_router_routes_only_when_the_caller_passes_no_profile() {
        let short = request_with_text("wal fsync");
        assert_eq!(
            search_mode_with_router(&short, true),
            SearchProfileMode::Keyword,
            "a 2-token lookup routes lexical"
        );

        let natural = request_with_text("how does the storage engine handle concurrent writes");
        assert_eq!(
            search_mode_with_router(&natural, true),
            SearchProfileMode::Hybrid,
            "natural language keeps the default"
        );
    }
}
