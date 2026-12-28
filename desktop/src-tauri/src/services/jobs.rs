//! Background job registry (P2-4).
//!
//! A job is created synchronously by an IPC command (`vanta_*_job` returns the
//! id), runs on a spawned async task in chunks, and reports progress after
//! every chunk. Cancellation is cooperative: the worker checks
//! [`JobRegistry::is_cancelled`] between chunks and stops, keeping whatever
//! partial result it already produced.
//!
//! Wire shape of [`JobState`] is part of the IPC contract (serde, snake_case)
//! and mirrors what the TS poll loop (`src/lib/jobs.ts`) consumes.

use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

/// Opaque job handle returned to the frontend.
pub type JobId = u64;

/// Lifecycle of one job. Serde wire shape is consumed by `src/lib/jobs.ts`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Running,
    Done,
    Cancelled,
    Failed,
}

/// Observable state of one job.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JobState {
    pub id: JobId,
    /// Machine kind (`ingest_batch`, `export_namespace`, …) for UI grouping.
    pub kind: String,
    pub status: JobStatus,
    /// Units completed / total (records, files, bytes — kind-defined).
    pub done: u64,
    pub total: u64,
    /// Human phase within the job (`chunk 3/12`, `writing`, …).
    pub phase: String,
    /// Kind-defined result payload on `Done` (ids, report, …). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    /// Failure or cancellation message on `Failed`/`Cancelled`. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug)]
struct JobEntry {
    state: JobState,
    cancelled: bool,
}

/// Thread-safe registry shared via managed Tauri state (`AppState::jobs`).
#[derive(Debug, Default)]
pub struct JobRegistry {
    next_id: AtomicU64,
    inner: Mutex<HashMap<JobId, JobEntry>>,
}

impl JobRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a job in `Running` state and return its id. Ids start at 1 —
    /// 0 is never a valid job.
    pub fn create(&self, kind: &str, total: u64) -> JobId {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(
            id,
            JobEntry {
                state: JobState {
                    id,
                    kind: kind.to_string(),
                    status: JobStatus::Running,
                    done: 0,
                    total,
                    phase: String::new(),
                    result: None,
                    error: None,
                },
                cancelled: false,
            },
        );
        id
    }

    /// Record progress. Returns the updated state, or `None` for an unknown id.
    /// Progress on a terminal job is ignored (late worker ticks must not
    /// resurrect a finished job).
    pub fn progress(&self, id: JobId, done: u64, phase: &str) -> Option<JobState> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.get_mut(&id)?;
        if entry.state.status != JobStatus::Running {
            return Some(entry.state.clone());
        }
        entry.state.done = done;
        entry.state.phase = phase.to_string();
        Some(entry.state.clone())
    }

    /// Mark done with a result payload. Terminal — later ticks are ignored.
    pub fn finish(&self, id: JobId, result: serde_json::Value) -> Option<JobState> {
        self.terminal(id, JobStatus::Done, Some(result), None)
    }

    /// Mark failed with a message. Terminal.
    pub fn fail(&self, id: JobId, error: String) -> Option<JobState> {
        self.terminal(id, JobStatus::Failed, None, Some(error))
    }

    /// Request cancellation. Returns false for an unknown id. The worker
    /// observes it via [`JobRegistry::is_cancelled`]; the *command layer*
    /// transitions the state to `Cancelled` when the worker actually stops
    /// (see [`JobRegistry::cancelled`]), so a cancel that arrives after
    /// completion does not rewrite history.
    pub fn request_cancel(&self, id: JobId) -> bool {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match guard.get_mut(&id) {
            Some(entry) => {
                entry.cancelled = true;
                true
            }
            None => false,
        }
    }

    /// Cooperative cancellation flag for workers. Unknown ids read as
    /// cancelled (fail closed — a worker with no registry entry must stop).
    pub fn is_cancelled(&self, id: JobId) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&id).map(|e| e.cancelled).unwrap_or(true)
    }

    /// Transition a stopped-by-cancel worker to `Cancelled`, keeping the
    /// partial progress and an optional partial result.
    pub fn cancelled(
        &self,
        id: JobId,
        result: Option<serde_json::Value>,
    ) -> Option<JobState> {
        self.terminal(
            id,
            JobStatus::Cancelled,
            result,
            Some("cancelled by user".to_string()),
        )
    }

    /// Snapshot one job. `None` for an unknown id.
    pub fn get(&self, id: JobId) -> Option<JobState> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&id).map(|e| e.state.clone())
    }

    /// Snapshot every known job, oldest-first. Bounded by construction (the
    /// desktop creates jobs only from explicit user actions).
    pub fn list(&self) -> Vec<JobState> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<JobState> = guard.values().map(|e| e.state.clone()).collect();
        out.sort_by_key(|s| s.id);
        out
    }

    fn terminal(
        &self,
        id: JobId,
        status: JobStatus,
        result: Option<serde_json::Value>,
        error: Option<String>,
    ) -> Option<JobState> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.get_mut(&id)?;
        // First terminal transition wins — a failed worker racing a cancel
        // keeps whichever landed first.
        if entry.state.status != JobStatus::Running {
            return Some(entry.state.clone());
        }
        entry.state.status = status;
        entry.state.result = result;
        entry.state.error = error;
        Some(entry.state.clone())
    }
}

// `JobRegistry` travels inside managed `AppState`, which requires `Send`.
fn _assert_send_sync() {
    fn assert<T: Send + Sync>() {}
    assert::<JobRegistry>();
    assert::<Arc<JobRegistry>>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_start_at_one_and_increase() {
        let r = JobRegistry::new();
        assert_eq!(r.create("ingest_batch", 10), 1);
        assert_eq!(r.create("export_namespace", 5), 2);
    }

    #[test]
    fn progress_updates_done_and_phase() {
        let r = JobRegistry::new();
        let id = r.create("ingest_batch", 100);
        let s = r.progress(id, 40, "chunk 2/5").expect("known job");
        assert_eq!(s.done, 40);
        assert_eq!(s.phase, "chunk 2/5");
        assert_eq!(s.status, JobStatus::Running);
        assert_eq!(r.get(id).expect("get").done, 40);
    }

    #[test]
    fn terminal_transitions_stick_and_ignore_late_ticks() {
        let r = JobRegistry::new();
        let id = r.create("k", 2);
        let done = r.finish(id, json!({"ids": ["a"]})).expect("finish");
        assert_eq!(done.status, JobStatus::Done);
        assert_eq!(done.result, Some(json!({"ids": ["a"]})));
        // Late progress tick must not resurrect.
        let still = r.progress(id, 99, "late").expect("progress");
        assert_eq!(still.status, JobStatus::Done);
        assert_eq!(still.done, 0);
        // Second terminal transition is a no-op returning current state.
        let again = r.fail(id, "boom".into()).expect("fail");
        assert_eq!(again.status, JobStatus::Done);
    }

    #[test]
    fn cancel_flow_keeps_partial_progress() {
        let r = JobRegistry::new();
        let id = r.create("ingest_batch", 10);
        assert!(!r.is_cancelled(id));
        assert!(r.request_cancel(id));
        assert!(r.is_cancelled(id));
        r.progress(id, 4, "chunk 2/5");
        let c = r.cancelled(id, Some(json!({"ids": ["a", "b"]}))).expect("cancelled");
        assert_eq!(c.status, JobStatus::Cancelled);
        assert_eq!(c.done, 4);
        assert_eq!(c.error.as_deref(), Some("cancelled by user"));
    }

    #[test]
    fn unknown_ids() {
        let r = JobRegistry::new();
        assert!(r.get(9999).is_none());
        assert!(r.progress(9999, 1, "x").is_none());
        assert!(r.finish(9999, json!(null)).is_none());
        assert!(!r.request_cancel(9999));
        // Fail closed: a worker with no entry must stop.
        assert!(r.is_cancelled(9999));
    }

    #[test]
    fn list_is_oldest_first() {
        let r = JobRegistry::new();
        r.create("b", 1);
        r.create("a", 1);
        let kinds: Vec<String> = r.list().iter().map(|s| s.kind.clone()).collect();
        assert_eq!(kinds, vec!["b".to_string(), "a".to_string()]);
    }

    #[test]
    fn wire_shape_is_snake_case_and_omits_absent_fields() {
        let r = JobRegistry::new();
        let id = r.create("ingest_batch", 3);
        let json = serde_json::to_string(&r.get(id).expect("get")).expect("serialize");
        assert!(json.contains(r#""status":"running""#), "{json}");
        assert!(!json.contains("result"), "{json}");
        assert!(!json.contains("error"), "{json}");
    }
}
