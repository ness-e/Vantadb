//! Physical vector operators: HNSW search and brute-force cosine refine.
//!
//! Split out of the monolithic `physical_plan` module (REVIEW-05).

use crate::error::Result;
use crate::node::{DistanceMetric, UnifiedNode, VectorRepresentations};
use crate::query::PhysicalOperator;
use crate::storage::StorageEngine;
use std::sync::Arc;

/// Embeds a query text into a vector (FIND-413).
///
/// Production wiring resolves the env-selected provider; the hook exists so
/// the failure path is testable without a live provider (no ONNX, no server).
///
/// The seam mirrors the production contract exactly (see
/// [`default_query_vector`]), so a test can reproduce any of the three cases:
///
/// * `Ok(Some(vec))` — the query was embedded.
/// * `Ok(None)` — this build has no embedding capability compiled in (neither
///   `remote-inference` nor `embed-local`): the vector arm stays empty. That is
///   a build-time fact, not a provider failure.
/// * `Err(_)` — the provider failed. The error MUST reach the user: a failed
///   embedding is NOT "0 results".
///
/// `Arc` (not `Box`): the planner hands the same embedder to several operators
/// (join sides, subqueries) without cloning the closure itself.
pub(crate) type QueryEmbedder = Arc<dyn Fn(&str) -> Result<Option<Vec<f32>>> + Send + Sync>;

/// Embed the query with the env-selected provider (FIND-413).
///
/// * `Ok(Some(vec))` — the query was embedded.
/// * `Ok(None)` — this build has no embedding capability compiled in (neither
///   `remote-inference` nor `embed-local`): the vector arm stays empty. That is
///   a build-time fact, not a provider failure.
/// * `Err(_)` — the provider failed. The error MUST reach the user: a failed
///   embedding is NOT "0 results".
#[cfg(any(feature = "remote-inference", feature = "embed-local"))]
fn default_query_vector(text: &str) -> Result<Option<Vec<f32>>> {
    Ok(Some(crate::llm::embed_query(text)?))
}

/// One-shot notice for the build without embedding capability (FIND-413).
///
/// A vector plan opens once or twice per query and the fact does not change
/// between queries: warning on every `open()` is noise, not information.
#[cfg(not(any(feature = "remote-inference", feature = "embed-local")))]
static NO_EMBEDDING_CAPABILITY_WARNED: std::sync::Once = std::sync::Once::new();

/// Embed the query with the env-selected provider — this build has no
/// embedding capability compiled in (see the feature-gated variant).
#[cfg(not(any(feature = "remote-inference", feature = "embed-local")))]
fn default_query_vector(_text: &str) -> Result<Option<Vec<f32>>> {
    // Not silent: the vector arm is empty because the build cannot embed, and
    // the user must not read that as "the query matched nothing" (FIND-413).
    NO_EMBEDDING_CAPABILITY_WARNED.call_once(|| {
        tracing::warn!(
            "vector search without an embedding provider: this build has neither the \
             `remote-inference` nor the `embed-local` feature — the vector arm is empty \
             (rebuild with one of them to run semantic search)"
        );
    });
    Ok(None)
}

/// Reject a non-finite dense query vector, then enforce the index's canonical
/// dimension when it has one (FIND-1132, FIND-411).
///
/// The SDK applies exactly this rule at its entry points
/// (`sdk/api/search.rs:20,44`), but its finiteness helper lives in
/// `sdk::api::memory` — a module private to `sdk` — so the check is repeated
/// here instead of re-exporting SDK internals into the core. The wording is
/// kept identical to the SDK's: one mistake must read the same on every entry
/// point. `expected_dimension = None` means "no index authority here" (the
/// index holds no vector yet, or the operator is the refine one, which never
/// touches the index).
fn validate_query_vector(
    expected_dimension: Option<usize>,
    vector: &[f32],
    context: &str,
) -> Result<()> {
    if let Some((index, value)) = vector.iter().enumerate().find(|(_, x)| !x.is_finite()) {
        return Err(crate::error::Error::InvalidInput(format!(
            "{context}: dense vector contains non-finite component at index {index} ({value})"
        )));
    }
    crate::sdk::serialization::validate_vector_dimension(expected_dimension, vector.len())
}

// ─── Physical Vector Search Operator ─────────────────────────

/// Does `node` belong to the entity scope of `entity`?
///
/// Mirrors the scope of [`PhysicalScan`](crate::physical_plan::PhysicalScan)
/// (`scan.rs:73-92`): the entity names a TYPE (`FROM Doc`), a namespace
/// table (`FROM my_ns`, MCP-29) or a node id (`FROM Doc#42`).
///
/// FIND-553: a node with **no** `type` field is not "of another type" — the
/// scope treats it as "any type" ("sin tipo" = "cualquier tipo"). Without
/// that, a store whose records carry no `type` would silently return zero
/// rows from the vector path while the scan path returned them. A node that
/// carries a namespace is still scoped by it (namespace isolation).
pub(crate) fn node_in_entity_scope(node: &UnifiedNode, entity: &str) -> bool {
    if entity == "*" || entity.contains('#') {
        return true;
    }
    // The scope is an **OR**, exactly as in `scan.rs:73-94`: a node belongs to
    // the scope when its `type` is the entity **or** when its namespace maps to
    // the entity's table name (MCP-29). Checking the type first and
    // returning false on a mismatch made the two paths of the same query
    // disagree (a node with a `type` that does not match but a namespace
    // that does was admitted by the scan and dropped by the vector path).
    if let Some(crate::node::FieldValue::String(t)) = node.relational.get("type") {
        if t == entity {
            return true;
        }
    }
    if let Some(crate::node::FieldValue::String(ns)) = node
        .relational
        .get(crate::sdk::serialization::FIELD_NAMESPACE)
    {
        // MCP-29: a namespace table — the namespace decides (as in the scan).
        return crate::sdk::serialization::iql_table_name_for_namespace(ns) == entity;
    }
    // Neither a `type` nor a namespace: the node is not in the scope — the
    // same fallback as the scan.
    false
}

/// Historical candidate window of [`PhysicalVectorSearch`] (FIND-313).
///
/// The ANN search used to hardcode this value, so a vector-only query could
/// never return more than 5 rows regardless of the plan's `LIMIT`. The
/// constructor keeps it for backwards compatibility; the planner overrides
/// it via [`PhysicalVectorSearch::with_top_k`] with a LIMIT-derived window.
pub(crate) const DEFAULT_CANDIDATE_WINDOW: usize = 5;

/// Physical vector search operator using HNSW index.
pub struct PhysicalVectorSearch<'a> {
    /// Storage engine reference.
    storage: &'a StorageEngine,
    /// Text query to embed.
    query_vec_text: String,
    /// Minimum similarity score threshold.
    ///
    /// A floor on the canonical similarity space of IQL's `min` (cosine
    /// similarity, threshold in `[0, 1]`): the ANN branch and the refine
    /// branch apply the SAME floor (FIND-1131).
    min_score: f32,
    /// Re-score the ANN candidates in the `min` space (FIND-1131).
    ///
    /// The index scores with its own metric: cosine similarity for
    /// [`DistanceMetric::Cosine`], `-distance` (≤ 0) for `Euclidean`. IQL's
    /// `min` is a cosine-similarity floor, so a Euclidean score can never
    /// satisfy it (an exact match scores 0) while the refine branch of the
    /// SAME query always scores cosine. When the ANN scores are not cosine,
    /// `next` re-scores each candidate with the same call the refine operator
    /// uses (`VectorRepresentations::cosine_similarity`) before applying
    /// `min`. The ANN still selects/ranks the candidates with the index
    /// metric — only the `min` comparison is unified.
    rescore_min: bool,
    /// Embedded query vector, kept for the re-score (FIND-1131).
    query_vector: Option<VectorRepresentations>,
    /// Entity scope of the search (FIND-553).
    ///
    /// The HNSW search runs over the WHOLE index, so without a scope the
    /// operator returned the neighbours of the entire store. `None` = no
    /// scope (every indexed row).
    entity: Option<String>,
    /// Candidate window of the ANN search (FIND-313).
    ///
    /// This is the `k` the operator asks the index for — the candidate pool
    /// the entity scope, tombstones and downstream filters draw from. It
    /// must oversample the plan's `LIMIT` or post-filters starve the page;
    /// the planner derives it (`planner::vector_candidate_window`). The
    /// constructor default keeps the historical `5`.
    top_k: usize,
    /// Result node IDs from HNSW search.
    results: Vec<u128>,
    /// Pre-fetched nodes.
    prefetched: Vec<UnifiedNode>,
    /// Current position in the prefetched list.
    cursor: usize,
    /// Embedding hook (test seam): `None` → the env-selected provider.
    embedder: Option<QueryEmbedder>,
}

impl<'a> PhysicalVectorSearch<'a> {
    /// Create a new vector search operator.
    pub fn new(storage: &'a StorageEngine, query_text: String, min_score: f32) -> Self {
        Self {
            storage,
            query_vec_text: query_text,
            min_score,
            rescore_min: false,
            query_vector: None,
            entity: None,
            top_k: DEFAULT_CANDIDATE_WINDOW,
            results: Vec::new(),
            prefetched: Vec::new(),
            cursor: 0,
            embedder: None,
        }
    }

    /// Scope the search to an entity (FIND-553).
    ///
    /// `None` → no scope (every indexed row, the historical behaviour).
    /// `Some(entity)` → only the rows of that entity are returned; see
    /// `node_in_entity_scope`.
    pub fn with_entity(mut self, entity: Option<String>) -> Self {
        self.entity = entity;
        self
    }

    /// Set the ANN candidate window (FIND-313).
    ///
    /// `top_k` is the `k` asked of the index — wider than the plan's `LIMIT`
    /// on purpose, because the entity scope, tombstones and downstream
    /// filters discard candidates. The planner derives the value; tests and
    /// direct callers may set it explicitly.
    pub(crate) fn with_top_k(mut self, top_k: usize) -> Self {
        self.top_k = top_k;
        self
    }

    /// Inject the query embedder (test seam, FIND-413).
    ///
    /// `None` (the default) → the env-selected provider. A test injects
    /// `Ok(None)` to reproduce "this build has no embedding capability"
    /// without a live provider.
    pub(crate) fn with_embedder(mut self, embedder: QueryEmbedder) -> Self {
        self.embedder = Some(embedder);
        self
    }
}

impl PhysicalOperator for PhysicalVectorSearch<'_> {
    fn open(&mut self) -> Result<()> {
        self.results.clear();
        self.prefetched.clear();
        self.cursor = 0;
        self.rescore_min = false;
        self.query_vector = None;

        // FIND-413: a failed embedding must reach the user as an error — it is
        // NOT "0 results".
        let vector = match &self.embedder {
            Some(embed) => embed(&self.query_vec_text)?,
            None => default_query_vector(&self.query_vec_text)?,
        };

        if let Some(vec) = vector {
            // FIND-1132: the same entry-point guards as the SDK K-NN path
            // (`sdk/api/search.rs:20,44`). Without them the embedder's vector
            // went straight to `search_nearest`: a non-finite component or a
            // length that differs from the index dimension (FIND-411) answered
            // with the kernels' NaN sentinel and the search returned 0 rows —
            // the user reads "no data" instead of "the query is invalid".
            let index = self.storage.indexes.hnsw.load();
            validate_query_vector(index.vector_dimension(), &vec, "IQL vector search")?;
            // FIND-571 (QP-20): `vector_store[0]` was a latent panic — a
            // store whose segment registry holds no L0 segment crashed the
            // operator instead of erroring. `first()` + the same error the
            // storage layer reports (`vstore0`) keeps the failure loud.
            let Some(l0) = self.storage.persistence.vector_store.first() else {
                return Err(crate::error::Error::generic_error(
                    "corrupt storage: vector_store has no segment 0".to_string(),
                ));
            };
            let (metric, neighbors) = {
                let vs = l0.read();
                (
                    index.distance_metric(),
                    index.search_nearest(
                        &vec,
                        None,
                        None,
                        &crate::node::ALL_BITSET,
                        self.top_k,
                        Some(&*vs),
                    ),
                )
            };
            // FIND-1131: the ANN score lives on the index metric's scale, and
            // only the cosine scale is the `min` space. Every other metric
            // keeps its candidates here and is filtered in `next` by cosine.
            self.rescore_min = metric != DistanceMetric::Cosine;
            for (id, score) in neighbors {
                if !self.rescore_min && score < self.min_score {
                    continue;
                }
                self.results.push(id);
            }
            self.query_vector = Some(VectorRepresentations::Full(vec));
        }

        self.prefetched = self.storage.get_many(&self.results)?;
        // FIND-561: the candidate window is bounded in rows by `candidate_k`,
        // but a row can carry a large payload (memory records). Charge the
        // decoded window in bytes too, so this buffer cannot silently grow to
        // `candidate_k × payload`.
        let bytes = crate::physical_plan::nodes_resident_bytes(&self.prefetched);
        crate::physical_plan::ensure_materialization_cap("vector candidates", bytes)?;

        Ok(())
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        while self.cursor < self.prefetched.len() {
            let node = &self.prefetched[self.cursor];
            self.cursor += 1;

            // FIND-567: no per-node `is_deleted` probe. `get_many` already
            // drops tombstoned rows (cache flag + vstore `FLAG_TOMBSTONE`) and
            // the search ids come from the HNSW index, which removes deleted
            // nodes on `delete`.

            // FIND-553: the vector arm is scoped by the queried entity. The
            // scope is applied AFTER the top-k truncation, so the scoped row
            // set is always a SUBSET of the unscoped one (never bigger).
            //
            // ponytail: a filtered ANN search (top-k within the entity)
            // would need per-node label bitsets in the index — the bitsets
            // are never populated on insert (see sdk/search/vector.rs), so
            // the mask path rejects every candidate.
            if let Some(entity) = &self.entity {
                if !node_in_entity_scope(node, entity) {
                    continue;
                }
            }

            // FIND-1131: `min` is a cosine-similarity floor for EVERY index
            // metric. A candidate whose stored vector is not comparable (no
            // vector, dimension mismatch) has no similarity and cannot satisfy
            // the floor.
            if self.rescore_min {
                let passes = self
                    .query_vector
                    .as_ref()
                    .and_then(|q| node.vector.cosine_similarity(q))
                    .is_some_and(|sim| sim >= self.min_score);
                if !passes {
                    continue;
                }
            }

            return Ok(Some(node.clone()));
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        self.results.clear();
        self.prefetched.clear();
        self.query_vector = None;
        Ok(())
    }
}

// ─── Physical Vector Refine Operator (Brute Force Sim Check) ───

/// Physical vector refine operator that brute-force filters by cosine similarity.
pub struct PhysicalVectorRefine<'a> {
    /// Child operator.
    child: Box<dyn PhysicalOperator + 'a>,
    /// Text query to embed.
    query_vec_text: String,
    /// Minimum similarity score.
    min_score: f32,
    /// Embedded query vector.
    query_vector: Option<crate::node::VectorRepresentations>,
    /// Embedding hook (test seam) — see [`PhysicalVectorSearch::embedder`].
    embedder: Option<QueryEmbedder>,
    /// Canonical index dimension the embedded query is validated against
    /// (FIND-1132). `None` = this operator has no index authority: the ANN
    /// operator of the same chain opens first and enforces it. `Some` = the
    /// planner's filtered vector path (`Scan → Filter → Refine`, no ANN
    /// operator in the plan), where refine is the only entry point.
    index_dimension: Option<usize>,
}

impl<'a> PhysicalVectorRefine<'a> {
    /// Create a new vector refine operator.
    pub fn new(child: Box<dyn PhysicalOperator + 'a>, query_text: String, min_score: f32) -> Self {
        Self {
            child,
            query_vec_text: query_text,
            min_score,
            query_vector: None,
            embedder: None,
            index_dimension: None,
        }
    }

    /// Inject the query embedder (test seam, FIND-413) — see
    /// [`PhysicalVectorSearch::with_embedder`].
    pub(crate) fn with_embedder(mut self, embedder: QueryEmbedder) -> Self {
        self.embedder = Some(embedder);
        self
    }

    /// Set the canonical index dimension to validate the embedded query
    /// against (FIND-1132).
    ///
    /// The planner sets it only on the filtered vector path, which has no
    /// [`PhysicalVectorSearch`] to enforce the dimension (FIND-411). In the ANN
    /// chain this stays `None`: the search operator opens first and validates.
    pub(crate) fn with_index_dimension(mut self, dimension: Option<usize>) -> Self {
        self.index_dimension = dimension;
        self
    }
}

impl PhysicalOperator for PhysicalVectorRefine<'_> {
    fn open(&mut self) -> Result<()> {
        self.child.open()?;
        self.query_vector = None;

        // FIND-413: same contract as the search operator — the embedding error
        // is propagated, never degraded into "no rows".
        let vector = match &self.embedder {
            Some(embed) => embed(&self.query_vec_text)?,
            None => default_query_vector(&self.query_vec_text)?,
        };
        if let Some(vec) = vector {
            // FIND-1132: a non-finite refine vector is a caller mistake too
            // (`sdk/api/search.rs:20`). The dimension is checked only when the
            // planner supplied it (`with_index_dimension`): in the ANN chain
            // the search operator opens first (`self.child.open()` above) and
            // enforces the canonical index dimension (FIND-411); on the
            // filtered path refine is the only entry point.
            validate_query_vector(self.index_dimension, &vec, "IQL vector refine")?;
            self.query_vector = Some(crate::node::VectorRepresentations::Full(vec));
        }
        Ok(())
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        let q_vec = match &self.query_vector {
            Some(v) => v,
            None => return self.child.next(),
        };

        while let Some(node) = self.child.next()? {
            if let Some(sim) = node.vector.cosine_similarity(q_vec) {
                if sim >= self.min_score {
                    return Ok(Some(node));
                }
            }
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        self.query_vector = None;
        self.child.close()
    }
}

// ─── Tests (FIND-413) ────────────────────────────────────────────────

#[cfg(test)]
#[allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::error::Error;
    use crate::node::{NodeFlags, VectorRepresentations};
    use crate::storage::BackendKind;
    use tempfile::tempdir;

    /// Embedding hook that always fails — stands in for a local model that is
    /// not loaded or an inference server that is down (FIND-413).
    fn broken_embedder() -> QueryEmbedder {
        Arc::new(|_text: &str| -> Result<Option<Vec<f32>>> {
            Err(Error::Embedding(
                "local model not loaded: /nonexistent/model.onnx".to_string(),
            ))
        })
    }

    /// Healthy embedding hook — deterministic vector, no network and no ONNX.
    fn healthy_embedder() -> QueryEmbedder {
        Arc::new(|_text: &str| -> Result<Option<Vec<f32>>> { Ok(Some(vec![1.0, 0.0])) })
    }

    /// Embedding hook for a build with **no embedding capability** (neither
    /// `remote-inference` nor `embed-local`): the vector arm stays empty.
    ///
    /// This is the third case of the contract, and the one the planner tests
    /// pin: it is a build-time fact, not a provider failure.
    fn no_capability_embedder() -> QueryEmbedder {
        Arc::new(|_text: &str| -> Result<Option<Vec<f32>>> { Ok(None) })
    }

    fn in_memory_storage() -> (StorageEngine, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("open in-memory storage");
        (storage, dir)
    }

    /// A real HNSW index configured with `metric`, installed in the storage so
    /// the ANN path scores with THAT metric (the default index is cosine).
    /// `flat_threshold: None` forces the graph path instead of the flat scan.
    fn index_with_metric(
        metric: crate::node::DistanceMetric,
    ) -> Box<dyn crate::index_port::IndexPort> {
        Box::new(crate::index::graph::CPIndex::new_with_config(
            crate::index::graph::HnswConfig {
                m: 8,
                m_max0: 16,
                ef_construction: 50,
                ef_search: 50,
                ml: 1.0 / (8_f64).ln(),
                distance_metric: metric,
                flat_threshold: None,
                ..crate::index::graph::HnswConfig::default()
            },
        ))
    }

    /// Insert one 2-d vector node (the `healthy_embedder` query is `[1, 0]`).
    fn insert_vector_node(storage: &StorageEngine, id: u128, v: [f32; 2]) {
        let mut node = UnifiedNode::new(id);
        node.vector = VectorRepresentations::Full(v.to_vec());
        node.flags.set(NodeFlags::HAS_VECTOR);
        storage.insert(&node).unwrap();
    }

    /// Drain an operator to SORTED node ids: the comparison is order-independent
    /// (the ANN orders by the index score, the refine by the child stream).
    fn drain_ids(op: &mut dyn crate::query::PhysicalOperator) -> Vec<u128> {
        op.open().expect("open");
        let mut ids = Vec::new();
        while let Some(node) = op.next().expect("next") {
            ids.push(node.id);
        }
        op.close().expect("close");
        ids.sort_unstable();
        ids
    }

    fn ann_ids(storage: &StorageEngine, min: f32) -> Vec<u128> {
        let mut search = PhysicalVectorSearch::new(storage, "q".to_string(), min).with_top_k(8);
        search.embedder = Some(healthy_embedder());
        drain_ids(&mut search)
    }

    fn refine_ids(storage: &StorageEngine, min: f32) -> Vec<u128> {
        let child = crate::physical_plan::PhysicalScan::new(storage, "*".to_string());
        let mut refine = PhysicalVectorRefine::new(Box::new(child), "q".to_string(), min);
        refine.embedder = Some(healthy_embedder());
        drain_ids(&mut refine)
    }

    // FIND-1131 (Prove-It): the ANN branch scored with the INDEX metric
    // (`-distance ≤ 0` under Euclidean) while the refine branch always scores
    // cosine, and `min ∈ [0, 1]` cut both. On a Euclidean index `min > 0`
    // therefore discarded EVERY node from the ANN branch (even an exact match:
    // score 0 < min) while the same query with a relational filter (all
    // refine) kept them. `min` must select the same nodes on both branches.
    #[test]
    fn vector_min_euclidean_index_search_and_refine_agree() {
        let (storage, _dir) = in_memory_storage();
        storage.indexes.hnsw.store(Arc::new(index_with_metric(
            crate::node::DistanceMetric::Euclidean,
        )));
        assert_eq!(
            storage.indexes.hnsw.load().distance_metric(),
            crate::node::DistanceMetric::Euclidean,
            "the ANN must really score with the Euclidean metric or this test proves nothing"
        );

        insert_vector_node(&storage, 1, [1.0, 0.0]); // d = 0, cosine 1
        insert_vector_node(&storage, 2, [3.0, 0.0]); // d = 2, cosine 1
        insert_vector_node(&storage, 3, [0.0, 1.0]); // d = √2, cosine 0

        // min=0.0 → all; min=0.5 and min=0.9 → the two same-direction nodes.
        for min in [0.0_f32, 0.5, 0.9] {
            assert_eq!(
                ann_ids(&storage, min),
                refine_ids(&storage, min),
                "min={min}: the ANN branch and the refine branch must select the same nodes"
            );
        }
    }

    // The same agreement on the DEFAULT metric: `min` is cosine for a cosine
    // index too, so the fix must not move this path.
    #[test]
    fn vector_min_cosine_index_search_and_refine_agree() {
        let (storage, _dir) = in_memory_storage();
        assert_eq!(
            storage.indexes.hnsw.load().distance_metric(),
            crate::node::DistanceMetric::Cosine,
            "the default index metric is cosine"
        );

        insert_vector_node(&storage, 1, [1.0, 0.0]); // cosine 1
        insert_vector_node(&storage, 2, [0.6, 0.8]); // cosine 0.6
        insert_vector_node(&storage, 3, [0.0, 1.0]); // cosine 0
        for min in [0.0_f32, 0.5, 0.7] {
            assert_eq!(
                ann_ids(&storage, min),
                refine_ids(&storage, min),
                "min={min}: the ANN branch and the refine branch must select the same nodes"
            );
        }
    }

    // Prove-It (FIND-413): before the fix the operator swallowed the provider
    // error (`if let Ok(vec) = ...`) and the query returned "no results", so the
    // user diagnosed "I have no data" instead of "the provider is down".
    #[test]
    fn f413_vector_search_propagates_embedding_failure() {
        let (storage, _dir) = in_memory_storage();
        let mut op = PhysicalVectorSearch::new(&storage, "rust expert".to_string(), 0.5);
        op.embedder = Some(broken_embedder());

        let err = op
            .open()
            .expect_err("an embedding failure must be an error, not 0 hits");
        let msg = err.to_string();
        assert!(
            msg.contains("local model not loaded"),
            "the error must explain why the embedding failed: {msg}"
        );
    }

    // The good case stays distinguishable: a healthy provider with no match
    // is 0 hits, not an error.
    #[test]
    fn f413_vector_search_healthy_provider_without_match_is_zero_hits() {
        let (storage, _dir) = in_memory_storage();
        let mut op = PhysicalVectorSearch::new(&storage, "nothing matches".to_string(), 0.5);
        op.embedder = Some(healthy_embedder());

        op.open().expect("a healthy provider must not error");
        assert!(
            op.next().expect("next").is_none(),
            "no match → 0 hits, not an error"
        );
        op.close().expect("close");
    }

    // Guards the previous test against being vacuous: with a healthy provider
    // the vector arm really searches the index.
    #[test]
    fn f413_vector_search_healthy_provider_returns_matching_node() {
        let (storage, _dir) = in_memory_storage();
        let mut node = UnifiedNode::new(1);
        node.vector = VectorRepresentations::Full(vec![1.0, 0.0]);
        node.flags.set(NodeFlags::HAS_VECTOR);
        storage.insert(&node).unwrap();

        let mut op = PhysicalVectorSearch::new(&storage, "match".to_string(), -10.0);
        op.embedder = Some(healthy_embedder());
        op.open().expect("open");
        let hit = op
            .next()
            .expect("next")
            .expect("the indexed node must match");
        assert_eq!(hit.id, 1);
    }

    // The refine operator had the same swallow → same contract.
    #[test]
    fn f413_vector_refine_propagates_embedding_failure() {
        let (storage, _dir) = in_memory_storage();
        let child = crate::physical_plan::PhysicalScan::new(&storage, "*".to_string());
        let mut op = PhysicalVectorRefine::new(Box::new(child), "rust expert".to_string(), 0.5);
        op.embedder = Some(broken_embedder());

        let err = op
            .open()
            .expect_err("an embedding failure must be an error, not 0 hits");
        assert!(
            err.to_string().contains("local model not loaded"),
            "the error must explain why the embedding failed: {}",
            err
        );
    }

    // The third case of the contract (FIND-413): a build with no embedding
    // capability leaves the vector arm empty — that is a build-time fact, not
    // a provider failure, so it is neither an error nor a "0 hits" answer.
    #[test]
    fn f413_vector_search_without_embedding_capability_is_empty_arm() {
        let (storage, _dir) = in_memory_storage();
        let mut op = PhysicalVectorSearch::new(&storage, "rust expert".to_string(), 0.5);
        op.embedder = Some(no_capability_embedder());

        op.open()
            .expect("a build without embedding capability must not error");
        assert!(
            op.next().expect("next").is_none(),
            "the vector arm is empty: nothing to filter, no error"
        );
        op.close().expect("close");
    }

    // FIND-571 (QP-20): `self.storage.persistence.vector_store[0]` was a latent panic —
    // a store without segment 0 must surface an error, never crash the
    // operator. The error text matches the storage-layer contract
    // (`vstore0` in `storage/engine/coordinators.rs`).
    #[test]
    fn f571_missing_segment_zero_is_an_error_not_a_panic() {
        let (mut storage, _dir) = in_memory_storage();
        // Simulate the edge case the audit could not reach: a store whose
        // segment registry exists but holds no L0 segment.
        storage.persistence.vector_store.clear();

        let mut op = PhysicalVectorSearch::new(&storage, "q".to_string(), 0.5);
        op.embedder = Some(healthy_embedder());

        let err = op
            .open()
            .expect_err("a store without segment 0 must error, not panic");
        let msg = err.to_string();
        assert!(
            msg.contains("vector_store has no segment 0"),
            "the error must name the missing segment: {msg}"
        );
    }

    /// Embedding hook returning a fixed vector — lets a test hand the operator
    /// exactly the vector the validation must judge (finite, NaN, wrong length).
    fn embedder_returning(vector: Vec<f32>) -> QueryEmbedder {
        Arc::new(move |_text: &str| -> Result<Option<Vec<f32>>> { Ok(Some(vector.clone())) })
    }

    // FIND-1132 (Prove-It): the IQL vector path passed the embedder's vector
    // straight to `search_nearest`. The SDK rejects a non-finite vector at its
    // entry point (`sdk/api/search.rs:20`) while IQL let the kernels produce
    // their NaN sentinel and returned "0 results" — the user reads "no data".
    #[test]
    fn vector_search_rejects_non_finite_query_vector() {
        let (storage, _dir) = in_memory_storage();
        insert_vector_node(&storage, 1, [1.0, 0.0]);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut op = PhysicalVectorSearch::new(&storage, "q".to_string(), 0.0);
            op.embedder = Some(embedder_returning(vec![bad, 0.0]));
            let err = op
                .open()
                .expect_err("a non-finite query vector must be an error, not 0 hits");
            assert!(
                err.to_string().contains("non-finite"),
                "{bad}: the error must name the cause: {err}"
            );
        }
    }

    // FIND-1132 (Prove-It): same hole for the dimension. The index holds ONE
    // dimension (FIND-411) and `vector_dimension()` is the canonical rule; a
    // query of another length used to return 0 rows silently.
    #[test]
    fn vector_search_rejects_query_vector_with_mismatched_dimension() {
        let (storage, _dir) = in_memory_storage();
        insert_vector_node(&storage, 1, [1.0, 0.0]); // the index holds 2d vectors
        let mut op = PhysicalVectorSearch::new(&storage, "q".to_string(), 0.0);
        op.embedder = Some(embedder_returning(vec![1.0, 0.0, 0.0]));
        match op
            .open()
            .expect_err("a 3d query against a 2d index must be an error")
        {
            Error::DimensionMismatch { expected, got } => assert_eq!((expected, got), (2, 3)),
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    // FIND-1132: zero-norm is NOT a dimension/finiteness defect — the vector is
    // finite and has the right length, cosine is just undefined. The index owns
    // that case (warn + empty, AUDREP-55); this pins the distinction so a
    // future validation cannot swallow it into an error (or vice versa).
    #[test]
    fn vector_search_zero_norm_query_vector_is_empty_not_an_error() {
        let (storage, _dir) = in_memory_storage();
        insert_vector_node(&storage, 1, [1.0, 0.0]);
        let mut op = PhysicalVectorSearch::new(&storage, "q".to_string(), 0.0);
        op.embedder = Some(embedder_returning(vec![0.0, 0.0]));
        op.open()
            .expect("zero-norm is finite and dimension-compatible: not a validation error");
        assert!(
            op.next().expect("next").is_none(),
            "the index warns and returns no results (AUDREP-55)"
        );
        op.close().expect("close");
    }

    // FIND-1132: refine embeds its OWN text; a non-finite vector there was also
    // accepted (every node then dropped by `cosine_similarity`).
    #[test]
    fn vector_refine_rejects_non_finite_query_vector() {
        let (storage, _dir) = in_memory_storage();
        let child = crate::physical_plan::PhysicalScan::new(&storage, "*".to_string());
        let mut op = PhysicalVectorRefine::new(Box::new(child), "q".to_string(), 0.0);
        op.embedder = Some(embedder_returning(vec![f32::NAN]));
        let err = op
            .open()
            .expect_err("a non-finite refine query must be an error");
        assert!(err.to_string().contains("non-finite"), "got: {err}");
    }

    // FIND-1132: the IQL chain is search → refine(s). Both share the same
    // embedder (the planner injects one), and refine opens its child first, so
    // a mismatched query is rejected by the search operator instead of being
    // silently dropped node by node in refine (`cosine_similarity` → None).
    #[test]
    fn vector_chain_with_mismatched_query_dimension_errors_not_silent_drop() {
        let (storage, _dir) = in_memory_storage();
        insert_vector_node(&storage, 1, [1.0, 0.0]); // the index holds 2d vectors
        let embed = embedder_returning(vec![1.0, 0.0, 0.0]);
        let search = PhysicalVectorSearch::new(&storage, "q".to_string(), 0.0)
            .with_top_k(8)
            .with_embedder(embed.clone());
        let mut chain =
            PhysicalVectorRefine::new(Box::new(search), "q".to_string(), 0.0).with_embedder(embed);
        match chain
            .open()
            .expect_err("the chain must report the mismatch, not drop every row")
        {
            Error::DimensionMismatch { expected, got } => assert_eq!((expected, got), (2, 3)),
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    // FIND-1132: the filtered vector path (`Scan → Filter → Refine`, no ANN
    // operator) is the shape where refine is the ONLY entry point left; with
    // the canonical dimension set it must reject the mismatch instead of
    // dropping every row node by node (`cosine_similarity` → None).
    #[test]
    fn vector_refine_rejects_query_vector_with_mismatched_dimension() {
        let (storage, _dir) = in_memory_storage();
        let child = crate::physical_plan::PhysicalScan::new(&storage, "*".to_string());
        let mut op = PhysicalVectorRefine::new(Box::new(child), "q".to_string(), 0.0)
            .with_index_dimension(Some(2));
        op.embedder = Some(embedder_returning(vec![1.0, 0.0, 0.0]));
        match op
            .open()
            .expect_err("a 3d query against a 2d index must be an error")
        {
            Error::DimensionMismatch { expected, got } => assert_eq!((expected, got), (2, 3)),
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    // FIND-313: the candidate window is configurable. The constructor keeps
    // the historical default of 5; `with_top_k` widens it — the planner
    // derives the value from the plan's LIMIT (see `vector_candidate_window`).
    #[test]
    fn f313_with_top_k_widens_the_candidate_window() {
        let (storage, _dir) = in_memory_storage();
        for i in 1..=8u128 {
            let mut node = UnifiedNode::new(i);
            node.vector = VectorRepresentations::Full(vec![1.0, 0.0]);
            node.flags.set(NodeFlags::HAS_VECTOR);
            storage.insert(&node).unwrap();
        }

        fn count_hits(op: &mut PhysicalVectorSearch) -> usize {
            op.open().expect("open");
            let mut n = 0;
            while op.next().expect("next").is_some() {
                n += 1;
            }
            op.close().expect("close");
            n
        }

        let mut narrow = PhysicalVectorSearch::new(&storage, "q".to_string(), -10.0);
        narrow.embedder = Some(healthy_embedder());
        assert_eq!(
            count_hits(&mut narrow),
            5,
            "the historical default window is 5 candidates"
        );

        let mut wide = PhysicalVectorSearch::new(&storage, "q".to_string(), -10.0).with_top_k(64);
        wide.embedder = Some(healthy_embedder());
        assert_eq!(
            count_hits(&mut wide),
            8,
            "with_top_k must widen the window past the hardcoded 5"
        );
    }
}
