//! Code-index context provider (FIND-1086): opt-in retrieval over an indexed
//! code namespace, fused with conversational memory hits.
//!
//! The provider closes the gap measured in the plan row: the agent's recall
//! never consults the code index (`rg 'repo-map|code_index|code:' src/context_engine`
//! → 0). When a host configures a code namespace, the query runs through the
//! SAME hybrid search the memory recall uses ([`vantadb::sdk::MemorySearchRequest`]
//! with a Hybrid profile: BM25 text arm + HNSW vector arm + planner RRF), and
//! the hits are fused with the recalled memories by reciprocal-rank fusion
//! (k=60, the same [`crate::core::record::l1_reader::rrf_merge_scored`] the
//! recall already trusts). Each surviving hit keeps its origin label
//! ([`HitOrigin`]) and the rendered block is cut to a token budget
//! (Aider repo-map class, `docs/dev/research/mgr-22-repo-map.md` §3.5).
//!
//! Opt-in is the whole contract: with [`CodeContextConfig::default`]
//! (`namespace: None`) the provider performs no search and returns no block,
//! so the host's current context path stays byte-identical.
//!
//! Integration note: the rendered block is meant to REPLACE the memory-only
//! dynamic prepend of [`crate::context_engine::assemble_with_recall`] while the
//! provider is enabled (it already carries the memory hits, fused): injecting
//! both blocks would duplicate memory content.

use crate::context_engine::token_estimator::{truncate_content, TokenEstimator};
use crate::context_engine::types::ContextError;
use crate::core::record::l1_reader::rrf_merge_scored;
use vantadb::sdk::{Embedded, MemorySearchRequest, SearchProfileConfig, SearchProfileMode};

/// Default token budget of the injected block: the Aider repo-map class of
/// injectable context (`docs/dev/research/mgr-22-repo-map.md` §3.5).
pub const DEFAULT_CODE_CONTEXT_TOKENS: u64 = 1000;
/// Default cap of hits kept after fusion (before the token budget).
pub const DEFAULT_CODE_CONTEXT_TOP_K: usize = 8;
/// Marker of the rendered block (also the dedupe key for hosts that inject it
/// through a marker-based helper).
pub const CODE_CONTEXT_MARKER: &str = "<code-context>";
/// Per-hit content cap before budgeting (one code chunk must not eat the block).
const MAX_HIT_CHARS: usize = 400;

/// Where a fused context hit came from.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitOrigin {
    /// A recalled conversational-memory hit.
    Memory,
    /// A hit read from the configured code-index namespace.
    Code,
}

impl HitOrigin {
    /// Stable lowercase label used in the rendered block.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Code => "code",
        }
    }
}

/// One context hit: source identity (`key`, the dedupe key), the text to
/// inject and its score (raw when it enters the provider, fused RRF after
/// [`fuse_hits`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ContextHit {
    /// Source of the hit.
    pub origin: HitOrigin,
    /// Identity inside its source (namespace-local record key). The fusion
    /// dedupes by this key, so two sources reaching the same file collapse.
    pub key: String,
    /// Text to inject.
    pub content: String,
    /// Relevance score (see the type docs).
    pub score: f32,
}

impl ContextHit {
    /// Builds a hit from its source identity. `key` is the dedupe identity used
    /// by the fusion: two sources reaching the same key collapse to one hit.
    pub fn new(
        origin: HitOrigin,
        key: impl Into<String>,
        content: impl Into<String>,
        score: f32,
    ) -> Self {
        Self {
            origin,
            key: key.into(),
            content: content.into(),
            score,
        }
    }
}

/// Opt-in knobs of the code-context provider.
///
/// [`Self::namespace`] is the whole switch: `None` (default) disables the
/// provider, so hosts that never configure a code index keep their current
/// context byte-identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeContextConfig {
    /// Namespace holding the code index (e.g. `code`). `None` = provider off.
    pub namespace: Option<String>,
    /// Token budget of the rendered block (default
    /// [`DEFAULT_CODE_CONTEXT_TOKENS`]).
    pub token_budget: u64,
    /// Max hits kept after fusion (default [`DEFAULT_CODE_CONTEXT_TOP_K`]).
    pub top_k: usize,
}

impl Default for CodeContextConfig {
    fn default() -> Self {
        Self {
            namespace: None,
            token_budget: DEFAULT_CODE_CONTEXT_TOKENS,
            top_k: DEFAULT_CODE_CONTEXT_TOP_K,
        }
    }
}

impl CodeContextConfig {
    /// The configured namespace, normalized: `None` when absent or blank.
    fn code_namespace(&self) -> Option<&str> {
        self.namespace
            .as_deref()
            .map(str::trim)
            .filter(|ns| !ns.is_empty())
    }
}

/// Result of one provider pass.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeContextOutcome {
    /// Fused hits, best first (deduped by [`ContextHit::key`]). Capped by
    /// [`CodeContextConfig::top_k`]: when the provider is enabled, memory
    /// hits beyond that cap are not carried here (the host's own recall block
    /// still has them).
    pub hits: Vec<ContextHit>,
    /// Rendered, budgeted block; `None` when the provider is off or the code
    /// index contributed nothing.
    pub block: Option<String>,
    /// Code-origin hits that survived into [`Self::hits`].
    pub code_hits: usize,
    /// Estimated tokens of [`Self::block`] (0 when `None`).
    pub tokens: u64,
}

/// Runs the provider: search the configured code namespace (same hybrid
/// search as the memory recall), fuse with `memory` by RRF (k=60) and render
/// the block under [`CodeContextConfig::token_budget`].
///
/// Opt-in: with no namespace configured (or a blank one) nothing is searched
/// and `memory` is returned untouched with `block: None`. Same outcome when
/// the code namespace yields no hits: the provider only contributes when the
/// code index contributes.
///
/// `memory` are the already-recalled conversational hits (the host maps its
/// recall output to [`ContextHit`] with [`HitOrigin::Memory`]).
///
/// # Errors
/// [`ContextError::Store`] when the underlying search fails.
pub fn collect_code_context(
    db: &Embedded,
    query: &str,
    cfg: &CodeContextConfig,
    memory: &[ContextHit],
    estimator: &TokenEstimator,
) -> Result<CodeContextOutcome, ContextError> {
    let off = || CodeContextOutcome {
        hits: memory.to_vec(),
        block: None,
        code_hits: 0,
        tokens: 0,
    };
    if cfg.code_namespace().is_none() {
        return Ok(off());
    }
    let code = search_code_hits(db, query, cfg)?;
    if code.is_empty() {
        return Ok(off());
    }
    let hits = fuse_hits(memory, &code, cfg.top_k.max(1));
    let (block, tokens) = render_block(&hits, cfg.token_budget, estimator);
    let code_hits = hits.iter().filter(|h| h.origin == HitOrigin::Code).count();
    Ok(CodeContextOutcome {
        hits,
        block,
        code_hits,
        tokens,
    })
}

/// Hybrid search over the configured code namespace. Empty when there is no
/// namespace, no query text, or `top_k == 0`.
fn search_code_hits(
    db: &Embedded,
    query: &str,
    cfg: &CodeContextConfig,
) -> Result<Vec<ContextHit>, ContextError> {
    let Some(namespace) = cfg.code_namespace() else {
        return Ok(Vec::new());
    };
    let query = query.trim();
    if query.is_empty() || cfg.top_k == 0 {
        return Ok(Vec::new());
    }
    // Same retrieval primitive the core recall path uses (MEMG-11): the text
    // arm always runs, the dense arm joins when a query vector is supplied,
    // and the planner fuses both arms with RRF.
    // ponytail: text arm only (this provider never computes embeddings — the
    // engine stays LLM-free); add an `EmbedFn` parameter when a host needs the
    // dense arm.
    let hits = db.search(MemorySearchRequest {
        namespace: namespace.to_string(),
        text_query: Some(query.to_string()),
        top_k: cfg.top_k,
        search_profile: Some(SearchProfileConfig {
            mode: SearchProfileMode::Hybrid,
            ..Default::default()
        }),
        exclude_superseded: true,
        ..Default::default()
    })?;
    Ok(hits
        .into_iter()
        .map(|hit| {
            ContextHit::new(
                HitOrigin::Code,
                hit.record.key,
                hit.record.payload,
                hit.score,
            )
        })
        .collect())
}

/// Reciprocal-rank fusion (k=60) of the memory and code rankings, reusing
/// [`rrf_merge_scored`] (the same fusion the recall trusts). Hits without a
/// key cannot be deduped and are left out. On a key collision the memory hit
/// wins: the memory list is bumped first and the sort is stable.
fn fuse_hits(memory: &[ContextHit], code: &[ContextHit], top_k: usize) -> Vec<ContextHit> {
    if top_k == 0 {
        return Vec::new();
    }
    let keys = |hits: &[ContextHit]| -> Vec<String> {
        hits.iter()
            .filter(|h| !h.key.is_empty())
            .map(|h| h.key.clone())
            .collect()
    };
    rrf_merge_scored(&keys(memory), &keys(code), top_k)
        .into_iter()
        .filter_map(|(key, fused)| {
            memory
                .iter()
                .chain(code.iter())
                .find(|h| h.key == key)
                .map(|hit| ContextHit {
                    score: fused,
                    ..hit.clone()
                })
        })
        .collect()
}

/// Renders the fused hits as one labelled block inside `budget_tokens`,
/// whole-or-skip per line (a line is never cut: it fits or it is dropped).
/// Returns the block and its estimated cost.
fn render_block(
    hits: &[ContextHit],
    budget_tokens: u64,
    estimator: &TokenEstimator,
) -> (Option<String>, u64) {
    if hits.is_empty() || budget_tokens == 0 {
        return (None, 0);
    }
    let wrapper = estimator.estimate_tokens(CODE_CONTEXT_MARKER)
        + estimator.estimate_tokens("</code-context>");
    if wrapper > budget_tokens {
        return (None, 0);
    }
    let mut used = wrapper;
    let mut lines: Vec<String> = Vec::new();
    for hit in hits {
        let content = truncate_content(&one_line(&hit.content), MAX_HIT_CHARS);
        let line = format!("- [{}] {}: {content}", hit.origin.label(), hit.key);
        // +1 approximates the newline separator so the sum never underestimates.
        let cost = estimator.estimate_tokens(&line) + 1;
        if used + cost > budget_tokens {
            break;
        }
        used += cost;
        lines.push(line);
    }
    if lines.is_empty() {
        return (None, 0);
    }
    // The per-line accounting above is a conservative approximation, not an
    // exact whole-text estimate (integer floors and the newlines): drop from
    // the tail until the RENDERED block itself is inside the budget. Whole-or-
    // skip is preserved (lines are never cut).
    loop {
        let block = format!(
            "{CODE_CONTEXT_MARKER}\n{}\n</code-context>",
            lines.join("\n")
        );
        let actual = estimator.estimate_tokens(&block);
        if actual <= budget_tokens {
            return (Some(block), actual);
        }
        lines.pop();
        if lines.is_empty() {
            return (None, 0);
        }
    }
}

/// Collapses whitespace so one hit is always one injectable line.
fn one_line(content: &str) -> String {
    content.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context_engine::{
        assemble_with_recall, AssembleConfig, ChatMessage, ChatRole, TokenEstimator,
    };
    use vantadb::config::Config;
    use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata, Value};

    fn db() -> Embedded {
        Embedded::open_with_config(Config {
            backend_kind: vantadb::storage::BackendKind::InMemory,
            ..Config::default()
        })
        .expect("open in-memory db")
    }

    fn put(db: &Embedded, namespace: &str, key: &str, payload: &str, kind: &str, path: &str) {
        let mut metadata = MemoryMetadata::new();
        metadata.insert("kind".into(), Value::String(kind.into()));
        if !path.is_empty() {
            metadata.insert("path".into(), Value::String(path.into()));
        }
        db.put(MemoryInput {
            namespace: namespace.into(),
            key: key.into(),
            payload: payload.into(),
            metadata,
            ..Default::default()
        })
        .expect("put record");
    }

    /// Memory side of the fusion: the same hybrid search the recall runs,
    /// projected onto the provider's hit type.
    fn memory_hits(db: &Embedded, query: &str) -> Vec<ContextHit> {
        db.search(vantadb::sdk::MemorySearchRequest {
            namespace: "l1/sess-1".into(),
            text_query: Some(query.into()),
            top_k: 5,
            ..Default::default()
        })
        .expect("search memory")
        .into_iter()
        .map(|h| ContextHit::new(HitOrigin::Memory, h.record.key, h.record.payload, h.score))
        .collect()
    }

    /// Acceptance (a): memory + code index captured, context assembled, and a
    /// code hit appears FUSED and LABELLED in the final message list.
    #[test]
    fn code_hit_is_fused_and_labelled_in_the_assembled_context() {
        let db = db();
        put(
            &db,
            "l1/sess-1",
            "m1",
            "user prefers the hybrid recall path for context assembly",
            "memory",
            "",
        );
        put(
            &db,
            "code",
            "sym:src/provider.rs#function:fuse_context",
            "pub fn fuse_context(memory: &[Hit], code: &[Hit]) -> Vec<Hit> { rrf_merge(memory, code) }",
            "symbol",
            "src/provider.rs",
        );
        put(
            &db,
            "code",
            "file:src/provider.rs",
            "context provider module: fetches code hits under a token budget",
            "file",
            "src/provider.rs",
        );

        let query = "context provider fusion of code hits";
        let memory = memory_hits(&db, query);
        assert!(!memory.is_empty(), "fixture must recall the memory record");

        let cfg = CodeContextConfig {
            namespace: Some("code".into()),
            ..Default::default()
        };
        let out = collect_code_context(&db, query, &cfg, &memory, &TokenEstimator::default())
            .expect("provider");
        assert!(
            out.code_hits > 0,
            "the code namespace must contribute a hit: {out:?}"
        );
        let block = out.block.as_deref().expect("block rendered");
        assert!(block.contains("[code]"), "origin label missing: {block}");
        assert!(
            block.contains("[memory]"),
            "the fused memory hit must keep its label too: {block}"
        );
        assert!(
            block.contains("fuse_context"),
            "code content missing: {block}"
        );

        // The provider block is the dynamic prepend of the context assembly.
        let msgs = vec![ChatMessage::new(
            ChatRole::User,
            "how does the context provider fuse code hits?",
        )];
        let assembled = assemble_with_recall(
            msgs,
            4096,
            &TokenEstimator::default(),
            0,
            &AssembleConfig::default(),
            None,
            Some(block),
            None,
            None,
            None,
            None,
        )
        .expect("assemble");
        assert!(assembled.recall_injected);
        assert!(
            assembled
                .messages
                .iter()
                .any(|m| m.content.contains("<code-context>") && m.content.contains("[code]")),
            "the code hit must survive assembly: {:?}",
            assembled.messages
        );
    }

    /// Acceptance (c): opt-in. Without a code namespace the provider searches
    /// nothing and the memory hits come back untouched.
    #[test]
    fn no_code_namespace_keeps_the_provider_off() {
        let db = db();
        put(
            &db,
            "code",
            "sym:a",
            "code text about fusion",
            "symbol",
            "a.rs",
        );
        let memory = vec![ContextHit::new(HitOrigin::Memory, "m1", "memory text", 3.0)];

        for cfg in [
            CodeContextConfig::default(),
            CodeContextConfig {
                namespace: Some("   ".into()),
                ..Default::default()
            },
        ] {
            let out = collect_code_context(
                &db,
                "code text about fusion",
                &cfg,
                &memory,
                &TokenEstimator::default(),
            )
            .expect("provider");
            assert!(out.block.is_none(), "no namespace => no block: {out:?}");
            assert_eq!(out.code_hits, 0);
            assert_eq!(out.tokens, 0);
            assert_eq!(out.hits, memory, "memory hits are returned untouched");
        }
    }

    /// Dedupe: the same key reached from both sources appears once, memory
    /// first (the memory list is bumped first and the sort is stable).
    #[test]
    fn fuse_dedupes_a_key_present_in_both_sources() {
        let memory = vec![ContextHit::new(
            HitOrigin::Memory,
            "file:a.rs",
            "memory view",
            5.0,
        )];
        let code = vec![ContextHit::new(
            HitOrigin::Code,
            "file:a.rs",
            "code view",
            2.0,
        )];
        let fused = fuse_hits(&memory, &code, 8);
        assert_eq!(fused.len(), 1, "same key must appear once: {fused:?}");
        assert_eq!(
            fused[0].origin,
            HitOrigin::Memory,
            "memory wins the collision"
        );
        assert_eq!(fused[0].content, "memory view");
    }

    /// Budget: the rendered block never exceeds the configured token budget
    /// and every line it contains is whole (whole-or-skip, never a cut line).
    #[test]
    fn block_never_exceeds_the_token_budget() {
        let est = TokenEstimator::default();
        let hits: Vec<ContextHit> = (0..50)
            .map(|i| ContextHit::new(HitOrigin::Code, format!("sym:{i}"), "x".repeat(200), 1.0))
            .collect();
        let (block, tokens) = render_block(&hits, 150, &est);
        let block = block.expect("some hits fit in 150 tokens");
        assert!(tokens <= 150, "budget must hold: {tokens}");
        assert!(
            est.estimate_tokens(&block) <= 150,
            "estimated block over budget"
        );
        assert!(
            block.lines().count() < 50,
            "the budget must cut the hit list, not include everything"
        );
        assert!(block.contains("sym:0"), "highest-ranked hit must be kept");
        assert!(!block.contains("sym:49"), "lowest-ranked hit must be cut");
    }

    /// Edges of the render: no budget, a budget smaller than the wrapper, and a
    /// giant hit capped to [`MAX_HIT_CHARS`] before it is budgeted.
    #[test]
    fn block_handles_edge_budgets_and_caps_hit_content() {
        let est = TokenEstimator::default();
        let tiny = [ContextHit::new(HitOrigin::Code, "k", "x", 1.0)];
        assert_eq!(render_block(&tiny, 0, &est), (None, 0), "zero budget");
        assert_eq!(
            render_block(&tiny, 1, &est),
            (None, 0),
            "budget below the wrapper"
        );

        let huge = ContextHit::new(HitOrigin::Code, "big", "y".repeat(MAX_HIT_CHARS * 5), 1.0);
        let (block, tokens) = render_block(&[huge], 10_000, &est);
        let block = block.expect("fits");
        assert!(block.contains("…[truncated]"), "content must be capped");
        assert!(block.len() < MAX_HIT_CHARS * 2, "only the cap survives");
        assert!(tokens <= 10_000);
    }
}
