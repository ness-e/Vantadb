//! Graph-node and edge operations on `Embedded`.
//!
//! Owns direct node CRUD (`insert_node`, `get_node`, `delete_node`), edge
//! operations (`add_edge`, `remove_edge`), IQL execution (`query`), snapshot
//! export/restore (`collect_graph_nodes`, `restore_graph_nodes`), and the
//! segment-optimizer entry points (`vacuum`, `pipeline`, `optimizer_config`,
//! `set_optimizer_config` — colocated here because they share the engine
//! handle with node operations and are rarely used outside the graph path).
//!
//! Extracted from `sdk::api` (REVIEW-12, 2026-08-30).

use super::super::builder::Embedded;
use super::super::types::*;
use crate::backend::BackendPartition;
use crate::error::{Error, Result};
use crate::executor::Executor;
use crate::node::{FieldValue, UnifiedNode, VectorRepresentations};
use crate::sdk::serialization::{now_ms, validate_vector_dimension};
use serde::{Deserialize, Serialize};

/// MEMG-03 canonical lineage labels: edge `superseded_by` runs old → new
/// (mirrors `MemoryRecord::superseded_by`); edge `derived_from` runs
/// child → parent (mirrors `MemoryRecord::derived_from`). The record field is
/// canonical data; the edge is derived navigability created by the op
/// (`supersede`, derived `put`).
pub(crate) const LABEL_SUPERSEDED_BY: &str = "superseded_by";
pub(crate) const LABEL_SUPERSEDES_EDGE: &str = "supersedes_edge";
pub(crate) const LABEL_DERIVED_FROM: &str = "derived_from";
/// FIND-1087: edge `about` runs memory → code record (forward half on the
/// memory, reverse on the code record). It is navigability derived from the
/// code reference the memory record declares in its metadata, not a lineage
/// field: the sweep rebuilds it and the delete path detaches it.
pub(crate) const LABEL_ABOUT: &str = "about";

/// Ids marked in the Tombstones partition, resolved **once** per traversal.
///
/// FIND-1021: `get_many` already drops rows whose vector-store header is
/// tombstoned, but the ids of a graph export come from a raw
/// `scan_keys(Default)`, so the partition is the second (legacy) marker and has
/// to be consulted. Once per traversal, not once per node.
///
/// ponytail: no cap — the partition is only read here and only
/// `purge_permanent` deletes from it (same ceiling `physical_plan::scan`
/// declares); a writer that starts filling it needs a declared limit
/// (`memory-budget.md` R-4).
fn tombstone_ids(
    engine: &crate::storage::StorageEngine,
) -> Result<std::collections::HashSet<u128>> {
    let mut ids = std::collections::HashSet::new();
    for key_bytes in engine.backend.scan_keys(BackendPartition::Tombstones)? {
        if let Ok(arr) = <[u8; 16]>::try_from(key_bytes.as_slice()) {
            ids.insert(u128::from_le_bytes(arr));
        }
    }
    Ok(ids)
}

// ── Edge evidence (FIND-1075) ───────────────────────────────────────────────
//
// Provenance memory for graph edges. `add_edge` carries only label/weight/
// timestamp, so strategy/candidates/reported confidence live in a sidecar
// memory record keyed by the edge identity. Design and rationale:
// `docs/dev/research/find-1075-edge-evidence.md`.

/// Reserved namespace of the edge-evidence sidecar records.
///
/// Internal: the typed methods below are the contract, not this name. It is
/// observable in `list_namespaces`, in the audit log and in `export_all`
/// (declared limits), and it is not protected against user writes: the sweep
/// never deletes a record that does not carry the evidence generation mirror,
/// but a user can still write here.
const EDGE_EVIDENCE_NAMESPACE: &str = "__vanta_edge_evidence";

/// Metadata mirrors of an evidence record. The key and the JSON payload are
/// the authority; the mirrors exist so `list` can filter without opening
/// payloads. They must not use the reserved `__vanta_` prefix
/// (`serialization::RESERVED_PREFIX`).
const EVIDENCE_META_SOURCE: &str = "edge_source";
const EVIDENCE_META_TARGET: &str = "edge_target";
const EVIDENCE_META_LABEL: &str = "edge_label";
const EVIDENCE_META_EDGE_CREATED_AT_MS: &str = "edge_created_at_ms";
const EVIDENCE_META_ORIGIN: &str = "evidence_origin";
const EVIDENCE_META_STRATEGY: &str = "evidence_strategy";
const EVIDENCE_META_CONFIDENCE: &str = "evidence_confidence";

/// Where a resolution came from (C12 `evidence.origin`).
///
/// `#[non_exhaustive]`: the vocabulary may grow (`scip`, `lsp`, …) without a
/// breaking change.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceOrigin {
    /// Resolved from syntax (AST).
    Ast,
    /// Resolved by a textual/heuristic rule.
    Heuristic,
    /// Suggested by a model (embedding/LLM).
    Model,
    /// Origin not declared (legacy or unknown producer).
    #[default]
    Unknown,
}

impl EvidenceOrigin {
    /// Wire name matching the serde representation; used by the metadata
    /// mirror. Drift against serde is guarded by a unit test.
    fn wire_str(self) -> &'static str {
        match self {
            Self::Ast => "ast",
            Self::Heuristic => "heuristic",
            Self::Model => "model",
            Self::Unknown => "unknown",
        }
    }
}

/// Tolerant deserializer for [`EdgeEvidence::origin`]: unknown wire names
/// (written by a newer binary) map to [`EvidenceOrigin::Unknown`] instead of
/// erroring the whole payload.
fn origin_from_value<'de, D>(deserializer: D) -> std::result::Result<EvidenceOrigin, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    Ok(match raw.as_str() {
        "ast" => EvidenceOrigin::Ast,
        "heuristic" => EvidenceOrigin::Heuristic,
        "model" => EvidenceOrigin::Model,
        _ => EvidenceOrigin::Unknown,
    })
}

/// One competing target considered while resolving an edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceCandidate {
    /// Node id of the candidate target.
    #[serde(with = "crate::sdk::types::u128_serde")]
    pub target: u128,
    /// Why it was a candidate (e.g. `same_bare_name`), producer-defined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Producer-reported score for this candidate (never canonical confidence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f32>,
}

/// Source span the evidence points at (1-based lines, inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceSpan {
    /// First line of the span (1-based).
    pub start_line: u64,
    /// Last line of the span (1-based, inclusive).
    pub end_line: u64,
}

/// Resolution evidence reported by a producer for ONE directed edge.
///
/// This is the *reported* memory, not canonical truth: `confidence` is the
/// producer's number and never becomes [`MemoryRecord::confidence`], and
/// `reported_weight` is a suggested edge weight, a different axis from
/// confidence (C12: "peso ≠ confianza"). The edge identity
/// (`source → target`, label) is the record key, not a field here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct EdgeEvidence {
    /// Where the resolution came from.
    ///
    /// The persisted field is forward-tolerant: an origin written by a newer
    /// binary (e.g. `scip`) reads back as [`EvidenceOrigin::Unknown`] instead
    /// of failing the whole record as corrupt. Known origins round-trip
    /// exactly.
    #[serde(default, deserialize_with = "origin_from_value")]
    pub origin: EvidenceOrigin,
    /// Resolution strategy (e.g. `call_expression`, `textual_mention`,
    /// `scip`), producer-defined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<String>,
    /// Targets that competed during resolution; ambiguity is preserved here
    /// instead of being collapsed into a weight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<EvidenceCandidate>,
    /// Producer-reported confidence in `[0,1]` (a range, NOT a calibrated
    /// probability and NOT the canonical record confidence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
    /// Edge weight the producer suggests (optional; distinct from confidence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_weight: Option<f32>,
    /// Source span the evidence refers to, when the producer knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<EvidenceSpan>,
    /// Producer identity (tool/version), when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub producer: Option<String>,
}

impl EdgeEvidence {
    /// Boundary validation of a producer-reported evidence.
    ///
    /// Numbers must be finite (JSON cannot round-trip `NaN`/`±Inf` without
    /// ambiguity) and `confidence` must be within `[0,1]`; nothing is clamped.
    /// Runs on write and on read: a payload that parses but violates the
    /// contract is reported as corrupt, never returned as valid evidence.
    fn validate(&self) -> Result<()> {
        if let Some(confidence) = self.confidence {
            if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
                return Err(Error::Validation {
                    field: "confidence".into(),
                    reason: format!(
                        "confidence must be finite and within [0,1] (reported, never canonical); got {confidence}"
                    ),
                });
            }
        }
        if let Some(weight) = self.reported_weight {
            if !weight.is_finite() {
                return Err(Error::Validation {
                    field: "reported_weight".into(),
                    reason: "reported_weight must be finite".into(),
                });
            }
        }
        for candidate in &self.candidates {
            if let Some(score) = candidate.score {
                if !score.is_finite() {
                    return Err(Error::Validation {
                        field: "candidates".into(),
                        reason: format!(
                            "candidate score for target {} must be finite",
                            candidate.target
                        ),
                    });
                }
            }
        }
        if let Some(span) = self.span {
            if span.start_line == 0 || span.end_line < span.start_line {
                return Err(Error::Validation {
                    field: "span".into(),
                    reason: format!(
                        "span must be 1-based and ordered (start {} <= end {})",
                        span.start_line, span.end_line
                    ),
                });
            }
        }
        Ok(())
    }
}

/// Attachment state of an evidence record against the live edge, computed on
/// read (never persisted, so it cannot go stale).
///
/// `#[non_exhaustive]`: may grow (e.g. a future `Superseded`).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeEvidenceStatus {
    /// The edge exists and it is the generation the evidence was written for.
    Attached,
    /// The edge exists but was re-created since the evidence was written.
    Stale,
    /// The edge (or one of its endpoint nodes) no longer exists.
    Orphaned,
}

/// Evidence read back for one edge identity, with its live attachment status.
///
/// Output view: `Serialize` only. It is a snapshot (status computed from two
/// reads), not a persisted format, so there is nothing to deserialize.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EdgeEvidenceRecord {
    /// Source node id of the edge identity.
    #[serde(with = "crate::sdk::types::u128_serde")]
    pub source: u128,
    /// Target node id of the edge identity.
    #[serde(with = "crate::sdk::types::u128_serde")]
    pub target: u128,
    /// Edge label of the identity.
    pub label: String,
    /// The reported evidence.
    pub evidence: EdgeEvidence,
    /// Attachment state against the edge as it is now.
    pub status: EdgeEvidenceStatus,
    /// Edge generation (`created_at_ms` of the forward half) the evidence was
    /// written for.
    pub edge_created_at_ms: u64,
    /// Unix-ms of the last write of the evidence record.
    pub recorded_at_ms: u64,
}

/// Outcome of [`Embedded::reconcile_edge_evidence`].
///
/// `#[serde(default)]` at container level: every counter is additive, so a
/// consumer reading an older/newer JSON never fails on a missing field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EdgeEvidenceReport {
    /// Evidence records visited.
    pub scanned: u64,
    /// Records whose edge still matches their generation.
    pub attached: u64,
    /// Records whose edge was re-created (kept, reported).
    pub stale: u64,
    /// Records classified orphaned (edge gone). Deleted in a second phase
    /// unless the pre-delete re-check found the edge or the record back.
    pub orphaned: u64,
    /// Records actually deleted.
    pub deleted: u64,
    /// Records with our key shape but an unparseable/invalid payload or no
    /// generation while the edge is alive (kept, reported — never collapsed
    /// into "no evidence").
    pub corrupt: u64,
    /// Records in the sidecar namespace that are not ours (key does not parse
    /// as an edge identity): kept, never deleted.
    pub foreign: u64,
    /// Records that could not be classified because an edge read failed, plus
    /// records counted `orphaned` and kept at delete time because the edge
    /// could not be re-read (the counters overlap: this is a failure count,
    /// not a partition).
    pub errors: u64,
}

/// Deterministic, reversible key of the evidence record of one directed edge:
/// `{source:032x}:{target:032x}:{label}`.
///
/// Reversible on purpose: a `list` of the sidecar namespace shows which edge a
/// record belongs to without opening it, and a rebuild finds the same key.
fn edge_evidence_key(source: u128, target: u128, label: &str) -> Result<String> {
    if label.as_bytes().contains(&0) {
        return Err(Error::Validation {
            field: "label".into(),
            reason: "label must not contain NUL bytes".into(),
        });
    }
    let key = format!("{source:032x}:{target:032x}:{label}");
    if key.len() > 512 {
        return Err(Error::Validation {
            field: "label".into(),
            reason: format!(
                "edge evidence key would be {} bytes; the memory key limit is 512 (use a shorter label)",
                key.len()
            ),
        });
    }
    Ok(key)
}

/// Parse back [`edge_evidence_key`]: `(source, target, label)` or `None` when
/// the key is not one of ours. The identity in the key is the authority; the
/// metadata mirrors are not.
fn edge_evidence_identity(key: &str) -> Option<(u128, u128, String)> {
    let mut parts = key.splitn(3, ':');
    let source = u128::from_str_radix(parts.next()?, 16).ok()?;
    let target = u128::from_str_radix(parts.next()?, 16).ok()?;
    let label = parts.next()?.to_string();
    Some((source, target, label))
}

/// Read a `u64` metadata mirror.
///
/// The generation is written as a decimal `Value::String` because `created_at_ms`
/// is a full `u64` and `Value::Int` is `i64` (a cast would wrap above
/// `i64::MAX`); a legacy `Value::Int` is still read for tolerance.
fn evidence_meta_u64(record: &MemoryRecord, field: &str) -> Option<u64> {
    match record.metadata.get(field) {
        Some(Value::String(value)) => value.parse().ok(),
        Some(Value::Int(value)) if *value >= 0 => Some(*value as u64),
        _ => None,
    }
}

impl Embedded {
    /// Insert or update a node directly. The `input` provides id, content, vector, and fields.
    #[tracing::instrument(skip(self), err)]
    pub fn insert_node(&self, input: NodeInput) -> Result<()> {
        self.check_read_only()?;
        // FIND-570: `u128::MAX` is reserved for synthetic aggregate rows. The
        // id is caller-supplied and never validated, so without this guard a
        // real node could carry the marker and a consumer could not tell it
        // from an aggregate row.
        if input.id == crate::physical_plan::SYNTHETIC_ROW_ID {
            return Err(crate::error::Error::Validation {
                field: "id".to_string(),
                reason: "u128::MAX is reserved for synthetic aggregate rows".to_string(),
            });
        }
        let engine = self.engine_handle()?;
        let mut node = UnifiedNode::new(input.id);

        if let Some(content) = input.content {
            node.set_field("content", FieldValue::String(content));
        }

        for (key, value) in input.fields {
            node.set_field(key, value.into());
        }

        if let Some(vector) = input.vector.filter(|v| Self::usable_vector(v)) {
            // FIND-488: the index holds vectors of ONE dimension. A vector of
            // another length was accepted and then silently dropped at query
            // time (the NaN sentinel), so the node was invisible to search
            // without any error. Reject it at the entry point, like the
            // memory path does (FIND-411).
            validate_vector_dimension(engine.indexes.hnsw.load().vector_dimension(), vector.len())?;
            node.vector = VectorRepresentations::Full(vector);
            node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
        }

        engine.insert(&node)
    }

    /// Retrieve a node by its numeric id. Returns `None` if the id does not exist.
    #[tracing::instrument(skip(self), err)]
    pub fn get_node(&self, id: u128) -> Result<Option<NodeRecord>> {
        let engine = self.engine_handle()?;
        engine
            .get(id)
            .map(|node| node.map(|n| engine.node_to_record(n)))
    }

    /// Delete a node by its numeric id. The `reason` string is recorded for auditing.
    #[tracing::instrument(skip(self), err)]
    pub fn delete_node(&self, id: u128, reason: &str) -> Result<()> {
        self.check_read_only()?;
        self.engine_handle()?.delete(id, reason)
    }

    /// Purge tombstoned nodes from the HNSW index (vacuum).
    ///
    /// Scans all HNSW nodes and removes those flagged as tombstones.
    /// Returns a `VacuumReport` with counts and timing.
    pub fn vacuum(&self) -> Result<crate::storage::engine::VacuumReport> {
        self.check_read_only()?;
        self.engine_handle()?.vacuum()
    }

    /// Run the segment optimizer pipeline (vacuum → merge → reindex).
    ///
    /// Each phase is logged independently; a phase failure does not abort
    /// subsequent phases.
    pub fn pipeline(
        &self,
        mode: crate::storage::engine::PipelineMode,
    ) -> Result<crate::storage::engine::PipelineReport> {
        self.check_read_only()?;
        self.engine_handle()?.run_pipeline(mode)
    }

    /// Return the current segment optimizer configuration.
    pub fn optimizer_config(&self) -> crate::storage::engine::SegmentOptimizerConfig {
        self.config.segment_optimizer
    }

    /// Override the segment optimizer configuration.
    ///
    /// The new config takes effect on the next pipeline invocation.
    pub fn set_optimizer_config(&mut self, cfg: crate::storage::engine::SegmentOptimizerConfig) {
        self.config.segment_optimizer = cfg;
    }

    /// Add a directed edge between two nodes.
    ///
    /// Automatically creates a reverse edge on the target node, enabling
    /// bidirectional traversal queries.
    #[tracing::instrument(skip(self), err)]
    pub fn add_edge(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
        weight: Option<f32>,
        created_at_ms: Option<u64>,
    ) -> Result<()> {
        self.check_read_only()?;
        crate::metrics::record_graph_op("add_edge");
        let engine = self.engine_handle()?;
        // FIND-773: `get` → `push` → `insert` is a read-modify-write of the
        // node's **whole** edge list. The engine's `insert_lock` only
        // serializes the individual write, so two writers both read the same
        // list and the last `insert` wins — the loser's edge vanishes with no
        // error, indistinguishable from an edge nobody created (measured:
        // 636 of 800 edges lost with 8 concurrent writers).
        //
        // Same idiom as `insert_one_internal`/`put_batch_inner`/`delete_inner`
        // (the other read-modify-writes on this handle): the engine-owned
        // `purge_lock` **write** guard spans the entire sequence, both halves
        // included; it is shared by every `Embedded` wrapper over the same
        // engine (`from_engine`, FIND-651), so two PyO3/WASM/MCP handles
        // cannot race each other either.
        //
        // ponytail: one handle-wide write lock instead of a per-node lock —
        // an edge touches TWO nodes, so per-node locks need a total order or
        // they deadlock on A→B racing B→A. Ceiling: edge writes now serialize
        // against the other SDK read-modify-writes on this handle (they did
        // already contend on the engine's `insert_lock`). Escape hatch if
        // write throughput ever demands it: a striped lock keyed by the
        // ordered `(min(src,dst), max(src,dst))` pair.
        //
        // Not covered here: `remove_edge`/`ensure_edge` reach the same
        // read-modify-write and are called *from inside* the guard above
        // (`memory.rs`), so their public wrappers take this same guard and the
        // internal callers use the `*_locked` variants (FIND-809).
        let _write_guard = self.purge_lock.write();
        let label_id = engine.intern_label(label);
        let w = weight.unwrap_or(1.0);
        // Both the forward and reverse edge share the same logical creation
        // time, properties and validity window: the reverse half is derived
        // with `Edge::mirror`, never built independently.
        let ts = created_at_ms.unwrap_or_else(now_ms);

        let forward = crate::node::Edge {
            target: target_id,
            label_id,
            weight: w,
            reverse: false,
            created_at_ms: ts,
            valid_at_ms: ts,
            ..Default::default()
        };

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        source.edges.push(forward.clone());
        engine.insert(&source)?;

        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;
        target.edges.push(forward.mirror(source_id));
        engine.insert(&target)
    }

    /// Remove all edges between two nodes with the given label (both directions).
    ///
    /// Serialized against every other edge write on this handle: this is a
    /// read-modify-write of **both** nodes' whole edge lists (FIND-809, same
    /// defect `add_edge` had in FIND-773 — measured: 525 of 800 removals lost
    /// with 8 concurrent writers).
    #[tracing::instrument(skip(self), err)]
    pub fn remove_edge(&self, source_id: u128, target_id: u128, label: &str) -> Result<()> {
        self.check_read_only()?;
        let _write_guard = self.purge_lock.write();
        self.remove_edge_locked(source_id, target_id, label)
    }

    /// [`Embedded::remove_edge`] without the `purge_lock` guard: the caller
    /// already holds the write guard (the `*_locked` convention of
    /// `.opencode/rules/concurrency-async.md` §8). Taking it again would
    /// deadlock — `parking_lot::RwLock` is not reentrant.
    pub(crate) fn remove_edge_locked(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<()> {
        crate::metrics::record_graph_op("remove_edge");
        let engine = self.engine_handle()?;
        let label_id = engine.intern_label(label);

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        source
            .edges
            .retain(|e| !(e.target == target_id && e.label_id == label_id));
        engine.insert(&source)?;

        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;
        target
            .edges
            .retain(|e| !(e.target == source_id && e.label_id == label_id));
        engine.insert(&target)
    }

    /// MEMG-03: idempotently ensure a labeled bidirectional edge exists between
    /// two existing nodes. Unlike [`Embedded::add_edge`], a half that is
    /// already present (forward on `source_id`, reverse on `target_id`) is left
    /// as-is — lineage ops (`supersede`, derived `put`) are safe to re-run
    /// without duplicating edges. Returns `true` when at least one half was
    /// created, `false` when the edge already existed in full.
    ///
    /// Serialized like [`Embedded::add_edge`]: the existence check and the
    /// push are one read-modify-write of both nodes (FIND-809).
    #[tracing::instrument(skip(self), err)]
    pub(crate) fn ensure_edge(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<bool> {
        self.check_read_only()?;
        let _write_guard = self.purge_lock.write();
        self.ensure_edge_locked(source_id, target_id, label)
    }

    /// [`Embedded::ensure_edge`] without the `purge_lock` guard (caller already
    /// holds the write guard — §8 `*_locked` convention).
    pub(crate) fn ensure_edge_locked(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<bool> {
        crate::metrics::record_graph_op("ensure_edge");
        let engine = self.engine_handle()?;
        let label_id = engine.intern_label(label);
        let ts = now_ms();

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;

        let mut created = false;
        // The pair stays consistent by construction: the reverse half mirrors
        // the forward half that ends up stored. A pre-existing half (either
        // side) keeps its own timestamp/properties/window and the missing half
        // is derived from it; when neither exists both are born from `ts`.
        let existing_forward = source
            .edges
            .iter()
            .find(|e| e.target == target_id && e.label_id == label_id && !e.reverse)
            .cloned();
        let existing_reverse = target
            .edges
            .iter()
            .find(|e| e.target == source_id && e.label_id == label_id && e.reverse)
            .cloned();
        let forward = match (existing_forward, existing_reverse) {
            (Some(forward), _) => forward,
            (None, Some(reverse)) => reverse.mirror(target_id),
            (None, None) => crate::node::Edge {
                target: target_id,
                label_id,
                weight: 1.0,
                reverse: false,
                created_at_ms: ts,
                valid_at_ms: ts,
                ..Default::default()
            },
        };
        if !source
            .edges
            .iter()
            .any(|e| e.target == target_id && e.label_id == label_id && !e.reverse)
        {
            source.edges.push(forward.clone());
            engine.insert(&source)?;
            created = true;
        }
        if !target
            .edges
            .iter()
            .any(|e| e.target == source_id && e.label_id == label_id && e.reverse)
        {
            target.edges.push(forward.mirror(source_id));
            engine.insert(&target)?;
            created = true;
        }
        Ok(created)
    }

    /// Collect every live non-memory-record node as an SDK record (CORE-02).
    ///
    /// Nodes that carry [`FIELD_NAMESPACE`](crate::sdk::FIELD_NAMESPACE) belong to the memory-record layer
    /// and are exported by the memory snapshot (`collect_all_deduped`); every
    /// other live node is a graph node (created via `insert_node`, `add_edge`
    /// or IQL INSERT/RELATE). The WASM binding persists these alongside
    /// `db_state.json` so the graph store survives an OPFS/IDB reopen.
    pub fn collect_graph_nodes(&self) -> Result<Vec<NodeRecord>> {
        let engine = self.engine_handle()?;
        // FIND-515: the id **is** the key; the value is the node payload, which
        // `get_many` below fetches anyway — decrypting it here too would be one
        // wasted AEAD per node on an encrypted database.
        let ids: Vec<u128> = engine
            .backend
            .scan_keys(BackendPartition::Default)?
            .iter()
            .filter_map(|key_bytes| {
                let arr: [u8; 16] = key_bytes.as_slice().try_into().ok()?;
                Some(u128::from_le_bytes(arr))
            })
            .collect();
        // FIND-1021: resolve the Tombstones partition once per traversal. The
        // old loop called `engine.is_deleted(node.id)` per node - one backend
        // GET each, the same N+1 `FIND-567` removed from `physical_scan` and the
        // vector path.
        let tombstones = tombstone_ids(&engine)?;
        let mut out = Vec::new();
        for mut node in engine.get_many(&ids)? {
            if tombstones.contains(&node.id) {
                continue;
            }
            if node
                .relational
                .contains_key(super::super::serialization::FIELD_NAMESPACE)
            {
                continue; // memory record — owned by the memory snapshot
            }
            out.push(engine.node_to_record(std::mem::take(&mut node)));
        }
        Ok(out)
    }

    /// Restore graph nodes previously exported by [`Embedded::collect_graph_nodes`]
    /// (CORE-02). Edge labels are re-interned into the fresh engine's label
    /// table; weights, direction (`reverse`) and creation timestamps are
    /// preserved so traversal behaves identically after restore. Returns the
    /// number of nodes restored.
    pub fn restore_graph_nodes(&self, records: Vec<NodeRecord>) -> Result<usize> {
        self.check_read_only()?;
        crate::metrics::record_graph_op("restore_graph_nodes");
        let engine = self.engine_handle()?;
        let mut restored = 0usize;
        for record in records {
            let mut node = UnifiedNode::new(record.id);
            for (key, value) in record.fields {
                node.set_field(&key, value.into());
            }
            if let Some(vector) = record.vector.filter(|v| Self::usable_vector(v)) {
                // FIND-488: same rule as `insert_node` — the restored index
                // holds vectors of ONE dimension, so a record with a vector of
                // another length would be restored and then dropped at query
                // time (invisible to search, no error).
                validate_vector_dimension(
                    engine.indexes.hnsw.load().vector_dimension(),
                    vector.len(),
                )?;
                node.vector = VectorRepresentations::Full(vector);
                node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
            }
            for edge in record.edges {
                let label_id = engine.intern_label(&edge.label);
                node.edges.push(crate::node::Edge {
                    target: edge.target,
                    label_id,
                    weight: edge.weight,
                    reverse: edge.reverse,
                    created_at_ms: edge.created_at_ms,
                    properties: edge
                        .properties
                        .into_iter()
                        .map(|(key, value)| (key, value.into()))
                        .collect(),
                    valid_at_ms: edge.valid_at_ms,
                    invalid_at_ms: edge.invalid_at_ms,
                });
            }
            node.tier = match record.tier {
                StorageTier::Hot => crate::node::NodeTier::Hot,
                StorageTier::Cold => crate::node::NodeTier::Cold,
            };
            node.confidence_score = record.confidence_score;
            node.importance = record.importance;
            node.hits = record.hits;
            node.last_accessed = record.last_accessed;
            node.epoch = record.epoch;
            engine.insert(&node)?;
            restored += 1;
        }
        Ok(restored)
    }

    /// Execute an IQL query.
    #[tracing::instrument(skip(self), err)]
    pub fn query(&self, query: &str) -> Result<QueryResult> {
        let engine = self.engine_handle()?;
        let executor = Executor::new(&engine);
        let result = executor.execute_hybrid(query)?;
        Ok(match result {
            crate::executor::ExecutionResult::Read(nodes) => QueryResult::Read(
                nodes
                    .into_iter()
                    .map(|n| engine.node_to_record(n))
                    .collect(),
            ),
            crate::executor::ExecutionResult::Write {
                affected_nodes,
                message,
                node_id,
                degraded,
            } => QueryResult::Write {
                affected_nodes,
                message,
                node_id,
                degraded,
            },
            crate::executor::ExecutionResult::StaleContext(node_id) => {
                QueryResult::StaleContext { node_id }
            }
        })
    }

    /// Attach (upsert) resolution evidence to an existing directed edge.
    ///
    /// The edge identity is `(source_id, target_id, label)` as given: the
    /// forward half must exist on `source_id` (the half [`Embedded::add_edge`]
    /// writes; the reverse half lives on `target_id`). The evidence is stored
    /// as one sidecar memory record in a reserved namespace, keyed
    /// deterministically by the identity: writing the same edge twice
    /// upserts, never duplicates.
    ///
    /// [`Embedded::add_edge`] is not extended: this is the separate write
    /// path, and the edge weight/label are untouched. `confidence` is the
    /// producer's **reported** confidence; it is never propagated to
    /// [`MemoryRecord::confidence`] and it is not the edge weight
    /// (`peso ≠ confianza`).
    ///
    /// # Errors
    /// - [`Error::NodeNotFound`] when `source_id` or `target_id` does not
    ///   exist (or is tombstoned).
    /// - [`Error::Validation`] when the edge does not exist, when the
    ///   evidence fields are invalid (non-finite numbers, confidence outside
    ///   `[0,1]`, inverted span) or when the label makes the key exceed the
    ///   memory key limit.
    #[tracing::instrument(skip(self, evidence), err)]
    pub fn put_edge_evidence(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
        evidence: EdgeEvidence,
    ) -> Result<()> {
        self.check_read_only()?;
        evidence.validate()?;
        let key = edge_evidence_key(source_id, target_id, label)?;

        // Liveness is "both endpoints alive AND the forward half present":
        // `delete_node(target)` leaves the source half behind, and a failed
        // `add_edge` has already inserted the source half before erroring on
        // the target. Either would otherwise let evidence attach to an edge
        // that does not exist.
        let Some(source) = self.get_node(source_id)? else {
            return Err(Error::NodeNotFound(source_id));
        };
        if !source.is_alive {
            return Err(Error::NodeNotFound(source_id));
        }
        let Some(target) = self.get_node(target_id)? else {
            return Err(Error::NodeNotFound(target_id));
        };
        if !target.is_alive {
            return Err(Error::NodeNotFound(target_id));
        }
        let Some(generation) = Self::edge_generation_of(&source, target_id, label) else {
            return Err(Error::Validation {
                field: "edge".into(),
                reason: format!(
                    "no edge {source_id} -> {target_id} with label '{label}': evidence is only attached to a live edge"
                ),
            });
        };

        let mut metadata = MemoryMetadata::new();
        // The mirrors are decimal (the numeric id the producer holds); the key
        // is hex and remains the authority.
        metadata.insert(
            EVIDENCE_META_SOURCE.into(),
            Value::String(source_id.to_string()),
        );
        metadata.insert(
            EVIDENCE_META_TARGET.into(),
            Value::String(target_id.to_string()),
        );
        metadata.insert(EVIDENCE_META_LABEL.into(), Value::String(label.to_string()));
        // Full u64: `Value::Int` is i64 and a cast would wrap.
        metadata.insert(
            EVIDENCE_META_EDGE_CREATED_AT_MS.into(),
            Value::String(generation.to_string()),
        );
        metadata.insert(
            EVIDENCE_META_ORIGIN.into(),
            Value::String(evidence.origin.wire_str().to_string()),
        );
        if let Some(strategy) = &evidence.strategy {
            metadata.insert(
                EVIDENCE_META_STRATEGY.into(),
                Value::String(strategy.clone()),
            );
        }
        if let Some(confidence) = evidence.confidence {
            metadata.insert(
                EVIDENCE_META_CONFIDENCE.into(),
                Value::Float(confidence as f64),
            );
        }

        let payload = serde_json::to_string(&evidence).map_err(|error| Error::Validation {
            field: "evidence".into(),
            reason: format!("evidence is not JSON-serializable: {error}"),
        })?;
        // `dedup_policy: Off` explicitly: the sidecar is a keyed upsert, and
        // the configured policy (exact/semantic) could otherwise reinforce or
        // supersede a different edge's record with an identical payload and
        // silently lose this one.
        self.put(MemoryInput {
            namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
            key,
            payload,
            metadata,
            dedup_policy: Some(DedupPolicy::Off),
            ..MemoryInput::default()
        })?;
        Ok(())
    }

    /// Read the evidence of one directed edge with its live attachment status.
    ///
    /// The status is computed against the edge as it is now, never persisted:
    /// [`EdgeEvidenceStatus::Attached`] (same edge generation),
    /// [`EdgeEvidenceStatus::Stale`] (the edge was re-created since the
    /// evidence was written) or [`EdgeEvidenceStatus::Orphaned`] (the edge no
    /// longer exists: removed, or an endpoint node deleted). `None` when no
    /// evidence was ever written for the identity.
    ///
    /// # Errors
    /// [`Error::Validation`] when the stored record is corrupt (unparseable or
    /// invalid payload, missing generation) or when the label makes the key
    /// exceed the memory key limit. A corrupt record is reported, never
    /// silently ignored.
    #[tracing::instrument(skip(self), err)]
    pub fn get_edge_evidence(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<Option<EdgeEvidenceRecord>> {
        let key = edge_evidence_key(source_id, target_id, label)?;
        let Some(record) = self.get(EDGE_EVIDENCE_NAMESPACE, &key)? else {
            return Ok(None);
        };
        let evidence: EdgeEvidence =
            serde_json::from_str(&record.payload).map_err(|error| Error::Validation {
                field: "evidence".into(),
                reason: format!("corrupt edge-evidence record '{key}': {error}"),
            })?;
        // A parseable payload is not a valid one: validate the same contract as
        // on write so `1e40` or an inverted span is reported as corrupt, never
        // returned as valid evidence.
        evidence.validate().map_err(|error| Error::Validation {
            field: "evidence".into(),
            reason: format!("corrupt edge-evidence record '{key}': {error}"),
        })?;
        let edge_created_at_ms =
            evidence_meta_u64(&record, EVIDENCE_META_EDGE_CREATED_AT_MS).ok_or_else(|| {
                Error::Validation {
                    field: "evidence".into(),
                    reason: format!(
                        "corrupt edge-evidence record '{key}': missing {EVIDENCE_META_EDGE_CREATED_AT_MS}"
                    ),
                }
            })?;
        let status = match self.edge_generation(source_id, target_id, label)? {
            None => EdgeEvidenceStatus::Orphaned,
            Some(generation) if generation == edge_created_at_ms => EdgeEvidenceStatus::Attached,
            Some(_) => EdgeEvidenceStatus::Stale,
        };
        Ok(Some(EdgeEvidenceRecord {
            source: source_id,
            target: target_id,
            label: label.to_string(),
            evidence,
            status,
            edge_created_at_ms,
            recorded_at_ms: record.updated_at_ms,
        }))
    }

    /// Sweep the edge-evidence sidecar: delete evidence whose edge is gone and
    /// report the inventory.
    ///
    /// Deletion rule: a record is deleted **only** when its key is one of ours
    /// and its edge no longer exists. `attached` and `stale` (edge alive) are
    /// reported and kept, and so is anything not ours: records whose key does
    /// not parse as an edge identity (`foreign`) and records that cannot be
    /// classified (`corrupt`, `errors`) are never deleted. The payload is
    /// checked so a corrupt record is reported instead of counted as healthy.
    /// Classification and deletion are two phases on purpose: `list`
    /// paginates by cursor over the namespace index, so deleting while paging
    /// would skip records.
    ///
    /// Cost: O(evidence) backend reads (two node reads per item) and writes at
    /// most the orphaned ones. It is a maintenance call, not a hot path.
    /// Declared residual: between classification and deletion the edge may be
    /// re-created; the pre-delete re-check narrows that window but cannot
    /// close it without a conditional delete the backend does not offer.
    #[tracing::instrument(skip(self), err)]
    pub fn reconcile_edge_evidence(&self) -> Result<EdgeEvidenceReport> {
        self.check_read_only()?;
        let mut report = EdgeEvidenceReport::default();
        let mut orphaned_keys: Vec<(String, Option<u64>)> = Vec::new();
        let mut cursor: Option<usize> = None;
        loop {
            let page = self.list(
                EDGE_EVIDENCE_NAMESPACE,
                MemoryListOptions {
                    limit: 500,
                    cursor,
                    // A quarantined record must not shorten the page and stop
                    // the sweep early; it is classified like any other.
                    include_quarantined: true,
                    ..MemoryListOptions::default()
                },
            )?;
            for record in &page.records {
                report.scanned += 1;
                let Some((source, target, label)) = edge_evidence_identity(&record.key) else {
                    // Not an evidence record (a user or foreign writer in the
                    // reserved namespace): report, never delete.
                    report.foreign += 1;
                    continue;
                };
                // Ownership needs more than a parseable key: the generation
                // mirror must be present (every record written by
                // `put_edge_evidence` carries it). A JSON payload alone is not
                // proof of ownership — `EdgeEvidence` has all-optional fields,
                // so ANY JSON object parses as evidence. The payload is still
                // parsed, but only to classify.
                let payload = serde_json::from_str::<EdgeEvidence>(&record.payload).ok();
                let recorded = evidence_meta_u64(record, EVIDENCE_META_EDGE_CREATED_AT_MS);
                if recorded.is_none() {
                    report.foreign += 1;
                    continue;
                }
                let generation = match self.edge_generation(source, target, &label) {
                    Ok(generation) => generation,
                    Err(error) => {
                        // One unreadable node must not abort the sweep nor be
                        // mistaken for absence: count, keep, continue.
                        tracing::warn!(
                            key = %record.key,
                            %error,
                            "edge evidence sweep: cannot read the edge, keeping the record"
                        );
                        report.errors += 1;
                        continue;
                    }
                };
                let Some(generation) = generation else {
                    // The edge is gone: orphan (deleted in phase 2 after a
                    // re-check), whatever the record says.
                    report.orphaned += 1;
                    orphaned_keys.push((record.key.clone(), recorded));
                    continue;
                };
                // Edge alive: never delete. Classify, and report a record that
                // cannot be trusted instead of counting it as healthy. The
                // payload is validated with the same contract as on read.
                let valid_payload = payload.is_some_and(|evidence| evidence.validate().is_ok());
                match (valid_payload, recorded) {
                    (true, Some(recorded)) if recorded == generation => report.attached += 1,
                    (true, Some(_)) => report.stale += 1,
                    _ => report.corrupt += 1,
                }
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        for (key, classified_generation) in orphaned_keys {
            let Some((source, target, label)) = edge_evidence_identity(&key) else {
                continue;
            };
            // TOCTOU guard: re-check the edge right before deleting. If it is
            // back, keep the record (fresh evidence may follow).
            match self.edge_generation(source, target, &label) {
                Ok(None) => {}
                Ok(Some(_)) => continue,
                Err(error) => {
                    tracing::warn!(
                        key = %key,
                        %error,
                        "edge evidence sweep: cannot re-check the edge, keeping the record"
                    );
                    report.errors += 1;
                    continue;
                }
            }
            // And re-read the record: if it was rewritten since classification
            // (another writer), it is not the record we classified.
            let Some(current) = self.get(EDGE_EVIDENCE_NAMESPACE, &key)? else {
                continue;
            };
            if evidence_meta_u64(&current, EVIDENCE_META_EDGE_CREATED_AT_MS)
                != classified_generation
            {
                continue;
            }
            if self.delete(EDGE_EVIDENCE_NAMESPACE, &key)? {
                report.deleted += 1;
            }
        }
        Ok(report)
    }

    /// Generation stamp of the directed edge: the newest `created_at_ms` of
    /// its forward half, or `None` when the edge is not present.
    ///
    /// The forward half is the canonical identity: [`Embedded::add_edge`]
    /// writes both halves in one call and [`Embedded::remove_edge`] removes
    /// both, so the forward half detects deletion and re-creation. Both
    /// endpoint nodes must be alive: a deleted target leaves the source half
    /// behind, and a half without its peer is not an edge. The reverse half is
    /// not inspected (declared limit: a manually corrupted half is not
    /// detected).
    fn edge_generation(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<Option<u64>> {
        let (Some(source), Some(target)) = (self.get_node(source_id)?, self.get_node(target_id)?)
        else {
            return Ok(None);
        };
        if !source.is_alive || !target.is_alive {
            return Ok(None);
        }
        Ok(Self::edge_generation_of(&source, target_id, label))
    }

    /// [`Embedded::edge_generation`] over an already-read node record.
    fn edge_generation_of(node: &NodeRecord, target_id: u128, label: &str) -> Option<u64> {
        node.edges
            .iter()
            .filter(|edge| !edge.reverse && edge.target == target_id && edge.label == label)
            .map(|edge| edge.created_at_ms)
            .max()
    }
}

// ── Memory ↔ code links (FIND-1087) ────────────────────────────────────────
//
// A memory record declares what it is about in its metadata (`code_path`,
// optional `code_symbol`); the `about` edge to the code record is derived
// navigability, resolved against the code index and rebuildable at any time.
// The code index is itself a set of memory records in the target namespace:
// `file:{rel}` and `sym:{rel}#{kind}:{name}`, with `kind`/`path` in metadata
// (the symbol name lives only in the key). Design: docs/dev/tasks/FIND-1087.md.

/// Metadata key declaring the repository-relative path a memory record is
/// about. Ordinary user metadata (no reserved `__vanta_` prefix), so it
/// round-trips through every export/import path. Mirrored by `vanta-memory`'s
/// L0 capture; drift is caught by its capture test (it links through this API).
pub(crate) const META_CODE_PATH: &str = "code_path";
/// Metadata key declaring the symbol name (inside `META_CODE_PATH`) a memory
/// record is about. Absent ⇒ the link targets the file record itself.
pub(crate) const META_CODE_SYMBOL: &str = "code_symbol";

/// Outcome of resolving one record's declared code reference.
enum CodeResolution {
    /// Exactly one code record matched.
    Unique(u128),
    /// Nothing matched (or nothing relevant was declared).
    None,
    /// More than one code record matched (homonyms): sorted, deduped ids.
    Ambiguous(Vec<u128>),
}

/// Repo-relative path as the code index stores it: `/` separators, no leading
/// `./`. Only these two normalizations are applied (no case folding): the
/// index and the memory declaration must agree after them.
fn normalize_code_path(path: &str) -> String {
    let trimmed = path.trim().replace('\\', "/");
    trimmed.strip_prefix("./").unwrap_or(&trimmed).to_string()
}

/// Symbol name encoded in a `sym:{rel}#{kind}:{name}` index key. The record
/// does not store the name in metadata, so the key is the only source;
/// `~N` duplicate suffixes are dropped (they never appear as identifiers).
fn symbol_name_from_index_key(key: &str) -> Option<&str> {
    let (_, rest) = key.rsplit_once('#')?;
    let (_, name) = rest.split_once(':')?;
    Some(name.split('~').next().unwrap_or(name))
}

/// Bare (last `::` segment) name of a symbol, matching how the indexer
/// resolves reference names.
fn bare_symbol_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// Outcome of [`Embedded::reconcile_code_links`].
///
/// `#[serde(default)]` at container level: every counter is additive, so a
/// consumer reading an older/newer JSON never fails on a missing field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeLinkReconcileReport {
    /// Records visited in the memory namespace.
    pub scanned: u64,
    /// Records carrying a code reference in their metadata.
    pub declared: u64,
    /// Declared records whose `about` edge already matched the resolved target.
    pub linked: u64,
    /// Declared records whose missing `about` edge was re-created.
    pub relinked: u64,
    /// Declared records with no matching code record.
    pub unresolved: u64,
    /// Declared records whose name matched more than one code record.
    pub ambiguous: u64,
    /// Stale `about` halves removed (code record gone or no longer resolved).
    pub pruned: u64,
    /// Records or halves that could not be processed (kept, reported).
    pub errors: u64,
}

impl Embedded {
    /// Link a memory record to the code record it is about (FIND-1087).
    ///
    /// The declaration lives in the memory record's metadata
    /// (`META_CODE_PATH`, optional `META_CODE_SYMBOL`); this method
    /// resolves it against `code_namespace` (the namespace indexed by
    /// `vantadb-code`) and ensures ONE forward `about` edge memory → code
    /// record, whose reverse half makes the navigation bidirectional
    /// (`graph_bfs` Forward from the memory, Reverse from the code record).
    ///
    /// Resolution is deterministic and never guesses: `path` narrows the index
    /// to one file, and a symbol is linked only when its name matches exactly
    /// one record. No match or homonyms → no edge (the declaration stays, so a
    /// later [`Embedded::reconcile_code_links`] can link it).
    ///
    /// Returns the code node id (`Some` also when the edge already existed), or
    /// `None` when nothing was linked.
    ///
    /// # Errors
    /// [`Error::NotFound`] when the memory record does not exist; storage
    /// errors (and a code record deleted mid-flight) propagate.
    #[tracing::instrument(skip(self), err)]
    pub fn link_memory_to_code(
        &self,
        namespace: &str,
        key: &str,
        code_namespace: &str,
    ) -> Result<Option<u128>> {
        self.check_read_only()?;
        let Some(record) = self.get(namespace, key)? else {
            return Err(Error::NotFound {
                kind: "memory record".into(),
                id: format!("{namespace}/{key}"),
            });
        };
        let target = match self.resolve_code_ref(&record, code_namespace)? {
            CodeResolution::Unique(target) => target,
            CodeResolution::None => return Ok(None),
            CodeResolution::Ambiguous(candidates) => {
                tracing::warn!(
                    namespace = %namespace,
                    key = %key,
                    code_namespace = %code_namespace,
                    ?candidates,
                    "code link: ambiguous symbol name, no edge created"
                );
                return Ok(None);
            }
        };
        self.ensure_edge(record.node_id, target, LABEL_ABOUT)?;
        Ok(Some(target))
    }

    /// Sweep one memory namespace and rebuild/prune its `about` edges from the
    /// code reference each record declares (FIND-1087).
    ///
    /// The metadata is canonical and the edge is derived, so the sweep can
    /// always rebuild it: a reindex of a symbol (delete + re-put under the same
    /// deterministic id) detaches the memory half, and this call re-creates it.
    /// Stale halves (code record gone, or the declaration no longer resolves to
    /// them) are removed from the memory side, and from the peer when it is
    /// still alive. Records are never deleted, and records without a
    /// declaration are not touched.
    ///
    /// Cost: O(records of `namespace`) paginated, plus one resolution per
    /// declared record. It is a maintenance call, not a hot path.
    #[tracing::instrument(skip(self), err)]
    pub fn reconcile_code_links(
        &self,
        namespace: &str,
        code_namespace: &str,
    ) -> Result<CodeLinkReconcileReport> {
        self.check_read_only()?;
        let mut report = CodeLinkReconcileReport::default();
        let mut cursor: Option<usize> = None;
        loop {
            let page = self.list(
                namespace,
                MemoryListOptions {
                    limit: 500,
                    cursor,
                    include_quarantined: true,
                    ..MemoryListOptions::default()
                },
            )?;
            for record in page.records {
                report.scanned += 1;
                if !record.metadata.contains_key(META_CODE_PATH) {
                    continue;
                }
                report.declared += 1;
                let resolution = match self.resolve_code_ref(&record, code_namespace) {
                    Ok(resolution) => resolution,
                    Err(error) => {
                        tracing::warn!(
                            key = %record.key,
                            %error,
                            "code link sweep: cannot resolve, keeping the record"
                        );
                        report.errors += 1;
                        continue;
                    }
                };
                let target = match resolution {
                    CodeResolution::Unique(target) => Some(target),
                    CodeResolution::None => {
                        report.unresolved += 1;
                        None
                    }
                    CodeResolution::Ambiguous(_) => {
                        report.ambiguous += 1;
                        None
                    }
                };
                match self.sync_about_edge_locked(record.node_id, target) {
                    Ok((created, pruned)) => {
                        report.pruned += pruned;
                        if target.is_some() {
                            if created {
                                report.relinked += 1;
                            } else {
                                report.linked += 1;
                            }
                        }
                    }
                    Err(error) => {
                        tracing::warn!(key = %record.key, %error, "code link sweep: cannot sync the edge");
                        report.errors += 1;
                    }
                }
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        Ok(report)
    }

    /// Resolve the code target declared by a memory record's metadata.
    fn resolve_code_ref(
        &self,
        record: &MemoryRecord,
        code_namespace: &str,
    ) -> Result<CodeResolution> {
        let Some(path) = record
            .metadata
            .get(META_CODE_PATH)
            .and_then(|value| match value {
                Value::String(path) if !path.trim().is_empty() => Some(normalize_code_path(path)),
                _ => None,
            })
        else {
            return Ok(CodeResolution::None);
        };
        let symbol = record
            .metadata
            .get(META_CODE_SYMBOL)
            .and_then(|value| match value {
                Value::String(symbol) if !symbol.trim().is_empty() => {
                    Some(symbol.trim().to_string())
                }
                _ => None,
            });
        let Some(symbol) = symbol else {
            // File-level link: the key is exact, so one direct read.
            return Ok(match self.get(code_namespace, &format!("file:{path}"))? {
                Some(file) => CodeResolution::Unique(file.node_id),
                None => CodeResolution::None,
            });
        };

        let mut matches: Vec<(String, u128)> = Vec::new();
        let mut cursor: Option<usize> = None;
        // ponytail: the path prefix also indexes the `file:` record of the
        // path, and a page that the post-filter shortens emits no cursor
        // (`namespaces.rs` cursor rule). A file with >=500 records under its
        // path can therefore lose the boundary symbol. Degenerate (generated
        // files), deterministic and non-destructive for existing links. The
        // durable fix is the `list` cursor itself (post-filter page vs scanned
        // candidates) or querying by `file_key` instead of `path`; both are
        // wider than this file and tracked as a FIND.
        loop {
            let page = self.list(
                code_namespace,
                MemoryListOptions {
                    // `path` goes FIRST on purpose: `list` builds its scan from
                    // the first `Eq` op only (namespaces.rs), and the scan is
                    // capped at `limit` candidates BEFORE the remaining filters
                    // run. With `kind` first, the candidates were an arbitrary
                    // tag-ordered page of every symbol in the namespace: a file
                    // with more symbols than one page could resolve to nothing
                    // (and the reconcile would prune a valid edge). Querying by
                    // path makes the scan the file's own records, so paging
                    // covers all of them.
                    filter_ops: Some(vec![
                        MemoryFilterItem {
                            field: "path".into(),
                            op: FilterOp::Eq,
                            value: Value::String(path.clone()),
                        },
                        MemoryFilterItem {
                            field: "kind".into(),
                            op: FilterOp::Eq,
                            value: Value::String("symbol".into()),
                        },
                    ]),
                    limit: 500,
                    cursor,
                    include_quarantined: true,
                    ..MemoryListOptions::default()
                },
            )?;
            for candidate in page.records {
                let Some(name) = symbol_name_from_index_key(&candidate.key) else {
                    continue;
                };
                if name == symbol || bare_symbol_name(name) == symbol {
                    matches.push((candidate.key, candidate.node_id));
                }
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        matches.sort();
        Ok(match matches.len() {
            0 => CodeResolution::None,
            1 => CodeResolution::Unique(matches[0].1),
            _ => CodeResolution::Ambiguous(matches.into_iter().map(|(_, id)| id).collect()),
        })
    }

    /// Ensure the `about` edge of `memory_id` points at `target` (if any) and
    /// drop every other forward `about` half, returning
    /// `(created, pruned_halves)`. Caller holds no guard: one `purge_lock`
    /// write guard spans the read-modify-write (same idiom as `add_edge`,
    /// FIND-773/809).
    fn sync_about_edge_locked(&self, memory_id: u128, target: Option<u128>) -> Result<(bool, u64)> {
        let engine = self.engine_handle()?;
        let about_label = engine.intern_label(LABEL_ABOUT);
        let mut pruned = 0u64;
        let _write_guard = self.purge_lock.write();
        let Some(mut memory) = engine.get(memory_id)? else {
            return Ok((false, 0));
        };
        let mut stale: Vec<u128> = Vec::new();
        let before = memory.edges.len();
        memory.edges.retain(|edge| {
            let keep = edge.reverse || edge.label_id != about_label || target == Some(edge.target);
            if !keep {
                stale.push(edge.target);
            }
            keep
        });
        if memory.edges.len() != before {
            engine.insert(&memory)?;
        }
        for peer_id in stale {
            pruned += 1;
            let Ok(Some(mut peer)) = engine.get(peer_id) else {
                continue;
            };
            let before = peer.edges.len();
            peer.edges.retain(|edge| {
                !(edge.reverse && edge.label_id == about_label && edge.target == memory_id)
            });
            if peer.edges.len() != before {
                if let Err(error) = engine.insert(&peer) {
                    tracing::warn!(
                        peer_id = %peer_id,
                        %error,
                        "code link sweep: cannot detach the reverse half"
                    );
                }
            }
        }
        let created = match target {
            Some(target) => self.ensure_edge_locked(memory_id, target, LABEL_ABOUT)?,
            None => false,
        };
        Ok((created, pruned))
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::{BackendCapabilities, BackendWriteOp, Scannable, StorageBackend};
    use crate::config::Config;
    use crate::storage::StorageEngine;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// Counting decorator: FIND-1021 measures the tombstone I/O a traversal does.
    /// Test-only: production code never counts.
    struct ProbeBackend {
        inner: Arc<dyn StorageBackend>,
        tombstone_gets: AtomicUsize,
        tombstone_scans: AtomicUsize,
    }

    impl Scannable for ProbeBackend {
        fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
            if partition == BackendPartition::Tombstones {
                self.tombstone_scans.fetch_add(1, Ordering::SeqCst);
            }
            self.inner.scan(partition)
        }

        fn scan_prefix_iter<'a>(
            &'a self,
            partition: BackendPartition,
            prefix: &'a [u8],
        ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>> {
            self.inner.scan_prefix_iter(partition, prefix)
        }
    }

    impl StorageBackend for ProbeBackend {
        fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()> {
            self.inner.put(partition, key, value)
        }

        fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
            if partition == BackendPartition::Tombstones {
                self.tombstone_gets.fetch_add(1, Ordering::SeqCst);
            }
            self.inner.get(partition, key)
        }

        fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
            self.inner.delete(partition, key)
        }

        fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()> {
            self.inner.write_batch(ops)
        }

        fn capabilities(&self) -> BackendCapabilities {
            self.inner.capabilities()
        }
    }

    /// In-memory `Embedded` whose backend counts tombstone probes.
    ///
    /// The config pins the fields that change how a memory write behaves
    /// (`embed_on_put`, `dedup_policy`) so the tests never inherit them from
    /// the ambient environment (`Config::default` reads `VANTADB_*`).
    fn probe_embedded() -> (Embedded, Arc<StorageEngine>, Arc<ProbeBackend>) {
        probe_embedded_with(Config {
            backend_kind: crate::storage::BackendKind::InMemory,
            read_only: false,
            embed_on_put: false,
            dedup_policy: DedupPolicy::Off,
            ..Config::default()
        })
    }

    /// [`probe_embedded`] with an explicit config (for tests that vary one
    /// memory-write setting).
    fn probe_embedded_with(config: Config) -> (Embedded, Arc<StorageEngine>, Arc<ProbeBackend>) {
        let mut engine =
            StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory");
        let probe = Arc::new(ProbeBackend {
            inner: engine.backend.clone(),
            tombstone_gets: AtomicUsize::new(0),
            tombstone_scans: AtomicUsize::new(0),
        });
        engine.backend = probe.clone();
        let engine = Arc::new(engine);
        (Embedded::from_engine(engine.clone()), engine, probe)
    }

    fn graph_node(id: u128) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String("Probe".into()));
        node
    }

    /// FIND-1021: the traversal asked the Tombstones partition once **per node**
    /// (`is_deleted` → `backend.get`). The set is resolved once per traversal, so
    /// exporting N nodes costs O(1) tombstone I/O, not O(N).
    #[test]
    fn f1021_collect_graph_nodes_probes_tombstones_once() {
        let (db, engine, probe) = probe_embedded();
        for i in 0..50u128 {
            engine.insert(&graph_node(9_000 + i)).expect("insert");
        }
        let gets_before = probe.tombstone_gets.load(Ordering::SeqCst);
        let scans_before = probe.tombstone_scans.load(Ordering::SeqCst);

        let records = db.collect_graph_nodes().expect("collect graph nodes");
        assert_eq!(records.len(), 50, "every live node is exported");

        assert_eq!(
            probe.tombstone_gets.load(Ordering::SeqCst) - gets_before,
            0,
            "no per-node `is_deleted` backend GET"
        );
        assert_eq!(
            probe.tombstone_scans.load(Ordering::SeqCst) - scans_before,
            1,
            "the tombstone set is resolved exactly once per traversal"
        );
    }

    /// FIND-1021 (P2-01): the cost test alone would stay green if the tombstone
    /// filter stopped working. A node whose id is in the Tombstones partition
    /// must not be exported.
    #[test]
    fn f1021_tombstoned_node_is_not_exported() {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(9_100)).expect("insert live");
        engine.insert(&graph_node(9_101)).expect("insert dead");
        engine
            .put_to_partition(BackendPartition::Tombstones, &9_101u128.to_le_bytes(), b"1")
            .expect("write tombstone");

        let exported: Vec<u128> = db
            .collect_graph_nodes()
            .expect("collect graph nodes")
            .into_iter()
            .map(|record| record.id)
            .collect();
        assert_eq!(
            exported,
            vec![9_100],
            "the tombstoned id must be excluded; the live one must survive"
        );
    }

    /// SCH-09 (P2-01 review, Required 2): when only the reverse half
    /// pre-exists, the created forward half must be derived from it (same
    /// timestamp, properties and validity window), not stamped with `now()`.
    #[test]
    fn ensure_edge_derives_the_missing_half_from_the_existing_one() {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(1)).expect("insert 1");
        engine.insert(&graph_node(2)).expect("insert 2");

        // Seed ONLY the reverse half on node 2 (as an inconsistent restore could).
        let mut target = engine.get(2).expect("get").expect("node 2");
        target.edges.push(crate::node::Edge {
            target: 1,
            label_id: engine.intern_label("rel"),
            weight: 1.0,
            reverse: true,
            created_at_ms: 1234,
            valid_at_ms: 1000,
            invalid_at_ms: Some(5000),
            ..Default::default()
        });
        engine.insert(&target).expect("seed reverse");

        db.ensure_edge(1, 2, "rel").expect("ensure edge");

        let source = engine.get(1).expect("get").expect("node 1");
        let forward = source
            .edges
            .iter()
            .find(|e| e.target == 2 && !e.reverse)
            .expect("forward half created");
        assert_eq!(forward.created_at_ms, 1234, "derived, not now()");
        assert_eq!(forward.valid_at_ms, 1000);
        assert_eq!(forward.invalid_at_ms, Some(5000));

        let target = engine.get(2).expect("get").expect("node 2");
        let reverse = target
            .edges
            .iter()
            .find(|e| e.target == 1 && e.reverse)
            .expect("reverse half kept");
        assert_eq!(reverse.created_at_ms, forward.created_at_ms);
        assert_eq!(reverse.valid_at_ms, forward.valid_at_ms);
        assert_eq!(reverse.invalid_at_ms, forward.invalid_at_ms);
    }

    /// The symmetric case: only the forward half pre-exists; the reverse half
    /// must be derived from it, not stamped with `now()`.
    #[test]
    fn ensure_edge_derives_the_reverse_half_from_the_forward_one() {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(1)).expect("insert 1");
        engine.insert(&graph_node(2)).expect("insert 2");

        let mut source = engine.get(1).expect("get").expect("node 1");
        source.edges.push(crate::node::Edge {
            target: 2,
            label_id: engine.intern_label("rel"),
            weight: 1.0,
            reverse: false,
            created_at_ms: 1234,
            valid_at_ms: 1000,
            invalid_at_ms: Some(5000),
            ..Default::default()
        });
        engine.insert(&source).expect("seed forward");

        db.ensure_edge(1, 2, "rel").expect("ensure edge");

        let target = engine.get(2).expect("get").expect("node 2");
        let reverse = target
            .edges
            .iter()
            .find(|e| e.target == 1 && e.reverse)
            .expect("reverse half created");
        assert_eq!(reverse.created_at_ms, 1234, "derived, not now()");
        assert_eq!(reverse.valid_at_ms, 1000);
        assert_eq!(reverse.invalid_at_ms, Some(5000));
    }

    // ── edge evidence (FIND-1075) ──

    fn sample_evidence() -> EdgeEvidence {
        EdgeEvidence {
            origin: EvidenceOrigin::Heuristic,
            strategy: Some("textual_mention".into()),
            candidates: vec![EvidenceCandidate {
                target: 2,
                reason: Some("same_bare_name".into()),
                score: Some(0.5),
            }],
            confidence: Some(0.5),
            reported_weight: Some(0.5),
            span: Some(EvidenceSpan {
                start_line: 10,
                end_line: 12,
            }),
            producer: Some("vantadb-code".into()),
        }
    }

    /// In-memory db with `source → target` `references` edge (given
    /// generation) and its evidence attached.
    fn db_with_evidenced_edge(
        source: u128,
        target: u128,
        generation: u64,
    ) -> (Embedded, Arc<StorageEngine>) {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(source)).expect("source node");
        engine.insert(&graph_node(target)).expect("target node");
        db.add_edge(source, target, "references", Some(0.5), Some(generation))
            .expect("edge");
        db.put_edge_evidence(source, target, "references", sample_evidence())
            .expect("attach evidence");
        (db, engine)
    }

    /// The evidence is written, read back field by field, and reported as
    /// attached to the generation it was written for.
    #[test]
    fn edge_evidence_roundtrips_and_reports_attached() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        let record = db
            .get_edge_evidence(1, 2, "references")
            .expect("read evidence")
            .expect("evidence present");
        assert_eq!(record.evidence, sample_evidence());
        assert_eq!(record.status, EdgeEvidenceStatus::Attached);
        assert_eq!(record.edge_created_at_ms, 1_000);
        assert_eq!((record.source, record.target), (1, 2));
        assert_eq!(record.label, "references");
    }

    /// Removing the edge does not silently drop the evidence: it stays and is
    /// reported orphaned (the "marked" half of the contract).
    #[test]
    fn edge_evidence_is_marked_orphaned_when_the_edge_is_removed() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        db.remove_edge(1, 2, "references").expect("remove edge");
        let record = db
            .get_edge_evidence(1, 2, "references")
            .expect("read evidence")
            .expect("evidence is kept, not silently dropped");
        assert_eq!(record.status, EdgeEvidenceStatus::Orphaned);
    }

    /// Re-creating the edge (new generation) makes the old evidence stale
    /// instead of pretending it still describes the edge.
    #[test]
    fn edge_evidence_is_stale_after_the_edge_is_recreated() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        db.remove_edge(1, 2, "references").expect("remove edge");
        db.add_edge(1, 2, "references", Some(0.5), Some(2_000))
            .expect("re-create edge");
        let record = db
            .get_edge_evidence(1, 2, "references")
            .expect("read evidence")
            .expect("evidence present");
        assert_eq!(record.status, EdgeEvidenceStatus::Stale);
        assert_eq!(
            record.edge_created_at_ms, 1_000,
            "keeps the generation it describes, not the live one"
        );
    }

    /// The sweep deletes only the orphans and leaves attached evidence alone.
    #[test]
    fn reconcile_deletes_orphaned_evidence_and_keeps_attached() {
        let (db, engine) = db_with_evidenced_edge(1, 2, 1_000);
        engine.insert(&graph_node(3)).expect("third node");
        engine.insert(&graph_node(4)).expect("fourth node");
        db.add_edge(3, 4, "references", Some(0.5), Some(1_000))
            .expect("second edge");
        db.put_edge_evidence(3, 4, "references", sample_evidence())
            .expect("second evidence");
        db.remove_edge(1, 2, "references")
            .expect("remove first edge");

        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!(
            report,
            EdgeEvidenceReport {
                scanned: 2,
                attached: 1,
                stale: 0,
                orphaned: 1,
                deleted: 1,
                corrupt: 0,
                foreign: 0,
                errors: 0,
            }
        );
        assert!(
            db.get_edge_evidence(1, 2, "references")
                .expect("read deleted")
                .is_none(),
            "orphaned evidence is deleted by the sweep"
        );
        assert_eq!(
            db.get_edge_evidence(3, 4, "references")
                .expect("read kept")
                .expect("attached evidence survives")
                .status,
            EdgeEvidenceStatus::Attached
        );
    }

    /// Evidence is never created for a nonexistent edge or node.
    #[test]
    fn put_edge_evidence_rejects_a_missing_edge_or_node() {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(1)).expect("source");
        engine.insert(&graph_node(2)).expect("target");

        let error = db
            .put_edge_evidence(1, 2, "references", sample_evidence())
            .expect_err("no edge yet");
        assert!(
            matches!(error, Error::Validation { .. }),
            "missing edge is a validation error, got {error:?}"
        );

        let error = db
            .put_edge_evidence(9, 2, "references", sample_evidence())
            .expect_err("no source node");
        assert!(
            matches!(error, Error::NodeNotFound(9)),
            "missing node is NodeNotFound, got {error:?}"
        );
    }

    /// The identity key is deterministic: a second write upserts the same
    /// record instead of adding another one.
    #[test]
    fn edge_evidence_upsert_keeps_a_single_record() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        let mut updated = sample_evidence();
        updated.confidence = Some(0.9);
        db.put_edge_evidence(1, 2, "references", updated)
            .expect("upsert");

        let page = db
            .list(
                EDGE_EVIDENCE_NAMESPACE,
                MemoryListOptions {
                    limit: 10,
                    ..MemoryListOptions::default()
                },
            )
            .expect("list sidecar");
        assert_eq!(page.records.len(), 1, "one record per edge identity");
        assert_eq!(
            db.get_edge_evidence(1, 2, "references")
                .expect("read")
                .expect("present")
                .evidence
                .confidence,
            Some(0.9),
            "the last write wins"
        );
    }

    /// Reported confidence is validated at the boundary and never clamped.
    #[test]
    fn put_edge_evidence_rejects_invalid_confidence() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        for bad in [f32::NAN, f32::INFINITY, -0.1, 1.5] {
            let mut evidence = sample_evidence();
            evidence.confidence = Some(bad);
            let error = db
                .put_edge_evidence(1, 2, "references", evidence)
                .expect_err("invalid confidence");
            assert!(
                matches!(error, Error::Validation { .. }),
                "confidence {bad} must be rejected, got {error:?}"
            );
        }
    }

    /// A corrupt sidecar record is reported as an error, never as "no
    /// evidence" (absence and corruption are different states).
    #[test]
    fn corrupt_edge_evidence_is_reported_not_ignored() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        db.put(MemoryInput {
            namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
            key: edge_evidence_key(1, 2, "references").expect("key"),
            payload: "not-json".into(),
            ..MemoryInput::default()
        })
        .expect("overwrite with corrupt payload");

        let error = db
            .get_edge_evidence(1, 2, "references")
            .expect_err("corrupt record must error");
        assert!(matches!(error, Error::Validation { .. }));
    }

    /// Drift guard: the metadata mirror wire names must equal the serde
    /// representation of the origin enum.
    #[test]
    fn evidence_origin_wire_names_match_serde() {
        for origin in [
            EvidenceOrigin::Ast,
            EvidenceOrigin::Heuristic,
            EvidenceOrigin::Model,
            EvidenceOrigin::Unknown,
        ] {
            let json = serde_json::to_string(&origin).expect("serialize origin");
            assert_eq!(json, format!("\"{}\"", origin.wire_str()));
        }
    }

    /// An origin written by a newer binary reads back as `Unknown` instead of
    /// failing the whole record (the payload is persisted, forward compat).
    #[test]
    fn unknown_origin_wire_name_reads_as_unknown() {
        let json = r#"{"origin":"scip","strategy":"scip"}"#;
        let evidence: EdgeEvidence = serde_json::from_str(json).expect("forward-compatible");
        assert_eq!(evidence.origin, EvidenceOrigin::Unknown);
        assert_eq!(evidence.strategy.as_deref(), Some("scip"));
    }

    /// A generation above `i64::MAX` round-trips: the mirror is a decimal
    /// string, not an `i64` cast (which would wrap and orphan live evidence).
    #[test]
    fn generation_above_i64_max_roundtrips() {
        let generation = u64::MAX;
        let (db, _engine) = db_with_evidenced_edge(1, 2, generation);
        let record = db
            .get_edge_evidence(1, 2, "references")
            .expect("read")
            .expect("present");
        assert_eq!(record.edge_created_at_ms, generation);
        assert_eq!(record.status, EdgeEvidenceStatus::Attached);
        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!(
            (report.scanned, report.attached, report.deleted),
            (1, 1, 0),
            "live evidence is never swept as orphan"
        );
    }

    /// Deleting the target node leaves the source's forward half behind: it is
    /// not an edge anymore, so evidence must be rejected and classified
    /// orphaned, not attached.
    #[test]
    fn deleted_target_makes_the_edge_gone() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        db.delete_node(2, "test").expect("delete target");

        assert_eq!(
            db.get_edge_evidence(1, 2, "references")
                .expect("read")
                .expect("present")
                .status,
            EdgeEvidenceStatus::Orphaned
        );
        let error = db
            .put_edge_evidence(1, 2, "references", sample_evidence())
            .expect_err("half without its peer is not an edge");
        assert!(matches!(error, Error::NodeNotFound(2)), "got {error:?}");

        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!((report.orphaned, report.deleted), (1, 1));
    }

    /// The sidecar write is a keyed upsert even under `DedupPolicy::Exact`:
    /// two edges with identical evidence payloads keep two records (a dedup
    /// hit would reinforce the first and silently lose the second).
    #[test]
    fn evidence_write_is_not_deduplicated_under_exact_policy() {
        let (db, engine, _probe) = probe_embedded_with(Config {
            backend_kind: crate::storage::BackendKind::InMemory,
            read_only: false,
            embed_on_put: false,
            dedup_policy: DedupPolicy::Exact,
            ..Config::default()
        });
        for id in [1u128, 2, 3, 4] {
            engine.insert(&graph_node(id)).expect("node");
        }
        db.add_edge(1, 2, "references", Some(0.5), Some(10))
            .expect("edge 1");
        db.add_edge(3, 4, "references", Some(0.5), Some(10))
            .expect("edge 2");
        db.put_edge_evidence(1, 2, "references", sample_evidence())
            .expect("evidence 1");
        db.put_edge_evidence(3, 4, "references", sample_evidence())
            .expect("evidence 2");

        assert!(
            db.get_edge_evidence(1, 2, "references")
                .expect("read 1")
                .is_some(),
            "first evidence survives"
        );
        assert!(
            db.get_edge_evidence(3, 4, "references")
                .expect("read 2")
                .is_some(),
            "second evidence is not swallowed by exact dedup"
        );
    }

    /// The sweep never deletes records that are not ours, and never deletes
    /// evidence whose edge is alive even when its payload is corrupt.
    #[test]
    fn reconcile_keeps_foreign_and_corrupt_with_live_edge() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        db.put(MemoryInput {
            namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
            key: "user-record".into(),
            payload: "mine, not yours".into(),
            ..MemoryInput::default()
        })
        .expect("foreign record");
        let mut metadata = MemoryMetadata::new();
        metadata.insert(
            EVIDENCE_META_EDGE_CREATED_AT_MS.into(),
            Value::String("1000".into()),
        );
        db.put(MemoryInput {
            namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
            key: edge_evidence_key(1, 2, "references").expect("key"),
            payload: "not-json".into(),
            metadata,
            ..MemoryInput::default()
        })
        .expect("corrupt record over a live edge");

        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!(
            (
                report.scanned,
                report.foreign,
                report.corrupt,
                report.deleted
            ),
            (2, 1, 1, 0),
            "foreign and corrupt-with-live-edge records are reported, not deleted"
        );
        assert!(db
            .get(EDGE_EVIDENCE_NAMESPACE, "user-record")
            .expect("read foreign")
            .is_some());
    }

    /// Attaching evidence changes neither the edge (weight/label) nor the
    /// canonical record confidence: reported confidence is a different axis.
    #[test]
    fn evidence_does_not_touch_the_edge_or_canonical_confidence() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        let node = db.get_node(1).expect("read node").expect("node");
        let edge = node
            .edges
            .iter()
            .find(|edge| !edge.reverse && edge.target == 2)
            .expect("edge");
        assert_eq!(edge.label, "references");
        assert!((edge.weight - 0.5).abs() < f32::EPSILON);

        let record = db
            .get(
                EDGE_EVIDENCE_NAMESPACE,
                &edge_evidence_key(1, 2, "references").expect("key"),
            )
            .expect("read evidence record")
            .expect("present");
        assert_eq!(
            record.confidence,
            crate::sdk::types::default_confidence(),
            "reported confidence never becomes the canonical record confidence"
        );
    }

    /// The sweep never deletes a user record in the reserved namespace just
    /// because its key looks like an edge identity: ownership needs an
    /// evidence payload or a generation mirror.
    #[test]
    fn reconcile_never_deletes_a_look_alike_user_record() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        for (key, payload) in [
            ("1:2:notes", "my own data"),
            ("1:2:empty", "{}"),
            ("1:2:object", r#"{"note":"mine"}"#),
        ] {
            db.put(MemoryInput {
                namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
                key: key.into(),
                payload: payload.into(),
                ..MemoryInput::default()
            })
            .expect("user record");
        }
        db.remove_edge(1, 2, "references").expect("remove edge");

        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!(
            (report.foreign, report.orphaned, report.deleted),
            (3, 1, 1),
            "the real orphan is deleted; look-alikes are foreign and kept"
        );
        for key in ["1:2:notes", "1:2:empty", "1:2:object"] {
            assert!(
                db.get(EDGE_EVIDENCE_NAMESPACE, key)
                    .expect("read user record")
                    .is_some(),
                "a user record is never swept: {key}"
            );
        }
    }

    /// The sweep validates the payload with the same contract as `get`: a
    /// parseable but invalid evidence is reported corrupt, not healthy.
    #[test]
    fn reconcile_reports_semantically_invalid_payload_as_corrupt() {
        let (db, _engine) = db_with_evidenced_edge(1, 2, 1_000);
        let mut metadata = MemoryMetadata::new();
        metadata.insert(
            EVIDENCE_META_EDGE_CREATED_AT_MS.into(),
            Value::String("1000".into()),
        );
        db.put(MemoryInput {
            namespace: EDGE_EVIDENCE_NAMESPACE.to_string(),
            key: edge_evidence_key(1, 2, "references").expect("key"),
            // Parses as EdgeEvidence, fails `validate` (inverted span).
            payload: r#"{"span":{"start_line":5,"end_line":1}}"#.into(),
            metadata,
            ..MemoryInput::default()
        })
        .expect("invalid evidence");

        let report = db.reconcile_edge_evidence().expect("reconcile");
        assert_eq!(
            (report.attached, report.corrupt, report.deleted),
            (0, 1, 0),
            "invalid payload over a live edge is corrupt and kept"
        );
    }

    // ── memory ↔ code link (FIND-1087) ──

    const CODE_NS: &str = "code";
    const MEMORY_NS: &str = "memories";

    /// Seed one code-index symbol record with an explicit key, the way
    /// `vantadb-code` writes it (`kind`/`path` in metadata).
    fn seed_symbol_record(db: &Embedded, rel: &str, key: &str) -> u128 {
        let mut metadata = MemoryMetadata::new();
        metadata.insert("kind".into(), Value::String("symbol".into()));
        metadata.insert("path".into(), Value::String(rel.into()));
        db.put(MemoryInput {
            namespace: CODE_NS.into(),
            key: key.into(),
            payload: "symbol source".into(),
            metadata,
            ..MemoryInput::default()
        })
        .expect("symbol record")
        .node_id
    }

    /// Seed the code index the way `vantadb-code` writes it: a `file:` record
    /// (`kind=file`, `path`) and one `sym:{rel}#{kind}:{name}` record per
    /// symbol, with `kind`/`path` in metadata (the name lives only in the key).
    fn seed_code_index(db: &Embedded, rel: &str, symbols: &[(&str, &str)]) -> Vec<u128> {
        let mut file_metadata = MemoryMetadata::new();
        file_metadata.insert("kind".into(), Value::String("file".into()));
        file_metadata.insert("path".into(), Value::String(rel.into()));
        db.put(MemoryInput {
            namespace: CODE_NS.into(),
            key: format!("file:{rel}"),
            payload: format!("{rel} (rust)"),
            metadata: file_metadata,
            ..MemoryInput::default()
        })
        .expect("file record");
        symbols
            .iter()
            .map(|(kind, name)| {
                let key = format!("sym:{rel}#{kind}:{name}");
                seed_symbol_record(db, rel, &key)
            })
            .collect()
    }

    /// A memory record declaring the code reference in its metadata.
    fn remember_with_code_ref(db: &Embedded, key: &str, path: &str, symbol: Option<&str>) -> u128 {
        let mut metadata = MemoryMetadata::new();
        metadata.insert(META_CODE_PATH.into(), Value::String(path.into()));
        if let Some(symbol) = symbol {
            metadata.insert(META_CODE_SYMBOL.into(), Value::String(symbol.into()));
        }
        db.put(MemoryInput {
            namespace: MEMORY_NS.into(),
            key: key.into(),
            payload: format!("learned about {path}"),
            metadata,
            ..MemoryInput::default()
        })
        .expect("memory record")
        .node_id
    }

    /// Forward `about` targets of a node, sorted.
    fn about_targets(db: &Embedded, id: u128) -> Vec<u128> {
        let mut targets: Vec<u128> = db
            .get_node(id)
            .expect("read node")
            .expect("node")
            .edges
            .iter()
            .filter(|edge| !edge.reverse && edge.label == LABEL_ABOUT)
            .map(|edge| edge.target)
            .collect();
        targets.sort_unstable();
        targets
    }

    fn bfs(db: &Embedded, root: u128, direction: crate::graph::TraversalDirection) -> Vec<u128> {
        db.graph_bfs(&[root], 1, direction).expect("bfs")
    }

    /// Acceptance: a unique symbol is linked and the edge is navigable in both
    /// directions (memory → symbol forward, symbol → memory reverse).
    #[test]
    fn about_edge_links_memory_to_symbol_and_bfs_reaches_both_ways() {
        let (db, _engine, _probe) = probe_embedded();
        let symbol_id = seed_code_index(&db, "src/lib.rs", &[("fn", "target")])[0];
        let memory_id = remember_with_code_ref(&db, "m1", "src/lib.rs", Some("target"));

        let linked = db
            .link_memory_to_code(MEMORY_NS, "m1", CODE_NS)
            .expect("link");
        assert_eq!(linked, Some(symbol_id));
        assert_eq!(
            about_targets(&db, memory_id),
            vec![symbol_id],
            "exactly one forward about edge"
        );
        assert!(
            bfs(&db, memory_id, crate::graph::TraversalDirection::Forward).contains(&symbol_id),
            "memory → symbol"
        );
        assert!(
            bfs(&db, symbol_id, crate::graph::TraversalDirection::Reverse).contains(&memory_id),
            "symbol → memory"
        );

        // Idempotent: re-running does not duplicate the edge.
        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m1", CODE_NS)
                .expect("relink"),
            Some(symbol_id)
        );
        assert_eq!(
            about_targets(&db, memory_id),
            vec![symbol_id],
            "ensure_edge is idempotent"
        );
    }

    /// Without a symbol name the declared path resolves to its `file:` record
    /// (exact key, O(1)), and that edge is navigable too.
    #[test]
    fn about_edge_targets_the_file_record_when_no_symbol_is_declared() {
        let (db, _engine, _probe) = probe_embedded();
        seed_code_index(&db, "src/lib.rs", &[("fn", "target")]);
        let file_id = db
            .get(CODE_NS, "file:src/lib.rs")
            .expect("read file")
            .expect("file record")
            .node_id;
        let memory_id = remember_with_code_ref(&db, "m2", "src/lib.rs", None);

        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m2", CODE_NS)
                .expect("link"),
            Some(file_id)
        );
        assert_eq!(about_targets(&db, memory_id), vec![file_id]);
        assert!(bfs(&db, memory_id, crate::graph::TraversalDirection::Forward).contains(&file_id));
        assert!(bfs(&db, file_id, crate::graph::TraversalDirection::Reverse).contains(&memory_id));
    }

    /// Homonyms (same bare name, same file) are ambiguous: no edge is
    /// invented, the ladder's "unique candidate or nothing" rule.
    #[test]
    fn ambiguous_symbol_name_creates_no_about_edge() {
        let (db, _engine, _probe) = probe_embedded();
        seed_code_index(&db, "src/lib.rs", &[("fn", "dup"), ("struct", "dup")]);
        let memory_id = remember_with_code_ref(&db, "m3", "src/lib.rs", Some("dup"));

        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m3", CODE_NS)
                .expect("link"),
            None
        );
        assert!(about_targets(&db, memory_id).is_empty(), "never guess");
    }

    /// More symbols than one `list` page, most of them in ANOTHER file: the
    /// scan is capped at 500 candidates before the remaining filters run, so
    /// with the wrong filter order the page is 500 records of the other file,
    /// the path post-filter empties it, and no cursor is emitted. The target is
    /// built to be the last record of the namespace scan (greatest index tag),
    /// so it is deterministically unreachable from the first page; querying by
    /// path reaches it at once.
    #[test]
    fn about_edge_resolves_a_symbol_beyond_the_first_list_page() {
        let (db, engine, _probe) = probe_embedded();
        let target_rel = "src/target.rs";
        let other_rel = "src/other.rs";
        let key_for = |rel: &str, name: &str| format!("sym:{rel}#fn:{name}");
        let tag = |key: &str| engine.tag_key().derived_payload(key);

        for i in 0..600 {
            let key = key_for(other_rel, &format!("decoy_{i:03}"));
            seed_symbol_record(&db, other_rel, &key);
        }
        let max_decoy_tag = (0..600)
            .map(|i| tag(&key_for(other_rel, &format!("decoy_{i:03}"))))
            .max()
            .expect("decoys");
        let target_name = (0..)
            .map(|i| format!("target_{i:04}"))
            .find(|name| tag(&key_for(target_rel, name)) > max_decoy_tag)
            .expect("a tag above every decoy");
        let target_key = key_for(target_rel, &target_name);
        let target_id = seed_symbol_record(&db, target_rel, &target_key);
        let memory_id = remember_with_code_ref(&db, "m7", target_rel, Some(&target_name));
        // A real database writes the derived-index state at open, which
        // disables the full-scan fallback of `list`; `from_engine` (the test
        // harness) does not go through that step, so persist it here or the
        // fallback would mask the trap.
        db.rebuild_index().expect("persist the derived index state");

        // Precondition of the test (the trap): a 500-record page keyed by the
        // first filter does not reach the target.
        let first_page = db
            .list(
                CODE_NS,
                MemoryListOptions {
                    filter_ops: Some(vec![
                        MemoryFilterItem {
                            field: "kind".into(),
                            op: FilterOp::Eq,
                            value: Value::String("symbol".into()),
                        },
                        MemoryFilterItem {
                            field: "path".into(),
                            op: FilterOp::Eq,
                            value: Value::String(target_rel.into()),
                        },
                    ]),
                    limit: 500,
                    ..MemoryListOptions::default()
                },
            )
            .expect("first page");
        assert!(
            !first_page
                .records
                .iter()
                .any(|record| record.key == target_key),
            "the target must be beyond the first page for this test to prove anything: page has {} records",
            first_page.records.len()
        );

        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m7", CODE_NS)
                .expect("link"),
            Some(target_id),
            "the symbol is beyond the first page of the namespace"
        );
        assert_eq!(about_targets(&db, memory_id), vec![target_id]);
    }

    /// No index, no metadata or no matching symbol: nothing to link, and no
    /// error (the declaration may be linked later by the reconcile).
    #[test]
    fn missing_index_metadata_or_symbol_creates_no_about_edge() {
        let (db, _engine, _probe) = probe_embedded();
        seed_code_index(&db, "src/lib.rs", &[("fn", "target")]);
        // A record without the declaration.
        db.put(MemoryInput::new(MEMORY_NS, "plain", "no code ref"))
            .expect("plain record");
        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "plain", CODE_NS)
                .expect("link"),
            None
        );
        // Declared path with no code index at all.
        remember_with_code_ref(&db, "m4", "src/other.rs", Some("target"));
        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m4", CODE_NS)
                .expect("link"),
            None
        );
        // Declared symbol that does not exist in the file.
        remember_with_code_ref(&db, "m5", "src/lib.rs", Some("ghost"));
        assert_eq!(
            db.link_memory_to_code(MEMORY_NS, "m5", CODE_NS)
                .expect("link"),
            None
        );
        // The memory record must exist.
        let error = db
            .link_memory_to_code(MEMORY_NS, "absent", CODE_NS)
            .expect_err("missing record");
        assert!(matches!(error, Error::NotFound { .. }), "got {error:?}");
    }

    /// The sweep rebuilds the link after a reindex (delete + re-put under the
    /// same deterministic id) and prunes a stale half whose symbol is gone.
    #[test]
    fn reconcile_code_links_relinks_about_after_reindex_and_prunes_orphans() {
        let (db, engine, _probe) = probe_embedded();
        let symbol_id = seed_code_index(&db, "src/lib.rs", &[("fn", "target")])[0];
        let memory_id = remember_with_code_ref(&db, "m6", "src/lib.rs", Some("target"));
        db.link_memory_to_code(MEMORY_NS, "m6", CODE_NS)
            .expect("link");

        // Reindex of the symbol: delete + re-put. The delete detaches the
        // memory half and nothing recreates it.
        db.delete(CODE_NS, "sym:src/lib.rs#fn:target")
            .expect("delete symbol");
        let report = db
            .reconcile_code_links(MEMORY_NS, CODE_NS)
            .expect("reconcile");
        assert_eq!(
            (report.declared, report.unresolved, report.relinked),
            (1, 1, 0),
            "{report:?}"
        );
        assert!(about_targets(&db, memory_id).is_empty());

        // The symbol comes back (same key ⇒ same id): the sweep relinks.
        seed_code_index(&db, "src/lib.rs", &[("fn", "target")]);
        let report = db
            .reconcile_code_links(MEMORY_NS, CODE_NS)
            .expect("reconcile");
        assert_eq!((report.relinked, report.linked), (1, 0), "{report:?}");
        assert_eq!(about_targets(&db, memory_id), vec![symbol_id]);

        // A half that bypassed the delete path (engine-level writer) is pruned,
        // not left dangling.
        engine
            .delete(symbol_id, "asymmetric")
            .expect("engine delete");
        let report = db
            .reconcile_code_links(MEMORY_NS, CODE_NS)
            .expect("reconcile");
        assert_eq!(
            (report.pruned, report.unresolved),
            (1, 1),
            "the stale half is removed: {report:?}"
        );
        assert!(about_targets(&db, memory_id).is_empty());

        // A second sweep is quiet.
        let report = db
            .reconcile_code_links(MEMORY_NS, CODE_NS)
            .expect("reconcile");
        assert_eq!((report.relinked, report.pruned), (0, 0), "{report:?}");
    }
}
