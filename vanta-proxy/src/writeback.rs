//! L0 write-back: fire-and-forget tracking + retry + graceful flush.
//!
//! specification parity (`pending-writes.ts`): streaming responses cannot await the
//! L0 write, so writes run detached with bounded retry (3 attempts,
//! 500ms→1s→2s backoff — `withL0Retry`). A write that exhausts its retries
//! lands in a pending queue persisted to disk; a graceful shutdown
//! (SIGTERM/SIGINT) drains it before exit.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

/// A boxed retryable L0 write job. Re-runnable so a graceful-shutdown flush
/// can replay failures.
pub type L0Job = Arc<dyn Fn() -> L0Future + Send + Sync>;
pub type L0Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>>;

pub(crate) const DEFAULT_ATTEMPTS: u32 = 3;
pub(crate) const DEFAULT_BASE_MS: u64 = 500;
/// FIND-365: Maximum number of pending entries before evicting the oldest.
pub const MAX_PENDING_ENTRIES: usize = 10_000;

struct PendingEntry {
    label: String,
    job: L0Job,
}

/// Shared write-back coordinator (cheap to clone).
#[derive(Clone)]
pub struct WriteBack {
    inner: Arc<Inner>,
}

struct Inner {
    pending: Mutex<Vec<PendingEntry>>,
    /// Best-effort persistence of failed-write labels across restarts.
    persist_path: Option<PathBuf>,
    /// When false, [`WriteBack::track`] is a no-op. Production constructs the
    /// coordinator enabled; this exists as the control arm of the FIND-909
    /// overhead bench (same binary, same run, only this bit changes).
    enabled: bool,
}

impl WriteBack {
    pub fn new(persist_path: Option<PathBuf>) -> Self {
        Self::with_enabled(persist_path, true)
    }

    /// Explicit form of [`WriteBack::new`] — `enabled: false` turns the
    /// fire-and-forget path off at the source instead of at the call site.
    pub fn with_enabled(persist_path: Option<PathBuf>, enabled: bool) -> Self {
        Self {
            inner: Arc::new(Inner {
                pending: Mutex::new(Vec::new()),
                persist_path,
                enabled,
            }),
        }
    }

    /// Fire-and-forget tracked write (Vanta memory engine `trackWrite` + `withL0Retry`):
    /// spawns a task running `job` with 3 attempts and exponential backoff
    /// (500ms→1s→2s). On final failure the job is queued for the shutdown
    /// flush and its label persisted to disk.
    pub fn track(&self, label: impl Into<String>, job: L0Job) {
        if !self.inner.enabled {
            return;
        }
        let this = self.clone();
        let label = label.into();
        tokio::spawn(async move {
            if with_l0_retry(|| job(), DEFAULT_ATTEMPTS, DEFAULT_BASE_MS)
                .await
                .is_err()
            {
                tracing::error!(write = %label, "L0 write failed after retries — queued for flush");
                this.enqueue(PendingEntry { label, job });
            }
        });
    }

    fn enqueue(&self, entry: PendingEntry) {
        let mut guard = self
            .inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while guard.len() >= MAX_PENDING_ENTRIES {
            let evicted = guard.remove(0);
            tracing::warn!(
                evicted = %evicted.label,
                capacity = MAX_PENDING_ENTRIES,
                "writeback pending queue at capacity; evicted oldest entry"
            );
        }
        guard.push(entry);
        drop(guard);
        self.persist_append();
    }

    /// Number of pending (failed) writes awaiting flush.
    pub fn pending_count(&self) -> usize {
        self.inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Labels of the pending writes, oldest first (`/snapshot` audit view).
    pub fn pending_labels(&self) -> Vec<String> {
        self.inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|e| e.label.clone())
            .collect()
    }

    /// Append ONE label line (JSONL) per failure — O(1) incremental instead
    /// of rewriting the whole file per failure (PRX-08 S5). Best-effort;
    /// never blocks or fails the wire. The closures themselves are not
    /// serializable — the file is an audit trail of what was lost on a
    /// hard crash. Format note: entries before PRX-08 are a single
    /// `{"pending":[...]}` doc; newer lines are `{"label":...}` JSONL —
    /// both are audit-only (no reader), normalized to JSONL on flush.
    fn persist_append(&self) {
        use std::io::Write as _;
        let Some(path) = &self.inner.persist_path else {
            return;
        };
        let line = {
            let pending = self
                .inner
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let last = pending.last().map(|e| e.label.clone()).unwrap_or_default();
            serde_json::to_string(&json!({ "label": last })).unwrap_or_default()
        };
        let mut opts = std::fs::OpenOptions::new();
        match opts.create(true).append(true).open(path) {
            Ok(mut file) => {
                if writeln!(file, "{line}").is_err() {
                    tracing::warn!(path = %path.display(), "could not append pending label");
                }
            }
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "could not persist pending queue")
            }
        }
    }

    /// Rewrite the file with exactly the surviving labels (flush-only path —
    /// rare, so a full rewrite here is fine).
    fn persist_rewrite(&self, labels: &[String]) {
        let Some(path) = &self.inner.persist_path else {
            return;
        };
        let body: String = labels
            .iter()
            .map(|l| serde_json::to_string(&json!({ "label": l })).unwrap_or_default())
            .map(|mut s| {
                s.push('\n');
                s
            })
            .collect();
        if let Err(e) = std::fs::write(path, body) {
            tracing::warn!(path = %path.display(), error = %e, "could not persist pending queue");
        }
    }

    /// Drain pending writes once each before `deadline` elapses (graceful
    /// shutdown / SIGTERM-SIGINT handler). Successful jobs leave the queue;
    /// still-failing ones stay persisted for the next start.
    pub async fn flush(&self, deadline: Duration) -> usize {
        let snapshot: Vec<PendingEntry> = {
            let mut pending = self
                .inner
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *pending)
        };
        if snapshot.is_empty() {
            return 0;
        }
        let drained = tokio::time::timeout(deadline, async {
            let mut ok_labels = Vec::new();
            for entry in &snapshot {
                if (entry.job)().await.is_ok() {
                    ok_labels.push(entry.label.clone());
                    tracing::info!(write = %entry.label, "flushed pending L0 write");
                }
            }
            ok_labels
        })
        .await;

        let ok: Vec<String> = drained.unwrap_or_default();
        let remaining: Vec<PendingEntry> = snapshot
            .into_iter()
            .filter(|e| !ok.contains(&e.label))
            .collect();
        let n = remaining.len();
        {
            let mut pending = self
                .inner
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *pending = remaining;
        }
        if n > 0 {
            let labels: Vec<String> = {
                self.inner
                    .pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .iter()
                    .map(|e| e.label.clone())
                    .collect()
            };
            self.persist_rewrite(&labels);
        } else if let Some(path) = &self.inner.persist_path {
            let _ = std::fs::remove_file(path);
        }
        tracing::info!(
            drained = ok.len(),
            remaining = n,
            "write-back flush complete"
        );
        n
    }
}

/// Bounded exponential-backoff retry (Vanta memory engine `withL0Retry`): `attempts`
/// attempts, sleeping `base_ms << i` between them (500→1000→2000 by
/// default). Every failure is retried — callers pass only retryable work.
pub async fn with_l0_retry<F, Fut>(mut f: F, attempts: u32, base_ms: u64) -> Result<(), String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let mut last_err = String::new();
    for attempt in 0..attempts {
        match f().await {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = e;
                tracing::warn!(attempt = attempt + 1, attempts, "L0 write attempt failed");
                if attempt + 1 < attempts {
                    tokio::time::sleep(Duration::from_millis(base_ms << attempt)).await;
                }
            }
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    fn job_from_counter(counter: Arc<AtomicU32>, fail_times: u32) -> L0Job {
        Arc::new(move || {
            let c = Arc::clone(&counter);
            Box::pin(async move {
                if c.fetch_add(1, Ordering::SeqCst) < fail_times {
                    Err("upstream 503".to_string())
                } else {
                    Ok(())
                }
            }) as L0Future
        })
    }

    #[tokio::test]
    async fn retry_backoff_recovers_on_third_attempt_with_expected_wait() {
        let counter = Arc::new(AtomicU32::new(0));
        let job = job_from_counter(Arc::clone(&counter), 2);
        let started = std::time::Instant::now();
        // base 10ms → waits 10ms + 20ms between the three attempts.
        let result = with_l0_retry(|| job(), 3, 10).await;
        assert!(result.is_ok());
        assert_eq!(counter.load(Ordering::SeqCst), 3);
        // Two backoffs of 10ms+20ms must have elapsed (≥30ms total).
        assert!(started.elapsed() >= Duration::from_millis(30));
    }

    #[tokio::test]
    async fn retry_exhaustion_returns_last_error() {
        let counter = Arc::new(AtomicU32::new(0));
        let job = job_from_counter(Arc::clone(&counter), u32::MAX);
        let result = with_l0_retry(|| job(), 3, 1).await;
        assert_eq!(result.unwrap_err(), "upstream 503");
        assert_eq!(counter.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn track_enqueues_after_retry_exhaustion_and_persists() {
        let dir = std::env::temp_dir().join(format!("vanta-wb-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let path = dir.join("pending.json");
        let wb = WriteBack::new(Some(path.clone()));
        let counter = Arc::new(AtomicU32::new(0));

        let c2 = Arc::clone(&counter);
        let failing: L0Job = Arc::new(move || {
            let c = Arc::clone(&c2);
            Box::pin(async move {
                c.fetch_add(1, Ordering::SeqCst);
                Err::<(), String>("always fails".into())
            }) as L0Future
        });
        wb.track("turn-42", failing);

        // Wait for the spawned task to exhaust retries (base is 500ms → ~1.5s).
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert_eq!(wb.pending_count(), 1, "failed write queued");
        assert!(counter.load(Ordering::SeqCst) >= 3, "three attempts made");

        let persisted = std::fs::read_to_string(&path).expect("persisted file");
        assert!(
            persisted.contains("turn-42"),
            "label persisted: {persisted}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn flush_drains_pending_queue_within_deadline() {
        // No persist path → in-memory only.
        let wb = WriteBack::new(None);
        let calls = Arc::new(AtomicU32::new(0));
        let c2 = Arc::clone(&calls);
        let now_ok: L0Job = Arc::new(move || {
            let c = Arc::clone(&c2);
            Box::pin(async move {
                c.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }) as L0Future
        });
        wb.enqueue(PendingEntry {
            label: "queued-turn".into(),
            job: now_ok,
        });
        assert_eq!(wb.pending_count(), 1);

        let remaining = wb.flush(Duration::from_secs(5)).await;
        assert_eq!(remaining, 0, "healthy job drained");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(wb.pending_count(), 0);
    }

    #[tokio::test]
    async fn flush_keeps_still_failing_jobs_for_next_start() {
        let wb = WriteBack::new(None);
        let dead: L0Job = Arc::new(|| Box::pin(async { Err("down".into()) }) as L0Future);
        wb.enqueue(PendingEntry {
            label: "doomed".into(),
            job: dead,
        });
        let remaining = wb.flush(Duration::from_secs(5)).await;
        assert_eq!(remaining, 1);
        assert_eq!(wb.pending_count(), 1, "still-failing write stays queued");
    }

    /// FIND-909 RED: the disabled coordinator is the control arm of the
    /// overhead bench — it must not spawn, run, or queue anything.
    #[tokio::test]
    async fn disabled_writeback_never_runs_the_job() {
        let wb = WriteBack::with_enabled(None, false);
        let counter = Arc::new(AtomicU32::new(0));
        wb.track("turn-off", job_from_counter(Arc::clone(&counter), 0));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            counter.load(Ordering::SeqCst),
            0,
            "disabled → job never runs"
        );
        assert_eq!(wb.pending_count(), 0, "disabled → nothing queued");
    }

    /// The default constructor keeps the production behaviour: the job runs.
    #[tokio::test]
    async fn enabled_writeback_runs_the_job() {
        let wb = WriteBack::with_enabled(None, true);
        let counter = Arc::new(AtomicU32::new(0));
        wb.track("turn-on", job_from_counter(Arc::clone(&counter), 0));
        for _ in 0..100 {
            if counter.load(Ordering::SeqCst) == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(counter.load(Ordering::SeqCst), 1, "enabled → job ran once");
        assert_eq!(wb.pending_count(), 0);
    }

    #[test]
    fn default_backoff_schedule_matches_standard_schedule() {
        // Contract check without waiting: base<<i for i=0..2.
        assert_eq!(
            [0u64, 1, 2].map(|i| DEFAULT_BASE_MS << i),
            [500, 1000, 2000]
        );
        assert_eq!(DEFAULT_ATTEMPTS, 3);
    }

    #[test]
    fn two_enqueues_append_without_clobber() {
        // PRX-08 S5 RED: persist must be incremental (JSONL append), not a
        // full-file rewrite per failure.
        let dir = std::env::temp_dir().join(format!("vanta-wb-app-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let path = dir.join("pending.jsonl");
        let wb = WriteBack::new(Some(path.clone()));
        let dead: L0Job = Arc::new(|| Box::pin(async { Err("x".into()) }) as L0Future);
        wb.enqueue(PendingEntry {
            label: "first".into(),
            job: dead.clone(),
        });
        wb.enqueue(PendingEntry {
            label: "second".into(),
            job: dead,
        });
        let body = std::fs::read_to_string(&path).expect("persisted file");
        assert_eq!(body.lines().count(), 2, "one line per failure: {body}");
        assert!(body.contains("first") && body.contains("second"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enqueue_evicts_oldest_when_at_capacity() {
        let wb = WriteBack::new(None);
        let dead: L0Job = Arc::new(|| Box::pin(async { Err("x".into()) }) as L0Future);
        for i in 0..MAX_PENDING_ENTRIES {
            wb.enqueue(PendingEntry {
                label: format!("item-{i}"),
                job: dead.clone(),
            });
        }
        assert_eq!(wb.pending_count(), MAX_PENDING_ENTRIES);
        assert_eq!(
            wb.pending_labels().first().map(|s| s.as_str()),
            Some("item-0")
        );

        // Push one more: item-0 must be evicted, new length still MAX_PENDING_ENTRIES
        wb.enqueue(PendingEntry {
            label: "overflow".into(),
            job: dead,
        });
        assert_eq!(wb.pending_count(), MAX_PENDING_ENTRIES);
        let labels = wb.pending_labels();
        assert_eq!(labels.first().map(|s| s.as_str()), Some("item-1"));
        assert_eq!(labels.last().map(|s| s.as_str()), Some("overflow"));
    }
}
