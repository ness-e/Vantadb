//! Verbatim forwarding engine: strip hop-by-hop headers, forward bytes
//! unmodified, stream the upstream response back without buffering.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Response};
use bytes::Bytes;
use reqwest::Client;

use crate::config::{UpstreamConfig, DEFAULT_CONNECT_TIMEOUT_SECS};
use crate::error::ProxyError;

/// Base backoff between PRX-02 failover attempts (decisión 4).
pub const FAILOVER_BASE_BACKOFF_MS: u64 = 100;
/// Cap for the exponential backoff (decisión 4).
pub const FAILOVER_MAX_BACKOFF_MS: u64 = 2000;
/// Consecutive failures after which an upstream is skipped (decisión 5 —
/// mirrors `DEGRADED_ENTER_FAILURES` in rate_limit.rs).
pub const FAILOVER_SKIP_AFTER_FAILURES: u32 = 3;
/// Maximum `Retry-After` delay honored on HTTP `429` failover (RFC 9110 §10.2.3).
pub const FAILOVER_MAX_RETRY_AFTER_SECS: u64 = 30;

/// True when an upstream HTTP status should trigger failover to the next
/// upstream: 429 (quota) or 5xx (broken). Same partition as
/// `UpstreamHealth::observe` — other 4xx is a client error, retrying
/// elsewhere won't help. Pure and total.
pub fn is_retryable_status(status: u16) -> bool {
    status == 429 || (500..600).contains(&status)
}

/// RFC 9110 §9.2.2 idempotent HTTP methods safe to retry after an upstream
/// HTTP 429/5xx response or post-send transport error. Non-idempotent methods
/// (`POST`, `PATCH`) are deliberately excluded unless the request carries a
/// valid `Idempotency-Key` header (decisión A3) so requests that may already
/// have reached the upstream are never replayed (avoiding duplicate side
/// effects or billing).
pub fn is_idempotent_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::GET | Method::HEAD | Method::OPTIONS | Method::PUT | Method::DELETE
    )
}

/// True when the request carries **exactly one** `Idempotency-Key` header
/// whose value is valid UTF-8, non-empty, not whitespace-only, and free of
/// control characters (`char::is_control`). Fail-closed: if the header is
/// absent, duplicated (even with valid or identical values, since
/// `filter_headers` collapses duplicates via `insert`), malformed, empty,
/// whitespace-only, non-UTF-8, or contains control characters, returns
/// `false`.
pub fn has_idempotency_key(headers: &HeaderMap) -> bool {
    let mut seen = false;
    for value in headers.get_all("idempotency-key") {
        if seen {
            return false;
        }
        seen = true;
        let Ok(s) = value.to_str() else {
            return false;
        };
        if s.trim().is_empty() || s.chars().any(char::is_control) {
            return false;
        }
    }
    seen
}

/// Parse RFC 9110 §10.2.3 `Retry-After` delta-seconds (trimmed non-negative
/// ASCII decimal integer) capped to `max_secs`. Returns `None` when
/// `max_secs == 0`, or when absent, empty, negative, non-numeric (including
/// HTTP-dates or leading `+`), or non-UTF-8. Digit-only strings that overflow
/// `u64` saturate to `max_secs`.
pub fn parse_retry_after(headers: &reqwest::header::HeaderMap, max_secs: u64) -> Option<Duration> {
    if max_secs == 0 {
        return None;
    }
    let value = headers.get(reqwest::header::RETRY_AFTER)?;
    let raw = value.to_str().ok()?.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs = match raw.parse::<u64>() {
        Ok(v) => v,
        Err(e) if *e.kind() == std::num::IntErrorKind::PosOverflow => max_secs,
        Err(_) => return None,
    };
    Some(Duration::from_secs(secs.min(max_secs)))
}

/// Deterministic exponential base backoff for failover attempt `attempt`
/// (0-based): `min(base_ms * 2^attempt, max_ms)`, saturating. Pure — exact
/// values unit-tested. Runtime retries layer bounded ±25% jitter via
/// [`backoff_delay_with_jitter`].
pub fn backoff_delay(attempt: u32, base_ms: u64, max_ms: u64) -> Duration {
    let scaled = base_ms.saturating_mul(1u64 << attempt.min(31));
    Duration::from_millis(scaled.min(max_ms))
}

/// Bounded ±25% jitter over [`backoff_delay`], uniformly mapped across
/// `[0.75 * base, min(1.25 * base, max_ms)]` so retries spread out without
/// exceeding `max_ms` or piling up on the cap. Overflow-safe via `u128`.
fn backoff_delay_with_jitter(attempt: u32, base_ms: u64, max_ms: u64, sample: u64) -> Duration {
    let base = backoff_delay(attempt, base_ms, max_ms).as_millis() as u128;
    let cap = max_ms as u128;
    let min_ms = base.saturating_mul(750) / 1000;
    let max_jittered = (base.saturating_mul(1250) / 1000).min(cap).max(min_ms);
    let span = max_jittered - min_ms;
    let offset = if span == 0 {
        0
    } else {
        u128::from(sample) % (span + 1)
    };
    Duration::from_millis((min_ms + offset).min(u64::MAX as u128) as u64)
}

/// Monotonic + wall-clock mixed entropy sample (SplitMix64 finalizer) so
/// concurrent retries waking in the same tick diverge with zero extra deps.
fn jitter_sample() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let mut z = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Per-upstream consecutive-failure counters (PRX-02 decisión 5). Hysteresis
/// without timers: skip at ≥3 consecutive failures, reset on one success,
/// fail-open (try all) when everything is skipped so a full outage still
/// surfaces the real upstream status instead of a synthetic error.
#[derive(Debug, Default)]
pub struct UpstreamHealthSet {
    failures: Vec<u32>,
}

impl UpstreamHealthSet {
    /// Counter set sized for `n` upstreams; auto-grows on out-of-range index.
    pub fn new(n: usize) -> Self {
        Self {
            failures: vec![0; n],
        }
    }

    /// True when upstream `i` should be skipped this round.
    pub fn should_skip(&self, i: usize) -> bool {
        self.failures
            .get(i)
            .is_some_and(|&f| f >= FAILOVER_SKIP_AFTER_FAILURES)
    }

    /// True when every upstream is skipped — caller must fail-open.
    pub fn all_skipped(&self, n: usize) -> bool {
        n > 0 && (0..n).all(|i| self.should_skip(i))
    }

    /// One success clears the streak (fast recovery on probe).
    pub fn note_success(&mut self, i: usize) {
        if let Some(slot) = self.failures.get_mut(i) {
            *slot = 0;
        }
    }

    /// One failure (retryable status or transport error) extends the streak.
    pub fn note_failure(&mut self, i: usize) {
        if self.failures.len() <= i {
            self.failures.resize(i + 1, 0);
        }
        self.failures[i] = self.failures[i].saturating_add(1);
    }
}

/// Headers that must not be forwarded (RFC 9110 §7.6.1) plus framing headers
/// the HTTP client manages itself.
const HOP_BY_HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "trailers",
    "transfer-encoding",
    "upgrade",
    // Framing / routing headers owned by the forwarder:
    "host",
    "content-length",
    // Proxy-consumed credential (D34): the internal user key must never leak
    // to the upstream.
    "x-vanta-user-key",
];

fn is_hop_by_hop(name: &str) -> bool {
    HOP_BY_HOP.iter().any(|h| name.eq_ignore_ascii_case(h))
}

fn filter_headers(src: &HeaderMap, out: &mut reqwest::header::HeaderMap) {
    for (name, value) in src {
        if !is_hop_by_hop(name.as_str()) {
            if let (Ok(n), Ok(v)) = (
                reqwest::header::HeaderName::from_bytes(name.as_str().as_bytes()),
                reqwest::header::HeaderValue::from_bytes(value.as_bytes()),
            ) {
                out.insert(n, v);
            }
        }
    }
}

fn response_headers_into_axum(src: &reqwest::header::HeaderMap) -> axum::http::HeaderMap {
    let mut out = axum::http::HeaderMap::with_capacity(src.len());
    for (name, value) in src {
        if is_hop_by_hop(name.as_str()) {
            continue;
        }
        if let (Ok(n), Ok(v)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            out.insert(n, v);
        }
    }
    out
}

/// Shared forwarder holding the pooled HTTP client plus PRX-02 failover
/// health (per-upstream consecutive-failure counters, shared across clones).
#[derive(Clone)]
pub struct Forwarder {
    client: Client,
    failover_health: std::sync::Arc<std::sync::Mutex<UpstreamHealthSet>>,
}

impl Forwarder {
    /// Build a forwarder with a dedicated connect timeout
    /// (`min(DEFAULT_CONNECT_TIMEOUT_SECS, forward_timeout_secs.max(1))`) and
    /// an idle `read_timeout` of `cfg.forward_timeout_secs`. Using
    /// `read_timeout` instead of a total request timeout prevents cutting long,
    /// active SSE streams while still timing out stalled upstreams.
    ///
    /// # Errors
    /// Returns [`ProxyError::Config`] if the client cannot be built.
    pub fn new(cfg: &UpstreamConfig) -> Result<Self, ProxyError> {
        let connect_secs = DEFAULT_CONNECT_TIMEOUT_SECS.min(cfg.forward_timeout_secs.max(1));
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(connect_secs))
            .read_timeout(Duration::from_secs(cfg.forward_timeout_secs))
            .build()
            .map_err(|e| ProxyError::Config(format!("http client: {e}")))?;
        Ok(Self {
            client,
            failover_health: std::sync::Arc::new(std::sync::Mutex::new(UpstreamHealthSet::new(1))),
        })
    }

    /// Send one request to one upstream and return the raw response so the
    /// caller can inspect the status before streaming (failover needs the
    /// status without consuming the body). On error, also reports whether the
    /// failure occurred pre-send (`reqwest::Error::is_connect()`), which is
    /// safe to retry even for non-idempotent methods.
    async fn send_once(
        &self,
        cfg: &UpstreamConfig,
        method: Method,
        wire_path: &str,
        headers: &HeaderMap,
        body: Bytes,
    ) -> Result<reqwest::Response, (ProxyError, bool)> {
        let base = cfg.url.trim_end_matches('/');
        let url = format!("{base}{wire_path}");

        let mut upstream_headers = reqwest::header::HeaderMap::new();
        filter_headers(headers, &mut upstream_headers);
        if !cfg.api_key.is_empty() {
            let _ = upstream_headers.insert(
                reqwest::header::AUTHORIZATION,
                reqwest::header::HeaderValue::from_str(&format!("Bearer {}", cfg.api_key))
                    .map_err(|e| (ProxyError::Forward(format!("api key header: {e}")), false))?,
            );
        }

        self.client
            .request(convert_method(method), url)
            .headers(upstream_headers)
            .body(body)
            .send()
            .await
            .map_err(classify_send_with_retry)
    }

    /// Forward `body` verbatim to `{base_url}{wire_path}` and return the
    /// upstream response as a streaming axum response (no buffering — SSE-safe).
    ///
    /// # Errors
    /// - [`ProxyError::UpstreamTimeout`] → mapped to 504
    /// - [`ProxyError::UpstreamUnreachable`] → mapped to 502
    pub async fn forward(
        &self,
        cfg: &UpstreamConfig,
        method: Method,
        wire_path: &str,
        headers: &HeaderMap,
        body: Bytes,
    ) -> Result<Response<Body>, ProxyError> {
        let resp = self
            .send_once(cfg, method, wire_path, headers, body)
            .await
            .map_err(|(err, _)| err)?;
        into_axum(resp)
    }

    /// PRX-02 failover: try `upstreams` in config order with jittered
    /// exponential backoff between attempts.
    ///
    /// Retry safety (FIND-1165 + decisión A3):
    /// - Idempotent methods (`GET`/`HEAD`/`OPTIONS`/`PUT`/`DELETE`) and
    ///   `POST`/`PATCH` carrying a valid `Idempotency-Key` header retry on
    ///   429/5xx responses and transport errors.
    /// - Non-idempotent methods (`POST`/`PATCH`) without a valid
    ///   `Idempotency-Key` retry on pre-send connect errors (`is_connect()`)
    ///   and, only when `cfg.retry_post_on_429` is `true`, exclusively on
    ///   HTTP `429` (never on `5xx` or post-send errors).
    /// - On retried HTTP `429` responses, a valid RFC 9110 `Retry-After`
    ///   delta-seconds header overrides the jittered backoff, capped to
    ///   `min(FAILOVER_MAX_RETRY_AFTER_SECS, cfg.forward_timeout_secs.max(1))`.
    ///
    /// Unhealthy upstreams (≥3 consecutive failures) are skipped unless all are
    /// skipped (fail-open). Streaming starts only on the winning response
    /// (no buffering — SSE-safe).
    ///
    /// # Errors
    /// - [`ProxyError::Config`] when `upstreams` is empty (cannot happen via
    ///   `upstreams_resolved`, which always yields ≥1)
    /// - the last attempt's transport error when every upstream is down
    pub async fn forward_with_failover(
        &self,
        upstreams: &[UpstreamConfig],
        method: Method,
        wire_path: &str,
        headers: &HeaderMap,
        body: Bytes,
    ) -> Result<Response<Body>, ProxyError> {
        if upstreams.is_empty() {
            return Err(ProxyError::Config(
                "forward_with_failover: no upstreams configured".to_string(),
            ));
        }
        let request_is_retryable = is_idempotent_method(&method) || has_idempotency_key(headers);
        let fail_open = self
            .failover_health
            .lock()
            .map(|h| h.all_skipped(upstreams.len()))
            .unwrap_or(true);
        let mut failed_attempts: u32 = 0;
        let mut last_err: Option<ProxyError> = None;

        for (i, cfg) in upstreams.iter().enumerate() {
            if !fail_open && self.failover_health.lock().is_ok_and(|h| h.should_skip(i)) {
                continue;
            }
            match self
                .send_once(cfg, method.clone(), wire_path, headers, body.clone())
                .await
            {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let retryable = is_retryable_status(status);
                    let can_retry_status = retryable
                        && (request_is_retryable || (status == 429 && cfg.retry_post_on_429));
                    if can_retry_status
                        && Self::has_viable_later(upstreams, i, fail_open, &self.failover_health)
                    {
                        self.note_failover_failure(i);
                        let retry_after = if status == 429 {
                            parse_retry_after(
                                resp.headers(),
                                FAILOVER_MAX_RETRY_AFTER_SECS.min(cfg.forward_timeout_secs.max(1)),
                            )
                        } else {
                            None
                        };
                        drop(resp);
                        failed_attempts = failed_attempts.saturating_add(1);
                        if let Some(delay) = retry_after {
                            tokio::time::sleep(delay).await;
                        } else {
                            Self::sleep_backoff(failed_attempts).await;
                        }
                        continue;
                    }
                    if retryable {
                        self.note_failover_failure(i);
                    } else {
                        self.note_failover_success(i);
                    }
                    return into_axum(resp);
                }
                Err((e, is_connect)) => {
                    self.note_failover_failure(i);
                    let can_retry = request_is_retryable || is_connect;
                    if !can_retry
                        || !Self::has_viable_later(upstreams, i, fail_open, &self.failover_health)
                    {
                        return Err(e);
                    }
                    last_err = Some(e);
                    failed_attempts = failed_attempts.saturating_add(1);
                    Self::sleep_backoff(failed_attempts).await;
                }
            }
        }
        Err(last_err.unwrap_or(ProxyError::Forward(
            "all upstreams skipped by health, fail-open found none".to_string(),
        )))
    }

    /// True when at least one later candidate will be tried after index `i`.
    fn has_viable_later(
        upstreams: &[UpstreamConfig],
        i: usize,
        fail_open: bool,
        health: &std::sync::Arc<std::sync::Mutex<UpstreamHealthSet>>,
    ) -> bool {
        if i + 1 >= upstreams.len() {
            return false;
        }
        if fail_open {
            return true;
        }
        let Ok(h) = health.lock() else {
            return true;
        };
        ((i + 1)..upstreams.len()).any(|j| !h.should_skip(j))
    }

    /// Backoff sleep with bounded ±25% jitter before the next attempt
    /// (`failed_attempts` ≥ 1).
    async fn sleep_backoff(failed_attempts: u32) {
        let attempt = failed_attempts.saturating_sub(1);
        tokio::time::sleep(backoff_delay_with_jitter(
            attempt,
            FAILOVER_BASE_BACKOFF_MS,
            FAILOVER_MAX_BACKOFF_MS,
            jitter_sample(),
        ))
        .await;
    }

    fn note_failover_success(&self, i: usize) {
        if let Ok(mut h) = self.failover_health.lock() {
            h.note_success(i);
        }
    }

    fn note_failover_failure(&self, i: usize) {
        if let Ok(mut h) = self.failover_health.lock() {
            h.note_failure(i);
        }
    }
}

/// Convert a raw upstream response into a streaming axum response.
///
/// # Errors
/// Returns [`ProxyError::Forward`] when the response cannot be built.
fn into_axum(resp: reqwest::Response) -> Result<Response<Body>, ProxyError> {
    let status = resp.status();
    let resp_headers = response_headers_into_axum(resp.headers());
    // Streaming passthrough: chunks flow through as the upstream produces them.
    let stream = resp.bytes_stream();
    let mut builder = Response::builder().status(axum_status(status));
    if let Some(hm) = builder.headers_mut() {
        hm.extend(resp_headers);
    }
    builder
        .body(Body::from_stream(stream))
        .map_err(|e| ProxyError::Forward(format!("build response: {e}")))
}

fn convert_method(m: Method) -> reqwest::Method {
    reqwest::Method::from_bytes(m.as_str().as_bytes()).unwrap_or(reqwest::Method::POST)
}

fn axum_status(s: reqwest::StatusCode) -> axum::http::StatusCode {
    axum::http::StatusCode::from_u16(s.as_u16()).unwrap_or(axum::http::StatusCode::BAD_GATEWAY)
}

fn classify_send_with_retry(e: reqwest::Error) -> (ProxyError, bool) {
    let pre_send = e.is_connect();
    (classify_send(e), pre_send)
}

fn classify_send(e: reqwest::Error) -> ProxyError {
    if e.is_timeout() {
        ProxyError::UpstreamTimeout
    } else if e.is_connect() || e.is_request() {
        ProxyError::UpstreamUnreachable(e.to_string())
    } else {
        ProxyError::Forward(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_is_429_and_5xx_only() {
        // PRX-02 contrato: failover dispara en quota agotada y upstreams rotos.
        for status in [429, 500, 502, 503, 599] {
            assert!(is_retryable_status(status), "{status} must be retryable");
        }
        for status in [200, 201, 400, 401, 403, 404, 422] {
            assert!(
                !is_retryable_status(status),
                "{status} must NOT be retryable"
            );
        }
    }

    #[test]
    fn backoff_doubles_until_cap() {
        // PRX-02 contrato: backoff exponencial con valores exactos.
        let delays: Vec<u64> = (0..8)
            .map(|a| backoff_delay(a, 100, 2000).as_millis() as u64)
            .collect();
        assert_eq!(delays, vec![100, 200, 400, 800, 1600, 2000, 2000, 2000]);
    }

    #[test]
    fn backoff_saturates_without_overflow() {
        assert_eq!(backoff_delay(100, 100, 2000), Duration::from_millis(2000));
        assert_eq!(
            backoff_delay(u32::MAX, u64::MAX, u64::MAX),
            Duration::from_millis(u64::MAX)
        );
    }

    #[test]
    fn health_skips_after_three_failures_and_recovers_on_success() {
        // PRX-02 decisión 5: histéresis sin timers.
        let mut h = UpstreamHealthSet::new(2);
        assert!(!h.should_skip(0));
        h.note_failure(0);
        h.note_failure(0);
        assert!(!h.should_skip(0), "2 failures must not skip yet");
        h.note_failure(0);
        assert!(h.should_skip(0), "3 failures must skip");
        assert!(!h.should_skip(1), "sibling unaffected");
        h.note_success(0);
        assert!(!h.should_skip(0), "one success resets");
    }

    #[test]
    fn health_fail_open_when_all_skipped() {
        let mut h = UpstreamHealthSet::new(2);
        for i in 0..2 {
            for _ in 0..3 {
                h.note_failure(i);
            }
        }
        assert!(h.all_skipped(2));
        assert!(!UpstreamHealthSet::new(2).all_skipped(2));
        assert!(!h.all_skipped(0), "empty set never fail-opens");
    }

    #[test]
    fn is_idempotent_method_excludes_post_and_patch() {
        for m in [
            Method::GET,
            Method::HEAD,
            Method::OPTIONS,
            Method::PUT,
            Method::DELETE,
        ] {
            assert!(is_idempotent_method(&m), "{m} must be idempotent");
        }
        for m in [Method::POST, Method::PATCH] {
            assert!(!is_idempotent_method(&m), "{m} must NOT be idempotent");
        }
    }

    #[test]
    fn backoff_with_jitter_stays_bounded_and_varies() {
        // Attempt 0: base=100, cap=2000 → [75, 125].
        let samples: Vec<u64> = (0..128)
            .map(|s| backoff_delay_with_jitter(0, 100, 2000, s).as_millis() as u64)
            .collect();
        assert!(samples.iter().all(|&d| (75..=125).contains(&d)));
        let unique: std::collections::HashSet<u64> = samples.into_iter().collect();
        assert!(unique.len() > 1, "jitter must spread retry delays");

        // Attempt 5: base=2000 == cap → [1500, 2000], never exceeds max_ms.
        for s in [0, 17, 250, 500, 9999] {
            let d = backoff_delay_with_jitter(5, 100, 2000, s).as_millis() as u64;
            assert!(
                (1500..=2000).contains(&d),
                "capped jitter out of range: {d}"
            );
        }
    }

    #[test]
    fn backoff_with_jitter_saturates_without_overflow() {
        let d = backoff_delay_with_jitter(u32::MAX, u64::MAX, u64::MAX, u64::MAX);
        assert!(d <= Duration::from_millis(u64::MAX));
    }

    #[test]
    fn has_idempotency_key_validates_strictly_and_fails_closed() {
        // Absent → false.
        assert!(!has_idempotency_key(&HeaderMap::new()));

        // Valid (case-insensitive header name).
        let mut h = HeaderMap::new();
        h.insert("Idempotency-Key", HeaderValue::from_static("req-123"));
        assert!(has_idempotency_key(&h));

        // Empty / whitespace-only → false.
        for bad in ["", "   ", "\t"] {
            let mut h = HeaderMap::new();
            h.insert("idempotency-key", HeaderValue::from_static(bad));
            assert!(!has_idempotency_key(&h), "must reject {bad:?}");
        }

        // Control char allowed by HeaderValue (HTAB) → false.
        let mut h = HeaderMap::new();
        h.insert(
            "idempotency-key",
            HeaderValue::from_bytes(b"req\t123").expect("valid header bytes"),
        );
        assert!(!has_idempotency_key(&h));

        // Non-UTF-8 opaque bytes → false.
        let mut h = HeaderMap::new();
        h.insert(
            "idempotency-key",
            HeaderValue::from_bytes(b"req-\x80").expect("valid header bytes"),
        );
        assert!(!has_idempotency_key(&h));

        // Multiple headers where one is invalid → fail-closed false.
        let mut h = HeaderMap::new();
        h.append("idempotency-key", HeaderValue::from_static("req-123"));
        h.append("idempotency-key", HeaderValue::from_static(""));
        assert!(!has_idempotency_key(&h));

        let mut h = HeaderMap::new();
        h.append("idempotency-key", HeaderValue::from_static("req-123"));
        h.append(
            "idempotency-key",
            HeaderValue::from_bytes(b"bad\tval").expect("valid header bytes"),
        );
        assert!(!has_idempotency_key(&h));

        // Multiple headers even when all are valid (distinct or identical) → fail-closed false.
        let mut h = HeaderMap::new();
        h.append("idempotency-key", HeaderValue::from_static("req-1"));
        h.append("idempotency-key", HeaderValue::from_static("req-2"));
        assert!(!has_idempotency_key(&h));

        let mut h = HeaderMap::new();
        h.append("idempotency-key", HeaderValue::from_static("req-1"));
        h.append("idempotency-key", HeaderValue::from_static("req-1"));
        assert!(!has_idempotency_key(&h));
    }

    #[test]
    fn parse_retry_after_parses_delta_seconds_and_caps() {
        assert_eq!(
            parse_retry_after(&reqwest::header::HeaderMap::new(), 30),
            None
        );

        for (raw, cap, expected) in [
            ("2", 30, Some(Duration::from_secs(2))),
            ("  2  ", 30, Some(Duration::from_secs(2))),
            ("0", 30, Some(Duration::from_secs(0))),
            ("999999", 30, Some(Duration::from_secs(30))),
            (
                "99999999999999999999999999",
                30,
                Some(Duration::from_secs(30)),
            ),
            ("5", 0, None),
            ("0", 0, None),
            ("Wed, 21 Oct 2015 07:28:00 GMT", 30, None),
            ("not-a-number", 30, None),
            ("-5", 30, None),
            ("+5", 30, None),
            ("", 30, None),
            ("   ", 30, None),
        ] {
            let mut h = reqwest::header::HeaderMap::new();
            h.insert(
                reqwest::header::RETRY_AFTER,
                reqwest::header::HeaderValue::from_static(raw),
            );
            assert_eq!(
                parse_retry_after(&h, cap),
                expected,
                "Retry-After={raw:?} cap={cap}"
            );
        }
    }

    async fn spawn_mock_status(
        status: u16,
        retry_after: Option<&'static str>,
        marker: &'static str,
        hits: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    ) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                hits.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 4096];
                let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
                let extra = retry_after
                    .map(|v| format!("Retry-After: {v}\r\n"))
                    .unwrap_or_default();
                let body = format!("{{\"from\":\"{marker}\"}}");
                let resp = format!(
                    "HTTP/1.1 {status} Status\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = tokio::io::AsyncWriteExt::write_all(&mut stream, resp.as_bytes()).await;
            }
        });
        format!("http://{addr}")
    }

    fn upstream(url: String, retry_post_on_429: bool) -> UpstreamConfig {
        UpstreamConfig {
            url,
            retry_post_on_429,
            ..UpstreamConfig::default()
        }
    }

    #[tokio::test]
    async fn failover_post_default_does_not_retry_429_or_500() {
        for status in [429u16, 500u16] {
            let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let a = spawn_mock_status(status, None, "a", a_hits.clone()).await;
            let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
            let upstreams = vec![upstream(a, false), upstream(b, false)];
            let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

            let resp = forwarder
                .forward_with_failover(
                    &upstreams,
                    Method::POST,
                    "/v1/messages",
                    &HeaderMap::new(),
                    Bytes::from_static(b"{}"),
                )
                .await
                .expect("response");
            assert_eq!(resp.status().as_u16(), status);
            assert_eq!(a_hits.load(Ordering::SeqCst), 1);
            assert_eq!(
                b_hits.load(Ordering::SeqCst),
                0,
                "POST without Idempotency-Key or opt-in must not retry {status}"
            );
        }
    }

    #[tokio::test]
    async fn failover_post_with_valid_idempotency_key_retries_429_and_503() {
        for status in [429u16, 503u16] {
            let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let a = spawn_mock_status(status, None, "a", a_hits.clone()).await;
            let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
            let upstreams = vec![upstream(a, false), upstream(b, false)];
            let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

            let mut headers = HeaderMap::new();
            headers.insert("idempotency-key", HeaderValue::from_static("req-123"));
            let resp = forwarder
                .forward_with_failover(
                    &upstreams,
                    Method::POST,
                    "/v1/messages",
                    &headers,
                    Bytes::from_static(b"{}"),
                )
                .await
                .expect("response");
            assert_eq!(resp.status().as_u16(), 200);
            assert_eq!(a_hits.load(Ordering::SeqCst), 1);
            assert_eq!(
                b_hits.load(Ordering::SeqCst),
                1,
                "POST with valid Idempotency-Key must retry {status}"
            );
        }
    }

    #[tokio::test]
    async fn failover_post_with_invalid_idempotency_key_does_not_retry() {
        for bad in [
            HeaderValue::from_static(""),
            HeaderValue::from_static("   "),
            HeaderValue::from_bytes(b"req\t123").expect("valid header bytes"),
        ] {
            let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let a = spawn_mock_status(429, None, "a", a_hits.clone()).await;
            let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
            let upstreams = vec![upstream(a, false), upstream(b, false)];
            let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

            let mut headers = HeaderMap::new();
            headers.insert("idempotency-key", bad);
            let resp = forwarder
                .forward_with_failover(
                    &upstreams,
                    Method::POST,
                    "/v1/messages",
                    &headers,
                    Bytes::from_static(b"{}"),
                )
                .await
                .expect("response");
            assert_eq!(resp.status().as_u16(), 429);
            assert_eq!(a_hits.load(Ordering::SeqCst), 1);
            assert_eq!(b_hits.load(Ordering::SeqCst), 0);
        }
    }

    #[tokio::test]
    async fn failover_post_opt_in_retries_429_only_not_500() {
        // 429 with opt-in → retries to upstream 2 (200).
        let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a = spawn_mock_status(429, None, "a", a_hits.clone()).await;
        let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
        let upstreams = vec![upstream(a, true), upstream(b, false)];
        let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

        let resp = forwarder
            .forward_with_failover(
                &upstreams,
                Method::POST,
                "/v1/messages",
                &HeaderMap::new(),
                Bytes::from_static(b"{}"),
            )
            .await
            .expect("response");
        assert_eq!(resp.status().as_u16(), 200);
        assert_eq!(a_hits.load(Ordering::SeqCst), 1);
        assert_eq!(b_hits.load(Ordering::SeqCst), 1);

        // 500 with opt-in → must NOT retry.
        let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a = spawn_mock_status(500, None, "a", a_hits.clone()).await;
        let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
        let upstreams = vec![upstream(a, true), upstream(b, false)];
        let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

        let resp = forwarder
            .forward_with_failover(
                &upstreams,
                Method::POST,
                "/v1/messages",
                &HeaderMap::new(),
                Bytes::from_static(b"{}"),
            )
            .await
            .expect("response");
        assert_eq!(resp.status().as_u16(), 500);
        assert_eq!(a_hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            b_hits.load(Ordering::SeqCst),
            0,
            "retry_post_on_429 must never retry 5xx"
        );
    }

    #[tokio::test]
    async fn failover_429_honors_retry_after_zero_without_backoff_delay() {
        let a_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let b_hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a = spawn_mock_status(429, Some("0"), "a", a_hits.clone()).await;
        let b = spawn_mock_status(200, None, "b", b_hits.clone()).await;
        let upstreams = vec![upstream(a, true), upstream(b, false)];
        let forwarder = Forwarder::new(&upstreams[0]).expect("forwarder");

        let started = std::time::Instant::now();
        let resp = forwarder
            .forward_with_failover(
                &upstreams,
                Method::POST,
                "/v1/messages",
                &HeaderMap::new(),
                Bytes::from_static(b"{}"),
            )
            .await
            .expect("response");
        let elapsed = started.elapsed();

        assert_eq!(resp.status().as_u16(), 200);
        assert_eq!(a_hits.load(Ordering::SeqCst), 1);
        assert_eq!(b_hits.load(Ordering::SeqCst), 1);
        assert!(
            elapsed < Duration::from_millis(70),
            "Retry-After: 0 should bypass the [75, 125]ms backoff, took {elapsed:?}"
        );
    }
}
