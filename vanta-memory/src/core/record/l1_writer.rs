//! L1 memory writer — applies dedup decisions to the VantaDB store (MEM-11).
//!
//! Phase 2 persistence: each `DedupDecision` maps to a store mutation:
//! - `store` → `put` a brand-new record (id = decision.record_id or generated).
//! - `update`/`merge` → `put` the merged/updated record with
//!   `version = max(targets)+1` and merged_* fields, then prune the target
//!   records the write did not overwrite (write-first, MEMG-27).
//! - `skip` → no-op.
//!
//! Persistence goes through the VantaDB SDK (Principio 2) — namespace
//! `l1/<session>`, key = record id, payload = serialized `MemoryRecord`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;
use thiserror::Error;

use vantadb::error::Error;
use vantadb::sdk::{
    default_confidence, ConfidenceClass, DedupPolicy, Embedded, MemoryInput, MemoryMetadata, Value,
};

use crate::core::abstractions::{
    DedupAction, DedupDecision, ExtractedMemory, MemoryRecord, MemoryType,
};
use crate::core::conversation::sanitize_key;
use crate::core::profile::profile_sync::ProfileIsolation;
use crate::core::prompts::l1_extraction::epoch_ms_to_rfc3339;
use crate::core::record::l1_reader::{l1_namespace, read_record, ERASURE_SCOPE_METADATA_KEY};
use crate::core::record::lifecycle::mark_contradiction;

/// Errors surfaced by the L1 writer/reader surface. One error type for the
/// whole L1 layer so callers depend on a single contract.
#[derive(Debug, Error)]
pub enum L1Error {
    #[error("vantadb: {0}")]
    Vanta(#[from] Error),
    #[error("malformed l1 record payload: {0}")]
    Serde(#[from] serde_json::Error),
    /// A rollback report failed its structural or integrity validation.
    #[error("rollback report is invalid: {0}")]
    ReportInvalid(String),
    /// Erasure of the L1 payload failed (seal/open).
    #[cfg(feature = "erasure")]
    #[error("erasure: {0}")]
    Erasure(#[from] crate::utils::erasure::ErasureError),
    /// The record declares an erasure scope but the crate was built without
    /// the `erasure` feature: writing it in clear would silently break the
    /// declared erasure guarantee, so the write fails closed.
    #[error("record declares an erasure scope but the `erasure` feature is not enabled")]
    ErasureUnsupported,
}

/// Generate a deterministic, collision-safe record id: `m_{now_ms}_{idx}`.
pub fn generate_memory_id(now_ms: u64, idx: usize) -> String {
    format!("m_{now_ms}_{idx}")
}

/// Best-effort embedding hook for L1 writes (MEM-46).
///
/// Maps record content to a dense vector. Returning `None` (provider failure,
/// empty result) must never block the write — the record is stored without a
/// vector instead (P4). `None` as the hook itself means embeddings are
/// disabled, which is the default.
pub type EmbedFn = Arc<dyn Fn(&str) -> Option<Vec<f32>> + Send + Sync>;

/// Build an [`EmbedFn`] from the core embedding provider factory
/// (`vantadb::llm::get_embedding_provider`, selected by env
/// `VANTA_EMBEDDING_PROVIDER`: `openai` | `ollama` default).
///
/// Requires the `embeddings` feature passthrough (`vantadb/remote-inference`);
/// host code decides whether to attach it to [`crate::core::record::L1DedupConfig`].
#[cfg(feature = "embeddings")]
pub fn core_embedding_hook() -> EmbedFn {
    let provider = vantadb::llm::get_embedding_provider();
    Arc::new(move |text: &str| provider.embed(text).ok())
}

/// Build an [`EmbedFn`] from the local ONNX provider (`embed-local`).
///
/// Uses `LocalOnnxProvider` (ort+tokenizers, dim 384 for
/// `multilingual-e5-small`) with deterministic 384-d fallback when the
/// 691 MB model is not downloaded — keeps CI green. Vectors are
/// L2-normalized and satisfy MEM-47 `dim >= 64`.
/// Host code attaches it via `L1DedupConfig::with_local_provider()`.
#[cfg(feature = "embed-local")]
pub fn local_embedding_hook() -> EmbedFn {
    let mut cfg = vantadb::config::Config::default().llm_cfg();
    cfg.strict_embeddings = false;
    let provider = vantadb::llm::LocalOnnxProvider::from_llm_cfg(&cfg)
        .unwrap_or_else(|_| vantadb::llm::LocalOnnxProvider::new_dummy(384));
    let provider = std::sync::Arc::new(provider);
    Arc::new(move |text: &str| {
        use vantadb::llm::EmbeddingProvider;
        provider.embed(text).ok()
    })
}

/// Fallback for `L1DedupConfig::with_local_provider()` when `embed-local`
/// is not compiled — leaves embeddings disabled (keyword-only recall) so
/// `cargo check` without the feature still passes. With `embed-local`,
/// the provider yields 384-d vectors (MEM-47 dim>=64).
#[cfg(not(feature = "embed-local"))]
pub fn local_embedding_hook() -> EmbedFn {
    Arc::new(|_: &str| None)
}

/// Best-effort embed: a hook failure logs a warning and yields `None` so the
/// write proceeds without a vector (P4 — never blocks, never loses data).
fn embed_vector(embed: Option<&EmbedFn>, content: &str) -> Option<Vec<f32>> {
    match embed {
        None => None,
        Some(hook) => match hook(content) {
            Some(v) => Some(v),
            None => {
                tracing::warn!("l1 embedding failed; storing record without vector");
                None
            }
        },
    }
}

/// Default tenancy stamp for pipeline-written L1 records.
///
/// The extraction pipeline knows no tenant, but cross-session Agent/Team
/// recall matches on `agent_id`/`team_id` — unstamped records would stay
/// invisible outside their own session (incl. the synthetic MCP session).
/// Stamping the default isolation keeps D22 semantics: explicitly-tenanted
/// records are untouched, and legacy `None` records stay session-only.
fn default_tenancy() -> (Option<String>, Option<String>) {
    let iso = ProfileIsolation::default();
    (Some(iso.team_id), Some(iso.agent_id))
}

/// Apply one dedup decision for a new memory. Returns the persisted record, or
/// `None` when the decision was `skip`.
///
/// `now_ms` seeds both the id (when the decision has none) and the RFC3339
/// timestamps; `idx` disambiguates records written in the same batch.
///
/// `embed` (MEM-46): optional embedding hook — when present, the persisted
/// record carries a dense vector; a hook failure stores the record without
/// one (best-effort, P4).
pub fn write_memory(
    db: &Embedded,
    session_key: &str,
    session_id: &str,
    memory: &ExtractedMemory,
    decision: &DedupDecision,
    now_ms: u64,
    idx: usize,
    embed: Option<&EmbedFn>,
) -> Result<Option<MemoryRecord>, L1Error> {
    let Some(planned) = plan_write(
        db,
        session_key,
        session_id,
        memory,
        decision,
        now_ms,
        idx,
        embed,
    )?
    else {
        return Ok(None);
    };
    let ns = l1_namespace(session_key);
    persist_planned(db, &ns, &planned)?;
    log_and_mark(db, &ns, session_key, &planned, now_ms)?;
    Ok(Some(planned.record))
}

/// One planned L1 write: the record + its node vector, the update/merge
/// targets to prune after persisting, the MEMG-01 contradiction ids to flag
/// after persisting, and the FastGate dedup policy for the write. Planning is
/// persistence-free so the batch path can group-commit every record of a flush
/// in one `put_batch` (MEMG-11).
struct PlannedWrite {
    record: MemoryRecord,
    vector: Option<Vec<f32>>,
    /// Storage keys (`sanitize_key`) of update/merge targets. In both paths
    /// they are pruned AFTER the write commits (`put` / `put_batch`) and
    /// only when the write did not rewrite the same key (write-first,
    /// MEMG-27).
    deletes: Vec<String>,
    /// Explicit contradiction record ids (MEMG-01), flagged post-commit.
    contradicts: Vec<String>,
    /// FastGate dedup policy for this write. Controlled mutations (`Update`,
    /// `Merge`, or `Store` with explicit `contradicts`) force `DedupPolicy::Off`
    /// so FastGate `NoopReinforce` can never silently drop a write before target
    /// pruning or contradiction marking (MEMG-27 r2, FIND-281 r2).
    dedup_policy: DedupPolicy,
}

/// Build the record a decision resolves to (store or merge), loading merge
/// targets from the store. Pure planning: nothing is persisted here.
#[allow(clippy::too_many_arguments)]
fn plan_write(
    db: &Embedded,
    session_key: &str,
    session_id: &str,
    memory: &ExtractedMemory,
    decision: &DedupDecision,
    now_ms: u64,
    idx: usize,
    embed: Option<&EmbedFn>,
) -> Result<Option<PlannedWrite>, L1Error> {
    let now = epoch_ms_to_rfc3339(now_ms);
    let (team_id, agent_id) = default_tenancy();
    let record_id = if decision.record_id.trim().is_empty() {
        generate_memory_id(now_ms, idx)
    } else {
        decision.record_id.clone()
    };

    match decision.action {
        DedupAction::Skip => Ok(None),
        DedupAction::Store => {
            let record = MemoryRecord {
                id: record_id,
                content: memory.content.clone(),
                memory_type: memory.memory_type,
                priority: memory.priority,
                scene_name: memory.scene_name.clone(),
                source_message_ids: memory.source_message_ids.clone(),
                metadata: memory.metadata.clone(),
                timestamps: vec![now.clone()],
                created_at: now.clone(),
                updated_at: now,
                version: 1,
                session_key: session_key.to_string(),
                session_id: session_id.to_string(),
                task_id: None,
                team_id: team_id.clone(),
                user_id: None,
                agent_id: agent_id.clone(),
                vector: None,
                heat: 0,
                superseded_by: None,
            };
            let vector = embed_vector(embed, &record.content);
            // A store that explicitly contradicts existing records must not be
            // swallowed by FastGate `NoopReinforce` (negation pairs commonly
            // have cosine >= 0.92), otherwise `mark_contradicted_targets` would
            // stamp `superseded_by` pointing to a nonexistent record (FIND-281 r2).
            let dedup_policy = if decision.contradicts.is_empty() {
                default_l1_dedup_policy()
            } else {
                DedupPolicy::Off
            };
            Ok(Some(PlannedWrite {
                record,
                vector,
                deletes: Vec::new(),
                contradicts: decision.contradicts.clone(),
                dedup_policy,
            }))
        }
        DedupAction::Update | DedupAction::Merge => {
            let targets = load_targets(db, session_key, &decision.target_ids)?;

            // Union of all relevant timestamps, deduped and sorted (decision
            // wins; fallback = all target timestamps + now).
            let timestamps: Vec<String> =
                BTreeSet::from_iter(decision.merged_timestamps.clone().unwrap_or_else(|| {
                    let mut ts: Vec<String> =
                        targets.iter().flat_map(|t| t.timestamps.clone()).collect();
                    ts.push(now.clone());
                    ts
                }))
                .into_iter()
                .collect();

            let base_version = targets.iter().map(|t| t.version).max().unwrap_or(0);
            let earliest = targets
                .iter()
                .map(|t| t.created_at.clone())
                .min()
                .unwrap_or_else(|| now.clone());

            let record = MemoryRecord {
                id: record_id,
                content: decision
                    .merged_content
                    .clone()
                    .unwrap_or_else(|| memory.content.clone()),
                memory_type: decision.merged_type.unwrap_or(memory.memory_type),
                priority: decision.merged_priority.unwrap_or(memory.priority),
                scene_name: memory.scene_name.clone(),
                source_message_ids: memory.source_message_ids.clone(),
                metadata: memory.metadata.clone(),
                timestamps,
                created_at: earliest,
                updated_at: now,
                version: base_version + 1,
                session_key: session_key.to_string(),
                session_id: session_id.to_string(),
                task_id: None,
                team_id,
                user_id: None,
                agent_id,
                vector: None,
                heat: 0,
                superseded_by: None,
            };
            let vector = embed_vector(embed, &record.content);
            // Prune replaced target records AFTER upserting the merged record
            // (write-first, MEMG-27). Force `DedupPolicy::Off` so FastGate
            // cannot fire `NoopReinforce` against a still-live target before
            // the prune step deletes it (MEMG-27 r2).
            let deletes = targets.iter().map(|t| sanitize_key(&t.id)).collect();
            Ok(Some(PlannedWrite {
                record,
                vector,
                deletes,
                contradicts: decision.contradicts.clone(),
                dedup_policy: DedupPolicy::Off,
            }))
        }
    }
}

/// Persist one planned write (write-first protocol, MEMG-27): upsert the
/// record FIRST — vector on the node, stripped from the payload — and only
/// on `Ok` prune the update/merge targets the write did not already
/// overwrite (`deletes \ {new_key}`). If the `put` fails (up-front
/// validation: shape, vector dimension FIND-411, quota) zero deletes have
/// run, so every pre-existing record survives. A target key that coincides
/// with the new record's key was atomically overwritten by the `put`;
/// deleting it would destroy the record just written.
fn persist_planned(db: &Embedded, ns: &str, planned: &PlannedWrite) -> Result<(), L1Error> {
    let stored = put_record_with_options(
        db,
        ns,
        &planned.record,
        planned.vector.clone(),
        None,
        Some(planned.dedup_policy),
        None,
    )?;
    let new_key = sanitize_key(&planned.record.id);
    if stored.key == new_key {
        for key in &planned.deletes {
            if *key != new_key {
                db.delete(ns, key)?;
            }
        }
    }
    Ok(())
}

/// Post-commit per-record side effects shared by both write paths: the MEM-41
/// generation-log entry (best-effort, never blocks the write — P4) and the
/// MEMG-01 contradiction marking (supersede pointer, never delete; no-op on
/// the common path).
fn log_and_mark(
    db: &Embedded,
    ns: &str,
    session_key: &str,
    planned: &PlannedWrite,
    now_ms: u64,
) -> Result<(), L1Error> {
    crate::core::memory_generation_log::record_best_effort(
        db,
        &crate::core::memory_generation_log::GenerationLogEntry::new(
            crate::core::memory_generation_log::GenerationLayer::L1,
            crate::core::memory_generation_log::GenerationStatus::Succeeded,
            session_key,
            Some(&planned.record.id),
            None,
        ),
    );

    // MEMG-26: semantic counterpart of the generation log above — one
    // `MemoryCaptured` per persisted L1 write, best-effort from the same
    // post-commit seam (never blocks the write). Boundary:
    // docs/dev/research/memg-26-event-log.md.
    crate::core::memory_event_log::record_best_effort(
        db,
        &crate::core::memory_event_log::MemoryEvent::captured(session_key, ns, &planned.record.id),
    );

    if !planned.contradicts.is_empty() {
        mark_contradicted_targets(
            db,
            ns,
            session_key,
            &planned.contradicts,
            &planned.record.id,
            now_ms,
        )?;
    }
    Ok(())
}

/// MEMG-01: flag the records the new memory explicitly contradicts.
///
/// Reuses MEM-60 `mark_contradiction` — the exact semantics dream
/// consolidation uses (`superseded_by` pointer, old record preserved, never
/// deleted). Conservative by construction:
/// - only ids the judgment listed as explicit contradictions,
/// - already-superseded records are left untouched (their provenance chain
///   is not rewritten),
/// - the new record itself and unknown ids are skipped silently.
///
/// The new record must be persisted first: its id is the pointer's
/// `new_key`. `skip` decisions never reach this helper (nothing persisted).
///
/// Failure semantics: a store error while marking propagates (`Err`) even
/// though the new record is already persisted — consistent with the batch's
/// existing partial-write model (a mid-batch error retries the flush; the
/// generation log is the only best-effort path by design).
fn mark_contradicted_targets(
    db: &Embedded,
    ns: &str,
    session_key: &str,
    contradicts: &[String],
    new_key: &str,
    now_ms: u64,
) -> Result<(), L1Error> {
    let new_storage_key = sanitize_key(new_key);
    for target_id in contradicts {
        // Compare storage keys: an id written differently that sanitizes to
        // the new record's key would resolve to the new record itself.
        if sanitize_key(target_id) == new_storage_key {
            continue;
        }
        let Some(mut old) = read_record(db, session_key, target_id)? else {
            tracing::debug!(record_id = %target_id, "l1 contradiction target not found; skipped");
            continue;
        };
        if old.superseded_by.is_some() {
            tracing::debug!(
                record_id = %target_id,
                "l1 contradiction target already superseded; skipped"
            );
            continue;
        }
        mark_contradiction(&mut old, new_key.to_string(), now_ms);
        // Preserve the old record's node vector on re-persist (vectors live
        // on the node, not inside the payload — see `put_record`).
        let vector = old.vector.take();
        // FIND-281: the L1 payload carries no confidence field — confidence
        // lives on the engine record. Read it back so the re-persist keeps
        // the stored value (e.g. decayed by feedback) and derived lineage
        // instead of resetting to `default_confidence()` or failing V1/D4b.
        let confidence = match db.get(ns, &sanitize_key(target_id)) {
            Ok(Some(stored)) => Some(preserved_confidence(db, ns, &stored)),
            Ok(None) => {
                tracing::debug!(
                    record_id = %target_id,
                    "l1 contradiction target vanished before re-persist; using default confidence"
                );
                None
            }
            Err(e) => {
                tracing::debug!(
                    record_id = %target_id,
                    error = %e,
                    "l1 stored confidence unreadable; using default confidence"
                );
                None
            }
        };
        // Force `DedupPolicy::Off`: `new_key` is already live in `ns` and
        // often has cosine >= 0.92 against `old` (negation pair), so Semantic
        // FastGate would trigger `NoopReinforce` on `new_key` and silently
        // drop `old.superseded_by` (FIND-281 r2).
        put_record_with_options(
            db,
            ns,
            &old,
            vector,
            confidence,
            Some(DedupPolicy::Off),
            None,
        )?;
    }
    Ok(())
}

/// Apply a batch of decisions (one per pending memory) and return the records
/// that were actually persisted. Group-commit entry point for the pipeline
/// (MEMG-11): every record of the flush is persisted in ONE `put_batch`
/// (single WAL `batch_append` + KV `write_batch` + per-record index ops)
/// instead of N sequential `put`s.
pub fn apply_dedup_batch(
    db: &Embedded,
    session_key: &str,
    session_id: &str,
    memories: &[ExtractedMemory],
    decisions: &[DedupDecision],
    now_ms: u64,
    embed: Option<&EmbedFn>,
) -> Result<Vec<MemoryRecord>, L1Error> {
    let ns = l1_namespace(session_key);

    // Phase 1 — plan every write (record + vector + deletes + contradictions).
    let mut planned_writes: Vec<PlannedWrite> = Vec::with_capacity(memories.len());
    for (idx, memory) in memories.iter().enumerate() {
        let decision = decisions
            .get(idx)
            .cloned()
            .unwrap_or_else(|| DedupDecision {
                record_id: String::new(),
                action: DedupAction::Store,
                target_ids: vec![],
                contradicts: vec![],
                merged_content: None,
                merged_type: None,
                merged_priority: None,
                merged_timestamps: None,
            });
        if let Some(planned) = plan_write(
            db,
            session_key,
            session_id,
            memory,
            &decision,
            now_ms,
            idx,
            embed,
        )? {
            planned_writes.push(planned);
        }
    }

    // Phase 2 — group-commit FIRST (write-first protocol, MEMG-27): the
    // consolidated state lands in one `put_batch` before any old key is
    // removed. If the batch fails — upfront validation is all-or-nothing
    // (shape, vector dimension, quota; src/sdk/api/memory.rs) — it returns
    // `Err` here and zero deletes have run, so every pre-flush record
    // survives. Past validation, `put_batch` commits per `batch_size` chunk;
    // deletes still only run after an `Ok` covering the whole flush, so even
    // a mid-batch failure leaves old and new records coexisting — never a
    // loss of the previous state.
    let inputs = planned_writes
        .iter()
        .map(|planned| {
            record_input(
                db,
                &ns,
                &planned.record,
                planned.vector.clone(),
                None,
                Some(planned.dedup_policy),
                None,
            )
        })
        .collect::<Result<Vec<MemoryInput>, L1Error>>()?;
    if !inputs.is_empty() {
        db.put_batch(inputs)?;
    }

    // Phase 3 — prune ONLY the keys the batch did not rewrite:
    //   keys_to_prune = old_keys \ new_batch_keys
    // A target key that coincides with a new record's key was already
    // overwritten atomically inside `put_batch`; deleting it now would
    // destroy the record the flush just wrote (silently — the merge would
    // look committed yet be gone). The union is GLOBAL (every planned
    // write), not per-plan: a target of plan A whose key equals the new
    // record of plan B is likewise protected.
    //
    // Semantics note (MEMG-27 review R-1, rework): both paths UPSERT — the
    // sequential `persist_planned` was homogenized to write-first and now
    // shares the same storage-version lineage (version increments,
    // `read_record_versions` keeps the pre-merge history) instead of the
    // old delete-then-put (version reset to 1, history erased). The upsert
    // retains strictly more provenance; the serialized
    // `MemoryRecord.version` (merge version = max(targets)+1) is computed
    // in `plan_write` and stays identical across paths.
    let new_keys: BTreeSet<String> = planned_writes
        .iter()
        .map(|planned| sanitize_key(&planned.record.id))
        .collect();
    for planned in &planned_writes {
        for key in &planned.deletes {
            if !new_keys.contains(key) {
                db.delete(&ns, key)?;
            }
        }
    }

    // Phase 3b — lineage edges (ADR-0066 D1b): the batch path is the one the
    // pipeline uses, and `put_batch_inner` reconciles only the parents declared
    // in the node **field**, so without this loop every L1 record flushed here
    // stays unlinked while the tests pass. After both the commit and the prune:
    // the reconcile drops a pre-commit edge, and a source this same flush prunes
    // would leave a dangling half if the edge were written before the delete.
    //
    // Cost, not measured: per (record, source) this is 2 `get_node` in the
    // guard plus `add_edge`'s 2 get + 2 insert under the engine's global write
    // lock — paid after the atomic group commit, not inside it.
    for planned in &planned_writes {
        let node_id = vantadb::sdk::memory_node_id(
            &ns,
            &crate::core::conversation::sanitize_key(&planned.record.id),
        );
        // Parents are records of the same session: `l1/<session>` keyed by the
        // sanitized record id (the write namespace per record, not per batch).
        let parent_ns = l1_namespace(&planned.record.session_key);
        for src_id in provenance_ids(&planned.record) {
            let parent_node_id = vantadb::sdk::memory_node_id(
                &parent_ns,
                &crate::core::conversation::sanitize_key(&src_id),
            );
            crate::core::ontology::ensure_lineage_edge(
                db,
                node_id,
                parent_node_id,
                "derived_from",
                now_ms,
            );
        }
    }

    // Phase 4 — post-commit per-record side effects (generation log +
    // contradiction marking), same semantics as the sequential path.
    let mut written = Vec::with_capacity(planned_writes.len());
    for planned in &planned_writes {
        log_and_mark(db, &ns, session_key, planned, now_ms)?;
        written.push(planned.record.clone());
    }
    Ok(written)
}

/// Load target records by id; missing ids are skipped silently (defensive —
/// a stale target id must not fail the whole batch).
fn load_targets(
    db: &Embedded,
    session_key: &str,
    target_ids: &[String],
) -> Result<Vec<MemoryRecord>, L1Error> {
    let mut targets = Vec::new();
    for id in target_ids {
        if let Some(record) = read_record(db, session_key, id)? {
            targets.push(record);
        } else {
            tracing::debug!(record_id = %id, "l1 merge/update target not found; skipped");
        }
    }
    Ok(targets)
}

/// Persist one record under `ns` (key = sanitized record id). The caller
/// passes the record with `vector: None` and the node vector separately —
/// vectors live on the node, not inside the payload. Shared with the dream
/// promotion path (`core::dream`), which writes consolidated records verbatim.
///
/// **v2 write-side semantics (single write point — MEMG-12):** every L1 write
/// (extraction store/update/merge, contradiction re-persist and dream
/// promotion) declares its `valid_at_ms` (content birth) and confidence
/// (`Asserted` + D_a, MGR-12 §3.4) explicitly instead of leaving both to
/// system defaults. The values are intrinsic to the record — `created_at` is
/// the birth; merges already carry the earliest target birth.
/// Build the `MemoryInput` for one record under `ns` (key = sanitized record
/// id, type/priority metadata, serialized payload, node vector separate).
///
fn default_l1_dedup_policy() -> DedupPolicy {
    match std::env::var("VANTA_L1_DEDUP_POLICY").as_deref() {
        Ok("off") | Ok("none") | Ok("false") | Ok("0") => DedupPolicy::Off,
        Ok("exact") => DedupPolicy::Exact,
        _ => DedupPolicy::Semantic,
    }
}

/// Engine-level confidence provenance snapshot preserved across controlled
/// re-persists (contradiction marking in `l1_writer` and `PromotionAction::Update`
/// in `core::dream`; FIND-281 r2, FIND-658).
#[derive(Debug, Clone)]
pub(crate) struct StoredConfidence {
    pub class: ConfidenceClass,
    /// `Some` for `Asserted`; MUST be `None` for `Derived` (ADR-046 §D4b).
    pub score: Option<f32>,
    /// `Some(non-empty)` for `Derived`; MUST be `None` for `Asserted` (ADR-046 §V1).
    pub derived_from: Option<Vec<String>>,
}

/// Extract a valid [`StoredConfidence`] from an existing engine record so
/// re-persisting through `db.put` satisfies `materialize_confidence` (V1 + D4b):
/// - `Asserted`: preserves `stored.confidence` verbatim (`derived_from: None`).
/// - `Derived`: preserves `Derived` + `stored.derived_from` with `score: None`
///   whenever `derived_from` is non-empty and all parents still exist in `ns`.
///   If `derived_from` is empty or any parent was previously deleted, downgrades
///   defensively to `Asserted` with the preserved numeric score rather than
///   failing with `Error::Validation` or resetting to `default_confidence()`.
pub(crate) fn preserved_confidence(
    db: &Embedded,
    ns: &str,
    stored: &vantadb::sdk::MemoryRecord,
) -> StoredConfidence {
    let safe_score = if stored.confidence.is_finite() {
        Some(stored.confidence.clamp(0.0, 1.0))
    } else {
        None
    };
    match stored.confidence_class {
        ConfidenceClass::Derived => {
            let parents_intact = !stored.derived_from.is_empty()
                && stored
                    .derived_from
                    .iter()
                    .all(|parent| matches!(db.get(ns, parent), Ok(Some(_))));
            if parents_intact {
                StoredConfidence {
                    class: ConfidenceClass::Derived,
                    score: None,
                    derived_from: Some(stored.derived_from.clone()),
                }
            } else {
                tracing::warn!(
                    namespace = %ns,
                    key = %stored.key,
                    "derived record has empty or missing derived_from parents on re-persist; \
                     downgrading to Asserted with preserved confidence score"
                );
                StoredConfidence {
                    class: ConfidenceClass::Asserted,
                    score: safe_score,
                    derived_from: None,
                }
            }
        }
        _ => StoredConfidence {
            class: stored.confidence_class,
            score: safe_score,
            derived_from: None,
        },
    }
}

/// Single input builder for both write paths (MEMG-11): `put_record` (single
/// put) and `apply_dedup_batch` (group-commit via `put_batch`). Carries the
/// v2 write-side fields declared in `put_record`'s doc (valid_at + confidence
/// — MEMG-12 single write point).
fn record_input(
    db: &Embedded,
    ns: &str,
    record: &MemoryRecord,
    vector: Option<Vec<f32>>,
    confidence_override: Option<&StoredConfidence>,
    dedup_policy_override: Option<DedupPolicy>,
    quarantine: Option<(&str, &str)>,
) -> Result<MemoryInput, L1Error> {
    let mut metadata = MemoryMetadata::new();
    metadata.insert(
        "type".into(),
        Value::String(type_name(record.memory_type).to_string()),
    );
    metadata.insert("priority".into(), Value::Int(record.priority as i64));
    if let Some(obj) = record.metadata.as_object() {
        for (k, v) in obj {
            match v {
                serde_json::Value::Bool(b) => {
                    metadata.insert(k.clone(), Value::Bool(*b));
                }
                serde_json::Value::Number(num) => {
                    if let Some(i) = num.as_i64() {
                        metadata.insert(k.clone(), Value::Int(i));
                    } else if let Some(f) = num.as_f64() {
                        metadata.insert(k.clone(), Value::Float(f));
                    }
                }
                serde_json::Value::String(s) => {
                    metadata.insert(k.clone(), Value::String(s.clone()));
                }
                serde_json::Value::Array(arr) => {
                    let mut strings = Vec::new();
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            strings.push(s.to_string());
                        }
                    }
                    if !strings.is_empty() {
                        metadata.insert(k.clone(), Value::ListString(strings));
                    }
                }
                _ => {}
            }
        }
    }
    // Content birth → validity start (ADR-046 §D7/D8). `None` only when the
    // birth does not parse or is 0 — the core then defaults to write-time
    // `created_at_ms` (`materialize_valid_at`).
    let valid_at_ms = rfc3339_to_epoch_ms(&record.created_at).filter(|ms| *ms > 0);
    let (confidence_class, confidence, derived_from) = match confidence_override {
        Some(preserved) => (
            Some(preserved.class),
            preserved.score,
            preserved.derived_from.clone(),
        ),
        None => (
            Some(ConfidenceClass::Asserted),
            Some(default_confidence()),
            None,
        ),
    };
    Ok(MemoryInput {
        namespace: ns.to_string(),
        key: sanitize_key(&record.id),
        payload: seal_record_payload(db, record, serde_json::to_string(record)?)?,
        metadata,
        vector,
        sparse_vector: None,
        ttl_ms: None,
        valid_at_ms,
        confidence_class,
        confidence,
        derived_from,
        dedup_policy: Some(dedup_policy_override.unwrap_or_else(default_l1_dedup_policy)),
        // T1b: the caller (dream promotion) declares the stamps of a
        // quarantine entry; the core validates them at the boundary.
        quarantine: quarantine.is_some(),
        quarantine_reason: quarantine.map(|(reason, _)| reason.to_string()),
        quarantine_by: quarantine.map(|(_, by)| by.to_string()),
        ..Default::default()
    })
}

/// Declared erasure scope of a record: a non-blank `metadata.erasure_scope`
/// string ([`ERASURE_SCOPE_METADATA_KEY`]). Host-controlled input.
fn erasure_scope(record: &MemoryRecord) -> Option<&str> {
    record
        .metadata
        .get(ERASURE_SCOPE_METADATA_KEY)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Seal the L1 payload when the record declares an erasure scope (FIND-302).
///
/// No declared scope → the payload is stored verbatim (byte-identical default).
/// With a scope, the payload becomes an envelope sealed under the scope's DEK
/// from the erasure registry (`utils::erasure`), opened by the `l1_reader`
/// surface. Fail-closed: a declared scope that cannot be sealed (no master key,
/// no registered DEK, feature off) errors the write instead of silently
/// storing plaintext.
fn seal_record_payload(
    db: &Embedded,
    record: &MemoryRecord,
    plaintext: String,
) -> Result<String, L1Error> {
    let Some(scope) = erasure_scope(record) else {
        return Ok(plaintext);
    };
    #[cfg(feature = "erasure")]
    {
        let master = crate::utils::erasure::process_master()?;
        Ok(crate::utils::erasure::seal_payload(
            db, &master, scope, &plaintext,
        )?)
    }
    #[cfg(not(feature = "erasure"))]
    {
        let _ = (db, scope);
        Err(L1Error::ErasureUnsupported)
    }
}

pub fn put_record(
    db: &Embedded,
    ns: &str,
    record: &MemoryRecord,
    vector: Option<Vec<f32>>,
) -> Result<vantadb::sdk::MemoryRecord, L1Error> {
    put_record_with_options(db, ns, record, vector, None, None, None)
}

/// `put_record` with explicit confidence provenance and FastGate dedup policy
/// overrides (FIND-281 r2, MEMG-27 r2, FIND-658).
///
/// - `confidence_override`: preserves engine-level `confidence`/`confidence_class`/
///   `derived_from` across controlled re-persists (contradiction marking, dream
///   promotion `Update`). `None` writes the asserted default (`default_confidence()`).
/// - `dedup_policy_override`: forces `DedupPolicy::Off` for controlled updates,
///   merges, contradiction stores/re-persists, and dream promotions so FastGate
///   `NoopReinforce` never silently drops a write. `None` uses
///   [`default_l1_dedup_policy`].
pub(crate) fn put_record_with_options(
    db: &Embedded,
    ns: &str,
    record: &MemoryRecord,
    vector: Option<Vec<f32>>,
    confidence_override: Option<StoredConfidence>,
    dedup_policy_override: Option<DedupPolicy>,
    quarantine: Option<(&str, &str)>,
) -> Result<vantadb::sdk::MemoryRecord, L1Error> {
    debug_assert!(
        record.vector.is_none(),
        "put_record expects the vector stripped from the record; pass it via the vector arg"
    );
    // Returns the stored record carrying the core-assigned storage version —
    // the rollback lineage (MEMG-17) reads `version` off it.
    let stored = db.put(record_input(
        db,
        ns,
        record,
        vector,
        confidence_override.as_ref(),
        dedup_policy_override,
        quarantine,
    )?)?;

    // Graph edges for derived records/axioms (TEC-15, ADR-0066): the record's
    // own node is the one `put` just wrote, and the parents are records too —
    // episodes/messages in the session's `l1/` namespace. Created after the
    // `put` because `insert_one_internal` reconciles `derived_from` against the
    // node field and would drop an edge created earlier.
    let now_ms = crate::core::conversation::now_ms();
    let node_id =
        vantadb::sdk::memory_node_id(ns, &crate::core::conversation::sanitize_key(&record.id));
    // No `session_key` in this signature: it comes from the record (passing
    // `l1_namespace(ns)` here would double the `l1/` prefix and the guard would
    // skip every edge silently).
    let l1_ns = crate::core::record::l1_reader::l1_namespace(&record.session_key);
    for src_id in provenance_ids(record) {
        let parent_node_id =
            vantadb::sdk::memory_node_id(&l1_ns, &crate::core::conversation::sanitize_key(&src_id));
        crate::core::ontology::ensure_lineage_edge(
            db,
            node_id,
            parent_node_id,
            "derived_from",
            now_ms,
        );
    }

    Ok(stored)
}

/// The provenance ids of a record, in one list: `source_episode_ids` (metadata)
/// ∪ `source_message_ids` (ADR-0066 D4).
///
/// The two fields are **not** disjoint — `put_l3_axiom` sets
/// `source_message_ids = source_episode_ids` (`cascade_forget.rs`) — so they
/// must be projected by the same rule and never branched on.
///
/// **Message-level parents are deliberately out of the union (MEMG-03,
/// ADR-0066 §Relation).** An L0 turn is a record too, but it lives in
/// `l0/<session>` (the private `l0_namespace`) while both write sites address
/// every id here as `l1_namespace(session)` (`:603`, `:917-920`), so the guard
/// skips it. Linking every turn would multiply edges per record and flip the
/// measured zero on purpose (A11b). Ceiling: the ids stay canonical in
/// `source_message_ids`/payload; only graph navigability is missing. Upgrade
/// path: export `l0_namespace`, address it at both write sites
/// (`memory_node_id(&l0_namespace(session), sanitize_key(id))`), add an L0 arm
/// to `ParentResolver::resolve` (the census already reads
/// `source_message_ids` from the payload), run `backfill_lineage`
/// (idempotent), and update the pinned counts deliberately. Note that a turn
/// id colliding with an L1 record key would link the wrong record unless the
/// addressing changes first.
fn provenance_ids(record: &MemoryRecord) -> Vec<String> {
    let mut sources: Vec<String> = Vec::new();
    if let Some(arr) = record
        .metadata
        .get("source_episode_ids")
        .and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(s) = item.as_str() {
                if !sources.iter().any(|seen| seen == s) {
                    sources.push(s.to_string());
                }
            }
        }
    }
    for src in &record.source_message_ids {
        if !sources.contains(src) {
            sources.push(src.clone());
        }
    }
    sources
}

/// Inverse of [`epoch_ms_to_rfc3339`]: the L1 record's `created_at` is the
/// content birth, and `valid_at_ms` must reflect it explicitly (ADR-046 §D7:
/// v1 normalization `valid_at = created_at`). `None` when the string does not
/// parse or predates the epoch — the core then defaults to `created_at_ms` at
/// write time.
fn rfc3339_to_epoch_ms(iso: &str) -> Option<u64> {
    iso.parse::<jiff::Timestamp>()
        .ok()
        .and_then(|ts| u64::try_from(ts.as_millisecond()).ok())
}

/// Serde snake_case name of a memory type (matches the wire contract).
fn type_name(memory_type: MemoryType) -> &'static str {
    match memory_type {
        MemoryType::Persona => "persona",
        MemoryType::Episodic => "episodic",
        MemoryType::Instruction => "instruction",
        MemoryType::WorkFact => "work_fact",
        MemoryType::WorkTask => "work_task",
        MemoryType::WorkMethod => "work_method",
        MemoryType::WorkArtifact => "work_artifact",
    }
}

// ── Lineage census + backfill (FIND-772, the debt ADR-0066 D8 leaves open) ──

/// Node family a declared parent belongs to: the two the lineage sites link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParentKind {
    /// A record of the session's `l1/` namespace.
    L1Record,
    /// A scene block of the session's `scene/` namespace.
    Scene,
}

/// One parent a record declares: the id as persisted plus where to address it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DeclaredParent {
    kind: ParentKind,
    id: String,
}

/// Declared parent ids of a stored record, deduplicated.
///
/// The union of every provenance the write sites persist **and materialize as
/// `derived_from`**: the v2 `derived_from` field, `derived_from` metadata
/// (scene/persona/profile), `source_episode_ids` metadata (L1 records), the
/// payload's `source_message_ids` (L1's second list, the batch path included)
/// and the persona payload's `source_scene_names` (the persona → scene edges).
///
/// `triplets/` records are excluded on purpose: they persist
/// `source_episode_ids` as provenance for export, but their write path
/// materializes lineage as subject → object predicate edges, never
/// `derived_from` (`ontology/mod.rs`), so counting them would report a gap no
/// pass may close.
fn declared_parents(record: &vantadb::sdk::MemoryRecord) -> Vec<DeclaredParent> {
    fn push_unique(parents: &mut Vec<DeclaredParent>, kind: ParentKind, id: &str) {
        if id.is_empty()
            || parents
                .iter()
                .any(|seen| seen.kind == kind && seen.id == id)
        {
            return;
        }
        parents.push(DeclaredParent {
            kind,
            id: id.to_string(),
        });
    }

    let mut parents: Vec<DeclaredParent> = Vec::new();
    if record.namespace.starts_with("triplets/") {
        return parents;
    }
    for id in &record.derived_from {
        push_unique(&mut parents, ParentKind::L1Record, id);
    }
    for key in ["derived_from", "source_episode_ids"] {
        if let Some(Value::ListString(ids)) = record.metadata.get(key) {
            for id in ids {
                push_unique(&mut parents, ParentKind::L1Record, id);
            }
        }
    }
    if let Ok(payload) = serde_json::from_str::<serde_json::Value>(&record.payload) {
        if let Some(ids) = payload.get("source_message_ids").and_then(|v| v.as_array()) {
            for id in ids.iter().filter_map(|v| v.as_str()) {
                push_unique(&mut parents, ParentKind::L1Record, id);
            }
        }
        if let Some(names) = payload.get("source_scene_names").and_then(|v| v.as_array()) {
            for name in names.iter().filter_map(|v| v.as_str()) {
                push_unique(&mut parents, ParentKind::Scene, name);
            }
        }
    }
    parents
}

/// Every record of a namespace, paged: all versions and quarantined records
/// included (this is a census, not a retrieval).
fn list_namespace_records(
    db: &Embedded,
    ns: &str,
) -> Result<Vec<vantadb::sdk::MemoryRecord>, L1Error> {
    use vantadb::sdk::MemoryListOptions;

    let mut records = Vec::new();
    let mut cursor = None;
    loop {
        let page = db.list(
            ns,
            MemoryListOptions {
                limit: 1000,
                cursor,
                include_quarantined: true,
                ..Default::default()
            },
        )?;
        records.extend(page.records);
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    Ok(records)
}

/// Session key a memory namespace belongs to, when it carries one.
///
/// Lineage parents are records of the child's session, so the session is all
/// that is needed to address them; `profile/…` carries no session (see
/// [`ParentResolver::resolve`]).
fn namespace_session(ns: &str) -> Option<&str> {
    ["l1/", "scene/", "persona/"]
        .iter()
        .find_map(|prefix| ns.strip_prefix(prefix))
        .filter(|session| !session.is_empty())
}

/// Index of every L1 record key → node ids, for parents of records whose
/// namespace carries no session.
fn index_l1_records(db: &Embedded) -> Result<BTreeMap<String, Vec<u128>>, L1Error> {
    let mut index: BTreeMap<String, Vec<u128>> = BTreeMap::new();
    for ns in db.list_namespaces()? {
        if !ns.starts_with("l1/") {
            continue;
        }
        for record in list_namespace_records(db, &ns)? {
            index
                .entry(record.key.clone())
                .or_default()
                .push(record.node_id);
        }
    }
    Ok(index)
}

/// [`index_l1_records`], built once per pass and cached.
fn l1_index_cached<'a>(
    db: &Embedded,
    cache: &'a mut Option<BTreeMap<String, Vec<u128>>>,
) -> Result<&'a BTreeMap<String, Vec<u128>>, L1Error> {
    if cache.is_none() {
        *cache = Some(index_l1_records(db)?);
    }
    Ok(cache.get_or_insert_with(BTreeMap::new))
}

/// Address resolution shared by the census and the backfill.
struct ParentResolver<'a> {
    db: &'a Embedded,
    l1_index: Option<BTreeMap<String, Vec<u128>>>,
}

impl ParentResolver<'_> {
    fn new(db: &Embedded) -> ParentResolver<'_> {
        ParentResolver { db, l1_index: None }
    }

    /// Forward `derived_from` targets of a node (reverse halves excluded).
    fn forward_derived_targets(&self, node_id: u128) -> Result<Vec<u128>, L1Error> {
        Ok(self
            .db
            .get_node(node_id)?
            .map(|node| {
                node.edges
                    .iter()
                    .filter(|edge| !edge.reverse && edge.label == "derived_from")
                    .map(|edge| edge.target)
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The node a declared parent resolves to, if it exists.
    ///
    /// With a session, the same namespace pair the write sites use: L1 records
    /// in `l1/<session>`, scenes in `scene/<session>`. Without one (scoped
    /// persona), an L1 parent resolves through the unique homonym of the
    /// `l1/*` index only — linking to every namesake would cross sessions; a
    /// scene parent cannot be addressed and stays unresolved.
    ///
    /// **Ceiling (MEMG-03):** the scoped persona record stores no session
    /// (`ScopedPersonaRecord` carries content, timestamp and source ids), so
    /// the homonym is global: a unique namesake may belong to a different
    /// session than the one the persona was synced from. The edge is
    /// navigability only (the declared ids are canonical); the scope-isolated
    /// lineage query never needs this resolution because it reads the forward
    /// edges `sync_persona_to_scope` already materialized.
    fn resolve(
        &mut self,
        session: Option<&str>,
        parent: &DeclaredParent,
    ) -> Result<Option<u128>, L1Error> {
        let parent_key = sanitize_key(&parent.id);
        let target = match (parent.kind, session) {
            (ParentKind::L1Record, Some(session)) => Some(vantadb::sdk::memory_node_id(
                &l1_namespace(session),
                &parent_key,
            )),
            (ParentKind::Scene, Some(session)) => Some(vantadb::sdk::memory_node_id(
                &crate::core::scene::scene_namespace(session),
                &parent_key,
            )),
            (ParentKind::L1Record, None) => {
                let index = l1_index_cached(self.db, &mut self.l1_index)?;
                match index.get(&parent_key).map(Vec::as_slice) {
                    Some([only]) => Some(*only),
                    _ => None,
                }
            }
            (ParentKind::Scene, None) => None,
        };
        match target {
            Some(target) if self.db.get_node(target)?.is_some() => Ok(Some(target)),
            _ => Ok(None),
        }
    }
}

/// One namespace's share of a [`LineageAudit`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NamespaceLineage {
    /// Records listed in the namespace.
    pub records: usize,
    /// Records that declare at least one parent.
    pub declared: usize,
    /// `declared` records whose resolvable parents all carry an edge.
    pub with_derived: usize,
    /// `declared` records with some, but not all, resolvable parents linked.
    pub partial: usize,
    /// `declared` records with a resolvable parent and no edge at all.
    pub without: usize,
    /// `declared` records with no resolvable parent (e.g. raw L0 turns): no
    /// pass can ever link them, by design.
    pub unlinkable: usize,
    /// Records with more forward edges than resolvable parents (D7 symptom).
    pub duplicated: usize,
    /// Declared parents that do not resolve to a node (by-design L0 turns,
    /// `Hard`-forgotten records, ambiguous homonyms).
    pub unresolved_parents: usize,
}

/// Read-only census of declared lineage vs materialized `derived_from` edges
/// (FIND-772).
///
/// Counts every record of every namespace. A record is `declared` when
/// `declared_parents` is non-empty; each parent is resolved with the same
/// addressing the write sites use (`ParentResolver`) and the edges are read
/// from the graph (`get_node`), never from the write log.
/// `declared = with_derived + partial + without + unlinkable`, and
/// `unlinkable`/`unresolved_parents` separate the by-design cases from the
/// real gap, so a converged database reads `without = 0, partial = 0`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LineageAudit {
    /// Records listed across all namespaces.
    pub records: usize,
    /// Records that declare at least one parent.
    pub declared: usize,
    /// `declared` records whose resolvable parents all carry an edge.
    pub with_derived: usize,
    /// `declared` records with some, but not all, resolvable parents linked.
    pub partial: usize,
    /// `declared` records with a resolvable parent and no edge at all.
    pub without: usize,
    /// `declared` records with no resolvable parent: no pass can link them.
    pub unlinkable: usize,
    /// Records with more forward edges than resolvable parents (D7 symptom).
    pub duplicated: usize,
    /// Declared parents that do not resolve to a node.
    pub unresolved_parents: usize,
    /// The same counters, per namespace.
    pub by_namespace: BTreeMap<String, NamespaceLineage>,
}

/// Measure the lineage universe without writing anything.
pub fn audit_lineage(db: &Embedded) -> Result<LineageAudit, L1Error> {
    let mut resolver = ParentResolver::new(db);
    let mut audit = LineageAudit::default();
    for ns in db.list_namespaces()? {
        let session = namespace_session(&ns);
        let mut share = NamespaceLineage::default();
        for record in list_namespace_records(db, &ns)? {
            share.records += 1;
            let parents = declared_parents(&record);
            if parents.is_empty() {
                continue;
            }
            share.declared += 1;
            let edges = resolver.forward_derived_targets(record.node_id)?;
            let mut resolvable = 0;
            let mut linked = 0;
            for parent in &parents {
                match resolver.resolve(session, parent)? {
                    Some(target) => {
                        resolvable += 1;
                        if edges.contains(&target) {
                            linked += 1;
                        }
                    }
                    None => share.unresolved_parents += 1,
                }
            }
            if resolvable == 0 {
                share.unlinkable += 1;
            } else if linked == resolvable {
                share.with_derived += 1;
            } else if linked == 0 {
                share.without += 1;
            } else {
                share.partial += 1;
            }
            if edges.len() > resolvable {
                share.duplicated += 1;
            }
        }
        audit.records += share.records;
        audit.declared += share.declared;
        audit.with_derived += share.with_derived;
        audit.partial += share.partial;
        audit.without += share.without;
        audit.unlinkable += share.unlinkable;
        audit.duplicated += share.duplicated;
        audit.unresolved_parents += share.unresolved_parents;
        if share.records > 0 {
            audit.by_namespace.insert(ns, share);
        }
    }
    Ok(audit)
}

/// Report of one [`backfill_lineage`] pass.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LineageBackfillReport {
    /// Records listed across all namespaces.
    pub records_scanned: usize,
    /// Records that declare at least one parent.
    pub records_with_parents: usize,
    /// Edges created by this pass.
    pub edges_created: usize,
    /// Declared edges that already existed (idempotency evidence).
    pub edges_present: usize,
    /// Parents with no node to link to (`Hard` forgotten, raw L0 turn,
    /// ambiguous homonym) or whose edge creation failed.
    pub skipped_missing_parent: usize,
}

/// One idempotent lineage backfill pass (FIND-772).
///
/// Materializes the `derived_from` edges the write sites create for records
/// written before the endpoints were fixed (`5a206d93f`) or through a path
/// that bypasses the lineage sites, from the provenance already persisted in
/// their metadata (never from an LLM). Idempotent: a second pass creates no
/// edge, because `ensure_lineage_edge` checks the forward edge first.
///
/// Single writer only: that check-then-act is not atomic against a concurrent
/// writer, so the pass runs with the database's write lock held (the same
/// `.vanta.lock` discipline as any writer). Never runs from a read path
/// (recall/MCP): reads do not write.
pub fn backfill_lineage(db: &Embedded) -> Result<LineageBackfillReport, L1Error> {
    let now_ms = crate::core::conversation::now_ms();
    let mut resolver = ParentResolver::new(db);
    let mut report = LineageBackfillReport::default();
    for ns in db.list_namespaces()? {
        let session = namespace_session(&ns);
        for record in list_namespace_records(db, &ns)? {
            report.records_scanned += 1;
            let parents = declared_parents(&record);
            if parents.is_empty() {
                continue;
            }
            report.records_with_parents += 1;
            let mut existing = resolver.forward_derived_targets(record.node_id)?;
            for parent in parents {
                let Some(target) = resolver.resolve(session, &parent)? else {
                    report.skipped_missing_parent += 1;
                    continue;
                };
                if existing.contains(&target) {
                    report.edges_present += 1;
                    continue;
                }
                if crate::core::ontology::ensure_lineage_edge(
                    db,
                    record.node_id,
                    target,
                    "derived_from",
                    now_ms,
                ) {
                    report.edges_created += 1;
                    existing.push(target);
                } else {
                    report.skipped_missing_parent += 1;
                }
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use vantadb::config::Config;
    use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata};
    use vantadb::storage::BackendKind;

    use super::{apply_dedup_batch, generate_memory_id, write_memory, EmbedFn, L1Error};
    use crate::core::abstractions::{
        DedupAction, DedupDecision, ExtractedMemory, MemoryRecord, MemoryType,
    };
    use crate::core::record::l1_reader::{read_record, read_session_records};

    fn open_db() -> Embedded {
        Embedded::open_with_config(Config {
            backend_kind: BackendKind::InMemory,
            ..Config::default()
        })
        .expect("open embedded")
    }

    fn memory(content: &str) -> ExtractedMemory {
        ExtractedMemory {
            content: content.into(),
            memory_type: MemoryType::Persona,
            priority: 80,
            source_message_ids: vec![],
            scene_name: "prefs".into(),
            metadata: serde_json::Value::Null,
        }
    }

    fn decision(record_id: &str, action: DedupAction) -> DedupDecision {
        DedupDecision {
            record_id: record_id.into(),
            action,
            target_ids: vec![],
            contradicts: vec![],
            merged_content: None,
            merged_type: None,
            merged_priority: None,
            merged_timestamps: None,
        }
    }

    fn existing_record(id: &str, content: &str) -> MemoryRecord {
        MemoryRecord {
            id: id.into(),
            content: content.into(),
            memory_type: MemoryType::Persona,
            priority: 80,
            scene_name: "prefs".into(),
            source_message_ids: vec![],
            metadata: serde_json::Value::Null,
            timestamps: vec!["2026-08-20T10:00:00.000Z".into()],
            created_at: "2026-08-20T10:00:00.000Z".into(),
            updated_at: "2026-08-20T10:00:00.000Z".into(),
            version: 1,
            session_key: "sess".into(),
            session_id: "".into(),
            task_id: None,
            team_id: None,
            user_id: None,
            agent_id: None,
            vector: None,
            heat: 0,
            superseded_by: None,
        }
    }

    fn put_raw(db: &Embedded, ns: &str, record: &MemoryRecord) {
        db.put(MemoryInput {
            namespace: ns.to_string(),
            key: record.id.clone(),
            payload: serde_json::to_string(record).expect("serialize"),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .expect("put");
    }

    #[test]
    fn id_is_deterministic() {
        assert_eq!(
            generate_memory_id(1_700_000_000_000, 3),
            "m_1700000000000_3"
        );
    }

    /// FIND-302: a declared erasure scope that cannot be sealed is fail-closed
    /// (never silently stored in clear). Covers both builds: without the
    /// feature `ErasureUnsupported`; with it but no master/DEK an `Erasure`
    /// error (the environment may or may not carry a master key).
    #[test]
    fn declared_erasure_scope_without_seal_context_fails_closed() {
        let db = open_db();
        let mut mem = memory("secret payload");
        mem.metadata = serde_json::json!({ "erasure_scope": "agent-1" });

        let err = write_memory(
            &db,
            "sess",
            "sess",
            &mem,
            &decision("m_1", DedupAction::Store),
            1_700_000_000_000,
            0,
            None,
        )
        .expect_err("a declared scope without seal context must not write");

        #[cfg(feature = "erasure")]
        let fail_closed = matches!(err, L1Error::ErasureUnsupported | L1Error::Erasure(_));
        #[cfg(not(feature = "erasure"))]
        let fail_closed = matches!(err, L1Error::ErasureUnsupported);
        assert!(fail_closed, "fail-closed erasure error, got: {err:?}");
        assert!(
            read_session_records(&db, "sess").expect("read").is_empty(),
            "nothing may be persisted in clear under a declared erasure scope"
        );
    }

    /// MEMG-27 RED: a flush whose `put_batch` fails must not lose the
    /// pre-existing records. The old order (delete targets → put_batch)
    /// left `old1` deleted with no replacement; the write-first order fails
    /// before any delete runs.
    ///
    /// Failure injection: two planned records carry vectors of different
    /// dims — `put_batch` upfront dimension validation is all-or-nothing
    /// (FIND-411), so the batch errors deterministically on every backend.
    #[test]
    fn failed_flush_preserves_preexisting_records() {
        let db = open_db();
        put_raw(&db, "l1/sess", &existing_record("old1", "user used emacs"));

        let mut update = decision("m_c", DedupAction::Update);
        update.target_ids = vec!["old1".into()];
        update.merged_content = Some("user switched to vim".into());
        let memories = [memory("merge into old1"), memory("fresh store")];
        let decisions = [update, decision("m_d", DedupAction::Store)];

        // Embed hook yields dim 3 for the first record and dim 4 for the
        // second → the batch fails dimension validation before any write.
        let next_dim = AtomicUsize::new(3);
        let embed: EmbedFn = Arc::new(move |_| {
            let dim = next_dim.swap(4, Ordering::SeqCst);
            Some(vec![0.1_f32; dim])
        });

        let res = apply_dedup_batch(
            &db,
            "sess",
            "sess",
            &memories,
            &decisions,
            1_700_000_000_000,
            Some(&embed),
        );
        assert!(res.is_err(), "mixed vector dims must fail the batch");

        let remaining = read_session_records(&db, "sess").expect("read session");
        assert!(
            remaining.iter().any(|r| r.id == "old1"),
            "write-first: a failed flush must leave pre-existing records intact; \
             got: {:?}",
            remaining.iter().map(|r| r.id.clone()).collect::<Vec<_>>()
        );
    }

    /// MEMG-27: an update whose new record id sanitizes to the SAME storage
    /// key as its target. `put_batch` already overwrote that key; the prune
    /// phase must only delete `old_keys \ new_batch_keys` — a naive
    /// delete-all would destroy the record the batch just wrote.
    #[test]
    fn coincident_key_survives_write_first_prune() {
        let db = open_db();
        put_raw(&db, "l1/sess", &existing_record("m_same", "v1 content"));

        let mut update = decision("m_same", DedupAction::Update);
        update.target_ids = vec!["m_same".into()];
        update.merged_content = Some("v2 content".into());
        let memories = [memory("update in place")];

        let written = apply_dedup_batch(
            &db,
            "sess",
            "sess",
            &memories,
            &[update],
            1_700_000_000_000,
            None,
        )
        .expect("batch write");
        assert_eq!(written.len(), 1);

        let rec = read_record(&db, "sess", "m_same")
            .expect("read")
            .expect("record rewritten by the batch must survive the prune");
        assert_eq!(rec.content, "v2 content");
        assert_eq!(rec.version, 2, "merge bumps payload version");
    }

    /// MEMG-27: merge targets whose keys are NOT rewritten by the batch
    /// (merge A+B → new id C) must still be purged after the commit.
    #[test]
    fn merged_orphan_keys_are_pruned() {
        let db = open_db();
        put_raw(&db, "l1/sess", &existing_record("old_a", "fact A"));
        put_raw(&db, "l1/sess", &existing_record("old_b", "fact B"));

        let mut merge = decision("m_new", DedupAction::Merge);
        merge.target_ids = vec!["old_a".into(), "old_b".into()];
        merge.merged_content = Some("facts A+B".into());
        let memories = [memory("merge A and B")];

        apply_dedup_batch(
            &db,
            "sess",
            "sess",
            &memories,
            &[merge],
            1_700_000_000_000,
            None,
        )
        .expect("batch write");

        let remaining = read_session_records(&db, "sess").expect("read session");
        let ids: Vec<&str> = remaining.iter().map(|r| r.id.as_str()).collect();
        assert!(
            ids.contains(&"m_new"),
            "merged record persisted; got {ids:?}"
        );
        assert!(
            !ids.contains(&"old_a") && !ids.contains(&"old_b"),
            "orphan merge targets must be pruned; got {ids:?}"
        );
    }

    /// MEMG-27 (review O-1): cross-plan coincidence — a merge target of plan
    /// A whose storage key equals the NEW record key of plan B. The prune
    /// union is global, so plan A's delete must not wipe plan B's write.
    /// This is the regression a per-plan refactor would silently reintroduce.
    #[test]
    fn cross_plan_key_coincidence_survives_prune() {
        let db = open_db();
        put_raw(&db, "l1/sess", &existing_record("shared", "stale content"));

        // Plan A: update that deletes target "shared" and writes "m_a".
        let mut update = decision("m_a", DedupAction::Update);
        update.target_ids = vec!["shared".into()];
        update.merged_content = Some("merged A".into());
        // Plan B: store a brand-new record whose key IS "shared".
        let memories = [memory("update into m_a"), memory("fresh shared")];
        let decisions = [update, decision("shared", DedupAction::Store)];

        apply_dedup_batch(
            &db,
            "sess",
            "sess",
            &memories,
            &decisions,
            1_700_000_000_000,
            None,
        )
        .expect("batch write");

        let shared = read_record(&db, "sess", "shared")
            .expect("read")
            .expect("plan B record must survive plan A's stale-key prune");
        assert_eq!(shared.content, "fresh shared");
        assert!(
            read_record(&db, "sess", "m_a").expect("read").is_some(),
            "plan A merged record persisted"
        );
    }

    /// MEMG-27 rework RED (sequential path): a `write_memory` whose `put`
    /// fails must not lose the pre-existing target. The old order
    /// (delete targets → put) left `old1` deleted with no replacement; the
    /// write-first order fails before any delete runs.
    ///
    /// Failure injection: a seed vector of dim 3 fixes the index
    /// dimension, then the embed hook yields dim 4 — `put`'s up-front
    /// dimension validation (FIND-411, `memory.rs`) errors deterministically
    /// on every backend before anything is written.
    #[test]
    fn failed_write_memory_preserves_preexisting_record() {
        let db = open_db();
        db.put(MemoryInput {
            namespace: "l1/sess".into(),
            key: "seed".into(),
            payload: serde_json::to_string(&existing_record("seed", "seed vec"))
                .expect("serialize"),
            metadata: MemoryMetadata::new(),
            vector: Some(vec![0.1_f32; 3]),
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .expect("seed put fixes index dim = 3");
        put_raw(&db, "l1/sess", &existing_record("old1", "user used emacs"));

        let mut update = decision("m_c", DedupAction::Update);
        update.target_ids = vec!["old1".into()];
        update.merged_content = Some("user switched to vim".into());
        let embed: EmbedFn = Arc::new(|_| Some(vec![0.1_f32; 4]));

        let res = write_memory(
            &db,
            "sess",
            "sess",
            &memory("merge into old1"),
            &update,
            1_700_000_000_000,
            0,
            Some(&embed),
        );
        assert!(res.is_err(), "wrong-dim vector must fail the put");

        let rec = read_record(&db, "sess", "old1").expect("read");
        assert!(
            rec.is_some(),
            "write-first: a failed put must leave the pre-existing target intact"
        );
    }

    /// MEMG-27 rework (sequential path): an update whose new record id
    /// sanitizes to the SAME storage key as its target. The `put` already
    /// overwrote that key; the prune must only delete `deletes \ {new_key}`
    /// — a naive delete-all would destroy the record just written.
    #[test]
    fn write_memory_coincident_key_survives() {
        let db = open_db();
        put_raw(&db, "l1/sess", &existing_record("m_same", "v1 content"));

        let mut update = decision("m_same", DedupAction::Update);
        update.target_ids = vec!["m_same".into()];
        update.merged_content = Some("v2 content".into());

        let written = write_memory(
            &db,
            "sess",
            "sess",
            &memory("update in place"),
            &update,
            1_700_000_000_000,
            0,
            None,
        )
        .expect("write_memory")
        .expect("update persists a record");
        assert_eq!(written.id, "m_same");

        let rec = read_record(&db, "sess", "m_same")
            .expect("read")
            .expect("record rewritten in place must survive the prune");
        assert_eq!(rec.content, "v2 content");
        assert_eq!(rec.version, 2, "merge bumps payload version");
    }

    /// MEMG-27 r2 RED: `write_memory` (`Update`) with a new key and real
    /// embeddings whose cosine similarity against the live target exceeds
    /// FastGate's `NoopReinforce` threshold (>= 0.92). Under `DedupPolicy::Semantic`,
    /// FastGate reinforced `old1` instead of writing `m_new`, and `persist_planned`
    /// then deleted `old1` — silently losing BOTH records.
    #[test]
    fn write_memory_update_with_high_cosine_embeddings_does_not_lose_data() {
        let db = open_db();
        let v_old = vec![0.99_f32, 0.10, 0.05, 0.02];
        let v_new = vec![0.99_f32, 0.11, 0.04, 0.02]; // cosine > 0.999 (>= 0.92)

        db.put(MemoryInput {
            namespace: "l1/sess".into(),
            key: "old1".into(),
            payload: serde_json::to_string(&existing_record("old1", "user prefers dark theme"))
                .expect("serialize"),
            metadata: MemoryMetadata::new(),
            vector: Some(v_old),
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .expect("seed old1 with vector");

        let mut update = decision("m_new", DedupAction::Update);
        update.target_ids = vec!["old1".into()];
        update.merged_content = Some("user prefers dark theme in all editors".into());

        let v_new_for_hook = v_new.clone();
        let embed: EmbedFn = Arc::new(move |_| Some(v_new_for_hook.clone()));

        let written = write_memory(
            &db,
            "sess",
            "sess",
            &memory("user prefers dark theme in all editors"),
            &update,
            1_700_000_000_000,
            0,
            Some(&embed),
        )
        .expect("write_memory update")
        .expect("update returns written record");
        assert_eq!(written.id, "m_new");

        let new_rec = read_record(&db, "sess", "m_new")
            .expect("read m_new")
            .expect(
            "MEMG-27 r2: updated record must exist (must not be dropped by FastGate NoopReinforce)",
        );
        assert_eq!(new_rec.content, "user prefers dark theme in all editors");
        assert_eq!(new_rec.version, 2);
        assert_eq!(new_rec.vector, Some(v_new));
        assert!(
            read_record(&db, "sess", "old1")
                .expect("read old1")
                .is_none(),
            "replaced target old1 must be pruned after m_new lands"
        );
    }

    /// MEMG-27 r2 RED: `write_memory` (`Merge`) combining two targets into a new
    /// key with high-cosine embeddings (>= 0.92) must persist the merged record
    /// and prune both targets, never silently losing all three.
    #[test]
    fn write_memory_merge_with_high_cosine_embeddings_does_not_lose_data() {
        let db = open_db();
        let v_a = vec![0.80_f32, 0.59, 0.10, 0.02];
        let v_b = vec![0.81_f32, 0.58, 0.09, 0.02];
        let v_merged = vec![0.805_f32, 0.585, 0.095, 0.02]; // cosine > 0.999 with both

        for (id, content, vec) in [
            ("old_a", "team deploys on tuesday", v_a),
            ("old_b", "team deploys via blue-green", v_b),
        ] {
            db.put(MemoryInput {
                namespace: "l1/sess".into(),
                key: id.into(),
                payload: serde_json::to_string(&existing_record(id, content)).expect("serialize"),
                metadata: MemoryMetadata::new(),
                vector: Some(vec),
                sparse_vector: None,
                ttl_ms: None,
                ..Default::default()
            })
            .expect("seed target");
        }

        let mut merge = decision("m_merged", DedupAction::Merge);
        merge.target_ids = vec!["old_a".into(), "old_b".into()];
        merge.merged_content = Some("team deploys on tuesday via blue-green".into());

        let v_for_hook = v_merged.clone();
        let embed: EmbedFn = Arc::new(move |_| Some(v_for_hook.clone()));

        write_memory(
            &db,
            "sess",
            "sess",
            &memory("merge deploy facts"),
            &merge,
            1_700_000_000_000,
            0,
            Some(&embed),
        )
        .expect("write_memory merge")
        .expect("merge returns written record");

        let merged = read_record(&db, "sess", "m_merged")
            .expect("read m_merged")
            .expect("MEMG-27 r2: merged record must survive write-first + prune");
        assert_eq!(merged.content, "team deploys on tuesday via blue-green");
        assert_eq!(merged.vector, Some(v_merged));

        let remaining = read_session_records(&db, "sess").expect("read session");
        let ids: Vec<&str> = remaining.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["m_merged"],
            "only the merged record should remain"
        );
    }

    #[cfg(feature = "embed-local")]
    #[test]
    fn local_embedding_hook_produces_384d_vectors() {
        let hook = super::local_embedding_hook();
        let v = hook("test content").expect("hook must produce vector");
        assert_eq!(v.len(), 384, "local hook dim 384");
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-3, "L2 normalized, got {norm}");
    }

    #[cfg(feature = "embed-local")]
    #[test]
    fn local_hook_multilingual_cosine_contract() {
        let hook = super::local_embedding_hook();
        let a = hook("hola mundo").expect("embed");
        let b = hook("hello world").expect("embed");
        let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let n_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let n_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
        let cos = dot / (n_a * n_b);
        assert!(cos > 0.60, "multilingual cosine >0.60 got {cos}");
        let self_dot: f32 = a.iter().zip(a.iter()).map(|(x, y)| x * y).sum();
        assert!(self_dot > 0.99, "self cosine >0.99 got {self_dot}");
    }
}
