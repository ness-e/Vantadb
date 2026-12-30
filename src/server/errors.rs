//! HTTP error response builders.
//!
//! REVIEW-10: extracted from `routing.rs` — all error mapping and response
//! construction for the server surface.
//!
//! FIND-165: every builder emits RFC 9457 Problem Details
//! (`application/problem+json`) with the canonical `VANTADB_*` code as an
//! extension member. [`status`] stays the single status mapping and
//! `log_error` the single observability choke point.

use crate::Error;
use axum::{
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Serialize, Serializer};
use std::fmt::Display;

/// Media type of RFC 9457 problem details bodies.
pub const PROBLEM_JSON: &str = "application/problem+json";

/// RFC 9457 Problem Details body shared by every HTTP error response.
///
/// `type` stays `about:blank` (RFC 9457 §4.2.1): the API has no catalogue of
/// resolvable problem-type URIs, so `title` carries the HTTP status phrase and
/// clients branch on `status` plus the `code` extension member.
#[derive(Debug, Serialize)]
pub struct ProblemDetails {
    /// URI reference identifying the problem type (`about:blank` by default).
    #[serde(rename = "type")]
    problem_type: &'static str,
    /// Short, human-readable summary of the problem type.
    title: &'static str,
    /// HTTP status code of this occurrence, repeated in the body (RFC 9457 §3.1.2).
    #[serde(serialize_with = "serialize_status")]
    status: StatusCode,
    /// Occurrence-specific explanation.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    /// URI reference identifying this occurrence. Omitted while the server has
    /// no per-occurrence resource id to point at.
    #[serde(skip_serializing_if = "Option::is_none")]
    instance: Option<String>,
    /// Extension members (RFC 9457 §3.2).
    #[serde(flatten)]
    extensions: ProblemExtensions,
}

/// VantaDB extension members carried inside [`ProblemDetails`].
#[derive(Debug, Serialize)]
struct ProblemExtensions {
    /// Canonical `VANTADB_*` code, so clients branch without parsing `detail`.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
}

/// Serialize the status as the JSON number RFC 9457 §3.1.2 defines.
fn serialize_status<S: Serializer>(status: &StatusCode, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u16(status.as_u16())
}

impl ProblemDetails {
    /// Problem for `status`, with an optional occurrence `detail` and
    /// canonical `code`.
    fn new(status: StatusCode, detail: Option<String>, code: Option<&'static str>) -> Self {
        Self {
            problem_type: "about:blank",
            // about:blank uses the HTTP status phrase as title (RFC 9457
            // §4.2.1); the fallback keeps the body well-formed for
            // non-standard codes.
            title: status.canonical_reason().unwrap_or("HTTP error"),
            status,
            detail,
            instance: None,
            extensions: ProblemExtensions { code },
        }
    }
}

impl IntoResponse for ProblemDetails {
    fn into_response(self) -> Response {
        let status = self.status;
        (status, [(header::CONTENT_TYPE, PROBLEM_JSON)], Json(self)).into_response()
    }
}

/// Problem response for a rejection not backed by an [`Error`]
/// (hand-validated routes, host-injected capabilities): status + detail, no
/// canonical code.
pub fn problem_response(status: StatusCode, detail: impl Into<String>) -> Response {
    ProblemDetails::new(status, Some(detail.into()), None).into_response()
}

/// Build a generic 500 for a panicked execution task.
///
/// The panic detail is logged server-side; clients only get a generic message
/// to avoid leaking internal runtime details (AUDREP-32).
pub fn panic_error_response(panic_detail: &dyn Display) -> Response {
    tracing::error!("execution task panicked: {}", panic_detail);
    ProblemDetails::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        Some("Internal server error".to_string()),
        Some("VANTADB_INTERNAL_ERROR"),
    )
    .into_response()
}

/// Map a `Error` to the HTTP status clients receive (ERR-027).
///
/// Client mistakes (bad IQL, missing nodes, validation) map to explicit 4xx
/// statuses; anything server-side stays a 500. Shared by the IQL endpoint and
/// the `/api/v2` console surface so both speak the same error status language.
pub fn status(e: &Error) -> StatusCode {
    match e {
        Error::IqlParse { .. }
        | Error::Iql(_)
        | Error::InvalidInput(_)
        | Error::DimensionMismatch { .. }
        | Error::UnsupportedOperation { .. }
        | Error::Schema(_)
        | Error::NoVectorForKey(_) => StatusCode::BAD_REQUEST,
        Error::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        Error::NodeNotFound(_) | Error::NotFound { .. } => StatusCode::NOT_FOUND,
        Error::DuplicateNode(_) | Error::NodeIdCollision(_) | Error::ExecutionConflict { .. } => {
            StatusCode::CONFLICT
        }
        // Storage/WAL/IO/resource failures and anything unclassified.
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Map an HTTP status class to the log level (ERR-OBS-01).
///
/// 5xx means an invariant broke server-side → ERROR (someone should look);
/// 4xx is a client mistake → WARN (trend-watching only). Keeps the level
/// decision in one place so both error envelopes agree.
fn error_log_level(status: StatusCode) -> tracing::Level {
    if status.is_server_error() {
        tracing::Level::ERROR
    } else {
        tracing::Level::WARN
    }
}

/// Structured observability event for a `Error` crossing the HTTP
/// boundary (ERR-OBS-01). Fields are stable: `error.code` is one of the ten
/// canonical `VANTADB_*` codes (low cardinality — safe for log pipelines and
/// future metric labels). FIND-55: `error.display` carries the full engine
/// message server-side — it used to be the only place that text appeared, the
/// 5xx response body; sanitizing the body moved the chain here.
///
/// FIND-53: this is also the single metric choke point — every error fed to
/// it increments `vantadb_errors_total{code}` on the in-tree Prometheus
/// registry (no-op when the `prometheus` feature is off). Both envelopes
/// (`query_error_response`, `response`) route through here, so
/// the series counts every HTTP-served `Error` exactly once.
fn log_error(e: &Error, status: StatusCode) {
    crate::metrics::record_vanta_error(e.code());
    // `tracing::event!` needs a compile-time-constant level, so branch on the
    // class; the field set stays identical across both arms.
    if error_log_level(status) == tracing::Level::ERROR {
        tracing::error!(
            error.code = e.code(),
            error.retriable = e.is_retriable(),
            error.hint = e.recovery_hint().unwrap_or_default(),
            error.display = %e,
            "vanta request failed"
        );
    } else {
        tracing::warn!(
            error.code = e.code(),
            error.retriable = e.is_retriable(),
            error.hint = e.recovery_hint().unwrap_or_default(),
            error.display = %e,
            "vanta request failed"
        );
    }
}

/// Build a 4xx/5xx response for a query execution error (ERR-027).
///
/// Client mistakes (bad IQL, missing nodes, validation) map to explicit 4xx
/// statuses; anything server-side stays a 500. Proxies and monitoring can then
/// distinguish query errors from healthy traffic by the HTTP status alone.
///
/// ERR-CORE-01: `code` (one of the `VANTADB_*` canonical codes) travels as an
/// RFC 9457 extension member, so clients branch on it instead of `detail`.
///
/// FIND-55: 5xx bodies stay generic — the internal `Display` (io paths,
/// storage detail) goes to server-side logs via `log_error`, and
/// clients branch on `code`. 4xx messages are user-input data and stay
/// descriptive (same rule `panic_error_response` applies for panics).
pub fn query_error_response(e: &Error) -> Response {
    let status = status(e);
    log_error(e, status);
    let detail = if status.is_server_error() {
        "internal error".to_string()
    } else {
        format!("Execution Error: {}", e)
    };
    ProblemDetails::new(status, Some(detail), Some(e.code())).into_response()
}

/// Error body shared by the `/api/v2` console endpoints.
///
/// ERR-CORE-01: `code` rides as an RFC 9457 extension member so clients can
/// branch programmatically instead of parsing `detail`.
///
/// FIND-55: 5xx bodies stay generic (chain only in logs, `code` to clients);
/// 4xx keep the descriptive message.
pub fn response(e: &Error) -> Response {
    let status = status(e);
    log_error(e, status);
    let detail = if status.is_server_error() {
        "internal error".to_string()
    } else {
        e.to_string()
    };
    ProblemDetails::new(status, Some(detail), Some(e.code())).into_response()
}

/// Map a connection-pool acquisition failure to a 503 (mirrors `execute_query`).
pub fn pool_error_response(e: crate::connection_pool::PoolError) -> Response {
    let (msg, code) = match e {
        crate::connection_pool::PoolError::Closed => ("Server query pool closed", "VANTADB_CLOSED"),
        crate::connection_pool::PoolError::Timeout => (
            "Server concurrency limit reached; retry shortly",
            "VANTADB_TIMEOUT",
        ),
    };
    let mut response = ProblemDetails::new(
        StatusCode::SERVICE_UNAVAILABLE,
        Some(msg.to_string()),
        Some(code),
    )
    .into_response();
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    response
}

/// 400 body for malformed client input on a hand-validated route (R11).
///
/// For rejections that happen before any engine operation (untrusted path or
/// identifier from the network); the problem carries the validation code the
/// `Error` mapping uses for invalid input.
pub fn bad_request_response(message: impl Into<String>) -> Response {
    ProblemDetails::new(
        StatusCode::BAD_REQUEST,
        Some(message.into()),
        Some("VANTADB_VALIDATION_ERROR"),
    )
    .into_response()
}

/// 404 body for a missing record lookup (REST convention: GET/DELETE of a
/// nonexistent key is a client mistake, not a server fault).
pub fn not_found_response(key: &str) -> Response {
    ProblemDetails::new(
        StatusCode::NOT_FOUND,
        Some(format!("record not found: {key}")),
        Some("VANTADB_NOT_FOUND"),
    )
    .into_response()
}

/// 404 body for a missing thread.
pub fn thread_not_found_response(id: u128) -> Response {
    ProblemDetails::new(
        StatusCode::NOT_FOUND,
        Some(format!("thread not found: {id}")),
        Some("VANTADB_NOT_FOUND"),
    )
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn status_maps_correctly() {
        assert_eq!(
            status(&Error::IqlParse {
                msg: "x".into(),
                line: 1,
                col: 1
            }),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            status(&Error::Validation {
                field: "x".into(),
                reason: "y".into()
            }),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(status(&Error::NodeNotFound(42)), StatusCode::NOT_FOUND);
        assert_eq!(status(&Error::DuplicateNode(42)), StatusCode::CONFLICT);
        assert_eq!(
            status(&Error::Io(std::io::Error::other("x"))),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    /// ERR-OBS-01: 5xx (server-side) logs at ERROR, 4xx (client mistakes) at
    /// WARN — mirrors the level semantics in docs/user/operations/OBSERVABILITY.md.
    #[test]
    fn error_log_level_maps_status_class() {
        assert_eq!(
            error_log_level(StatusCode::BAD_REQUEST),
            tracing::Level::WARN
        );
        assert_eq!(error_log_level(StatusCode::NOT_FOUND), tracing::Level::WARN);
        assert_eq!(
            error_log_level(StatusCode::UNPROCESSABLE_ENTITY),
            tracing::Level::WARN
        );
        assert_eq!(
            error_log_level(StatusCode::INTERNAL_SERVER_ERROR),
            tracing::Level::ERROR
        );
    }

    #[test]
    fn panic_error_response_hides_detail() {
        let detail = "execution task panicked: CONTRIVED_PANIC_96942e85";
        let res = panic_error_response(&detail);

        assert_eq!(
            res.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "panicked task must stay a 5xx"
        );
        assert_eq!(
            res.headers()[axum::http::header::CONTENT_TYPE]
                .to_str()
                .unwrap(),
            "application/problem+json"
        );

        // Body must not leak the panic detail: the problem `detail` is a fixed
        // generic string, asserted end-to-end in routing.rs integration tests.
    }

    /// FIND-165 (RFC 9457): both error envelopes are Problem Details
    /// (`application/problem+json`) carrying the canonical `code` as an
    /// extension member; the legacy `success`/`error`/`data` members are gone.
    #[tokio::test]
    async fn error_envelopes_are_problem_details_with_canonical_code() {
        use axum::body::to_bytes;
        let e = Error::NodeNotFound(7);

        let resp = query_error_response(&e);
        assert_eq!(
            resp.headers()[axum::http::header::CONTENT_TYPE]
                .to_str()
                .unwrap(),
            "application/problem+json"
        );
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(body["type"], "about:blank");
        assert_eq!(body["title"], "Not Found");
        assert_eq!(body["status"], 404);
        assert_eq!(body["code"], "VANTADB_NOT_FOUND");
        assert_eq!(body["detail"], "Execution Error: Node not found: 7");
        assert!(body.get("success").is_none(), "legacy envelope removed");
        assert!(body.get("data").is_none(), "legacy envelope removed");
        assert!(
            body.get("instance").is_none(),
            "instance is omitted when there is no occurrence URI"
        );

        let resp = response(&e);
        assert_eq!(
            resp.headers()[axum::http::header::CONTENT_TYPE]
                .to_str()
                .unwrap(),
            "application/problem+json"
        );
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(body["code"], "VANTADB_NOT_FOUND");
        assert_eq!(body["detail"], "Node not found: 7");
        assert!(body.get("error").is_none(), "legacy envelope removed");
    }

    /// FIND-165 contract: every builder emits `application/problem+json`, the
    /// `status` member mirrors the HTTP status (RFC 9457 §3.1.2), and each
    /// builder that has a canonical code carries it as an extension member.
    /// The pool 503 keeps its `Retry-After` header.
    #[tokio::test]
    async fn all_error_builders_emit_problem_json() {
        use axum::body::to_bytes;
        let e = Error::NodeNotFound(7);
        let pool = pool_error_response(crate::connection_pool::PoolError::Timeout);
        assert_eq!(
            pool.headers()[axum::http::header::RETRY_AFTER],
            "1",
            "the 503 keeps its Retry-After hint"
        );
        let responses = [
            (
                panic_error_response(&"CONTRIVED_PANIC"),
                Some("VANTADB_INTERNAL_ERROR"),
            ),
            (query_error_response(&e), Some("VANTADB_NOT_FOUND")),
            (response(&e), Some("VANTADB_NOT_FOUND")),
            (pool, Some("VANTADB_TIMEOUT")),
            (
                bad_request_response("bad input"),
                Some("VANTADB_VALIDATION_ERROR"),
            ),
            (not_found_response("k"), Some("VANTADB_NOT_FOUND")),
            (thread_not_found_response(7), Some("VANTADB_NOT_FOUND")),
            // The generic helper has no canonical code to carry.
            (problem_response(StatusCode::NOT_FOUND, "generic"), None),
        ];
        for (resp, expected_code) in responses {
            let status = resp.status();
            assert_eq!(
                resp.headers()[axum::http::header::CONTENT_TYPE]
                    .to_str()
                    .unwrap(),
                "application/problem+json",
                "{status} must be a problem"
            );
            let body: serde_json::Value =
                serde_json::from_slice(&to_bytes(resp.into_body(), 4096).await.unwrap()).unwrap();
            assert_eq!(
                body["status"],
                status.as_u16(),
                "status member mirrors HTTP"
            );
            assert_eq!(body["type"], "about:blank");
            assert!(body["title"].is_string(), "about:blank needs a title");
            assert_eq!(
                body.get("code").and_then(|c| c.as_str()),
                expected_code,
                "{status} code extension member"
            );
        }
    }

    /// FIND-55: 5xx bodies must not leak the engine's internal Display (io
    /// paths, storage detail) — clients branch on the canonical `code`, and
    /// the full chain lives in server-side logs via `log_error`. Mirrors
    /// the leak-mitigation pattern `panic_error_response` already applies
    /// (AUDREP-32).
    #[tokio::test]
    async fn five_xx_bodies_are_sanitized_to_generic_message() {
        use axum::body::to_bytes;
        let e = Error::Io(std::io::Error::other(
            "CONTRIVED_IO_LEAK_/srv/vanta/secrets/data.wal",
        ));

        let resp = query_error_response(&e);
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(body["status"], 500);
        assert_eq!(body["detail"], "internal error");
        assert_eq!(body["code"], "VANTADB_IO_ERROR", "code stays for clients");
        assert!(
            !body.to_string().contains("CONTRIVED_IO_LEAK"),
            "io detail must not reach the wire: {body}"
        );

        let resp = response(&e);
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(body["detail"], "internal error");
        assert_eq!(body["code"], "VANTADB_IO_ERROR");
        assert!(
            !body.to_string().contains("CONTRIVED_IO_LEAK"),
            "io detail must not reach the wire: {body}"
        );
    }

    /// FIND-55: 4xx messages are user-input data, not internal detail — they
    /// stay descriptive in both envelopes.
    #[tokio::test]
    async fn four_xx_bodies_keep_descriptive_message() {
        use axum::body::to_bytes;
        let e = Error::Validation {
            field: "payload".into(),
            reason: "vector must be non-empty".into(),
        };

        let body: serde_json::Value = serde_json::from_slice(
            &to_bytes(query_error_response(&e).into_body(), 4096)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(body["status"], 422);
        assert_eq!(
            body["detail"],
            "Execution Error: Validation error on payload: vector must be non-empty"
        );
        assert_eq!(body["code"], "VANTADB_VALIDATION_ERROR");

        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(response(&e).into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(
            body["detail"],
            "Validation error on payload: vector must be non-empty"
        );
        assert_eq!(body["code"], "VANTADB_VALIDATION_ERROR");
    }

    /// FIND-53: both error envelopes route through `log_error`, the
    /// single choke point feeding `vantadb_errors_total{code}`. Uses the
    /// TIMEOUT code (no other test in this module increments it, so the
    /// before/after delta is exact even under parallel execution). Requires
    /// the `prometheus` feature — without it every registry counter is a
    /// deliberate no-op (same as `vanta_http_requests_total` et al.).
    #[cfg(feature = "prometheus")]
    #[tokio::test]
    async fn error_envelopes_increment_vantadb_errors_total_by_code() {
        use crate::metrics;
        let counter = metrics::ERRORS_TOTAL
            .as_ref()
            .expect("vantadb_errors_total must register on the in-tree registry");
        let timeout = Error::Timeout {
            operation: "test".into(),
            duration_ms: 1,
        };
        assert_eq!(timeout.code(), "VANTADB_TIMEOUT");

        let before = counter.with_label_values(&["VANTADB_TIMEOUT"]).get();
        let _ = query_error_response(&timeout);
        let _ = response(&timeout);
        let after = counter.with_label_values(&["VANTADB_TIMEOUT"]).get();

        assert_eq!(
            after,
            before + 2,
            "each envelope through log_error must count exactly once"
        );
        let scrape = metrics::export_metrics_text();
        assert!(
            scrape.contains("vantadb_errors_total{code=\"VANTADB_TIMEOUT\"}"),
            "series must appear in the /metrics scrape, got:\n{scrape}"
        );
    }
}
