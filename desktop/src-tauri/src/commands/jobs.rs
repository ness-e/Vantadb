//! Job commands (P2-4/P2-5): generic job lifecycle + the first job-backed
//! runner (`vanta_ingest_batch_run`, the P2-5 pilot).
//!
//! Protocol (see `src/lib/jobs.ts` for the frontend half). First
//! `vanta_job_create(kind, total)` returns an id instantly; then
//! `vanta_ingest_batch_run(job_id, records)` does the long work while
//! `vanta_job_get(id)` polls progress and `vanta_job_cancel(id)` requests
//! cancellation between chunks. The backend also emits `job://progress`
//! after every chunk (the P3 StatusBar subscribes; the pilot polls).
//!
//! Why no spawn: Tauri runs each command on the runtime concurrently, so a
//! long-running command with registry checkpoints already delivers progress
//! and cancel support without ownership puzzles (the manager is not Clone).
//! Spawning the worker is an internal optimization for later, not a contract
//! change.

use tauri::{AppHandle, Emitter, State};

use crate::connections::IngestItem;
use crate::error::VantaError;
use crate::services::jobs::{JobId, JobRegistry, JobState};
use crate::AppState;

/// Records per runner invocation — large enough to amortize the per-chunk
/// lock round-trip, small enough that progress ticks feel live.
const CHUNK_SIZE: usize = 200;

/// Create a job in `Running` state. Instant — the runner fills it in.
#[tauri::command]
pub fn vanta_job_create(state: State<'_, AppState>, kind: String, total: u64) -> JobId {
    state.jobs.create(&kind, total)
}

/// Snapshot one job. `None` for an unknown id (frontend treats it as gone).
#[tauri::command]
pub fn vanta_job_get(state: State<'_, AppState>, id: JobId) -> Option<JobState> {
    state.jobs.get(id)
}

/// Request cancellation. True when the job exists (the worker may already
/// have finished — cancelling a terminal job is a silent no-op).
#[tauri::command]
pub fn vanta_job_cancel(state: State<'_, AppState>, id: JobId) -> bool {
    state.jobs.request_cancel(id)
}

/// Snapshot every known job, oldest-first. Powers the StatusBar job chip
/// (P3-5): the frontend polls this on an interval instead of subscribing.
#[tauri::command]
pub fn vanta_job_list(state: State<'_, AppState>) -> Vec<JobState> {
    state.jobs.list()
}

/// One chunk-level import failure. Mirrors the TS `ImportReport` error shape
/// (`rows: "a-b"`, message) so the UI renders job errors like local ones.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JobChunkError {
    pub rows: String,
    pub message: String,
}

/// Job-backed bulk ingest (P2-5 pilot). Same semantics as
/// `vanta_ingest_batch`, chunked with progress + cancel:
///
/// - each chunk goes through `manager.ingest_batch` (one lock round-trip per
///   chunk, identical behavior to the one-shot command);
/// - a failing chunk is RECORDED (`errors`) and the run continues — bulk
///   import is report-oriented, never all-or-nothing;
/// - cancel stops after the current chunk; records already written stay
///   (documented, like every bulk loader);
/// - returns the FINAL state; the frontend learns completion from it (or
///   from polling/`job://progress` if it prefers).
#[tauri::command]
pub async fn vanta_ingest_batch_run(
    app: AppHandle,
    state: State<'_, AppState>,
    id: JobId,
    records: Vec<IngestItem>,
) -> Result<JobState, VantaError> {
    let jobs: &JobRegistry = &state.jobs;
    let total = records.len() as u64;
    // The job was pre-created by vanta_job_create; a missing entry means a
    // client bug — fail closed instead of running untracked work.
    if jobs.get(id).is_none() {
        return Err(VantaError::Other(format!("unknown job: {id}")));
    }
    let chunks = records.chunks(CHUNK_SIZE).len().max(1);
    let mut ids: Vec<String> = Vec::new();
    let mut errors: Vec<JobChunkError> = Vec::new();

    for (n, chunk) in records.chunks(CHUNK_SIZE).enumerate() {
        if jobs.is_cancelled(id) {
            let partial = serde_json::json!({ "ids": ids, "errors": errors });
            let done = jobs
                .cancelled(id, Some(partial))
                .unwrap_or_else(|| cancelled_fallback(id, &ids));
            let _ = app.emit("job://progress", &done);
            return Ok(done);
        }
        let start = n * CHUNK_SIZE;
        let end = start + chunk.len();
        match state.manager.ingest_batch(chunk.to_vec()).await {
            Ok(mut out) => ids.append(&mut out),
            Err(e) => errors.push(JobChunkError {
                rows: if chunk.len() == 1 {
                    start.to_string()
                } else {
                    format!("{start}-{}", end - 1)
                },
                message: e.to_string(),
            }),
        }
        let phase = format!("chunk {}/{}", n + 1, chunks);
        if let Some(s) = jobs.progress(id, ids.len() as u64, &phase) {
            let _ = app.emit("job://progress", &s);
        }
    }

    let result = serde_json::json!({ "ids": ids, "errors": errors });
    let done = jobs
        .finish(id, result)
        .unwrap_or_else(|| finished_fallback(id, total));
    let _ = app.emit("job://progress", &done);
    Ok(done)
}

/// Total is the only honest progress unit here (ids.length IS done).
fn cancelled_fallback(id: JobId, ids: &[String]) -> JobState {
    JobState {
        id,
        kind: "ingest_batch".to_string(),
        status: crate::services::jobs::JobStatus::Cancelled,
        done: ids.len() as u64,
        total: ids.len() as u64,
        phase: String::new(),
        result: None,
        error: Some("cancelled by user".to_string()),
    }
}

fn finished_fallback(id: JobId, total: u64) -> JobState {
    JobState {
        id,
        kind: "ingest_batch".to_string(),
        status: crate::services::jobs::JobStatus::Done,
        done: total,
        total,
        phase: String::new(),
        result: None,
        error: Some("job entry vanished mid-run".to_string()),
    }
}
