//! In-process rate limiter (D24: no Redis, D35: default 60 req/min).
//!
//! Sliding window of 60s keyed by `user_id×space_id×model` (FIND-1146:
//! scoped to the authenticated identity, not client-supplied headers alone).
//! Thread-safe via a single Mutex over the window map; fail-open on upstream
//! `5xx` outages (Vanta memory engine guard.ts:40-51): degraded → allow + warn
//! log, never block the wire. Upstream `429` never flips degraded (disabling
//! our limiter during a `429` amplifies the storm).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde_json::json;

/// Sliding window size (canonical specification).
pub const WINDOW_MS: u64 = 60_000;

/// Hard cap on tracked buckets (PRX-08 S4): the map was unbounded.
pub const MAX_BUCKETS: usize = 10_000;

/// Outcome of one rate-limit check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateDecision {
    Allowed { remaining: u32 },
    Limited { retry_after_secs: u64 },
}

struct Bucket {
    hits: VecDeque<u64>,
}

/// Composite bucket key scoped by authenticated identity + space + model.
/// Structured fields eliminate delimiter-collision bugs from untrusted
/// `space_id` / JSON `model` values.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BucketKey {
    user_id: String,
    space_id: String,
    model: String,
}

/// In-process sliding-window limiter. Local-first by design (D37 accepted:
/// state is lost across instances — single-instance deployment).
pub struct RateLimiter {
    limit: u32,
    window_ms: u64,
    /// Conscience flag (D24/Vanta memory engine guard.ts): true → allow everything + warn.
    degraded: AtomicBool,
    buckets: Mutex<HashMap<BucketKey, Bucket>>,
    /// Total 429 decisions ever returned (monotonic, `/snapshot` telemetry).
    hits: AtomicU64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn bucket_key(user_id: &str, space_id: &str, model: &str) -> BucketKey {
    BucketKey {
        user_id: user_id.to_string(),
        space_id: space_id.to_string(),
        model: model.to_string(),
    }
}

/// Drop a fully-expired bucket if any, else the bucket whose oldest hit is
/// stalest (empty buckets sort first). Single linear scan, only on the
/// insert that overflows the cap — steady state pays nothing.
fn evict_oldest_bucket(buckets: &mut HashMap<BucketKey, Bucket>, now: u64, window_ms: u64) {
    let victim = buckets
        .iter()
        .min_by_key(|(_, b)| {
            // Empty or fully-expired buckets first, then stalest oldest-hit.
            let expired = b
                .hits
                .back()
                .copied()
                .is_none_or(|t| now.saturating_sub(t) >= window_ms);
            (!expired, b.hits.front().copied().unwrap_or(0))
        })
        .map(|(k, _)| k.clone());
    if let Some(victim) = victim {
        buckets.remove(&victim);
    }
}

impl RateLimiter {
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            window_ms: WINDOW_MS,
            degraded: AtomicBool::new(false),
            buckets: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0),
        }
    }

    /// Configured requests-per-minute limit.
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// Total rate-limited (429) decisions since process start.
    pub fn hits_total(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    pub fn set_degraded(&self, degraded: bool) {
        self.degraded.store(degraded, Ordering::Relaxed);
    }

    pub fn is_degraded(&self) -> bool {
        self.degraded.load(Ordering::Relaxed)
    }

    /// Consume one slot for (`user_id`, `space_id`, `model`) if under the limit.
    ///
    /// Fail-open contract (guard.ts:40-51): a degraded mechanism allows the
    /// request through with a warning instead of failing the wire.
    pub fn check(&self, user_id: &str, space_id: &str, model: &str) -> RateDecision {
        if self.is_degraded() {
            tracing::warn!(
                user_id = %user_id,
                space_id = %space_id,
                model = %model,
                "rate-limiter degraded — allowing request (fail-open)"
            );
            return RateDecision::Allowed {
                remaining: self.limit,
            };
        }

        let now = now_ms();
        // Poison recovery: a panicking holder must not take down limiting
        // forever; recover the guard and continue (fail-conscious, not
        // fail-closed).
        let mut buckets = match self.buckets.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let key = bucket_key(user_id, space_id, model);
        if !buckets.contains_key(&key) && buckets.len() >= MAX_BUCKETS {
            evict_oldest_bucket(&mut buckets, now, self.window_ms);
        }
        let bucket = buckets.entry(key).or_insert_with(|| Bucket {
            hits: VecDeque::new(),
        });

        while let Some(&ts) = bucket.hits.front() {
            if now.saturating_sub(ts) < self.window_ms {
                break;
            }
            bucket.hits.pop_front();
        }

        if bucket.hits.len() as u32 >= self.limit {
            self.hits.fetch_add(1, Ordering::Relaxed);
            // Oldest hit leaves the window at ts + window → retry then.
            let oldest = *bucket.hits.front().unwrap_or(&now);
            let retry_after_secs = ((oldest + self.window_ms).saturating_sub(now) / 1000).max(1);
            return RateDecision::Limited { retry_after_secs };
        }

        bucket.hits.push_back(now);
        RateDecision::Allowed {
            remaining: self.limit - bucket.hits.len() as u32,
        }
    }
}

/// Consecutive upstream failures (`5xx`) that flip the limiter into
/// degraded (PRX-01, decisión 6; FIND-1146: `429` never degrades).
pub const DEGRADED_ENTER_FAILURES: u32 = 3;
/// Consecutive upstream successes (< 400) that recover out of degraded
/// (PRX-01, decisión 6).
pub const DEGRADED_EXIT_SUCCESSES: u32 = 5;

/// Upstream health tracker (PRX-01 S4 + FIND-1146): observes upstream HTTP
/// statuses and tells the caller when to flip [`RateLimiter::set_degraded`].
/// - failure = `5xx` → failures+=1, successes reset
/// - success = `status < 400` → successes+=1, failures reset
/// - neutral = `4xx` (including `429`) → no state change (streaks preserved;
///   an upstream `429` must never disable our own limiter and amplify the storm)
///
/// Atomics shared via `Arc` across tasks: a lost race only delays the flip
/// by one observation — acceptable for a heuristic flag.
pub struct UpstreamHealth {
    failures: AtomicU32,
    successes: AtomicU32,
}

impl UpstreamHealth {
    pub fn new() -> Self {
        Self {
            failures: AtomicU32::new(0),
            successes: AtomicU32::new(0),
        }
    }

    /// Observe one upstream status. Returns `Some(true)` when the caller
    /// should enter degraded, `Some(false)` when it should recover,
    /// `None` otherwise (idempotent past the threshold — safe to re-apply).
    pub fn observe(&self, status: u16) -> Option<bool> {
        if (500..600).contains(&status) {
            self.successes.store(0, Ordering::Relaxed);
            let failures = self.failures.fetch_add(1, Ordering::Relaxed) + 1;
            return (failures >= DEGRADED_ENTER_FAILURES).then_some(true);
        }
        if status < 400 {
            self.failures.store(0, Ordering::Relaxed);
            let successes = self.successes.fetch_add(1, Ordering::Relaxed) + 1;
            return (successes >= DEGRADED_EXIT_SUCCESSES).then_some(false);
        }
        None
    }
}

impl Default for UpstreamHealth {
    fn default() -> Self {
        Self::new()
    }
}

fn header_value(value: &str) -> axum::http::HeaderValue {
    value
        .parse()
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("0"))
}

/// Build the 429 response with `Retry-After` + `x-ratelimit-*` headers
/// (specification parity: guard.ts:111-121).
pub fn limited_response(
    space_id: &str,
    model: &str,
    limit: u32,
    decision: RateDecision,
) -> axum::response::Response<Body> {
    let retry_after_secs = match decision {
        RateDecision::Limited { retry_after_secs } => retry_after_secs,
        RateDecision::Allowed { .. } => 0,
    };
    let body = json!({
        "error": {
            "type": "rate_limit_error",
            "message": format!(
                "rate limit exceeded for space `{space_id}` × model `{model}` ({limit} req/min); retry in {retry_after_secs}s"
            )
        }
    });
    let mut headers = HeaderMap::new();
    headers.insert("retry-after", header_value(&retry_after_secs.to_string()));
    headers.insert("x-ratelimit-limit", header_value(&limit.to_string()));
    headers.insert("x-ratelimit-remaining", header_value("0"));
    headers.insert(
        "x-ratelimit-reset",
        header_value(&retry_after_secs.to_string()),
    );
    (StatusCode::TOO_MANY_REQUESTS, headers, axum::Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn sliding_window_blocks_excess_and_sets_retry_after() {
        let rl = RateLimiter::new(3);
        assert!(matches!(
            rl.check("u1", "sp1", "gpt-x"),
            RateDecision::Allowed { remaining: 2 }
        ));
        assert!(matches!(
            rl.check("u1", "sp1", "gpt-x"),
            RateDecision::Allowed { remaining: 1 }
        ));
        assert!(matches!(
            rl.check("u1", "sp1", "gpt-x"),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            rl.check("u1", "sp1", "gpt-x"),
            RateDecision::Limited {
                retry_after_secs: 1..
            }
        ));
    }

    #[test]
    fn limited_response_carries_429_retry_after_and_ratelimit_headers() {
        let rl = RateLimiter::new(1);
        let _ = rl.check("u1", "s", "m");
        let decision = rl.check("u1", "s", "m");
        let resp = limited_response("s", "m", 1, decision);
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
        let h = resp.headers();
        let retry_after = h["retry-after"]
            .to_str()
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        assert!(
            (1..=60).contains(&retry_after),
            "retry-after must be within the window, got {retry_after}"
        );
        assert_eq!(h["x-ratelimit-limit"], "1");
        assert_eq!(h["x-ratelimit-remaining"], "0");
        assert_eq!(h["x-ratelimit-reset"], h["retry-after"]);
    }

    #[test]
    fn concurrent_threads_cannot_overshoot_the_window() {
        let rl = Arc::new(RateLimiter::new(5));
        const THREADS: usize = 8;
        const CHECKS: usize = 50;
        let mut handles = Vec::with_capacity(THREADS);
        for _ in 0..THREADS {
            let rl = Arc::clone(&rl);
            handles.push(std::thread::spawn(move || {
                let mut allowed = 0usize;
                for _ in 0..CHECKS {
                    if matches!(
                        rl.check("u1", "shared", "model-a"),
                        RateDecision::Allowed { .. }
                    ) {
                        allowed += 1;
                    }
                }
                allowed
            }));
        }
        let total: usize = handles.into_iter().map(|h| h.join().expect("thread")).sum();
        assert_eq!(total, 5, "sliding window admitted exactly the limit");
    }

    #[test]
    fn fail_open_when_degraded_allows_over_limit_with_flag_set() {
        let rl = RateLimiter::new(2);
        rl.set_degraded(true);
        assert!(rl.is_degraded());
        for _ in 0..10 {
            assert!(matches!(
                rl.check("u1", "d", "m"),
                RateDecision::Allowed { .. }
            ));
        }
        // Recovering the conscience restores enforcement.
        rl.set_degraded(false);
        assert!(matches!(
            rl.check("u1", "d", "m"),
            RateDecision::Allowed { .. }
        ));
        assert!(matches!(
            rl.check("u1", "d", "m"),
            RateDecision::Allowed { .. }
        ));
        assert!(matches!(
            rl.check("u1", "d", "m"),
            RateDecision::Limited {
                retry_after_secs: 1..
            }
        ));
    }

    #[test]
    fn different_space_or_model_gets_independent_bucket() {
        let rl = RateLimiter::new(1);
        assert!(matches!(
            rl.check("u1", "a", "m1"),
            RateDecision::Allowed { .. }
        ));
        assert!(matches!(
            rl.check("u1", "a", "m1"),
            RateDecision::Limited { .. }
        ));
        assert!(matches!(
            rl.check("u1", "a", "m2"),
            RateDecision::Allowed { .. }
        ));
        assert!(matches!(
            rl.check("u1", "b", "m1"),
            RateDecision::Allowed { .. }
        ));
    }

    #[test]
    fn different_user_id_gets_independent_bucket() {
        let rl = RateLimiter::new(1);
        assert!(matches!(
            rl.check("user-a", "sp1", "gpt-x"),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            rl.check("user-a", "sp1", "gpt-x"),
            RateDecision::Limited { .. }
        ));
        assert!(matches!(
            rl.check("user-b", "sp1", "gpt-x"),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            rl.check("user-b", "sp1", "gpt-x"),
            RateDecision::Limited { .. }
        ));
    }

    #[test]
    fn separator_in_space_or_model_cannot_collide_buckets() {
        let rl = RateLimiter::new(1);
        assert!(matches!(
            rl.check("u1", "a\u{1f}b", "c"),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            rl.check("u1", "a", "b\u{1f}c"),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            rl.check("u1\u{1f}a", "b", "c"),
            RateDecision::Allowed { remaining: 0 }
        ));
    }

    #[test]
    fn window_expiry_frees_slots_without_sleeping_the_test_clock() {
        // Direct clock manipulation via a short window keeps this test fast
        // and deterministic: 20ms window, wait 30ms.
        let mut rl = RateLimiter::new(1);
        rl.window_ms = 20;
        assert!(matches!(
            rl.check("u1", "t", "m"),
            RateDecision::Allowed { .. }
        ));
        assert!(matches!(
            rl.check("u1", "t", "m"),
            RateDecision::Limited { .. }
        ));
        std::thread::sleep(Duration::from_millis(30));
        assert!(matches!(
            rl.check("u1", "t", "m"),
            RateDecision::Allowed { .. }
        ));
    }

    #[test]
    fn hits_counter_counts_only_limited_decisions_and_exposes_limit() {
        let rl = RateLimiter::new(2);
        assert_eq!(rl.limit(), 2);
        assert_eq!(rl.hits_total(), 0);
        let _ = rl.check("u1", "s", "m");
        let _ = rl.check("u1", "s", "m");
        assert_eq!(rl.hits_total(), 0, "allowed decisions don't count");
        let _ = rl.check("u1", "s", "m");
        let _ = rl.check("u1", "s", "m");
        assert_eq!(rl.hits_total(), 2, "each 429 decision counts");
    }

    // PRX-01 S4 + FIND-1146: upstream health — 3×5xx → degraded, 5×éxito → recover;
    // 429 is neutral and must NEVER trip degraded.

    #[test]
    fn three_consecutive_5xx_trip_degraded() {
        let h = UpstreamHealth::new();
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(502), None);
        assert_eq!(h.observe(500), Some(true));
    }

    #[test]
    fn consecutive_429_never_trip_degraded() {
        let h = UpstreamHealth::new();
        for _ in 0..10 {
            assert_eq!(h.observe(429), None, "upstream 429 must never degrade");
        }
    }

    #[test]
    fn neutral_4xx_including_429_preserves_streaks() {
        let h = UpstreamHealth::new();
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(500), None);
        assert_eq!(h.observe(400), None, "neutral touches nothing");
        assert_eq!(h.observe(429), None, "429 neutral touches nothing");
        assert_eq!(h.observe(499), None, "neutral touches nothing");
        assert_eq!(h.observe(500), Some(true), "5xx streak survived neutrals");
        for _ in 0..4 {
            assert_eq!(h.observe(200), None);
        }
        assert_eq!(h.observe(429), None, "429 must not count as success");
        assert_eq!(h.observe(200), Some(false), "5th success recovers");
    }

    #[test]
    fn success_resets_failure_streak() {
        let h = UpstreamHealth::new();
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(200), None, "one success resets failures");
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(500), Some(true));
    }

    #[test]
    fn five_consecutive_successes_recover() {
        let h = UpstreamHealth::new();
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(503), None);
        assert_eq!(h.observe(503), Some(true));
        for _ in 0..4 {
            assert_eq!(h.observe(200), None);
        }
        assert_eq!(h.observe(201), Some(false));
    }

    #[test]
    fn failure_resets_success_streak() {
        let h = UpstreamHealth::new();
        for _ in 0..4 {
            assert_eq!(h.observe(200), None);
        }
        assert_eq!(h.observe(503), None, "failure resets successes");
        for _ in 0..4 {
            assert_eq!(h.observe(200), None);
        }
        assert_eq!(h.observe(200), Some(false));
    }

    #[test]
    fn status_boundaries_classify_per_spec() {
        // éxito = status < 400; fracaso = 5xx; resto (incl. 429) neutral.
        let h = UpstreamHealth::new();
        assert_eq!(h.observe(399), None, "399 is success (streak 1)");
        assert_eq!(h.observe(400), None, "400 neutral");
        assert_eq!(h.observe(428), None, "428 neutral");
        assert_eq!(h.observe(429), None, "429 neutral (never degrades)");
        assert_eq!(h.observe(430), None, "430 neutral");
        assert_eq!(h.observe(500), None, "500 failure (streak 1)");
        assert_eq!(h.observe(599), None, "599 failure (streak 2)");
        assert_eq!(h.observe(503), Some(true), "third 5xx trips degraded");
    }

    #[test]
    fn bucket_map_is_capped_with_newest_kept() {
        // PRX-08 S4 RED: unbounded bucket map must stay at MAX_BUCKETS.
        let rl = RateLimiter::new(1_000_000);
        for i in 0..=MAX_BUCKETS {
            assert!(matches!(
                rl.check("u1", &format!("space-{i}"), "m"),
                RateDecision::Allowed { .. }
            ));
        }
        let buckets = rl.buckets.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(buckets.len(), MAX_BUCKETS);
        assert!(buckets.contains_key(&bucket_key("u1", "space-10000", "m")));
    }
}
