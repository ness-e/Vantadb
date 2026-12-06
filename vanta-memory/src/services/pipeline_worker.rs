//! Pipeline worker (autonomous memory pipeline `MC/services/pipeline-worker.ts`, single
//! process — MEM-16).
//!
//! Consumes prioritized tasks from the state backend, serializes per-session
//! work through TTL locks, retries failures and dead-letters exhausted tasks.
//! `MemoryTaskHandler` wires the task kinds to the existing pipeline
//! modules: L0 capture (`l0_recorder`) → L1 extraction + dedup
//! (`l1_extractor`/`l1_dedup`, or the fused single-call `l1_batch` when the
//! handler opts in via `MemoryTaskHandler::with_use_batch`) → L2 scenes
//! (`scene_extractor`) → L3 persona (`persona_trigger`/`persona_generator`)
//! → idle consolidation (`dream::consolidate_session` on `TaskKind::Dream`),
//! with counters tracked in the
//! [`Checkpoint`](crate::utils::checkpoint::Checkpoint).
//!
//! Not ported from Vanta memory engine: Prometheus metrics (single-process scope).
//! Multi-worker pending recovery (`claimStaleTasks`) IS ported (MEM-66):
//! see `PipelineWorker::reclaim_stale` and the claim API on
//! `LocalStateBackend`.

use std::time::Instant;

use crate::context_engine::{
    assemble_with_recall, load_active, record_compaction_report, AssembleConfig, ChatMessage,
    ChatRole, DbSpillSink, PersistedCompactionReport, SpillSink, SpillStorage, TokenEstimator,
};
use crate::core::abstractions::LlmRunner;
use crate::core::conversation::{L0Message, L0Recorder, L0Role};
use crate::core::dream::{consolidate_session, detect_idle, DreamConfig};
use crate::core::hooks::{perform_auto_recall, AutoRecallParams, RecallConfig};
use crate::core::persona::{
    evaluate_persona_trigger, generate_persona, get_persona, has_persona_body,
    PersonaGenerateParams,
};
use crate::core::prompts::l1_extraction::{epoch_ms_to_rfc3339, PromptMode};
use crate::core::record::{
    apply_dedup_batch, extract_dedup_batch, extract_l1_segments, read_active_session_records,
    read_session_records, run_l1_dedup, L1DedupConfig, L1ExtractorConfig,
};
use crate::core::scene::{extract_scenes_with_llm, list_scenes, SceneMemoryInput};
use crate::core::state::{TaskKind, TaskPayload};
use crate::offload::state_manager::OffloadStateManager;
use crate::utils::checkpoint::CheckpointManager;
use crate::utils::local_backend::LocalStateBackend;
use crate::utils::managed_timer::Clock;
use crate::utils::sanitize::sanitize_key;

/// Handles one task. Errors are retryable; after `max_retries` the task is
/// dead-lettered.
pub trait TaskHandler {
    /// Process one task. `Err` schedules a retry.
    fn handle(&mut self, task: &TaskPayload) -> Result<(), String>;
}

/// Worker configuration.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    /// Attempts per task before dead-lettering (total runs = max_retries).
    pub max_retries: u32,
    /// Per-session lock TTL in ms.
    pub lock_ttl_ms: u64,
    /// Max tasks consumed per [`PipelineWorker::run_once`].
    pub batch_size: usize,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            lock_ttl_ms: 60_000,
            batch_size: 8,
        }
    }
}

/// One dead-lettered task with its last error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadLetterEntry {
    pub task: TaskPayload,
    pub error: String,
}

/// Run statistics of one [`PipelineWorker::run_once`] pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunStats {
    pub processed: usize,
    pub failed: usize,
    pub skipped_locked: usize,
}

/// Per-layer latency telemetry snapshot emitted by `MemoryTaskHandler`.
///
/// `MEM-65`: `MEM-34` covered only the core count metrics; per-layer wall-clock
/// latency (L1 extraction, L2 scene grouping, L3 persona generation, post-L3
/// recall+context assembly) was missing. The snapshot fields are tagged on
/// `tracing` events so existing subscribers pick them up at no extra cost
/// (zero-allocation when the layer is filtered out).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayerTelemetry {
    /// Last L1 phase latency in milliseconds (extraction + dedup + write).
    pub l1_latency_ms: u64,
    /// Last L2 phase latency in milliseconds (scene extraction).
    pub l2_latency_ms: u64,
    /// Last L3 phase latency in milliseconds (persona trigger + generation).
    pub l3_latency_ms: u64,
    /// Last post-L3 context-assembly latency (compress → MMD → recall).
    /// Includes the recall vector search inside `assemble_with_recall`.
    pub recall_latency_ms: u64,
}

impl LayerTelemetry {
    /// Emit a `tracing::debug!` event for one layer's latency. Kept as a
    /// method so external hosts can re-emit a snapshot they stored earlier
    /// (e.g. when polling `MemoryTaskHandler::telemetry()` between passes).
    pub fn emit(&self, session_id: &str, kind: &str) {
        let latency_ms = match kind {
            "L1" => self.l1_latency_ms,
            "L2" => self.l2_latency_ms,
            "L3" => self.l3_latency_ms,
            "recall" => self.recall_latency_ms,
            other => {
                tracing::warn!(
                    session_id,
                    kind = other,
                    "unknown layer telemetry kind; ignoring"
                );
                return;
            }
        };
        tracing::debug!(
            target: "vanta_memory::telemetry",
            session = %session_id,
            layer = %kind,
            latency_ms,
            "pipeline layer latency"
        );
    }
}

/// Time a closure, emit per-layer telemetry, and return the closure's value
/// together with its wall-clock latency. The caller writes the latency back
/// into its `LayerTelemetry` snapshot after the borrow ends (sidesteps the
/// disjoint-borrow limit when the closure also borrows `&mut self`).
/// Errors propagate unchanged so callers keep their `Result<(), String>`
/// shape.
fn time_layer<F, R>(session_id: &str, kind: &str, f: F) -> Timed<R>
where
    F: FnOnce() -> R,
{
    let started = Instant::now();
    let value = f();
    let latency_ms = started.elapsed().as_millis() as u64;
    tracing::debug!(
        target: "vanta_memory::telemetry",
        session = %session_id,
        layer = %kind,
        latency_ms,
        "pipeline layer latency"
    );
    Timed { value, latency_ms }
}

/// Result of timing a layer: the closure's value plus its wall-clock cost.
struct Timed<R> {
    value: R,
    latency_ms: u64,
}

/// Fold a [`Timed`] into the caller's `LayerTelemetry` snapshot and return
/// the original value.
fn fold_latency<R>(telemetry: &mut LayerTelemetry, kind: &str, timed: Timed<R>) -> R {
    match kind {
        "L1" => telemetry.l1_latency_ms = timed.latency_ms,
        "L2" => telemetry.l2_latency_ms = timed.latency_ms,
        "L3" => telemetry.l3_latency_ms = timed.latency_ms,
        "recall" => telemetry.recall_latency_ms = timed.latency_ms,
        other => unreachable!("unknown layer telemetry kind: {other}"),
    }
    timed.value
}

/// Configuration of the post-L3 context-assembly phase (MEM-43).
///
/// The worker is ONE caller of [`assemble_with_recall`]; external hosts keep
/// calling it directly — this phase makes the engine productive inside the
/// L0→L3 cycle without changing its API.
#[derive(Debug, Clone)]
pub struct ContextAssemblyConfig {
    /// Master switch (`context_compression_enabled`): when `false` the
    /// handler skips assembly entirely (no silent-compression surprise).
    pub enabled: bool,
    /// Shared token budget for compress → MMD → recall (MEM-37 contract:
    /// the union is guaranteed ≤ budget).
    pub budget_tokens: u64,
    /// Spill-to-disk of compacted content (MEMG-06): when `true`, every
    /// message replaced by a compaction stub is persisted in full under
    /// `spill/<session>` before the replacement lands — recoverable via
    /// [`crate::context_engine::SpillStorage::recall`]. Opt-in: `false`
    /// keeps assembly semantics byte-identical (no extra writes).
    pub spill_enabled: bool,
}

impl Default for ContextAssemblyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            budget_tokens: 8192,
            spill_enabled: false,
        }
    }
}

/// Task consumer over a `LocalStateBackend`.
pub struct PipelineWorker<'a, C: Clock> {
    backend: &'a LocalStateBackend<C>,
    config: WorkerConfig,
    owner: String,
    dead_letters: Vec<DeadLetterEntry>,
}

impl<'a, C: Clock> PipelineWorker<'a, C> {
    pub fn new(backend: &'a LocalStateBackend<C>, config: WorkerConfig) -> Self {
        Self {
            backend,
            config,
            owner: format!("worker-{}", std::process::id()),
            dead_letters: Vec::new(),
        }
    }

    /// Override the claim/lease owner (builder-style). `new()` defaults to
    /// `worker-{pid}`, so two workers in one process would collide without
    /// this — tests and multi-worker hosts set distinct owners.
    pub fn with_owner(mut self, owner: impl Into<String>) -> Self {
        self.owner = owner.into();
        self
    }

    /// Consume up to `batch_size` tasks and run them through `handler`.
    ///
    /// Each task is CLAIMED first (lease = `lock_ttl_ms`): a task whose
    /// session is locked is requeued for the next pass (it stays claimed
    /// under this owner until the requeue lands — never lost, never
    /// double-processed). A worker that dies mid-task leaves its claim in
    /// `pending` until the lease expires; another worker then picks it up
    /// via [`Self::reclaim_stale`].
    pub fn run_once(&mut self, handler: &mut dyn TaskHandler) -> RunStats {
        let mut stats = RunStats::default();
        for _ in 0..self.config.batch_size {
            let Some(task) = self
                .backend
                .claim_task(&self.owner, self.config.lock_ttl_ms)
            else {
                break;
            };
            if !self.run_task(handler, &task, &mut stats) {
                break;
            }
        }
        stats
    }

    /// Reclaim up to `limit` stale pending tasks (claimed by a dead worker
    /// whose lease expired) and run them through `handler` with the same
    /// settle path as [`Self::run_once`]. Returns the pass statistics.
    pub fn reclaim_stale(
        &mut self,
        handler: &mut dyn TaskHandler,
        lease_ttl_ms: u64,
        limit: usize,
    ) -> RunStats {
        let mut stats = RunStats::default();
        for task in self
            .backend
            .claim_stale_tasks(&self.owner, lease_ttl_ms, limit)
        {
            if !self.run_task(handler, &task, &mut stats) {
                break;
            }
        }
        stats
    }

    /// Run ONE claimed task through the session lock + handler + settle.
    /// Returns `false` when the pass must stop (locked-session deferral or
    /// retry requeued — the copy must not be re-consumed here).
    fn run_task(
        &mut self,
        handler: &mut dyn TaskHandler,
        task: &TaskPayload,
        stats: &mut RunStats,
    ) -> bool {
        let lock_key = session_lock_key(&task.session_id);
        if !self
            .backend
            .acquire_lock(&lock_key, &self.owner, self.config.lock_ttl_ms)
        {
            stats.skipped_locked += 1;
            // Requeue at the back so one busy session cannot starve others,
            // and stop this pass — the copy must not be re-consumed here.
            let mut deferred = task.clone();
            deferred.created_at_ms = self.backend.now_ms();
            self.backend.requeue_task(&deferred, &self.owner);
            return false;
        }

        // Release BEFORE acting on the outcome: every branch below ends
        // this pass, and a held lock would deadlock the retried task.
        let outcome = handler.handle(task);
        self.backend.release_lock(&lock_key, &self.owner);

        match outcome {
            Ok(()) => {
                self.backend.complete_task(&self.owner, &task.id);
                stats.processed += 1;
            }
            Err(error) => {
                let mut retry = task.clone();
                retry.attempts += 1;
                if retry.attempts >= self.config.max_retries {
                    tracing::warn!(task_id = %task.id, %error, "task dead-lettered");
                    stats.failed += 1;
                    self.backend.complete_task(&self.owner, &task.id);
                    self.dead_letters.push(DeadLetterEntry {
                        task: task.clone(),
                        error,
                    });
                } else {
                    // Requeue for another attempt (back of its priority
                    // class) and stop the pass — never re-consume it here.
                    tracing::warn!(task_id = %task.id, attempt = retry.attempts, %error, "task retry");
                    retry.created_at_ms = self.backend.now_ms();
                    self.backend.requeue_task(&retry, &self.owner);
                    return false;
                }
            }
        }
        true
    }

    /// Tasks that exhausted their attempts (oldest first).
    pub fn dead_letters(&self) -> &[DeadLetterEntry] {
        &self.dead_letters
    }

    /// Clear the dead-letter log (after inspection/replay).
    pub fn clear_dead_letters(&mut self) {
        self.dead_letters.clear();
    }
}

/// Lock key serializing all pipeline phases of one session.
fn session_lock_key(session_id: &str) -> String {
    format!("pipeline_lock:{session_id}")
}

/// Concrete handler wiring task kinds to the existing L0→L3 modules.
///
/// Generic over `R: LlmRunner` (the trait is not dyn-compatible). Every LLM
/// failure degrades per Principio 4: the task fails into the worker's
/// retry/dead-letter path and stored data is never lost or overwritten.
pub struct MemoryTaskHandler<'a, R: LlmRunner> {
    db: vantadb::sdk::Embedded,
    runner: &'a R,
    extractor_config: L1ExtractorConfig,
    dedup_config: L1DedupConfig,
    trigger_every_n: usize,
    context_config: ContextAssemblyConfig,
    /// Opt-in MEM-69 single-call extract+dedup (FIND-86 D2). `false` (default)
    /// keeps the two-call `extract_l1_segments` + `run_l1_dedup` path intact.
    use_batch: bool,
    /// Per-layer latency accumulator (MEM-65). Read with [`Self::telemetry`].
    telemetry: LayerTelemetry,
    /// Threshold of stored memories to trigger auto-L2 cascade (default: 5, TEC-18).
    pub auto_l2_threshold: usize,
    /// Queue callback for cascading autonomous tasks (L0 -> L1 -> L2 -> L3).
    #[allow(clippy::type_complexity)]
    enqueue_task_fn: Option<Box<dyn Fn(TaskPayload) + 'a>>,
}

impl<'a, R: LlmRunner> MemoryTaskHandler<'a, R> {
    pub fn new(
        db: vantadb::sdk::Embedded,
        runner: &'a R,
        extractor_config: L1ExtractorConfig,
        dedup_config: L1DedupConfig,
        trigger_every_n: usize,
    ) -> Self {
        Self {
            db,
            runner,
            extractor_config,
            dedup_config,
            trigger_every_n,
            context_config: ContextAssemblyConfig::default(),
            use_batch: false,
            telemetry: LayerTelemetry::default(),
            auto_l2_threshold: 5,
            enqueue_task_fn: None,
        }
    }

    /// Provide a queue callback for cascading tasks (TEC-18).
    pub fn with_enqueue_task<F>(mut self, f: F) -> Self
    where
        F: Fn(TaskPayload) + 'a,
    {
        self.enqueue_task_fn = Some(Box::new(f));
        self
    }

    /// Connect a `LocalStateBackend` to automatically enqueue cascading tasks.
    pub fn with_queue<C: Clock>(mut self, queue: &'a LocalStateBackend<C>) -> Self {
        self.enqueue_task_fn = Some(Box::new(move |task| {
            queue.enqueue_task(task);
        }));
        self
    }

    /// Enqueue a task if a callback is registered.
    pub fn enqueue_task(&self, task: TaskPayload) {
        if let Some(ref f) = self.enqueue_task_fn {
            f(task);
        }
    }

    /// Set the threshold for auto-L2 enqueue (default: 5).
    pub fn with_auto_l2_threshold(mut self, threshold: usize) -> Self {
        self.auto_l2_threshold = threshold;
        self
    }

    /// Opt-in MEM-69 fused extract+dedup (builder-style): one
    /// `l1-extract-dedup` call instead of `l1-extraction` +
    /// `l1-conflict-detection`. `new()` keeps its signature so existing
    /// callers are untouched; default `false` preserves current behavior.
    pub fn with_use_batch(mut self, use_batch: bool) -> Self {
        self.use_batch = use_batch;
        self
    }

    /// Override the post-L3 context-assembly configuration (builder-style).
    /// `new()` keeps its signature so existing callers are untouched.
    pub fn with_context_config(mut self, config: ContextAssemblyConfig) -> Self {
        self.context_config = config;
        self
    }

    /// Per-layer latency snapshot (MEM-65). Returns the most-recent values;
    /// callers (tests, hosts) can poll this after each `handle()` pass to
    /// feed dashboards without re-parsing tracing events.
    pub fn telemetry(&self) -> LayerTelemetry {
        self.telemetry
    }

    fn run_l1(&mut self, session_id: &str) -> Result<(), String> {
        // MEM-65: time the inner phase, then fold latency back into our
        // snapshot. Disjoint borrow avoids the borrow-checker reject when
        // the closure captures `&mut self`.
        let timed = time_layer(session_id, "L1", || self.run_l1_inner(session_id));
        let result = fold_latency(&mut self.telemetry, "L1", timed);
        match result {
            Ok(()) => Ok(()),
            Err(err) => {
                // MEM-41 provenance: the L1 writer never sees extraction/LLM
                // failures, so the failed generation is logged here.
                // Best-effort (P4).
                crate::core::memory_generation_log::record_best_effort(
                    &self.db,
                    &crate::core::memory_generation_log::GenerationLogEntry::new(
                        crate::core::memory_generation_log::GenerationLayer::L1,
                        crate::core::memory_generation_log::GenerationStatus::Failed,
                        session_id,
                        None,
                        Some(err.clone()),
                    ),
                );
                Err(err)
            }
        }
    }

    fn run_l1_inner(&mut self, session_id: &str) -> Result<(), String> {
        let recorder = L0Recorder::new(self.db.clone());
        let messages = recorder
            .read_indexable_messages(session_id)
            .map_err(|e| format!("L0 read failed: {e}"))?;
        if messages.is_empty() {
            return Ok(());
        }
        // FIND-745: the pass's high-water mark. Written to the durable
        // consolidation marker only once the pass persisted its result, so a
        // restart re-enqueues what no pass reached and nothing else.
        let up_to_ms = messages
            .iter()
            .map(|m| m.timestamp_ms)
            .max()
            .unwrap_or_default();

        let checkpoints = CheckpointManager::new(&self.db);
        let checkpoint = checkpoints.read().map_err(|e| e.to_string())?;
        let runner_state = checkpoints.get_runner_state(&checkpoint, session_id);
        let previous_scene = if runner_state.last_scene_name.is_empty() {
            None
        } else {
            Some(runner_state.last_scene_name)
        };

        // FIND-86 (D2): opt-in fused path; default keeps the two-call path.
        let (stored_count, last_scene_name) = if self.use_batch {
            match self.run_l1_batch(session_id, &messages, previous_scene.as_deref())? {
                Some(out) => out,
                None => {
                    // The LLM call succeeded and nothing was worth storing —
                    // consolidated (FIND-745). An unparsable response is
                    // indistinguishable from "nothing storable" here (the
                    // extractor reports `success: true` after parsing), so the
                    // marker advances; §Deuda of FIND-745 names that ceiling.
                    mark_l0_consolidated(&recorder, session_id, up_to_ms)?;
                    return Ok(());
                }
            }
        } else {
            let (result, memories) = extract_l1_segments(
                self.runner,
                &messages,
                previous_scene.as_deref(),
                &self.extractor_config,
            );
            if !result.success {
                return Err("L1 extraction failed".to_string());
            }
            if memories.is_empty() {
                // The LLM call succeeded and nothing was worth storing —
                // consolidated (FIND-745). Same parse caveat as the batch path.
                mark_l0_consolidated(&recorder, session_id, up_to_ms)?;
                return Ok(());
            }

            let records = run_l1_dedup(
                &self.db,
                self.runner,
                session_id,
                session_id,
                &memories,
                &self.dedup_config,
            )
            .map_err(|e| format!("L1 dedup failed: {e}"))?;
            (records.len(), result.last_scene_name)
        };

        checkpoints
            .add_memories_extracted(stored_count as u64)
            .map_err(|e| e.to_string())?;
        if let Some(scene) = last_scene_name.as_deref() {
            checkpoints
                .update_runner_state(session_id, |state| {
                    state.last_scene_name = scene.to_string();
                    state.last_l1_cursor = messages.last().map(|m| m.timestamp_ms).unwrap_or(0);
                })
                .map_err(|e| e.to_string())?;
        }

        // TEC-18: Auto-cascade L1 -> L2 when memories extracted reach threshold
        if stored_count >= self.auto_l2_threshold {
            self.enqueue_task(TaskPayload {
                id: String::new(),
                kind: TaskKind::L2,
                session_id: session_id.to_string(),
                priority: 1,
                created_at_ms: crate::core::conversation::now_ms(),
                attempts: 0,
            });
        }

        // FIND-745: last write of a successful pass — the marker can only move
        // forward over turns this pass already consolidated.
        mark_l0_consolidated(&recorder, session_id, up_to_ms)?;

        Ok(())
    }

    /// MEM-69 fused extract+dedup core (FIND-86 D2 — only called when
    /// [`Self::with_use_batch`] opted in). Mirrors the two-call contract:
    /// `success: false` → `Err` (worker retry path, L0 intact — Principio 4);
    /// empty pending → `None` (no-op); else writes via [`apply_dedup_batch`]
    /// and returns `(stored_count, last_scene_name)` for the shared
    /// checkpoint tail in [`Self::run_l1_inner`].
    fn run_l1_batch(
        &self,
        session_id: &str,
        messages: &[L0Message],
        previous_scene: Option<&str>,
    ) -> Result<Option<(usize, Option<String>)>, String> {
        let now_ms = crate::core::conversation::now_ms();
        let existing = read_session_records(&self.db, session_id)
            .map_err(|e| format!("L1 record read failed: {e}"))?;
        let (result, pending, decisions) = extract_dedup_batch(
            self.runner,
            messages,
            &existing,
            previous_scene,
            &self.extractor_config,
            &self.dedup_config,
            now_ms,
        );
        if !result.success {
            return Err("L1 extraction failed".to_string());
        }
        if pending.is_empty() {
            return Ok(None);
        }
        let raw: Vec<_> = pending.iter().map(|p| p.memory.clone()).collect();
        let last_scene_name = result.last_scene_name.clone();
        let records = apply_dedup_batch(
            &self.db,
            session_id,
            session_id,
            &raw,
            &decisions,
            now_ms,
            self.dedup_config.embed.as_ref(),
        )
        .map_err(|e| format!("L1 batch write failed: {e}"))?;
        Ok(Some((records.len(), last_scene_name)))
    }

    /// Idle consolidation wired to MEM-61 `consolidate_session` (FIND-86
    /// D1). `last_active` comes from the checkpoint's
    /// [`PipelineSessionState`](crate::core::state::PipelineSessionState)
    /// (missing session → 0 = unknown → treated as idle; fail-open is safe
    /// because dream writes go to `dream/<s>/<run_id>` and L1 is never
    /// mutated). A premature Dream task (not idle yet) is a quiet `Ok` skip —
    /// the host timer re-enqueues; only store/runner failures reach the
    /// worker's retry/dead-letter path. No new locks: the task already runs
    /// under the session lock (Regla 8 N/A — single `std::sync::Mutex`
    /// backend, lock order unchanged).
    fn run_dream(&self, session_id: &str) -> Result<(), String> {
        use crate::core::state::PipelineSessionState;

        let config = DreamConfig::default();
        let now_ms = crate::core::conversation::now_ms();
        let checkpoints = CheckpointManager::new(&self.db);
        let checkpoint = checkpoints.read().map_err(|e| e.to_string())?;
        let last_active = checkpoint
            .pipeline_states
            .get(session_id)
            .map(|s: &PipelineSessionState| s.last_active_time_ms)
            .unwrap_or(0);
        // Pre-check with the same args the call below re-validates: no
        // string-matching on errors, no dead-letter spam for early timers.
        if !detect_idle(now_ms, last_active, config.idle_threshold_ms) {
            return Ok(());
        }
        consolidate_session(&self.db, session_id, now_ms, last_active, &config)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn run_l2(&mut self, session_id: &str) -> Result<(), String> {
        let timed = time_layer(session_id, "L2", || self.run_l2_inner(session_id));
        fold_latency(&mut self.telemetry, "L2", timed)
    }

    fn run_l2_inner(&mut self, session_id: &str) -> Result<(), String> {
        // FIND-277: scene extraction feeds L2 scenes that surface in prompts —
        // superseded facts are lineage, not summary material; read actives only.
        let records = read_active_session_records(&self.db, session_id)
            .map_err(|e| format!("L1 record read failed: {e}"))?;
        if records.is_empty() {
            return Ok(());
        }
        let inputs: Vec<SceneMemoryInput> = records
            .iter()
            .map(|r| SceneMemoryInput {
                id: r.id.clone(),
                content: r.content.clone(),
                created_at: r.created_at.clone(),
            })
            .collect();

        let checkpoints = CheckpointManager::new(&self.db);
        let checkpoint = checkpoints.read().map_err(|e| e.to_string())?;
        let previous_scene = checkpoints
            .get_runner_state(&checkpoint, session_id)
            .last_scene_name;
        let result = extract_scenes_with_llm(
            &self.db,
            session_id,
            self.runner,
            &inputs,
            if previous_scene.is_empty() {
                None
            } else {
                Some(&previous_scene)
            },
        );
        if !result.success {
            return Err(format!("L2 scene extraction failed: {:?}", result.error));
        }

        checkpoints
            .increment_scenes_processed()
            .map_err(|e| e.to_string())?;
        checkpoints
            .merge_pipeline_states_owned(session_id, |state| {
                state.l2_last_extraction_time =
                    epoch_ms_to_rfc3339(crate::core::conversation::now_ms());
            })
            .map_err(|e| e.to_string())?;

        // MEM0-04: extract and update bitemporal triplets into graph.
        // FIND-747: the result used to be dropped with `let _ =` — an error
        // here was invisible (the pass still succeeded). A named `debug!` keeps
        // the healthy path silent for the client and leaves a trace when
        // triplet extraction genuinely fails.
        let now_ms = crate::core::conversation::now_ms();
        if let Err(e) = crate::core::ontology::extract_and_apply_bitemporal_triplets(
            &self.db, session_id, &records, now_ms,
        ) {
            tracing::debug!(
                session = %session_id,
                error = %e,
                "bitemporal triplet apply failed; L2 scene extraction is unaffected"
            );
        }

        // TEC-18: Auto-cascade L2 -> L3 (which executes L3 persona and triggers context assembly)
        self.enqueue_task(TaskPayload {
            id: String::new(),
            kind: TaskKind::L3,
            session_id: session_id.to_string(),
            priority: 1,
            created_at_ms: now_ms,
            attempts: 0,
        });

        Ok(())
    }

    fn run_l3(&mut self, session_id: &str) -> Result<(), String> {
        let timed = time_layer(session_id, "L3", || self.run_l3_inner(session_id));
        fold_latency(&mut self.telemetry, "L3", timed)
    }

    fn run_l3_inner(&mut self, session_id: &str) -> Result<(), String> {
        let checkpoints = CheckpointManager::new(&self.db);
        let checkpoint = checkpoints.read().map_err(|e| e.to_string())?;

        let has_scene_blocks = !list_scenes(&self.db, session_id)
            .map_err(|e| format!("scene index read failed: {e}"))?
            .is_empty();
        let has_body = get_persona(&self.db, session_id)
            .map_err(|e| format!("persona read failed: {e}"))?
            .map(|p| has_persona_body(&p.content))
            .unwrap_or(false);

        let input = checkpoints.persona_trigger_input(&checkpoint, has_scene_blocks, has_body);
        let trigger = evaluate_persona_trigger(&input, self.trigger_every_n);
        if !trigger.should {
            return Ok(()); // quiet session — nothing to do
        }

        let total_processed = checkpoint.total_processed;
        let result = generate_persona(
            &self.db,
            self.runner,
            &PersonaGenerateParams {
                session_key: session_id,
                total_processed: total_processed as usize,
                prompt_mode: PromptMode::Chat,
                trigger_info: Some(trigger.reason.clone()),
            },
        );
        if !result.success {
            return Err(format!("L3 persona generation failed: {:?}", result.error));
        }

        let now = crate::core::conversation::now_ms();
        checkpoints
            .mark_persona_generated(total_processed, now, &epoch_ms_to_rfc3339(now))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Post-L3 context assembly (MEM-43): runs [`assemble_with_recall`] over
    /// the session history — compress → inject active MMD → inject recall
    /// blocks — against ONE shared token budget, and persists the assembled
    /// context under `context/<session>` key `__assembled` (read it back with
    /// [`load_assembled_context`]).
    ///
    /// LLM-free by construction (the engine never calls the runner), so the
    /// only failures are store-level and propagate into the worker's
    /// retry/dead-letter path (Principio 4 — nothing partial is written: the
    /// record is a single upsert).
    fn run_context_assembly(&mut self, session_id: &str) -> Result<(), String> {
        // MEM-65: wall-clock timer around the recall + assembly path. The
        // inner body stays `&self`-free (all calls go through `&self.db`).
        let timed = time_layer(session_id, "recall", || {
            self.run_context_assembly_inner(session_id)
        });
        fold_latency(&mut self.telemetry, "recall", timed)
    }

    fn run_context_assembly_inner(&self, session_id: &str) -> Result<(), String> {
        let l0 = L0Recorder::new(self.db.clone())
            .read_messages(session_id)
            .map_err(|e| format!("L0 read failed: {e}"))?;
        let msgs: Vec<ChatMessage> = l0
            .iter()
            .map(|m| ChatMessage {
                role: match m.role {
                    L0Role::User => ChatRole::User,
                    L0Role::Assistant => ChatRole::Assistant,
                },
                content: m.content.clone(),
                id: m.id.clone().map(|s| sanitize_key(&s)),
            })
            .collect();

        let active_mmd = load_active(&self.db, session_id)
            .map_err(|e| format!("active MMD load failed: {e}"))?;

        // Recall query: what the user last asked — the natural "what would
        // the host need injected next" signal. Empty session → empty query,
        // which `perform_auto_recall` treats as skip-L1-search.
        let query = l0
            .iter()
            .rev()
            .find(|m| m.role == L0Role::User)
            .map(|m| m.content.as_str())
            .unwrap_or("");
        let recalled = perform_auto_recall(
            &self.db,
            AutoRecallParams {
                user_text: query,
                session_key: session_id,
                isolation: None,
                config: RecallConfig::default(),
            },
            // MEM-47/D38: reuse the dedup embedding hook — records with a
            // vector rank semantically, legacy ones keep keyword overlap.
            self.dedup_config.embed.as_ref(),
        )
        .map_err(|e| format!("auto-recall failed: {e}"))?;
        let (prepend, append) = match recalled {
            Some(r) => (r.prepend_context, r.append_system_context),
            None => (None, None),
        };

        let cursor = OffloadStateManager::new(self.db.clone())
            .last_offloaded_tool_call_id(session_id)
            .map_err(|e| format!("offload cursor read failed: {e}"))?;

        // MEM-48: score compression candidates from REAL L1 memory
        // priorities (max priority of the memories linked to each message).
        // Best-effort: a failed read falls back to the role heuristic.
        let memory_scores =
            read_session_records(&self.db, session_id)
                .map(|records| crate::context_engine::build_memory_scores(&records))
        .inspect_err(|e| {
            tracing::warn!(session = %session_id, error = %e, "L1 score index unavailable; using heuristic scores");
        })
        .ok();

        let spill_storage = SpillStorage::new(self.db.clone());
        let mut spill_sink = DbSpillSink::new(&spill_storage, session_id);
        let spill: Option<&mut dyn SpillSink> = if self.context_config.spill_enabled {
            Some(&mut spill_sink)
        } else {
            None
        };

        let out = assemble_with_recall(
            msgs,
            self.context_config.budget_tokens,
            &TokenEstimator::default(),
            0,
            &AssembleConfig::default(),
            active_mmd,
            prepend.as_deref(),
            append.as_deref(),
            cursor.as_deref(),
            memory_scores.as_ref(),
            spill,
        )
        .map_err(|e| format!("context assembly failed: {e}"))?;
        tracing::debug!(
            session = %session_id,
            mode = ?out.report.mode,
            msgs_before = out.report.msgs_before,
            msgs_conserved = out.report.msgs_conserved,
            mmd_injected = out.mmd_injected,
            recall_injected = out.recall_injected,
            spilled = spill_sink.spilled_count(),
            "context assembled post-L3"
        );

        let payload = serde_json::to_string(&out).map_err(|e| e.to_string())?;
        // MGR-09: no TTL by policy — `__assembled` is a one-key upsert, so the
        // record cannot accumulate; history lives in the append-only
        // CompactionReport (see `docs/dev/research/MGR-09-retention-policy.md`).
        self.db
            .put(vantadb::sdk::MemoryInput {
                namespace: assembled_namespace(session_id),
                key: sanitize_key(ASSEMBLED_KEY),
                payload,
                metadata: vantadb::sdk::MemoryMetadata::new(),
                vector: None,
                sparse_vector: None,
                ttl_ms: None,
                ..Default::default()
            })
            .map(|_| ())
            .map_err(|e| format!("assembled context write failed: {e}"))?;

        // MEM-64: persist an append-only `CompactionReport` per run, sibling
        // record to `__assembled`. Best-effort — a failed report write is
        // logged and the L3 task still succeeds (the report is an audit
        // artifact, not on the critical path of context delivery).
        let existing = crate::context_engine::list_compaction_reports(&self.db, session_id)
            .map_err(|e| format!("compaction report list failed: {e}"))?;
        let run_id = format!(
            "{}-{:04}",
            crate::core::conversation::now_ms(),
            existing.len() + 1
        );
        let captured_at_ms = crate::core::conversation::now_ms();
        let persisted = PersistedCompactionReport::from_context(run_id, captured_at_ms, &out);
        if let Err(e) = record_compaction_report(&self.db, session_id, &persisted) {
            tracing::warn!(
                session = %session_id,
                %e,
                "compaction report write failed; L3 context still committed",
            );
        }
        Ok(())
    }
}

impl<'a, R: LlmRunner> TaskHandler for MemoryTaskHandler<'a, R> {
    fn handle(&mut self, task: &TaskPayload) -> Result<(), String> {
        match task.kind {
            TaskKind::L1 | TaskKind::Flush => self.run_l1(&task.session_id),
            TaskKind::L2 => self.run_l2(&task.session_id),
            TaskKind::Dream => self.run_dream(&task.session_id),
            // L3 runs first; the context-assembly phase is strictly post-L3
            // (order asserted by the D19 e2e test).
            TaskKind::L3 => {
                self.run_l3(&task.session_id)?;
                if self.context_config.enabled {
                    self.run_context_assembly(&task.session_id)?;
                }
                Ok(())
            }
        }
    }
}

/// FIND-745: advance the durable L0 consolidation marker for `session_id`.
///
/// Only ever called **after** the pass persisted its result (records, or a
/// deliberate "the LLM judged nothing worth storing"). A marker that moves
/// ahead of consolidation makes the next boot skip turns that were never
/// extracted — losing them instead of duplicating them (pre-mortem c).
fn mark_l0_consolidated(
    recorder: &L0Recorder,
    session_id: &str,
    up_to_ms: u64,
) -> Result<(), String> {
    recorder
        .mark_consolidated(session_id, up_to_ms)
        .map_err(|e| format!("L0 consolidation marker write failed: {e}"))
}

/// Assembled-context record key inside `context/<session>`.
const ASSEMBLED_KEY: &str = "__assembled";

/// `context/<sanitized-session>` — assembled-context records namespace.
fn assembled_namespace(session_id: &str) -> String {
    format!(
        "context/{}",
        crate::utils::sanitize::sanitize_component(session_id, 128, false)
    )
}

/// Read back the last persisted post-L3 assembly for a session. Missing or
/// corrupt record → `None` (never fatal, mirrors `load_active`).
pub fn load_assembled_context(
    db: &vantadb::sdk::Embedded,
    session_id: &str,
) -> Result<Option<crate::context_engine::IntegratedContext>, String> {
    match db
        .get(
            &assembled_namespace(session_id),
            &sanitize_key(ASSEMBLED_KEY),
        )
        .map_err(|e| format!("assembled context read failed: {e}"))?
    {
        None => Ok(None),
        Some(record) => match serde_json::from_str(&record.payload) {
            Ok(ctx) => Ok(Some(ctx)),
            Err(err) => {
                tracing::warn!(session = %session_id, "corrupt assembled context, ignoring: {err}");
                Ok(None)
            }
        },
    }
}

// `update_runner_state` moved to [`CheckpointManager::update_runner_state`]
// (MEMG-28): as a free function it ran its own bare read→write outside the
// serialized `mutate`, so two concurrent patches to `runner_states` could
// still lose each other.
