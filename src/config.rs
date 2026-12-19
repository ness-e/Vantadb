//! Configuration system for VantaDB engine.
//!
//! Defines [`Config`] with typed fields, environment variable parsing,
//! and per-backend configuration options with fallback defaults.
//!
//! ponytail: 1287L but cohesive — enums, structs, Default (env parsing), builder
//! methods, and hot-reload watcher are all interdependent. Splitting would add
//! indirection without reducing real complexity. Leave as-is.

use crate::backend::BackendKind;
use crate::storage::engine::SegmentOptimizerConfig;
#[cfg(feature = "advanced-tokenizer")]
use crate::tokenizer::AdvancedTokenizerConfig;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
#[cfg(feature = "hot-reload")]
use std::sync::{Arc, RwLock};
use tracing::debug;
use tracing::warn;

const DEFAULT_RSS_THRESHOLD: f64 = 0.80;

/// Maximum entries in text_stats_cache before watermark eviction.
pub(crate) const MAX_TEXT_STATS_CACHE: usize = 100_000;
/// Maximum entries in text_ns_cache before watermark eviction.
pub(crate) const MAX_TEXT_NS_CACHE: usize = 1_000;
/// Maximum field→value pairs in cardinality_stats before eviction.
pub(crate) const MAX_CARDINALITY_PAIRS: usize = 10_000;

/// Debug-only marker for secret fields (FIND-588): `"[REDACTED]"` when a value
/// is set, `"None"` when unset — so `{:?}` still tells you *whether* a secret
/// is configured without printing it. Deliberately display-only redaction:
/// key-material zeroization happens where the key is actually used
/// (`crate::crypto`, `Zeroizing`), and `Config` fields stay `pub` movable
/// `String`s — a `Drop` impl would forbid moving fields out of the struct
/// (E0509) and break the public API right before the `v0.10.0` freeze.
fn redacted(v: &Option<String>) -> &'static str {
    if v.is_some() {
        "[REDACTED]"
    } else {
        "None"
    }
}

/// Debug-only redaction of URL userinfo (FIND-588 audit): a URL may embed
/// credentials as `scheme://user[:pass]@host`, so the userinfo segment is
/// replaced with `[REDACTED]` while the rest of the URL stays visible for
/// diagnostics. Minimal manual parse — no URL-crate dependency: the
/// authority is delimited by the first `/`, `?`, or `#` after `://` (or end
/// of string), and the userinfo ends at the **last** `@` inside it. Without
/// `://`, or without `@` inside the authority, the URL is returned untouched
/// (an `@` in the path or query is never treated as userinfo).
fn redact_url_userinfo(url: &str) -> Cow<'_, str> {
    let Some(scheme_end) = url.find("://") else {
        return Cow::Borrowed(url);
    };
    let auth_start = scheme_end + 3;
    let auth_end = url[auth_start..]
        .find(['/', '?', '#'])
        .map(|i| auth_start + i)
        .unwrap_or(url.len());
    let Some(at) = url[auth_start..auth_end].rfind('@') else {
        return Cow::Borrowed(url);
    };
    let mut out = String::with_capacity(url.len());
    out.push_str(&url[..auth_start]);
    out.push_str("[REDACTED]");
    out.push_str(&url[auth_start + at..]);
    Cow::Owned(out)
}

// FFI guard constants — single source of truth for transport-specific limits
// (WSM-09, research-vantadb-wasm-20260825 H-12). Values are `max()` across all
// transports so unifying them is a no-op for callers using the per-transport
// limit; only callers asking for the larger value benefit. Bump only when the
// underlying engine (HNSW `ef_search`, allocation budget) can safely accept it.

// Maximum length of an f32 vector at the FFI trust boundary.
// Pre-existing: WASM 10_000_000 (`vantadb/wasm/src/lib.rs` legacy), Node
// `MAX_VEC_DIM * 4 = 40_000` (10k * sizeof(f32)). Take the larger.
pub const MAX_F32_VEC_LEN: usize = 10_000_000;

// Maximum number of elements per batch ingestion call (trust boundary, FFI).
pub const MAX_BATCH_SIZE: usize = 100_000;

// Maximum value accepted for `top_k` / `k` across all search entry points
// (ERR-022). Pre-existing: WASM/Python 1_000, Node 10_000. Take the larger so
// node callers can ask for larger result sets and existing WASM/Python callers
// requesting k > 1_000 (silently clamped before) now receive what they asked
// for, with a `clamp_top_k`-style warning.
pub const MAX_K: usize = 10_000;

// Maximum vector dimension accepted at the FFI trust boundary.
// Pre-existing: Node `MAX_VEC_DIM = 10_000`. Aligned with the max reasonable
// embedding dimension for current transformer models (~3k for open weights;
// 10k leaves headroom for future growth without breaking existing callers).
pub const MAX_VEC_DIM: usize = 10_000;

/// Log output format for the VantaDB server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    /// Compact human-readable output (default for CLI). No targets, thread IDs,
    /// or file/line info. ANSI colors enabled for terminals.
    #[default]
    Compact,
    /// JSON-structured output (default for server). Full metadata: ISO 8601
    /// timestamp, level, target, file, line, thread_id. Suitable for log
    /// aggregators (Datadog, ELK, Grafana Loki).
    Json,
    /// Full human-readable format with targets, file/line, thread IDs, ANSI
    /// colors. Useful for debugging.
    Full,
}

impl LogFormat {
    /// Parse from an env var value (case-insensitive).
    pub fn from_env_value(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "json" | "1" | "true" => LogFormat::Json,
            "full" | "verbose" => LogFormat::Full,
            _ => LogFormat::Compact,
        }
    }
}

/// Synchronisation mode for WAL and storage writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncMode {
    /// Forces fsync/fdatasync on every write operation to the WAL and storage backend.
    ///
    /// WARNING: This mode guarantees maximum durability (ACID compliance) but carries a
    /// critical performance penalty. On standard SATA SSDs and HDDs, it can degrade write
    /// throughput by 10x to 100x (latencies up to 10-100ms per write) compared to `Periodic`.
    /// Only use this mode for transactional workloads where data durability is strictly
    /// prioritized over ingest speed (e.g., financial transactions).
    Always,
    /// Flushes data periodically to disk (default). Combines high throughput with
    /// reasonable durability guarantees. With no explicit `flush_threshold`, it
    /// syncs every 128 appended records (FIND-1045): up to 127 unsynced records
    /// per shard (≤127 × `wal_shards`, ≈508 with the default 4) can be lost on
    /// crash — pass an explicit threshold of 1 (or use `Always`) when zero
    /// extra loss is required.
    #[default]
    Periodic,
    /// Disables explicit flushing to disk. Relies entirely on the OS page cache.
    /// Provides maximum performance but risks losing the last few writes in case of a crash.
    Never,
}

/// Controls whether mmap vector prefetching is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrefetchMode {
    /// Auto — currently behaves like `Enabled`. Only selected explicitly
    /// (e.g. `VANTADB_PREFETCH=auto`); not the default anymore.
    Auto,
    /// Force prefetch on regardless of storage type.
    Enabled,
    /// Default — prefetch off. Avoids `madvise`/`PrefetchVirtualMemory`
    /// syscall overhead and duplicate neighbor lookups in the hot search loop
    /// (PERF-04). Set `Enabled` to get the old behaviour.
    #[default]
    Disabled,
}

impl PrefetchMode {
    /// Parse from an env var value (case-insensitive).
    pub fn from_env_value(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "disabled" | "off" | "0" | "false" => PrefetchMode::Disabled,
            "enabled" | "on" | "1" | "true" => PrefetchMode::Enabled,
            _ => PrefetchMode::Auto,
        }
    }

    /// Returns `true` if prefetch is active for this mode.
    pub fn is_enabled(self) -> bool {
        match self {
            PrefetchMode::Disabled => false,
            PrefetchMode::Auto | PrefetchMode::Enabled => true,
        }
    }
}

/// Opt-in group-commit batching for the async ingestion pipeline (WIRE-06).
///
/// When enabled, `AsyncIngestionPipeline`
/// workers accumulate up to `max_batch_records` tasks (waiting at most
/// `max_wait_ms` for the batch to fill) and commit them with a single
/// `batch_insert_with_opts` call: one `insert_lock` acquisition, one WAL
/// `batch_append` per shard (≤1 fsync per shard), one HNSW bulk insert —
/// instead of one of each per record.
///
/// Default (`enabled = true`) = group-commit batching enabled by default.
///
/// Declared latency window (Hyrum surface): with `enabled = true` a task's
/// acknowledgement is delayed by up to `max_wait_ms` plus the batch commit
/// time. Durability is unchanged: the caller is only acked after the batch is
/// written to the WAL under the configured [`SyncMode`] (durable = acked).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InsertBatchConfig {
    /// Master switch. `true` (default) enables group-commit batching (WIRE-06).
    pub enabled: bool,
    /// Cycle closes when this many records are queued (bounded batch size).
    pub max_batch_records: usize,
    /// Cycle closes when this long elapses since the cycle opened (ms).
    /// `0` = commit immediately after the first record (no gather window).
    pub max_wait_ms: u64,
    /// Channel capacity / backpressure bound for queued ingestion tasks.
    pub max_queued_records: usize,
}

/// Canonical alias for group-commit configuration.
pub type GroupCommitConfig = InsertBatchConfig;

impl Default for InsertBatchConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_batch_records: 64,
            max_wait_ms: 2,
            max_queued_records: 1024,
        }
    }
}

impl InsertBatchConfig {
    /// Alias for max_wait_ms / max_delay_ms.
    pub fn window_ms(&self) -> u64 {
        self.max_wait_ms
    }

    /// Alias for max_batch_records.
    pub fn max_batch_size(&self) -> usize {
        self.max_batch_records
    }
    /// Boundary validation for env/builder input: zero `max_batch_records`
    /// (a nonsensical bound that would silently degrade to 1-record batches)
    /// and zero `max_queued_records` (a zero-capacity channel cannot be
    /// constructed) both degrade to defaults. `max_wait_ms = 0` is valid
    /// (commit immediately after the first record, no gather window).
    pub fn sanitized(mut self) -> Self {
        let defaults = Self::default();
        if self.max_batch_records == 0 {
            self.max_batch_records = defaults.max_batch_records;
        }
        if self.max_queued_records == 0 {
            self.max_queued_records = defaults.max_queued_records;
        }
        // Defense in depth (review P2-01): an unbounded wait window would hold
        // acks indefinitely and leak one blocking timer thread per recv; cap it.
        self.max_wait_ms = self.max_wait_ms.min(60_000);
        self.max_batch_records = self.max_batch_records.min(self.max_queued_records.max(1));
        self
    }
}

/// RBAC domain configuration mapping API tokens to roles (Q1=B: propio, 6to dominio).
#[derive(Clone, Default)]
pub struct RbacCfg {
    /// Map of token values to role names.
    pub token_role_map: HashMap<String, String>,
    /// MEMG-04: operator-declared namespace-scoped roles (tenant isolation).
    ///
    /// Registered in addition to the built-in `admin`/`reader`/`writer`
    /// roles; an entry whose name collides with a built-in is ignored (the
    /// built-in definition cannot be overridden). A credential mapped (via
    /// `token_role_map`) to a namespace-scoped role can only touch the
    /// namespaces granted here — on every namespace-enforced surface.
    pub roles: HashMap<String, RbacRoleCfg>,
}

/// Debug view of `token_role_map` (FIND-588): the map's *keys* are live API
/// tokens, so only the mapped roles are printed, keyed by `[REDACTED]`.
struct RedactedTokenRoleMap<'a>(&'a HashMap<String, String>);

impl fmt::Debug for RedactedTokenRoleMap<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for role in self.0.values() {
            map.entry(&"[REDACTED]", &role);
        }
        map.finish()
    }
}

impl fmt::Debug for RbacCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RbacCfg")
            .field(
                "token_role_map",
                &RedactedTokenRoleMap(&self.token_role_map),
            )
            .field("roles", &self.roles)
            .finish()
    }
}

/// MEMG-04: namespace grants for one operator-declared role.
///
/// A role with only namespace grants has no global read/write permission:
/// requests whose namespace cannot be determined fall back to the global
/// check and are denied (fail closed).
#[derive(Debug, Clone, Default)]
pub struct RbacRoleCfg {
    /// Namespaces this role may read (and search/list/export).
    pub namespace_read: Vec<String>,
    /// Namespaces this role may write.
    pub namespace_write: Vec<String>,
    /// Namespaces this role may delete (FIND-301). Additive: a role that
    /// declares nothing here still deletes through [`Self::namespace_write`]
    /// (backward compatibility); an explicit entry grants delete on its own.
    pub namespace_delete: Vec<String>,
}

/// Compat alias: `RbacConfig` es el nombre historico; `RbacCfg` es el canonico F3C.
// Sin shims de env aqui — solo alias de tipo (cero costo, cero divergencia).
pub type RbacConfig = RbacCfg;
pub type StorageConfig = StorageCfg;

/// FIND-304: load [`RbacCfg`] from the TOML file named by
/// `VANTADB_RBAC_FILE` (`None`/empty = no file, the default).
///
/// Accepted shape (the `[rbac_config.*]` spelling is what
/// `docs/user/operations/hardening.md` documented before this loader existed;
/// `[rbac]` is the canonical short form):
///
/// ```toml
/// [rbac.token_role_map]
/// "sk-tenant-a" = "tenant_alpha"
///
/// [rbac.roles.tenant_alpha]
/// namespace_read = ["alpha"]
/// namespace_write = ["alpha"]
/// namespace_delete = []
/// ```
///
/// A document whose top level is the RBAC table itself (`[token_role_map]` /
/// `[roles.<name>]`) is also accepted. Every failure (unreadable file,
/// malformed TOML, wrong types) warns and falls back to
/// [`RbacCfg::default`] — fail closed: a broken file grants no credential,
/// and tokens are never logged.
fn rbac_config_from_path(path: Option<&str>) -> RbacCfg {
    let Some(path) = path.map(str::trim).filter(|p| !p.is_empty()) else {
        return RbacCfg::default();
    };
    #[cfg(feature = "cli")]
    {
        match std::fs::read_to_string(path) {
            Ok(content) => match rbac_config_from_toml(&content) {
                Ok(cfg) => {
                    debug!(
                        tokens = cfg.token_role_map.len(),
                        roles = cfg.roles.len(),
                        "VANTADB_RBAC_FILE"
                    );
                    cfg
                }
                Err(error) => {
                    warn!("Invalid VANTADB_RBAC_FILE={path:?} ({error}) - ignoring");
                    RbacCfg::default()
                }
            },
            Err(error) => {
                warn!("Cannot read VANTADB_RBAC_FILE={path:?} ({error}) - ignoring");
                RbacCfg::default()
            }
        }
    }
    #[cfg(not(feature = "cli"))]
    {
        // `toml` is an optional dependency of the `cli` feature: without it
        // the file cannot be parsed. Fail closed loudly instead of silently.
        warn!(
            "VANTADB_RBAC_FILE={path:?} is set but TOML support is not compiled in \
             (the `toml` dependency ships with the `cli` feature) - ignoring"
        );
        RbacCfg::default()
    }
}

/// FIND-304: parse the RBAC TOML document (shape documented on
/// [`rbac_config_from_path`]).
#[cfg(feature = "cli")]
fn rbac_config_from_toml(content: &str) -> Result<RbacCfg, String> {
    // `Error::message()` only: its `Display` echoes the offending document line
    // (a token lives there) and this error reaches a `warn!`.
    let document: toml::Table = toml::from_str(content).map_err(|e| e.message().to_string())?;
    match (document.get("rbac"), document.get("rbac_config")) {
        (Some(_), Some(_)) => Err("declare either [rbac] or [rbac_config], not both".to_string()),
        (Some(section), None) | (None, Some(section)) => rbac_section_from_toml(section),
        // Bare document: the top level is the RBAC table itself.
        (None, None) => {
            let value = toml::Value::Table(document);
            rbac_section_from_toml(&value)
        }
    }
}

/// FIND-304: one RBAC table (`token_role_map` + `roles`).
#[cfg(feature = "cli")]
fn rbac_section_from_toml(section: &toml::Value) -> Result<RbacCfg, String> {
    let table = section
        .as_table()
        .ok_or("the `rbac` section must be a TOML table")?;
    let mut cfg = RbacCfg::default();

    if let Some(map) = table.get("token_role_map") {
        for (token, role) in map
            .as_table()
            .ok_or("rbac.token_role_map must be a table")?
        {
            if token.is_empty() {
                // An empty key would authenticate `Authorization: Bearer `
                // (empty token) for whatever role it maps to.
                return Err("rbac.token_role_map keys must be non-empty tokens".to_string());
            }
            let role = role
                .as_str()
                .ok_or("rbac.token_role_map values must be strings")?;
            cfg.token_role_map.insert(token.clone(), role.to_string());
        }
    }

    if let Some(roles) = table.get("roles") {
        for (name, role) in roles.as_table().ok_or("rbac.roles must be a table")? {
            cfg.roles
                .insert(name.clone(), rbac_role_from_toml(name, role)?);
        }
    }

    Ok(cfg)
}

/// FIND-304: one operator-declared role (`namespace_{read,write,delete}`).
#[cfg(feature = "cli")]
fn rbac_role_from_toml(name: &str, role: &toml::Value) -> Result<RbacRoleCfg, String> {
    let role = role
        .as_table()
        .ok_or_else(|| format!("rbac.roles[{name:?}] must be a table"))?;
    let mut cfg = RbacRoleCfg::default();
    for (field, target) in [
        ("namespace_read", &mut cfg.namespace_read),
        ("namespace_write", &mut cfg.namespace_write),
        ("namespace_delete", &mut cfg.namespace_delete),
    ] {
        let Some(list) = role.get(field) else {
            continue;
        };
        for item in list
            .as_array()
            .ok_or_else(|| format!("rbac.roles[{name:?}].{field} must be an array"))?
        {
            target.push(
                item.as_str()
                    .ok_or_else(|| format!("rbac.roles[{name:?}].{field} entries must be strings"))?
                    .to_string(),
            );
        }
    }
    Ok(cfg)
}

/// Storage domain view (F3C C2): organizacion interna; fuente unica sigue en [`Config`] plano.
#[derive(Clone)]
pub struct StorageCfg {
    pub storage_path: String,
    pub read_only: bool,
    pub force_mmap: bool,
    pub mmap_hnsw: bool,
    pub backend_kind: BackendKind,
    pub sync_mode: SyncMode,
    pub version_history_limit: Option<usize>,
    pub bulk_commit_interval: Option<usize>,
    pub wal_buffer_size: Option<usize>,
    pub flush_threshold: Option<usize>,
    pub encryption_key: Option<String>,
    /// Path to a file holding the hex-encoded master key.
    /// Configured via `VANTADB_ENCRYPTION_KEY_FILE`.
    pub encryption_key_file: Option<std::path::PathBuf>,
    /// Command whose stdout is the hex-encoded master key.
    /// Configured via `VANTADB_ENCRYPTION_KEY_CMD`.
    pub encryption_key_cmd: Option<String>,
    pub wal_shards: usize,
    pub flat_threshold: Option<usize>,
    pub export_base_dir: Option<std::path::PathBuf>,
    /// Backup directory for live snapshots (checkpoints).
    /// Configured via `VANTADB_BACKUP_DIR` (legacy `VANTA_BACKUP_DIR` is deprecated).
    pub backup_dir: Option<std::path::PathBuf>,
    pub group_commit: GroupCommitConfig,
    pub segment_optimizer: SegmentOptimizerConfig,
}

impl fmt::Debug for StorageCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorageCfg")
            .field("storage_path", &self.storage_path)
            .field("read_only", &self.read_only)
            .field("force_mmap", &self.force_mmap)
            .field("mmap_hnsw", &self.mmap_hnsw)
            .field("backend_kind", &self.backend_kind)
            .field("sync_mode", &self.sync_mode)
            .field("version_history_limit", &self.version_history_limit)
            .field("bulk_commit_interval", &self.bulk_commit_interval)
            .field("wal_buffer_size", &self.wal_buffer_size)
            .field("flush_threshold", &self.flush_threshold)
            .field("encryption_key", &redacted(&self.encryption_key))
            .field("encryption_key_file", &self.encryption_key_file)
            .field("encryption_key_cmd", &redacted(&self.encryption_key_cmd))
            .field("wal_shards", &self.wal_shards)
            .field("flat_threshold", &self.flat_threshold)
            .field("export_base_dir", &self.export_base_dir)
            .field("backup_dir", &self.backup_dir)
            .field("group_commit", &self.group_commit)
            .field("segment_optimizer", &self.segment_optimizer)
            .finish()
    }
}

/// Server domain view (F3C C1, polo dominante 9/14 churn).
#[derive(Clone)]
pub struct ServerCfg {
    pub host: String,
    pub port: u16,
    pub api_key: Option<String>,
    pub alt_api_key: Option<String>,
    pub jwt_secret: Option<String>,
    pub require_auth: bool,
    pub allow_insecure: bool,
    pub rate_limit_rpm: u32,
    pub trusted_proxies: Vec<std::net::IpAddr>,
    pub allowed_origins: Vec<String>,
    pub dashboard_dir: Option<std::path::PathBuf>,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub log_format: LogFormat,
    pub audit_log_path: Option<std::path::PathBuf>,
    pub audit_max_bytes: u64,
    pub audit_max_files: u32,
    pub self_healing: bool,
    pub self_healing_quiet_secs: u64,
}

impl fmt::Debug for ServerCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerCfg")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("api_key", &redacted(&self.api_key))
            .field("alt_api_key", &redacted(&self.alt_api_key))
            .field("jwt_secret", &redacted(&self.jwt_secret))
            .field("require_auth", &self.require_auth)
            .field("allow_insecure", &self.allow_insecure)
            .field("rate_limit_rpm", &self.rate_limit_rpm)
            .field("trusted_proxies", &self.trusted_proxies)
            .field("allowed_origins", &self.allowed_origins)
            .field("dashboard_dir", &self.dashboard_dir)
            .field("tls_cert_path", &self.tls_cert_path)
            .field("tls_key_path", &self.tls_key_path)
            .field("log_format", &self.log_format)
            .field("audit_log_path", &self.audit_log_path)
            .field("audit_max_bytes", &self.audit_max_bytes)
            .field("audit_max_files", &self.audit_max_files)
            .field("self_healing", &self.self_healing)
            .field("self_healing_quiet_secs", &self.self_healing_quiet_secs)
            .finish()
    }
}

/// LLM domain view (F3C C3).
#[derive(Clone)]
pub struct LlmCfg {
    pub llm_url: String,
    pub llm_model: String,
    pub llm_summarize_model: String,
    pub local_model_path: String,
    /// OpenAI API key for remote embeddings (optional — missing key defers error to embed call, B2b).
    /// Configured via `VANTADB_OPENAI_API_KEY` (legacy `VANTA_OPENAI_API_KEY` is deprecated).
    pub openai_api_key: Option<String>,
    /// OpenAI embedding model name (default: `text-embedding-3-small`).
    /// Configured via `VANTADB_OPENAI_MODEL` (legacy `VANTA_OPENAI_MODEL` is deprecated).
    pub openai_model: String,
    /// Embedding provider selector (default: `ollama`).
    /// Values: `ollama`, `openai`, `local` (ONNX). Configured via `VANTADB_EMBEDDING_PROVIDER`
    /// (legacy `VANTA_EMBEDDING_PROVIDER` is deprecated).
    pub embedding_provider: String,
    /// When true, embedding generation fails closed if ONNX or local models are unavailable.
    pub strict_embeddings: bool,
    #[cfg(feature = "advanced-tokenizer")]
    pub advanced_tokenizer_config: Option<AdvancedTokenizerConfig>,
}

impl fmt::Debug for LlmCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("LlmCfg");
        s.field("llm_url", &redact_url_userinfo(&self.llm_url))
            .field("llm_model", &self.llm_model)
            .field("llm_summarize_model", &self.llm_summarize_model)
            .field("local_model_path", &self.local_model_path)
            .field("openai_api_key", &redacted(&self.openai_api_key))
            .field("openai_model", &self.openai_model)
            .field("embedding_provider", &self.embedding_provider)
            .field("strict_embeddings", &self.strict_embeddings);
        #[cfg(feature = "advanced-tokenizer")]
        s.field("advanced_tokenizer_config", &self.advanced_tokenizer_config);
        s.finish()
    }
}

/// Eviction/memory domain view (F3C C4).
#[derive(Debug, Clone)]
pub struct EvictionCfg {
    pub memory_limit: Option<u64>,
    pub prefetch_mode: PrefetchMode,
    pub rss_threshold: f64,
    pub eviction_weight_hits: f64,
    pub eviction_weight_confidence: f64,
    pub eviction_weight_importance: f64,
    pub eviction_weight_recency: f64,
    pub eviction_ratio: f64,
}

/// Pool/runtime domain view (F3C C5).
#[derive(Debug, Clone)]
pub struct PoolCfg {
    pub max_blocking_threads: usize,
    pub max_connections: usize,
    pub pool_acquire_timeout_ms: u64,
    pub circuit_breaker_failure_threshold: u32,
    pub circuit_breaker_open_timeout_secs: u64,
    pub batch_size: Option<usize>,
    pub insert_lock_timeout_ms: u64,
    pub file_lock_timeout_ms: u64,
}

fn default_max_blocking_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get() * 2)
        .unwrap_or(16)
}

impl Default for StorageCfg {
    fn default() -> Self {
        Self {
            storage_path: "vantadb_data".to_string(),
            read_only: false,
            force_mmap: false,
            mmap_hnsw: true,
            backend_kind: BackendKind::Fjall,
            sync_mode: SyncMode::Periodic,
            version_history_limit: Some(32),
            bulk_commit_interval: None,
            wal_buffer_size: None,
            flush_threshold: None,
            encryption_key: None,
            encryption_key_file: None,
            encryption_key_cmd: None,
            wal_shards: 4,
            flat_threshold: Some(10000),
            export_base_dir: None,
            backup_dir: None,
            group_commit: GroupCommitConfig::default(),
            segment_optimizer: SegmentOptimizerConfig::default(),
        }
    }
}

impl Default for ServerCfg {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            require_auth: false,
            allow_insecure: false,
            rate_limit_rpm: 600,
            trusted_proxies: Vec::new(),
            allowed_origins: Vec::new(),
            dashboard_dir: None,
            tls_cert_path: None,
            tls_key_path: None,
            log_format: LogFormat::Compact,
            audit_log_path: None,
            audit_max_bytes: 10 * 1024 * 1024,
            audit_max_files: 5,
            self_healing: true,
            self_healing_quiet_secs: 300,
        }
    }
}

impl Default for LlmCfg {
    fn default() -> Self {
        Self {
            llm_url: "http://localhost:11434".to_string(),
            llm_model: "all-minilm".to_string(),
            llm_summarize_model: "llama3".to_string(),
            local_model_path: "embeddings/models/multilingual-e5-small/onnx".to_string(),
            openai_api_key: None,
            openai_model: "text-embedding-3-small".to_string(),
            embedding_provider: "ollama".to_string(),
            strict_embeddings: true,
            #[cfg(feature = "advanced-tokenizer")]
            advanced_tokenizer_config: None,
        }
    }
}

impl LlmCfg {
    /// Effective configuration for a local ONNX embedding provider (FIND-414).
    ///
    /// Reads the environment through [`Config::default`] — the single source
    /// the rest of the engine uses — so the provider honors the *real* policy
    /// (`VANTADB_EMBEDDING_PROVIDER`, `VANTADB_LOCAL_MODEL`,
    /// `VANTADB_STRICT_EMBEDDINGS`, `VANTADB_ALLOW_DUMMY_EMBEDDINGS`) instead
    /// of a hardcoded [`LlmCfg::default`].
    ///
    /// A non-empty `model_dir` overrides `VANTADB_LOCAL_MODEL` (an explicit
    /// argument wins over the environment); an empty one keeps the env value.
    ///
    /// The path it carries is raw: [`resolve_model_location`] decides where it
    /// lives (cwd → exe dir → data dir) at the point of use.
    // Compiled only where it is used: the local provider (`embed-local` /
    // `remote-inference`) and the unit tests that pin the contract.
    // `LocalOnnxProvider` (el unico consumidor) es `embed-local`: en un build solo
    // `remote-inference` esta fn se compilaria sin llamarla y el gate `-D warnings`
    // (clippy `never_used`) caeria (FIND-414, review adversarial Required #2).
    #[cfg(any(feature = "embed-local", test))]
    pub(crate) fn for_local_model(model_dir: &str) -> Self {
        let mut cfg = Config::default().llm_cfg();
        if !model_dir.trim().is_empty() {
            cfg.local_model_path = model_dir.to_string();
        }
        cfg
    }
}

/// Base directories tried for a relative `local_model_path`, in order.
///
/// The default (`embeddings/models/...`) used to be resolved against the
/// process cwd only, so a server launched from any other directory reported the
/// model as missing even when it was installed (FIND-697). Candidates: the cwd
/// (repository checkouts), the executable's directory (models shipped next to
/// the binary) and the VantaDB data dir (`~/.vantadb`, where
/// `scripts/setup-embeddings.ps1` installs the model).
fn local_model_bases() -> Vec<PathBuf> {
    let mut bases = Vec::with_capacity(3);
    if let Ok(cwd) = env::current_dir() {
        bases.push(cwd);
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            bases.push(dir.to_path_buf());
        }
    }
    if let Some(data_dir) = home_data_dir(crate::utils::env_chain(
        env::var_os("HOME"),
        env::var_os("USERPROFILE"),
    )) {
        bases.push(data_dir);
    }
    bases
}

/// `~/.vantadb`, the data dir `scripts/setup-embeddings.ps1` installs the model into.
///
/// Returns `None` when `HOME`/`USERPROFILE` is absent **or empty**: an empty
/// home used to yield a `.vantadb` base relative to the CWD, so the model could
/// resolve as missing (or match by accident) depending on the launch directory
/// (FIND-751). Filters again on purpose: the test hands over the raw `Some("")`.
fn home_data_dir(home: Option<std::ffi::OsString>) -> Option<PathBuf> {
    crate::utils::env_value(home).map(|h| PathBuf::from(h).join(".vantadb"))
}

/// Discovery defaults (model dirs) applied ONLY when no path is configured.
///
/// FIND-698: these are a fallback for `Unset`, never a repair for a wrong
/// configured path.
const DISCOVERY_MODEL_DIRS: [&str; 3] = [
    "embeddings/models/multilingual-e5-small/onnx",
    "embeddings/models/embeddinggemma-2/onnx",
    "embeddings/models/embeddinggemma-300m/onnx",
];

/// Discovery defaults (tokenizer dirs), mirroring [`DISCOVERY_MODEL_DIRS`].
const DISCOVERY_TOKENIZER_DIRS: [&str; 3] = [
    "embeddings/models/multilingual-e5-small",
    "embeddings/models/embeddinggemma-2",
    "embeddings/models/embeddinggemma-300m",
];

fn discovery_model_dirs() -> Vec<PathBuf> {
    DISCOVERY_MODEL_DIRS.iter().map(PathBuf::from).collect()
}

/// Where the local ONNX model lives, decided by ONE contract (FIND-704).
///
/// Precedence, in order:
/// 1. an empty/whitespace path → [`Unset`](ModelLocation::Unset): the
///    discovery defaults apply;
/// 2. an absolute path → [`Resolved`](ModelLocation::Resolved) exactly as
///    configured (the user owns absolute paths; whether it loads is the
///    loader's business);
/// 3. a relative path → the first existing candidate under
///    [`local_model_bases`] (cwd → executable dir → `~/.vantadb`);
/// 4. nothing exists → [`ConfiguredMissing`](ModelLocation::ConfiguredMissing),
///    preserving the configured value and, for diagnosis only, the first
///    discovery default present on disk.
///
/// The discovery defaults are NEVER applied to a configured path: doing so
/// loaded an unrelated model in strict mode and returned real vectors
/// (FIND-698).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelLocation {
    /// The path exists (absolute paths are taken as configured).
    Resolved(PathBuf),
    /// A non-empty path was configured but no base contains it.
    ConfiguredMissing {
        /// What the user configured, untouched.
        configured: PathBuf,
        /// First hardcoded discovery default present on disk. Diagnostic
        /// only: it is reported, never loaded.
        discovered: Option<PathBuf>,
    },
    /// No path configured: the discovery defaults apply.
    Unset,
}

impl ModelLocation {
    /// The model dir the loader uses.
    ///
    /// Preserves the historical `resolve_local_model_path` output: a
    /// configured-but-missing path is returned as configured so the error
    /// message keeps naming what the user set.
    pub fn model_dir(&self) -> &Path {
        match self {
            Self::Resolved(path) => path,
            Self::ConfiguredMissing { configured, .. } => configured,
            Self::Unset => Path::new(""),
        }
    }

    /// One-line explanation naming every path involved (configured and, when
    /// present, the discovery default that will NOT be used).
    pub fn diagnostic(&self) -> String {
        match self {
            Self::Resolved(path) => format!("model dir '{}'", path.display()),
            Self::ConfiguredMissing {
                configured,
                discovered: Some(discovered),
            } => format!(
                "configured model dir '{}' not found under cwd, exe dir or data dir; \
                 a default model exists at '{}' but is never applied to a configured path",
                configured.display(),
                discovered.display()
            ),
            Self::ConfiguredMissing {
                configured,
                discovered: None,
            } => format!(
                "configured model dir '{}' not found under cwd, exe dir or data dir",
                configured.display()
            ),
            Self::Unset => "no local model path configured: discovery defaults apply".to_string(),
        }
    }

    /// Pure resolver: `bases` and `discovery` are injected so the precedence
    /// table is testable without mutating the process cwd or environment.
    fn resolve(raw: &str, bases: &[PathBuf], discovery: &[PathBuf]) -> Self {
        // FIND-703: an unset path must stay unset. `Path::new("").join("..")`
        // resolves to the cwd, which made every "is it empty?" discovery branch
        // unreachable and silently pointed the loader at the launch directory.
        if raw.trim().is_empty() {
            return Self::Unset;
        }
        let configured = Path::new(raw);
        if configured.is_absolute() {
            return Self::Resolved(configured.to_path_buf());
        }
        if let Some(found) = bases
            .iter()
            .map(|b| b.join(configured))
            .find(|c| c.exists())
        {
            return Self::Resolved(found);
        }
        Self::ConfiguredMissing {
            configured: configured.to_path_buf(),
            discovered: discovery.iter().find(|d| d.is_dir()).cloned(),
        }
    }
}

/// Resolve `local_model_path` with the documented precedence (FIND-704).
pub fn resolve_model_location(raw: &str) -> ModelLocation {
    let location = ModelLocation::resolve(raw, &local_model_bases(), &discovery_model_dirs());
    if let ModelLocation::ConfiguredMissing { configured, .. } = &location {
        debug!(
            model_path = %configured.display(),
            "local model path not found under cwd, exe dir or data dir; keeping the configured value"
        );
    }
    location
}

/// Resolve `local_model_path` against `local_model_bases`.
///
/// Absolute paths are returned untouched, and so is a relative path that no
/// candidate contains: the error message must keep naming what the user
/// configured instead of a path this function invented.
///
/// Thin wrapper over [`resolve_model_location`] for the callers that only
/// need the dir (FIND-704 keeps the historical output byte for byte).
///
/// Kept for compatibility: new code should use [`resolve_model_location`],
/// which distinguishes a resolved dir from a configured-but-missing one.
pub fn resolve_local_model_path(raw: &str) -> PathBuf {
    resolve_model_location(raw).model_dir().to_path_buf()
}

/// Candidate ONNX weights paths in commit order (FIND-704: the single list).
///
/// `llm` loads from it, `embedding_health` probes it and the MCP crate checks
/// presence through [`model_files_present`] — no caller keeps its own copy.
/// The hardcoded model dirs are a DISCOVERY fallback for an unset model dir,
/// never a repair for a wrong one (FIND-698).
pub(crate) fn model_path_candidates(model_dir: &str) -> Vec<PathBuf> {
    let mut candidates = vec![
        Path::new(model_dir).join("model.onnx"),
        Path::new(model_dir).join("onnx/model.onnx"),
        Path::new(model_dir).join("model_int8.onnx"),
    ];
    if model_dir.trim().is_empty() {
        candidates.extend(
            DISCOVERY_MODEL_DIRS
                .iter()
                .map(|d| Path::new(d).join("model.onnx")),
        );
    }
    candidates
}

/// Tokenizer candidates that mirror [`model_path_candidates`] (FIND-703):
/// same discovery gate, so a partial install can never pair model A's weights
/// with model B's tokenizer.
pub(crate) fn tokenizer_candidates(model_dir: &str) -> Vec<PathBuf> {
    let mut candidates = vec![
        Path::new(model_dir).join("tokenizer.json"),
        Path::new(model_dir).join("../tokenizer.json"),
        Path::new(model_dir).join("../../tokenizer.json"),
    ];
    if model_dir.trim().is_empty() {
        candidates.extend(
            DISCOVERY_TOKENIZER_DIRS
                .iter()
                .map(|d| Path::new(d).join("tokenizer.json")),
        );
    }
    candidates
}

/// The ONNX weights file a session would commit, in candidate order plus the
/// recursive fallback.
///
/// FIND-642: the budget estimate must price the file that actually loads.
/// FIND-179: "is a model installed here?" must be the loader's answer, not a
/// second copy of the candidate list.
pub(crate) fn resolve_model_path(model_dir: &str) -> Option<PathBuf> {
    for p in model_path_candidates(model_dir) {
        if p.exists() {
            return Some(p);
        }
    }
    // Recursive fallback (mirrors the loader): first *.onnx under model_dir,
    // else model.onnx one level down.
    if let Ok(dir) = std::fs::read_dir(model_dir) {
        for e in dir.flatten() {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()) == Some("onnx") {
                return Some(path);
            }
            let sub = path.join("model.onnx");
            if sub.exists() {
                return Some(sub);
            }
        }
    }
    None
}

/// True when both weights and a tokenizer would be found for `model_dir`.
///
/// One answer for the MCP presence check (FIND-704) instead of a third copy
/// of the candidate list in `vantadb-mcp`.
pub fn model_files_present(model_dir: &str) -> bool {
    resolve_model_path(model_dir).is_some()
        && tokenizer_candidates(model_dir).iter().any(|p| p.exists())
}

/// Resolve which ONNX Runtime dylib `ort` would load.
///
/// Mirrors `ort`'s own selection (`ORT_DYLIB_PATH` wins, else the platform
/// default searched via PATH): pure, touches no `ort` globals, unit-tested.
///
/// FIND-704: the ONE implementation. `llm` (session loader) and
/// `embedding_health` (probe) consume it instead of keeping literal copies
/// that can drift.
///
/// Gated on `embed-local`: outside that feature nothing loads `ort`, and an
/// ungated copy trips `-D dead-code` in the default build (measured by the
/// pre-commit clippy gate).
#[cfg(feature = "embed-local")]
pub(crate) fn resolve_ort_dylib_path() -> PathBuf {
    match env::var("ORT_DYLIB_PATH") {
        Ok(s) if !s.is_empty() => PathBuf::from(s),
        _ => {
            #[cfg(target_os = "windows")]
            {
                let candidates = [
                    Path::new(".venv/Lib/site-packages/onnxruntime/capi/onnxruntime.dll"),
                    Path::new(
                        "vantadb-python/.venv/Lib/site-packages/onnxruntime/capi/onnxruntime.dll",
                    ),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                PathBuf::from("onnxruntime.dll")
            }
            #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
            {
                let candidates = [
                    Path::new(".venv/lib/site-packages/onnxruntime/capi/libonnxruntime.so"),
                    Path::new(
                        "vantadb-python/.venv/lib/site-packages/onnxruntime/capi/libonnxruntime.so",
                    ),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                PathBuf::from("libonnxruntime.so")
            }
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            {
                let candidates = [
                    Path::new(".venv/lib/site-packages/onnxruntime/capi/libonnxruntime.dylib"),
                    Path::new(
                        "vantadb-python/.venv/lib/site-packages/onnxruntime/capi/libonnxruntime.dylib",
                    ),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                PathBuf::from("libonnxruntime.dylib")
            }
            #[cfg(not(any(
                target_os = "windows",
                target_os = "linux",
                target_os = "android",
                target_os = "freebsd",
                target_os = "macos",
                target_os = "ios"
            )))]
            {
                PathBuf::from("onnxruntime")
            }
        }
    }
}

/// Base directories tried for repository assets (`embeddings/...`), in order.
///
/// The assets live in the checkout, are junctioned into the data dir by
/// `scripts/setup-embeddings.ps1`, and the MCP server runs with both the repo
/// root and a package dir as cwd (`vantadb-mcp`), so the parent of the cwd and
/// the compile-time crate root are real answers too. cwd first: a checkout in
/// the launch directory wins.
fn asset_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        bases.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            bases.push(parent.to_path_buf());
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            bases.push(dir.to_path_buf());
        }
    }
    if let Some(data_dir) = home_data_dir(crate::utils::env_chain(
        env::var_os("HOME"),
        env::var_os("USERPROFILE"),
    )) {
        bases.push(data_dir);
    }
    bases.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    bases
}

/// Candidate paths for an asset relative to `embeddings/` (e.g. `manifest.json`
/// or `models/<id>/onnx`), in precedence order.
pub fn embeddings_asset_candidates(rel: &str) -> Vec<PathBuf> {
    asset_bases()
        .into_iter()
        .map(|base| base.join("embeddings").join(rel))
        .collect()
}

/// First existing candidate for `rel` under `embeddings/`.
pub fn resolve_embeddings_asset(rel: &str) -> Option<PathBuf> {
    embeddings_asset_candidates(rel)
        .into_iter()
        .find(|p| p.exists())
}

impl Default for EvictionCfg {
    fn default() -> Self {
        Self {
            memory_limit: None,
            prefetch_mode: PrefetchMode::Disabled,
            rss_threshold: DEFAULT_RSS_THRESHOLD,
            eviction_weight_hits: 1.0,
            eviction_weight_confidence: 2.0,
            eviction_weight_importance: 3.0,
            eviction_weight_recency: 1.0,
            eviction_ratio: 0.20,
        }
    }
}

impl Default for PoolCfg {
    fn default() -> Self {
        let max_blocking = default_max_blocking_threads();
        Self {
            max_blocking_threads: max_blocking,
            max_connections: max_blocking * 2,
            pool_acquire_timeout_ms: 5000,
            circuit_breaker_failure_threshold: 5,
            circuit_breaker_open_timeout_secs: 30,
            batch_size: None,
            insert_lock_timeout_ms: 5000,
            file_lock_timeout_ms: 1000,
        }
    }
}

/// Audit requirement for the memory surface (proof-of-write).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MemoryGovernanceAudit {
    /// Append the audit event synchronously before the commit; a missing sink
    /// fails the write. The default.
    #[default]
    Required,
    /// A sink failure is logged (`warn!`) and the write continues — a declared
    /// degraded mode, never a silent no-op.
    BestEffort,
}

impl MemoryGovernanceAudit {
    /// Parse from an env value (case-insensitive). Unknown values fall back to
    /// [`MemoryGovernanceAudit::Required`] (fail-closed).
    pub fn from_env_value(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "best_effort" | "best-effort" => MemoryGovernanceAudit::BestEffort,
            _ => MemoryGovernanceAudit::Required,
        }
    }
}

/// Memory-governance configuration (proof-of-write admission policy).
///
/// The nested `memory_governance` block of [`Config`]. The `strict` and `audit`
/// defaults make the memory surface fail-closed: a rejection is an error, and a
/// required-but-unavailable audit sink rejects the write before commit.
#[derive(Debug, Clone)]
pub struct MemoryGovernanceCfg {
    /// When `true` (default), a policy rejection is a hard `Err`. `false` keeps
    /// audit and classification but does not block the write on a policy
    /// rejection — the only rollback valve.
    pub strict: bool,
    /// Whether the audit event is required (default) or best-effort.
    pub audit: MemoryGovernanceAudit,
    /// External instruction origins that **extend** the immutable pipeline
    /// built-ins; never replaces them. Empty by default.
    pub instruction_origins: Vec<String>,
    /// Hard payload ceiling in bytes. `None` (default) = no limit.
    pub max_payload_bytes: Option<usize>,
    /// Namespaces explicitly denied. Empty by default.
    pub denied_namespaces: Vec<String>,
}

impl Default for MemoryGovernanceCfg {
    fn default() -> Self {
        Self {
            strict: true,
            audit: MemoryGovernanceAudit::Required,
            instruction_origins: Vec::new(),
            max_payload_bytes: None,
            denied_namespaces: Vec::new(),
        }
    }
}

impl From<&Config> for StorageCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            storage_path: cfg.storage_path.clone(),
            read_only: cfg.read_only,
            force_mmap: cfg.force_mmap,
            mmap_hnsw: cfg.mmap_hnsw,
            backend_kind: cfg.backend_kind,
            sync_mode: cfg.sync_mode,
            version_history_limit: cfg.version_history_limit,
            bulk_commit_interval: cfg.bulk_commit_interval,
            wal_buffer_size: cfg.wal_buffer_size,
            flush_threshold: cfg.flush_threshold,
            encryption_key: cfg.encryption_key.clone(),
            encryption_key_file: cfg.encryption_key_file.clone(),
            encryption_key_cmd: cfg.encryption_key_cmd.clone(),
            wal_shards: cfg.wal_shards,
            flat_threshold: cfg.flat_threshold,
            export_base_dir: cfg.export_base_dir.clone(),
            backup_dir: cfg.backup_dir.clone(),
            group_commit: cfg.insert_batch,
            segment_optimizer: cfg.segment_optimizer,
        }
    }
}

impl From<&Config> for ServerCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            host: cfg.host.clone(),
            port: cfg.port,
            api_key: cfg.api_key.clone(),
            alt_api_key: cfg.alt_api_key.clone(),
            jwt_secret: cfg.jwt_secret.clone(),
            require_auth: cfg.require_auth,
            allow_insecure: cfg.allow_insecure,
            rate_limit_rpm: cfg.rate_limit_rpm,
            trusted_proxies: cfg.trusted_proxies.clone(),
            allowed_origins: cfg.allowed_origins.clone(),
            dashboard_dir: cfg.dashboard_dir.clone(),
            tls_cert_path: cfg.tls_cert_path.clone(),
            tls_key_path: cfg.tls_key_path.clone(),
            log_format: cfg.log_format,
            audit_log_path: cfg.audit_log_path.clone(),
            audit_max_bytes: cfg.audit_max_bytes,
            audit_max_files: cfg.audit_max_files,
            self_healing: cfg.self_healing,
            self_healing_quiet_secs: cfg.self_healing_quiet_secs,
        }
    }
}

impl From<&Config> for LlmCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            llm_url: cfg.llm_url.clone(),
            llm_model: cfg.llm_model.clone(),
            llm_summarize_model: cfg.llm_summarize_model.clone(),
            local_model_path: cfg.local_model_path.clone(),
            openai_api_key: cfg.openai_api_key.clone(),
            openai_model: cfg.openai_model.clone(),
            embedding_provider: cfg.embedding_provider.clone(),
            strict_embeddings: cfg.strict_embeddings,
            #[cfg(feature = "advanced-tokenizer")]
            advanced_tokenizer_config: cfg.advanced_tokenizer_config.clone(),
        }
    }
}

impl From<&Config> for EvictionCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            memory_limit: cfg.memory_limit,
            prefetch_mode: cfg.prefetch_mode,
            rss_threshold: cfg.rss_threshold,
            eviction_weight_hits: cfg.eviction_weight_hits,
            eviction_weight_confidence: cfg.eviction_weight_confidence,
            eviction_weight_importance: cfg.eviction_weight_importance,
            eviction_weight_recency: cfg.eviction_weight_recency,
            eviction_ratio: cfg.eviction_ratio,
        }
    }
}

impl From<&Config> for PoolCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            max_blocking_threads: cfg.max_blocking_threads,
            max_connections: cfg.max_connections,
            pool_acquire_timeout_ms: cfg.pool_acquire_timeout_ms,
            circuit_breaker_failure_threshold: cfg.circuit_breaker_failure_threshold,
            circuit_breaker_open_timeout_secs: cfg.circuit_breaker_open_timeout_secs,
            batch_size: cfg.batch_size,
            insert_lock_timeout_ms: cfg.insert_lock_timeout_ms,
            file_lock_timeout_ms: cfg.file_lock_timeout_ms,
        }
    }
}

impl From<&Config> for RbacCfg {
    fn from(cfg: &Config) -> Self {
        Self {
            token_role_map: cfg.rbac_config.token_role_map.clone(),
            roles: cfg.rbac_config.roles.clone(),
        }
    }
}

impl From<&Config> for MemoryGovernanceCfg {
    fn from(cfg: &Config) -> Self {
        cfg.memory_governance.clone()
    }
}

impl Config {
    /// Vista de dominio storage (F3C fachada A: sin duplicar estado, construida al vuelo).
    pub fn storage_cfg(&self) -> StorageCfg {
        StorageCfg::from(self)
    }
    /// Vista de dominio server.
    pub fn server_cfg(&self) -> ServerCfg {
        ServerCfg::from(self)
    }
    /// Vista de dominio llm.
    pub fn llm_cfg(&self) -> LlmCfg {
        LlmCfg::from(self)
    }
    /// Vista de dominio eviction.
    pub fn eviction_cfg(&self) -> EvictionCfg {
        EvictionCfg::from(self)
    }
    /// Vista de dominio pool.
    pub fn pool_cfg(&self) -> PoolCfg {
        PoolCfg::from(self)
    }
    /// Vista de dominio rbac (Q1=B propio).
    pub fn rbac_cfg(&self) -> RbacCfg {
        RbacCfg::from(self)
    }
    /// Vista de dominio memory_governance (proof-of-write).
    pub fn memory_governance_cfg(&self) -> MemoryGovernanceCfg {
        MemoryGovernanceCfg::from(self)
    }
}

/// Subset of [`Config`] fields that are safe to modify at runtime.
///
/// Fields that change storage layout, backend, or security posture are excluded.
/// Only tuning knobs and log-level controls are reloaded.
#[derive(Debug, Clone)]
pub struct HotReloadConfig {
    /// Prefetch mode — safe to toggle between on/off.
    pub prefetch_mode: PrefetchMode,
    /// Log output format — can be changed at runtime for debugging.
    pub log_format: LogFormat,
    /// Rate limit in requests per minute per IP (0 = disabled).
    pub rate_limit_rpm: u32,
    /// Batch size for batch ingestion operations.
    pub batch_size: Option<usize>,
    /// WAL buffer size in bytes.
    pub wal_buffer_size: Option<usize>,
    /// Number of nodes before triggering implicit WAL flush.
    pub flush_threshold: Option<usize>,
    /// Timeout for acquiring the insert spin-lock (ms).
    pub insert_lock_timeout_ms: u64,
    /// Sync mode for durability vs throughput.
    pub sync_mode: SyncMode,
}

impl Default for HotReloadConfig {
    fn default() -> Self {
        Self {
            prefetch_mode: PrefetchMode::Disabled,
            log_format: LogFormat::Compact,
            rate_limit_rpm: 600,
            batch_size: None,
            wal_buffer_size: None,
            flush_threshold: None,
            insert_lock_timeout_ms: 5000,
            sync_mode: SyncMode::Periodic,
        }
    }
}

impl HotReloadConfig {
    /// Load hot-reloadable subset from a [`Config`].
    pub fn from_config(cfg: &Config) -> Self {
        Self {
            prefetch_mode: cfg.prefetch_mode,
            log_format: cfg.log_format,
            rate_limit_rpm: cfg.rate_limit_rpm,
            batch_size: cfg.batch_size,
            wal_buffer_size: cfg.wal_buffer_size,
            flush_threshold: cfg.flush_threshold,
            insert_lock_timeout_ms: cfg.insert_lock_timeout_ms,
            sync_mode: cfg.sync_mode,
        }
    }

    /// Refresh `Config` fields from this hot-reload snapshot.
    ///
    /// Returns `true` if at least one field changed.
    pub fn apply_to(&self, target: &mut Config) -> bool {
        let mut changed = false;
        macro_rules! update {
            ($field:ident) => {
                if target.$field != self.$field {
                    target.$field = self.$field.clone();
                    changed = true;
                }
            };
        }
        update!(prefetch_mode);
        update!(log_format);
        update!(rate_limit_rpm);
        update!(batch_size);
        update!(wal_buffer_size);
        update!(flush_threshold);
        update!(insert_lock_timeout_ms);
        update!(sync_mode);
        changed
    }
}

/// Unified configuration for VantaDB.
///
/// Consolidates engine, LLM, and server settings. Loads from environment
/// variables with sensible defaults and allows programmatic overrides.
///
/// # Examples
///
/// Override just the storage path and pass the rest of the defaults through:
///
/// ```rust
/// use vantadb::config::Config;
/// use vantadb::{BackendKind, Embedded};
///
/// let config = Config {
///     storage_path: ":memory:".into(),
///     backend_kind: BackendKind::InMemory,
///     ..Default::default()
/// };
///
/// let db = Embedded::open_with_config(config).expect("open database");
/// db.close().expect("close database");
/// ```
#[derive(Clone)]
pub struct Config {
    /// Directory path for persistent storage.
    pub storage_path: String,
    /// Host address to bind the HTTP server.
    pub host: String,
    /// Port number for the HTTP server.
    pub port: u16,
    /// Base URL for the LLM inference endpoint.
    pub llm_url: String,
    /// Model name for LLM inference.
    pub llm_model: String,
    /// Model name for LLM summarisation.
    pub llm_summarize_model: String,
    /// Local ONNX model directory for `embed-local` (e.g. `embeddings/models/multilingual-e5-small/onnx`).
    /// Configured via `VANTADB_LOCAL_MODEL`.
    pub local_model_path: String,
    /// OpenAI API key for remote embeddings (optional — missing key defers error to embed call, B2b).
    /// Configured via `VANTADB_OPENAI_API_KEY` (legacy `VANTA_OPENAI_API_KEY` is deprecated).
    pub openai_api_key: Option<String>,
    /// OpenAI embedding model name (default: `text-embedding-3-small`).
    /// Configured via `VANTADB_OPENAI_MODEL` (legacy `VANTA_OPENAI_MODEL` is deprecated).
    pub openai_model: String,
    /// Embedding provider selector (default: `ollama`).
    /// Values: `ollama`, `openai`, `local` (ONNX). Configured via `VANTADB_EMBEDDING_PROVIDER`
    /// (legacy `VANTA_EMBEDDING_PROVIDER` is deprecated).
    pub embedding_provider: String,
    /// When true, embedding operations fail-closed if ONNX or local models are unavailable.
    /// Default: `true`. Overridden via `VANTADB_STRICT_EMBEDDINGS=false` or `VANTADB_ALLOW_DUMMY_EMBEDDINGS=true`.
    pub strict_embeddings: bool,
    /// Optional memory limit in bytes.
    pub memory_limit: Option<u64>,
    /// MEMG-04: opt-in per-namespace record quota (fresh inserts only;
    /// updates and same-key rewrites never count). `None` (default) =
    /// unlimited. Configured via `VANTADB_MAX_RECORDS_PER_NAMESPACE`
    /// (`0` also means unlimited). Enforced on `put`/`put_batch`/
    /// `put_record_exact` (the JSONL import path) and on the `.vdbdump`
    /// bulk-import path (pre-checked over the whole payload before any chunk
    /// is written; the text namespace counter is updated as it imports,
    /// FIND-304). Best-effort under concurrency — the
    /// isolation barrier is namespace-scoped RBAC, this is a resource control.
    pub max_records_per_namespace: Option<u64>,
    /// Hard limit on records per namespace (TEC-14b). None = unlimited.
    pub max_namespace_records: Option<usize>,
    /// Hard limit on storage bytes per namespace (TEC-14b). None = unlimited.
    pub max_namespace_bytes: Option<u64>,
    /// If true, the engine operates in read-only mode.
    pub read_only: bool,
    /// If true, force mmap-based vector storage.
    pub force_mmap: bool,
    /// Whether to use memory-mapped storage for the HNSW index.
    /// When true, vectors in the HNSW index use zero-copy MmapFull representations
    /// instead of heap-allocated Full vectors. Enabled automatically on systems
    /// with <16GB RAM or LowResource profile. Set `force_mmap` to override.
    pub mmap_hnsw: bool,
    /// Prefetch mode for mmap vector pages during HNSW search.
    /// Controls whether `madvise(MADV_WILLNEED)` / `PrefetchVirtualMemory`
    /// is issued for unvisited neighbor pages in the hot search loop.
    /// Default: `Disabled` (prefetch off, PERF-04). Set `Enabled` or
    /// `VANTADB_PREFETCH=auto|enabled` to turn it on.
    pub prefetch_mode: PrefetchMode,
    /// RSS threshold (0.0–1.0) that triggers backpressure rejection.
    /// When the effective memory usage exceeds this fraction of the memory limit,
    /// write operations return `Error::ResourceLimit`.
    /// Set to 0.0 to disable backpressure entirely.
    pub rss_threshold: f64,
    /// Weight for hit count in eviction scoring (default: 1.0).
    pub eviction_weight_hits: f64,
    /// Weight for confidence score in eviction scoring (default: 2.0).
    pub eviction_weight_confidence: f64,
    /// Weight for importance score in eviction scoring (default: 3.0).
    pub eviction_weight_importance: f64,
    /// Weight for recency (last_accessed) in eviction scoring (default: 1.0).
    pub eviction_weight_recency: f64,
    /// Fraction of hot nodes to evict when memory pressure triggers (default: 0.20).
    pub eviction_ratio: f64,
    /// The chosen key-value storage backend.
    pub backend_kind: BackendKind,
    /// Maximum number of blocking threads for the async runtime.
    pub max_blocking_threads: usize,
    /// Maximum concurrent connections for the HTTP query pool (default: max_blocking_threads * 2).
    /// Configured via `VANTADB_MAX_CONNECTIONS`.
    pub max_connections: usize,
    /// Timeout in ms when acquiring a pool permit (default: 5000).
    /// Configured via `VANTADB_POOL_ACQUIRE_TIMEOUT_MS`.
    pub pool_acquire_timeout_ms: u64,
    /// Consecutive failures before the circuit breaker opens (default: 5).
    /// Configured via `VANTADB_CIRCUIT_BREAKER_FAILURE_THRESHOLD`.
    pub circuit_breaker_failure_threshold: u32,
    /// Seconds the circuit breaker stays open before probing half-open (default: 30).
    /// Configured via `VANTADB_CIRCUIT_BREAKER_OPEN_TIMEOUT_SECS`.
    pub circuit_breaker_open_timeout_secs: u64,
    /// Write synchronisation mode for durability vs. throughput.
    pub sync_mode: SyncMode,
    /// Optional Bearer token for HTTP API authentication (primary key).
    ///
    /// When set via `VANTADB_API_KEY`, the server requires
    /// `Authorization: Bearer <token>` on all protected endpoints.
    /// If `None`, the server runs without authentication (development mode).
    pub api_key: Option<String>,
    /// Alternative API key for zero-downtime rotation (SRV-04).
    ///
    /// When set via `VANTADB_ALT_API_KEY`, both the primary `api_key` and
    /// this `alt_api_key` are accepted simultaneously. This enables rolling
    /// key rotation: deploy new key as `alt_api_key`, switch clients, then
    /// promote to `api_key` and remove `alt_api_key`. Pattern from Qdrant
    /// v1.17 `alt_api_key`. If `None`, only `api_key` is validated.
    pub alt_api_key: Option<String>,
    /// HS256 secret for JWT Bearer authentication (SRV-06, ADR-039).
    ///
    /// When set via `VANTADB_JWT_SECRET`, the server additionally accepts
    /// `Authorization: Bearer <jwt>` where `<jwt>` is an HS256-signed token
    /// with a present `sub` and a non-expired `exp`. Offline verification
    /// (no network, CI-safe). If `None` (default), JWT auth is disabled and
    /// only `api_key`/`alt_api_key` are accepted.
    pub jwt_secret: Option<String>,
    /// If true, the server refuses to start unless an API key is configured.
    ///
    /// When set via `VANTADB_REQUIRE_AUTH` (or `--require-auth`), the server
    /// validates that `api_key` is set at startup and exits with an error if
    /// it is not. This prevents accidentally running in unauthenticated mode
    /// in production-like environments.
    pub require_auth: bool,
    /// Dev override for the refuse-to-start guard (FIND-07): when the server
    /// binds a non-loopback host without an API key it refuses to start unless
    /// this is set (via `--allow-insecure`). When set, the server logs a
    /// prominent WARNING and starts in unauthenticated mode.
    pub allow_insecure: bool,
    /// Maximum HTTP requests per minute per remote IP for the rate limiter.
    ///
    /// Configured via `VANTADB_RATE_LIMIT_RPM` (default: 600). Set to `0` to
    /// disable rate limiting entirely (useful for tests and embedded-local
    /// usage). When no API key is configured (dev mode) the burst size equals
    /// the full rpm so local web-console bursts are not throttled (REST-01).
    pub rate_limit_rpm: u32,
    /// IP addresses of trusted reverse proxies whose `X-Forwarded-For` header
    /// is honored when resolving the client IP for rate limiting and logging.
    ///
    /// When empty (default), the header is **ignored** and the direct TCP
    /// socket address (`ConnectInfo`) is authoritative — a client cannot
    /// spoof its recorded IP by setting `X-Forwarded-For` itself. Configured
    /// via `VANTADB_TRUSTED_PROXIES` (comma-separated, e.g.
    /// `127.0.0.1,::1,10.0.0.5`). Only set this when VantaDB is served behind
    /// a reverse proxy that overwrites the header.
    pub trusted_proxies: Vec<std::net::IpAddr>,
    /// Origins allowed to make cross-origin (CORS) requests to the HTTP server.
    ///
    /// Configured via `VANTADB_ALLOWED_ORIGINS` (comma-separated origins, e.g.
    /// `https://app.example.com,https://admin.example.com`). When empty (default),
    /// no CORS middleware is attached and the server sends **no**
    /// `Access-Control-Allow-Origin` header — browsers block cross-origin web
    /// calls unless a reverse proxy handles CORS. Defaults off.
    pub allowed_origins: Vec<String>,
    /// Directory whose static files are served at `/dashboard` (Vanta Studio
    /// web console, WEB-03). When `None` (default), `/dashboard` responds
    /// 404 with a hint. Configured via `VANTADB_DASHBOARD_DIR` or the
    /// `vanta serve --dashboard-dir` flag.
    pub dashboard_dir: Option<std::path::PathBuf>,
    /// Batch size for batch ingestion operations (default: 1000).
    /// Configured via `VANTADB_BATCH_SIZE`.
    pub batch_size: Option<usize>,
    /// Opt-in group-commit batching for the async ingestion pipeline (WIRE-06).
    ///
    /// Configured via `VANTADB_INSERT_BATCH_ENABLED` (default `false`),
    /// `VANTADB_INSERT_BATCH_MAX_RECORDS` (default 32),
    /// `VANTADB_INSERT_BATCH_WAIT_MS` (default 1) and
    /// `VANTADB_INSERT_BATCH_QUEUE` (default 1024). See [`InsertBatchConfig`].
    pub insert_batch: InsertBatchConfig,
    /// Maximum number of historical versions retained per memory key (VS-CORE-07).
    ///
    /// Each `put` snapshots the new record under its version; when a key reaches
    /// this cap the oldest version is evicted (FIFO). `None` disables the cap
    /// (unbounded history per key). Default: `Some(32)`.
    pub version_history_limit: Option<usize>,
    /// Default TTL (ms) applied by `put`/`put_batch` when a record's
    /// `ttl_ms` is omitted (`None`), keyed by namespace (the "collection").
    ///
    /// Configured via `VANTADB_MEMORY_DEFAULT_TTL_MS` as comma-separated
    /// `namespace:ms` pairs (e.g. `notes:86400000,chat:3600000`). Only new
    /// writes inherit the default — existing records are never backfilled.
    /// Malformed entries are warned and skipped.
    pub memory_default_ttl_ms: BTreeMap<String, u64>,
    /// Default quarantine review deadline in days, applied when a record enters
    /// quarantine without an explicit deadline (ADR-046 §D5d, SCH-05). `0`
    /// disables the automatic deadline. Never promotes by itself (I1).
    /// Configured via `VANTADB_QUARANTINE_REVIEW_DEFAULT_DAYS` (default: 30).
    pub quarantine_review_default_days: u32,
    /// FIND-1066: per-namespace cap on quarantined records. When set, a write
    /// that would enter a NEW record into quarantine (admission auto-quarantine
    /// or explicit `quarantine_apply`) is rejected with `ResourceLimit` once
    /// the namespace queue is full — the explicit policy for a full queue is
    /// "reject, never silently drop content under review" (ADR-046 §D5).
    /// `None` (default) = unbounded (legacy behavior). Configured via
    /// `VANTADB_MAX_QUARANTINED_RECORDS` (`0` disables).
    pub max_quarantined_records: Option<usize>,
    /// Selective-abstention threshold (ADR-046 §D2, SCH-05): when set (finite,
    /// within `[0,1]`), search results below the threshold are dropped and an
    /// empty result set carries an explicit `abstained` signal instead of
    /// silently degrading. `None` (default) = OFF. Distinct from the
    /// per-request `min_confidence` filter (which never emits the signal).
    /// Configured via `VANTADB_CONFIDENCE_THRESHOLD`.
    ///
    /// SCH-07 (Task 32) propagation: the `abstained` signal travels on the SDK
    /// wire (`MemorySearchPage`), the single-namespace HTTP `SearchPageV2` and
    /// the MCP search envelope (`structuredContent`). The array-shaped binding
    /// APIs (Py/TS/Node/WASM) have no page to carry it — declared in
    /// `docs/api/BINDINGS_NAMESPACES.md`.
    pub confidence_threshold: Option<f32>,
    /// Interval in ms for the background TTL sweeper, which physically purges
    /// expired memory records (nodes + derived/text indexes) on the server:
    /// same purge as `DELETE /api/v2/maintenance/expired-records`, run
    /// periodically. `0` disables the sweeper. Default: 60000 (1 minute).
    /// Configured via `VANTADB_TTL_SWEEP_INTERVAL_MS`.
    pub ttl_sweep_interval_ms: u64,
    /// When true, enables background self-healing maintenance (vacuum during quiet windows).
    /// Default: `true`. Configured via `VANTADB_SELF_HEALING`.
    pub self_healing: bool,
    /// Minimum seconds of client inactivity before self-healing maintenance executes (default: 300s / 5 minutes).
    /// Configured via `VANTADB_SELF_HEALING_QUIET_SECS`.
    pub self_healing_quiet_secs: u64,
    /// Bulk import commit interval — number of records per batch commit (default: 10000).
    /// Configured via `VANTADB_BULK_COMMIT_INTERVAL`.
    pub bulk_commit_interval: Option<usize>,
    /// WAL buffer size in bytes (default: 65536 / 64KB).
    /// Configured via `VANTADB_WAL_BUFFER_SIZE`.
    pub wal_buffer_size: Option<usize>,
    /// Number of nodes before triggering implicit WAL flush (default: 10000).
    /// Configured via `VANTADB_FLUSH_THRESHOLD`.
    pub flush_threshold: Option<usize>,
    /// Path to the PEM-encoded TLS certificate file.
    ///
    /// Requires the `tls` feature. Configured via `VANTADB_TLS_CERT`.
    /// If `None` while the `tls` feature is active, the server falls back
    /// to plain HTTP and logs a warning.
    pub tls_cert_path: Option<String>,
    /// Path to the PEM-encoded TLS private key file.
    ///
    /// Requires the `tls` feature. Configured via `VANTADB_TLS_KEY`.
    pub tls_key_path: Option<String>,
    /// Log output format. Configured via `VANTADB_LOG_FORMAT` env var.
    /// Values: `compact` (default), `json`, `full`.
    /// Also respects legacy `VANTADB_LOG_JSON=1/true` for backward compat.
    pub log_format: LogFormat,
    /// Timeout for acquiring the insert spin-lock (default: 2000 ms).
    /// Configured via `VANTADB_INSERT_LOCK_TIMEOUT_MS`.
    pub insert_lock_timeout_ms: u64,
    /// Timeout for acquiring the process-level file lock (default: 1000 ms).
    /// Configured via `VANTADB_FILE_LOCK_TIMEOUT_MS`.
    pub file_lock_timeout_ms: u64,
    #[cfg(feature = "advanced-tokenizer")]
    /// Advanced tokenizer configuration for multilingual text processing.
    pub advanced_tokenizer_config: Option<AdvancedTokenizerConfig>,
    /// RBAC configuration mapping API tokens to roles.
    pub rbac_config: RbacConfig,
    /// Optional AES-256-GCM encryption key (hex-encoded 32-byte value).
    ///
    /// Requires the `encryption` feature. Configured via
    /// `VANTADB_ENCRYPTION_KEY` (or the file/command sources; see
    /// `docs/user/operations/CONFIGURATION.md`).
    ///
    /// With the feature and a key both active, the engine encrypts its four
    /// on-disk write paths (WAL, VantaFile segments, backend KV, HNSW image);
    /// the text index and the snapshots follow by transitivity. The mode is
    /// decided from the bytes on disk, and a **new** database created with a
    /// key is encrypted from the first byte.
    ///
    /// An **existing plaintext** database is never migrated in place: the key
    /// is ignored with a warning (export + import into a new database instead).
    /// See `SECURITY.md` for the declared limits.
    pub encryption_key: Option<String>,
    /// Path to a file holding the hex-encoded master key.
    ///
    /// Second source of the fixed key-source precedence
    /// (environment → file → command, ADR-0057 D2). Configured via
    /// `VANTADB_ENCRYPTION_KEY_FILE`. On Unix the file must be a regular
    /// file (never a symlink) with `0600`-equivalent permissions; on Windows
    /// the check is limited to "regular file, non-empty".
    pub encryption_key_file: Option<std::path::PathBuf>,
    /// Command whose stdout is the hex-encoded master key (KMS shim).
    ///
    /// Last source of the fixed key-source precedence
    /// (environment → file → command, ADR-0057 D2). Configured via
    /// `VANTADB_ENCRYPTION_KEY_CMD`. The command runs **once at open**; its
    /// output is captured into a zeroizing buffer and is never logged.
    pub encryption_key_cmd: Option<String>,
    /// Number of WAL shards for reduced mutex contention (default: 4).
    /// Each shard has its own append lock; workloads hash node IDs across shards.
    /// Set to 0 to disable WAL, or 1 for single-file (legacy) behaviour.
    /// Configured via `VANTADB_WAL_SHARDS`.
    pub wal_shards: usize,
    /// If set, use brute-force flat scan instead of HNSW graph when the number
    /// of index nodes is at or below this threshold. Default: 10000.
    /// Set to 0 to disable (always use HNSW). Configured via `VANTADB_FLAT_THRESHOLD`.
    pub flat_threshold: Option<usize>,
    /// Base directory for export/import operations. When set, export and import
    /// paths are validated against this directory using canonical path resolution
    /// (including symlink protection). When `None`, only `..` traversal is checked.
    /// Configured via `VANTADB_EXPORT_BASE_DIR`.
    pub export_base_dir: Option<std::path::PathBuf>,
    /// Backup directory for live snapshots (checkpoints).
    /// Configured via `VANTADB_BACKUP_DIR` (legacy `VANTA_BACKUP_DIR` is deprecated).
    pub backup_dir: Option<std::path::PathBuf>,
    /// Optional path for the append-only JSONL audit log of business operations.
    ///
    /// When set, `Embedded` records every put/delete/export/import with an
    /// ISO 8601 timestamp, namespace, key, and outcome. Configured via
    /// `VANTADB_AUDIT_LOG_PATH`. Not hot-reloadable.
    pub audit_log_path: Option<std::path::PathBuf>,
    /// Maximum size of the audit JSONL before it rotates to `<path>.1`
    /// (SRV-01). Default 10 MiB. Configured via `VANTADB_AUDIT_MAX_BYTES`
    /// (accepts `KB`/`MB`/`GB` suffixes; a bare number is bytes).
    pub audit_max_bytes: u64,
    /// How many rotated audit files to keep (`.1`..`.N`); older files are
    /// deleted on rotation (SRV-01). Default 5. Configured via
    /// `VANTADB_AUDIT_MAX_FILES`.
    pub audit_max_files: u32,
    /// FIND-220: write an inspectable diagnostics snapshot to
    /// `<storage_path>/data/diagnostics.json` when the database opens, moving
    /// the previous one to `diagnostics.json.1`. Default `true`.
    ///
    /// Local file only — the snapshot is the allowlisted one from
    /// [`crate::metrics::dump_diagnostics`] (no payloads, no vectors, no
    /// metadata keys, no network). A failed write is logged and never blocks
    /// the open. Skipped for in-memory engines (no data dir) and for
    /// `read_only` opens.
    pub diagnostics_autowrite: bool,
    /// Configuration for the segment optimizer pipeline (vacuum / merge / reindex).
    ///
    /// Controls automatic tombstone reclamation, segment compaction, and
    /// index rebuild scheduling.
    pub segment_optimizer: SegmentOptimizerConfig,
    /// Whether to shred JSON metadata fields into a columnar representation during `put`.
    /// When disabled (default: false), `put` does not run JSON shredding on the write critical path.
    pub enable_json_shredding: bool,
    /// Deduplication policy for memory writes (default: `DedupPolicy::Off`).
    pub dedup_policy: crate::sdk::DedupPolicy,
    /// EGO-07: embed the payload on `put` when the caller supplied no `vector`
    /// (default: `false`). Requires the `embed-local` feature (local ONNX model,
    /// model files **not** shipped in any package — the `setup-embeddings`
    /// wizard fetches them) or `remote-inference`. With neither compiled in, a
    /// put that needs an embedding fails with an explicit error naming the
    /// feature instead of storing a vectorless record. Configured via
    /// `VANTADB_EMBED_ON_PUT`.
    pub embed_on_put: bool,
    /// Memory-governance admission policy (proof-of-write). See
    /// [`MemoryGovernanceCfg`].
    pub memory_governance: MemoryGovernanceCfg,
    /// Hot-reloadable config snapshot.
    ///
    /// When `cfg(feature = "hot-reload")` is enabled, a background watcher
    /// thread monitors the config file and atomically swaps this value.
    /// Read via [`Config::hot_reload()`].
    #[cfg(feature = "hot-reload")]
    pub hot_reload_config: Arc<RwLock<HotReloadConfig>>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("Config");
        s.field("storage_path", &self.storage_path)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("llm_url", &redact_url_userinfo(&self.llm_url))
            .field("llm_model", &self.llm_model)
            .field("llm_summarize_model", &self.llm_summarize_model)
            .field("local_model_path", &self.local_model_path)
            .field("openai_api_key", &redacted(&self.openai_api_key))
            .field("openai_model", &self.openai_model)
            .field("embedding_provider", &self.embedding_provider)
            .field("strict_embeddings", &self.strict_embeddings)
            .field("memory_limit", &self.memory_limit)
            .field("max_records_per_namespace", &self.max_records_per_namespace)
            .field("max_namespace_records", &self.max_namespace_records)
            .field("max_namespace_bytes", &self.max_namespace_bytes)
            .field("read_only", &self.read_only)
            .field("force_mmap", &self.force_mmap)
            .field("mmap_hnsw", &self.mmap_hnsw)
            .field("prefetch_mode", &self.prefetch_mode)
            .field("rss_threshold", &self.rss_threshold)
            .field("eviction_weight_hits", &self.eviction_weight_hits)
            .field(
                "eviction_weight_confidence",
                &self.eviction_weight_confidence,
            )
            .field(
                "eviction_weight_importance",
                &self.eviction_weight_importance,
            )
            .field("eviction_weight_recency", &self.eviction_weight_recency)
            .field("eviction_ratio", &self.eviction_ratio)
            .field("backend_kind", &self.backend_kind)
            .field("max_blocking_threads", &self.max_blocking_threads)
            .field("max_connections", &self.max_connections)
            .field("pool_acquire_timeout_ms", &self.pool_acquire_timeout_ms)
            .field(
                "circuit_breaker_failure_threshold",
                &self.circuit_breaker_failure_threshold,
            )
            .field(
                "circuit_breaker_open_timeout_secs",
                &self.circuit_breaker_open_timeout_secs,
            )
            .field("sync_mode", &self.sync_mode)
            .field("api_key", &redacted(&self.api_key))
            .field("alt_api_key", &redacted(&self.alt_api_key))
            .field("jwt_secret", &redacted(&self.jwt_secret))
            .field("require_auth", &self.require_auth)
            .field("allow_insecure", &self.allow_insecure)
            .field("rate_limit_rpm", &self.rate_limit_rpm)
            .field("trusted_proxies", &self.trusted_proxies)
            .field("allowed_origins", &self.allowed_origins)
            .field("dashboard_dir", &self.dashboard_dir)
            .field("batch_size", &self.batch_size)
            .field("insert_batch", &self.insert_batch)
            .field("version_history_limit", &self.version_history_limit)
            .field("memory_default_ttl_ms", &self.memory_default_ttl_ms)
            .field(
                "quarantine_review_default_days",
                &self.quarantine_review_default_days,
            )
            .field("max_quarantined_records", &self.max_quarantined_records)
            .field("confidence_threshold", &self.confidence_threshold)
            .field("ttl_sweep_interval_ms", &self.ttl_sweep_interval_ms)
            .field("self_healing", &self.self_healing)
            .field("self_healing_quiet_secs", &self.self_healing_quiet_secs)
            .field("bulk_commit_interval", &self.bulk_commit_interval)
            .field("wal_buffer_size", &self.wal_buffer_size)
            .field("flush_threshold", &self.flush_threshold)
            .field("tls_cert_path", &self.tls_cert_path)
            .field("tls_key_path", &self.tls_key_path)
            .field("log_format", &self.log_format)
            .field("insert_lock_timeout_ms", &self.insert_lock_timeout_ms)
            .field("file_lock_timeout_ms", &self.file_lock_timeout_ms);
        #[cfg(feature = "advanced-tokenizer")]
        s.field("advanced_tokenizer_config", &self.advanced_tokenizer_config);
        s.field("rbac_config", &self.rbac_config)
            .field("encryption_key", &redacted(&self.encryption_key))
            .field("encryption_key_file", &self.encryption_key_file)
            .field("encryption_key_cmd", &redacted(&self.encryption_key_cmd))
            .field("wal_shards", &self.wal_shards)
            .field("flat_threshold", &self.flat_threshold)
            .field("export_base_dir", &self.export_base_dir)
            .field("backup_dir", &self.backup_dir)
            .field("audit_log_path", &self.audit_log_path)
            .field("audit_max_bytes", &self.audit_max_bytes)
            .field("audit_max_files", &self.audit_max_files)
            .field("diagnostics_autowrite", &self.diagnostics_autowrite)
            .field("segment_optimizer", &self.segment_optimizer)
            .field("enable_json_shredding", &self.enable_json_shredding)
            .field("dedup_policy", &self.dedup_policy)
            .field("embed_on_put", &self.embed_on_put)
            .field("memory_governance", &self.memory_governance);
        #[cfg(feature = "hot-reload")]
        s.field("hot_reload_config", &self.hot_reload_config);
        s.finish()
    }
}

/// Parse a memory limit string into bytes.
///
/// Accepts an optional decimal suffix: `KB`, `MB`, `GB`, `TB` (case-insensitive),
/// plus their binary variants `KiB`, `MiB`, `GiB`, `TiB`. A bare number is
/// treated as bytes. Multipliers are 1024-based to match the codebase `MIB`
/// convention (1 MB = 1024 * 1024 bytes).
pub fn parse_memory_limit(s: &str) -> Result<u64, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty memory limit".to_string());
    }

    // Split off a 2-char suffix (KB/MB/GB/TB) if present, else a 3-char
    // binary suffix (KiB/MiB/GiB/TiB), else treat the whole string as bytes.
    let (num_part, suffix) = {
        let two = s.len().saturating_sub(2);
        let char_at = |i: usize| s.as_bytes().get(i).map(|b| *b as char);
        if matches!(
            char_at(two),
            Some('k')
                | Some('K')
                | Some('m')
                | Some('M')
                | Some('g')
                | Some('G')
                | Some('t')
                | Some('T')
        ) {
            (&s[..two], &s[two..])
        } else {
            let three = s.len().saturating_sub(3);
            if matches!(
                s[three..].to_ascii_lowercase().as_str(),
                "kib" | "mib" | "gib" | "tib"
            ) {
                (&s[..three], &s[three..])
            } else {
                (s, "")
            }
        }
    };

    let value: u64 = num_part.trim().parse().map_err(|_| {
        format!("invalid memory limit {s:?}: expected a number with optional KB/MB/GB suffix")
    })?;

    let multiplier: u64 = match suffix.to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1024 * 1024,
        "g" | "gb" | "gib" => 1024 * 1024 * 1024,
        "t" | "tb" | "tib" => 1024u64.pow(4),
        _ => {
            return Err(format!(
                "invalid memory limit {s:?}: unknown suffix {suffix:?} — expected KB, MB, GB (or KiB, MiB, GiB)"
            ))
        }
    };

    value
        .checked_mul(multiplier)
        .ok_or_else(|| format!("memory limit {s:?} overflows u64"))
}

/// Parse an environment variable with a fallback default.
fn parse_env_or<T: FromStr>(key: &str, default: T) -> T
where
    <T as FromStr>::Err: std::fmt::Debug,
{
    match env::var(key) {
        Ok(val) => match val.parse::<T>() {
            Ok(v) => v,
            Err(e) => {
                warn!(
                    "Invalid value for {}: \"{}\" ({:?}) — using default",
                    key, val, e
                );
                default
            }
        },
        Err(env::VarError::NotPresent) => default,
        Err(env::VarError::NotUnicode(_)) => {
            warn!("Non-Unicode value for {} — using default", key);
            default
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        // FIND-491: the whole body reads the process environment, so a test
        // that is reading this config must not run while another test has the
        // environment mutated. Test-only; a release build pays nothing.
        #[cfg(test)]
        let _env = crate::test_env::read_guard();
        let default_max_blocking = std::thread::available_parallelism()
            .map(|n| n.get() * 2)
            .unwrap_or(16);
        Self {
            storage_path: {
                let v =
                    env::var("VANTADB_STORAGE_PATH").unwrap_or_else(|_| "vantadb_data".to_string());
                debug!(val = %v, "VANTADB_STORAGE_PATH");
                v
            },
            host: {
                let v = env::var("VANTADB_HOST")
                    .or_else(|_| env::var("HOST"))
                    .unwrap_or_else(|_| "127.0.0.1".to_string());
                debug!(val = %v, "VANTADB_HOST");
                v
            },
            port: {
                let v = parse_env_or("VANTADB_PORT", 8080u16);
                debug!(val = v, "VANTADB_PORT");
                v
            },
            llm_url: {
                let v = env::var("VANTADB_LLM_URL")
                    .unwrap_or_else(|_| "http://localhost:11434".to_string());
                debug!(val = %v, "VANTADB_LLM_URL");
                v
            },
            llm_model: {
                let v = env::var("VANTADB_LLM_MODEL").unwrap_or_else(|_| "all-minilm".to_string());
                debug!(val = %v, "VANTADB_LLM_MODEL");
                v
            },
            llm_summarize_model: {
                let v = env::var("VANTADB_LLM_SUMMARIZE_MODEL")
                    .unwrap_or_else(|_| "llama3".to_string());
                debug!(val = %v, "VANTADB_LLM_SUMMARIZE_MODEL");
                v
            },
            local_model_path: {
                let v = env::var("VANTADB_LOCAL_MODEL")
                    .unwrap_or_else(|_| "embeddings/models/multilingual-e5-small/onnx".to_string());
                debug!(val = %v, "VANTADB_LOCAL_MODEL");
                v
            },
            openai_api_key: {
                let v = env::var("VANTADB_OPENAI_API_KEY").ok();
                if v.is_some() {
                    debug!("VANTADB_OPENAI_API_KEY is set (value not logged)");
                }
                v
            },
            openai_model: {
                let v = env::var("VANTADB_OPENAI_MODEL")
                    .unwrap_or_else(|_| "text-embedding-3-small".to_string());
                debug!(val = %v, "VANTADB_OPENAI_MODEL");
                v
            },
            embedding_provider: {
                let v =
                    env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
                debug!(val = %v, "VANTADB_EMBEDDING_PROVIDER");
                v
            },
            strict_embeddings: {
                let v = match env::var("VANTADB_STRICT_EMBEDDINGS") {
                    Ok(s) => !matches!(s.trim().to_lowercase().as_str(), "0" | "false" | "no"),
                    Err(_) => match env::var("VANTADB_ALLOW_DUMMY_EMBEDDINGS") {
                        Ok(s) => !matches!(s.trim().to_lowercase().as_str(), "1" | "true" | "yes"),
                        Err(_) => true,
                    },
                };
                debug!(val = v, "VANTADB_STRICT_EMBEDDINGS");
                v
            },
            memory_limit: {
                let v = match env::var("VANTADB_MEMORY_LIMIT") {
                    Ok(raw) => match parse_memory_limit(&raw) {
                        Ok(bytes) => Some(bytes),
                        Err(e) => {
                            warn!("Invalid VANTADB_MEMORY_LIMIT={:?} ({}) - ignoring", raw, e);
                            None
                        }
                    },
                    Err(env::VarError::NotPresent) => None,
                    Err(env::VarError::NotUnicode(_)) => {
                        warn!("Non-Unicode value for VANTADB_MEMORY_LIMIT - ignoring");
                        None
                    }
                };
                debug!(?v, "VANTADB_MEMORY_LIMIT");
                v
            },
            max_records_per_namespace: {
                // MEMG-04: 0 (default) = unlimited. Legacy-style env parse
                // (same shape as the other numeric knobs above).
                let v = parse_env_or("VANTADB_MAX_RECORDS_PER_NAMESPACE", 0u64);
                debug!(val = v, "VANTADB_MAX_RECORDS_PER_NAMESPACE");
                (v > 0).then_some(v)
            },
            max_namespace_records: {
                let v = parse_env_or("VANTADB_MAX_NAMESPACE_RECORDS", 0usize);
                debug!(val = v, "VANTADB_MAX_NAMESPACE_RECORDS");
                (v > 0).then_some(v)
            },
            max_namespace_bytes: {
                let v = parse_env_or("VANTADB_MAX_NAMESPACE_BYTES", 0u64);
                debug!(val = v, "VANTADB_MAX_NAMESPACE_BYTES");
                (v > 0).then_some(v)
            },
            read_only: false,
            force_mmap: false,
            mmap_hnsw: true,
            prefetch_mode: {
                let raw = env::var("VANTADB_PREFETCH").ok();
                let mode = raw.as_deref().map(PrefetchMode::from_env_value);
                let disable = env::var("VANTADB_DISABLE_PREFETCH")
                    .ok()
                    .map(|v| v == "1" || v == "true");
                let v = match (mode, disable) {
                    (Some(m), _) => {
                        if let Some(ref val) = raw {
                            let trimmed = val.trim().to_lowercase();
                            let known = [
                                "auto", "disabled", "off", "0", "false", "enabled", "on", "1",
                                "true",
                            ];
                            if m == PrefetchMode::Auto && !known.contains(&trimmed.as_str()) {
                                warn!(
                                    "Unrecognized VANTADB_PREFETCH=\"{}\" — expected \"enabled\", \"disabled\", or \"auto\". Using default: Disabled",
                                    val
                                );
                            }
                        }
                        m
                    }
                    (_, Some(true)) => PrefetchMode::Disabled,
                    _ => PrefetchMode::Disabled,
                };
                debug!(?v, "VANTADB_PREFETCH");
                v
            },
            rss_threshold: DEFAULT_RSS_THRESHOLD,
            eviction_weight_hits: 1.0,
            eviction_weight_confidence: 2.0,
            eviction_weight_importance: 3.0,
            eviction_weight_recency: 1.0,
            eviction_ratio: 0.20,
            backend_kind: {
                // C2S2 (OCP): name mapping lives on `BackendKind::from_name`
                // (shared with the registry); same warn + default as before.
                // F3C C7 (breaking): legacy backend var -> VANTADB_BACKEND, sin shims (Q3=A).
                let v = match env::var("VANTADB_BACKEND").ok().as_deref() {
                    None => BackendKind::Fjall,
                    Some(name) => match BackendKind::from_name(name) {
                        Some(kind) => kind,
                        None => {
                            warn!(
                                "Unrecognized VANTADB_BACKEND=\"{}\" — expected \"rocksdb\" or \"memory\". Using default: Fjall",
                                name
                            );
                            BackendKind::Fjall
                        }
                    },
                };
                debug!(?v, "VANTADB_BACKEND");
                v
            },
            max_blocking_threads: {
                let v = parse_env_or("VANTADB_MAX_BLOCKING_THREADS", default_max_blocking);
                debug!(val = v, "VANTADB_MAX_BLOCKING_THREADS");
                v
            },
            max_connections: {
                let v = parse_env_or("VANTADB_MAX_CONNECTIONS", default_max_blocking * 2);
                debug!(val = v, "VANTADB_MAX_CONNECTIONS");
                v
            },
            pool_acquire_timeout_ms: {
                let v = parse_env_or("VANTADB_POOL_ACQUIRE_TIMEOUT_MS", 5000u64);
                debug!(val = v, "VANTADB_POOL_ACQUIRE_TIMEOUT_MS");
                v
            },
            circuit_breaker_failure_threshold: {
                let v = parse_env_or("VANTADB_CIRCUIT_BREAKER_FAILURE_THRESHOLD", 5u32);
                debug!(val = v, "VANTADB_CIRCUIT_BREAKER_FAILURE_THRESHOLD");
                v
            },
            circuit_breaker_open_timeout_secs: {
                let v = parse_env_or("VANTADB_CIRCUIT_BREAKER_OPEN_TIMEOUT_SECS", 30u64);
                debug!(val = v, "VANTADB_CIRCUIT_BREAKER_OPEN_TIMEOUT_SECS");
                v
            },
            sync_mode: SyncMode::default(),
            insert_lock_timeout_ms: {
                let v = parse_env_or("VANTADB_INSERT_LOCK_TIMEOUT_MS", 5000u64);
                debug!(val = v, "VANTADB_INSERT_LOCK_TIMEOUT_MS");
                v
            },
            file_lock_timeout_ms: {
                let v = parse_env_or("VANTADB_FILE_LOCK_TIMEOUT_MS", 1000u64);
                debug!(val = v, "VANTADB_FILE_LOCK_TIMEOUT_MS");
                v
            },
            api_key: {
                let v = env::var("VANTADB_API_KEY").ok();
                debug!(present = v.is_some(), "VANTADB_API_KEY");
                v
            },
            alt_api_key: {
                let v = env::var("VANTADB_ALT_API_KEY").ok();
                debug!(present = v.is_some(), "VANTADB_ALT_API_KEY");
                v
            },
            jwt_secret: {
                let v = env::var("VANTADB_JWT_SECRET").ok();
                debug!(present = v.is_some(), "VANTADB_JWT_SECRET");
                v
            },
            require_auth: {
                let v = parse_env_or("VANTADB_REQUIRE_AUTH", false);
                debug!(val = v, "VANTADB_REQUIRE_AUTH");
                v
            },
            allow_insecure: false,
            rate_limit_rpm: {
                let v = parse_env_or("VANTADB_RATE_LIMIT_RPM", 600u32);
                debug!(val = v, "VANTADB_RATE_LIMIT_RPM");
                v
            },
            trusted_proxies: {
                let raw = env::var("VANTADB_TRUSTED_PROXIES").unwrap_or_default();
                let mut proxies = Vec::new();
                for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    match part.parse::<std::net::IpAddr>() {
                        Ok(ip) => proxies.push(ip),
                        Err(e) => warn!(
                            "Invalid VANTADB_TRUSTED_PROXIES entry {:?} — ignoring: {e}",
                            part
                        ),
                    }
                }
                if !raw.trim().is_empty() {
                    debug!(count = proxies.len(), "VANTADB_TRUSTED_PROXIES");
                }
                proxies
            },
            allowed_origins: {
                let raw = env::var("VANTADB_ALLOWED_ORIGINS").unwrap_or_default();
                let origins: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                if !raw.trim().is_empty() {
                    debug!(count = origins.len(), "VANTADB_ALLOWED_ORIGINS");
                }
                origins
            },
            batch_size: {
                let v = parse_env_or::<u32>("VANTADB_BATCH_SIZE", 0)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_BATCH_SIZE");
                v
            },
            insert_batch: {
                let d = InsertBatchConfig::default();
                let v = InsertBatchConfig {
                    enabled: parse_env_or(
                        "VANTADB_GROUP_COMMIT_ENABLED",
                        parse_env_or("VANTADB_INSERT_BATCH_ENABLED", d.enabled),
                    ),
                    max_batch_records: parse_env_or(
                        "VANTADB_GROUP_COMMIT_MAX_BATCH_SIZE",
                        parse_env_or("VANTADB_INSERT_BATCH_MAX_RECORDS", d.max_batch_records),
                    ),
                    max_wait_ms: parse_env_or(
                        "VANTADB_GROUP_COMMIT_WINDOW_MS",
                        parse_env_or("VANTADB_INSERT_BATCH_WAIT_MS", d.max_wait_ms),
                    ),
                    max_queued_records: parse_env_or(
                        "VANTADB_INSERT_BATCH_QUEUE",
                        d.max_queued_records,
                    ),
                }
                .sanitized();
                debug!(?v, "VANTADB_INSERT_BATCH_* / VANTADB_GROUP_COMMIT_*");
                v
            },
            version_history_limit: {
                // `VANTADB_VERSION_HISTORY_LIMIT=0` disables the cap entirely.
                let v = parse_env_or::<u32>("VANTADB_VERSION_HISTORY_LIMIT", 32)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_VERSION_HISTORY_LIMIT");
                v
            },
            memory_default_ttl_ms: {
                // Comma-separated `namespace:ms` pairs; malformed entries are
                // skipped with a warning (config is a trust boundary).
                let raw = env::var("VANTADB_MEMORY_DEFAULT_TTL_MS").unwrap_or_default();
                let mut map = BTreeMap::new();
                for pair in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    match pair.split_once(':') {
                        Some((ns, ms)) if !ns.trim().is_empty() => match ms.trim().parse::<u64>() {
                            Ok(ttl) => {
                                map.insert(ns.trim().to_string(), ttl);
                            }
                            Err(e) => warn!(
                                "Invalid VANTADB_MEMORY_DEFAULT_TTL_MS entry {pair:?} ({e}) — skipping"
                            ),
                        },
                        _ => warn!(
                            "Invalid VANTADB_MEMORY_DEFAULT_TTL_MS entry {pair:?} — expected `namespace:ms`; skipping"
                        ),
                    }
                }
                debug!(count = map.len(), "VANTADB_MEMORY_DEFAULT_TTL_MS");
                map
            },
            quarantine_review_default_days: {
                let v = parse_env_or("VANTADB_QUARANTINE_REVIEW_DEFAULT_DAYS", 30u32);
                debug!(val = v, "VANTADB_QUARANTINE_REVIEW_DEFAULT_DAYS");
                v
            },
            max_quarantined_records: {
                // `VANTADB_MAX_QUARANTINED_RECORDS=0` disables the cap entirely.
                let v = parse_env_or::<u32>("VANTADB_MAX_QUARANTINED_RECORDS", 0)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_MAX_QUARANTINED_RECORDS");
                v
            },
            confidence_threshold: {
                let raw = env::var("VANTADB_CONFIDENCE_THRESHOLD").ok();
                let v = raw.as_deref().and_then(|s| match s.trim().parse::<f32>() {
                    Ok(t) if t.is_finite() && (0.0..=1.0).contains(&t) => Some(t),
                    Ok(t) => {
                        warn!(
                            "Invalid VANTADB_CONFIDENCE_THRESHOLD={t} — expected a value in [0,1]; ignoring"
                        );
                        None
                    }
                    Err(e) => {
                        warn!(
                            "Invalid VANTADB_CONFIDENCE_THRESHOLD={s:?} ({e}) — ignoring"
                        );
                        None
                    }
                });
                debug!(?v, "VANTADB_CONFIDENCE_THRESHOLD");
                v
            },
            ttl_sweep_interval_ms: {
                let v = parse_env_or("VANTADB_TTL_SWEEP_INTERVAL_MS", 60_000u64);
                debug!(val = v, "VANTADB_TTL_SWEEP_INTERVAL_MS");
                v
            },
            self_healing: {
                let v = parse_env_or("VANTADB_SELF_HEALING", true);
                debug!(val = v, "VANTADB_SELF_HEALING");
                v
            },
            self_healing_quiet_secs: {
                let v = parse_env_or("VANTADB_SELF_HEALING_QUIET_SECS", 300u64);
                debug!(val = v, "VANTADB_SELF_HEALING_QUIET_SECS");
                v
            },
            bulk_commit_interval: {
                let v = parse_env_or::<u32>("VANTADB_BULK_COMMIT_INTERVAL", 0)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_BULK_COMMIT_INTERVAL");
                v
            },
            wal_buffer_size: {
                let v = parse_env_or::<u32>("VANTADB_WAL_BUFFER_SIZE", 0)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_WAL_BUFFER_SIZE");
                v
            },
            flush_threshold: {
                let v = parse_env_or::<u32>("VANTADB_FLUSH_THRESHOLD", 0)
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0);
                debug!(val = ?v, "VANTADB_FLUSH_THRESHOLD");
                v
            },
            tls_cert_path: {
                let v = env::var("VANTADB_TLS_CERT").ok();
                debug!(present = v.is_some(), "VANTADB_TLS_CERT");
                v
            },
            tls_key_path: {
                let v = env::var("VANTADB_TLS_KEY").ok();
                debug!(present = v.is_some(), "VANTADB_TLS_KEY");
                v
            },
            log_format: {
                let v = {
                    let legacy = env::var("VANTADB_LOG_JSON")
                        .map(|v| v == "1" || v == "true")
                        .unwrap_or(false);
                    if legacy {
                        LogFormat::Json
                    } else {
                        match env::var("VANTADB_LOG_FORMAT") {
                            Ok(raw) => {
                                let trimmed = raw.trim().to_lowercase();
                                let parsed = LogFormat::from_env_value(&raw);
                                if parsed == LogFormat::Compact && trimmed != "compact" {
                                    warn!(
                                        "Unrecognized VANTADB_LOG_FORMAT=\"{}\" — expected \"compact\", \"json\", or \"full\". Using default: Compact",
                                        raw
                                    );
                                }
                                parsed
                            }
                            Err(_) => LogFormat::Compact,
                        }
                    }
                };
                debug!(?v, "VANTADB_LOG_FORMAT");
                v
            },
            #[cfg(feature = "advanced-tokenizer")]
            advanced_tokenizer_config: None,
            encryption_key: {
                let v = env::var("VANTADB_ENCRYPTION_KEY").ok();
                if v.is_some() {
                    debug!("VANTADB_ENCRYPTION_KEY is set (value not logged)");
                }
                v
            },
            encryption_key_file: {
                let v = env::var("VANTADB_ENCRYPTION_KEY_FILE")
                    .ok()
                    .map(std::path::PathBuf::from);
                if v.is_some() {
                    debug!("VANTADB_ENCRYPTION_KEY_FILE is set (path not logged)");
                }
                v
            },
            encryption_key_cmd: {
                let v = env::var("VANTADB_ENCRYPTION_KEY_CMD").ok();
                if v.is_some() {
                    debug!("VANTADB_ENCRYPTION_KEY_CMD is set (command not logged)");
                }
                v
            },
            wal_shards: parse_env_or("VANTADB_WAL_SHARDS", 4usize),
            flat_threshold: {
                let v = parse_env_or::<u32>("VANTADB_FLAT_THRESHOLD", 10000);
                if v == 0 {
                    None
                } else {
                    Some(v as usize)
                }
            },
            export_base_dir: {
                env::var("VANTADB_EXPORT_BASE_DIR")
                    .ok()
                    .map(std::path::PathBuf::from)
            },
            backup_dir: {
                env::var("VANTADB_BACKUP_DIR")
                    .ok()
                    .map(std::path::PathBuf::from)
            },
            audit_log_path: {
                let v = env::var("VANTADB_AUDIT_LOG_PATH")
                    .ok()
                    .map(std::path::PathBuf::from);
                debug!(?v, "VANTADB_AUDIT_LOG_PATH");
                v
            },
            audit_max_bytes: {
                let v = env::var("VANTADB_AUDIT_MAX_BYTES")
                    .ok()
                    .and_then(|s| parse_memory_limit(&s).ok())
                    .unwrap_or(10 * 1024 * 1024);
                debug!(?v, "VANTADB_AUDIT_MAX_BYTES");
                v
            },
            audit_max_files: {
                let v = parse_env_or("VANTADB_AUDIT_MAX_FILES", 5u32);
                debug!(?v, "VANTADB_AUDIT_MAX_FILES");
                v
            },
            // FIND-220: no env knob on purpose — the owner's contract is a
            // `Config` field (callers and the CLI set it); an env var would be
            // a second, undocumented switch for a local file.
            diagnostics_autowrite: true,
            dashboard_dir: {
                let v = env::var("VANTADB_DASHBOARD_DIR")
                    .ok()
                    .map(std::path::PathBuf::from);
                debug!(?v, "VANTADB_DASHBOARD_DIR");
                v
            },
            rbac_config: rbac_config_from_path(env::var("VANTADB_RBAC_FILE").ok().as_deref()),
            segment_optimizer: SegmentOptimizerConfig::default(),
            enable_json_shredding: {
                match env::var("VANTADB_ENABLE_JSON_SHREDDING") {
                    Ok(s) => matches!(s.trim().to_lowercase().as_str(), "1" | "true" | "yes"),
                    Err(_) => false,
                }
            },
            dedup_policy: {
                match env::var("VANTADB_DEDUP_POLICY").as_deref() {
                    Ok("exact") => crate::sdk::DedupPolicy::Exact,
                    Ok("semantic") => crate::sdk::DedupPolicy::Semantic,
                    _ => crate::sdk::DedupPolicy::Off,
                }
            },
            embed_on_put: {
                match env::var("VANTADB_EMBED_ON_PUT") {
                    Ok(s) => {
                        let on = matches!(s.trim().to_lowercase().as_str(), "1" | "true" | "yes");
                        debug!(val = on, "VANTADB_EMBED_ON_PUT");
                        on
                    }
                    Err(_) => false,
                }
            },
            memory_governance: {
                let v = MemoryGovernanceCfg {
                    strict: match env::var("VANTADB_MEMORY_GOVERNANCE_STRICT") {
                        Ok(s) => !matches!(s.trim().to_lowercase().as_str(), "0" | "false" | "no"),
                        Err(_) => true,
                    },
                    audit: env::var("VANTADB_MEMORY_GOVERNANCE_AUDIT")
                        .ok()
                        .map(|s| MemoryGovernanceAudit::from_env_value(&s))
                        .unwrap_or(MemoryGovernanceAudit::Required),
                    instruction_origins: env::var("VANTADB_MEMORY_GOVERNANCE_INSTRUCTION_ORIGINS")
                        .unwrap_or_default()
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect(),
                    max_payload_bytes: parse_env_or::<u32>(
                        "VANTADB_MEMORY_GOVERNANCE_MAX_PAYLOAD_BYTES",
                        0,
                    )
                    .try_into()
                    .ok()
                    .filter(|&n: &usize| n > 0),
                    denied_namespaces: env::var("VANTADB_MEMORY_GOVERNANCE_DENIED_NAMESPACES")
                        .unwrap_or_default()
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect(),
                };
                debug!(?v, "VANTADB_MEMORY_GOVERNANCE_*");
                v
            },
            #[cfg(feature = "hot-reload")]
            hot_reload_config: Arc::new(RwLock::new(HotReloadConfig::default())),
        }
    }
}

impl Config {
    /// Create a lightweight in-memory configuration (`BackendKind::InMemory` and `storage_path = ":memory:"`).
    pub fn in_memory() -> Self {
        Self {
            storage_path: ":memory:".to_string(),
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        }
    }

    /// Sets whether JSON shredding is enabled on `put` operations.
    pub fn with_json_shredding(mut self, enabled: bool) -> Self {
        self.enable_json_shredding = enabled;
        self
    }

    /// EGO-07: embed the payload on `put` when the caller supplied no `vector`.
    pub fn with_embed_on_put(mut self, enabled: bool) -> Self {
        self.embed_on_put = enabled;
        self
    }
    /// Creates a configuration from environment variables.
    pub fn from_env() -> Self {
        Self::default()
    }

    /// Overrides the storage path.
    pub fn with_storage_path(mut self, path: String) -> Self {
        self.storage_path = path;
        self
    }

    /// Overrides the memory limit.
    pub fn with_memory_limit(mut self, limit: u64) -> Self {
        self.memory_limit = Some(limit);
        self
    }

    /// Sets the per-namespace record quota (MEMG-04). `0` = unlimited.
    pub fn with_max_records_per_namespace(mut self, limit: u64) -> Self {
        self.max_records_per_namespace = (limit > 0).then_some(limit);
        self
    }

    /// Sets the hard limit on records per namespace (TEC-14b). `0` = unlimited (`None`).
    pub fn with_max_namespace_records(mut self, limit: usize) -> Self {
        self.max_namespace_records = (limit > 0).then_some(limit);
        self
    }

    /// Sets the hard limit on storage bytes per namespace (TEC-14b). `0` = unlimited (`None`).
    pub fn with_max_namespace_bytes(mut self, limit: u64) -> Self {
        self.max_namespace_bytes = (limit > 0).then_some(limit);
        self
    }

    /// Sets the engine to read-only mode.
    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Forces the use of MMap for the vector index.
    pub fn with_force_mmap(mut self, force: bool) -> Self {
        self.force_mmap = force;
        self
    }

    /// Sets whether to use memory-mapped HNSW index storage.
    pub fn with_mmap_hnsw(mut self, val: bool) -> Self {
        self.mmap_hnsw = val;
        self
    }

    /// Sets the RSS threshold that triggers backpressure (0.0–1.0).
    /// Set to 0.0 to disable.
    pub fn with_rss_threshold(mut self, threshold: f64) -> Self {
        self.rss_threshold = threshold.clamp(0.0, 1.0);
        self
    }

    /// Sets eviction scoring weights.
    pub fn with_eviction_weights(
        mut self,
        hits: f64,
        confidence: f64,
        importance: f64,
        recency: f64,
    ) -> Self {
        self.eviction_weight_hits = hits;
        self.eviction_weight_confidence = confidence;
        self.eviction_weight_importance = importance;
        self.eviction_weight_recency = recency;
        self
    }

    /// Sets the fraction of hot nodes to evict when memory pressure triggers.
    pub fn with_eviction_ratio(mut self, ratio: f64) -> Self {
        self.eviction_ratio = ratio.clamp(0.0, 1.0);
        self
    }

    /// Returns the eviction weights as a struct.
    pub fn eviction_weights(&self) -> crate::node::EvictionWeights {
        crate::node::EvictionWeights {
            hits: self.eviction_weight_hits,
            confidence: self.eviction_weight_confidence,
            importance: self.eviction_weight_importance,
            recency: self.eviction_weight_recency,
        }
    }

    /// Selects the KV backend.
    pub fn with_backend(mut self, kind: BackendKind) -> Self {
        self.backend_kind = kind;
        self
    }

    /// Sets the maximum number of blocking threads.
    pub fn with_max_blocking_threads(mut self, max: usize) -> Self {
        self.max_blocking_threads = max;
        self
    }

    /// Sets the sync mode.
    pub fn with_sync_mode(mut self, sync_mode: SyncMode) -> Self {
        self.sync_mode = sync_mode;
        self
    }

    /// Sets the API key for Bearer token authentication.
    ///
    /// When `None`, the server runs in unauthenticated mode.
    pub fn with_api_key(mut self, key: Option<String>) -> Self {
        self.api_key = key;
        self
    }

    /// Sets the alternative API key for zero-downtime rotation (SRV-04).
    ///
    /// Both `api_key` and `alt_api_key` are accepted simultaneously when set.
    /// Use for rolling key rotation without downtime.
    pub fn with_alt_api_key(mut self, key: Option<String>) -> Self {
        self.alt_api_key = key;
        self
    }

    /// Sets the HS256 secret for JWT Bearer authentication (SRV-06).
    ///
    /// When `Some`, the server accepts HS256 JWTs verified offline against
    /// this secret. When `None` (default), JWT auth is disabled.
    pub fn with_jwt_secret(mut self, secret: Option<String>) -> Self {
        self.jwt_secret = secret;
        self
    }

    /// Enable forced authentication mode.
    ///
    /// When `true`, the server refuses to start unless `api_key` is configured.
    pub fn with_require_auth(mut self, enabled: bool) -> Self {
        self.require_auth = enabled;
        self
    }

    /// Sets the rate limit in requests per minute per IP.
    ///
    /// Use `0` to disable rate limiting.
    pub fn with_rate_limit_rpm(mut self, rpm: u32) -> Self {
        self.rate_limit_rpm = rpm;
        self
    }

    /// Sets the reverse-proxy IPs whose `X-Forwarded-For` header is trusted.
    ///
    /// Only requests arriving from one of these peers will have their client IP
    /// (used for rate limiting and logging) resolved from `X-Forwarded-For`.
    /// Leave empty to ignore the header entirely.
    pub fn with_trusted_proxies(mut self, proxies: Vec<std::net::IpAddr>) -> Self {
        self.trusted_proxies = proxies;
        self
    }

    /// Sets the origins allowed to make cross-origin (CORS) requests to the
    /// HTTP server. Empty = no CORS middleware (server sends no CORS headers).
    pub fn with_allowed_origins(mut self, origins: Vec<String>) -> Self {
        self.allowed_origins = origins;
        self
    }

    /// Sets the batch size for batch ingestion operations.
    pub fn with_batch_size(mut self, size: usize) -> Self {
        self.batch_size = Some(size);
        self
    }

    /// Sets opt-in group-commit batching for the async ingestion pipeline.
    ///
    /// Zero-valued bounds degrade to defaults (see [`InsertBatchConfig`]).
    pub fn with_insert_batching(mut self, config: InsertBatchConfig) -> Self {
        self.insert_batch = config.sanitized();
        self
    }

    /// Sets group-commit configuration (alias for with_insert_batching).
    pub fn with_group_commit(self, config: GroupCommitConfig) -> Self {
        self.with_insert_batching(config)
    }

    /// Sets the bulk import commit interval (records per batch).
    pub fn with_bulk_commit_interval(mut self, interval: usize) -> Self {
        self.bulk_commit_interval = Some(interval);
        self
    }

    /// Sets the WAL buffer size in bytes.
    pub fn with_wal_buffer_size(mut self, size: usize) -> Self {
        self.wal_buffer_size = Some(size);
        self
    }

    /// Sets the number of nodes before triggering an implicit WAL flush.
    pub fn with_flush_threshold(mut self, threshold: usize) -> Self {
        self.flush_threshold = Some(threshold);
        self
    }

    /// Sets the TLS certificate and key paths for HTTPS.
    ///
    /// Requires the `tls` feature to have any effect.
    pub fn with_tls(mut self, cert_path: String, key_path: String) -> Self {
        self.tls_cert_path = Some(cert_path);
        self.tls_key_path = Some(key_path);
        self
    }

    /// Sets the local ONNX model path for `embed-local`.
    pub fn with_local_model_path(mut self, path: String) -> Self {
        self.local_model_path = path;
        self
    }

    /// Sets the advanced tokenizer configuration for multilingual text processing.
    ///
    /// Requires the `advanced-tokenizer` feature to have any effect.
    #[cfg(feature = "advanced-tokenizer")]
    pub fn with_advanced_tokenizer_config(
        mut self,
        config: Option<AdvancedTokenizerConfig>,
    ) -> Self {
        self.advanced_tokenizer_config = config;
        self
    }

    /// Sets the log output format.
    pub fn with_log_format(mut self, format: LogFormat) -> Self {
        self.log_format = format;
        self
    }

    /// Sets the encryption key for at-rest AES-256-GCM encryption.
    ///
    /// The key should be a hex-encoded 32-byte (64 hex char) value.
    /// Requires the `encryption` feature. With it and a key both active, the
    /// engine encrypts its four on-disk write paths (WAL, VantaFile segments,
    /// backend KV, HNSW image). An existing plaintext database is **not**
    /// migrated in place: the key is ignored with a warning. See
    /// `SECURITY.md` for the declared limits.
    pub fn with_encryption(mut self, key: String) -> Self {
        self.encryption_key = Some(key);
        self
    }

    /// Sets the path of the file holding the hex master key.
    ///
    /// Second source of the fixed key-source precedence
    /// (environment → file → command, ADR-0057 D2). On Unix the file must
    /// have `0600`-equivalent permissions and must not be a symlink.
    pub fn with_encryption_key_file(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.encryption_key_file = Some(path.into());
        self
    }

    /// Sets the command whose stdout is the hex master key (KMS shim).
    ///
    /// Last source of the fixed key-source precedence
    /// (environment → file → command, ADR-0057 D2). The command runs once at
    /// open; its output is never logged.
    pub fn with_encryption_key_cmd(mut self, cmd: impl Into<String>) -> Self {
        self.encryption_key_cmd = Some(cmd.into());
        self
    }

    /// Sets the RBAC configuration for token-to-role mapping.
    pub fn with_rbac_config(mut self, config: RbacConfig) -> Self {
        self.rbac_config = config;
        self
    }

    /// Sets the prefetch mode for mmap vector pages during HNSW search.
    pub fn with_prefetch_mode(mut self, mode: PrefetchMode) -> Self {
        self.prefetch_mode = mode;
        self
    }

    /// Sets the number of WAL shards for reduced mutex contention.
    pub fn with_wal_shards(mut self, shards: usize) -> Self {
        self.wal_shards = shards;
        self
    }

    /// Sets the flat index threshold for brute-force search.
    /// Set to `None` or `Some(0)` to always use HNSW.
    pub fn with_flat_threshold(mut self, threshold: Option<usize>) -> Self {
        self.flat_threshold = threshold.filter(|&v| v > 0);
        self
    }

    /// Enables the append-only JSONL audit log of business operations.
    pub fn with_audit_log_path(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.audit_log_path = Some(path.into());
        self
    }

    /// Sets the maximum audit log size (bytes) before it rotates to `.1`.
    pub fn with_audit_max_bytes(mut self, bytes: u64) -> Self {
        self.audit_max_bytes = bytes;
        self
    }

    /// Sets how many rotated audit files to keep (older files are deleted).
    pub fn with_audit_max_files(mut self, files: u32) -> Self {
        self.audit_max_files = files;
        self
    }

    /// Returns a reference to the hot-reloadable config snapshot.
    #[cfg(feature = "hot-reload")]
    pub fn hot_reload(&self) -> Arc<RwLock<HotReloadConfig>> {
        Arc::clone(&self.hot_reload_config)
    }

    /// Spawn a background watcher thread that monitors `path` for file changes
    /// and atomically applies reloaded fields to `config`.
    ///
    /// Only safe-to-reload fields (see [`HotReloadConfig`]) are applied.
    /// Changes to storage paths, backend, TLS, or API keys are ignored.
    ///
    /// The watcher thread exits when the returned
    /// [`mpsc::Sender`](std::sync::mpsc::Sender) is dropped (it closes the
    /// channel the thread is blocked on).
    #[cfg(feature = "hot-reload")]
    pub fn watch_config<C: Fn() + Send + 'static>(
        config: Arc<RwLock<Self>>,
        path: impl Into<std::path::PathBuf> + Send + 'static,
        on_reload: C,
    ) -> std::io::Result<std::sync::mpsc::Sender<()>> {
        use notify::event::ModifyKind;
        use notify::{Config, Event, EventKind, RecommendedWatcher, Watcher};
        use std::sync::mpsc;

        let path = path.into();
        let path_for_watch = path.clone();
        let (tx, rx) = mpsc::channel::<()>();

        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<Event>| {
                if let Ok(event) = res {
                    if matches!(event.kind, EventKind::Modify(ModifyKind::Data(_))) {
                        let source_path = event.paths.first().cloned();
                        if let Some(source) = source_path {
                            if source == path_for_watch {
                                // Re-read config from the file
                                let content = match std::fs::read_to_string(&source) {
                                    Ok(c) => c,
                                    Err(e) => {
                                        warn!("hot-reload: failed to read config: {e}");
                                        return;
                                    }
                                };
                                // Limit input to 1MB to prevent OOM via deeply nested JSON
                                if content.len() > 1024 * 1024 {
                                    warn!("hot-reload: config file exceeds 1MB, ignoring");
                                    return;
                                }
                                let parsed: serde_json::Value = match serde_json::from_str(&content)
                                {
                                    Ok(v) => v,
                                    Err(e) => {
                                        warn!("hot-reload: failed to parse config: {e}");
                                        return;
                                    }
                                };
                                match apply_hot_reload_from_value(&config, &parsed) {
                                    Ok(changed) => {
                                        if changed {
                                            on_reload();
                                        }
                                    }
                                    Err(e) => {
                                        warn!("hot-reload: failed to apply config: {e}");
                                    }
                                }
                            }
                        }
                    }
                }
            },
            Config::default(),
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        watcher
            .watch(
                path.parent().unwrap_or(std::path::Path::new(".")),
                notify::RecursiveMode::NonRecursive,
            )
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        std::thread::spawn(move || {
            // block until shutdown signal then drop watcher
            let _ = rx.recv();
            drop(watcher);
            debug!("hot-reload: watcher shut down");
        });

        Ok(tx)
    }
}

/// Parse a `serde_json::Value` / `toml::Value` and apply hot-reloadable fields.
#[cfg(feature = "hot-reload")]
fn apply_hot_reload_from_value(
    config: &Arc<RwLock<Config>>,
    value: &serde_json::Value,
) -> Result<bool, String> {
    use serde_json::Value;

    let mut hot = HotReloadConfig::default();

    macro_rules! set_str_enum {
        ($field:expr, $key:literal, $parser:path) => {
            if let Some(v) = value.get($key).and_then(|v| v.as_str()) {
                let parsed = $parser(v);
                if parsed != $field {
                    $field = parsed;
                }
            }
        };
    }

    macro_rules! set_u32 {
        ($field:expr, $key:literal) => {
            if let Some(v) = value.get($key).and_then(|v| v.as_u64()) {
                let parsed = v as u32;
                if parsed != $field {
                    $field = parsed;
                }
            }
        };
    }

    macro_rules! set_u64 {
        ($field:expr, $key:literal) => {
            if let Some(v) = value.get($key).and_then(|v| v.as_u64()) {
                if v != $field {
                    $field = v;
                }
            }
        };
    }

    macro_rules! set_opt_usize {
        ($field:expr, $key:literal) => {
            if let Some(v) = value.get($key) {
                let parsed = match v {
                    Value::Null => None,
                    Value::Number(n) => n.as_u64().map(|n| n as usize),
                    _ => None,
                };
                if parsed != $field {
                    $field = parsed;
                }
            }
        };
    }

    set_str_enum!(
        hot.prefetch_mode,
        "prefetch_mode",
        PrefetchMode::from_env_value
    );
    set_str_enum!(hot.log_format, "log_format", LogFormat::from_env_value);
    set_u32!(hot.rate_limit_rpm, "rate_limit_rpm");
    set_opt_usize!(hot.batch_size, "batch_size");
    set_opt_usize!(hot.wal_buffer_size, "wal_buffer_size");
    set_opt_usize!(hot.flush_threshold, "flush_threshold");
    set_u64!(hot.insert_lock_timeout_ms, "insert_lock_timeout_ms");

    // sync_mode is a string in config files
    if let Some(v) = value.get("sync_mode").and_then(|v| v.as_str()) {
        let parsed = match v.to_lowercase().as_str() {
            "always" => SyncMode::Always,
            "never" => SyncMode::Never,
            _ => SyncMode::Periodic,
        };
        if parsed != hot.sync_mode {
            hot.sync_mode = parsed;
        }
    }

    let mut guard = config.write().map_err(|e| e.to_string())?;
    let changed = hot.apply_to(&mut guard);
    if changed {
        debug!("hot-reload: applied config changes");
    }
    Ok(changed)
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    // ── LogFormat ──────────────────────────────────────────────

    #[test]
    fn test_config_namespace_quota_builders() {
        let cfg = Config::in_memory()
            .with_max_namespace_records(100)
            .with_max_namespace_bytes(50_000);
        assert_eq!(cfg.max_namespace_records, Some(100));
        assert_eq!(cfg.max_namespace_bytes, Some(50_000));

        let cfg_zero = cfg
            .with_max_namespace_records(0)
            .with_max_namespace_bytes(0);
        assert_eq!(cfg_zero.max_namespace_records, None);
        assert_eq!(cfg_zero.max_namespace_bytes, None);
    }

    #[test]
    fn test_log_format_default() {
        assert_eq!(LogFormat::default(), LogFormat::Compact);
    }

    #[test]
    fn test_log_format_from_env_value() {
        assert_eq!(LogFormat::from_env_value("json"), LogFormat::Json);
        assert_eq!(LogFormat::from_env_value("JSON"), LogFormat::Json);
        assert_eq!(LogFormat::from_env_value("1"), LogFormat::Json);
        assert_eq!(LogFormat::from_env_value("true"), LogFormat::Json);
        assert_eq!(LogFormat::from_env_value("full"), LogFormat::Full);
        assert_eq!(LogFormat::from_env_value("verbose"), LogFormat::Full);
        assert_eq!(LogFormat::from_env_value("FULL"), LogFormat::Full);
        assert_eq!(LogFormat::from_env_value("compact"), LogFormat::Compact);
        assert_eq!(LogFormat::from_env_value("garbage"), LogFormat::Compact);
        assert_eq!(LogFormat::from_env_value(""), LogFormat::Compact);
    }

    // ── SyncMode ───────────────────────────────────────────────

    #[test]
    fn test_sync_mode_default() {
        assert_eq!(SyncMode::default(), SyncMode::Periodic);
    }

    // ── PrefetchMode ───────────────────────────────────────────

    #[test]
    fn test_prefetch_mode_default() {
        assert_eq!(PrefetchMode::default(), PrefetchMode::Disabled);
    }

    #[test]
    fn test_prefetch_mode_from_env_value() {
        assert_eq!(PrefetchMode::from_env_value("auto"), PrefetchMode::Auto);
        assert_eq!(PrefetchMode::from_env_value("AUTO"), PrefetchMode::Auto);
        assert_eq!(PrefetchMode::from_env_value("unknown"), PrefetchMode::Auto);

        assert_eq!(
            PrefetchMode::from_env_value("disabled"),
            PrefetchMode::Disabled
        );
        assert_eq!(PrefetchMode::from_env_value("off"), PrefetchMode::Disabled);
        assert_eq!(PrefetchMode::from_env_value("0"), PrefetchMode::Disabled);
        assert_eq!(
            PrefetchMode::from_env_value("false"),
            PrefetchMode::Disabled
        );

        assert_eq!(
            PrefetchMode::from_env_value("enabled"),
            PrefetchMode::Enabled
        );
        assert_eq!(PrefetchMode::from_env_value("on"), PrefetchMode::Enabled);
        assert_eq!(PrefetchMode::from_env_value("1"), PrefetchMode::Enabled);
        assert_eq!(PrefetchMode::from_env_value("true"), PrefetchMode::Enabled);
    }

    #[test]
    fn test_prefetch_mode_is_enabled() {
        assert!(PrefetchMode::Auto.is_enabled());
        assert!(PrefetchMode::Enabled.is_enabled());
        assert!(!PrefetchMode::Disabled.is_enabled());
    }

    // ── Config defaults ───────────────────────────────────

    #[test]
    fn test_vanta_config_default_values() {
        let cfg = Config::default();
        assert_eq!(cfg.storage_path, "vantadb_data");
        assert_eq!(cfg.host, "127.0.0.1".to_string());
        assert_eq!(cfg.port, 8080);
        assert_eq!(cfg.llm_url, "http://localhost:11434");
        assert_eq!(cfg.llm_model, "all-minilm");
        assert_eq!(cfg.llm_summarize_model, "llama3");
        assert_eq!(cfg.memory_limit, None);
        assert!(!cfg.read_only);
        assert!(!cfg.force_mmap);
        assert!(cfg.mmap_hnsw);
        assert_eq!(cfg.prefetch_mode, PrefetchMode::Disabled);
        assert!((cfg.rss_threshold - DEFAULT_RSS_THRESHOLD).abs() < 1e-9);
        assert!((cfg.eviction_weight_hits - 1.0).abs() < 1e-9);
        assert!((cfg.eviction_weight_confidence - 2.0).abs() < 1e-9);
        assert!((cfg.eviction_weight_importance - 3.0).abs() < 1e-9);
        assert!((cfg.eviction_weight_recency - 1.0).abs() < 1e-9);
        assert!((cfg.eviction_ratio - 0.20).abs() < 1e-9);
        assert_eq!(cfg.backend_kind, BackendKind::Fjall);
        let expected_threads = std::thread::available_parallelism()
            .map(|n| n.get() * 2)
            .unwrap_or(16);
        assert_eq!(cfg.max_blocking_threads, expected_threads);
        assert_eq!(cfg.sync_mode, SyncMode::Periodic);
        assert_eq!(cfg.api_key, None);
        assert_eq!(cfg.rate_limit_rpm, 600);
        assert_eq!(cfg.batch_size, None);
        assert_eq!(cfg.bulk_commit_interval, None);
        assert_eq!(cfg.wal_buffer_size, None);
        assert_eq!(cfg.flush_threshold, None);
        assert_eq!(cfg.tls_cert_path, None);
        assert_eq!(cfg.tls_key_path, None);
        assert_eq!(cfg.log_format, LogFormat::Compact);
        assert_eq!(cfg.insert_lock_timeout_ms, 5000);
        assert_eq!(cfg.file_lock_timeout_ms, 1000);
        assert_eq!(cfg.flat_threshold, Some(10000));
        assert_eq!(cfg.quarantine_review_default_days, 30, "D5d default");
        assert_eq!(cfg.confidence_threshold, None, "abstention default OFF");
        assert_eq!(cfg.audit_log_path, None);
        assert_eq!(cfg.audit_max_bytes, 10 * 1024 * 1024);
        assert_eq!(cfg.audit_max_files, 5);
        assert!(cfg.allowed_origins.is_empty());
    }

    // ── Memory governance (proof-of-write) ────────────────────

    #[test]
    fn test_memory_governance_defaults_are_fail_closed() {
        let cfg = Config::default().memory_governance;
        assert!(cfg.strict, "strict defaults true");
        assert_eq!(cfg.audit, MemoryGovernanceAudit::Required);
        assert!(cfg.instruction_origins.is_empty());
        assert_eq!(cfg.max_payload_bytes, None);
        assert!(cfg.denied_namespaces.is_empty());
    }

    #[test]
    fn test_memory_governance_cfg_default_matches_config_default() {
        assert_eq!(
            MemoryGovernanceCfg::default().strict,
            Config::default().memory_governance.strict
        );
        assert_eq!(
            MemoryGovernanceCfg::default().audit,
            Config::default().memory_governance.audit
        );
    }

    #[test]
    fn test_memory_governance_audit_from_env_value() {
        assert_eq!(
            MemoryGovernanceAudit::from_env_value("required"),
            MemoryGovernanceAudit::Required
        );
        assert_eq!(
            MemoryGovernanceAudit::from_env_value("best_effort"),
            MemoryGovernanceAudit::BestEffort
        );
        assert_eq!(
            MemoryGovernanceAudit::from_env_value("best-effort"),
            MemoryGovernanceAudit::BestEffort
        );
        assert_eq!(
            MemoryGovernanceAudit::from_env_value("garbage"),
            MemoryGovernanceAudit::Required,
            "unknown audit values fail closed to Required"
        );
    }

    #[test]
    fn test_memory_governance_cfg_view_matches_field() {
        let cfg = Config::default();
        let view = cfg.memory_governance_cfg();
        assert_eq!(view.strict, cfg.memory_governance.strict);
        assert_eq!(view.audit, cfg.memory_governance.audit);
        assert_eq!(
            view.instruction_origins,
            cfg.memory_governance.instruction_origins
        );
        assert_eq!(
            view.max_payload_bytes,
            cfg.memory_governance.max_payload_bytes
        );
        assert_eq!(
            view.denied_namespaces,
            cfg.memory_governance.denied_namespaces
        );
    }

    // ── Builder methods ───────────────────────────────────────

    #[test]
    fn test_with_storage_path() {
        let cfg = Config::default().with_storage_path("/tmp/vanta".into());
        assert_eq!(cfg.storage_path, "/tmp/vanta");
    }

    #[test]
    fn test_with_memory_limit() {
        let cfg = Config::default().with_memory_limit(4_096_000_000);
        assert_eq!(cfg.memory_limit, Some(4_096_000_000));
    }

    #[test]
    fn test_with_audit_rotation() {
        let cfg = Config::default()
            .with_audit_max_bytes(1_024)
            .with_audit_max_files(2);
        assert_eq!(cfg.audit_max_bytes, 1_024);
        assert_eq!(cfg.audit_max_files, 2);
    }

    // ── Memory limit suffix parsing ────────────────────────────

    #[test]
    fn test_parse_memory_limit() {
        // Bare numbers are bytes.
        assert_eq!(parse_memory_limit("500").unwrap(), 500);
        assert_eq!(parse_memory_limit("500 ").unwrap(), 500);
        // KB/MB/GB (case-insensitive) are 1024-based, matching the codebase MIB convention.
        assert_eq!(parse_memory_limit("128KB").unwrap(), 128 * 1024);
        assert_eq!(parse_memory_limit("500MB").unwrap(), 500 * 1024 * 1024);
        assert_eq!(parse_memory_limit("500mb").unwrap(), 500 * 1024 * 1024);
        assert_eq!(parse_memory_limit("2GB").unwrap(), 2 * 1024 * 1024 * 1024);
        assert_eq!(parse_memory_limit("1TB").unwrap(), 1024u64.pow(4));
        // Binary variants are accepted too.
        assert_eq!(parse_memory_limit("64KiB").unwrap(), 64 * 1024);
        assert_eq!(parse_memory_limit("1MiB").unwrap(), 1024 * 1024);
        assert_eq!(parse_memory_limit("1GiB").unwrap(), 1024 * 1024 * 1024);
        // Bad input errors clearly.
        assert!(parse_memory_limit("").is_err());
        assert!(parse_memory_limit("hello").is_err());
        assert!(parse_memory_limit("500XB").is_err());
        assert!(parse_memory_limit("MB").is_err());
        assert!(parse_memory_limit("18446744073709551616GB").is_err()); // overflow
    }

    #[test]
    fn test_with_read_only() {
        let cfg = Config::default().with_read_only(true);
        assert!(cfg.read_only);
    }

    #[test]
    fn test_with_force_mmap() {
        let cfg = Config::default().with_force_mmap(true);
        assert!(cfg.force_mmap);
    }

    #[test]
    fn test_with_mmap_hnsw() {
        let cfg = Config::default().with_mmap_hnsw(false);
        assert!(!cfg.mmap_hnsw);
    }

    #[test]
    fn test_with_rss_threshold() {
        let cfg = Config::default().with_rss_threshold(0.5);
        assert!((cfg.rss_threshold - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_with_rss_threshold_clamps() {
        let cfg = Config::default().with_rss_threshold(1.5);
        assert!((cfg.rss_threshold - 1.0).abs() < 1e-9);
        let cfg = Config::default().with_rss_threshold(-0.5);
        assert!((cfg.rss_threshold - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_with_rss_threshold_zero_disables() {
        let cfg = Config::default().with_rss_threshold(0.0);
        assert!((cfg.rss_threshold - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_with_eviction_weights() {
        let cfg = Config::default().with_eviction_weights(0.5, 1.5, 2.5, 3.5);
        assert!((cfg.eviction_weight_hits - 0.5).abs() < 1e-9);
        assert!((cfg.eviction_weight_confidence - 1.5).abs() < 1e-9);
        assert!((cfg.eviction_weight_importance - 2.5).abs() < 1e-9);
        assert!((cfg.eviction_weight_recency - 3.5).abs() < 1e-9);
    }

    #[test]
    fn test_with_eviction_ratio() {
        let cfg = Config::default().with_eviction_ratio(0.5);
        assert!((cfg.eviction_ratio - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_with_eviction_ratio_clamps() {
        let cfg = Config::default().with_eviction_ratio(1.5);
        assert!((cfg.eviction_ratio - 1.0).abs() < 1e-9);
        let cfg = Config::default().with_eviction_ratio(-0.5);
        assert!((cfg.eviction_ratio - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_eviction_weights_struct() {
        let cfg = Config::default().with_eviction_weights(0.1, 0.2, 0.3, 0.4);
        let w = cfg.eviction_weights();
        assert!((w.hits - 0.1).abs() < 1e-9);
        assert!((w.confidence - 0.2).abs() < 1e-9);
        assert!((w.importance - 0.3).abs() < 1e-9);
        assert!((w.recency - 0.4).abs() < 1e-9);
    }

    #[test]
    fn test_with_backend() {
        let cfg = Config::default().with_backend(BackendKind::RocksDb);
        assert_eq!(cfg.backend_kind, BackendKind::RocksDb);
        let cfg = Config::default().with_backend(BackendKind::InMemory);
        assert_eq!(cfg.backend_kind, BackendKind::InMemory);
    }

    #[test]
    fn test_with_max_blocking_threads() {
        let cfg = Config::default().with_max_blocking_threads(32);
        assert_eq!(cfg.max_blocking_threads, 32);
    }

    #[test]
    fn test_with_sync_mode() {
        let cfg = Config::default().with_sync_mode(SyncMode::Always);
        assert_eq!(cfg.sync_mode, SyncMode::Always);
    }

    #[test]
    fn test_with_api_key() {
        let cfg = Config::default().with_api_key(Some("sk-test".into()));
        assert_eq!(cfg.api_key, Some("sk-test".into()));
        let cfg = Config::default().with_api_key(None);
        assert_eq!(cfg.api_key, None);
    }

    #[test]
    fn test_with_alt_api_key() {
        let cfg = Config::default().with_alt_api_key(Some("sk-alt".into()));
        assert_eq!(cfg.alt_api_key, Some("sk-alt".into()));
        let cfg = Config::default().with_alt_api_key(None);
        assert_eq!(cfg.alt_api_key, None);
    }

    #[test]
    fn test_with_require_auth() {
        let cfg = Config::default().with_require_auth(true);
        assert!(cfg.require_auth);
        let cfg = Config::default().with_require_auth(false);
        assert!(!cfg.require_auth);
    }

    #[test]
    fn test_with_rate_limit_rpm() {
        let cfg = Config::default().with_rate_limit_rpm(0);
        assert_eq!(cfg.rate_limit_rpm, 0);
    }

    #[test]
    fn test_with_batch_size() {
        let cfg = Config::default().with_batch_size(500);
        assert_eq!(cfg.batch_size, Some(500));
    }

    #[test]
    fn test_with_wal_buffer_size() {
        let cfg = Config::default().with_wal_buffer_size(131072);
        assert_eq!(cfg.wal_buffer_size, Some(131072));
    }

    #[test]
    fn test_with_flush_threshold() {
        let cfg = Config::default().with_flush_threshold(5000);
        assert_eq!(cfg.flush_threshold, Some(5000));
    }

    #[test]
    fn test_with_tls() {
        let cfg = Config::default().with_tls("cert.pem".into(), "key.pem".into());
        assert_eq!(cfg.tls_cert_path, Some("cert.pem".into()));
        assert_eq!(cfg.tls_key_path, Some("key.pem".into()));
    }

    #[test]
    fn test_with_log_format() {
        let cfg = Config::default().with_log_format(LogFormat::Json);
        assert_eq!(cfg.log_format, LogFormat::Json);
    }

    #[test]
    fn test_with_prefetch_mode() {
        let cfg = Config::default().with_prefetch_mode(PrefetchMode::Disabled);
        assert_eq!(cfg.prefetch_mode, PrefetchMode::Disabled);
    }

    #[test]
    fn test_with_flat_threshold() {
        let cfg = Config::default().with_flat_threshold(Some(5000));
        assert_eq!(cfg.flat_threshold, Some(5000));
        let cfg = Config::default().with_flat_threshold(None);
        assert_eq!(cfg.flat_threshold, None);
        let cfg = Config::default().with_flat_threshold(Some(0));
        assert_eq!(cfg.flat_threshold, None);
    }

    #[test]
    fn test_with_audit_log_path() {
        let cfg = Config::default().with_audit_log_path("logs/audit.jsonl");
        assert_eq!(
            cfg.audit_log_path,
            Some(std::path::PathBuf::from("logs/audit.jsonl"))
        );
        let cfg = Config::default();
        assert_eq!(cfg.audit_log_path, None);
    }

    #[test]
    fn test_from_env_equals_default() {
        // `from_env()` delegates to `default()`, which reads env vars.
        // In an isolated test environment with no preset vars, both yield
        // the same values. To verify the delegation itself:
        // `from_env()` calls `Self::default()` — structural equality check.
        let cfg_default = Config::default();
        let cfg_from_env = Config::from_env();
        // Basic structural fields (env-independent) match
        assert_eq!(cfg_default.memory_limit, cfg_from_env.memory_limit);
        assert_eq!(cfg_default.read_only, cfg_from_env.read_only);
        assert_eq!(cfg_default.force_mmap, cfg_from_env.force_mmap);
        assert_eq!(cfg_default.backend_kind, cfg_from_env.backend_kind);
        assert_eq!(cfg_default.sync_mode, cfg_from_env.sync_mode);
        assert_eq!(cfg_default.prefetch_mode, cfg_from_env.prefetch_mode);
        assert_eq!(cfg_default.log_format, cfg_from_env.log_format);
        assert_eq!(cfg_default.rate_limit_rpm, cfg_from_env.rate_limit_rpm);
        assert_eq!(cfg_default.batch_size, cfg_from_env.batch_size);
        assert_eq!(
            cfg_default.bulk_commit_interval,
            cfg_from_env.bulk_commit_interval
        );
        assert_eq!(cfg_default.wal_buffer_size, cfg_from_env.wal_buffer_size);
        assert_eq!(cfg_default.flush_threshold, cfg_from_env.flush_threshold);
        assert_eq!(cfg_default.flat_threshold, cfg_from_env.flat_threshold);
    }

    // ── InsertBatchConfig (WIRE-06) ────────────────────────────

    #[test]
    fn test_insert_batch_default_is_enabled_and_bounded() {
        let cfg = InsertBatchConfig::default();
        assert!(
            cfg.enabled,
            "group-commit batching is enabled by default (ACT-03)"
        );
        assert_eq!(cfg.max_batch_records, 64);
        assert_eq!(cfg.max_wait_ms, 2);
        assert_eq!(cfg.max_queued_records, 1024);
    }

    #[test]
    fn test_insert_batch_sanitized_restores_zero_bounds() {
        let cfg = InsertBatchConfig {
            enabled: true,
            max_batch_records: 0,
            max_wait_ms: 0,
            max_queued_records: 0,
        }
        .sanitized();
        assert_eq!(cfg.max_batch_records, 64, "zero batch size degrades");
        assert_eq!(cfg.max_queued_records, 1024, "zero queue capacity degrades");
        assert_eq!(cfg.max_wait_ms, 0, "zero wait is valid (no gather window)");
        assert!(cfg.enabled, "sanitized must not flip the switch");
    }

    #[test]
    fn test_with_insert_batching_roundtrip() {
        let wanted = InsertBatchConfig {
            enabled: false,
            max_batch_records: 128,
            max_wait_ms: 5,
            max_queued_records: 256,
        };
        let cfg = Config::default().with_insert_batching(wanted);
        assert_eq!(cfg.insert_batch, wanted);
        assert_eq!(
            Config::default().insert_batch,
            InsertBatchConfig::default(),
            "default config reflects default batching"
        );
    }

    // ── Builder chaining ───────────────────────────────────────

    #[test]
    fn test_builder_chaining() {
        let cfg = Config::default()
            .with_storage_path("/data/vanta".into())
            .with_memory_limit(8_000_000_000)
            .with_read_only(true)
            .with_force_mmap(true)
            .with_mmap_hnsw(false)
            .with_rss_threshold(0.70)
            .with_eviction_weights(0.5, 1.0, 1.5, 2.0)
            .with_eviction_ratio(0.15)
            .with_backend(BackendKind::RocksDb)
            .with_max_blocking_threads(64)
            .with_sync_mode(SyncMode::Always)
            .with_api_key(Some("sk-chained".into()))
            .with_rate_limit_rpm(200)
            .with_batch_size(500)
            .with_bulk_commit_interval(10000)
            .with_wal_buffer_size(131072)
            .with_flush_threshold(5000)
            .with_tls("crt.pem".into(), "key.pem".into())
            .with_log_format(LogFormat::Json)
            .with_prefetch_mode(PrefetchMode::Disabled)
            .with_flat_threshold(Some(2000));

        assert_eq!(cfg.storage_path, "/data/vanta");
        assert_eq!(cfg.memory_limit, Some(8_000_000_000));
        assert!(cfg.read_only);
        assert!(cfg.force_mmap);
        assert!(!cfg.mmap_hnsw);
        assert!((cfg.rss_threshold - 0.70).abs() < 1e-9);
        assert!((cfg.eviction_weight_hits - 0.5).abs() < 1e-9);
        assert!((cfg.eviction_ratio - 0.15).abs() < 1e-9);
        assert_eq!(cfg.backend_kind, BackendKind::RocksDb);
        assert_eq!(cfg.max_blocking_threads, 64);
        assert_eq!(cfg.sync_mode, SyncMode::Always);
        assert_eq!(cfg.api_key, Some("sk-chained".into()));
        assert_eq!(cfg.rate_limit_rpm, 200);
        assert_eq!(cfg.batch_size, Some(500));
        assert_eq!(cfg.bulk_commit_interval, Some(10000));
        assert_eq!(cfg.wal_buffer_size, Some(131072));
        assert_eq!(cfg.flush_threshold, Some(5000));
        assert_eq!(cfg.tls_cert_path, Some("crt.pem".into()));
        assert_eq!(cfg.log_format, LogFormat::Json);
        assert_eq!(cfg.prefetch_mode, PrefetchMode::Disabled);
        assert_eq!(cfg.flat_threshold, Some(2000));
    }

    // ── FFI guard constants (WSM-09) ──────────────────────────────
    //
    // Pin the unified FFI limit values so accidental bumps surface as test
    // failures (consumers across wasm/node/python depend on these not changing
    // silently). Bumps require an explicit decision + ADR.

    #[test]
    fn test_ffi_guards_values_are_pinned() {
        assert_eq!(MAX_F32_VEC_LEN, 10_000_000);
        assert_eq!(MAX_BATCH_SIZE, 100_000);
        assert_eq!(MAX_K, 10_000);
        assert_eq!(MAX_VEC_DIM, 10_000);
    }

    #[test]
    fn test_ffi_guards_max_k_is_at_least_old_wasm_limit() {
        // Regression guard: if MAX_K is ever lowered below the legacy wasm
        // clamp (1_000) without an explicit decision, callers asking for
        // k in the 1k..10k range would silently get fewer results than
        // before this refactor.
        const {
            assert!(
                MAX_K >= 1_000,
                "MAX_K regressed below legacy wasm limit 1000"
            )
        };
    }

    // ── F3C domain views (fachada A: vistas sin duplicar estado) ──

    #[test]
    fn test_f3c_domain_views_match_flat_facade() {
        let cfg = Config::default()
            .with_storage_path("/data/x".into())
            .with_api_key(Some("sk-test".into()))
            .with_eviction_weights(0.5, 1.5, 2.5, 3.5)
            .with_max_blocking_threads(8);
        let storage = cfg.storage_cfg();
        let server = cfg.server_cfg();
        let eviction = cfg.eviction_cfg();
        let pool = cfg.pool_cfg();
        let llm = cfg.llm_cfg();
        let rbac = cfg.rbac_cfg();
        assert_eq!(storage.storage_path, "/data/x");
        assert_eq!(server.api_key, Some("sk-test".into()));
        assert!((eviction.eviction_weight_hits - 0.5).abs() < 1e-9);
        assert_eq!(pool.max_blocking_threads, 8);
        assert_eq!(llm.llm_model, cfg.llm_model);
        assert_eq!(
            rbac.token_role_map.len(),
            cfg.rbac_config.token_role_map.len()
        );
    }

    #[test]
    fn test_f3c_rbac_cfg_propio_con_alias_compat() {
        // Q1=B: RbacCfg propio; RbacConfig sigue como alias (108 sitios intactos).
        let cfg = RbacCfg {
            token_role_map: [("tok".to_string(), "admin".to_string())]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let legacy: RbacConfig = cfg.clone();
        assert_eq!(legacy.token_role_map.get("tok").unwrap(), "admin");
        let with = Config::default().with_rbac_config(cfg);
        assert_eq!(with.rbac_config.token_role_map.get("tok").unwrap(), "admin");
        assert_eq!(with.rbac_cfg().token_role_map.get("tok").unwrap(), "admin");
    }

    // ── FIND-304: RBAC desde TOML (VANTADB_RBAC_FILE) ─────────

    /// Write `content` to a temp `rbac.toml` and return (dir guard, path).
    #[cfg(feature = "cli")]
    fn rbac_toml_fixture(content: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("rbac.toml");
        std::fs::write(&path, content).expect("write rbac fixture");
        (dir, path)
    }

    /// Canonical `[rbac]` section: N tokens + operator-declared roles.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_loads_token_role_map_and_roles() {
        let (_dir, path) = rbac_toml_fixture(
            r#"
[rbac.token_role_map]
"sk-tenant-a" = "tenant_alpha"

[rbac.roles.tenant_alpha]
namespace_read = ["alpha"]
namespace_write = ["alpha", "beta"]
namespace_delete = ["alpha"]
"#,
        );

        let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));

        assert_eq!(
            cfg.token_role_map.get("sk-tenant-a").map(String::as_str),
            Some("tenant_alpha")
        );
        let role = cfg.roles.get("tenant_alpha").expect("role parsed");
        assert_eq!(role.namespace_read, vec!["alpha"]);
        assert_eq!(role.namespace_write, vec!["alpha", "beta"]);
        assert_eq!(role.namespace_delete, vec!["alpha"]);
    }

    /// The `[rbac_config.*]` spelling documented in hardening.md keeps working.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_accepts_documented_rbac_config_section() {
        let (_dir, path) = rbac_toml_fixture(
            r#"
[rbac_config.token_role_map]
"sk-reader" = "reader"
"#,
        );
        let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
        assert_eq!(
            cfg.token_role_map.get("sk-reader").map(String::as_str),
            Some("reader")
        );
    }

    /// A bare document (no wrapper section) is the RBAC table itself.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_accepts_bare_document() {
        let (_dir, path) = rbac_toml_fixture(
            r#"
[roles.tenant_beta]
namespace_read = ["beta"]
"#,
        );
        let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
        assert_eq!(
            cfg.roles
                .get("tenant_beta")
                .map(|r| r.namespace_read.clone()),
            Some(vec!["beta".to_string()])
        );
    }

    /// Broken input fails closed: no credentials, no panic.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_invalid_input_falls_back_to_default() {
        let missing = rbac_config_from_path(Some("no/such/rbac-file.toml"));
        assert!(missing.token_role_map.is_empty() && missing.roles.is_empty());

        let (_dir, path) = rbac_toml_fixture("this is [ not toml");
        let malformed = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
        assert!(malformed.token_role_map.is_empty() && malformed.roles.is_empty());
    }

    /// No env value (or an empty one) keeps the pre-FIND-304 default.
    #[test]
    fn rbac_toml_unset_is_default() {
        assert!(rbac_config_from_path(None).token_role_map.is_empty());
        assert!(rbac_config_from_path(Some("  ")).token_role_map.is_empty());
    }

    /// Wrong types are config mistakes, not credentials: fail closed.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_wrong_types_fail_closed() {
        for content in [
            "[rbac]\ntoken_role_map = \"not-a-table\"\n",
            "[rbac.token_role_map]\n\"sk-x\" = 1\n",
            "[rbac.roles.tenant]\nnamespace_read = \"alpha\"\n",
            "[rbac.roles]\ntenant = \"not-a-table\"\n",
        ] {
            let (_dir, path) = rbac_toml_fixture(content);
            let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
            assert!(
                cfg.token_role_map.is_empty() && cfg.roles.is_empty(),
                "malformed config must grant nothing: {content}"
            );
        }
    }

    /// Two wrapper sections for the same table is ambiguous: rejected whole.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_rejects_both_sections() {
        let (_dir, path) = rbac_toml_fixture(
            "[rbac.token_role_map]\n\"sk-a\" = \"admin\"\n\
             [rbac_config.token_role_map]\n\"sk-b\" = \"admin\"\n",
        );
        let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
        assert!(
            cfg.token_role_map.is_empty(),
            "an ambiguous document must grant nothing"
        );
    }

    /// An empty token key would authenticate an empty Bearer: rejected.
    #[cfg(feature = "cli")]
    #[test]
    fn rbac_toml_rejects_empty_token_key() {
        let (_dir, path) = rbac_toml_fixture("[rbac.token_role_map]\n\"\" = \"admin\"\n");
        let cfg = rbac_config_from_path(Some(path.to_str().expect("utf8 path")));
        assert!(cfg.token_role_map.is_empty());
    }

    #[test]
    fn test_f3c_hot_reload_subset_intacto() {
        // Constraint inviolable C2D0: apply_to cubre los 8 campos, warn+default intactos.
        let mut target = Config::default();
        let hot = HotReloadConfig::from_config(&target);
        assert!(!hot.apply_to(&mut target));
        let mut changed_hot = hot.clone();
        changed_hot.rate_limit_rpm = hot.rate_limit_rpm + 1;
        assert!(changed_hot.apply_to(&mut target));
        assert_eq!(target.rate_limit_rpm, changed_hot.rate_limit_rpm);
    }

    // ── FIND-414: la config del provider local se lee del entorno ──

    // FIND-491: el entorno del proceso es global y los tests corren en
    // paralelo, así que cada test que lo muta toma un `EnvScope` (lock de
    // escritura + snapshot de TODAS las claves del provider + limpieza inicial);
    // los lectores (`Config::default`) toman el lock de lectura.

    // Prove-It (FIND-414): antes del fix, `LocalOnnxProvider::new` construía el
    // `LlmCfg` desde `LlmCfg::default()` (valores hardcodeados) → las env vars
    // documentadas no se leían en ningún sitio. El canonical es `VANTADB_*`
    // (los alias legacy `VANTA_*` se movieron a `Config` en F3C C7).
    #[test]
    #[serial_test::serial]
    fn f414_local_model_cfg_reads_environment() {
        let env = crate::test_env::EnvScope::new();
        env.set("VANTADB_EMBEDDING_PROVIDER", "local");
        env.set(
            "VANTADB_LOCAL_MODEL",
            "C:/models/multilingual-e5-small/onnx",
        );
        env.set("VANTADB_STRICT_EMBEDDINGS", "false");

        let cfg = LlmCfg::for_local_model("");

        assert_eq!(
            cfg.embedding_provider, "local",
            "VANTADB_EMBEDDING_PROVIDER must reach the provider config"
        );
        assert_eq!(
            cfg.local_model_path, "C:/models/multilingual-e5-small/onnx",
            "VANTADB_LOCAL_MODEL must reach the provider config"
        );
        assert!(
            !cfg.strict_embeddings,
            "VANTADB_STRICT_EMBEDDINGS=false must relax the strict policy"
        );
    }

    // El argumento explícito gana sobre el entorno (mismo criterio que el resto
    // de los overrides por constructor).
    #[test]
    #[serial_test::serial]
    fn f414_local_model_cfg_explicit_dir_overrides_env() {
        let env = crate::test_env::EnvScope::new();
        env.set("VANTADB_LOCAL_MODEL", "C:/models/from-env/onnx");

        let cfg = LlmCfg::for_local_model("C:/models/explicit/onnx");

        assert_eq!(cfg.local_model_path, "C:/models/explicit/onnx");
    }

    // ── FIND-588: Debug nunca imprime secretos ────────────────

    /// Canary values are unique per field so a leak can be traced back to the
    /// exact field that printed it. `token_role_map` keys are API tokens and
    /// must never appear either — only the mapped role is visible.
    #[test]
    fn config_debug_redacts_every_secret() {
        const CANARIES: &[&str] = &[
            "CANARY_OPENAI_KEY",
            "CANARY_API_KEY",
            "CANARY_ALT_KEY",
            "CANARY_JWT_SECRET",
            "CANARY_ENCRYPTION_KEY",
            "CANARY_INLINE_IN_CMD",
            "CANARY_RBAC_TOKEN",
        ];

        let mut rbac = RbacCfg::default();
        rbac.token_role_map
            .insert("CANARY_RBAC_TOKEN".to_string(), "admin".to_string());

        let cfg = Config {
            openai_api_key: Some("CANARY_OPENAI_KEY".to_string()),
            api_key: Some("CANARY_API_KEY".to_string()),
            alt_api_key: Some("CANARY_ALT_KEY".to_string()),
            jwt_secret: Some("CANARY_JWT_SECRET".to_string()),
            encryption_key: Some("CANARY_ENCRYPTION_KEY".to_string()),
            encryption_key_cmd: Some("echo CANARY_INLINE_IN_CMD".to_string()),
            encryption_key_file: Some(std::path::PathBuf::from("visible/key/path.hex")),
            rbac_config: rbac,
            ..Config::in_memory()
        };

        let outputs = vec![
            format!("{cfg:?}"),
            format!("{cfg:#?}"),
            format!("{:?}", cfg.storage_cfg()),
            format!("{:#?}", cfg.storage_cfg()),
            format!("{:?}", cfg.server_cfg()),
            format!("{:?}", cfg.llm_cfg()),
            format!("{:?}", cfg.rbac_cfg()),
        ];

        for out in &outputs {
            for canary in CANARIES {
                assert!(
                    !out.contains(canary),
                    "Debug output leaked secret canary {canary}:\n{out}"
                );
            }
            assert!(
                out.contains("[REDACTED]"),
                "expected [REDACTED] marker in Debug output:\n{out}"
            );
        }

        #[cfg(feature = "advanced-tokenizer")]
        {
            let out = format!("{:?}", cfg.advanced_tokenizer_config);
            for canary in CANARIES {
                assert!(
                    !out.contains(canary),
                    "Debug output leaked secret canary {canary}:\n{out}"
                );
            }
        }

        // Non-secret path stays visible for diagnostics.
        let flat = format!("{cfg:?}");
        assert!(
            flat.contains("visible/key/path.hex"),
            "encryption_key_file (a path, not a secret) must stay visible:\n{flat}"
        );
        // Roles (values of token_role_map) stay visible; the token key does not.
        assert!(
            flat.contains("admin"),
            "RBAC role names must stay visible:\n{flat}"
        );
    }

    /// URL userinfo (`scheme://user[:pass]@host`) is credentials-bearing and
    /// must be redacted in `Debug` too (FIND-588 audit finding on `llm_url`).
    #[test]
    fn config_debug_redacts_url_userinfo() {
        // Case 1: user:pass in authority → both redacted, host/path kept.
        let cfg = Config {
            llm_url: "http://user:CANARY_PW@host:11434/v1".to_string(),
            ..Config::in_memory()
        };
        for out in [format!("{cfg:?}"), format!("{:?}", cfg.llm_cfg())] {
            assert!(
                !out.contains("CANARY_PW"),
                "Debug leaked URL password:\n{out}"
            );
            assert!(!out.contains("user:"), "Debug leaked URL userinfo:\n{out}");
            assert!(
                out.contains("[REDACTED]@host:11434/v1"),
                "expected redacted userinfo with host intact:\n{out}"
            );
        }

        // Case 2: no userinfo → URL intact.
        let cfg = Config {
            llm_url: "http://localhost:11434".to_string(),
            ..Config::in_memory()
        };
        let out = format!("{cfg:?}");
        assert!(out.contains("http://localhost:11434"), "{out}");

        // Case 3: `@` in the path is not userinfo → intact.
        let cfg = Config {
            llm_url: "http://host/path@notuserinfo".to_string(),
            ..Config::in_memory()
        };
        let out = format!("{cfg:?}");
        assert!(out.contains("http://host/path@notuserinfo"), "{out}");

        // Case 4: only the userinfo token is redacted; `@` in query survives.
        let cfg = Config {
            llm_url: "https://tok@host?x=a@b".to_string(),
            ..Config::in_memory()
        };
        let out = format!("{cfg:?}");
        assert!(!out.contains("tok@"), "Debug leaked URL token:\n{out}");
        assert!(out.contains("[REDACTED]@host?x=a@b"), "{out}");
    }

    // Sin env y sin argumento explícito → el default documentado.
    #[test]
    #[serial_test::serial]
    fn f414_local_model_cfg_falls_back_to_default_model_dir() {
        let env = crate::test_env::EnvScope::new();
        env.unset("VANTADB_LOCAL_MODEL");

        let cfg = LlmCfg::for_local_model("");

        assert_eq!(
            cfg.local_model_path, "embeddings/models/multilingual-e5-small/onnx",
            "without env and without an explicit dir the documented default applies"
        );
    }

    // FIND-697: a relative `local_model_path` resolves against the cwd, the
    // executable dir and the data dir instead of the cwd alone.
    #[test]
    fn f697_relative_local_model_path_resolves_against_known_bases() {
        let resolved = resolve_local_model_path("src");
        assert!(
            resolved.is_absolute() && resolved.exists() && resolved.ends_with("src"),
            "a relative dir present in the checkout must resolve to an existing absolute path: {resolved:?}"
        );
        // Nothing matches: the configured string survives so the error names it.
        assert_eq!(
            resolve_local_model_path("no/such/model-dir-xyz"),
            PathBuf::from("no/such/model-dir-xyz")
        );
        // Absolute paths are taken as-is.
        let abs = std::env::temp_dir();
        assert_eq!(resolve_local_model_path(&abs.to_string_lossy()), abs);
        // FIND-703: unset stays unset (an empty join would resolve to the cwd).
        assert_eq!(resolve_local_model_path(""), PathBuf::new());
        assert_eq!(resolve_local_model_path("   "), PathBuf::new());
    }

    // FIND-751: `HOME=` yields `Some("")`; `.vantadb` joined onto the empty path
    // is a CWD-relative base that can hide the installed model (FIND-697 class).
    #[test]
    fn f751_home_data_dir_needs_a_non_empty_home() {
        use std::ffi::OsString;

        assert_eq!(home_data_dir(None), None);
        assert_eq!(
            home_data_dir(Some(OsString::new())),
            None,
            "an empty HOME must not yield a CWD-relative .vantadb base"
        );

        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\tester")
        } else {
            PathBuf::from("/home/tester")
        };
        assert_eq!(
            home_data_dir(Some(home.clone().into_os_string())),
            Some(home.join(".vantadb"))
        );
    }

    // ── FIND-704: one contract for the local model location ────────────
    // The table is tested on injected bases (temp dirs), so it is
    // deterministic: no test mutates the process cwd or HOME.

    fn f704_tmp_base(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vantadb-f704-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn model_location_precedence_table() {
        let b1 = f704_tmp_base("b1");
        let b2 = f704_tmp_base("b2");
        let b3 = f704_tmp_base("b3");
        std::fs::create_dir_all(b2.join("m/onnx")).unwrap();
        std::fs::create_dir_all(b3.join("m/onnx")).unwrap();
        let bases = [b1.clone(), b2.clone(), b3.clone()];
        let no_discovery: [PathBuf; 0] = [];

        // 1. empty/whitespace → Unset (an unset path must stay unset, FIND-703).
        assert_eq!(
            ModelLocation::resolve("", &bases, &no_discovery),
            ModelLocation::Unset
        );
        assert_eq!(
            ModelLocation::resolve("   ", &bases, &no_discovery),
            ModelLocation::Unset
        );

        // 2. absolute → taken as configured, even when it does not exist.
        let abs = std::env::temp_dir().join("f704-no-such-abs");
        assert_eq!(
            ModelLocation::resolve(&abs.to_string_lossy(), &bases, &no_discovery),
            ModelLocation::Resolved(abs.clone())
        );

        // 3. relative present in 2 bases → the FIRST base in order wins.
        assert_eq!(
            ModelLocation::resolve("m/onnx", &bases, &no_discovery),
            ModelLocation::Resolved(b2.join("m/onnx"))
        );

        // 4. relative present nowhere → ConfiguredMissing keeps what was configured.
        assert_eq!(
            ModelLocation::resolve("nope", &bases, &no_discovery),
            ModelLocation::ConfiguredMissing {
                configured: PathBuf::from("nope"),
                discovered: None,
            }
        );

        // 5. discovery is diagnostic only: it is reported, never resolved.
        let discovered = b3.join("default-model");
        std::fs::create_dir_all(&discovered).unwrap();
        let discovery = [discovered.clone()];
        assert_eq!(
            ModelLocation::resolve("nope", &bases, &discovery),
            ModelLocation::ConfiguredMissing {
                configured: PathBuf::from("nope"),
                discovered: Some(discovered),
            }
        );

        // 6. model_dir() preserves the historical resolve_local_model_path output.
        assert_eq!(
            ModelLocation::resolve("", &bases, &no_discovery).model_dir(),
            Path::new("")
        );
        assert_eq!(
            ModelLocation::resolve("nope", &bases, &no_discovery).model_dir(),
            Path::new("nope")
        );
        assert_eq!(
            ModelLocation::resolve("m/onnx", &bases, &no_discovery).model_dir(),
            b2.join("m/onnx").as_path()
        );

        for d in [b1, b2, b3] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn model_location_diagnostic_names_both_paths() {
        let missing = ModelLocation::ConfiguredMissing {
            configured: PathBuf::from("cfg/onnx"),
            discovered: Some(PathBuf::from("default/onnx")),
        };
        let msg = missing.diagnostic();
        assert!(msg.contains("cfg/onnx"), "{msg}");
        assert!(msg.contains("default/onnx"), "{msg}");

        let solo = ModelLocation::ConfiguredMissing {
            configured: PathBuf::from("cfg/onnx"),
            discovered: None,
        };
        assert!(solo.diagnostic().contains("cfg/onnx"), "{solo:?}");

        assert!(ModelLocation::Unset.diagnostic().contains("discovery"));
        assert!(ModelLocation::Resolved(PathBuf::from("ok/onnx"))
            .diagnostic()
            .contains("ok/onnx"));
    }

    // FIND-703: the hardcoded defaults are discovery for an UNSET model dir
    // only; a non-empty (even invalid) dir must resolve to nothing so strict
    // mode fails closed instead of loading an unrelated model.
    #[test]
    fn model_path_candidates_gate_the_hardcoded_defaults() {
        let unset = model_path_candidates("");
        assert_eq!(
            unset.len(),
            6,
            "unset dir must keep the 3 discovery fallbacks: {unset:?}"
        );
        let configured = model_path_candidates("no/such/model-dir-xyz");
        assert_eq!(
            configured.len(),
            3,
            "a configured dir must not fall back: {configured:?}"
        );
        assert!(
            configured
                .iter()
                .all(|p| !p.to_string_lossy().contains("embeddings/models")),
            "configured dir leaked a hardcoded default: {configured:?}"
        );
        let tokens = tokenizer_candidates("no/such/model-dir-xyz");
        assert!(
            tokens
                .iter()
                .all(|p| !p.to_string_lossy().contains("embeddings/models")),
            "tokenizer candidates leaked a hardcoded default: {tokens:?}"
        );
        assert_eq!(tokenizer_candidates("").len(), 6);
        // The two discovery lists must stay mirrored: each tokenizer dir is
        // the parent of its ONNX dir (drift here re-opens FIND-703).
        assert_eq!(DISCOVERY_MODEL_DIRS.len(), DISCOVERY_TOKENIZER_DIRS.len());
        for (model, tokenizer) in DISCOVERY_MODEL_DIRS.iter().zip(DISCOVERY_TOKENIZER_DIRS) {
            assert_eq!(
                Path::new(model).parent(),
                Some(Path::new(tokenizer)),
                "discovery lists drifted: {model} vs {tokenizer}"
            );
        }
    }

    // FIND-100: la resolución del dylib respeta `ORT_DYLIB_PATH` (pura, sin globals ORT).
    #[cfg(feature = "embed-local")]
    #[test]
    #[serial_test::serial]
    fn f100_resolve_ort_dylib_path_honors_env() {
        let env = crate::test_env::EnvScope::new();
        env.set("ORT_DYLIB_PATH", "C:/custom/onnxruntime.dll");
        assert_eq!(
            resolve_ort_dylib_path(),
            PathBuf::from("C:/custom/onnxruntime.dll")
        );
    }

    #[test]
    fn model_files_present_requires_weights_and_tokenizer() {
        let dir = f704_tmp_base("files");
        let dir_s = dir.to_string_lossy().into_owned();
        assert!(!model_files_present(&dir_s), "empty dir has nothing");
        std::fs::write(dir.join("model.onnx"), b"x").unwrap();
        assert!(
            !model_files_present(&dir_s),
            "weights without tokenizer is a partial install"
        );
        std::fs::write(dir.join("tokenizer.json"), b"{}").unwrap();
        assert!(model_files_present(&dir_s), "weights + tokenizer = present");
        let _ = std::fs::remove_dir_all(dir);
    }

    // The precedence the real bases give: cwd first (a checkout wins), then the
    // executable dir and the data dir. Only the cwd case is deterministic in a
    // test, and it is the one that documents the order.
    #[test]
    fn model_location_uses_cwd_first_for_the_checkout() {
        let location = resolve_model_location("src");
        match location {
            ModelLocation::Resolved(path) => {
                assert!(path.is_absolute() && path.ends_with("src"), "{path:?}");
                assert_eq!(path, std::env::current_dir().unwrap().join("src"));
            }
            other => panic!("the checkout's src must resolve from the cwd: {other:?}"),
        }
        // Nothing matches: the configured string survives in the diagnostic.
        let missing = resolve_model_location("no/such/model-dir-xyz");
        assert!(matches!(missing, ModelLocation::ConfiguredMissing { .. }));
        assert!(missing.diagnostic().contains("no/such/model-dir-xyz"));
    }
}
