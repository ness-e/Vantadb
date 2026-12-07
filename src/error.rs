//! Core error types for all VantaDB operations — 30 variants with source chaining, retry classification, and recovery hints.
//!
//! # Error envelope (API-01)
//!
//! Every binding surfaces errors as the same three-part envelope:
//! `code + message + context`.
//!
//! - `code` — [`Error::code`], stable `VANTADB_*` machine-readable contract
//!   (`docs/api/ERROR_HANDLING.md` §1). Clients match on this, never on text.
//! - `message` — human-readable `Display` output; may change without a major
//!   bump.
//! - `context` — whatever the variant carries: typed fields, the
//!   [`ChainedError`](crate::error::ChainedError) `.source()` chain, plus [`Error::is_retriable`] and
//!   [`Error::recovery_hint`] as recovery metadata.
//!
//! No binding maps an error to a panic; a panic is a bug, not an error path.

use std::error::Error as StdError;
use std::fmt;
use thiserror::Error;

use crate::admission::RejectionCode;

/// A serialization error that preserves both context and the original error.
///
/// Unlike `Serialization(Box<dyn Error>)`, this variant adds a human-readable
/// message while keeping the underlying error chainable via `.source()`.
#[derive(Debug)]
pub struct SerdeMsgError {
    msg: String,
    source: Box<dyn StdError + Send + Sync>,
}

impl SerdeMsgError {
    /// Wrap a serialization error with additional context.
    pub fn new(ctx: impl fmt::Display, source: impl StdError + Send + Sync + 'static) -> Self {
        Self {
            msg: ctx.to_string(),
            source: Box::new(source),
        }
    }
}

impl fmt::Display for SerdeMsgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl StdError for SerdeMsgError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&*self.source)
    }
}

/// An error wrapper that preserves a human-readable message and optionally
/// chains the underlying error for programmatic inspection via `.source()`.
///
/// Unlike `SerdeMsgError` (which always has a source), this type supports
/// both source-free messages and sourced errors, making it suitable for
/// migrating `String`-based error variants to structured error chaining.
#[derive(Debug)]
pub struct ChainedError {
    msg: String,
    source: Option<Box<dyn StdError + Send + Sync>>,
    // ERR-OBS-01: captured at construction, present only when the std
    // backtrace env gate (RUST_BACKTRACE / RUST_LIB_BACKTRACE) is enabled.
    // Kept out of Display so cross-language error strings stay clean;
    // surfaces via the derived Debug and `backtrace_str()`.
    backtrace: Option<std::backtrace::Backtrace>,
}

/// Capture the current backtrace, or `None` when the std env gate keeps it
/// disabled. `Backtrace::capture()` is a cheap lazy status check when
/// disabled (one cached env read).
///
/// // ponytail: captura en constructores, no en hot path — los errores son
/// // camino frío (~µs por captura habilitada); si algún día un constructor
/// // entra en hot path, pasar a `OnceCell` diferido por consumidor.
fn capture_backtrace() -> Option<std::backtrace::Backtrace> {
    let bt = std::backtrace::Backtrace::capture();
    (bt.status() == std::backtrace::BacktraceStatus::Captured).then_some(bt)
}

impl ChainedError {
    /// Create from a message only (no underlying error to chain).
    pub fn msg(msg: impl Into<String>) -> Self {
        Self {
            msg: msg.into(),
            source: None,
            backtrace: capture_backtrace(),
        }
    }

    /// Wrap an error with context, embedding the source in Display for backward
    /// compatibility while preserving access via `.source()`.
    pub fn with_source(
        ctx: impl fmt::Display,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Self {
            msg: format!("{}: {}", ctx, source),
            source: Some(Box::new(source)),
            backtrace: capture_backtrace(),
        }
    }

    /// The captured backtrace, if the std env gate had it enabled at
    /// construction time (ERR-OBS-01).
    pub fn backtrace(&self) -> Option<&std::backtrace::Backtrace> {
        self.backtrace.as_ref()
    }

    /// Rendered backtrace string, or `None` when capture was disabled by the
    /// env gate. Intended for logs/Debug tooling, never for `Display`.
    pub fn backtrace_str(&self) -> Option<String> {
        self.backtrace.as_ref().map(|bt| bt.to_string())
    }
}

impl fmt::Display for ChainedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl StdError for ChainedError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_ref()
            .map(|s| s.as_ref() as &(dyn StdError + 'static))
    }
}

/// Core error type for all VantaDB operations
#[derive(Error, Debug)]
#[must_use]
#[non_exhaustive]
pub enum Error {
    /// A node with the given ID was not found.
    #[error("Node not found: {0}")]
    NodeNotFound(u128),

    /// A node with the given ID already exists.
    #[error("Duplicate node ID: {0}")]
    DuplicateNode(u128),

    /// Vector dimensions do not match the expected value.
    #[error("Vector dimension mismatch: expected {expected}, got {got}")]
    DimensionMismatch {
        /// Expected vector dimension.
        expected: usize,
        /// Actual vector dimension received.
        got: usize,
    },

    /// Write-ahead log operation failed.
    #[error("WAL error: {0}")]
    Wal(ChainedError),

    /// WAL version does not match the expected version.
    #[error("WAL version mismatch: expected {expected}, found {found}. Hint: {hint}")]
    WALVersionMismatch {
        /// Expected WAL version number.
        expected: u32,
        /// Actual WAL version found.
        found: u32,
        /// Human-readable hint for resolution.
        hint: String,
    },

    /// Serialization or deserialization failure with source chaining.
    #[error("Serialization error: {0}")]
    Serialization(#[source] Box<dyn StdError + Send + Sync>),

    /// Wrapped I/O error from the standard library.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Binary format magic bytes or version mismatch.
    #[error("Incompatible binary format: expected magic {expected_magic:?}, version {expected_version}, found magic {found_magic:?}, version {found_version}. Hint: {hint}")]
    IncompatibleFormat {
        /// Expected magic bytes.
        expected_magic: [u8; 4],
        /// Expected format version.
        expected_version: u16,
        /// Actual magic bytes found.
        found_magic: [u8; 4],
        /// Actual format version found.
        found_version: u16,
        /// Human-readable hint for resolution.
        hint: String,
    },

    /// Engine has not been initialised.
    #[error("Engine not initialized")]
    NotInitialized,

    /// A resource limit (e.g. memory) was exceeded.
    ///
    /// Carries a pre-formatted message by design (API-01): the payload is
    /// dynamic per call site and semantics live in `is_retriable()` /
    /// `recovery_hint()`, not in the payload shape. Retyping to
    /// [`ChainedError`] would churn 12+ call sites with no wire gain.
    #[error("Resource limit exceeded: {0}")]
    ResourceLimit(String),

    /// Two nodes have colliding IDs.
    #[error("Node ID collision: {0}")]
    NodeIdCollision(u128),

    /// A cycle was detected in a graph operation.
    #[error("Cycle detected in graph operation")]
    CycleDetected,

    /// Parsing of an IQL query string failed.
    #[error("IQL parse error at line {line}, col {col}: {msg}")]
    IqlParse {
        /// Parse error message.
        msg: String,
        /// Line number where the error occurred.
        line: usize,
        /// Column number where the error occurred.
        col: usize,
    },

    /// A requested entity (namespace, node, etc.) was not found.
    #[error("{kind} not found: {id}")]
    NotFound {
        /// Entity kind (e.g. "namespace").
        kind: String,
        /// Entity identifier.
        id: String,
    },

    /// Input validation failed.
    #[error("Validation error on {field}: {reason}")]
    Validation {
        /// Field that failed validation.
        field: String,
        /// Validation failure reason.
        reason: String,
    },

    /// An operation exceeded its time budget.
    #[error("Operation {operation} timed out after {duration_ms}ms")]
    Timeout {
        /// Name of the operation that timed out.
        operation: String,
        /// Timeout duration in milliseconds.
        duration_ms: u64,
    },

    /// Execution attempted an unsupported operation.
    #[error("Unsupported operation: {operation} — {detail}")]
    UnsupportedOperation {
        /// The unsupported operation name.
        operation: String,
        /// Explanation of why it is unsupported.
        detail: String,
    },

    /// Execution conflict (e.g. concurrent modification).
    #[error("Execution conflict on {resource}: {detail}")]
    ExecutionConflict {
        /// The resource involved in the conflict.
        resource: String,
        /// Details about the conflict.
        detail: String,
    },

    /// Error during IQL processing.
    #[error("IQL error: {0}")]
    Iql(ChainedError),

    /// Error in CLI command processing.
    #[error("CLI error: {0}")]
    Cli(ChainedError),

    /// Error during search execution.
    #[error("Search error: {0}")]
    Search(ChainedError),

    /// Unexpected runtime error.
    #[error("Runtime error: {0}")]
    Runtime(ChainedError),

    /// Error during database restore.
    #[error("Restore error: {0}")]
    Restore(ChainedError),

    /// Error during database backup.
    #[error("Backup error: {0}")]
    Backup(ChainedError),

    /// Generic catch-all error — **by design**, not a leftover.
    ///
    /// Reserved for failures with no typed classification (typically
    /// adapter/FFI glue at the edge of the crate). New code must prefer a
    /// typed variant; use [`Error::generic_error`] only as a last resort.
    /// See `docs/api/ERROR_HANDLING.md` § "The `Generic` catch-all (by
    /// design)". Its wire code is `VANTADB_WASM_ERROR` for historical reasons
    /// (the code predates non-WASM bindings); it must not change without a
    /// major bump.
    #[error("Generic error: {0}")]
    Generic(ChainedError),

    /// Error from the storage backend.
    #[error("Backend error: {0}")]
    Backend(ChainedError),

    /// Invalid input provided.
    ///
    /// String payload by design (API-01, R-6 debt): 60+ call sites — retyping
    /// to [`ChainedError`] is a non-breaking follow-up, not a W0 change.
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    /// Schema-related error.
    ///
    /// String payload by design (API-01, R-6 debt): incremental typing only
    /// if a caller needs structured fields.
    #[error("Schema error: {0}")]
    Schema(String),

    /// Database is busy and cannot accept the operation.
    ///
    /// String payload by design (API-01, R-6 debt): the message names the
    /// contended resource; `is_retriable()` is the contract.
    #[error("Database busy: {0}")]
    DatabaseBusy(String),

    /// A record exists but does not carry a vector, so vector-based operations cannot proceed.
    ///
    /// String payload by design (API-01, R-6 debt): identifies the key only.
    #[error("No vector stored for key: {0}")]
    NoVectorForKey(String),

    /// A node's serialized vector length exceeds the `u32` `vector_len` field of the
    /// fixed-size on-disk header (ERR-CORE-01: typed replacement for the
    /// `ResourceLimit(format!)` catch-all in `storage::ops::write_node_to_vstore`).
    #[error("node {id} vector_len {len} exceeds u32 limit of {limit}")]
    VectorLenOverflow {
        /// Node whose vector cannot be persisted.
        id: u128,
        /// Actual vector length that does not fit.
        len: usize,
        /// Maximum length representable in the on-disk header field.
        limit: u32,
    },

    /// A node's edge count exceeds the `u16` `edge_count` field of the fixed 64-byte
    /// `DiskNodeHeader` (ERR-CORE-01: typed replacement for the `ResourceLimit(format!)`
    /// catch-all; ERR-029 originally made this a hard error instead of silent truncation).
    #[error("node {id} edge_count {count} exceeds u16 limit of {limit}")]
    EdgeCountOverflow {
        /// Node whose edges cannot be persisted.
        id: u128,
        /// Actual edge count that does not fit.
        count: usize,
        /// Maximum edge count representable in the header field.
        limit: u16,
    },

    /// Namespace storage or record quota exceeded (TEC-14 / TEC-14b).
    #[error("quota exceeded: {0}")]
    QuotaExceeded(String),

    /// Embedding generation failed or strict mode violated.
    #[error("Embedding error: {0}")]
    Embedding(String),

    /// A write was rejected by the memory-governance admission policy
    /// (proof-of-write). `code` is the stable [`RejectionCode`]; `field` names
    /// the offending input when there is one; `detail` is human-readable.
    #[error("write rejected: {code} ({detail})")]
    AdmissionRejected {
        /// Stable machine-readable rejection code.
        code: RejectionCode,
        /// The offending field (`payload_len`, `namespace`), if any.
        field: Option<String>,
        /// Human-readable detail for the operator.
        detail: String,
    },

    /// An encrypted artefact was found but no encryption key resolved.
    ///
    /// Requires the `encryption` feature (ADR-0057 D6/D7). The artefact is
    /// **not** corrupt: the database is encrypted and the operator has to
    /// supply a key (`VANTADB_ENCRYPTION_KEY`, `…_KEY_FILE` or `…_KEY_CMD`).
    #[cfg(feature = "encryption")]
    #[error("Encryption key required for {artifact}")]
    EncryptionKeyRequired {
        /// The artefact that needs the key (`"wal"`, `"vfile"`, …).
        artifact: String,
    },

    /// The AEAD tag did not authenticate: wrong key **or** tampered data.
    ///
    /// Requires the `encryption` feature (ADR-0057 D6). A single AEAD tag
    /// cannot tell the two apart, so the message says "wrong key or tampered
    /// data" — claiming more would be a false statement.
    #[cfg(feature = "encryption")]
    #[error("Encryption key rejected for {artifact} (wrong key or tampered data)")]
    EncryptionKeyRejected {
        /// The artefact that failed to authenticate.
        artifact: String,
    },

    /// The structural check of an encrypted artefact failed (CRC, length, magic).
    ///
    /// Requires the `encryption` feature (ADR-0057 D6).
    #[cfg(feature = "encryption")]
    #[error("Encrypted artefact corrupt: {artifact}: {detail}")]
    EncryptionCorrupt {
        /// The artefact that failed the structural check.
        artifact: String,
        /// What exactly failed.
        detail: String,
    },

    /// The artefact's format version is newer than this build understands.
    ///
    /// Requires the `encryption` feature (ADR-0057 D6).
    #[cfg(feature = "encryption")]
    #[error("Encrypted artefact {artifact} uses format version {found_version}, unsupported by this build")]
    EncryptionUnsupported {
        /// The artefact with the unsupported version.
        artifact: String,
        /// The version found on disk.
        found_version: u16,
    },
}

impl Error {
    /// Stable machine-readable error code (ERR-CORE-01).
    ///
    /// Returns one of the ten canonical `VANTADB_*` codes documented in
    /// `docs/api/ERROR_HANDLING.md` §1.1–§1.2. Codes are the cross-binding
    /// contract: clients (Rust, Python, TS/WASM, MCP, HTTP) must branch on
    /// this value, never on the `Display` text. The match is deliberately
    /// exhaustive: adding a variant forces an explicit code decision here
    /// plus a row in the doc table. `VANTADB_CLOSED` is lifecycle-only (handle
    /// state outside `Error`) and is never returned here.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NodeNotFound(_) | Error::NotFound { .. } => "VANTADB_NOT_FOUND",
            Error::Timeout { .. } => "VANTADB_TIMEOUT",
            Error::DatabaseBusy(_) | Error::NotInitialized => "VANTADB_BUSY",
            Error::ResourceLimit(_)
            | Error::VectorLenOverflow { .. }
            | Error::EdgeCountOverflow { .. }
            | Error::QuotaExceeded(_) => "VANTADB_RESOURCE_LIMIT",
            Error::WALVersionMismatch { .. }
            | Error::IncompatibleFormat { .. }
            | Error::Serialization(_)
            | Error::Schema(_)
            | Error::Restore(_)
            | Error::Backup(_) => "VANTADB_CORRUPT",
            Error::Iql(_) => "VANTADB_INVALID_ARGUMENT",
            Error::Io(_)
            | Error::Wal(_)
            | Error::Backend(_)
            | Error::Cli(_)
            | Error::Search(_)
            | Error::Runtime(_) => "VANTADB_IO_ERROR",
            Error::Generic(_) => "VANTADB_WASM_ERROR",
            Error::DimensionMismatch { .. }
            | Error::DuplicateNode(_)
            | Error::NodeIdCollision(_)
            | Error::CycleDetected
            | Error::IqlParse { .. }
            | Error::Validation { .. }
            | Error::UnsupportedOperation { .. }
            | Error::ExecutionConflict { .. }
            | Error::InvalidInput(_)
            | Error::Embedding(_)
            | Error::AdmissionRejected { .. }
            | Error::NoVectorForKey(_) => "VANTADB_VALIDATION_ERROR",
            // ADR-0057 D6: the four encryption variants reuse the canonical
            // code set — the wire contract (10 codes, docs/api/ERROR_HANDLING.md
            // §1.1) does not grow, so no binding has to learn a new code.
            #[cfg(feature = "encryption")]
            Error::EncryptionKeyRequired { .. }
            | Error::EncryptionKeyRejected { .. }
            | Error::EncryptionUnsupported { .. } => "VANTADB_VALIDATION_ERROR",
            #[cfg(feature = "encryption")]
            Error::EncryptionCorrupt { .. } => "VANTADB_CORRUPT",
        }
    }

    /// Classifies whether an error is safe to retry.
    pub fn is_retriable(&self) -> bool {
        matches!(
            self,
            Error::DatabaseBusy(_)
                | Error::Timeout { .. }
                | Error::ResourceLimit(_)
                | Error::Backend(_)
                | Error::Wal(_)
        )
    }

    /// Returns a human-readable recovery hint for the error, if available.
    pub fn recovery_hint(&self) -> Option<&'static str> {
        match self {
            Error::Embedding(_) => Some(
                "Configure ORT_DYLIB_PATH / local model weights or set VANTADB_ALLOW_DUMMY_EMBEDDINGS=true",
            ),
            Error::DatabaseBusy(_) => Some("Wait for the lock to be released and retry"),
            Error::Timeout { .. } => Some("Increase the timeout or reduce system load"),
            Error::ResourceLimit(_) => Some("Reduce memory pressure or increase configured limits"),
            Error::IncompatibleFormat { .. } => {
                Some("Delete the WAL or run dump/restore to migrate formats")
            }
            Error::Schema(_) => Some("Reinitialize the database or restore from backup"),
            Error::WALVersionMismatch { .. } => {
                Some("The WAL was written by a different version of VantaDB")
            }
            Error::Restore(_) => Some("Check that the backup file exists and is readable"),
            Error::Backup(_) => Some("Ensure the backup directory is writable and has free space"),
            Error::NodeNotFound(_) => Some("The node may have been deleted or never existed"),
            Error::NotFound { .. } => {
                Some("Verify that the namespace or identifier is spelled correctly")
            }
            Error::VectorLenOverflow { .. } => {
                Some("Reduce the vector dimensionality — it does not fit the on-disk header field")
            }
            Error::EdgeCountOverflow { .. } => {
                Some("Reduce the node's outgoing edge fan-out below the persisted header limit")
            }
            Error::QuotaExceeded(_) => {
                Some("Delete records or increase the namespace quota limit")
            }
            // FIND-109: truncated-shard abort (ERR-011) is fail-closed by
            // design; point the operator at the explicit opt-in salvage path.
            // `code()` stays VANTADB_IO_ERROR (no wire compat change).
            //
            // FIND-1019: salvage is **destructive** - it truncates the segment
            // to its coherent prefix and quarantines the discarded tail. The
            // hint used to call that "repair", which reads as lossless. Same
            // wording as `SALVAGE_HINT` in `wal_sharded.rs`.
            Error::Wal(_) => Some(
                "Run 'vanta-cli wal salvage --dry-run' on a copy with the same --db first: \
                 the non-dry run truncates the WAL to its coherent prefix and quarantines \
                 the discarded tail",
            ),
            Error::AdmissionRejected { .. } => Some(
                "Adjust memory_governance (max_payload_bytes, denied_namespaces, \
                 instruction_origins) or restore the audit sink",
            ),
            _ => None,
        }
    }

    // ── Helper constructors for migrated variants ──

    /// Create a WAL error from an error message (no source chain).
    pub fn wal_error(msg: impl Into<String>) -> Self {
        Error::Wal(ChainedError::msg(msg))
    }

    /// Create a WAL error wrapping an underlying error with context.
    pub fn wal_error_sourced(
        ctx: impl fmt::Display,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Error::Wal(ChainedError::with_source(ctx, source))
    }

    /// Create a serialization error from an underlying error.
    pub fn serialization(e: impl StdError + Send + Sync + 'static) -> Self {
        Error::Serialization(Box::new(e))
    }

    /// Create a vector-dimension mismatch error.
    ///
    /// FIND-411: a vector index holds vectors of one dimension. A vector
    /// (or a query vector) of a different length is rejected with this
    /// error instead of being scored as a *perfect* match — the distance
    /// kernels used to return `0.0` for two vectors of different lengths,
    /// which is the best possible Euclidean score.
    pub fn dimension_mismatch(expected: usize, got: usize) -> Self {
        Error::DimensionMismatch { expected, got }
    }

    /// Create a generic error — **last resort** (see [`Error::Generic`]).
    /// Prefer a typed variant or one of the domain constructors above.
    pub fn generic_error(msg: impl Into<String>) -> Self {
        Error::Generic(ChainedError::msg(msg))
    }

    /// Create a generic error wrapping an underlying error — **last resort**
    /// (see [`Error::Generic`]).
    pub fn generic_error_sourced(
        ctx: impl fmt::Display,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Error::Generic(ChainedError::with_source(ctx, source))
    }

    /// Create a backend error.
    pub fn backend_error(msg: impl Into<String>) -> Self {
        Error::Backend(ChainedError::msg(msg))
    }

    /// Create a restore error.
    pub fn restore_error(msg: impl Into<String>) -> Self {
        Error::Restore(ChainedError::msg(msg))
    }

    /// Create a restore error wrapping an underlying error.
    pub fn restore_error_sourced(
        ctx: impl fmt::Display,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Error::Restore(ChainedError::with_source(ctx, source))
    }

    /// Create a backup error.
    pub fn backup_error(msg: impl Into<String>) -> Self {
        Error::Backup(ChainedError::msg(msg))
    }

    /// Create a backup error wrapping an underlying error.
    pub fn backup_error_sourced(
        ctx: impl fmt::Display,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Error::Backup(ChainedError::with_source(ctx, source))
    }

    /// Create a quota exceeded error (TEC-14b).
    pub fn quota_exceeded(msg: impl Into<String>) -> Self {
        Error::QuotaExceeded(msg.into())
    }
}

/// Crate-wide Result alias
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use std::backtrace::{Backtrace, BacktraceStatus};

    // ERR-OBS-01: backtrace capture on the error chain.

    #[test]
    fn chained_error_backtrace_follows_capture_status() {
        // Capture is env-controlled (RUST_BACKTRACE / RUST_LIB_BACKTRACE).
        // Enabled → both constructors hold a Captured backtrace; disabled → None.
        let enabled = Backtrace::capture().status() == BacktraceStatus::Captured;
        let msg_err = ChainedError::msg("bt-probe-msg");
        let src_err = ChainedError::with_source("bt-probe-ctx", std::io::Error::other("inner"));
        assert_eq!(msg_err.backtrace().is_some(), enabled);
        assert_eq!(src_err.backtrace().is_some(), enabled);
        if enabled {
            assert_eq!(
                msg_err.backtrace().unwrap().status(),
                BacktraceStatus::Captured
            );
            let s = msg_err.backtrace_str().unwrap();
            assert!(!s.is_empty(), "captured backtrace string must not be empty");
        } else {
            assert!(msg_err.backtrace_str().is_none());
        }
        // force_capture always yields Captured — proves the wiring is real,
        // independent of the ambient env.
        assert_eq!(
            Backtrace::force_capture().status(),
            BacktraceStatus::Captured
        );
    }

    #[test]
    fn chained_error_display_omits_backtrace() {
        // Cross-language contract: Display stays the clean message only,
        // backtrace lives in Debug and backtrace_str() (ERR-OBS-01).
        let e = ChainedError::msg("boom");
        assert_eq!(e.to_string(), "boom");
        let dbg = format!("{e:?}");
        assert!(dbg.contains("boom"), "Debug keeps the message");
    }

    #[test]
    fn display_node_not_found() {
        let e = Error::NodeNotFound(42u128);
        assert_eq!(e.to_string(), "Node not found: 42");
    }

    #[test]
    fn display_duplicate_node() {
        let e = Error::DuplicateNode(99u128);
        assert_eq!(e.to_string(), "Duplicate node ID: 99");
    }

    #[test]
    fn display_dimension_mismatch() {
        let e = Error::DimensionMismatch {
            expected: 128,
            got: 64,
        };
        assert_eq!(
            e.to_string(),
            "Vector dimension mismatch: expected 128, got 64"
        );
    }

    #[test]
    fn display_wal_error() {
        let e = Error::wal_error("corrupt crc");
        assert_eq!(e.to_string(), "WAL error: corrupt crc");
    }

    #[test]
    fn display_incompatible_format() {
        let e = Error::IncompatibleFormat {
            expected_magic: *b"VWAL",
            expected_version: 2,
            found_magic: *b"VNDX",
            found_version: 1,
            hint: "wrong file type".into(),
        };
        let s = e.to_string();
        assert!(s.contains("expected magic"), "should mention expected");
        assert!(s.contains("found magic"), "should mention found");
        assert!(s.contains("wrong file type"), "should include hint");
        assert!(s.contains("2"), "should mention expected version");
        assert!(s.contains("1"), "should mention found version");
    }

    #[test]
    fn display_engine_not_initialized() {
        let e = Error::NotInitialized;
        assert_eq!(e.to_string(), "Engine not initialized");
    }

    #[test]
    fn display_resource_limit() {
        let e = Error::ResourceLimit("too many requests".into());
        assert_eq!(e.to_string(), "Resource limit exceeded: too many requests");
    }

    #[test]
    fn display_node_id_collision() {
        let e = Error::NodeIdCollision(42u128);
        assert_eq!(e.to_string(), "Node ID collision: 42");
    }

    #[test]
    fn display_cycle_detected() {
        let e = Error::CycleDetected;
        assert_eq!(e.to_string(), "Cycle detected in graph operation");
    }

    #[test]
    fn display_iql_parse_error() {
        let e = Error::IqlParse {
            msg: "unexpected token".into(),
            line: 3,
            col: 15,
        };
        assert_eq!(
            e.to_string(),
            "IQL parse error at line 3, col 15: unexpected token"
        );
    }

    #[test]
    fn display_not_found() {
        let e = Error::NotFound {
            kind: "namespace".into(),
            id: "my-ns".into(),
        };
        assert_eq!(e.to_string(), "namespace not found: my-ns");
    }

    #[test]
    fn display_validation_error() {
        let e = Error::Validation {
            field: "name".into(),
            reason: "cannot be empty".into(),
        };
        assert_eq!(e.to_string(), "Validation error on name: cannot be empty");
    }

    #[test]
    fn display_timeout() {
        let e = Error::Timeout {
            operation: "search".into(),
            duration_ms: 5000,
        };
        assert_eq!(e.to_string(), "Operation search timed out after 5000ms");
    }

    #[test]
    fn display_database_busy() {
        let e = Error::DatabaseBusy("lock held".into());
        assert_eq!(e.to_string(), "Database busy: lock held");
    }

    #[test]
    fn io_error_conversion() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let e: Error = io.into();
        assert_eq!(e.to_string(), "IO error: file not found");
    }

    #[test]
    fn debug_format() {
        let e = Error::NodeNotFound(7u128);
        let debug = format!("{:?}", e);
        assert!(
            debug.contains("NodeNotFound"),
            "Debug should contain variant name"
        );
        assert!(debug.contains("7"), "Debug should contain the value");
    }

    #[test]
    fn serde_msg_error_display() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid utf-8");
        let e = SerdeMsgError::new("text index decode error", inner);
        assert_eq!(e.to_string(), "text index decode error");
    }

    #[test]
    fn serde_msg_error_source() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid utf-8");
        let e = SerdeMsgError::new("text index decode error", inner);
        let source = e.source().unwrap();
        assert_eq!(source.to_string(), "invalid utf-8");
    }

    #[test]
    fn serde_msg_error_into_vanta_error() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid utf-8");
        let e = Error::serialization(SerdeMsgError::new("text index decode error", inner));
        assert!(e.to_string().contains("text index decode error"));
        assert!(e.source().is_some());
        let source_msg = e.source().unwrap().to_string();
        assert_eq!(source_msg, "text index decode error");
    }

    #[test]
    fn serialization_error_source_plain() {
        let inner = postcard::Error::SerdeSerCustom;
        let e = Error::serialization(inner);
        assert!(e.source().is_some());
    }

    // ── Remaining Display variants ──

    #[test]
    fn display_search_error() {
        let e = Error::Search(ChainedError::msg("query failed"));
        assert_eq!(e.to_string(), "Search error: query failed");
    }

    #[test]
    fn display_runtime_error() {
        let e = Error::Runtime(ChainedError::msg("unexpected crash"));
        assert_eq!(e.to_string(), "Runtime error: unexpected crash");
    }

    #[test]
    fn display_restore_error() {
        let e = Error::Restore(ChainedError::msg("checksum mismatch"));
        assert_eq!(e.to_string(), "Restore error: checksum mismatch");
    }

    #[test]
    fn display_backup_error() {
        let e = Error::Backup(ChainedError::msg("disk full"));
        assert_eq!(e.to_string(), "Backup error: disk full");
    }

    #[test]
    fn display_backend_error() {
        let e = Error::Backend(ChainedError::msg("rocksdb corruption"));
        assert_eq!(e.to_string(), "Backend error: rocksdb corruption");
    }

    #[test]
    fn display_generic_error() {
        let e = Error::Generic(ChainedError::msg("something broke"));
        assert_eq!(e.to_string(), "Generic error: something broke");
    }

    #[test]
    fn display_cli_error() {
        let e = Error::Cli(ChainedError::msg("bad flag"));
        assert_eq!(e.to_string(), "CLI error: bad flag");
    }

    #[test]
    fn display_iql_error() {
        let e = Error::Iql(ChainedError::msg("invalid syntax"));
        assert_eq!(e.to_string(), "IQL error: invalid syntax");
    }

    #[test]
    fn display_invalid_input() {
        let e = Error::InvalidInput("null not allowed".into());
        assert_eq!(e.to_string(), "Invalid input: null not allowed");
    }

    #[test]
    fn display_schema_error() {
        let e = Error::Schema("missing field".into());
        assert_eq!(e.to_string(), "Schema error: missing field");
    }

    #[test]
    fn display_unsupported_operation() {
        let e = Error::UnsupportedOperation {
            operation: "pivot".into(),
            detail: "not implemented yet".into(),
        };
        assert_eq!(
            e.to_string(),
            "Unsupported operation: pivot — not implemented yet"
        );
    }

    #[test]
    fn display_execution_conflict() {
        let e = Error::ExecutionConflict {
            resource: "node_42".into(),
            detail: "concurrent write detected".into(),
        };
        assert_eq!(
            e.to_string(),
            "Execution conflict on node_42: concurrent write detected"
        );
    }

    #[test]
    fn display_wal_version_mismatch() {
        let e = Error::WALVersionMismatch {
            expected: 3,
            found: 1,
            hint: "upgrade required".into(),
        };
        let s = e.to_string();
        assert!(s.contains("expected 3"));
        assert!(s.contains("found 1"));
        assert!(s.contains("upgrade required"));
    }

    // ── is_retriable ──

    #[test]
    fn is_retriable_true_for_busy() {
        let e = Error::DatabaseBusy("locked".into());
        assert!(e.is_retriable());
    }

    #[test]
    fn is_retriable_true_for_timeout() {
        let e = Error::Timeout {
            operation: "search".into(),
            duration_ms: 5000,
        };
        assert!(e.is_retriable());
    }

    #[test]
    fn is_retriable_true_for_resource_limit() {
        let e = Error::ResourceLimit("memory".into());
        assert!(e.is_retriable());
    }

    #[test]
    fn is_retriable_true_for_backend_error() {
        let e = Error::Backend(ChainedError::msg("io error"));
        assert!(e.is_retriable());
    }

    #[test]
    fn is_retriable_true_for_wal_error() {
        let e = Error::Wal(ChainedError::msg("crc fail"));
        assert!(e.is_retriable());
    }

    #[test]
    fn is_retriable_false_for_node_not_found() {
        let e = Error::NodeNotFound(42);
        assert!(!e.is_retriable());
    }

    #[test]
    fn is_retriable_false_for_validation() {
        let e = Error::Validation {
            field: "name".into(),
            reason: "empty".into(),
        };
        assert!(!e.is_retriable());
    }

    #[test]
    fn is_retriable_false_for_not_initialized() {
        let e = Error::NotInitialized;
        assert!(!e.is_retriable());
    }

    // ── recovery_hint ──

    #[test]
    fn recovery_hint_for_database_busy() {
        let e = Error::DatabaseBusy("lock".into());
        assert!(e.recovery_hint().unwrap().contains("Wait for the lock"));
    }

    #[test]
    fn recovery_hint_for_timeout() {
        let e = Error::Timeout {
            operation: "x".into(),
            duration_ms: 1,
        };
        assert!(e.recovery_hint().unwrap().contains("Increase the timeout"));
    }

    #[test]
    fn recovery_hint_for_incompatible_format() {
        let e = Error::IncompatibleFormat {
            expected_magic: *b"VWAL",
            expected_version: 2,
            found_magic: *b"VNDX",
            found_version: 1,
            hint: "".into(),
        };
        assert!(e.recovery_hint().unwrap().contains("Delete the WAL"));
    }

    #[test]
    fn recovery_hint_for_node_not_found() {
        let e = Error::NodeNotFound(1);
        assert!(e.recovery_hint().unwrap().contains("may have been deleted"));
    }

    #[test]
    fn recovery_hint_for_not_found() {
        let e = Error::NotFound {
            kind: "ns".into(),
            id: "x".into(),
        };
        assert!(e.recovery_hint().unwrap().contains("Verify"));
    }

    #[test]
    fn recovery_hint_none_for_not_initialized() {
        let e = Error::NotInitialized;
        assert!(e.recovery_hint().is_none());
    }

    #[test]
    fn recovery_hint_none_for_cycle_detected() {
        let e = Error::CycleDetected;
        assert!(e.recovery_hint().is_none());
    }

    #[test]
    fn recovery_hint_for_wal_points_at_salvage() {
        // FIND-109: ERR-011 abort must guide to the opt-in salvage path.
        let e = Error::wal_error("WAL shard 1 is truncated: 39 durable records");
        assert!(e.recovery_hint().unwrap().contains("wal salvage"));
        assert_eq!(e.code(), "VANTADB_IO_ERROR");
    }

    #[test]
    fn recovery_hint_for_wal_states_that_salvage_is_destructive() {
        // FIND-1019: `wal salvage` truncates the segment and quarantines the
        // discarded tail. The hint called that "repair", which an operator
        // reads as lossless - both facts have to be in the text.
        let e = Error::wal_error("WAL shard 0 is truncated");
        let hint = e.recovery_hint().expect("WAL errors carry a hint");
        assert!(
            !hint.to_ascii_lowercase().contains("repair"),
            "salvage is destructive, the hint must not call it repair: {hint}"
        );
        assert!(
            hint.contains("truncat"),
            "the hint must name the truncation: {hint}"
        );
        assert!(
            hint.contains("quarantin"),
            "the hint must name the quarantine of the discarded tail: {hint}"
        );
    }

    // ── ChainedError ──

    #[test]
    fn chained_error_msg_only() {
        let e = ChainedError::msg("something went wrong");
        assert_eq!(e.to_string(), "something went wrong");
        assert!(e.source().is_none());
    }

    #[test]
    fn chained_error_with_source() {
        let inner = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let e = ChainedError::with_source("read config", inner);
        // Display includes both context and source
        assert!(e.to_string().contains("read config"));
        assert!(e.to_string().contains("file not found"));
        // Source is accessible
        let src = e.source().unwrap();
        assert_eq!(src.to_string(), "file not found");
    }

    #[test]
    fn chained_error_debug() {
        let inner = std::io::Error::new(std::io::ErrorKind::Other, "disk error");
        let e = ChainedError::with_source("write failed", inner);
        let dbg = format!("{:?}", e);
        assert!(dbg.contains("ChainedError"));
    }

    #[test]
    fn chained_error_source_none_after_msg() {
        let e = ChainedError::msg("just a message");
        assert!(e.source().is_none());
    }

    // ── Helper constructors ──

    #[test]
    fn wal_error_sourced() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "crc mismatch");
        let e = Error::wal_error_sourced("WAL segment 3", inner);
        assert!(e.to_string().contains("WAL error"));
        assert!(e.to_string().contains("WAL segment 3"));
        assert!(e.to_string().contains("crc mismatch"));
        assert!(e.is_retriable());
    }

    #[test]
    fn generic_error_sourced() {
        let inner = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let e = Error::generic_error_sourced("init failed", inner);
        assert!(e.to_string().contains("Generic error"));
        assert!(e.to_string().contains("init failed"));
        assert!(e.to_string().contains("access denied"));
    }

    #[test]
    fn backend_error_constructor() {
        let e = Error::backend_error("rocksdb closed");
        assert_eq!(e.to_string(), "Backend error: rocksdb closed");
    }

    #[test]
    fn restore_error_constructor() {
        let e = Error::restore_error("backup not found");
        assert_eq!(e.to_string(), "Restore error: backup not found");
    }

    #[test]
    fn restore_error_sourced() {
        let inner = std::io::Error::new(std::io::ErrorKind::NotFound, "no file");
        let e = Error::restore_error_sourced("restore snapshot", inner);
        assert!(e.to_string().contains("Restore error"));
        assert!(e.to_string().contains("restore snapshot"));
        assert!(e.to_string().contains("no file"));
    }

    #[test]
    fn backup_error_constructor() {
        let e = Error::backup_error("disk full");
        assert_eq!(e.to_string(), "Backup error: disk full");
    }

    #[test]
    fn backup_error_sourced() {
        let inner = std::io::Error::new(std::io::ErrorKind::StorageFull, "no space");
        let e = Error::backup_error_sourced("create backup", inner);
        assert!(e.to_string().contains("Backup error"));
        assert!(e.to_string().contains("create backup"));
    }

    // ── Std Error source chain ──

    #[test]
    fn vanta_error_source_for_serialization() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "bad bytes");
        let e = Error::Serialization(Box::new(inner));
        let src = e.source();
        assert!(src.is_some());
        assert_eq!(src.unwrap().to_string(), "bad bytes");
    }

    #[test]
    fn vanta_error_source_none_for_simple_variants() {
        let e = Error::NotInitialized;
        assert!(e.source().is_none());
    }

    #[test]
    fn serde_msg_error_std_error_trait() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "utf8 error");
        let e = SerdeMsgError::new("decode", inner);
        // std::error::Error trait
        let err: &dyn StdError = &e;
        assert_eq!(err.to_string(), "decode");
        assert!(err.source().is_some());
    }

    #[test]
    fn io_error_from_trait() {
        let io = std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout");
        let e: Error = io.into();
        assert_eq!(e.to_string(), "IO error: timeout");
    }

    // ── recovery_hint for remaining branches ──

    #[test]
    fn recovery_hint_for_resource_limit() {
        let e = Error::ResourceLimit("memory".into());
        let hint = e.recovery_hint();
        assert!(hint.is_some());
        assert!(hint.unwrap().contains("Reduce memory pressure"));
    }

    #[test]
    fn recovery_hint_for_schema_error() {
        let e = Error::Schema("migration failed".into());
        let hint = e.recovery_hint();
        assert!(hint.is_some());
        assert!(hint.unwrap().contains("Reinitialize"));
    }

    #[test]
    fn recovery_hint_for_wal_version_mismatch() {
        let e = Error::WALVersionMismatch {
            expected: 2,
            found: 1,
            hint: "upgrade".into(),
        };
        let hint = e.recovery_hint();
        assert!(hint.is_some());
        assert!(hint.unwrap().contains("written by a different version"));
    }

    #[test]
    fn recovery_hint_for_restore_error() {
        let e = Error::Restore(ChainedError::msg("checksum fail"));
        let hint = e.recovery_hint();
        assert!(hint.is_some());
        assert!(hint.unwrap().contains("backup file exists"));
    }

    #[test]
    fn recovery_hint_for_backup_error() {
        let e = Error::Backup(ChainedError::msg("disk full"));
        let hint = e.recovery_hint();
        assert!(hint.is_some());
        assert!(hint.unwrap().contains("writable"));
    }

    // ── More helper constructors ──

    #[test]
    fn generic_error_constructor() {
        let e = Error::generic_error("something broke");
        assert_eq!(e.to_string(), "Generic error: something broke");
    }

    #[test]
    fn generic_error_sourced_display() {
        let inner = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let e = Error::generic_error_sourced("init db", inner);
        assert!(e.to_string().contains("Generic error"));
        assert!(e.to_string().contains("init db"));
        assert!(e.to_string().contains("access denied"));
    }

    // ── Serialization display ──

    #[test]
    fn display_serialization_error_with_serde_msg() {
        let inner = std::io::Error::new(std::io::ErrorKind::InvalidData, "bad data");
        let serde_err = SerdeMsgError::new("decode error", inner);
        let e = Error::Serialization(Box::new(serde_err));
        assert_eq!(e.to_string(), "Serialization error: decode error");
        let source = e.source().unwrap();
        assert_eq!(source.to_string(), "decode error");
    }

    // ── Result type alias ──

    #[test]
    fn result_type_alias() {
        let ok: i32 = 42;
        assert_eq!(ok, 42);
        let err: Result<i32> = Err(Error::NotInitialized);
        assert!(err.is_err());
    }

    // ── Display for Serialization with plain error ──

    #[test]
    fn display_serialization_error_plain() {
        let inner = std::io::Error::new(std::io::ErrorKind::Other, "plain fail");
        let e = Error::Serialization(Box::new(inner));
        assert_eq!(e.to_string(), "Serialization error: plain fail");
    }

    // ── code() canonical snapshot — ERR-CORE-01 ──
    //
    // The mapping below IS the contract from `docs/api/ERROR_HANDLING.md` §1.1
    // (10 canonical codes, `VANTADB_` prefix per §1.2). If a variant's code
    // changes, the doc table must change in the same PR — bindings (Python,
    // TS/WASM, MCP) normalize against these exact strings.

    fn all_variants() -> Vec<(Error, &'static str)> {
        use Error::*;
        vec![
            (NodeNotFound(1), "VANTADB_NOT_FOUND"),
            (DuplicateNode(1), "VANTADB_VALIDATION_ERROR"),
            (
                DimensionMismatch {
                    expected: 1,
                    got: 2,
                },
                "VANTADB_VALIDATION_ERROR",
            ),
            (Wal(ChainedError::msg("x")), "VANTADB_IO_ERROR"),
            (
                WALVersionMismatch {
                    expected: 1,
                    found: 2,
                    hint: "h".into(),
                },
                "VANTADB_CORRUPT",
            ),
            (
                Serialization(Box::new(std::io::Error::other("x"))),
                "VANTADB_CORRUPT",
            ),
            (Io(std::io::Error::other("x")), "VANTADB_IO_ERROR"),
            (
                IncompatibleFormat {
                    expected_magic: *b"VWAL",
                    expected_version: 2,
                    found_magic: *b"VNDX",
                    found_version: 1,
                    hint: "h".into(),
                },
                "VANTADB_CORRUPT",
            ),
            (NotInitialized, "VANTADB_BUSY"),
            (ResourceLimit("mem".into()), "VANTADB_RESOURCE_LIMIT"),
            (NodeIdCollision(1), "VANTADB_VALIDATION_ERROR"),
            (CycleDetected, "VANTADB_VALIDATION_ERROR"),
            (
                IqlParse {
                    msg: "m".into(),
                    line: 1,
                    col: 1,
                },
                "VANTADB_VALIDATION_ERROR",
            ),
            (
                NotFound {
                    kind: "k".into(),
                    id: "i".into(),
                },
                "VANTADB_NOT_FOUND",
            ),
            (
                Validation {
                    field: "f".into(),
                    reason: "r".into(),
                },
                "VANTADB_VALIDATION_ERROR",
            ),
            (
                Timeout {
                    operation: "o".into(),
                    duration_ms: 1,
                },
                "VANTADB_TIMEOUT",
            ),
            (
                UnsupportedOperation {
                    operation: "o".into(),
                    detail: "d".into(),
                },
                "VANTADB_VALIDATION_ERROR",
            ),
            (
                ExecutionConflict {
                    resource: "r".into(),
                    detail: "d".into(),
                },
                "VANTADB_VALIDATION_ERROR",
            ),
            (Iql(ChainedError::msg("x")), "VANTADB_INVALID_ARGUMENT"),
            (Cli(ChainedError::msg("x")), "VANTADB_IO_ERROR"),
            (Search(ChainedError::msg("x")), "VANTADB_IO_ERROR"),
            (Runtime(ChainedError::msg("x")), "VANTADB_IO_ERROR"),
            (Restore(ChainedError::msg("x")), "VANTADB_CORRUPT"),
            (Backup(ChainedError::msg("x")), "VANTADB_CORRUPT"),
            (Generic(ChainedError::msg("x")), "VANTADB_WASM_ERROR"),
            (Backend(ChainedError::msg("x")), "VANTADB_IO_ERROR"),
            (InvalidInput("x".into()), "VANTADB_VALIDATION_ERROR"),
            (Schema("x".into()), "VANTADB_CORRUPT"),
            (DatabaseBusy("x".into()), "VANTADB_BUSY"),
            (NoVectorForKey("k".into()), "VANTADB_VALIDATION_ERROR"),
            // ERR-CORE-01: typed overflow variants (replace the ResourceLimit(format!) catch-alls)
            (
                VectorLenOverflow {
                    id: 1,
                    len: 2,
                    limit: 3,
                },
                "VANTADB_RESOURCE_LIMIT",
            ),
            (
                EdgeCountOverflow {
                    id: 1,
                    count: 2,
                    limit: 3,
                },
                "VANTADB_RESOURCE_LIMIT",
            ),
            (
                QuotaExceeded("namespace 'test' storage quota exceeded".to_string()),
                "VANTADB_RESOURCE_LIMIT",
            ),
            (
                AdmissionRejected {
                    code: RejectionCode::PayloadTooLarge,
                    field: None,
                    detail: "payload 11 bytes exceeds limit 5".to_string(),
                },
                "VANTADB_VALIDATION_ERROR",
            ),
        ]
    }

    #[test]
    fn code_snapshot_all_variants() {
        for (e, want) in all_variants() {
            assert_eq!(e.code(), want, "code() drifted for variant {e:?}");
        }
    }

    #[test]
    fn code_always_uses_vantadb_prefix() {
        for (e, _) in all_variants() {
            assert!(
                e.code().starts_with("VANTADB_"),
                "code() for {e:?} must carry the VANTADB_ prefix, got {}",
                e.code()
            );
        }
    }

    #[test]
    fn code_covers_all_10_canonical_codes() {
        let emitted: std::collections::BTreeSet<&str> =
            all_variants().iter().map(|(e, _)| e.code()).collect();
        // CLOSED is lifecycle-only (never emitted by code() on Error).
        let expected: std::collections::BTreeSet<&str> = [
            "VANTADB_VALIDATION_ERROR",
            "VANTADB_NOT_FOUND",
            "VANTADB_TIMEOUT",
            "VANTADB_BUSY",
            "VANTADB_RESOURCE_LIMIT",
            "VANTADB_CORRUPT",
            "VANTADB_INVALID_ARGUMENT",
            "VANTADB_IO_ERROR",
            "VANTADB_WASM_ERROR",
        ]
        .into_iter()
        .collect();
        assert_eq!(emitted, expected);
    }

    #[test]
    fn is_retriable_stays_consistent_with_code_table() {
        // ERROR_HANDLING.md §1.1/§2 per-variant truth: TIMEOUT and BUSY
        // (DatabaseBusy only) are retriable; within RESOURCE_LIMIT only the
        // dynamic `ResourceLimit` is — the typed overflow variants are hard
        // on-disk limits. Within IO_ERROR only Backend/Wal are.
        for (e, code) in all_variants() {
            let retriable = match code {
                "VANTADB_TIMEOUT" => true,
                "VANTADB_BUSY" => matches!(e, Error::DatabaseBusy(_)),
                "VANTADB_RESOURCE_LIMIT" => matches!(e, Error::ResourceLimit(_)),
                "VANTADB_IO_ERROR" => {
                    matches!(e, Error::Backend(_) | Error::Wal(_))
                }
                _ => false,
            };
            assert_eq!(
                e.is_retriable(),
                retriable,
                "is_retriable() drifted for {e:?} (code {code})"
            );
        }
    }

    #[test]
    fn overflow_variants_are_typed_not_retriable_and_hinted() {
        let e = Error::VectorLenOverflow {
            id: 42,
            len: 1,
            limit: u32::MAX,
        };
        assert_eq!(e.code(), "VANTADB_RESOURCE_LIMIT");
        assert!(!e.is_retriable(), "on-disk format limits are hard");
        assert!(e.to_string().contains("42"));
        assert!(e.recovery_hint().is_some());

        let e = Error::EdgeCountOverflow {
            id: 7,
            count: u16::MAX as usize + 2,
            limit: u16::MAX,
        };
        assert_eq!(e.code(), "VANTADB_RESOURCE_LIMIT");
        assert!(!e.is_retriable());
        // ERR-029's ops.rs test asserts the message names the concrete limit.
        assert!(
            e.to_string().contains("65535"),
            "display must name the u16 limit, got: {e}"
        );
        assert!(e.recovery_hint().is_some());
    }

    #[test]
    fn display_quota_exceeded() {
        let e = Error::quota_exceeded("namespace 'test' record quota exceeded: limit is 10");
        assert_eq!(
            e.to_string(),
            "quota exceeded: namespace 'test' record quota exceeded: limit is 10"
        );
        assert_eq!(e.code(), "VANTADB_RESOURCE_LIMIT");
        assert!(!e.is_retriable());
        assert!(e.recovery_hint().is_some());
    }
}
