//! MEM-61 — Dreaming: consolidación idle (sleep-time tiering).
//!
//! Background job that runs during agent downtime (idle ≥ `idle_threshold_ms`
//! since `last_active_at_ms`, or on session close) and produces a consolidated
//! view of the raw L0/L1 state **without mutating the original store**.
//!
//! Inspired by Letta's sleep-time compute (`letta.com/blog/sleep-time-compute`,
//! 2025-04-21) and MemGPT 2.0: a secondary agent runs during downtime to
//! rewrite memory state into a clean, concise, and detailed form. The primary
//! store is **never** touched by this module — all writes go to a separate
//! `dream/<session>/<run_id>` namespace, reviewable and discardable.
//!
//! ## Invariants (Regla 0 + Pre-mortem)
//!
//! 1. **The consolidation path never mutates `l1/<session>`.** Reads via
//!    `scan_session_records`, `consolidate_session` and `plan_promotion`
//!    are strictly read-only. The integration test `tests/dreaming.rs`
//!    verifies L1 byte-identity for both consolidation and dry-run.
//! 2. **All consolidation writes go to `dream/<session>/<run_id>`.** The
//!    `run_id` is a unique 16-char hex (uuid-v7 truncated, deterministic in
//!    tests).
//! 3. **LLM tiering is opt-in via the `Dreamer` trait.** With no runner
//!    configured the module degrades to LLM-free operations (hash dedup,
//!    relative-date table, deterministic contradiction resolution via
//!    priority+timestamp). Nothing blocks.
//! 4. **Promotion is the only mutating entry point.** `promote_dream_run`
//!    applies a run's consolidated view to `l1/<session>` after a dry-run
//!    (`plan_promotion`; the MCP tool defaults to `dry_run: true`), is
//!    idempotent (re-promote → all NOOP) and fails closed behind a quality
//!    gate on supersedes. `discard_dream_run` is a real store delete of the
//!    run namespace.
//!
//! ## Pipeline integration
//!
//! `consolidate_session` is wired into `services/pipeline_worker.rs`
//! (`run_dream` on `TaskKind::Dream`): idle consolidation produces reviewable
//! runs without touching L1. Promotion stays host-driven (CLI/MCP review
//! loop): review the dry-run plan, then call the apply explicitly.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::core::abstractions::{MemoryRecord, MemoryType};
use crate::core::conversation::{sanitize_component, sanitize_key};
use crate::core::record::l1_writer::{
    preserved_confidence, put_record_with_options, StoredConfidence,
};
use crate::core::record::lifecycle::mark_contradiction;
use crate::core::record::{l1_namespace, read_session_records, L1Error};
use crate::core::skill::conversation_add::{SkillArchiveError, SkillVersion, StoredSkill};
use vantadb::sdk::{ConfidenceClass, DedupPolicy};

// Re-export the canonical contradiction provenance type so dream consumers
// don't have to reach into MEM-60's lifecycle module.
pub use crate::core::record::lifecycle::ContradictionProvenance;

/// Hashable companion for [`MemoryType`] — `MemoryType` does not derive
/// `Hash` (out of scope to modify per blast-radius discipline), so the
/// dream module uses the variant's serde name string as the key.
fn memory_type_key(mt: MemoryType) -> &'static str {
    match mt {
        MemoryType::Persona => "persona",
        MemoryType::Episodic => "episodic",
        MemoryType::Instruction => "instruction",
        MemoryType::WorkFact => "work_fact",
        MemoryType::WorkTask => "work_task",
        MemoryType::WorkMethod => "work_method",
        MemoryType::WorkArtifact => "work_artifact",
    }
}

// ── Public configuration ─────────────────────────────────────────────

/// Configuration of a dreaming consolidation pass.
///
/// Ponytail: plain struct with builder-style overrides, no env vars.
/// Hosts construct one explicitly and hand it to `consolidate_session`.
/// `Debug` is intentionally hand-rolled — `Dreamer` is a trait object
/// (no auto `Debug`); `Clone` requires manual implementation (we just share
/// `Arc<dyn Dreamer>` semantics — see [`DreamConfig::with_dreamer`]).
pub struct DreamConfig {
    /// Minimum idle window before dreaming fires. `now_ms - last_active_at_ms`
    /// must be ≥ this for [`detect_idle`] to return `true`. Default:
    /// 10 minutes (600 000 ms) — matches Letta's recommended idle window.
    pub idle_threshold_ms: u64,
    /// Optional runner for LLM-driven consolidation steps. `None` → the
    /// module degrades to LLM-free primitives (hash dedup, deterministic
    /// contradiction resolution, relative-date table). The host may swap
    /// runners between runs to enforce sleep-time tiering (sleep agent uses
    /// a stronger model than the conversational primary agent).
    pub dreaming_runner: Option<Box<dyn Dreamer>>,
    /// Salt for run-id generation (tests use a fixed string for determinism).
    pub run_id_salt: String,
    /// Mode for autonomous safe promotion (TEC-18): executes promote_dream_run
    /// and triggers skill extraction when confidence >= 0.85 and 0 contradictions.
    pub auto_promote_safe: bool,
    /// Quarantine the promotions written as `Derived` (T1b, ADR-046 §D5): the
    /// promoted record enters quarantine with `reason=derived_promotion` and
    /// `by=system:dream_promote`, so it is excluded from default retrieval
    /// until an explicit review (`quarantine_promote`). Default: `true` (the
    /// ADR-046 §D5 default for dream promotion) — `false` promotes derived
    /// records directly, which is only safe for trusted runs.
    pub quarantine_derived_promotions: bool,
}

impl std::fmt::Debug for DreamConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DreamConfig")
            .field("idle_threshold_ms", &self.idle_threshold_ms)
            .field(
                "dreaming_runner",
                &self.dreaming_runner.as_ref().map(|r| r.label()),
            )
            .field("run_id_salt", &self.run_id_salt)
            .field("auto_promote_safe", &self.auto_promote_safe)
            .field(
                "quarantine_derived_promotions",
                &self.quarantine_derived_promotions,
            )
            .finish()
    }
}

impl Clone for DreamConfig {
    /// Manual Clone: `Box<dyn Dreamer>` is not `Clone` by design (hosts must
    /// explicitly reconstruct runners if they want to share configs). Dropping
    /// the runner field produces a config that still works for LLM-free
    /// primitives. Hosts that want to clone-and-share should wrap their
    /// runner in `Arc<dyn Dreamer>` and accept the extra indirection.
    fn clone(&self) -> Self {
        Self {
            idle_threshold_ms: self.idle_threshold_ms,
            dreaming_runner: None, // explicit choice: don't share trait objects
            run_id_salt: self.run_id_salt.clone(),
            auto_promote_safe: self.auto_promote_safe,
            quarantine_derived_promotions: self.quarantine_derived_promotions,
        }
    }
}

impl Default for DreamConfig {
    fn default() -> Self {
        Self {
            idle_threshold_ms: 600_000, // 10 minutes
            dreaming_runner: None,
            run_id_salt: String::new(),
            auto_promote_safe: false,
            quarantine_derived_promotions: true,
        }
    }
}

impl DreamConfig {
    /// Builder-style override: idle threshold.
    pub fn with_idle_threshold_ms(mut self, ms: u64) -> Self {
        self.idle_threshold_ms = ms;
        self
    }

    /// Builder-style override: LLM runner.
    pub fn with_dreamer(mut self, runner: Box<dyn Dreamer>) -> Self {
        self.dreaming_runner = Some(runner);
        self
    }

    /// Builder-style override: run-id salt (test-only typical).
    pub fn with_run_id_salt(mut self, salt: impl Into<String>) -> Self {
        self.run_id_salt = salt.into();
        self
    }

    /// Builder-style override: auto_promote_safe mode (TEC-18).
    pub fn with_auto_promote_safe(mut self, auto: bool) -> Self {
        self.auto_promote_safe = auto;
        self
    }

    /// Builder-style override: quarantine of derived promotions (T1b).
    pub fn with_quarantine_derived_promotions(mut self, quarantine: bool) -> Self {
        self.quarantine_derived_promotions = quarantine;
        self
    }
}

/// TrustGuard (NOT-05): Validate that an L3 axiom candidate has >= 2 corroborating episodes or verified provenance.
pub fn validate_axiom_trust_guard(
    corroboration_count: usize,
    verified_provenance: bool,
) -> Result<(), &'static str> {
    if corroboration_count >= 2 || verified_provenance {
        Ok(())
    } else {
        Err("TrustGuard: L3 axiom requires >= 2 corroborating episodes or verified provenance before promotion")
    }
}

// ── Public types ──────────────────────────────────────────────────────

/// One consolidation pass outcome (persisted under `dream/<s>/<run_id>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DreamRun {
    /// Stable 16-char hex identifier (uuid-v7 style; deterministic in tests).
    pub run_id: String,
    /// Session this run consolidated.
    pub session_id: String,
    /// Epoch ms when consolidation started.
    pub started_at_ms: u64,
    /// Epoch ms when consolidation ended.
    pub ended_at_ms: u64,
    /// Number of L1 records scanned (input set size).
    pub inputs_scanned: usize,
    /// IDs of every L1 record scanned when the run was created (sorted).
    ///
    /// Promotion scopes DELETEs to this set: a record added to `l1/<session>`
    /// **after** the run is left untouched (safe default). Runs persisted
    /// before VER-07 deserialize this as empty → their promotion never
    /// deletes (`#[serde(default)]` upgrade path).
    #[serde(default)]
    pub input_ids: Vec<String>,
    /// IDs of records marked as duplicates by [`merge_duplicates`].
    #[serde(default)]
    pub merged_ids: Vec<String>,
    /// Provenance records emitted by [`resolve_contradictions`].
    #[serde(default)]
    pub contradicted_ids: Vec<ContradictionProvenance>,
    /// Number of records whose relative dates were normalized.
    #[serde(default)]
    pub normalized_count: usize,
    /// Runner label (e.g. `"mock"`, `"gpt-4.1"`, `"sonnet-3.7"`). `"none"` when
    /// no LLM runner was injected (LLM-free primitive path).
    pub runner_label: String,
    /// The consolidated records the runner (or LLM-free path) produced. These
    /// live in `dream/<s>/<run_id>` and never replace the originals.
    #[serde(default)]
    pub consolidated: Vec<MemoryRecord>,
}

/// Metadata summary of one dream run (returned by [`list_dream_runs`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DreamRunMeta {
    pub run_id: String,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub inputs_scanned: usize,
    pub runner_label: String,
}

/// A group of L1 records that [`merge_duplicates`] identified as duplicates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    /// Hash key used to bucket the records (scene + lowercased content
    /// shingles — see [`merge_duplicates`]).
    pub bucket: String,
    /// IDs of every record in the bucket (≥ 2).
    pub record_ids: Vec<String>,
}

/// Result of normalizing one relative-date string to absolute ISO-8601.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedDate {
    /// The original fragment ("ayer", "hace 3 días", etc.).
    pub original: String,
    /// Absolute ISO-8601 wall-clock timestamp.
    pub absolute: String,
}

/// Context handed to the `Dreamer` trait when the host runs an LLM-driven
/// consolidation pass.
#[derive(Debug, Clone)]
pub struct DreamContext {
    pub session_id: String,
    pub now_ms: u64,
    pub config: DreamConfig,
}

/// Errors surfaced by the dream module.
#[derive(Debug, Error)]
pub enum ConsolidationError {
    #[error("dream store write failed: {0}")]
    Store(String),
    #[error("dream store read failed: {0}")]
    Read(String),
    #[error("dream runner failed: {0}")]
    Runner(String),
    #[error("invalid session id: {0}")]
    InvalidSessionId(String),
    #[error("promotion blocked by quality gate: {0}")]
    QualityGate(String),
}

// ── Public trait (LLM extension point) ────────────────────────────────

/// Host-extensible consolidation runner. Default implementations live in
/// `consolidate_session` (LLM-free path). Hosts that want sleep-time tiering
/// inject a runner via [`DreamConfig::with_dreamer`] — `MockDreamer` is
/// available under `cfg(test)` for deterministic testing.
pub trait Dreamer: Send + Sync {
    /// Short human-readable identifier (`"gpt-4.1"`, `"sonnet-3.7"`, …). The
    /// value is persisted on every [`DreamRun`] for auditability.
    fn label(&self) -> &str;

    /// Consolidate one batch of L1 records. Returns the consolidated view —
    /// duplicates merged, contradictions resolved, dates normalized. The
    /// caller writes the result to `dream/<s>/<run_id>`; the originals are
    /// never touched.
    fn consolidate(
        &self,
        records: Vec<MemoryRecord>,
        ctx: &DreamContext,
    ) -> Result<Vec<MemoryRecord>, String>;
}

// ── 1) detect_idle — pure clock check ────────────────────────────────

/// `true` when the agent has been idle for at least `threshold_ms`.
///
/// `now_ms` and `last_active_at_ms` are epoch milliseconds (injectable for
/// determinism). Default threshold: 10 min (see [`DreamConfig::default`]).
///
/// This is a **pure** function — no I/O, no timer, no async. Hosts (or the
/// pipeline worker, when wired in MEM-65) decide when to call it.
pub fn detect_idle(now_ms: u64, last_active_at_ms: u64, threshold_ms: u64) -> bool {
    now_ms.saturating_sub(last_active_at_ms) >= threshold_ms
}

// ── 2) merge_duplicates — hash-based, LLM-free ───────────────────────

/// Group records that share the same `(scene_name, content-shingle)` bucket.
///
/// "Duplicate residual" = a record that survived L1 dedup but is logically a
/// restatement of another. We bucket by `scene_name` + the first 64 chars of
/// the lowercased content (the *shingle*); groups of size ≥ 2 are returned.
///
/// Ponytail: O(n) hashmap, no LLM. Stronger semantic dedup lives in the
/// [`Dreamer::consolidate`] trait override.
pub fn merge_duplicates(records: &[MemoryRecord]) -> Vec<DuplicateGroup> {
    let mut buckets: HashMap<String, Vec<String>> = HashMap::new();
    for r in records {
        let bucket = bucket_key(&r.scene_name, &r.content);
        buckets.entry(bucket).or_default().push(r.id.clone());
    }
    buckets
        .into_iter()
        .filter(|(_, ids)| ids.len() >= 2)
        .map(|(bucket, record_ids)| DuplicateGroup { bucket, record_ids })
        .collect()
}

fn bucket_key(scene: &str, content: &str) -> String {
    let normalized = content.trim().to_lowercase();
    let shingle: String = normalized.chars().take(64).collect();
    let mut h = DefaultHasher::new();
    scene.hash(&mut h);
    shingle.hash(&mut h);
    format!("{:x}|{}", h.finish(), shingle)
}

// ── 3) resolve_contradictions — reuses MEM-60 mark_contradiction ─────

/// Scan a session's L1 records for contradictions and mark the losers.
///
/// Algorithm (LLM-free, deterministic):
///   1. Bucket by `scene_name`.
///   2. Inside each bucket, compare pairs of records with same `memory_type`.
///   3. If both have the same `scene_name` + same `memory_type` but
///      meaningfully-different `priority` *and* the newer record wins the
///      "current truth" test (priority > loser's, or equal priority + newer
///      `created_at`), mark the loser as superseded via MEM-60's
///      `mark_contradiction`. **We never mutate the caller's `Vec`; we
///      emit provenance records.** The caller persists the loser's updated
///      `superseded_by` field, NOT this function.
///
/// Why pass-through provenance only: `mark_contradiction` is applied to a
/// transient clone here. `consolidate_session` then stamps the dream-side
/// copies (see its "contradiction stamping" step) — `run.json` is the target
/// state, so `promote_dream_run` can apply it verbatim (idempotent). The
/// originals in `l1/<s>` keep `superseded_by = None` until an explicit
/// promotion.
pub fn resolve_contradictions(
    records: &[MemoryRecord],
    now_ms: u64,
) -> Vec<ContradictionProvenance> {
    let mut provenance = Vec::new();
    // Group by (scene_name, memory_type-as-str). We avoid HashMap<(String,
    // MemoryType), _> because MemoryType does not derive Hash (out of scope
    // to modify — pre-mortem discipline). The string key is the variant's
    // serde name (stable, collision-free across the 7 types).
    let mut by_scene_type: HashMap<(String, &'static str), Vec<&MemoryRecord>> = HashMap::new();
    for r in records {
        by_scene_type
            .entry((r.scene_name.clone(), memory_type_key(r.memory_type)))
            .or_default()
            .push(r);
    }
    for (_key, bucket) in by_scene_type {
        if bucket.len() < 2 {
            continue;
        }
        // Sort by priority desc, then created_at desc — winner = bucket[0].
        let mut sorted = bucket;
        sorted.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
        let winner = sorted[0];
        for loser in &sorted[1..] {
            // Same priority & same created_at → skip (can't decide, no LLM).
            if loser.priority == winner.priority && loser.created_at == winner.created_at {
                continue;
            }
            // Synthesize a transient clone to call mark_contradiction (we
            // discard the clone — we only want the provenance).
            let mut loser_clone = (*loser).clone();
            let p = mark_contradiction(&mut loser_clone, winner.id.clone(), now_ms);
            provenance.push(p);
        }
    }
    provenance
}

// ── 4) normalize_relative_dates — table-driven, LLM-free ─────────────

/// Normalize the `activity_start_time` (or any timestamp-shaped metadata field)
/// of a record from a relative phrase to an absolute ISO-8601 timestamp.
///
/// Recognized patterns (Spanish-first; extend by adding rows to the table):
///   - `ayer`     → anchor - 1 day
///   - `hoy`      → anchor
///   - `mañana`   → anchor + 1 day
///   - `anteayer` → anchor - 2 days
///   - `hace N (minuto|minutos|hora|horas|día|días|semana|semanas|mes|meses)`
///   - `hace N (min|h|hr|d|sem|mes)` (compact form)
///
/// `anchor_ms` is the wall-clock time the relative phrase is anchored to
/// (typically `now_ms`). Returns `Some(NormalizedDate)` when a known pattern
/// is matched, `None` otherwise (the caller decides whether to log/mutate).
pub fn normalize_relative_dates(record: &MemoryRecord, anchor_ms: u64) -> Option<NormalizedDate> {
    // Pull a candidate timestamp from the metadata.
    let raw = record
        .metadata
        .as_object()
        .and_then(|o| o.get("activity_start_time"))
        .and_then(|v| v.as_str())?;
    let trimmed = raw.trim().to_lowercase();
    let absolute = parse_relative(&trimmed, anchor_ms)?;
    Some(NormalizedDate {
        original: raw.to_string(),
        absolute,
    })
}

fn parse_relative(input: &str, anchor_ms: u64) -> Option<String> {
    const DAY: u64 = 86_400_000;
    let ms = match input {
        "ayer" => anchor_ms.checked_sub(DAY)?,
        "hoy" => anchor_ms,
        "mañana" => anchor_ms.checked_add(DAY)?,
        "anteayer" => anchor_ms.checked_sub(2 * DAY)?,
        s if s.starts_with("hace ") => {
            let rest = s.trim_start_matches("hace ").trim();
            let (n, unit_ms) = split_count_unit(rest)?;
            let n = n as i64;
            let delta_ms = (unit_ms as i64).checked_mul(n)?;
            let signed_anchor = anchor_ms as i64;
            (signed_anchor.checked_sub(delta_ms)?).max(0) as u64
        }
        _ => return None,
    };
    Some(millis_to_iso8601(ms))
}

fn split_count_unit(rest: &str) -> Option<(u64, u64)> {
    // Accepts both "3 días" and "3d" / "3 d" forms. Strategy: split the
    // numeric prefix from the rest; the rest is the unit (whitespace-
    // insensitive). Falls back to looking for the first digit-letter
    // boundary when no whitespace is present (compact form like "5h").
    let trimmed = rest.trim();
    let split_idx = trimmed.find(|c: char| !c.is_ascii_digit())?;
    let num_str = &trimmed[..split_idx];
    let unit_str = trimmed[split_idx..].trim().to_lowercase();
    let n: u64 = num_str.parse().ok()?;
    if n == 0 {
        return None;
    }
    let unit_ms = match unit_str.as_str() {
        "minuto" | "minutos" | "min" => 60_000,
        "hora" | "horas" | "h" | "hr" => 3_600_000,
        "día" | "días" | "d" => 86_400_000,
        "semana" | "semanas" | "sem" => 7 * 86_400_000,
        "mes" | "meses" => 30 * 86_400_000, // approx — same as MEM-60 cycle
        _ => return None,
    };
    Some((n, unit_ms))
}

/// Pure helper: epoch ms → `YYYY-MM-DDTHH:MM:SS.sssZ`. Mirrors
/// `crate::core::record::lifecycle::millis_to_iso8601` but is duplicated here
/// (private) to keep the dream module self-contained and avoid adding a
/// public re-export on MEM-60 for one consumer.
fn millis_to_iso8601(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let millis = ms % 1000;
    let days = total_seconds / 86400;
    let secs_of_day = total_seconds % 86400;
    let hour = (secs_of_day / 3600) as u8;
    let minute = ((secs_of_day % 3600) / 60) as u8;
    let second = (secs_of_day % 60) as u8;
    let z = days as i64 + 719_468;
    let era = if z >= 0 {
        z / 146_097
    } else {
        (z - 146_096) / 146_097
    };
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 {
        (mp + 3) as u8
    } else {
        (mp - 9) as u8
    };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, m, d, hour, minute, second, millis
    )
}

// ── Store layer — dream/<session>/<run_id> ───────────────────────────

/// Scan a session's L1 records (read-only over `l1/<session>`).
///
/// Returns a clone of every record from the recall view (quarantined records
/// excluded, SCH-05). This is the consolidation input set; promotion planning
/// uses `scan_session_records_for_promotion`, which sees quarantined
/// records too.
pub fn scan_session_records(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
) -> Result<Vec<MemoryRecord>, ConsolidationError> {
    if session_id.is_empty() {
        return Err(ConsolidationError::InvalidSessionId(
            "session_id must not be empty".into(),
        ));
    }
    read_session_records(db, session_id)
        .map_err(|e: L1Error| ConsolidationError::Read(e.to_string()))
}

/// Every record of `l1/<session>` for **promotion planning**, quarantined
/// records included.
///
/// A promotion can itself enter quarantine (T1b on a derived `ADD`), and the
/// quarantine is sticky until review. Planning against the recall view
/// (which excludes quarantined records, SCH-05) would make the promoted record
/// invisible, re-classify it as `ADD` on the next promote and rewrite it
/// forever (version bump each time) instead of converging to all-`NOOP`; the
/// supersede quality gate would also reject a target that exists but is held.
/// `DELETE` stays scoped to the run's `input_ids`, and `build_promotion` keeps
/// held records out of the plan: a record quarantined after the run is never
/// destroyed by a promotion.
fn scan_session_records_for_promotion(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
) -> Result<Vec<MemoryRecord>, ConsolidationError> {
    if session_id.is_empty() {
        return Err(ConsolidationError::InvalidSessionId(
            "session_id must not be empty".into(),
        ));
    }
    let namespace = l1_namespace(session_id);
    let mut records = Vec::new();
    let mut cursor = None;
    loop {
        let page = db
            .list(
                &namespace,
                vantadb::sdk::MemoryListOptions {
                    limit: 1000,
                    cursor,
                    include_quarantined: true,
                    ..Default::default()
                },
            )
            .map_err(|e| ConsolidationError::Read(e.to_string()))?;
        for record in page.records {
            // FIND-302: a sealed L1 envelope must be opened (or skipped when
            // cryptographically erased) before decoding — never turned into
            // `content` as ciphertext by the fallback below.
            let payload =
                match crate::core::record::l1_reader::decode_stored_payload(db, &record.payload) {
                    Ok(Some(payload)) => payload,
                    Ok(None) => continue,
                    Err(err) => return Err(ConsolidationError::Read(err.to_string())),
                };
            match serde_json::from_str::<MemoryRecord>(&payload) {
                Ok(mut mem) => {
                    // Same vector hygiene as the L1 reader (shared filter).
                    mem.vector = crate::core::record::l1_reader::usable_vector_filter(
                        record.vector.as_deref(),
                    );
                    records.push(mem);
                }
                // Same best-effort fallback as the L1 reader: a non-envelope
                // payload (document, ADR) still participates as a record.
                Err(_) => records.push(crate::core::record::l1_reader::sdk_to_memory_record(
                    vantadb::sdk::MemoryRecord {
                        payload: payload.into_owned(),
                        ..record
                    },
                )),
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    Ok(records)
}

/// Namespace for one dream run: `dream/<sanitized_session>/<run_id>`.
fn dream_namespace(session_id: &str, run_id: &str) -> String {
    format!(
        "dream/{}/{}",
        sanitize_component(session_id, 128, false),
        run_id
    )
}

/// Write a [`DreamRun`] to `dream/<session>/<run_id>`. The runner label and
/// the consolidated records are persisted as one JSON record (atomic write).
/// **The original L1 store is never touched.**
pub fn write_dream_run(
    db: &vantadb::sdk::Embedded,
    run: &DreamRun,
) -> Result<(), ConsolidationError> {
    let ns = dream_namespace(&run.session_id, &run.run_id);
    let payload = serde_json::to_string(run)
        .map_err(|e| ConsolidationError::Store(format!("serialize dream run: {e}")))?;
    // MGR-09: dream runs are audit artifacts and carry no TTL by policy — one
    // key per run, never expires on its own (see
    // `docs/dev/research/MGR-09-retention-policy.md`).
    // proof-of-write §4.2: dream declares plain-content provenance.
    let mut metadata = vantadb::sdk::MemoryMetadata::new();
    metadata.insert(
        vantadb::admission::CONTENT_KIND_KEY.to_string(),
        vantadb::sdk::Value::String("content".to_string()),
    );
    db.put(vantadb::sdk::MemoryInput {
        namespace: ns,
        key: "run.json".into(),
        payload,
        metadata,
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .map_err(|e| ConsolidationError::Store(format!("write dream run: {e}")))?;
    Ok(())
}

/// List every dream run for a session (metadata only — full payload loaded on
/// demand via [`load_dream_run`]).
///
/// Each run lives in its own namespace `dream/<session>/<run_id>`. We
/// enumerate via `Embedded::list_namespaces` (canonical scanner) and
/// load each `run.json` key. Corrupt entries are skipped (best-effort,
/// mirrors `load_active` from context_engine).
pub fn list_dream_runs(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
) -> Result<Vec<DreamRunMeta>, ConsolidationError> {
    let prefix = format!("dream/{}/", sanitize_component(session_id, 128, false));
    let all_ns = db
        .list_namespaces()
        .map_err(|e| ConsolidationError::Read(e.to_string()))?;
    let mut out = Vec::new();
    for ns in all_ns {
        if !ns.starts_with(&prefix) {
            continue;
        }
        // ns is "dream/<session>/<run_id>"; the key is "run.json".
        if let Some(rec) = db
            .get(&ns, "run.json")
            .map_err(|e| ConsolidationError::Read(e.to_string()))?
        {
            if let Ok(run) = serde_json::from_str::<DreamRun>(&rec.payload) {
                out.push(DreamRunMeta {
                    run_id: run.run_id,
                    started_at_ms: run.started_at_ms,
                    ended_at_ms: run.ended_at_ms,
                    inputs_scanned: run.inputs_scanned,
                    runner_label: run.runner_label,
                });
            }
        }
    }
    // Stable order for callers (deterministic tests + UI).
    out.sort_by(|a, b| a.run_id.cmp(&b.run_id));
    Ok(out)
}

/// Load the full [`DreamRun`] for inspection / replay.
pub fn load_dream_run(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
) -> Result<Option<DreamRun>, ConsolidationError> {
    let ns = dream_namespace(session_id, run_id);
    match db
        .get(&ns, "run.json")
        .map_err(|e| ConsolidationError::Read(e.to_string()))?
    {
        None => Ok(None),
        Some(rec) => match serde_json::from_str(&rec.payload) {
            Ok(run) => Ok(Some(run)),
            Err(e) => Err(ConsolidationError::Read(format!(
                "dream run {run_id} corrupt: {e}"
            ))),
        },
    }
}

/// Discard one dream run (deletes the `dream/<s>/<run_id>` namespace). Use
/// after review — original L1 store remains untouched.
pub fn discard_dream_run(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
) -> Result<(), ConsolidationError> {
    let ns = dream_namespace(session_id, run_id);
    db.delete(&ns, "run.json")
        .map_err(|e| ConsolidationError::Store(format!("discard dream run: {e}")))?;
    Ok(())
}

// ── Promotion — dry-run plan + real apply (VER-07) ────────────────────

/// One record-level operation in a [`PromotionPlan`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionOp {
    /// What the promotion does with the record.
    pub action: PromotionAction,
    /// Namespace the record lives in (`l1/<sanitized-session>`).
    pub namespace: String,
    /// Record key inside the namespace (the record id; sanitized on write).
    pub key: String,
    /// Why the operation exists (the diff reason).
    pub reason: PromotionReason,
}

/// Record-level action of a promotion plan. Wire form is UPPERCASE
/// (`ADD`/`UPDATE`/`DELETE`/`NOOP`) per the VER-07 contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PromotionAction {
    /// Record exists in the consolidated view but not in `l1/<session>`.
    Add,
    /// Record exists on both sides with different content.
    Update,
    /// Record was scanned by the run but dropped from the consolidated view.
    Delete,
    /// Record is identical on both sides (safe default).
    Noop,
}

/// Why a [`PromotionOp`] exists — the diff reason surfaced by the dry-run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionReason {
    /// `ADD`: the record is new in the consolidated view.
    New,
    /// `UPDATE`: content differs in fields other than supersede/metadata.
    Content,
    /// `UPDATE`: only metadata changed — typically `activity_start_time`
    /// normalized from a relative phrase.
    Normalize,
    /// `UPDATE`: the `superseded_by` pointer was set/changed.
    Supersede,
    /// `UPDATE`: the record is a merge participant (`DreamRun::merged_ids`).
    Merge,
    /// `DELETE`: the record was scanned and merged away from the view.
    Dedup,
    /// `NOOP`: identical on both sides.
    Unchanged,
}

/// Operation counters of a [`PromotionPlan`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionCounts {
    pub add: usize,
    pub update: usize,
    pub delete: usize,
    pub noop: usize,
}

impl PromotionCounts {
    /// Number of records an apply writes (add + update + delete).
    pub fn writes(&self) -> usize {
        self.add + self.update + self.delete
    }
}

/// Deterministic, record-level diff between a dream run and the current
/// `l1/<session>` state. Produced by `plan_promotion` (dry-run) and applied
/// by `promote_dream_run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionPlan {
    pub session_id: String,
    pub run_id: String,
    /// Ops in run order (consolidated-view order, then deletes sorted by key).
    pub ops: Vec<PromotionOp>,
}

impl PromotionPlan {
    /// Count the ops by action.
    pub fn counts(&self) -> PromotionCounts {
        let mut counts = PromotionCounts::default();
        for op in &self.ops {
            match op.action {
                PromotionAction::Add => counts.add += 1,
                PromotionAction::Update => counts.update += 1,
                PromotionAction::Delete => counts.delete += 1,
                PromotionAction::Noop => counts.noop += 1,
            }
        }
        counts
    }
}

/// Compute the promotion plan for one run **without touching
/// `l1/<session>`** (dry-run). Pure read + quality gate; deterministic (same
/// store + same run → identical plan).
///
/// The diff identity is `(namespace, key)` with `key = record id` (the L1
/// key). `NOOP` is the default for records equal on both sides; records added
/// to L1 after the run are not part of the plan at all (safe default).
pub fn plan_promotion(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
) -> Result<PromotionPlan, ConsolidationError> {
    build_promotion(db, session_id, run_id).map(|(plan, _run, _l1)| plan)
}

/// Shared builder for dry-run and apply: loads the run + current L1, derives
/// the ops (stable order) and enforces the quality gate. Returns the plan,
/// the loaded run — the apply path writes `run.consolidated` verbatim so
/// re-promoting an applied run converges to all-NOOP — and the L1 snapshot
/// (the apply path uses it as the vector fallback for UPDATE ops).
fn build_promotion(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
) -> Result<(PromotionPlan, DreamRun, Vec<MemoryRecord>), ConsolidationError> {
    let run = load_dream_run(db, session_id, run_id)?
        .ok_or_else(|| ConsolidationError::Read(format!("dream run {run_id} not found")))?;
    let l1 = scan_session_records_for_promotion(db, session_id)?;
    let namespace = l1_namespace(session_id);

    let mut consolidated_ids: HashSet<&str> = HashSet::new();
    for record in &run.consolidated {
        if !consolidated_ids.insert(record.id.as_str()) {
            return Err(ConsolidationError::QualityGate(format!(
                "duplicate key {} in consolidated view of run {run_id}",
                record.id
            )));
        }
    }
    let scanned: HashSet<&str> = run.input_ids.iter().map(String::as_str).collect();
    let l1_by_id: HashMap<&str, &MemoryRecord> = l1.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut ops: Vec<PromotionOp> = Vec::with_capacity(run.consolidated.len() + l1.len());
    for record in &run.consolidated {
        let (action, reason) = match l1_by_id.get(record.id.as_str()) {
            None => (PromotionAction::Add, PromotionReason::New),
            Some(current) => {
                if canonical_payload(record)? == canonical_payload(current)? {
                    (PromotionAction::Noop, PromotionReason::Unchanged)
                } else {
                    (
                        PromotionAction::Update,
                        classify_update(&run, record, current)?,
                    )
                }
            }
        };
        ops.push(PromotionOp {
            action,
            namespace: namespace.clone(),
            key: record.id.clone(),
            reason,
        });
    }

    // DELETE: records the run scanned but the consolidated view dropped
    // (dedup/merge outcome). Post-run additions — anything outside
    // `input_ids` — are left untouched. Sorted by key for determinism.
    //
    // A record held for quarantine review is skipped: the promotion scan sees
    // quarantined records (so a promoted-and-held record converges to NOOP),
    // but a hold is not a delete shield in reverse either — the plan keeps the
    // outcome of HEAD's recall-view plan. T4 (`quarantine_reject`) is the
    // audited destructive exit.
    let mut deletes: Vec<&MemoryRecord> = l1
        .iter()
        .filter(|r| scanned.contains(r.id.as_str()) && !consolidated_ids.contains(r.id.as_str()))
        .collect();
    deletes.sort_by(|a, b| a.id.cmp(&b.id));
    for record in deletes {
        let storage_key = sanitize_key(&record.id);
        // Fail closed: an unreadable stored state is not a licence to delete.
        match db.get(&namespace, &storage_key) {
            Ok(Some(stored)) if stored.quarantined_at_ms.is_some() => {
                tracing::debug!(
                    record_id = %record.id,
                    "dream promotion leaves a quarantined record out of the plan"
                );
                continue;
            }
            Err(e) => {
                tracing::debug!(
                    record_id = %record.id,
                    error = %e,
                    "dream promotion delete target unreadable; leaving it out of the plan"
                );
                continue;
            }
            _ => {}
        }
        ops.push(PromotionOp {
            action: PromotionAction::Delete,
            namespace: namespace.clone(),
            key: record.id.clone(),
            reason: PromotionReason::Dedup,
        });
    }

    // Quality gate (fail-closed): every supersede pointer must resolve in the
    // post-apply view = consolidated ∪ (L1 − deletes).
    let delete_ids: HashSet<&str> = ops
        .iter()
        .filter(|o| o.action == PromotionAction::Delete)
        .map(|o| o.key.as_str())
        .collect();
    for record in &run.consolidated {
        if let Some(target) = record.superseded_by.as_deref() {
            let in_view = consolidated_ids.contains(target);
            let survives_in_l1 = l1_by_id.contains_key(target) && !delete_ids.contains(target);
            if !in_view && !survives_in_l1 {
                return Err(ConsolidationError::QualityGate(format!(
                    "supersede target {target} of {} would not exist after promotion",
                    record.id
                )));
            }
        }
    }

    // TrustGuard defense (NOT-05): L3 axioms require >= 2 corroborating episodes or verified provenance
    for record in &run.consolidated {
        if record.memory_type == MemoryType::Persona {
            let verified = record
                .metadata
                .get("verified_provenance")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if record.source_message_ids.len() < 2 && !verified {
                let is_new_or_changed = match l1_by_id.get(record.id.as_str()) {
                    None => true,
                    Some(current) => canonical_payload(record)? != canonical_payload(current)?,
                };
                if is_new_or_changed && !record.source_message_ids.is_empty() {
                    return Err(ConsolidationError::QualityGate(format!(
                        "TrustGuard: L3 axiom/persona {} requires >= 2 corroborating episodes (found {}) or verified provenance before promotion",
                        record.id, record.source_message_ids.len()
                    )));
                }
            }
        }
    }

    Ok((
        PromotionPlan {
            session_id: session_id.to_string(),
            run_id: run_id.to_string(),
            ops,
        },
        run,
        l1,
    ))
}

/// Payload used for equality checks and L1 persistence: the `vector` field is
/// stripped because vectors live on the store node, not inside the payload
/// (mirrors `l1_writer::put_record`). Without the strip, a record read back
/// from L1 would compare unequal to the same record before persisting.
///
/// The Art. 50 provenance keys and the dream lineage declaration
/// ([`DERIVED_FROM_METADATA_KEY`]) are annotations of the consolidation, not
/// content: they never move a record between `NOOP` and `UPDATE`, so
/// re-promoting an applied run keeps converging to all-`NOOP` even when the
/// lineage lives only on the engine record (FIND-280).
///
/// Declared trade-off: a lineage-only edit is therefore `NOOP` (it is not
/// promoted), and an `Asserted` record that lost its parents cannot be
/// re-promoted to `Derived` by declaration alone.
fn canonical_payload(record: &MemoryRecord) -> Result<String, ConsolidationError> {
    let mut stripped = record.clone();
    stripped.vector = None;
    if let serde_json::Value::Object(map) = &mut stripped.metadata {
        map.remove("ai_generated");
        map.remove("synthesizer_model");
        map.remove("confidence_score");
        map.remove("prompt_hash");
        map.remove(DERIVED_FROM_METADATA_KEY);
        if map.is_empty() {
            stripped.metadata = serde_json::Value::Null;
        }
    }
    serde_json::to_string(&stripped)
        .map_err(|e| ConsolidationError::Store(format!("serialize record {}: {e}", record.id)))
}

/// Metadata key a [`Dreamer`] uses to declare the L1 parent record ids of a
/// consolidated record it synthesized (`{"derived_from": ["m_a", "m_b"]}`).
///
/// Declared, never inferred (V1/V4): the promotion only writes the record as
/// `Derived` when it carries this declaration, and a declaration whose parents
/// do not all resolve in `l1/<session>` degrades the write to `Asserted`
/// instead of failing it. Same lineage channel already used by the scene,
/// persona and profile writers (`l1_writer::declared_parents`).
///
/// Applied on `ADD` only (a record new in L1): an `UPDATE` keeps the class
/// already stored on the node (FIND-658), so a declaration on an existing
/// record never re-classifies or quarantines it.
pub const DERIVED_FROM_METADATA_KEY: &str = "derived_from";

/// Parent ids a consolidated record declares for itself, deduplicated in
/// declaration order (empty = no declared lineage).
fn declared_derived_from(record: &MemoryRecord) -> Vec<String> {
    let mut parents: Vec<String> = Vec::new();
    if let Some(items) = record
        .metadata
        .get(DERIVED_FROM_METADATA_KEY)
        .and_then(|v| v.as_array())
    {
        for item in items.iter().filter_map(|v| v.as_str()) {
            if !item.is_empty() && !parents.iter().any(|seen| seen == item) {
                parents.push(item.to_string());
            }
        }
    }
    parents
}

/// Resolve a declared lineage against the current `l1/<session>` state.
///
/// Parent ids are normalized to their **storage key** (`sanitize_key`, the key
/// `l1_writer` persists records under) before resolving and before being
/// returned: the core resolves `derived_from` entries verbatim against the
/// namespace, so a raw id with `/`, `:` or spaces would never match its record
/// (silent degradation to `Asserted`) or would leave a parent list that does
/// not address the stored keys.
///
/// `Some(parents)` only when every declared parent still exists: a partial set
/// would compute the derived score (V2) over the wrong parent set. Any
/// missing/unreadable parent ⇒ `None` (the write degrades to `Asserted`,
/// never fails).
fn resolvable_declared_parents(
    db: &vantadb::sdk::Embedded,
    namespace: &str,
    record: &MemoryRecord,
) -> Option<Vec<String>> {
    let mut parents: Vec<String> = Vec::new();
    for parent in declared_derived_from(record) {
        let storage_key = sanitize_key(&parent);
        if !parents.contains(&storage_key) {
            parents.push(storage_key);
        }
    }
    if parents.is_empty() {
        return None;
    }
    let all_present = parents
        .iter()
        .all(|parent| matches!(db.get(namespace, parent), Ok(Some(_))));
    if all_present {
        Some(parents)
    } else {
        tracing::debug!(
            record_id = %record.id,
            "declared dream lineage has parents missing from l1; degrading to asserted"
        );
        None
    }
}

/// Classify why an `UPDATE` exists (first match wins): supersede pointer >
/// metadata-only change (normalize) > merge participant > content.
fn classify_update(
    run: &DreamRun,
    dream: &MemoryRecord,
    current: &MemoryRecord,
) -> Result<PromotionReason, ConsolidationError> {
    if dream.superseded_by != current.superseded_by {
        return Ok(PromotionReason::Supersede);
    }
    let mut probe = dream.clone();
    probe.metadata = current.metadata.clone();
    if canonical_payload(&probe)? == canonical_payload(current)? {
        return Ok(PromotionReason::Normalize);
    }
    if run.merged_ids.iter().any(|id| id == &dream.id) {
        return Ok(PromotionReason::Merge);
    }
    Ok(PromotionReason::Content)
}

/// Apply a run's consolidated view to `l1/<session>` — the real promotion.
///
/// Computes the same plan as `plan_promotion` (quality gate included), then
/// applies it op by op: `ADD`/`UPDATE` are upserts by key (the record is
/// written verbatim — `run.json` is the target state; an `UPDATE` keeps the
/// node's current vector when the run copy carries none), `DELETE` removes
/// the key, `NOOP` skips. The apply is a **batch of idempotent upserts**, not
/// a global transaction: a crash mid-apply leaves a partially promoted L1 and
/// re-running converges (each re-run applies only the remaining diffs).
/// Re-promoting an already-applied run returns an all-`NOOP` plan and writes
/// nothing.
///
/// Uses [`DreamConfig::default`] (derived promotions quarantined, T1b ON).
/// Hosts that need other promotion policy call
/// [`promote_dream_run_with_config`].
pub fn promote_dream_run(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
) -> Result<PromotionPlan, ConsolidationError> {
    promote_dream_run_with_config(db, session_id, run_id, &DreamConfig::default())
}

/// [`promote_dream_run`] with an explicit [`DreamConfig`] for the promotion
/// policy (`quarantine_derived_promotions`, T1b).
pub fn promote_dream_run_with_config(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    run_id: &str,
    config: &DreamConfig,
) -> Result<PromotionPlan, ConsolidationError> {
    let (plan, run, l1) = build_promotion(db, session_id, run_id)?;
    let namespace = l1_namespace(session_id);
    let view: HashMap<&str, &MemoryRecord> = run
        .consolidated
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect();
    let current: HashMap<&str, &MemoryRecord> = l1.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut written = 0usize;
    let mut written_keys: HashSet<String> = HashSet::new();
    for op in &plan.ops {
        match op.action {
            PromotionAction::Add | PromotionAction::Update => {
                let record = view.get(op.key.as_str()).ok_or_else(|| {
                    ConsolidationError::Store(format!(
                        "promotion plan references missing consolidated record {}",
                        op.key
                    ))
                })?;
                let mut stripped = (*record).clone();
                let mut vector = stripped.vector.take();
                if op.action == PromotionAction::Update && vector.is_none() {
                    // The dream copy carries no vector (e.g. the node gained one
                    // after the run): keep the node's current vector instead of
                    // dropping it during promotion. Payload equality ignores
                    // vectors, so this is the only place one could be silently
                    // lost during promotion.
                    vector = current.get(op.key.as_str()).and_then(|r| r.vector.clone());
                }
                let storage_key = sanitize_key(&op.key);
                // FIND-658 (sibling of FIND-281): on `Update`, read the engine
                // record first so we preserve its stored `confidence`,
                // `confidence_class`, and `derived_from` lineage instead of
                // resetting to `Asserted` / `default_confidence()`.
                //
                // FIND-280: on `Add`, a record the Dreamer synthesized with a
                // declared lineage is written `Derived` (MGR-12 §3.4, V1) with
                // no declared score (D4b) and, by default, quarantined as a
                // derived promotion (T1b, ADR-046 §D5) so it is reviewed before
                // it can be recalled.
                let mut confidence_override = if op.action == PromotionAction::Update {
                    match db.get(&namespace, &storage_key) {
                        Ok(Some(stored)) => Some(preserved_confidence(db, &namespace, &stored)),
                        Ok(None) => None,
                        Err(e) => {
                            tracing::debug!(
                                record_id = %op.key,
                                error = %e,
                                "dream promotion target confidence unreadable; using default"
                            );
                            None
                        }
                    }
                } else {
                    None
                };
                let mut quarantine = None;
                if op.action == PromotionAction::Add {
                    if let Some(parents) = resolvable_declared_parents(db, &namespace, &stripped) {
                        confidence_override = Some(StoredConfidence {
                            class: ConfidenceClass::Derived,
                            score: None,
                            derived_from: Some(parents),
                        });
                        if config.quarantine_derived_promotions {
                            quarantine = Some(("derived_promotion", "system:dream_promote"));
                        }
                    }
                }
                // FIND-658 (sibling of MEMG-27): write-first UPSERT with
                // `DedupPolicy::Off` — never `db.delete` before `put_record`.
                // `FIND-190` (`src/storage/engine/insert.rs`) already invalidates
                // cached `Cold` nodes on overwrite, so an in-place upsert preserves
                // the pre-existing record on write failure and keeps version
                // lineage intact. `DedupPolicy::Off` prevents FastGate
                // `NoopReinforce` from silently swallowing promoted records
                // whose embeddings are >= 0.92 cosine to live targets.
                match put_record_with_options(
                    db,
                    &namespace,
                    &stripped,
                    vector.clone(),
                    confidence_override,
                    Some(DedupPolicy::Off),
                    quarantine,
                ) {
                    Ok(_) => {}
                    // FIND-280 pre-mortem: a parent deleted between the
                    // resolvability filter and the write must degrade the
                    // promotion to `Asserted`, never fail it (the rejected
                    // write committed nothing: V1 validation runs before any
                    // mutation).
                    Err(L1Error::Vanta(vantadb::error::Error::Validation {
                        ref field,
                        ref reason,
                    })) if field == "derived_from" && reason.contains("not found") => {
                        tracing::warn!(
                            record_id = %op.key,
                            "dream promotion parents vanished mid-write; degrading to asserted"
                        );
                        put_record_with_options(
                            db,
                            &namespace,
                            &stripped,
                            vector,
                            None,
                            Some(DedupPolicy::Off),
                            None,
                        )
                        .map_err(|e| ConsolidationError::Store(format!("promote upsert: {e}")))?;
                    }
                    Err(e) => {
                        return Err(ConsolidationError::Store(format!("promote upsert: {e}")))
                    }
                }
                written_keys.insert(storage_key);
                written += 1;
            }
            PromotionAction::Delete => {
                let storage_key = sanitize_key(&op.key);
                if !written_keys.contains(&storage_key) {
                    db.delete(&namespace, &storage_key)
                        .map_err(|e| ConsolidationError::Store(format!("promote delete: {e}")))?;
                    written += 1;
                }
            }
            PromotionAction::Noop => {}
        }
    }
    if written > 0 {
        tracing::info!(
            session = %session_id,
            run_id = %run_id,
            written,
            "dream promotion applied to l1"
        );
    }
    Ok(plan)
}

// ── TEC-18 autonomous gate ───────────────────────────────────────────

/// Priority bar of the autonomous promotion cascade (TEC-18).
///
/// A bar on [`mean_priority_score`], **not** on a calibrated confidence: a
/// record's `priority` is a host-declared 0..=100 weight, while the engine's
/// `confidence` lives on the stored node and never enters a [`DreamRun`].
/// Clearing the bar is necessary but not sufficient (see
/// [`auto_promotion_eligible`]).
const AUTO_PROMOTION_PRIORITY_BAR: f64 = 0.85;

/// Mean of `priority / 100` over a consolidated view.
///
/// Declared semantics (MGR-08): this is a **priority score**, not a
/// confidence. `metadata.confidence_score` is *written* by
/// [`consolidate_session`] from this same value (only when absent,
/// `or_insert`) and is never read back here. An empty view scores `1.0` by
/// choice ("nothing can be below the bar"); the `inputs_scanned > 0` guard in
/// [`auto_promotion_eligible`] is what stops an empty run.
fn mean_priority_score(records: &[MemoryRecord]) -> f64 {
    if records.is_empty() {
        return 1.0;
    }
    let sum_priority: i64 = records.iter().map(|r| r.priority as i64).sum();
    (sum_priority as f64) / (records.len() as f64 * 100.0)
}

/// TEC-18: whether a run may promote itself and cascade into skill extraction
/// without a human review.
///
/// Three conditions, all necessary: the run scanned at least one record, it
/// contradicted nothing (a supersede needs review), and its priority score
/// clears [`AUTO_PROMOTION_PRIORITY_BAR`].
fn auto_promotion_eligible(run: &DreamRun) -> bool {
    run.inputs_scanned > 0
        && run.contradicted_ids.is_empty()
        && mean_priority_score(&run.consolidated) >= AUTO_PROMOTION_PRIORITY_BAR
}

/// One-shot consolidation: scan → dedupe → resolve → normalize → (optional
/// LLM pass via runner) → persist to `dream/<s>/<run_id>`. Returns the
/// persisted [`DreamRun`].
///
/// Wired into the pipeline worker (`run_dream` / `TaskKind::Dream`). The
/// returned run is the promotion target: relative dates are normalized and
/// contradiction losers are stamped with `superseded_by` **on the dream-side
/// copies only** — `l1/<session>` stays byte-identical until an explicit
/// `promote_dream_run`.
pub fn consolidate_session(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
    now_ms: u64,
    last_active_at_ms: u64,
    config: &DreamConfig,
) -> Result<DreamRun, ConsolidationError> {
    if !detect_idle(now_ms, last_active_at_ms, config.idle_threshold_ms) {
        return Err(ConsolidationError::Runner(format!(
            "not idle: now_ms - last_active_at_ms = {}ms < threshold {}ms",
            now_ms.saturating_sub(last_active_at_ms),
            config.idle_threshold_ms
        )));
    }

    let started_at_ms = now_ms;
    let mut records = scan_session_records(db, session_id)?;
    let inputs_scanned = records.len();
    // Input set of this run: promotion scopes DELETEs to these ids so records
    // added to L1 after the run survive a stale promote (safe default).
    let mut input_ids: Vec<String> = records.iter().map(|r| r.id.clone()).collect();
    input_ids.sort();

    // Step 1: dedupe (LLM-free).
    let dupes = merge_duplicates(&records);
    let merged_ids: Vec<String> = dupes
        .iter()
        .flat_map(|g| g.record_ids.iter().cloned())
        .collect();

    // Step 2: contradictions (reuses MEM-60 — never mutates originals here).
    let provenance = resolve_contradictions(&records, now_ms);
    let contradicted_ids = provenance.clone();

    // Step 3: relative-date normalization (counts + sets metadata on the
    // dream-side copy only — the originals in `records` keep their raw
    // relative dates; this function never writes back to `l1/<s>`).
    let mut normalized_count = 0;
    for r in records.iter_mut() {
        if let Some(_normalized) = normalize_relative_dates(r, now_ms) {
            // Mark on the dream-side clone; the original l1 payload is
            // untouched (it still carries the raw "ayer" string).
            r.metadata = apply_normalized_meta(&r.metadata, &_normalized.absolute);
            normalized_count += 1;
        }
    }

    // Step 4: optional LLM-driven consolidation via the host's runner.
    let mut consolidated = match &config.dreaming_runner {
        Some(runner) => {
            let ctx = DreamContext {
                session_id: session_id.to_string(),
                now_ms,
                config: config.clone(),
            };
            runner
                .consolidate(records.clone(), &ctx)
                .map_err(ConsolidationError::Runner)?
        }
        None => records,
    };

    // Step 5: stamp the contradiction losers on the dream-side copies.
    // `run.json` is the promotion target state: `promote_dream_run` applies
    // the copies verbatim, which is what makes re-promote an all-NOOP pass.
    for p in &contradicted_ids {
        if let Some(loser) = consolidated.iter_mut().find(|r| r.id == p.old_key) {
            loser.superseded_by = Some(p.new_key.clone());
            loser.updated_at = millis_to_iso8601(now_ms);
        }
    }

    let run_id = generate_run_id(&config.run_id_salt, session_id, now_ms);
    let ended_at_ms = now_ms;
    let runner_label = config
        .dreaming_runner
        .as_ref()
        .map(|r| r.label().to_string())
        .unwrap_or_else(|| "none".into());

    let synthesizer_name = if let Some(r) = &config.dreaming_runner {
        r.label().to_string()
    } else {
        "heuristic:vanta-dream-v1".to_string()
    };

    for r in consolidated.iter_mut() {
        if !r.metadata.is_object() {
            r.metadata = serde_json::Value::Object(serde_json::Map::new());
        }
        if let serde_json::Value::Object(map) = &mut r.metadata {
            map.entry("ai_generated".to_string())
                .or_insert(serde_json::Value::Bool(true));
            map.entry("synthesizer_model".to_string())
                .or_insert(serde_json::Value::String(synthesizer_name.clone()));
            let conf = (r.priority as f32 / 100.0).clamp(0.0, 1.0);
            map.entry("confidence_score".to_string())
                .or_insert(serde_json::json!(conf));
            use sha2::Digest;
            let p_hash = format!(
                "{:x}",
                sha2::Sha256::digest(format!("{}:{}", session_id, r.content).as_bytes())
            );
            map.entry("prompt_hash".to_string())
                .or_insert(serde_json::Value::String(p_hash));
        }
    }

    let run = DreamRun {
        run_id: run_id.clone(),
        session_id: session_id.to_string(),
        started_at_ms,
        ended_at_ms,
        inputs_scanned,
        input_ids,
        merged_ids,
        contradicted_ids,
        normalized_count,
        runner_label,
        consolidated,
    };
    write_dream_run(db, &run)?;

    // MGR-07 D5: keep the staging skill history bounded with the core's own
    // retention constant and record the curation counters. Curation is
    // maintenance, not a run outcome: it never fails the dream.
    match curate_staged_skills(db, session_id, vantadb::skills::KEEP_RECENT) {
        Ok(report) => tracing::debug!(
            session = %session_id,
            skills = report.skills_scanned,
            pruned = report.pruned_versions,
            duplicates = report.duplicate_names,
            "staged skill curation"
        ),
        Err(err) => tracing::debug!(
            session = %session_id,
            error = %err,
            "staged skill curation skipped"
        ),
    }

    // MGR-15: keep `reflection/<session>/<run_id>` bounded with the same
    // shared retention constant (`KEEP_RECENT`). Best-effort maintenance:
    // never fails the dream run.
    match crate::core::reflection::prune_reflection_runs(
        db,
        session_id,
        vantadb::skills::KEEP_RECENT,
    ) {
        Ok(pruned) => tracing::debug!(
            session = %session_id,
            pruned_reflection_runs = pruned,
            "reflection run retention"
        ),
        Err(err) => tracing::warn!(
            session = %session_id,
            error = %err,
            "reflection run retention skipped"
        ),
    }

    // TEC-18: Continuous autonomous cascade (Dream -> Skill)
    // When auto_promote_safe is enabled and the run clears the gate (inputs
    // scanned, no contradictions, priority score >= 0.85), automatically
    // promote the dream run and trigger skill extraction. The gate is a
    // priority score, not a confidence (MGR-08, mean_priority_score).
    if config.auto_promote_safe
        && auto_promotion_eligible(&run)
        && promote_dream_run_with_config(db, session_id, &run.run_id, config).is_ok()
    {
        trigger_skill_extraction_cascade(db, session_id);
    }

    Ok(run)
}

fn trigger_skill_extraction_cascade(db: &vantadb::sdk::Embedded, session_id: &str) {
    let recorder = crate::core::conversation::L0Recorder::new(db.clone());
    if let Ok(messages) = recorder.read_messages(session_id) {
        let skill_messages: Vec<crate::core::skill::conversation_add::compressor::SkillMessage> =
            messages
                .into_iter()
                .map(|m| {
                    crate::core::skill::conversation_add::compressor::SkillMessage::new(
                        m.role.to_string(),
                        m.content,
                    )
                })
                .collect();
        if !skill_messages.is_empty() {
            let _ = crate::core::skill::conversation_add::trigger_archive_now(
                db,
                session_id,
                &skill_messages,
            );
        }
    }
}

/// Counters of one staging-skill curation pass (MGR-07 §3).
///
/// Curates the `skills_extract/{scope}` buffer the `SkillCoreSink` writes:
/// prunes each name's `_versions` chain past the retention window and measures
/// name-level duplicates by content hash. It never deletes a head, never
/// writes a skill (the sink stays the only writer) and never touches `l1/`.
#[derive(Debug, Default, PartialEq, Eq)]
struct StagedSkillCuration {
    /// Head records scanned in the scope.
    skills_scanned: usize,
    /// Version snapshots deleted beyond the retention window.
    pruned_versions: usize,
    /// Extra names whose head shares its content hash with another name
    /// (library drift: reported, never deleted).
    duplicate_names: usize,
}

/// Prune the staging skill history and measure name-level duplicates.
///
/// The buffer is a projection of the core registry, not a second model
/// (MGR-07 D1): it applies the SAME retention constant the core applies to
/// its version rows (`vantadb::skills::KEEP_RECENT`) with the SAME shape --
/// the head-equivalent snapshot (the newest one duplicates the head record
/// written by the sink) plus `keep_recent` historical snapshots. The head
/// record (`skills_extract/{scope}/{name}`) is never deleted; a second pass
/// over the same scope prunes 0.
///
/// Declared ceilings (MGR-07 D5): pruning bounds the history, so the oldest
/// retained snapshot's `prev_version_seq` may point at a pruned snapshot (the
/// "reconstruct every state" promise of `SkillVersion` becomes best-effort
/// after a prune); no snapshot cited by a pending promotion is protected yet
/// (vacuous until the promotion bridge exists); cursor entries are not pruned
/// here. The namespace shape mirrors `SkillCoreSink::versions_ns` -- the sink
/// stays the single writer, and a change there must be mirrored here.
///
/// ponytail: one page of 10 000 per namespace (same ceiling as the sink);
/// past it `skills_scanned`/`duplicate_names` are lower bounds. Add cursor
/// paging if a scope ever holds more.
fn curate_staged_skills(
    db: &vantadb::sdk::Embedded,
    scope: &str,
    keep_recent: usize,
) -> Result<StagedSkillCuration, SkillArchiveError> {
    debug_assert!(keep_recent > 0, "a zero window would erase the history");
    let skills_ns = format!("skills_extract/{}", sanitize_component(scope, 64, false));
    let page = db.list(
        &skills_ns,
        vantadb::sdk::MemoryListOptions {
            limit: 10_000,
            ..Default::default()
        },
    )?;
    let mut report = StagedSkillCuration::default();
    let mut names_by_hash: HashMap<u64, usize> = HashMap::new();
    for entry in page.records {
        let stored: StoredSkill = serde_json::from_str(&entry.payload)?;
        *names_by_hash.entry(stored.content_hash).or_default() += 1;
        report.skills_scanned += 1;

        let versions_ns = format!("{skills_ns}/_versions/{}", entry.key);
        let versions_page = db.list(
            &versions_ns,
            vantadb::sdk::MemoryListOptions {
                limit: 10_000,
                ..Default::default()
            },
        )?;
        let mut versions: Vec<(String, u64)> = versions_page
            .records
            .iter()
            .map(|v| {
                let version: SkillVersion = serde_json::from_str(&v.payload)?;
                Ok((v.key.clone(), version.version_seq))
            })
            .collect::<Result<_, serde_json::Error>>()?;
        versions.sort_by_key(|v| std::cmp::Reverse(v.1));
        // The newest snapshot duplicates the head record: keep it plus
        // `keep_recent` historical ones (the core's head + KEEP_RECENT shape).
        for (key, _) in versions.into_iter().skip(keep_recent + 1) {
            db.delete(&versions_ns, &key)?;
            report.pruned_versions += 1;
        }
    }
    report.duplicate_names = names_by_hash.values().map(|n| n.saturating_sub(1)).sum();
    Ok(report)
}

fn apply_normalized_meta(meta: &serde_json::Value, absolute: &str) -> serde_json::Value {
    let mut obj = meta
        .as_object()
        .cloned()
        .unwrap_or_else(serde_json::Map::new);
    obj.insert(
        "activity_start_time".into(),
        serde_json::Value::String(absolute.into()),
    );
    serde_json::Value::Object(obj)
}

/// Deterministic 16-char hex run-id. Tests pass a fixed `salt` + session_id +
/// `now_ms` and get the same id back. In production `salt` defaults to `""`
/// and the id is a v7-style timestamp-based id (16 hex chars from the ms +
/// a 4-char hash of the salt).
pub fn generate_run_id(salt: &str, session_id: &str, now_ms: u64) -> String {
    let mut h = DefaultHasher::new();
    salt.hash(&mut h);
    session_id.hash(&mut h);
    now_ms.hash(&mut h);
    let suffix = format!("{:016x}", h.finish());
    let ts = format!("{:08x}", now_ms & 0xFFFF_FFFF);
    let combined = format!("{ts}{suffix}");
    combined.chars().take(16).collect()
}

// ── Re-export convenience ────────────────────────────────────────────

// (no extra re-exports — `ContradictionProvenance` is re-exported above)

// ── Unit tests (RED → GREEN, inline) ─────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::abstractions::{MemoryType, SceneSegment};
    use serde_json::json;

    fn rec(id: &str, scene: &str, content: &str, priority: i32, created_at: &str) -> MemoryRecord {
        MemoryRecord {
            id: id.into(),
            content: content.into(),
            memory_type: MemoryType::Persona,
            priority,
            scene_name: scene.into(),
            source_message_ids: vec![],
            metadata: json!(null),
            timestamps: vec![],
            created_at: created_at.into(),
            updated_at: created_at.into(),
            version: 1,
            session_key: "s1".into(),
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

    // detect_idle

    #[test]
    fn detect_idle_true_when_threshold_reached() {
        assert!(detect_idle(700_000, 0, 600_000));
        assert!(detect_idle(700_000, 100_000, 600_000));
    }

    #[test]
    fn detect_idle_false_when_below_threshold() {
        assert!(!detect_idle(500_000, 0, 600_000));
        assert!(!detect_idle(700_000, 200_000, 600_000));
    }

    #[test]
    fn detect_idle_handles_saturating_sub_underflow() {
        // now_ms < last_active_at_ms (clock went backwards) — saturating to 0,
        // below any threshold → false (not idle yet).
        assert!(!detect_idle(100, 200, 600_000));
    }

    // merge_duplicates

    #[test]
    fn merge_duplicates_groups_records_with_same_shingle() {
        let r1 = rec(
            "m1",
            "ui",
            "user prefers dark mode",
            80,
            "2026-08-20T10:00:00.000Z",
        );
        let r2 = rec(
            "m2",
            "ui",
            "user prefers dark mode",
            80,
            "2026-08-20T10:05:00.000Z",
        );
        let r3 = rec(
            "m3",
            "ui",
            "user prefers light mode",
            80,
            "2026-08-20T10:06:00.000Z",
        );
        let groups = merge_duplicates(&[r1, r2, r3]);
        assert_eq!(groups.len(), 1, "only m1+m2 share the shingle");
        assert_eq!(groups[0].record_ids.len(), 2);
    }

    #[test]
    fn merge_duplicates_singletons_are_not_groups() {
        let r = rec(
            "m1",
            "ui",
            "user prefers dark mode",
            80,
            "2026-08-20T10:00:00.000Z",
        );
        assert!(merge_duplicates(&[r]).is_empty());
    }

    #[test]
    fn merge_duplicates_case_and_whitespace_insensitive() {
        let r1 = rec(
            "m1",
            "ui",
            "  User Prefers Dark Mode  ",
            80,
            "2026-08-20T10:00:00.000Z",
        );
        let r2 = rec(
            "m2",
            "ui",
            "user prefers dark mode",
            80,
            "2026-08-20T10:05:00.000Z",
        );
        let groups = merge_duplicates(&[r1, r2]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].record_ids.len(), 2);
    }

    // resolve_contradictions

    #[test]
    fn resolve_contradictions_marks_lower_priority_as_superseded() {
        let high = rec(
            "m_new",
            "ui",
            "user prefers dark mode",
            90,
            "2026-08-20T10:10:00.000Z",
        );
        let low = rec(
            "m_old",
            "ui",
            "user prefers dark mode",
            50,
            "2026-08-20T10:00:00.000Z",
        );
        let provenance = resolve_contradictions(&[high, low], 1_700_000_000_000);
        assert_eq!(provenance.len(), 1);
        assert_eq!(provenance[0].old_key, "m_old");
        assert_eq!(provenance[0].new_key, "m_new");
    }

    #[test]
    fn resolve_contradictions_no_op_when_priorities_match() {
        let a = rec("a", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        let b = rec("b", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        assert!(resolve_contradictions(&[a, b], 1_700_000_000_000).is_empty());
    }

    #[test]
    fn resolve_contradictions_skips_different_scenes() {
        let a = rec("a", "ui", "x", 90, "2026-08-20T10:00:00.000Z");
        let b = rec("b", "audio", "x", 50, "2026-08-20T10:00:00.000Z");
        // Different scenes → different buckets → no contradiction.
        assert!(resolve_contradictions(&[a, b], 1_700_000_000_000).is_empty());
    }

    // normalize_relative_dates

    #[test]
    fn normalize_relative_dates_handles_ayer() {
        let mut r = rec("m1", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        r.metadata = json!({ "activity_start_time": "ayer" });
        let n = normalize_relative_dates(&r, 1_700_000_000_000).unwrap();
        assert_eq!(n.original, "ayer");
        // 1 day earlier in ISO-8601.
        assert!(n.absolute.starts_with("2023-11-14") || n.absolute.starts_with("2023-11-13"));
    }

    #[test]
    fn normalize_relative_dates_handles_hace_3_dias() {
        let mut r = rec("m1", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        r.metadata = json!({ "activity_start_time": "hace 3 días" });
        let n = normalize_relative_dates(&r, 1_700_000_000_000).unwrap();
        assert_eq!(n.original, "hace 3 días");
        assert!(n.absolute.len() == 24);
    }

    #[test]
    fn normalize_relative_dates_handles_compact_form() {
        let mut r = rec("m1", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        r.metadata = json!({ "activity_start_time": "hace 5h" });
        let n = normalize_relative_dates(&r, 1_700_000_000_000).unwrap();
        assert!(n.absolute.len() == 24);
    }

    #[test]
    fn normalize_relative_dates_returns_none_for_unknown() {
        let r = rec("m1", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        assert!(normalize_relative_dates(&r, 1_700_000_000_000).is_none());
    }

    #[test]
    fn normalize_relative_dates_handles_hoy_and_manana() {
        let mut r = rec("m1", "ui", "x", 80, "2026-08-20T10:00:00.000Z");
        r.metadata = json!({ "activity_start_time": "hoy" });
        let n = normalize_relative_dates(&r, 1_700_000_000_000).unwrap();
        assert_eq!(n.absolute, millis_to_iso8601(1_700_000_000_000));

        r.metadata = json!({ "activity_start_time": "mañana" });
        let n = normalize_relative_dates(&r, 1_700_000_000_000).unwrap();
        assert_eq!(
            n.absolute,
            millis_to_iso8601(1_700_000_000_000 + 86_400_000)
        );
    }

    // generate_run_id determinism

    #[test]
    fn run_id_is_deterministic_for_same_inputs() {
        let a = generate_run_id("salt", "s1", 1_700_000_000_000);
        let b = generate_run_id("salt", "s1", 1_700_000_000_000);
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
    }

    #[test]
    fn run_id_changes_when_inputs_change() {
        let a = generate_run_id("salt", "s1", 1_700_000_000_000);
        let b = generate_run_id("salt", "s1", 1_700_000_000_001);
        assert_ne!(a, b);
    }

    // bucket_key determinism + shape

    #[test]
    fn bucket_key_includes_scene_and_shingle() {
        let a = bucket_key("ui", "user prefers dark mode");
        let b = bucket_key("ui", "user prefers dark mode");
        assert_eq!(a, b);
        assert!(a.contains("user prefers dark mode"));
        let c = bucket_key("audio", "user prefers dark mode");
        assert_ne!(a, c, "different scene → different bucket");
    }

    // consume-only reference for SceneSegment (silences dead_code)
    #[allow(dead_code)]
    fn _ref() -> SceneSegment {
        SceneSegment {
            scene_name: "x".into(),
            message_ids: vec![],
            memories: vec![],
        }
    }

    // MockDreamer — extension point test
    #[test]
    fn mock_dreamer_label_and_consolidate_round_trip() {
        struct IdentityDreamer;
        impl Dreamer for IdentityDreamer {
            fn label(&self) -> &str {
                "identity"
            }
            fn consolidate(
                &self,
                records: Vec<MemoryRecord>,
                _ctx: &DreamContext,
            ) -> Result<Vec<MemoryRecord>, String> {
                Ok(records)
            }
        }
        let d: Box<dyn Dreamer> = Box::new(IdentityDreamer);
        assert_eq!(d.label(), "identity");
        let records = vec![rec("a", "ui", "x", 80, "2026-08-20T10:00:00.000Z")];
        let ctx = DreamContext {
            session_id: "s1".into(),
            now_ms: 1_700_000_000_000,
            config: DreamConfig::default(),
        };
        let out = d.consolidate(records.clone(), &ctx).expect("identity");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "a");
    }

    // ── FIND-280: derived promotion + T1b quarantine ────────────────────

    fn open_db() -> vantadb::sdk::Embedded {
        vantadb::sdk::Embedded::open_with_config(vantadb::config::Config::in_memory())
            .expect("open in-memory db")
    }

    /// Seed one real L1 record whose payload is a [`MemoryRecord`]. The key is
    /// the storage key (`sanitize_key`), exactly like `l1_writer` persists it.
    fn seed_l1(db: &vantadb::sdk::Embedded, session: &str, id: &str) {
        let record = rec(
            id,
            "ui",
            &format!("content {id}"),
            80,
            "2026-08-20T10:00:00.000Z",
        );
        db.put(vantadb::sdk::MemoryInput {
            namespace: l1_namespace(session),
            key: sanitize_key(id),
            payload: serde_json::to_string(&record).expect("serialize"),
            ..Default::default()
        })
        .expect("seed l1");
    }

    /// Dreamer that appends one synthesized record declaring `parents`.
    struct LineageDreamer {
        parents: Vec<String>,
    }

    impl Dreamer for LineageDreamer {
        fn label(&self) -> &str {
            "lineage"
        }
        fn consolidate(
            &self,
            mut records: Vec<MemoryRecord>,
            _ctx: &DreamContext,
        ) -> Result<Vec<MemoryRecord>, String> {
            let mut child = records
                .first()
                .cloned()
                .ok_or_else(|| "no inputs".to_string())?;
            child.id = "m_child".into();
            child.content = "synthesis of the session".into();
            child.metadata = json!({ DERIVED_FROM_METADATA_KEY: self.parents });
            records.push(child);
            Ok(records)
        }
    }

    fn run_with_lineage(
        db: &vantadb::sdk::Embedded,
        session: &str,
        parents: &[&str],
        config: DreamConfig,
    ) -> DreamRun {
        let dreamer = LineageDreamer {
            parents: parents.iter().map(|p| p.to_string()).collect(),
        };
        let config = config
            .with_run_id_salt("find280")
            .with_dreamer(Box::new(dreamer));
        consolidate_session(db, session, 1_000_000, 0, &config).expect("consolidate")
    }

    #[test]
    fn derived_promotion_is_quarantined_with_declared_lineage() {
        let db = open_db();
        let session = "sess-280";
        seed_l1(&db, session, "m_p1");
        seed_l1(&db, session, "m_p2");
        let run = run_with_lineage(&db, session, &["m_p1", "m_p2"], DreamConfig::default());

        let plan = promote_dream_run(&db, session, &run.run_id).expect("promote");
        assert!(
            plan.ops
                .iter()
                .any(|op| op.action == PromotionAction::Add && op.key == "m_child"),
            "the synthesized record is an ADD"
        );

        let stored = db
            .get(&l1_namespace(session), "m_child")
            .expect("get promoted")
            .expect("promoted record");
        assert_eq!(stored.confidence_class, ConfidenceClass::Derived);
        assert_eq!(
            stored.derived_from,
            vec!["m_p1".to_string(), "m_p2".to_string()]
        );
        assert_eq!(
            stored.quarantine_reason.as_deref(),
            Some("derived_promotion"),
            "T1b default ON"
        );
        assert_eq!(
            stored.quarantined_by.as_deref(),
            Some("system:dream_promote")
        );
        assert!(stored.quarantined_at_ms.is_some());
        assert!(stored.quarantine_review_due_ms.is_some());

        // Convergence while the record is HELD: the promotion plan must see
        // quarantined records, or it would re-classify the promoted key as ADD
        // and rewrite it (version bump) on every promote. The plan is
        // all-NOOP and L1 stays byte-identical, gate ON, no review yet.
        let again = promote_dream_run(&db, session, &run.run_id).expect("re-promote");
        assert_eq!(
            again.counts().writes(),
            0,
            "second apply converges to all-NOOP (lineage excluded from the diff): {:?}",
            again.ops
        );
        let after = db
            .get(&l1_namespace(session), "m_child")
            .expect("get")
            .expect("record");
        assert_eq!(after.version, stored.version, "no rewrite while held");
        assert_eq!(after.updated_at_ms, stored.updated_at_ms);
        assert_eq!(after.quarantined_at_ms, stored.quarantined_at_ms);

        // T2 is the documented exit; after the review it still converges.
        db.quarantine_promote(&l1_namespace(session), "m_child")
            .expect("review promotes the quarantined record");
        let reviewed = promote_dream_run(&db, session, &run.run_id).expect("re-promote");
        assert_eq!(reviewed.counts().writes(), 0);
    }

    #[test]
    fn legacy_run_json_replays_with_serde_defaults() {
        // A run.json written before the optional fields existed (no input_ids,
        // merged_ids, contradicted_ids, normalized_count nor consolidated)
        // deserializes and promotes as an empty plan: the replay contract.
        let db = open_db();
        let session = "sess-280-replay";
        let legacy = r#"{"run_id":"run-legacy","session_id":"sess-280-replay",
            "started_at_ms":1,"ended_at_ms":2,"inputs_scanned":0,
            "runner_label":"none","consolidated":[]}"#;
        db.put(vantadb::sdk::MemoryInput {
            namespace: dream_namespace(session, "run-legacy"),
            key: "run.json".into(),
            payload: legacy.into(),
            ..Default::default()
        })
        .expect("seed legacy run.json");

        let run = load_dream_run(&db, session, "run-legacy")
            .expect("load")
            .expect("legacy run parses");
        assert!(run.input_ids.is_empty());
        assert!(run.consolidated.is_empty());
        let plan = promote_dream_run(&db, session, "run-legacy").expect("promote");
        assert_eq!(plan.counts().writes(), 0);
    }

    #[test]
    fn derived_promotion_resolves_parents_by_storage_key() {
        // L1 records are persisted under `sanitize_key(id)`; a declared parent
        // with `/` or `:` must resolve to its storage key (and be persisted as
        // one), not degrade silently.
        let db = open_db();
        let session = "sess-280-sanitize";
        seed_l1(&db, session, "m:weird/parent");
        assert_eq!(sanitize_key("m:weird/parent"), "m_weird_parent");

        let run = run_with_lineage(&db, session, &["m:weird/parent"], DreamConfig::default());
        promote_dream_run(&db, session, &run.run_id).expect("promote");
        let stored = db
            .get(&l1_namespace(session), "m_child")
            .expect("get")
            .expect("record");
        assert_eq!(stored.confidence_class, ConfidenceClass::Derived);
        assert_eq!(stored.derived_from, vec!["m_weird_parent".to_string()]);
        assert!(stored.quarantined_at_ms.is_some());
    }

    #[test]
    fn derived_promotion_without_gate_is_not_quarantined() {
        let db = open_db();
        let session = "sess-280-off";
        seed_l1(&db, session, "m_p1");
        let config = DreamConfig::default().with_quarantine_derived_promotions(false);
        let run = run_with_lineage(&db, session, &["m_p1"], config.clone());

        promote_dream_run_with_config(&db, session, &run.run_id, &config).expect("promote");
        let stored = db
            .get(&l1_namespace(session), "m_child")
            .expect("get")
            .expect("record");
        assert_eq!(stored.confidence_class, ConfidenceClass::Derived);
        assert_eq!(stored.derived_from, vec!["m_p1".to_string()]);
        assert!(
            stored.quarantined_at_ms.is_none(),
            "gate OFF promotes without quarantine"
        );
        assert_eq!(stored.quarantine_reason, None);
    }

    #[test]
    fn derived_promotion_with_missing_parent_degrades_to_asserted() {
        let db = open_db();
        let session = "sess-280-missing";
        seed_l1(&db, session, "m_p1");
        // `m_ghost` does not exist: a partial parent set would compute the
        // score over the wrong set (V2), so the write degrades entirely.
        let run = run_with_lineage(&db, session, &["m_p1", "m_ghost"], DreamConfig::default());

        promote_dream_run(&db, session, &run.run_id).expect("promotion never fails on lineage");
        let stored = db
            .get(&l1_namespace(session), "m_child")
            .expect("get")
            .expect("record");
        assert_eq!(stored.confidence_class, ConfidenceClass::Asserted);
        assert!(stored.derived_from.is_empty());
        assert!(stored.quarantined_at_ms.is_none());
    }

    #[test]
    fn promotion_without_declared_lineage_stays_asserted() {
        let db = open_db();
        let session = "sess-280-plain";
        seed_l1(&db, session, "m_p1");
        let run = run_with_lineage(&db, session, &[], DreamConfig::default());

        promote_dream_run(&db, session, &run.run_id).expect("promote");
        let stored = db
            .get(&l1_namespace(session), "m_child")
            .expect("get")
            .expect("record");
        assert_eq!(stored.confidence_class, ConfidenceClass::Asserted);
        assert!(stored.derived_from.is_empty());
        assert!(stored.quarantined_at_ms.is_none());
    }

    #[test]
    fn promotion_never_deletes_a_record_quarantined_after_the_run() {
        struct DropDreamer;
        impl Dreamer for DropDreamer {
            fn label(&self) -> &str {
                "drop"
            }
            fn consolidate(
                &self,
                records: Vec<MemoryRecord>,
                _ctx: &DreamContext,
            ) -> Result<Vec<MemoryRecord>, String> {
                // Dedup outcome: the record disappears from the view.
                Ok(records.into_iter().filter(|r| r.id != "m_drop").collect())
            }
        }
        let db = open_db();
        let session = "sess-280-del";
        seed_l1(&db, session, "m_keep");
        seed_l1(&db, session, "m_drop");
        let config = DreamConfig::default()
            .with_run_id_salt("drop")
            .with_dreamer(Box::new(DropDreamer));
        let run = consolidate_session(&db, session, 1_000_000, 0, &config).expect("consolidate");

        // The hold arrives AFTER the run: the record is in `input_ids` and in
        // the (quarantine-inclusive) promotion scan, but it is under review.
        db.quarantine_apply(&l1_namespace(session), "m_drop", Some("policy_match"))
            .expect("hold after run");

        let plan = promote_dream_run(&db, session, &run.run_id).expect("promote");
        assert!(
            !plan
                .ops
                .iter()
                .any(|op| op.action == PromotionAction::Delete && op.key == "m_drop"),
            "a held record is never a delete target: {:?}",
            plan.ops
        );
        assert!(db
            .get(&l1_namespace(session), "m_drop")
            .expect("get")
            .is_some());
    }

    // ── MGR-07: staged skill curation ──

    fn cand(
        name: &str,
        content: &str,
    ) -> crate::core::skill::skill_extractor::ExtractedSkillCandidate {
        crate::core::skill::skill_extractor::ExtractedSkillCandidate {
            action: "create".into(),
            name: name.into(),
            description: format!("desc {name}"),
            content: content.into(),
        }
    }

    /// Write `count` distinct versions of `(scope, name)` through the real sink.
    fn seed_skill_versions(db: &vantadb::sdk::Embedded, scope: &str, name: &str, count: usize) {
        let sink = crate::core::skill::conversation_add::SkillCoreSink::new(db);
        for i in 0..count {
            sink.apply_candidates(
                scope,
                &format!("task-{name}-{i}"),
                &[cand(name, &format!("body {i}"))],
                (i as u64 + 1) * 100,
            )
            .expect("apply candidate");
        }
    }

    #[test]
    fn curation_prunes_versions_past_the_window_and_preserves_the_head() {
        let db = open_db();
        let scope = "agent-curate";
        seed_skill_versions(&db, scope, "alpha", 6);

        let report = curate_staged_skills(&db, scope, 3).expect("curate");
        assert_eq!(report.skills_scanned, 1);
        assert_eq!(report.pruned_versions, 2);
        assert_eq!(report.duplicate_names, 0);

        let sink = crate::core::skill::conversation_add::SkillCoreSink::new(&db);
        let versions = sink.list_skill_versions(scope, "alpha").expect("versions");
        assert_eq!(
            versions.len(),
            4,
            "head-equivalent + KEEP_RECENT history survives"
        );
        assert_eq!(versions.first().expect("oldest").version_seq, 3);
        assert_eq!(versions.last().expect("latest").version_seq, 6);
        let head = sink
            .read_skill(scope, "alpha")
            .expect("head")
            .expect("exists");
        assert_eq!(head.content, "body 5", "the head is never pruned");

        let again = curate_staged_skills(&db, scope, 3).expect("curate again");
        assert_eq!(again.pruned_versions, 0, "idempotent");
    }

    #[test]
    fn curation_reports_duplicate_names_without_deleting_them() {
        let db = open_db();
        let scope = "agent-dups";
        seed_skill_versions(&db, scope, "alpha", 1);
        seed_skill_versions(&db, scope, "beta", 1); // same body => same hash

        let report = curate_staged_skills(&db, scope, 3).expect("curate");
        assert_eq!(report.skills_scanned, 2);
        assert_eq!(
            report.duplicate_names, 1,
            "beta is an extra name for alpha's content"
        );
        assert_eq!(report.pruned_versions, 0);

        let sink = crate::core::skill::conversation_add::SkillCoreSink::new(&db);
        assert!(sink.read_skill(scope, "alpha").expect("read a").is_some());
        assert!(
            sink.read_skill(scope, "beta").expect("read b").is_some(),
            "competition measures, never deletes"
        );
    }

    #[test]
    fn curation_of_an_empty_scope_reports_zeros() {
        let db = open_db();
        assert_eq!(
            curate_staged_skills(&db, "nobody", 3).expect("curate"),
            StagedSkillCuration::default()
        );
    }

    #[test]
    fn consolidate_session_curates_the_staging_history() {
        let db = open_db();
        let session = "sess-mgr07";
        seed_skill_versions(&db, session, "gamma", 6);

        consolidate_session(&db, session, 1_000_000, 0, &DreamConfig::default())
            .expect("consolidate");

        let sink = crate::core::skill::conversation_add::SkillCoreSink::new(&db);
        assert_eq!(
            sink.list_skill_versions(session, "gamma")
                .expect("versions")
                .len(),
            4,
            "the dream pass applies the retention window"
        );
    }

    // ── MGR-08: the TEC-18 gate is a priority score, not confidence ──

    /// One run over `records`, optionally carrying a contradiction.
    fn run_fixture(records: Vec<MemoryRecord>, contradicted: bool) -> DreamRun {
        DreamRun {
            run_id: "mgr08-run".into(),
            session_id: "s".into(),
            started_at_ms: 0,
            ended_at_ms: 0,
            inputs_scanned: records.len(),
            input_ids: records.iter().map(|r| r.id.clone()).collect(),
            merged_ids: vec![],
            contradicted_ids: if contradicted {
                vec![ContradictionProvenance {
                    namespace: "l1/s".into(),
                    old_key: "a".into(),
                    new_key: "b".into(),
                    recorded_at_ms: 0,
                }]
            } else {
                vec![]
            },
            normalized_count: 0,
            runner_label: "none".into(),
            consolidated: records,
        }
    }

    #[test]
    fn mean_priority_score_averages_priority_and_ignores_metadata_confidence() {
        let mut high = rec("m_hi", "ui", "a", 90, "2026-08-20T10:00:00.000Z");
        high.metadata = json!({ "confidence_score": 0.0 });
        let mut low = rec("m_lo", "ui", "b", 40, "2026-08-20T10:00:00.000Z");
        low.metadata = json!({ "confidence_score": 1.0 });

        let score = mean_priority_score(&[high, low]);
        assert!(
            (score - 0.65).abs() < 1e-9,
            "mean of priority/100 (0.90, 0.40), never metadata.confidence_score: {score}"
        );
    }

    #[test]
    fn mean_priority_score_of_an_empty_view_is_one() {
        // Declared choice: an empty view cannot sit below the bar. What stops
        // a promotion of an empty run is the `inputs_scanned > 0` guard.
        assert_eq!(mean_priority_score(&[]), 1.0);
    }

    #[test]
    fn auto_promotion_requires_inputs_no_contradictions_and_the_priority_bar() {
        let at = |p: i32| rec("m", "ui", "x", p, "2026-08-20T10:00:00.000Z");

        assert!(
            auto_promotion_eligible(&run_fixture(vec![at(85)], false)),
            "0.85 clears the bar (inclusive)"
        );
        assert!(
            !auto_promotion_eligible(&run_fixture(vec![at(84)], false)),
            "0.84 is below the bar"
        );
        assert!(
            !auto_promotion_eligible(&run_fixture(vec![at(90)], true)),
            "a contradiction blocks the autonomous cascade"
        );
        assert!(
            !auto_promotion_eligible(&run_fixture(vec![], false)),
            "an empty run never promotes"
        );
    }

    /// The call site, not just the predicate: with `auto_promote_safe`, a run
    /// that clears the gate is promoted (the normalized date lands in L1);
    /// without it the identical run leaves L1 untouched.
    #[test]
    fn auto_promote_safe_applies_the_run_only_when_the_gate_clears() {
        let session = "sess-mgr08-auto";
        let seed_dated = |db: &vantadb::sdk::Embedded| {
            let mut dated = rec("m1", "ui", "wake-up signal", 90, "2026-08-20T10:00:00.000Z");
            dated.metadata = json!({ "activity_start_time": "ayer" });
            db.put(vantadb::sdk::MemoryInput {
                namespace: l1_namespace(session),
                key: "m1".into(),
                payload: serde_json::to_string(&dated).expect("serialize"),
                ..Default::default()
            })
            .expect("seed");
        };
        let stored_date = |db: &vantadb::sdk::Embedded| -> String {
            let stored = db
                .get(&l1_namespace(session), "m1")
                .expect("get")
                .expect("m1");
            let payload: MemoryRecord = serde_json::from_str(&stored.payload).expect("l1 payload");
            payload
                .metadata
                .as_object()
                .and_then(|o| o.get("activity_start_time"))
                .and_then(|v| v.as_str())
                .expect("date")
                .to_string()
        };

        // Gate ON: priority 90 => 0.90 >= 0.85, no contradictions, inputs > 0.
        let db = open_db();
        seed_dated(&db);
        let config = DreamConfig::default()
            .with_run_id_salt("mgr08-auto-on")
            .with_auto_promote_safe(true);
        consolidate_session(&db, session, 1_700_000_000_000, 0, &config).expect("consolidate");
        let promoted = stored_date(&db);
        assert_ne!(promoted, "ayer", "the run was promoted into l1");
        assert_eq!(promoted.len(), 24, "absolute ISO-8601: {promoted}");

        // Control, gate OFF: the identical run is written but not applied.
        let db = open_db();
        seed_dated(&db);
        let config = DreamConfig::default().with_run_id_salt("mgr08-auto-off");
        consolidate_session(&db, session, 1_700_000_000_000, 0, &config).expect("consolidate");
        assert_eq!(
            stored_date(&db),
            "ayer",
            "no auto-promotion without the flag"
        );
    }
}
