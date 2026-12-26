//! MCP server configuration.

use std::time::Duration;
use vantadb::storage::StorageEngine;

/// Tool surface profile — controls which tools are listed by `tools/list` and
/// which names `tools/call` may dispatch (WIRE-02 enforces both symmetrically).
///
/// Profiles are selected via the `VANTADB_MCP_PROFILE` environment variable:
/// - `brain` (16 tools, default): Compact cognitive lifecycle surface (L0-L3) + `query_iql` + meta-tools + bugfix; dispatches every known tool.
/// - `agent` (42 tools): Memory CRUD + search + IQL + threads + scenes + context engine + wiki read.
/// - `full` (90 listed tools): everything listed, including code intelligence, skills, wiki write, dreams. Opt-in for compat.
/// - `dev` (41 tools): Memory + graph + collections + maintenance + introspection. Recommended for Cursor (cap ~40).
/// - `memory` (25 tools): Core memory CRUD + search + list only. For memory-only agents.
///
/// WIRE-02: absorbed dispatch-only names (the 2 API-04 aliases, 9 `code_*`
/// projections, and `memory_forget` listed in `brain`) remain callable when
/// their canonical listed tool is allowed in the active profile — see
/// `handlers::tools::absorbed_canonical`. The 11 names not listed elsewhere
/// are never returned by `tools/list` (`memory_forget` is listed only in
/// `brain`): the listed surface is what costs clients tool-schema tokens per
/// session (pre-WIRE-02 default `full` ≈ 23K tokens, report §3.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum McpProfile {
    /// Agent profile (42 tools) — memory + threads + scenes + context + wiki-read.
    /// Previous default since WIRE-02 (replaced by `brain`); opt back into the whole
    /// surface with `VANTADB_MCP_PROFILE=full`.
    Agent,
    /// Brain profile (16 listed tools) — compact cognitive surface (L0-L3 + `query_iql` + meta-tools + bugfix).
    /// Lists 16 tools while allowing execution of every known tool.
    #[default]
    Brain,
    /// Full profile (90 listed tools) — all listed base + extended families.
    /// The 9 absorbed `code_*` projections stay dispatch-only (WIRE-02).
    Full,
    /// Developer profile (41 tools) — memory, graph, collections, key maintenance, axioms.
    /// Recommended for Cursor (cap ~40 tools).
    Dev,
    /// Memory-only profile (25 tools) — core memory CRUD + search + IQL + collections + capabilities.
    Memory,
}

impl McpProfile {
    /// Stable profile name used in wire errors (`not in profile <name>`) and docs.
    pub const fn as_str(self) -> &'static str {
        match self {
            McpProfile::Agent => "agent",
            McpProfile::Brain => "brain",
            McpProfile::Full => "full",
            McpProfile::Dev => "dev",
            McpProfile::Memory => "memory",
        }
    }
}

impl std::str::FromStr for McpProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "agent" => Ok(McpProfile::Agent),
            "brain" => Ok(McpProfile::Brain),
            "full" => Ok(McpProfile::Full),
            "dev" => Ok(McpProfile::Dev),
            "memory" => Ok(McpProfile::Memory),
            other => Err(format!(
                "Invalid VANTADB_MCP_PROFILE: '{other}'. Valid values: agent, brain, full, dev, memory"
            )),
        }
    }
}

/// First `vanta-cli` release that ships the `brain` profile (FIND-626).
const MIN_BRAIN_PROFILE_VERSION: &str = "0.10.0";

/// Resolves `VANTADB_MCP_PROFILE`, warning (never failing the server) on a value
/// this build does not know.
///
/// Silently defaulting used to serve a different tool surface than the operator
/// asked for: `VANTADB_MCP_PROFILE=fll` served 16 listed tools instead of 90 with
/// no message at all, and a pre-`brain` build turned `brain` into `agent`
/// unnoticed. The parse error already names the value and lists the valid ones.
fn resolve_profile(raw: &str) -> McpProfile {
    let value = raw.trim();
    match value.parse::<McpProfile>() {
        Ok(profile) => profile,
        Err(reason) => {
            // Unreachable while this build ships `brain`; kept so an older build
            // says *why* the name it accepts is not honoured here.
            let hint = if value.eq_ignore_ascii_case("brain") {
                format!(" 'brain' requires vanta-cli >= {MIN_BRAIN_PROFILE_VERSION}.")
            } else {
                String::new()
            };
            tracing::warn!(
                "{};{hint} falling back to '{}'.",
                reason,
                McpProfile::default().as_str()
            );
            McpProfile::default()
        }
    }
}

/// Tuning knobs for the MCP server.
#[derive(Clone, Debug)]
pub struct McpConfig {
    /// Max concurrent requests (default: storage engine's max_blocking_threads).
    pub max_concurrency: usize,
    /// Max payload length for memory_put (default: 1 MB).
    pub max_payload_length: usize,
    /// Max key length (default: 512).
    pub max_key_length: usize,
    /// Max namespace length (default: 256).
    pub max_namespace_length: usize,
    /// Max vector dimension (default: 16384).
    pub max_vector_dim: usize,
    /// Max query length (default: 1 MB).
    pub max_query_length: usize,
    /// Per-request timeout (default: 60 s).
    pub request_timeout: Duration,
    /// Default limit for memory_list (default: 100).
    pub default_list_limit: usize,
    /// Max limit for memory_list (default: 10_000).
    pub max_list_limit: usize,
    /// Default top_k for search_memory (default: 10).
    pub default_top_k: usize,
    /// Max top_k for search_memory (default: 1000).
    pub max_top_k: usize,
    /// Max explicit `rrf_k` in search_memory.search_profile (default: 100).
    pub max_rrf_k: usize,
    /// Max explicit `candidate_k` in search_memory.search_profile (default: 10_000).
    pub max_candidate_k: usize,
    /// Max bytes for a single skill resource file in skill_files_write (default: 5 MB).
    pub max_skill_resource_bytes: usize,
    /// Max total bytes for a skill — content plus all resource files (default: 50 MB).
    pub max_skill_total_bytes: usize,
    /// Tool surface profile (default: Brain). Set via VANTADB_MCP_PROFILE env var.
    pub profile: McpProfile,
    /// Max tokens per embed_texts call (heuristic len/4, default 25k). Tunable to force truncation in tests.
    pub max_embed_tokens: usize,
    /// Max texts per embed_texts page (default 128). Pagination via `cursor` + `next_cursor`.
    pub max_embed_batch_size: usize,
    /// MCP-39: byte budget for one-shot list/search tool responses.
    /// Default 40 KB (80% of OpenCode's 50 KB cap; safe under Claude Code's
    /// 25k token limit ~100 KB). Tunable via `VANTADB_MCP_BYTE_BUDGET` env var.
    pub byte_budget: usize,
    /// MCP-39: floor for `byte_budget` (default 1 KB) — below this the
    /// envelope overhead alone would not fit and the clamp rejects.
    pub min_byte_budget: usize,
    /// MCP-39: ceiling for `byte_budget` (default 1 MB) — above this the
    /// server is asked to render responses larger than typical MCP clients
    /// can display.
    pub max_byte_budget: usize,
    /// VER-04: injection ACL for the memory surfaces (`memory_recall`,
    /// `context_assemble`) — namespace prefixes the recall may read from.
    /// Empty = allow-all (default, current behavior). Set via
    /// `VANTADB_MCP_INJECT_NAMESPACES` (comma-separated prefixes).
    pub injection_namespaces: Vec<String>,
    /// MGR-04: namespace prefixes classified as tainted — their content is
    /// never injected by default (skipped + audited as denied). Empty = none
    /// (default, current behavior). Set via
    /// `VANTADB_MCP_TAINTED_NAMESPACES` (comma-separated prefixes).
    pub injection_tainted: Vec<String>,
    /// MGR-04: explicit opt-in to inject tainted namespaces (default false;
    /// review workflows only — the ACL above still applies). Set via
    /// `VANTADB_MCP_INCLUDE_TAINTED` (`1`/`true`/`yes`).
    pub injection_include_tainted: bool,
    /// VER-04: injection-audit sink (append-only JSONL + rotation). `None`
    /// (default) disables audit. Set via `VANTADB_MCP_AUDIT_LOG`.
    pub audit: Option<std::sync::Arc<vantadb::audit::AuditLogger>>,
    /// FIND-684 (VB-3/VB-22): opt-in strict enforcement for `Brain` so
    /// `tools/call` only dispatches the 16 listed tools instead of every known tool.
    /// Set via `VANTADB_MCP_STRICT_PROFILE` (`1`/`true`/`yes`). Default `false`.
    pub strict_profile: bool,
    /// FIND-684 (VB-3/VB-22): optional explicit tool allowlist (comma-separated
    /// tool names via `VANTADB_MCP_ALLOW_TOOLS`). Empty = no extra allowlist;
    /// non-empty = both `tools/list` and `tools/call` reject any tool outside
    /// this set before side effects run.
    pub allow_tools: std::collections::HashSet<String>,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            max_concurrency: 32,
            max_payload_length: 1_048_576,
            max_key_length: 512,
            max_namespace_length: 256,
            max_vector_dim: 16_384,
            max_query_length: 1_048_576,
            request_timeout: Duration::from_secs(60),
            default_list_limit: 100,
            max_list_limit: 10_000,
            default_top_k: 10,
            max_top_k: 1000,
            max_rrf_k: 100,
            max_candidate_k: 10_000,
            max_skill_resource_bytes: 5_000_000,
            max_skill_total_bytes: 50_000_000,
            profile: McpProfile::default(),
            max_embed_tokens: 25_000,
            max_embed_batch_size: 128,
            byte_budget: 40 * 1024,
            min_byte_budget: 1024,
            max_byte_budget: 1024 * 1024,
            injection_namespaces: Vec::new(),
            injection_tainted: Vec::new(),
            injection_include_tainted: false,
            audit: None,
            strict_profile: false,
            allow_tools: std::collections::HashSet::new(),
        }
    }
}

impl McpConfig {
    /// Build from a StorageEngine, taking max_concurrency from it.
    /// Reads `VANTADB_MCP_PROFILE` env var for tool surface profile.
    /// Reads `VANTADB_MCP_BYTE_BUDGET` env var, clamped to
    /// `[min_byte_budget, max_byte_budget]`.
    pub fn from_storage(storage: &StorageEngine) -> Self {
        let profile = match std::env::var("VANTADB_MCP_PROFILE") {
            Ok(raw) => resolve_profile(&raw),
            Err(_) => McpProfile::default(),
        };
        let mut config = Self {
            max_concurrency: storage.config().max_blocking_threads,
            profile,
            ..Default::default()
        };
        if let Ok(raw) = std::env::var("VANTADB_MCP_BYTE_BUDGET") {
            if let Ok(parsed) = raw.parse::<usize>() {
                config.byte_budget = parsed.clamp(config.min_byte_budget, config.max_byte_budget);
            }
        }
        // VER-04: opt-in injection ACL (empty → allow-all).
        if let Ok(raw) = std::env::var("VANTADB_MCP_INJECT_NAMESPACES") {
            config.injection_namespaces = raw
                .split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
        }
        // MGR-04: tainted namespaces (trust gate; empty → none) + opt-in.
        if let Ok(raw) = std::env::var("VANTADB_MCP_TAINTED_NAMESPACES") {
            config.injection_tainted = raw
                .split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
        }
        if let Ok(raw) = std::env::var("VANTADB_MCP_INCLUDE_TAINTED") {
            config.injection_include_tainted = matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            );
        }
        // VER-04: opt-in injection audit (failed open → warn + disabled).
        if let Ok(path) = std::env::var("VANTADB_MCP_AUDIT_LOG") {
            config.audit = crate::governance::open_audit(&path);
        }
        if let Ok(raw) = std::env::var("VANTADB_MCP_STRICT_PROFILE") {
            config.strict_profile = matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            );
        }
        if let Ok(raw) = std::env::var("VANTADB_MCP_ALLOW_TOOLS") {
            config.allow_tools = raw
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
        }
        config
    }

    /// VER-04 + MGR-04: the injection policy derived from
    /// `injection_namespaces` (ACL; empty → allow-all) and
    /// `injection_tainted` (trust; empty → all trusted). Tainted namespaces
    /// are denied unless `injection_include_tainted` opts in.
    pub fn injection_policy(&self) -> vanta_memory::core::hooks::InjectionPolicy {
        vanta_memory::core::hooks::InjectionPolicy::from_parts(
            self.injection_namespaces.iter().cloned(),
            self.injection_tainted.iter().cloned(),
            self.injection_include_tainted,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_brain_parse_and_str() {
        use std::str::FromStr;
        assert_eq!(McpProfile::from_str("brain").unwrap(), McpProfile::Brain);
        assert_eq!(McpProfile::from_str("Brain").unwrap(), McpProfile::Brain);
        assert_eq!(McpProfile::Brain.as_str(), "brain");
    }

    #[test]
    fn unknown_profile_falls_back_to_default_instead_of_silently_differing() {
        // The env var is process-global and racy under nextest, so the pure
        // resolver is what gets pinned: a typo must land on the default, and a
        // valid (even padded/cased) value must be honoured exactly.
        assert_eq!(resolve_profile("fll"), McpProfile::default());
        assert_eq!(resolve_profile(""), McpProfile::default());
        assert_eq!(resolve_profile(" brain "), McpProfile::Brain);
        assert_eq!(resolve_profile("FULL"), McpProfile::Full);
        assert_eq!(resolve_profile("memory"), McpProfile::Memory);
    }

    #[test]
    fn injection_policy_composes_acl_and_trust() {
        let config = McpConfig {
            injection_namespaces: vec!["l1/mcp".into()],
            injection_tainted: vec!["l1/mcp/evil".into()],
            ..Default::default()
        };
        let policy = config.injection_policy();
        assert!(policy.allows("l1/mcp"));
        assert!(!policy.allows("l1/mcp/evil"), "tainted must not inject");
        assert!(!policy.allows("l1/other"), "ACL still applies");
        assert_eq!(
            policy.trust_class("l1/mcp/evil"),
            vanta_memory::core::hooks::TrustClass::Tainted
        );

        let opted_in = McpConfig {
            injection_include_tainted: true,
            ..config.clone()
        };
        assert!(opted_in.injection_policy().allows("l1/mcp/evil"));
        assert!(
            !config.injection_policy().allows("l1/mcp/evil"),
            "opt-in must not leak into the original config"
        );
    }
}
