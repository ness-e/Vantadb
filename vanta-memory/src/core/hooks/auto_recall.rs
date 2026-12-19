//! Auto-recall hook (MEM-18): injects relevant L1 memories + persona + scene
//! navigation into the agent context before it starts processing.
//!
//! Split (Vanta memory engine `auto-recall.ts` prompt-cache parity):
//! - [`RecallResult::prepend_context`] — L1 relevant memories, dynamic
//!   per-turn, prepended to the user prompt.
//! - [`RecallResult::append_system_context`] — persona + scene navigation +
//!   tools guide, stable across turns, appended to the system prompt so
//!   cache-friendly providers can reuse the region.
//!
//! Three recall modes ([`RecallMode`]): `keyword`, `embedding`, `hybrid`
//! (Vanta memory engine strategy names). Since MEM-47 the embedding/hybrid modes actually
//! run when the caller passes an [`crate::core::record::l1_writer::EmbedFn`]
//! hook AND the pool carries vectors (D38 dual-pool ranking): records with a
//! usable vector rank by cosine similarity, records without one keep the
//! keyword-overlap gate — a legacy record is never dropped. With the
//! `embed-local` feature compiled and a working `LocalOnnxProvider`
//! available, [`crate::core::record::L1DedupConfig::default`] now wires
//! `local_embedding_hook()` automatically (MEM-63 auto-on), so callers no
//! longer need to call `.with_local_provider()` explicitly. Without the
//! feature the call falls back to keyword overlap exactly as before MEM-47.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use vantadb::sdk::{AbstentionReason, Embedded, MemoryMetadata, ValidWindow};

use crate::core::abstractions::MemoryRecord;
use crate::core::conversation::sanitize_key;
use crate::core::persona::persona_generator::{get_persona, persona_namespace, PersonaError};
use crate::core::profile::profile_sync::{
    build_profile_isolation_scope, profile_namespace, read_scoped_persona, ProfileIsolation,
};
use crate::core::record::l1_reader::{
    cosine_similarity, is_active_record, l1_namespace, overlap_score,
    read_active_namespace_records_with, rrf_merge_scored, sdk_to_memory_record, significant_terms,
    usable_vector_filter, MIN_COSINE_SIMILARITY,
};
use crate::core::record::l1_writer::EmbedFn;
use crate::core::record::scoring::{composite_rank, CompositeScoring};
use crate::core::record::L1Error;
use crate::core::scene::scene_index::{list_scenes, scene_namespace, SceneError};
use crate::core::scene::scene_navigation::{generate_scene_navigation, strip_scene_navigation};

/// A single recalled L1 memory with its keyword-overlap score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecalledMemory {
    pub content: String,
    pub score: usize,
    /// Serialized `MemoryType` tag (`persona`, `episodic`, ...).
    #[serde(rename = "type")]
    pub memory_type: String,
    /// VER-04: source namespace the memory was read from (`l1/<session>`),
    /// for the surface injection audit. Empty on legacy payloads.
    #[serde(default)]
    pub source_namespace: String,
    /// VER-04: source record key inside [`Self::source_namespace`], for the
    /// surface injection audit. Empty on legacy payloads.
    #[serde(default)]
    pub source_key: String,
}

/// VER-04: governance summary of one recall pass — the namespaces that
/// actually fed the injection and the ones skipped by the ACL policy.
/// Denials are never silent: surfaces record them in the injection audit.
///
/// Both lists are bounded to [`Self::MAX_ENTRIES`]; when more namespaces were
/// involved the last slot degrades to [`Self::OVERFLOW_MARKER`] (the audit
/// stays bounded without pretending the list is complete).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RecallGovernance {
    /// Namespaces that contributed content (dedup; bounded).
    pub sources: Vec<String>,
    /// Namespaces skipped by the injection ACL (dedup; bounded).
    pub denied: Vec<String>,
}

impl RecallGovernance {
    /// Max entries kept per list (keeps audit events bounded).
    pub const MAX_ENTRIES: usize = 16;
    /// Marker replacing the last slot when more entries existed (bounded,
    /// never silent).
    pub const OVERFLOW_MARKER: &'static str = "…overflow";

    fn note(list: &mut Vec<String>, namespace: &str) {
        if list.iter().any(|ns| ns == namespace) {
            return;
        }
        if list.len() < Self::MAX_ENTRIES {
            list.push(namespace.to_string());
        } else if list.last().map(String::as_str) != Some(Self::OVERFLOW_MARKER) {
            // Saturated: keep the bound and mark the overflow (review F3).
            if let Some(last) = list.last_mut() {
                *last = Self::OVERFLOW_MARKER.to_string();
            }
        }
    }

    /// Record a namespace that contributed content to this injection.
    pub fn source(&mut self, namespace: &str) {
        Self::note(&mut self.sources, namespace);
    }

    /// Record a namespace denied by the ACL (skipped, never injected).
    pub fn deny(&mut self, namespace: &str) {
        Self::note(&mut self.denied, namespace);
    }
}

/// VER-04: opt-in injection ACL — an allowlist of namespace prefixes for the
/// surfaces that feed memory into model context (proxy `<vanta-memory>`
/// block, MCP recall/context tools, `mem: search`). An empty list allows
/// everything (today's behavior); anything not matched by a prefix is denied
/// (`deny fuera de scope`).
///
/// Content-trust class of a namespace (MGR-04 / MEMG-10).
///
/// `Trusted` is the default: content may be injected (subject to the ACL and
/// the injection budget). `Tainted` namespaces never feed a prompt by default
/// — hosts must opt in with `include_tainted` (e.g. review workflows). Gates
/// compose with AND and denials are reported through the recall governance
/// lists, never silently.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustClass {
    /// Namespace content may be injected (subject to ACL + budget).
    Trusted,
    /// Namespace content must not be injected unless explicitly opted in.
    Tainted,
}

/// Prefix semantics are boundary-aware: `l1/sess-1` allows `l1/sess-1` and
/// `l1/sess-1/...` but never `l1/sess-12`; a trailing `/` is tolerated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InjectionPolicy {
    allow_prefixes: Vec<String>,
    /// MGR-04: namespaces classified as tainted (never injected by default).
    tainted_prefixes: Vec<String>,
    /// MGR-04: explicit opt-in to inject tainted content (default `false`).
    include_tainted: bool,
}

impl InjectionPolicy {
    /// Allow every namespace (default; keeps existing behavior).
    pub fn allow_all() -> Self {
        Self::default()
    }

    /// Build from an operator-provided allowlist (blank/`/`-only entries are
    /// ignored; trailing `/` is stripped). Tainted list empty → behavior
    /// unchanged from VER-04.
    pub fn from_prefixes(prefixes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::from_parts(prefixes, std::iter::empty::<String>(), false)
    }

    /// Build from the full governance knobs: the ACL allowlist, the tainted
    /// namespace prefixes (MGR-04 trust class) and the tainted opt-in.
    ///
    /// Both prefix lists use the same boundary-aware matching and
    /// normalization as [`Self::from_prefixes`]. The gates compose with AND:
    /// to inject, a namespace must be ACL-allowed and trust-allowed (trusted,
    /// or tainted with `include_tainted`).
    pub fn from_parts(
        allow_prefixes: impl IntoIterator<Item = impl Into<String>>,
        tainted_prefixes: impl IntoIterator<Item = impl Into<String>>,
        include_tainted: bool,
    ) -> Self {
        Self {
            allow_prefixes: normalize_prefixes(allow_prefixes),
            tainted_prefixes: normalize_prefixes(tainted_prefixes),
            include_tainted,
        }
    }

    /// True when no ACL allowlist restriction is configured. A non-empty
    /// tainted list can still deny sources — use [`Self::allows`] for the
    /// composed decision.
    pub fn is_empty(&self) -> bool {
        self.allow_prefixes.is_empty()
    }

    /// MGR-04: the trust class declared for `namespace` (default `Trusted`).
    pub fn trust_class(&self, namespace: &str) -> TrustClass {
        if self.is_tainted(namespace) {
            TrustClass::Tainted
        } else {
            TrustClass::Trusted
        }
    }

    /// Whether `namespace` is inside the allowed scope: ACL allowlist AND
    /// trust (tainted sources need `include_tainted`). This is the single
    /// predicate every injection surface routes through (VER-04).
    pub fn allows(&self, namespace: &str) -> bool {
        let acl_ok = self.allow_prefixes.is_empty()
            || self
                .allow_prefixes
                .iter()
                .any(|prefix| prefix_matches(prefix, namespace));
        acl_ok && (self.include_tainted || !self.is_tainted(namespace))
    }

    fn is_tainted(&self, namespace: &str) -> bool {
        self.tainted_prefixes
            .iter()
            .any(|prefix| prefix_matches(prefix, namespace))
    }
}

/// Trim + strip trailing `/` + drop blanks (shared by every prefix list).
fn normalize_prefixes(prefixes: impl IntoIterator<Item = impl Into<String>>) -> Vec<String> {
    prefixes
        .into_iter()
        .map(Into::into)
        .map(|p| p.trim().trim_end_matches('/').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Boundary-aware prefix match: exact or `prefix/...` (never `prefixX`).
fn prefix_matches(prefix: &str, namespace: &str) -> bool {
    namespace == prefix
        || namespace
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Result of an auto-recall pass. `Ok(None)` from [`perform_auto_recall`]
/// means "nothing to inject" — callers must not build empty blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallResult {
    /// L1 relevant memories — dynamic per-turn, prepend to user prompt.
    pub prepend_context: Option<String>,
    /// Persona + scene navigation + tools guide — stable, append to system
    /// prompt (cacheable).
    pub append_system_context: Option<String>,
    /// Structured view of what was recalled (metrics / observability).
    pub recalled_memories: Vec<RecalledMemory>,
    /// Persona body loaded during recall (navigation stripped), if any.
    pub persona: Option<String>,
    /// Effective mode used (after degradation).
    pub effective_mode: RecallMode,
    /// VER-04: ACL/budget governance summary of this pass (sources fed,
    /// namespaces denied). Always populated; empty when nothing was read.
    pub governance: RecallGovernance,
}

/// Recall search mode. Names match Vanta memory engine `cfg.recall.strategy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallMode {
    /// Keyword overlap over persisted L1 records (LLM-free).
    Keyword,
    /// Embedding cosine similarity. Runs whenever the caller supplied an
    /// embedding hook AND the pool carries vectors (D38 dual-pool ranking).
    /// Without a hook, the call falls back to [`RecallMode::Keyword`] and a
    /// legacy record is never dropped (it still passes the keyword gate).
    /// With the `embed-local` feature compiled and a working
    /// `LocalOnnxProvider` available, [`crate::core::record::L1DedupConfig::default`]
    /// wires `local_embedding_hook()` automatically (MEM-63 auto-on), so
    /// callers no longer need `.with_local_provider()` for the dual-pool path
    /// to engage.
    Embedding,
    /// Keyword + embedding merged with RRF. Same auto-on rules as
    /// [`RecallMode::Embedding`] (D38 dual-pool keyword fallback preserved).
    Hybrid,
}

impl RecallMode {
    /// The mode actually executed after resource-based degradation. The
    /// embedding/hybrid strategies only "take" when the caller supplied an
    /// embedding hook (MEM-47) — otherwise they degrade to [`RecallMode::Keyword`].
    pub fn effective(self, embeddings_available: bool) -> Self {
        match self {
            Self::Keyword => Self::Keyword,
            Self::Embedding | Self::Hybrid if embeddings_available => self,
            Self::Embedding | Self::Hybrid => Self::Keyword,
        }
    }
}

/// Cross-session reach of the L1 recall pool (D22). `Session` replicates the
/// pre-MEM-40 behavior; `Agent`/`Team` widen it to other sessions whose
/// records carry a matching `agent_id` / `team_id`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallScope {
    /// Only the current session's L1 records.
    Session,
    /// Current session + other sessions of the same agent (default: memory
    /// accumulates across sessions of one agent, Vanta memory engine de-facto behavior,
    /// without its cross-agent leak).
    #[default]
    Agent,
    /// Current session + every session of the same team.
    Team,
}

/// Configuration for the auto-recall hook (Vanta memory engine `cfg.recall` subset).
///
/// `Eq` is intentionally absent (FIND-286): the opt-in record filters carry
/// `f32`/`f64` values (`min_confidence`, metadata), which are `PartialEq` only.
/// No caller uses this struct as a collection key.
#[derive(Debug, Clone, PartialEq)]
pub struct RecallConfig {
    /// Search strategy (default: hybrid, Vanta memory engine default).
    pub mode: RecallMode,
    /// Cross-session scope of the L1 recall pool (default: agent, D22).
    pub scope: RecallScope,
    /// Maximum memories injected per turn (Vanta memory engine `maxResults`, default 5).
    pub max_results: usize,
    /// Minimum shared-term score for a record to be recalled (analog of the
    /// Vanta memory engine BM25 `scoreThreshold`; our scores are overlap counts).
    pub min_overlap: usize,
    /// Per-memory char budget before truncation (Vanta memory engine `maxCharsPerMemory`).
    pub max_chars_per_memory: Option<usize>,
    /// Total char budget across all recalled lines (Vanta memory engine
    /// `maxTotalRecallChars`).
    pub max_total_recall_chars: Option<usize>,
    /// MEMG-11: opt-in — rank the L1 pool with the core hybrid search
    /// (BM25 text arm + HNSW vector arm + planner RRF) instead of the
    /// in-memory dual-pool (`significant_terms` + cosine + local RRF).
    /// Default `false`: the legacy path stays byte-identical (rollback =
    /// flip the flag back; dual-path migration).
    pub core_search: bool,
    /// FIND-305: opt-in sharing gate for cross-session recall. When `true`,
    /// every record read by the cross-session scan is checked against the
    /// sharing ACL ([`vantadb::sdk::Embedded::check_access`]) before it can be
    /// injected. Default `false`: the legacy path stays byte-identical
    /// (same rollback shape as [`Self::core_search`]).
    ///
    /// The principal resolved per record is the record's own `user_id` stamp
    /// (the L1 payload is the only place a principal exists on this path) plus
    /// its optional `agent_id`; records without `user_id` are not checked.
    /// Only an explicit deny on an available asset hides a record:
    /// `asset_not_available` (never shared) and unshareable ids keep it
    /// ([`vantadb::sdk::PermDecision::permits_bulk_read`]). The gate applies to
    /// the legacy cross-session scan ([`read_scoped_records`]); the
    /// `core_search` route is not gated (documented divergence).
    pub enforce_grants: bool,
    /// FIND-286 / SCH-04: opt-in confidence gate. When `Some(t)`, only records
    /// whose stored `confidence >= t` are recalled (finite, within `[0, 1]` —
    /// validated by the core, never clamped here). `None` = no filter: the
    /// default path is byte-identical.
    ///
    /// Applied by the **core** query (`MemoryListOptions` on the legacy path,
    /// `MemorySearchRequest` on the core path), not post-filtered here: the L1
    /// payload carries no `confidence` field (`l1_reader` decodes the envelope
    /// only), so the gate must run where the node metadata lives.
    pub min_confidence: Option<f32>,
    /// FIND-286 / SCH-03: valid-time point (unix ms). When `Some(t)`, only
    /// records whose validity window contains `t` are recalled
    /// (`valid_at_ms <= t < invalid_at_ms`, `None` end = open). `None` = no
    /// temporal filter (byte-identical default).
    ///
    /// **Intersected with FIND-277, not a time machine:** the recall read is
    /// current-only (`exclude_superseded: true`, forced by the reader), and the
    /// core applies that gate *before* the temporal one. A record whose
    /// validity already ended is dropped even if `t` falls inside its window.
    /// `as_of_ms` narrows the current-valid pool; it never resurrects history.
    pub as_of_ms: Option<u64>,
    /// FIND-286 / SCH-03: valid-time window overlap. When `Some(w)`, only
    /// records valid at some instant inside `[from_ms, to_ms)` are recalled.
    /// Boundary validation (`from_ms < to_ms`) belongs to the core request.
    /// `None` = no filter. Same FIND-277 intersection as [`Self::as_of_ms`]:
    /// the pool is current-only first.
    pub valid_window: Option<ValidWindow>,
    /// FIND-286: metadata filters (AND). Empty map = no filter (default).
    /// Same map the core `list`/`search` already evaluate against the record
    /// metadata (`src/sdk/search/page.rs`, `src/sdk/api/namespaces.rs`).
    pub filters: MemoryMetadata,
}

impl Default for RecallConfig {
    fn default() -> Self {
        Self {
            mode: RecallMode::Hybrid,
            scope: RecallScope::Agent,
            max_results: 5,
            min_overlap: 1,
            max_chars_per_memory: None,
            max_total_recall_chars: None,
            core_search: false,
            enforce_grants: false,
            min_confidence: None,
            as_of_ms: None,
            valid_window: None,
            filters: MemoryMetadata::new(),
        }
    }
}

/// Errors surfaced by the auto-recall hook.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RecallError {
    /// Underlying VantaDB storage error.
    #[error("vantadb: {0}")]
    Vanta(#[from] vantadb::error::Error),
    /// Persona layer failure.
    #[error("persona: {0}")]
    Persona(#[from] PersonaError),
    /// Scene index failure.
    #[error("scene: {0}")]
    Scene(#[from] SceneError),
    /// Profile sync failure (scoped persona read).
    #[error("profile: {0}")]
    Profile(#[from] crate::core::profile::ProfileSyncError),
    /// A persisted L1 record failed to deserialize (skipped upstream, but
    /// surfaced if the read itself cannot proceed).
    #[error("malformed l1 record payload: {0}")]
    MalformedRecord(String),
}

impl From<L1Error> for RecallError {
    fn from(err: L1Error) -> Self {
        match err {
            L1Error::Vanta(v) => Self::Vanta(v),
            L1Error::Serde(s) => Self::MalformedRecord(s.to_string()),
            // New-able L1Error variants (rollback receipts, erasure) surface as
            // malformed records here; the wildcard keeps this mapping
            // exhaustive as the enum grows.
            other => Self::MalformedRecord(other.to_string()),
        }
    }
}

/// Static guide appended to the stable context so the agent knows how to
/// retrieve deeper information when the injected snippets are not enough
/// (English rewrite of Vanta memory engine `MEMORY_TOOLS_GUIDE`; tool names land with the
/// MCP tools of MEM-19/20).
pub const MEMORY_TOOLS_GUIDE: &str = "<memory-tools-guide>\n\
When the memory snippets above are not enough to answer, actively search for more:\n\n\
- memory_search: structured memories (L1) — preferences, events, rules.\n\
- conversation_search: raw conversation (L0) — exact wording, timeline detail.\n\
- read_file (paths in the scene navigation): full picture of a located scene.\n\n\
Limit: at most 3 searches per turn combined. If nothing is found after 3 \
searches, the information is not in memory — answer with what you have.\n\
</memory-tools-guide>";

/// Run one auto-recall pass over an open embedded database.
///
/// Empty `user_text` skips the memory search but still injects persona and
/// scene navigation (engine parity). When neither memories nor persona nor
/// scenes yield content, returns `Ok(None)` — never an empty block.
///
/// Allow-all convenience wrapper over [`perform_auto_recall_governed`]
/// (existing callers keep their signature and behavior untouched).
pub fn perform_auto_recall(
    db: &Embedded,
    params: AutoRecallParams<'_>,
    embed: Option<&EmbedFn>,
) -> Result<Option<RecallResult>, RecallError> {
    perform_auto_recall_inner(db, params, embed, &InjectionPolicy::allow_all(), None)
}

/// VER-04: auto-recall with an explicit injection ACL. Sources whose
/// namespace is outside `policy` are skipped (never injected) and reported in
/// [`RecallResult::governance`] — denials are never silent.
pub fn perform_auto_recall_governed(
    db: &Embedded,
    params: AutoRecallParams<'_>,
    embed: Option<&EmbedFn>,
    policy: &InjectionPolicy,
) -> Result<Option<RecallResult>, RecallError> {
    perform_auto_recall_inner(db, params, embed, policy, None)
}

/// MEMG-21: auto-recall with **opt-in composite scoring** (recency +
/// relevance + importance).
///
/// Re-ranks the recall candidates of both routes (in-memory dual-pool and the
/// `core_search` hybrid path) before the `max_results` cut, using
/// [`crate::core::record::scoring`]: relevance is the existing pool/fused
/// score (min-max normalized), recency is MEMG-07's `retention_factor` and
/// importance is the record's declared `priority`. `now_ms` is injected for
/// determinism (the pure scoring is pinned by tests).
///
/// The other entry points keep the legacy ordering **byte-identical** (they
/// delegate with no scoring) — this is the opt-in surface (pre-mortem #2:
/// neutral defaults; no existing caller changes behavior).
pub fn perform_auto_recall_scored(
    db: &Embedded,
    params: AutoRecallParams<'_>,
    embed: Option<&EmbedFn>,
    policy: &InjectionPolicy,
    scoring: &CompositeScoring,
    now_ms: u64,
) -> Result<Option<RecallResult>, RecallError> {
    perform_auto_recall_inner(db, params, embed, policy, Some((scoring, now_ms)))
}

/// FIND-320: options of the unified trust-aware [`retrieve`] contract.
///
/// The default (`RetrieveOptions::default()`) is **byte-identical** to
/// [`perform_auto_recall_governed`]: legacy ordering and no abstention signal
/// (opt-in surface, MEMG-21 precedent — never move published recall numbers).
#[derive(Debug, Clone, Default)]
pub struct RetrieveOptions<'a> {
    /// MEMG-21 opt-in composite re-rank (recency + relevance + importance)
    /// with an injected `now_ms`. `None` keeps the legacy ordering.
    pub scoring: Option<(&'a CompositeScoring, u64)>,
    /// SCH-07 / ADR-0046 §D2 opt-in: emit the abstention signal when the
    /// composed pass recalls no L1 memory. Default `false` → `abstained` is
    /// always `false` and `abstention_reason` `None`.
    pub abstain: bool,
}

/// FIND-320: outcome of [`retrieve`] — the existing [`RecallResult`] plus the
/// SCH-07 abstention signal (`abstained` + `abstention_reason`, ADR-0046 §D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrieveOutcome {
    /// The recalled block, `None` when there was nothing to inject (same
    /// contract as [`perform_auto_recall_governed`]).
    pub result: Option<RecallResult>,
    /// `true` only when `options.abstain` was set and the composed retrieval
    /// recalled no L1 memory; always `false` under the default options.
    pub abstained: bool,
    /// Stable reason code ([`AbstentionReason`]) when `abstained`; `None`
    /// otherwise.
    pub abstention_reason: Option<AbstentionReason>,
}

/// FIND-320: unified, trust-aware retrieval contract.
///
/// Composes the layers that already exist instead of duplicating them:
/// - **trust** — `policy` ([`InjectionPolicy`]): namespace ACL + tainted
///   namespaces are skipped and reported in `governance.denied` (VER-04 /
///   MEMG-10);
/// - **freshness / filters** — `params.config` ([`RecallConfig`], FIND-286:
///   `min_confidence`, `as_of_ms`, `valid_window`, metadata `filters`);
/// - **conflict** — superseded L1 records ([`is_active_record`]) and
///   superseded ADRs (`is_adr_superseded` / `superseded_by`) are excluded by
///   the shared recall body on both routes (FIND-277, PI-2);
/// - **abstention** — opt-in via [`RetrieveOptions::abstain`], SCH-07 shape
///   (`abstained` + `abstention_reason`, ADR-0046 §D2). Abstention refers to
///   the memory hit set (`recalled_memories`), never to persona/scene
///   boilerplate; a deny-all pass still returns `Some` with the governance
///   payload.
///
/// Default options are byte-identical to [`perform_auto_recall_governed`];
/// `scoring` reproduces [`perform_auto_recall_scored`] (MEMG-21).
pub fn retrieve(
    db: &Embedded,
    params: AutoRecallParams<'_>,
    embed: Option<&EmbedFn>,
    policy: &InjectionPolicy,
    options: RetrieveOptions<'_>,
) -> Result<RetrieveOutcome, RecallError> {
    let result = perform_auto_recall_inner(db, params, embed, policy, options.scoring)?;
    let empty = result
        .as_ref()
        .is_none_or(|r| r.recalled_memories.is_empty());
    let abstained = options.abstain && empty;
    Ok(RetrieveOutcome {
        result,
        abstained,
        abstention_reason: abstained.then_some(AbstentionReason::NoCandidatesAboveThreshold),
    })
}

/// Shared body of the auto-recall entry points. `composite` is `None` for the
/// legacy (byte-identical) ordering and `Some((scoring, now_ms))` for the
/// MEMG-21 opt-in re-rank.
fn perform_auto_recall_inner(
    db: &Embedded,
    params: AutoRecallParams<'_>,
    embed: Option<&EmbedFn>,
    policy: &InjectionPolicy,
    composite: Option<(&CompositeScoring, u64)>,
) -> Result<Option<RecallResult>, RecallError> {
    let config = params.config;
    let isolation = params.isolation.unwrap_or_default();
    let mut governance = RecallGovernance::default();

    // ── L1 search (skipped on empty user text) ──
    let mut recalled = Vec::new();
    let mut semantic_ran = false;
    if !params.user_text.trim().is_empty() {
        if config.core_search {
            // MEMG-11: core hybrid path (BM25 + HNSW + RRF). Same ACL/scope
            // rules as the legacy path; see `search_records_core`.
            let (hits, used_semantic) = search_records_core(
                db,
                params.user_text,
                params.session_key,
                &isolation,
                &config,
                embed,
                policy,
                &mut governance,
                composite,
            )?;
            semantic_ran = used_semantic;
            recalled = hits;
        } else {
            // Own-session records are always visible (legacy records carry no
            // agent/team metadata and must not vanish when the scope widens).
            let mut records = Vec::new();
            let current_ns = l1_namespace(params.session_key);
            let list_filters = recall_list_filters(&config);
            if policy.allows(&current_ns) {
                // FIND-277: recall only reads current records — superseded
                // facts are audit lineage, never prompt context.
                // FIND-286: the opt-in core filters travel with the read.
                records =
                    read_active_namespace_records_with(db, &current_ns, list_filters.clone())?;
                if !records.is_empty() {
                    governance.source(&current_ns);
                }
            } else {
                governance.deny(&current_ns);
            }
            if config.scope != RecallScope::Session {
                records.extend(read_scoped_records(
                    db,
                    config.scope,
                    &isolation,
                    params.session_key,
                    policy,
                    &mut governance,
                    &list_filters,
                    config.enforce_grants,
                )?);
            }
            // PI-2 / MGR-23: Also include ADRs and conventions from dedicated namespaces
            for adr_ns in ["adr", "conventions", "architecture"] {
                if policy.allows(adr_ns) {
                    if let Ok(page) = db.list(
                        adr_ns,
                        // FIND-277: governance docs injected into context are
                        // current-only too (`is_adr_superseded` still covers
                        // metadata-level supersession signals downstream).
                        // FIND-286: the same opt-in filters apply, so a recall
                        // filtered by confidence/valid-time/metadata never
                        // injects a governance doc that fails the filter.
                        vantadb::sdk::MemoryListOptions {
                            exclude_superseded: true,
                            ..list_filters.clone()
                        },
                    ) {
                        for item in page.records {
                            let mem_rec = sdk_to_memory_record(item);
                            if !records.iter().any(|r| r.id == mem_rec.id) {
                                records.push(mem_rec);
                            }
                        }
                    }
                }
            }
            let (hits, used_semantic) =
                search_records(&records, params.user_text, &config, embed, composite);
            semantic_ran = used_semantic;
            recalled = hits;
        }
    }

    // ── L3 persona (scoped by team+agent via profile_sync) ──
    let scoped_ns = profile_namespace(&build_profile_isolation_scope(&isolation));
    let scoped = if policy.allows(&scoped_ns) {
        read_scoped_persona(db, &isolation)?
    } else {
        governance.deny(&scoped_ns);
        None
    };
    let session_persona_ns = persona_namespace(params.session_key);
    let persona_body = match scoped {
        Some(content) => {
            let body = strip_scene_navigation(&content).trim().to_string();
            let body = (!body.is_empty()).then_some(body);
            if body.is_some() {
                governance.source(&scoped_ns);
            }
            body
        }
        // Fallback: session-level persona written directly by MEM-15 without a
        // scope sync yet (ACL-checked like any other source).
        None => {
            if policy.allows(&session_persona_ns) {
                let body = get_persona(db, params.session_key)?
                    .map(|p| strip_scene_navigation(&p.content).trim().to_string())
                    .filter(|b| !b.is_empty());
                if body.is_some() {
                    governance.source(&session_persona_ns);
                }
                body
            } else {
                governance.deny(&session_persona_ns);
                None
            }
        }
    };

    // ── L2 scene navigation ──
    let scene_ns = scene_namespace(params.session_key);
    let entries = if policy.allows(&scene_ns) {
        let entries = list_scenes(db, params.session_key)?;
        if !entries.is_empty() {
            governance.source(&scene_ns);
        }
        entries
    } else {
        governance.deny(&scene_ns);
        Vec::new()
    };
    let navigation = (!entries.is_empty()).then(|| generate_scene_navigation(&entries));

    if recalled.is_empty() && persona_body.is_none() && navigation.is_none() {
        // Review F1: a deny-all pass still returns `Some` — the ACL denials
        // are the payload the surfaces audit. The context fields stay `None`
        // (wire-identical: callers replace `None` with their "no memories"
        // text / null envelope). `Ok(None)` remains reserved for a pass with
        // nothing to inject AND nothing denied (default allow-all path).
        if governance.denied.is_empty() {
            return Ok(None);
        }
    }

    // Dynamic part → prepend (user prompt); stable parts → append (system).
    let prepend_context = (!recalled.is_empty()).then(|| {
        format!(
            "<relevant-memories>\n{}\n</relevant-memories>",
            recalled
                .iter()
                .map(|m| m.line.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        )
    });

    let mut stable_parts: Vec<String> = Vec::new();
    if let Some(persona) = &persona_body {
        stable_parts.push(format!("<user-persona>\n{persona}\n</user-persona>"));
    }
    if let Some(nav) = &navigation {
        stable_parts.push(format!("<scene-navigation>\n{nav}\n</scene-navigation>"));
    }
    if !stable_parts.is_empty() || prepend_context.is_some() {
        stable_parts.push(MEMORY_TOOLS_GUIDE.to_string());
    }
    let append_system_context = (!stable_parts.is_empty()).then(|| stable_parts.join("\n\n"));

    Ok(Some(RecallResult {
        prepend_context,
        append_system_context,
        recalled_memories: recalled.into_iter().map(|m| m.memory).collect(),
        persona: persona_body,
        effective_mode: config.mode.effective(semantic_ran),
        governance,
    }))
}

/// MEMG-02: report the outcome of a recalled memory back to the store —
/// closes the recall → outcome → confidence loop.
///
/// Maps a [`RecalledMemory`] hit to the core
/// [`vantadb::Embedded::reinforce`] op using the identity the recall already
/// carries (`source_namespace` + `source_key`, VER-04). The host declares the
/// outcome explicitly ([`vantadb::ReinforceOutcome`]) — the engine never
/// infers it (no silent feedback). Policy (bump/decay/window) lives in the
/// core op; see `docs/api/scores.md` §Reinforcement.
///
/// `source_key` is sanitized with the same rule the L1 writer used for the
/// stored key (`sanitize_key`, `put_record`), so a hit round-trips to its
/// record. Errors with `InvalidInput` when the hit carries no source identity
/// (payload recalled before VER-04) instead of guessing namespace/key.
pub fn reinforce_recalled(
    db: &Embedded,
    recalled: &RecalledMemory,
    outcome: vantadb::ReinforceOutcome,
) -> Result<vantadb::MemoryRecord, L1Error> {
    if recalled.source_namespace.is_empty() || recalled.source_key.is_empty() {
        return Err(L1Error::Vanta(vantadb::Error::InvalidInput(
            "recalled memory carries no source identity (legacy payload) — cannot reinforce"
                .to_string(),
        )));
    }
    let key = sanitize_key(&recalled.source_key);
    Ok(db.reinforce(&recalled.source_namespace, &key, outcome)?)
}

/// Cross-session L1 records visible under the given scope (D22): every
/// `l1/*` namespace except the current session's, filtered by the record's
/// own `agent_id` / `team_id`. Records without the matching metadata are
/// invisible cross-session — they stay session-only (legacy fallback).
/// Namespaces outside the injection `policy` are skipped and reported in
/// `governance` (VER-04 ACL enforcement, never silent).
///
/// # ponytail: full scan of all `l1/*` namespaces per recall
/// O(#sessions + #records) via `list_namespaces`; fine at hundreds of
/// sessions. Upgrade path (plan stop-condition): sessions-per-agent index.
fn read_scoped_records(
    db: &Embedded,
    scope: RecallScope,
    isolation: &ProfileIsolation,
    current_session: &str,
    policy: &InjectionPolicy,
    governance: &mut RecallGovernance,
    filter: &vantadb::sdk::MemoryListOptions,
    enforce_grants: bool,
) -> Result<Vec<MemoryRecord>, RecallError> {
    let current_ns = l1_namespace(current_session);
    let mut out = Vec::new();
    for ns in db.list_namespaces()? {
        if !ns.starts_with("l1/") || ns == current_ns {
            continue;
        }
        if !policy.allows(&ns) {
            governance.deny(&ns);
            continue;
        }
        let mut contributed = false;
        // FIND-277: cross-session recall also reads current records only.
        // FIND-286: the opt-in core filters travel with the read.
        for record in read_active_namespace_records_with(db, &ns, filter.clone())? {
            let visible = match scope {
                RecallScope::Session => true,
                RecallScope::Agent => {
                    record.agent_id.as_deref() == Some(isolation.agent_id.as_str())
                }
                RecallScope::Team => record.team_id.as_deref() == Some(isolation.team_id.as_str()),
            };
            if !visible {
                continue;
            }
            // FIND-305: opt-in sharing gate (default off = byte-identical).
            if enforce_grants && !grant_allows(db, &ns, &record)? {
                governance.deny(&ns);
                continue;
            }
            out.push(record);
            contributed = true;
        }
        if contributed {
            governance.source(&ns);
        }
    }
    Ok(out)
}

/// FIND-305: sharing gate for one cross-session record.
///
/// The principal resolved is the record's own `user_id` stamp plus its
/// optional `agent_id` subject: the L1 payload is the only place a principal
/// exists on the recall path (no caller identity reaches it). A record without
/// `user_id` is not checked — there is nothing to resolve.
///
/// Only an explicit deny on an available asset hides the record
/// ([`vantadb::sdk::PermDecision::permits_bulk_read`]): never-shared records and
/// ids outside the sharing charset (v1 boundary) stay recallable, and a
/// boundary `Validation` error is "not shared", never a broken recall.
fn grant_allows(
    db: &Embedded,
    namespace: &str,
    record: &MemoryRecord,
) -> Result<bool, RecallError> {
    use vantadb::sdk::{AccessQuery, Action};

    let Some(user_id) = record.user_id.as_deref() else {
        return Ok(true);
    };
    // The addressable (and shareable) key is the sanitized storage key, not
    // the raw payload id: `l1_writer` stores records under `sanitize_key`.
    let asset_id = sanitize_key(&record.id);
    match db.check_access(AccessQuery {
        namespace,
        user_id,
        asset_id: &asset_id,
        action: Action::Read,
        agent_id: record.agent_id.as_deref(),
    }) {
        Ok(decision) => Ok(decision.permits_bulk_read()),
        Err(vantadb::error::Error::Validation { .. }) => Ok(true),
        Err(e) => Err(RecallError::Vanta(e)),
    }
}

/// FIND-286: the opt-in record filters of [`RecallConfig`] in the shape the
/// core `list` takes (`MemoryListOptions`). Empty defaults = the pre-FIND-286
/// read, byte for byte.
///
/// `MemoryListOptions::filters` is deprecated in the core SDK in favour of
/// `filter_ops` (operator-based); the recall surface still exposes the legacy
/// metadata map because that is the contract this finding names. Wiring
/// `filter_ops` is a separate capability, not a fix of this defect.
// `filters` is the deprecated field of the core options: the mapping is the
// whole point of this helper, so the lint is silenced here and nowhere else.
#[allow(deprecated)]
fn recall_list_filters(config: &RecallConfig) -> vantadb::sdk::MemoryListOptions {
    vantadb::sdk::MemoryListOptions {
        filters: config.filters.clone(),
        min_confidence: config.min_confidence,
        as_of_ms: config.as_of_ms,
        valid_window: config.valid_window,
        ..Default::default()
    }
}

/// Parameters of one auto-recall pass.
#[derive(Debug, Clone)]
pub struct AutoRecallParams<'a> {
    /// Raw user text of the current turn.
    pub user_text: &'a str,
    /// Session key whose L1 records / scenes are searched.
    pub session_key: &'a str,
    /// L2/L3 profile scope; defaults to team=default, agent=default.
    pub isolation: Option<ProfileIsolation>,
    /// Recall configuration.
    pub config: RecallConfig,
}

/// One scored + formatted recall hit (internal).
struct RecallHit {
    line: String,
    memory: RecalledMemory,
}

/// Whether the vector arm can contribute to this pool at all (FIND-928).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VectorArm {
    /// At least one record carries a vector this recall could rank by cosine.
    Available,
    /// The pool has no records: nothing to rank, by either arm.
    EmptyPool,
    /// The pool has records, none of them carries a usable vector.
    NoUsableVectors,
}

/// The recall's single "usable vector" predicate (D38), borrowed so the guard
/// costs no allocation. Same rule as [`usable_vector_filter`] — the owning
/// wrapper the read path uses — and `usable_vector_predicate_matches_filter`
/// pins the two together so they cannot drift into two sources of truth.
fn rankable_vector(record: &MemoryRecord) -> Option<&[f32]> {
    let vector = record.vector.as_deref()?;
    if vector.is_empty() || !vector.iter().any(|&x| x != 0.0) {
        return None;
    }
    Some(vector)
}

/// One allocation-free pass over the pool (FIND-928).
///
/// `Available` is a **necessary** condition for `semantic_ran`: the vector pool
/// is filled only from records that pass [`rankable_vector`], so an empty or
/// vector-less pool can never produce a semantic hit. Skipping the embedding
/// when it is not `Available` therefore cannot change the result — it only
/// avoids building a provider whose vector would be discarded.
fn vector_arm_state(records: &[MemoryRecord]) -> VectorArm {
    if records.is_empty() {
        return VectorArm::EmptyPool;
    }
    if records.iter().any(|r| rankable_vector(r).is_some()) {
        VectorArm::Available
    } else {
        VectorArm::NoUsableVectors
    }
}

/// D38 dual-pool search over L1 records (MEM-47): records WITH a usable
/// vector rank by cosine similarity against the embedded query; records
/// WITHOUT one keep the keyword-overlap gate — a legacy record is never
/// dropped just because it has no vector. Both pools fuse via reciprocal-rank
/// fusion so term counts and similarities never compete directly. Without an
/// embed hook (or with mode `Keyword`) this is byte-identical to the
/// pre-MEM-47 keyword path.
///
/// Returns `(hits, semantic_ran)` — `semantic_ran` reports whether vector
/// ranking actually contributed, keeping [`RecallMode::effective`] honest.
/// Note on scores: [`RecalledMemory::score`] stays the keyword-overlap count;
/// a record matched purely via similarity reports `0` there (its cosine lives
/// in the internal ranking only).
///
/// MEMG-21: when `composite` is `Some((scoring, now_ms))`, the ordered
/// candidates are re-ranked by the composite score (recency + relevance +
/// importance) before the `max_results` cut; with `None` the legacy order is
/// returned untouched (byte-identical).
fn search_records(
    records: &[MemoryRecord],
    query: &str,
    config: &RecallConfig,
    embed: Option<&EmbedFn>,
    composite: Option<(&CompositeScoring, u64)>,
) -> (Vec<RecallHit>, bool) {
    let terms = significant_terms(query);
    // FIND-928: do not construct the embedding provider when the pool cannot
    // rank by cosine. On this path building the provider is the whole cost
    // (measured: 1.9 s cold, 98.9 % of a cold recall) and the vector it
    // produces would be discarded — `semantic_ran` needs a non-empty vector
    // pool, which a pool without usable vectors can never fill.
    let arm = vector_arm_state(records);
    match arm {
        VectorArm::Available => {}
        // The two reasons are kept apart on purpose: an empty pool means
        // "nothing to rank", not "this store has no vectors". A caller whose
        // pool failed to load must not be able to hide behind the other line.
        VectorArm::EmptyPool => {
            tracing::debug!("recall: L1 pool is empty; embedding skipped (no records to rank)")
        }
        VectorArm::NoUsableVectors => tracing::debug!(
            records = records.len(),
            "recall: no record carries a usable vector; embedding skipped"
        ),
    }
    let query_vector = match (config.mode != RecallMode::Keyword, embed, arm) {
        (true, Some(hook), VectorArm::Available) => hook(query),
        _ => None,
    }
    .filter(|v| !v.is_empty() && v.iter().any(|&x| x != 0.0));
    if terms.is_empty() && query_vector.is_none() {
        return (Vec::new(), false);
    }

    // Partition into pools. A record whose stored vector mismatches the query
    // dimensions (or is zero-norm) falls back to keyword scoring like any
    // vector-free record.
    let min_overlap = config.min_overlap.max(1);
    let mut keyword_pool: Vec<(usize, &MemoryRecord)> = Vec::new();
    let mut vector_pool: Vec<(f32, &MemoryRecord)> = Vec::new();
    let mut priority_adrs: Vec<&MemoryRecord> = Vec::new();

    for record in records {
        // FIND-277: a superseded record never ranks — defense in depth that
        // also covers pools fed outside the active readers (e.g. the ADR
        // namespace `db.list` above or a caller-built record pool).
        if !is_active_record(record) {
            continue;
        }
        // PI-2 / MGR-23: ADR and convention prioritization / superseded exclusion
        if is_adr_record(record) {
            if is_adr_superseded(record) {
                // Superseded ADRs are never recalled into agent context
                continue;
            }
            if adr_matches_query(record, query) {
                priority_adrs.push(record);
                continue;
            }
        }

        let semantic_score = match (rankable_vector(record), &query_vector) {
            (Some(record_vector), Some(query_vec)) => cosine_similarity(record_vector, query_vec),
            _ => None,
        };
        match semantic_score {
            Some(sim) if sim >= MIN_COSINE_SIMILARITY => vector_pool.push((sim, record)),
            _ => {
                let score = overlap_score(&record.content, query);
                if score >= min_overlap {
                    keyword_pool.push((score, record));
                }
            }
        }
    }
    keyword_pool.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.updated_at.cmp(&a.1.updated_at))
    });
    vector_pool.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| b.1.updated_at.cmp(&a.1.updated_at))
    });

    let semantic_ran = !vector_pool.is_empty();
    // Candidates in the legacy relevance order, paired with their raw
    // relevance (overlap count, cosine, or fused RRF when both arms
    // contribute). With `composite: None` the legacy order is returned
    // untouched; MEMG-21 re-ranks on the paired signals.
    let candidates: Vec<(&MemoryRecord, f64)> = if !semantic_ran {
        keyword_pool
            .iter()
            .map(|(score, r)| (*r, *score as f64))
            .collect()
    } else if keyword_pool.is_empty() {
        vector_pool
            .iter()
            .map(|(sim, r)| (*r, f64::from(*sim)))
            .collect()
    } else {
        let keyword_ids: Vec<String> = keyword_pool.iter().map(|(_, r)| r.id.clone()).collect();
        let vector_ids: Vec<String> = vector_pool.iter().map(|(_, r)| r.id.clone()).collect();
        rrf_merge_scored(&keyword_ids, &vector_ids, usize::MAX)
            .into_iter()
            .filter_map(|(id, fused)| {
                records
                    .iter()
                    .find(|r| r.id == id)
                    .map(|r| (r, f64::from(fused)))
            })
            .collect()
    };
    let mut ordered: Vec<&MemoryRecord> = Vec::new();
    ordered.extend(priority_adrs);
    match composite {
        None => ordered.extend(candidates.into_iter().map(|(record, _)| record)),
        Some((scoring, now_ms)) => {
            let ranked_indices = composite_rank(&candidates, scoring, now_ms);
            for idx in ranked_indices {
                ordered.push(candidates[idx].0);
            }
        }
    };

    let hits: Vec<RecallHit> = ordered
        .into_iter()
        .take(config.max_results)
        .map(|record| {
            let line = format_memory_line(record);
            let memory_type = if is_adr_record(record) {
                "adr".to_string()
            } else {
                let mt = serde_json::to_string(&record.memory_type)
                    .unwrap_or_else(|_| "\"unknown\"".to_string());
                mt.trim_matches('"').to_string()
            };
            let content = line
                .split_once("] ")
                .map(|(_, rest)| rest.to_string())
                .unwrap_or_else(|| line.clone());
            RecallHit {
                line,
                memory: RecalledMemory {
                    content,
                    score: keyword_pool
                        .iter()
                        .find(|(_, r)| r.id == record.id)
                        .map_or(100, |(score, _)| *score),
                    memory_type,
                    // VER-04: source identity for the surface injection audit.
                    source_namespace: l1_namespace(&record.session_key),
                    source_key: record.id.clone(),
                },
            }
        })
        .collect();

    // Budget operates on lines; re-pair the surviving lines with their
    // structured payloads by position.
    let budgeted_lines = apply_recall_budget(hits.iter().map(|h| h.line.clone()).collect(), config);
    let budgeted = budgeted_lines
        .into_iter()
        .zip(hits)
        .map(|(line, mut hit)| {
            hit.memory.content = line
                .split_once("] ")
                .map(|(_, rest)| rest.to_string())
                .unwrap_or_else(|| line.clone());
            hit.line = line;
            hit
        })
        .collect();
    (budgeted, semantic_ran)
}

/// Helper to detect if a record represents an ADR or architecture convention.
fn is_adr_record(r: &MemoryRecord) -> bool {
    if let Some(cat) = r.metadata.get("category").and_then(|v| v.as_str()) {
        if cat == "adr" || cat == "convention" {
            return true;
        }
    }
    r.content.starts_with("[ADR:") || r.metadata.get("decision_id").is_some()
}

/// Helper to detect if an ADR has been superseded.
fn is_adr_superseded(r: &MemoryRecord) -> bool {
    if r.superseded_by.is_some() {
        return true;
    }
    if let Some(status) = r.metadata.get("status").and_then(|v| v.as_str()) {
        if status.eq_ignore_ascii_case("superseded") {
            return true;
        }
    }
    if let Some(by) = r.metadata.get("superseded_by").and_then(|v| v.as_str()) {
        if !by.is_empty() {
            return true;
        }
    }
    false
}

/// Helper to check if an ADR matches the query or touched modules.
fn adr_matches_query(r: &MemoryRecord, query: &str) -> bool {
    let q = query.to_lowercase();
    if let Some(mods) = r.metadata.get("modules").and_then(|v| v.as_array()) {
        for m in mods {
            if let Some(m_str) = m.as_str() {
                if !m_str.is_empty() && q.contains(&m_str.to_lowercase()) {
                    return true;
                }
            }
        }
    }
    if let Some(did) = r.metadata.get("decision_id").and_then(|v| v.as_str()) {
        if !did.is_empty() && q.contains(&did.to_lowercase()) {
            return true;
        }
    }
    if let Some(ctx) = r.metadata.get("context").and_then(|v| v.as_str()) {
        if !ctx.is_empty() && q.contains(&ctx.to_lowercase()) {
            return true;
        }
    }
    if let Some(dec) = r.metadata.get("decision").and_then(|v| v.as_str()) {
        if !dec.is_empty() && q.contains(&dec.to_lowercase()) {
            return true;
        }
    }
    overlap_score(&r.content, query) > 0
}

/// MEMG-11: rank the L1 pool with the core hybrid search — BM25 text arm
/// (every record, vector or not: the D38 "a legacy record is never dropped"
/// promise rides the text arm), HNSW vector arm (records with a usable
/// vector) and the planner's RRF fusion. Same ACL/scope rules as the legacy
/// path: the current session namespace plus, when the scope widens, every
/// `l1/*` namespace allowed by the policy (cross-session hits are filtered by
/// the record's own `agent_id`/`team_id`, D22). Quarantined records never
/// surface (`include_quarantined: false`, SCH-05).
///
/// Documented divergences from the legacy path:
/// - the text arm always runs (even in `Embedding` mode) — it carries the D38
///   "a vectorless record is never dropped" promise; `mode` only controls
///   whether the embedding arm is attempted, so the core route is hybrid;
/// - `min_overlap` is not applied (BM25 relevance replaces the keyword-overlap
///   gate; post-filtering by `significant_terms` would drop stemmed/stopword
///   BM25 matches);
/// - cross-namespace merging orders by `hit.score` (an RRF *intra*-namespace
///   score) — approximate across namespaces, where the legacy path scored the
///   global pool in one pass;
/// - `semantic_ran` reports whether the embedding arm was *executed*
///   (non-empty query vector) — the core route decides internally whether it
///   contributed candidates, so `effective_mode` reflects the declared mode
///   whenever a hook produced a vector.
#[allow(clippy::too_many_arguments)]
fn search_records_core(
    db: &Embedded,
    user_text: &str,
    session_key: &str,
    isolation: &ProfileIsolation,
    config: &RecallConfig,
    embed: Option<&EmbedFn>,
    policy: &InjectionPolicy,
    governance: &mut RecallGovernance,
    composite: Option<(&CompositeScoring, u64)>,
) -> Result<(Vec<RecallHit>, bool), RecallError> {
    use vantadb::sdk::{MemorySearchRequest, SearchProfileConfig, SearchProfileMode};

    // FIND-928: the guard `search_records` applies has no counterpart here on
    // purpose. The core path's pool is the engine's index, not a slice the
    // recall already holds, so "does any record carry a usable vector?" would
    // cost a search per namespace — the very work this call is about to do.
    // It stays unguarded (the MCP handler runs `core_search: false`, so the
    // live recall takes the guarded path).
    let query_vector = match (config.mode != RecallMode::Keyword, embed) {
        (true, Some(hook)) => hook(user_text),
        _ => None,
    }
    .filter(|v| !v.is_empty() && v.iter().any(|&x| x != 0.0));
    let semantic_ran = query_vector.is_some();
    // The text arm always runs when there is text: it carries the D38 "a
    // vectorless record is never dropped" promise on the core path. `mode`
    // only controls whether the embedding arm is attempted, so the core route
    // is always hybrid text+vector — same intent as the legacy dual-pool,
    // which also kept the keyword pool in Embedding mode (documented
    // divergence: the core route never drops the text arm).
    let text_query = Some(user_text.trim().to_string()).filter(|t| !t.is_empty());

    let current_ns = l1_namespace(session_key);
    let mut namespaces = vec![current_ns.clone()];
    if config.scope != RecallScope::Session {
        for ns in db.list_namespaces()? {
            if ns.starts_with("l1/") && ns != current_ns {
                namespaces.push(ns);
            }
        }
    }

    // Per-namespace candidate budget leaves room for the cross-namespace
    // merge; the final take is `max_results`.
    let per_ns_k = config.max_results.saturating_mul(4).max(1);

    let mut merged: Vec<(f32, MemoryRecord, String)> = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for ns in namespaces {
        if !policy.allows(&ns) {
            governance.deny(&ns);
            continue;
        }
        let request = MemorySearchRequest {
            namespace: ns.clone(),
            query_vector: query_vector.clone().unwrap_or_default(),
            text_query: text_query.clone(),
            top_k: per_ns_k,
            search_profile: Some(SearchProfileConfig {
                mode: SearchProfileMode::Hybrid,
                ..Default::default()
            }),
            include_quarantined: false,
            // FIND-277: engine-invalidated records never rank (node
            // `superseded_by` + `invalid_at_ms <= now`). Payload-level
            // supersession — how L1 marks contradicted facts — is checked
            // after deserialization below.
            exclude_superseded: true,
            // FIND-286: the four opt-in core filters. The core evaluates them
            // at final assembly (ranking untouched); defaults are no-ops.
            min_confidence: config.min_confidence,
            as_of_ms: config.as_of_ms,
            valid_window: config.valid_window,
            filters: config.filters.clone(),
            ..Default::default()
        };
        let hits = db.search(request)?;
        let mut contributed = false;
        for hit in hits {
            let Ok(mut record) = serde_json::from_str::<MemoryRecord>(&hit.record.payload) else {
                tracing::debug!(key = %hit.record.key, "l1 record failed to deserialize; skipped");
                continue;
            };
            // FIND-277: L1 supersession lives inside the payload — the engine
            // never sees the pointer, so the decoded field gates here.
            if !is_active_record(&record) {
                continue;
            }
            // Cross-session visibility (D22): own-session records are always
            // visible; other namespaces need the matching agent/team stamp.
            if ns != current_ns {
                let visible = match config.scope {
                    RecallScope::Session => false,
                    RecallScope::Agent => {
                        record.agent_id.as_deref() == Some(isolation.agent_id.as_str())
                    }
                    RecallScope::Team => {
                        record.team_id.as_deref() == Some(isolation.team_id.as_str())
                    }
                };
                if !visible {
                    continue;
                }
            }
            record.vector = usable_vector_filter(hit.record.vector.as_deref());
            let identity = (ns.clone(), hit.record.key.clone());
            if seen.insert(identity) {
                merged.push((hit.score, record, ns.clone()));
                contributed = true;
            }
        }
        if contributed {
            governance.source(&ns);
        }
    }

    merged.sort_by(|a, b| b.0.total_cmp(&a.0));
    // MEMG-21: opt-in composite re-rank before the `max_results` cut. Raw
    // relevance = the core hit score (an intra-namespace RRF score —
    // approximate across namespaces, the same documented divergence as the
    // legacy route).
    let order: Vec<usize> = match composite {
        None => (0..merged.len()).collect(),
        Some((scoring, now_ms)) => {
            let candidates: Vec<(&MemoryRecord, f64)> = merged
                .iter()
                .map(|(score, record, _)| (record, f64::from(*score)))
                .collect();
            composite_rank(&candidates, scoring, now_ms)
        }
    };
    let hits: Vec<RecallHit> = order
        .into_iter()
        .take(config.max_results)
        .map(|idx| {
            let (_, record, ns) = &merged[idx];
            let line = format_memory_line(record);
            let memory_type = serde_json::to_string(&record.memory_type)
                .unwrap_or_else(|_| "\"unknown\"".to_string());
            let memory_type = memory_type.trim_matches('"').to_string();
            let content = line
                .split_once("] ")
                .map(|(_, rest)| rest.to_string())
                .unwrap_or_else(|| line.clone());
            RecallHit {
                line,
                memory: RecalledMemory {
                    content,
                    // `score` stays the keyword-overlap count (legacy shape);
                    // a record matched purely via similarity reports 0.
                    score: overlap_score(&record.content, user_text),
                    memory_type,
                    // The queried namespace is where the record actually
                    // lives (source identity for the VER-04 audit + MEMG-02
                    // reinforcement round-trip).
                    source_namespace: ns.clone(),
                    source_key: record.id.clone(),
                },
            }
        })
        .collect();

    // Same line-budget pass as the legacy path.
    let budgeted_lines = apply_recall_budget(hits.iter().map(|h| h.line.clone()).collect(), config);
    let budgeted = budgeted_lines
        .into_iter()
        .zip(hits)
        .map(|(line, mut hit)| {
            hit.memory.content = line
                .split_once("] ")
                .map(|(_, rest)| rest.to_string())
                .unwrap_or_else(|| line.clone());
            hit.line = line;
            hit
        })
        .collect();
    Ok((budgeted, semantic_ran))
}

/// Format one record as a rich natural-language line (Vanta memory engine
/// `formatMemoryLine`): `- [type|scene] content (activity time: ...)`.
fn format_memory_line(record: &MemoryRecord) -> String {
    let memory_type =
        serde_json::to_string(&record.memory_type).unwrap_or_else(|_| "\"unknown\"".to_string());
    let memory_type = memory_type.trim_matches('"');
    let tag = if record.scene_name.is_empty() {
        memory_type.to_string()
    } else {
        format!("{memory_type}|{}", record.scene_name)
    };
    let mut line = format!("- [{tag}] {}", record.content);

    let start = metadata_time(record, "activity_start_time");
    let end = metadata_time(record, "activity_end_time");
    let point = record.timestamps.first();
    if let (Some(s), Some(e)) = (&start, &end) {
        line.push_str(&format!(" (activity time: {s} ~ {e})"));
    } else if let Some(s) = &start {
        line.push_str(&format!(" (activity time: from {s})"));
    } else if let Some(e) = &end {
        line.push_str(&format!(" (activity time: until {e})"));
    } else if let Some(p) = point {
        line.push_str(&format!(" (activity time: {p})"));
    }
    line
}

/// Read an ISO-ish timestamp field out of the record metadata, if present.
fn metadata_time(record: &MemoryRecord, key: &str) -> Option<String> {
    record
        .metadata
        .get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

const MIN_TRUNCATED_LINE_CHARS: usize = 40;
const TRUNCATION_SUFFIX: &str = "...";

/// Apply the per-memory and total char budgets (Vanta memory engine `applyRecallBudget`):
/// truncate lines to `max_chars_per_memory`, then drop/truncate to fit
/// `max_total_recall_chars`. Char-boundary-safe (Rust `char`s are code
/// points, matching Vanta memory engine's surrogate-pair-safe slicing).
fn apply_recall_budget(lines: Vec<String>, config: &RecallConfig) -> Vec<String> {
    let per_memory = normalize_budget(config.max_chars_per_memory);
    let total = normalize_budget(config.max_total_recall_chars);
    if per_memory.is_none() && total.is_none() {
        return lines;
    }

    let mut budgeted: Vec<String> = Vec::with_capacity(lines.len());
    let mut used = 0usize;
    for line in lines {
        let bounded = per_memory.map_or_else(|| line.clone(), |max| truncate_line(&line, max));
        let Some(total_max) = total else {
            budgeted.push(bounded);
            continue;
        };
        let separator = usize::from(!budgeted.is_empty());
        let remaining = total_max.saturating_sub(used + separator);
        if remaining == 0 {
            break;
        }
        if bounded.chars().count() > remaining {
            if remaining >= MIN_TRUNCATED_LINE_CHARS {
                let fitted = truncate_line(&bounded, remaining);
                budgeted.push(fitted);
            }
            break;
        }
        used += separator + bounded.chars().count();
        budgeted.push(bounded);
    }
    budgeted
}

/// `None` for missing/non-positive budgets (Vanta memory engine `normalizeBudgetLimit`).
fn normalize_budget(value: Option<usize>) -> Option<usize> {
    value.filter(|v| *v > 0)
}

/// Truncate to `max_chars` code points, appending the suffix when it fits.
/// Consolidated in `utils::text_utils` (MEM-19); kept as a thin alias so the
/// two internal call sites stay readable.
fn truncate_line(line: &str, max_chars: usize) -> String {
    crate::utils::text_utils::truncate_with_suffix(line, max_chars, TRUNCATION_SUFFIX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::abstractions::{MemoryRecord, MemoryType};
    use std::sync::Arc;

    fn record(id: &str, content: &str, updated: &str) -> MemoryRecord {
        MemoryRecord {
            id: id.into(),
            content: content.into(),
            memory_type: MemoryType::Persona,
            priority: 80,
            scene_name: "ui-setup".into(),
            source_message_ids: vec![],
            metadata: serde_json::Value::Null,
            timestamps: vec![],
            created_at: updated.into(),
            updated_at: updated.into(),
            version: 1,
            session_key: "sk".into(),
            session_id: "".into(),
            task_id: None,
            team_id: None,
            user_id: None,
            agent_id: None,
            vector: None,
            heat: 0,
            superseded_by: None,
        }
    }

    #[test]
    fn modes_degrade_to_keyword_without_embedding_resources() {
        assert_eq!(RecallMode::Keyword.effective(false), RecallMode::Keyword);
        assert_eq!(RecallMode::Embedding.effective(false), RecallMode::Keyword);
        assert_eq!(RecallMode::Hybrid.effective(false), RecallMode::Keyword);
        // With an embedding hook the declared modes actually run (MEM-47).
        assert_eq!(RecallMode::Embedding.effective(true), RecallMode::Embedding);
        assert_eq!(RecallMode::Hybrid.effective(true), RecallMode::Hybrid);
    }

    #[test]
    fn injection_policy_empty_allows_everything() {
        let policy = InjectionPolicy::allow_all();
        assert!(policy.is_empty());
        assert!(policy.allows("l1/anything"));
        assert!(policy.allows("persona/x"));
        assert!(policy.allows(""));
    }

    #[test]
    fn injection_policy_prefix_boundaries_are_exact() {
        let policy = InjectionPolicy::from_prefixes(["l1/sess-1", "persona/", " scene/s1 "]);
        assert!(policy.allows("l1/sess-1"));
        assert!(policy.allows("l1/sess-1/sub"));
        assert!(
            !policy.allows("l1/sess-12"),
            "prefix must respect the / boundary"
        );
        assert!(policy.allows("persona/anything"), "trailing / is tolerated");
        assert!(policy.allows("scene/s1"), "surrounding blanks are trimmed");
        assert!(!policy.allows("scene/s10"));
        assert!(!policy.allows("l1/sess-2"));
    }

    #[test]
    fn injection_policy_ignores_blank_entries() {
        let policy = InjectionPolicy::from_prefixes(["", "  ", "/"]);
        assert!(policy.is_empty(), "blank prefixes must not restrict");
        assert!(policy.allows("l1/x"));
    }

    #[test]
    fn injection_policy_tainted_namespaces_are_denied_by_default() {
        let policy = InjectionPolicy::from_parts(std::iter::empty::<String>(), ["l1/evil"], false);
        assert!(
            !policy.allows("l1/evil"),
            "tainted must not inject by default"
        );
        assert!(
            !policy.allows("l1/evil/sub"),
            "tainted prefix covers subtree"
        );
        assert!(policy.allows("l1/evilish"), "prefix boundary must be exact");
        assert!(policy.allows("l1/ok"), "trusted namespaces are unaffected");
    }

    #[test]
    fn injection_policy_include_tainted_opts_back_in() {
        let policy = InjectionPolicy::from_parts(std::iter::empty::<String>(), ["l1/evil"], true);
        assert!(
            policy.allows("l1/evil"),
            "explicit opt-in re-allows tainted"
        );
        assert!(policy.allows("l1/ok"));
    }

    #[test]
    fn injection_policy_trust_class_reports_the_namespace_class() {
        let policy =
            InjectionPolicy::from_parts(std::iter::empty::<String>(), ["scene/review"], false);
        assert_eq!(policy.trust_class("scene/review"), TrustClass::Tainted);
        assert_eq!(policy.trust_class("scene/review/sub"), TrustClass::Tainted);
        assert_eq!(policy.trust_class("scene/review2"), TrustClass::Trusted);
        assert_eq!(policy.trust_class("l1/ok"), TrustClass::Trusted);
        assert_eq!(
            InjectionPolicy::allow_all().trust_class("anything"),
            TrustClass::Trusted
        );
    }

    #[test]
    fn injection_policy_from_prefixes_equals_from_parts_defaults() {
        let prefixes = ["l1/sess-1", " persona/x "];
        let legacy = InjectionPolicy::from_prefixes(prefixes);
        let parts = InjectionPolicy::from_parts(prefixes, std::iter::empty::<String>(), false);
        assert_eq!(
            legacy, parts,
            "tainted-less from_parts must be byte-identical"
        );
        assert_eq!(legacy.is_empty(), parts.is_empty());
    }

    #[test]
    fn injection_policy_acl_and_trust_gates_are_independent() {
        // ACL allows l1/a but it is tainted → denied (AND of both gates).
        let policy = InjectionPolicy::from_parts(["l1/a"], ["l1/a"], false);
        assert!(!policy.allows("l1/a"));
        assert!(
            !policy.allows("l1/b"),
            "outside the ACL is denied as before"
        );
        // include_tainted lifts the trust gate; the ACL gate still applies.
        let policy = InjectionPolicy::from_parts(["l1/a"], ["l1/a"], true);
        assert!(policy.allows("l1/a"));
        assert!(!policy.allows("l1/b"));
    }

    #[test]
    fn injection_policy_ignores_blank_tainted_entries() {
        let policy =
            InjectionPolicy::from_parts(std::iter::empty::<String>(), ["", " ", "/"], false);
        assert_eq!(policy, InjectionPolicy::allow_all());
        assert!(policy.allows("l1/x"));
    }

    #[test]
    fn recall_governance_bounds_lists_and_marks_overflow() {
        let mut governance = RecallGovernance::default();
        for i in 0..(RecallGovernance::MAX_ENTRIES + 5) {
            governance.deny(&format!("l1/s{i}"));
        }
        assert_eq!(governance.denied.len(), RecallGovernance::MAX_ENTRIES);
        assert_eq!(
            governance.denied.last().map(String::as_str),
            Some(RecallGovernance::OVERFLOW_MARKER),
            "saturation must be visible, not silent"
        );
        // Duplicates neither grow the list nor disturb the marker.
        governance.deny("l1/s0");
        assert_eq!(governance.denied.len(), RecallGovernance::MAX_ENTRIES);
    }

    #[test]
    fn formats_type_scene_and_activity_range() {
        let mut r = record("m1", "planned the trip", "2026-08-20T10:00:00Z");
        r.metadata = serde_json::json!({
            "activity_start_time": "2026-05-01",
            "activity_end_time": "2026-05-10"
        });
        let line = format_memory_line(&r);
        assert!(line.starts_with("- [persona|ui-setup] planned the trip"));
        assert!(line.contains("(activity time: 2026-05-01 ~ 2026-05-10)"));
    }

    #[test]
    fn falls_back_to_point_timestamp_when_no_range() {
        let mut r = record("m1", "worked late", "2026-08-20T10:00:00Z");
        r.timestamps = vec!["2026-03-01T14:30:00Z".into()];
        let line = format_memory_line(&r);
        assert!(line.contains("(activity time: 2026-03-01T14:30:00Z)"));
    }

    #[test]
    fn truncation_is_char_boundary_safe_and_appends_suffix() {
        let line = "áéíóú".repeat(20);
        let cut = truncate_line(&line, 12);
        assert_eq!(cut.chars().count(), 12);
        assert!(cut.ends_with(TRUNCATION_SUFFIX));
        assert_eq!(truncate_line("short", 12), "short");
    }

    #[test]
    fn total_budget_truncates_then_drops() {
        let config = RecallConfig {
            max_total_recall_chars: Some(60),
            ..RecallConfig::default()
        };
        let lines: Vec<String> = (0..5)
            .map(|i| format!("- [t] item{i} {}", "x".repeat(25)))
            .collect();
        let out = apply_recall_budget(lines, &config);
        let used: usize = out.iter().map(|l| l.chars().count()).sum::<usize>() + out.len() - 1;
        assert!(used <= 60);
        assert!(out.len() < 5);
    }

    #[test]
    fn no_budget_is_passthrough() {
        let lines = vec!["a".into(), "b".into()];
        assert_eq!(
            apply_recall_budget(lines.clone(), &RecallConfig::default()),
            lines
        );
    }

    // ── MEMG-21: composite scoring (opt-in) ──

    /// Episodic fixture with explicit priority (composite signals: 7d
    /// half-life ages the record; priority is the importance input).
    fn aged(id: &str, content: &str, updated: &str, priority: i32) -> MemoryRecord {
        let mut r = record(id, content, updated);
        r.memory_type = MemoryType::Episodic;
        r.priority = priority;
        r
    }

    fn hit_ids(hits: &[RecallHit]) -> Vec<String> {
        hits.iter().map(|h| h.memory.source_key.clone()).collect()
    }

    #[test]
    fn search_records_composite_reorders_and_none_preserves_legacy() {
        // Fixed instants (no chrono in this module): NOW = 2026-01-31T00:00Z,
        // 30d before = 2026-01-01, 60d = 2025-12-02, 90d = 2025-11-02.
        const NOW_MS: u64 = 1_769_817_600_000;
        let records = vec![
            aged(
                "r1",
                "deploy pipeline postgres notes",
                "2026-01-01T00:00:00.000Z",
                10,
            ),
            aged("r2", "deploy pipeline", "2026-01-31T00:00:00.000Z", 90),
            aged("r3", "deploy postgres", "2025-12-02T00:00:00.000Z", 50),
            aged("r4", "postgres notes", "2025-11-02T00:00:00.000Z", 20),
        ];
        let config = RecallConfig::default();

        // Legacy (None): overlap order — r1 (3) > r2/r3 (2, newer first) > r4 (1).
        let (legacy, _) = search_records(&records, "deploy pipeline postgres", &config, None, None);
        assert_eq!(hit_ids(&legacy), vec!["r1", "r2", "r3", "r4"]);

        // Composite: r2 (fresh + important) takes the lead; relevance still
        // keeps r1 above r3 (stale) and r4 (weak + stale).
        let scoring = CompositeScoring::default();
        let (scored, _) = search_records(
            &records,
            "deploy pipeline postgres",
            &config,
            None,
            Some((&scoring, NOW_MS)),
        );
        assert_eq!(hit_ids(&scored), vec!["r2", "r1", "r3", "r4"]);
    }

    // ── FIND-928: the guard that keeps the provider off the recall path ──

    /// A record that carries `vector` (the payload vector is attached at read
    /// time, so the field is the whole contract the recall sees).
    fn with_vector(id: &str, content: &str, vector: Vec<f32>) -> MemoryRecord {
        MemoryRecord {
            vector: Some(vector),
            ..record(id, content, "2026-01-01T00:00:00.000Z")
        }
    }

    /// A hook that counts its own invocations: on this path every call is a
    /// provider construction, so the count IS the thing the guard prevents.
    fn counting_hook(calls: &Arc<std::sync::atomic::AtomicUsize>) -> EmbedFn {
        let calls = Arc::clone(calls);
        Arc::new(move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(vec![0.25f32; 4])
        })
    }

    /// The guard and the pool partition must share one notion of "usable
    /// vector"; this pins the borrowed predicate to the owning filter the read
    /// path applies, so the two cannot drift.
    #[test]
    fn usable_vector_predicate_matches_the_read_path_filter() {
        let cases = [
            None,
            Some(Vec::new()),
            Some(vec![0.0; 4]),
            Some(vec![0.0, 1.0, 0.0, 0.0]),
            Some(vec![0.25, -0.5, 0.75, 0.0]),
        ];
        for vector in cases {
            let rec = MemoryRecord {
                vector: vector.clone(),
                ..record("x", "y", "2026-01-01T00:00:00.000Z")
            };
            assert_eq!(
                rankable_vector(&rec).is_some(),
                usable_vector_filter(vector.as_deref()).is_some(),
                "predicate drifted from the read-path filter for {vector:?}"
            );
        }
    }

    /// The guard: no usable vector in the pool → the hook is never called, and
    /// the answer is byte-identical to the hook-less run.
    #[test]
    fn guard_never_builds_the_provider_without_usable_vectors() {
        let records = vec![
            record("k1", "deploy pipeline postgres", "2026-01-01T00:00:00.000Z"),
            // Present but unusable: an all-zero vector can never rank.
            with_vector("k2", "deploy pipeline mysql", vec![0.0; 4]),
        ];
        let config = RecallConfig::default();

        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hook = counting_hook(&calls);
        let (guarded, guarded_semantic) =
            search_records(&records, "deploy pipeline", &config, Some(&hook), None);

        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "the provider must not be constructed when no record can rank by cosine"
        );
        assert!(!guarded_semantic, "semantic_ran must stay false");

        // Equivalence: the same pool and query without a hook. Same ids, same
        // lines, same order, same semantic flag — the guard cannot be observed.
        let (baseline, baseline_semantic) =
            search_records(&records, "deploy pipeline", &config, None, None);
        assert_eq!(guarded_semantic, baseline_semantic);
        assert_eq!(hit_ids(&guarded), hit_ids(&baseline));
        let lines = |hits: &[RecallHit]| hits.iter().map(|h| h.line.clone()).collect::<Vec<_>>();
        assert_eq!(lines(&guarded), lines(&baseline));
        let memories =
            |hits: &[RecallHit]| hits.iter().map(|h| h.memory.clone()).collect::<Vec<_>>();
        assert_eq!(memories(&guarded), memories(&baseline));
    }

    /// An empty pool is not "a store without vectors": both skip the provider,
    /// but the reason stays distinguishable (and the guard reports it).
    #[test]
    fn guard_distinguishes_an_empty_pool_from_a_vectorless_one() {
        let vectorless = vec![record("k1", "deploy pipeline", "2026-01-01T00:00:00.000Z")];
        let with = vec![with_vector("k2", "deploy pipeline", vec![0.25; 4])];

        assert_eq!(vector_arm_state(&[]), VectorArm::EmptyPool);
        assert_eq!(vector_arm_state(&vectorless), VectorArm::NoUsableVectors);
        assert_eq!(vector_arm_state(&with), VectorArm::Available);

        // An empty pool skips the provider too (nothing to rank, by any arm).
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hook = counting_hook(&calls);
        let (hits, semantic_ran) = search_records(
            &[],
            "deploy pipeline",
            &RecallConfig::default(),
            Some(&hook),
            None,
        );
        assert!(hits.is_empty());
        assert!(!semantic_ran);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// The other half of the contract: with a usable vector the arm engages
    /// exactly as before (one construction, `semantic_ran` true).
    #[test]
    fn guard_still_builds_the_provider_when_a_vector_is_usable() {
        let records = vec![with_vector("k1", "deploy pipeline", vec![0.25; 4])];
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hook = counting_hook(&calls);

        let (hits, semantic_ran) = search_records(
            &records,
            "deploy pipeline",
            &RecallConfig::default(),
            Some(&hook),
            None,
        );
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "a rankable vector must still reach the provider"
        );
        assert!(semantic_ran, "the vector arm must report that it ran");
        assert_eq!(hit_ids(&hits), vec!["k1"]);
    }

    /// End-to-end equivalence (FIND-928): with a vector-less pool the whole
    /// recall returns the **same** `RecallResult` whether or not a hook is
    /// supplied, and the hook is never called. This is the observable the
    /// guard's "does not change the result" claim rests on.
    #[test]
    fn guard_keeps_the_recall_result_identical_end_to_end() {
        let db = vantadb::sdk::Embedded::in_memory().expect("in-memory store");
        let ns = l1_namespace("guard-e2e");
        for (id, content) in [
            ("k1", "deploy pipeline postgres"),
            ("k2", "deploy pipeline mysql"),
        ] {
            let payload =
                serde_json::to_string(&record(id, content, "2026-01-01T00:00:00.000Z")).unwrap();
            db.put(vantadb::sdk::MemoryInput::new(&ns, id, &payload))
                .expect("put l1 record");
        }
        let params = || AutoRecallParams {
            user_text: "deploy pipeline",
            session_key: "guard-e2e",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig {
                scope: RecallScope::Session,
                ..RecallConfig::default()
            },
        };
        let policy = InjectionPolicy::allow_all();

        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hook = counting_hook(&calls);
        let with_hook = perform_auto_recall_governed(&db, params(), Some(&hook), &policy)
            .expect("recall with a hook")
            .expect("a result");
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "no usable vector in the pool: the provider must not be constructed"
        );
        assert_eq!(
            with_hook.effective_mode,
            RecallMode::Keyword,
            "the mode the guard leaves in place"
        );

        let without_hook = perform_auto_recall_governed(&db, params(), None, &policy)
            .expect("recall without a hook")
            .expect("a result");
        assert_eq!(
            with_hook, without_hook,
            "the guard must not change the answer, field by field"
        );
    }

    // ── FIND-320: unified trust-aware `retrieve()` contract ──

    fn put_l1(db: &Embedded, rec: &MemoryRecord, confidence: Option<f32>) {
        db.put(vantadb::sdk::MemoryInput {
            namespace: l1_namespace(&rec.session_key),
            key: rec.id.clone(),
            payload: serde_json::to_string(rec).unwrap(),
            confidence,
            ..Default::default()
        })
        .expect("put l1 record");
    }

    fn session_params<'a>(user_text: &'a str, session_key: &'a str) -> AutoRecallParams<'a> {
        AutoRecallParams {
            user_text,
            session_key,
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig {
                scope: RecallScope::Session,
                ..RecallConfig::default()
            },
        }
    }

    #[test]
    fn retrieve_default_is_byte_identical_to_governed_recall() {
        let db = Embedded::in_memory().expect("in-memory store");
        let active = record(
            "r1",
            "user prefers dark mode in the editor",
            "2026-08-20T10:00:00Z",
        );
        put_l1(&db, &active, None);
        let policy =
            InjectionPolicy::from_parts(["l1/tainted"], std::iter::empty::<String>(), false);
        let params = || session_params("dark mode preference in the editor", "sk");

        let governed =
            perform_auto_recall_governed(&db, params(), None, &policy).expect("governed recall");
        let outcome =
            retrieve(&db, params(), None, &policy, RetrieveOptions::default()).expect("retrieve");

        assert_eq!(
            outcome.result, governed,
            "default options must reproduce perform_auto_recall_governed field by field"
        );
        assert!(!outcome.abstained, "abstention is opt-in");
        assert_eq!(outcome.abstention_reason, None);
    }

    #[test]
    fn retrieve_scoring_matches_scored_entry_point() {
        use crate::core::record::scoring::ScoringWeights;

        let db = Embedded::in_memory().expect("in-memory store");
        // Legacy (overlap) ranks "b-many" first: 3 shared terms vs 2. The
        // importance-only weights re-rank by declared priority, so the two
        // orders MUST differ on this fixture — the discrimination guard below
        // fails loudly if a future change makes this test vacuous.
        let mut many = record("b-many", "deploy pipeline postgres", "2026-08-20T10:00:00Z");
        many.priority = 0;
        put_l1(&db, &many, Some(0.9));
        let mut important = record("a-important", "deploy pipeline", "2026-09-20T10:00:00Z");
        important.priority = 100;
        put_l1(&db, &important, Some(0.9));

        let policy = InjectionPolicy::allow_all();
        let scoring = CompositeScoring {
            weights: ScoringWeights {
                relevance: 0,
                recency: 0,
                importance: 1000,
            },
            ..CompositeScoring::default()
        };
        let now_ms = 1_700_000_000_000;
        let params = || session_params("deploy pipeline postgres", "sk");

        let governed = perform_auto_recall_governed(&db, params(), None, &policy)
            .expect("governed recall")
            .expect("a result");
        let scored = perform_auto_recall_scored(&db, params(), None, &policy, &scoring, now_ms)
            .expect("scored recall")
            .expect("a result");
        assert_ne!(
            scored.recalled_memories, governed.recalled_memories,
            "fixture must discriminate: composite re-rank has to reorder the hits"
        );

        let outcome = retrieve(
            &db,
            params(),
            None,
            &policy,
            RetrieveOptions {
                scoring: Some((&scoring, now_ms)),
                abstain: false,
            },
        )
        .expect("retrieve");

        assert_eq!(
            outcome.result,
            Some(scored),
            "scoring options must reproduce perform_auto_recall_scored field by field"
        );
        assert!(!outcome.abstained);
    }

    #[test]
    fn retrieve_composes_trust_filters_and_conflict() {
        for core_search in [false, true] {
            let db = Embedded::in_memory().expect("in-memory store");
            let updated = "2026-08-20T10:00:00Z";

            // trusted + active + above min_confidence: the only survivor
            put_l1(
                &db,
                &record("ok", "dark mode preference in the editor", updated),
                Some(0.9),
            );
            // FIND-286 filter: below min_confidence
            put_l1(
                &db,
                &record("low", "dark mode preference low confidence", updated),
                Some(0.1),
            );
            // conflict gate: superseded L1 payload (is_active_record)
            let mut stale = record("stale", "dark mode preference stale", updated);
            stale.superseded_by = Some("ok".into());
            put_l1(&db, &stale, Some(0.9));
            // trust gate: tainted namespace (InjectionPolicy). The agent stamp
            // makes the record *eligible* under Agent scope, so the survivor
            // count below catches a trust leak directly (not just via `denied`).
            let mut tainted = record("tainted", "dark mode preference tainted", updated);
            tainted.session_key = "evil".into();
            tainted.agent_id = Some("default".into());
            put_l1(&db, &tainted, Some(0.9));

            // Empty allowlist = allow all, except the tainted namespace.
            let policy =
                InjectionPolicy::from_parts(std::iter::empty::<String>(), ["l1/evil"], false);
            let params = || AutoRecallParams {
                user_text: "dark mode preference",
                session_key: "sk",
                isolation: Some(ProfileIsolation::default()),
                config: RecallConfig {
                    // Agent scope widens the scan so the tainted namespace is attempted
                    // and denied; Session scope would never even look at it.
                    scope: RecallScope::Agent,
                    core_search,
                    min_confidence: Some(0.5),
                    ..RecallConfig::default()
                },
            };

            let outcome = retrieve(&db, params(), None, &policy, RetrieveOptions::default())
                .expect("retrieve")
                .result
                .expect("the trusted survivor yields a result");

            let contents: Vec<&str> = outcome
                .recalled_memories
                .iter()
                .map(|m| m.content.as_str())
                .collect();
            assert_eq!(
                contents.len(),
                1,
                "core_search={core_search}: only the trusted, active, high-confidence record survives: {contents:?}"
            );
            assert!(contents[0].contains("dark mode preference in the editor"));
            assert!(
                outcome.governance.denied.iter().any(|ns| ns == "l1/evil"),
                "core_search={core_search}: trust denial must be reported, never silent"
            );
        }
    }

    #[test]
    fn retrieve_abstains_only_when_opted_in_and_no_memory_reaches_the_gate() {
        let db = Embedded::in_memory().expect("in-memory store");
        let mut tainted = record(
            "tainted",
            "dark mode preference in the editor",
            "2026-08-20T10:00:00Z",
        );
        tainted.session_key = "evil".into();
        put_l1(&db, &tainted, None);

        let policy = InjectionPolicy::from_parts(std::iter::empty::<String>(), ["l1/evil"], false);
        let params = || session_params("dark mode preference in the editor", "evil");

        // Default: byte-identical to governed (the deny-all pass returns Some
        // with the governance payload) and never abstains.
        let governed =
            perform_auto_recall_governed(&db, params(), None, &policy).expect("governed recall");
        let default =
            retrieve(&db, params(), None, &policy, RetrieveOptions::default()).expect("retrieve");
        assert_eq!(default.result, governed);
        assert!(!default.abstained);
        assert_eq!(default.abstention_reason, None);

        // Opt-in: trust denied the only source -> no memory reached the gate.
        let outcome = retrieve(
            &db,
            params(),
            None,
            &policy,
            RetrieveOptions {
                abstain: true,
                ..RetrieveOptions::default()
            },
        )
        .expect("retrieve");
        assert!(outcome.abstained);
        assert_eq!(
            outcome.abstention_reason,
            Some(vantadb::sdk::AbstentionReason::NoCandidatesAboveThreshold)
        );
        let result = outcome.result.expect("deny-all still reports governance");
        assert!(result.recalled_memories.is_empty());
        assert!(
            result.governance.denied.iter().any(|ns| ns == "l1/evil"),
            "denial stays visible alongside abstention"
        );
    }

    #[test]
    fn retrieve_abstain_with_empty_store_returns_no_result_and_reason() {
        let db = Embedded::in_memory().expect("in-memory store");
        let policy = InjectionPolicy::allow_all();
        let outcome = retrieve(
            &db,
            session_params("anything at all", "empty"),
            None,
            &policy,
            RetrieveOptions {
                abstain: true,
                ..RetrieveOptions::default()
            },
        )
        .expect("retrieve");

        assert!(outcome.result.is_none());
        assert!(outcome.abstained);
        assert_eq!(
            outcome.abstention_reason,
            Some(vantadb::sdk::AbstentionReason::NoCandidatesAboveThreshold)
        );
    }

    // ── FIND-305: opt-in sharing gate on cross-session recall ──

    /// A cross-session L1 record: lives in `l1/other` (not the recall's own
    /// `l1/sk`), stamped with the default agent so `Agent` scope sees it, and
    /// optionally carrying the principal the sharing checker resolves.
    fn cross_session_record(id: &str, user: Option<&str>) -> MemoryRecord {
        let mut r = record(id, "deploy pipeline notes", "2026-08-20T10:00:00Z");
        r.session_key = "other".into();
        r.agent_id = Some("default".into());
        r.user_id = user.map(str::to_string);
        r
    }

    /// Share `asset` inside `l1/other` (the namespace the pool is read from).
    fn share(db: &Embedded, asset: &str, owner: &str, visibility: vantadb::sdk::Visibility) {
        use vantadb::sdk::ShareAssetInput;
        db.share_asset(ShareAssetInput {
            namespace: &l1_namespace("other"),
            asset_id: asset,
            owner_user_id: owner,
            team_id: "core",
            visibility,
        })
        .expect("share asset");
    }

    /// The pool the gate tests recall: one record per outcome of the checker.
    fn seed_shared_pool(db: &Embedded) {
        use vantadb::sdk::Visibility;

        // Granted: the stamped principal owns the asset → allow.
        put_l1(
            db,
            &cross_session_record("granted", Some("usr-owner")),
            None,
        );
        share(db, "granted", "usr-owner", Visibility::Team);
        // Denied: the asset exists, the stamped principal is not a member and
        // `private` visibility restricts non-owners → explicit deny.
        put_l1(db, &cross_session_record("denied", Some("usr-bob")), None);
        share(db, "denied", "usr-owner", Visibility::Private);
        // Unshared: no asset entity → "not shared", never a deny.
        put_l1(db, &cross_session_record("unshared", Some("usr-bob")), None);
        // Unshareable id (composite-key separator) → Validation → "not shared".
        put_l1(
            db,
            &cross_session_record("legacy.key", Some("usr-bob")),
            None,
        );
        // No principal stamped → nothing to resolve, record stays recallable.
        put_l1(db, &cross_session_record("anonymous", None), None);
        share(db, "anonymous", "usr-owner", Visibility::Private);
    }

    /// Recall the seeded pool with the gate on/off; returns the recalled source
    /// keys and the namespaces the governance audit reports as denied.
    fn recall_pool(enforce_grants: bool) -> (Vec<String>, Vec<String>) {
        let db = Embedded::in_memory().expect("in-memory store");
        seed_shared_pool(&db);
        let params = AutoRecallParams {
            user_text: "deploy pipeline",
            session_key: "sk",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig {
                scope: RecallScope::Agent,
                enforce_grants,
                ..RecallConfig::default()
            },
        };
        let result = perform_auto_recall_governed(&db, params, None, &InjectionPolicy::allow_all())
            .expect("recall")
            .expect("pool yields content");
        let ids = result
            .recalled_memories
            .iter()
            .map(|m| m.source_key.clone())
            .collect();
        (ids, result.governance.denied)
    }

    #[test]
    fn enforce_grants_defaults_off() {
        // Byte-identical default: the opt-in flag mirrors `core_search` /
        // `min_confidence`, never a silent behavior change.
        assert!(!RecallConfig::default().enforce_grants);
    }

    #[test]
    fn enforce_grants_off_recalls_every_record() {
        let (ids, _) = recall_pool(false);
        for expected in ["granted", "denied", "unshared", "legacy.key", "anonymous"] {
            assert!(ids.iter().any(|id| id == expected), "{expected} in {ids:?}");
        }
    }

    #[test]
    fn enforce_grants_hides_only_the_explicitly_denied_record() {
        let (ids, denied) = recall_pool(true);
        assert!(
            !ids.iter().any(|id| id == "denied"),
            "explicit deny on an available asset must hide the record: {ids:?}"
        );
        for expected in ["granted", "unshared", "legacy.key", "anonymous"] {
            assert!(
                ids.iter().any(|id| id == expected),
                "{expected} must survive the gate: {ids:?}"
            );
        }
        assert!(
            denied.iter().any(|ns| ns == &l1_namespace("other")),
            "a filtered record is audited as a denied source, never silent: {denied:?}"
        );
    }
}
