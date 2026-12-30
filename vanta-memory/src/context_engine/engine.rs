//! Context assembly: ratio gate → mild score cascade → aggressive one-shot
//! → emergency fallback. LLM-free, deterministic.
//!
//! Autonomous memory pipeline `offload-client/context-engine.ts` (`assemble` :445-482,
//! ratio < compaction_ratio skip), `offload/hooks/llm-input-l3.ts`
//! (`compressByScoreCascade` :402-576, guard summary>original :530-538,
//! `aggressiveCompressUntilBelowThreshold` :667-751) and the boundary
//! re-application of `offload/index.ts:1481-1523`.
//!
//! Cursor integration (MEM-20): the engine stays pure — it never imports
//! [`crate::offload::state_manager::OffloadStateManager`]. The caller derives
//! `protected_prefix` from the cursor (`last_offloaded_tool_call_id`):
//! messages at indices `< protected_prefix` are already offloaded and are
//! NEVER modified or deleted by any pass.
//!
//! Spill integration (MEMG-06, extended by FIND-294): the engine also stays
//! store-free for spill - the caller may pass an optional [`SpillSink`] and
//! every pass that loses a payload (mild replacement, aggressive/emergency
//! deletion, emergency truncation) reports it before the loss lands.
//! Persistence lives outside the engine (`crate::context_engine::spill`).

use crate::context_engine::compressor::{
    score_message, AggressiveBoundary, MemoryScoreMap, FLOOR_THRESHOLD, INITIAL_THRESHOLD,
    MIN_REPLACEMENTS_PER_PASS,
};
use crate::context_engine::mmd::TaskMemory;
use crate::context_engine::token_estimator::{
    build_units, emergency_truncate_with_spill, TokenEstimator,
};
use crate::context_engine::types::{
    ChatMessage, ChatRole, CompactionMode, CompactionReport, ContextError, DiscardReason,
    DiscardedUnit,
};

/// Tunables of [`assemble`].
#[derive(Debug, Clone)]
pub struct AssembleConfig {
    /// Skip compaction when `tokens / budget` is below this (Vanta memory engine 0.5).
    pub compaction_ratio: f64,
    /// Final messages never touched by any pass (Vanta memory engine MIN_KEEP = 2).
    pub min_keep: usize,
}

impl Default for AssembleConfig {
    fn default() -> Self {
        Self {
            compaction_ratio: 0.5,
            min_keep: 2,
        }
    }
}

/// Output of [`assemble`]: compacted history + report + optional aggressive
/// boundary for idempotent re-application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembleOutput {
    pub messages: Vec<ChatMessage>,
    pub report: CompactionReport,
    /// Present iff the aggressive pass ran; feed back to
    /// [`crate::context_engine::compressor::apply_boundary`] when the full
    /// history is rebuilt.
    pub boundary: Option<AggressiveBoundary>,
}

/// Outbound port for spill-to-disk of compacted content (MEMG-06, extended by
/// FIND-294).
///
/// The engine reports every payload a compaction pass is about to lose —
/// carrying the full pre-compaction content — immediately BEFORE the loss
/// lands. Three cases reach the sink:
///
/// 1. **replaced** (mild cascade): the message keeps its identity and its
///    `content` becomes the `[compacted vN M chars]` stub (`N` = summary
///    generation, `M` = original chars; legacy `[compacted M chars]` is v1);
///    `original` has the payload that was replaced.
/// 2. **deleted** (aggressive / emergency): the message leaves the history.
///    `message.content` is still the full original (unless an earlier mild pass
///    stubbed it, in which case that pass already reported it and this one does
///    not).
/// 3. **truncated** (emergency): the message SURVIVES with its `content` cut to
///    the ceiling. `message.content` is still the original at call time and
///    `original` holds the whole pre-truncation content — the engine reports
///    before the cut lands.
///
/// Implementations persist that payload (see `crate::context_engine::SpillStorage`
/// / `DbSpillSink`); the engine itself stays pure (no store access, no offload
/// import).
///
/// Contract: called at most once per lost payload. Implementations must not
/// panic and should log-and-continue on persistence failures — the assembled
/// context is the primary artifact, the spill is the recovery copy.
pub trait SpillSink {
    /// One lost payload. `message` is the in-flight message: its `content` is
    /// the stub when case 1, and still the original when cases 2 and 3 (the
    /// engine reports before mutating); `original` is always the full content
    /// lost.
    fn spill(&mut self, message: &ChatMessage, original: &str);
}

/// Assembles a chat history under `token_budget_tokens`.
///
/// Passes, in order (first success wins):
/// 1. Ratio gate: `tokens/budget < cfg.compaction_ratio` → untouched.
/// 2. Mild cascade: replace top-score unit contents with `[compacted vN M chars]`
///    stubs until under budget (thresholds INITIAL→FLOOR, max
///    `MIN_REPLACEMENTS_PER_PASS` replacements). Existing summaries are
///    terminal and never re-summarized (MGR-14).
/// 3. Aggressive one-shot: delete leading whole units until under budget.
/// 4. Emergency: drop-from-front + truncate the largest survivor (spill-aware).
///
/// # Errors
/// [`ContextError::InvalidConfig`] if `token_budget_tokens == 0`.
pub fn assemble(
    msgs: Vec<ChatMessage>,
    token_budget_tokens: u64,
    estimator: &TokenEstimator,
    protected_prefix: usize,
    cfg: &AssembleConfig,
    memory_scores: Option<&MemoryScoreMap>,
) -> Result<AssembleOutput, ContextError> {
    assemble_inner::<dyn SpillSink>(
        msgs,
        token_budget_tokens,
        estimator,
        protected_prefix,
        cfg,
        memory_scores,
        None,
    )
}

/// [`assemble`] with the optional spill sink threaded down to the mild
/// cascade and, since FIND-294, to the aggressive/emergency passes too. Kept
/// private so the public `assemble` signature stays stable;
/// [`assemble_with_recall`] is the spill-aware entry point.
fn assemble_inner<S: SpillSink + ?Sized>(
    msgs: Vec<ChatMessage>,
    token_budget_tokens: u64,
    estimator: &TokenEstimator,
    protected_prefix: usize,
    cfg: &AssembleConfig,
    memory_scores: Option<&MemoryScoreMap>,
    mut spill: Option<&mut S>,
) -> Result<AssembleOutput, ContextError> {
    if token_budget_tokens == 0 {
        return Err(ContextError::InvalidConfig);
    }

    let tokens_before = estimator.estimate_messages(&msgs);
    let msgs_before = msgs.len();
    let noop = |mode| AssembleOutput {
        messages: msgs.clone(),
        report: CompactionReport {
            mode,
            msgs_conserved: msgs_before,
            msgs_before,
            tokens_before,
            tokens_after: tokens_before,
            discarded: Vec::new(),
        },
        boundary: None,
    };

    // 1. Ratio gate — nothing to do.
    let ratio = tokens_before as f64 / token_budget_tokens as f64;
    if ratio < cfg.compaction_ratio {
        return Ok(noop(CompactionMode::None));
    }
    if tokens_before <= token_budget_tokens {
        return Ok(noop(CompactionMode::None));
    }

    // 2. Mild cascade.
    let (mild, mut discarded) = mild_cascade(
        msgs.clone(),
        token_budget_tokens,
        estimator,
        protected_prefix,
        cfg.min_keep,
        memory_scores,
        as_sink(&mut spill),
    );
    if estimator.estimate_messages(&mild) <= token_budget_tokens {
        return Ok(AssembleOutput {
            report: CompactionReport {
                mode: CompactionMode::Mild,
                msgs_conserved: mild.len(),
                msgs_before,
                tokens_before,
                tokens_after: estimator.estimate_messages(&mild),
                discarded,
            },
            messages: mild,
            boundary: None,
        });
    }

    // 3. Aggressive one-shot.
    let (aggressive, boundary, aggressive_discarded) = aggressive_one_shot(
        mild,
        token_budget_tokens,
        estimator,
        protected_prefix,
        cfg.min_keep,
        as_sink(&mut spill),
    );
    discarded.extend(aggressive_discarded);
    if estimator.estimate_messages(&aggressive) <= token_budget_tokens {
        return Ok(AssembleOutput {
            report: CompactionReport {
                mode: CompactionMode::Aggressive,
                msgs_conserved: aggressive.len(),
                msgs_before,
                tokens_before,
                tokens_after: estimator.estimate_messages(&aggressive),
                discarded,
            },
            messages: aggressive,
            boundary,
        });
    }

    // 4. Emergency fallback — operates ONLY on the compactable region so the
    // protected prefix survives even the last-resort pass (invariant 5).
    // ponytail: if the protected prefix alone exceeds the budget, we return
    // over budget rather than violate the cursor guarantee; caller decides.
    let (head, tail) = {
        let p = protected_prefix.min(aggressive.len());
        aggressive.split_at(p)
    };
    let (compacted, mut report) = emergency_truncate_with_spill(
        tail.to_vec(),
        token_budget_tokens,
        estimator,
        cfg.min_keep,
        as_sink(&mut spill),
    );
    let mut messages = head.to_vec();
    messages.extend(compacted);
    report.mode = CompactionMode::Emergency;
    report.msgs_before = msgs_before;
    report.tokens_before = tokens_before;
    report.msgs_conserved = messages.len();
    report.tokens_after = estimator.estimate_messages(&messages);
    let mut all_discarded = discarded;
    all_discarded.append(&mut report.discarded);
    report.discarded = all_discarded;
    Ok(AssembleOutput {
        boundary: None,
        messages,
        report,
    })
}

/// Dedup markers of the injected recall blocks (MEM-37).
pub const RECALL_PREPEND_MARKER: &str = "_recallDynamicContext";
/// Dedup marker of the stable recall block (persona + scene navigation).
pub const RECALL_APPEND_MARKER: &str = "_recallStableContext";

/// Output of [`assemble_with_recall`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IntegratedContext {
    pub messages: Vec<ChatMessage>,
    /// Report of the compaction pass that ran inside [`assemble`].
    pub report: CompactionReport,
    pub mmd_injected: bool,
    /// `true` when at least one recall block was injected.
    pub recall_injected: bool,
}

/// Single shared-budget coordinator (MEM-37): compress → inject MMD → inject
/// recall blocks, all against ONE mutable token budget. The union is
/// guaranteed ≤ `budget_tokens`: compression leaves headroom and every
/// injection is whole-or-skip against what remains.
///
/// Cursor guard (MEM-20): everything up to and including the message whose
/// [`ChatMessage::id`] equals `cursor_tool_call_id` is already compacted — it
/// is folded into the protected prefix so no pass touches or duplicates it.
///
/// Spill (MEMG-06, extended by FIND-294): when `spill` is `Some`, every payload
/// a pass is about to lose (mild replacement, aggressive/emergency deletion,
/// emergency truncation) is reported to the sink with its full content BEFORE
/// the loss lands. `None` keeps the assembly byte-identical.
///
/// # Errors
/// [`ContextError::InvalidConfig`] if `budget_tokens == 0`.
pub fn assemble_with_recall(
    msgs: Vec<ChatMessage>,
    budget_tokens: u64,
    estimator: &TokenEstimator,
    protected_prefix: usize,
    cfg: &AssembleConfig,
    active_mmd: Option<TaskMemory>,
    recall_prepend: Option<&str>,
    recall_append: Option<&str>,
    cursor_tool_call_id: Option<&str>,
    memory_scores: Option<&MemoryScoreMap>,
    spill: Option<&mut dyn SpillSink>,
) -> Result<IntegratedContext, ContextError> {
    if budget_tokens == 0 {
        return Err(ContextError::InvalidConfig);
    }
    let cursor_boundary = cursor_tool_call_id
        .and_then(|id| {
            let pos = msgs.iter().rposition(|m| m.id.as_deref() == Some(id))?;
            // The cursor covers the whole atomic unit: the call plus its
            // contiguous results (build_units keeps them together).
            let mut end = pos + 1;
            while msgs
                .get(end)
                .is_some_and(|m| m.role == ChatRole::ToolResult)
            {
                end += 1;
            }
            Some(end)
        })
        .map_or(0, |boundary| boundary);

    let out = assemble_inner(
        msgs,
        budget_tokens,
        estimator,
        protected_prefix.max(cursor_boundary),
        cfg,
        memory_scores,
        spill,
    )?;
    let mut remaining = budget_tokens.saturating_sub(estimator.estimate_messages(&out.messages));
    let messages = out.messages;

    let len_before = messages.len();
    let mut messages = crate::context_engine::inject_mmd(messages, active_mmd, &mut remaining);
    let mmd_injected = messages.len() != len_before;

    let mut recall_injected = false;
    if let Some(prepend) = recall_prepend {
        recall_injected |= inject_recall_block(
            &mut messages,
            RECALL_PREPEND_MARKER,
            prepend,
            estimator,
            &mut remaining,
        );
    }
    if let Some(append) = recall_append {
        recall_injected |= inject_recall_block(
            &mut messages,
            RECALL_APPEND_MARKER,
            append,
            estimator,
            &mut remaining,
        );
    }

    Ok(IntegratedContext {
        messages,
        report: out.report,
        mmd_injected,
        recall_injected,
    })
}

/// Appends one recall block as a trailing System message if it fits the
/// remaining budget — whole or not at all. Marker-based dedup makes a second
/// call with the same content a no-op.
fn inject_recall_block(
    messages: &mut Vec<ChatMessage>,
    marker: &str,
    content: &str,
    estimator: &TokenEstimator,
    budget: &mut u64,
) -> bool {
    if content.trim().is_empty() || messages.iter().any(|m| m.content.contains(marker)) {
        return false;
    }
    let msg = ChatMessage::new(ChatRole::System, format!("{marker}\n{content}"));
    let cost = estimator.estimate_message(&msg);
    if cost > *budget {
        return false;
    }
    *budget -= cost;
    messages.push(msg);
    true
}

/// Unit score = max replaceability among its non-System messages (`None` =
/// unit not compressible, e.g. all-System). Max is used because a unit is
/// replaced whole: its most replaceable member bounds how safely a summary
/// can stand in for all of it.
fn unit_score(
    unit: &[ChatMessage],
    start: usize,
    total: usize,
    memory_scores: Option<&MemoryScoreMap>,
) -> Option<u8> {
    unit.iter()
        .enumerate()
        .filter_map(|(i, m)| score_message(m, start + i, total, memory_scores))
        .max()
}

/// Replaces one message's content with a stub, unless the stub would be as
/// long as the original (Vanta memory engine guard llm-input-l3.ts:530-538 - revert).
/// Returns the full original content when the replacement happened.
///
/// A content that is already a summary is terminal (MGR-14): it is never
/// summarized in place, so the recorded original length cannot degrade
/// (`[compacted 300 chars]` stays 300, not the 20 chars of the stub itself)
/// and payload already reported to spill is not counted as fresh loss.
fn stub_message(msg: &mut ChatMessage) -> Option<String> {
    let original = std::mem::take(&mut msg.content);
    if summary_version(&original).is_some() {
        msg.content = original;
        return None;
    }
    let original_chars = original.chars().count();
    let stub = format!("[compacted v{COMPACTION_STUB_VERSION} {original_chars} chars]");
    if stub.chars().count() >= original_chars {
        msg.content = original;
        return None;
    }
    msg.content = stub;
    Some(original)
}

/// Reborrow a spill sink so one `Option<&mut S>` can be threaded through
/// several passes in sequence (FIND-294). With a generic `S`, `as_deref_mut()`
/// is the identity and clippy rejects it as `needless_option_as_deref`; the
/// equivalent `.as_mut().map(|s| &mut **s)` is rejected as
/// `option_as_ref_deref`. The `match` spells the same reborrow in a way both
/// lints accept.
pub(crate) fn as_sink<'a, S: SpillSink + ?Sized>(
    spill: &'a mut Option<&mut S>,
) -> Option<&'a mut S> {
    match spill {
        Some(s) => Some(&mut **s),
        None => None,
    }
}

/// Version tag of the summaries [`stub_message`] writes (MGR-14). v1 stands
/// for the original content and records its char count; a stub without a tag
/// (legacy, persisted in `context/<session>/__assembled`) is also v1.
const COMPACTION_STUB_VERSION: u32 = 1;

/// Parses a compaction summary: `[compacted v<N> <chars> chars]` → `Some(N)`,
/// the legacy `[compacted <chars> chars]` → `Some(1)`, anything else → `None`.
///
/// The version is the summary generation, consumed at recompression time:
/// [`stub_message`] refuses to summarize any existing generation in place.
/// A higher generation can only come from outside the engine (promotion of a
/// regenerated summary), never from the cascade itself. Any numeric
/// generation parses (the engine only writes [`COMPACTION_STUB_VERSION`]);
/// unknown-but-numeric generations are treated as terminal, the safe side.
fn summary_version(content: &str) -> Option<u32> {
    let body = content
        .strip_prefix("[compacted ")?
        .strip_suffix(" chars]")?;
    let (version, chars) = match body.strip_prefix('v') {
        Some(tagged) => {
            let (version, chars) = tagged.split_once(' ')?;
            (version.parse::<u32>().ok()?, chars)
        }
        None => (COMPACTION_STUB_VERSION, body),
    };
    if chars.is_empty() || !chars.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(version)
}

/// Is `content` a placeholder [`stub_message`] wrote (`[compacted vN M chars]`
/// or the legacy `[compacted M chars]`)?
///
/// Used by the spill capture of the later passes (FIND-294): a stubbed message
/// was already reported to the sink with its ORIGINAL payload by the mild
/// cascade, so the aggressive/emergency passes must not report the stub as if
/// it were content — that would store the placeholder instead of the payload.
pub(crate) fn is_compaction_stub(content: &str) -> bool {
    summary_version(content).is_some()
}

/// Mild cascade: sort candidate units by score desc, walk thresholds from
/// [`INITIAL_THRESHOLD`] down to [`FLOOR_THRESHOLD`], stubbing units with
/// `score >= threshold` until under budget or
/// [`MIN_REPLACEMENTS_PER_PASS`] replacements reached.
///
/// Candidates are whole atomic units fully inside the compactable region
/// `[protected_prefix .. len - min_keep)` — a tool_call/tool_result pair can
/// never be split, and the protected prefix is never touched.
///
/// Every replaced message is reported to `spill` (when present) with its
/// full original content, immediately before the stub lands (MEMG-06).
fn mild_cascade<S: SpillSink + ?Sized>(
    msgs: Vec<ChatMessage>,
    budget: u64,
    est: &TokenEstimator,
    protected_prefix: usize,
    min_keep: usize,
    memory_scores: Option<&MemoryScoreMap>,
    mut spill: Option<&mut S>,
) -> (Vec<ChatMessage>, Vec<DiscardedUnit>) {
    let total: usize = msgs.len();
    let units = build_units(msgs);

    // Cumulative message-start index of each unit.
    let starts: Vec<usize> = units
        .iter()
        .scan(0usize, |acc, u| {
            let s = *acc;
            *acc += u.len();
            Some(s)
        })
        .collect();
    let max_end = total.saturating_sub(min_keep.max(1));

    let mut candidates: Vec<usize> = (0..units.len())
        .filter(|&ui| starts[ui] >= protected_prefix && starts[ui] + units[ui].len() <= max_end)
        .filter(|&ui| unit_score(&units[ui], starts[ui], total, memory_scores).is_some())
        .collect();
    // Score desc, index asc tie-break → deterministic.
    candidates.sort_by(|&a, &b| {
        unit_score(&units[b], starts[b], total, memory_scores)
            .cmp(&unit_score(&units[a], starts[a], total, memory_scores))
            .then(a.cmp(&b))
    });

    let mut current = units;
    let mut replaced = vec![false; current.len()];
    let mut replacements = 0usize;
    let mut discarded = Vec::new();
    'thresholds: for threshold in (FLOOR_THRESHOLD..=INITIAL_THRESHOLD).rev() {
        for &ui in &candidates {
            if replacements >= MIN_REPLACEMENTS_PER_PASS {
                break 'thresholds;
            }
            let Some(score) = unit_score(&current[ui], starts[ui], total, memory_scores) else {
                continue;
            };
            if score < threshold {
                break; // sorted desc: rest are lower at this threshold
            }
            if replaced[ui] {
                continue;
            }
            let mut changed = false;
            let mut chars_lost = 0usize;
            for msg in &mut current[ui] {
                if let Some(original) = stub_message(msg) {
                    chars_lost += original.chars().count();
                    if let Some(sink) = as_sink(&mut spill) {
                        sink.spill(msg, &original);
                    }
                    changed = true;
                }
            }
            if changed {
                if let Some(first) = current[ui].first() {
                    discarded.push(DiscardedUnit {
                        unit_start: starts[ui],
                        unit_len: current[ui].len(),
                        role: first.role,
                        reason: DiscardReason::Stubbed,
                        chars_lost,
                    });
                }
                replaced[ui] = true;
                replacements += 1;
                let flat: Vec<ChatMessage> = current.concat();
                if est.estimate_messages(&flat) <= budget {
                    break 'thresholds;
                }
            }
        }
    }

    (current.concat(), discarded)
}

/// Discard entry for one atomic unit removed from the history (FIND-691).
///
/// `chars_lost` counts only payload not already reported as stubbed: a unit
/// the mild cascade fully stubbed records 0 (its payload was lost there)
/// while `unit_len` still keeps the deleted-units partition exact.
pub(crate) fn deleted_unit_entry(unit: &[ChatMessage], unit_start: usize) -> Option<DiscardedUnit> {
    let first = unit.first()?;
    Some(DiscardedUnit {
        unit_start,
        unit_len: unit.len(),
        role: first.role,
        reason: DiscardReason::Deleted,
        chars_lost: unit
            .iter()
            .filter(|m| !is_compaction_stub(&m.content))
            .map(|m| m.content.chars().count())
            .sum(),
    })
}

/// Aggressive one-shot: delete leading whole units (single splice) until the
/// remaining history fits `budget`. Never eats into the protected prefix,
/// the last User message, or the final `min_keep` messages. Enforces Vanta memory engine's
/// minimum-delete rule (~20% of the history) so the pass is worth its cost.
///
/// Units are atomic, so no orphaned tool_results can exist past the cut —
/// the Vanta memory engine orphan-extension step (:655-660) is subsumed by `build_units`.
fn aggressive_one_shot<S: SpillSink + ?Sized>(
    msgs: Vec<ChatMessage>,
    budget: u64,
    est: &TokenEstimator,
    protected_prefix: usize,
    min_keep: usize,
    mut spill: Option<&mut S>,
) -> (
    Vec<ChatMessage>,
    Option<AggressiveBoundary>,
    Vec<DiscardedUnit>,
) {
    let total = msgs.len();
    if total == 0 {
        return (msgs, None, Vec::new());
    }
    let last_user = msgs.iter().rposition(|m| m.role == ChatRole::User);
    let hard_end = total
        .saturating_sub(min_keep.max(1))
        .min(last_user.unwrap_or(total));

    let units = build_units(msgs);
    let starts: Vec<usize> = units
        .iter()
        .scan(0usize, |acc, u| {
            let s = *acc;
            *acc += u.len();
            Some(s)
        })
        .collect();

    let eligible =
        |ui: usize| starts[ui] >= protected_prefix && starts[ui] + units[ui].len() <= hard_end;

    // Natural cut: drop leading eligible units while over budget.
    let mut cut_unit = 0usize;
    while cut_unit < units.len() && eligible(cut_unit) {
        let suffix: Vec<ChatMessage> = units[cut_unit..].concat();
        if est.estimate_messages(&suffix) <= budget {
            break;
        }
        cut_unit += 1;
    }

    // Minimum-delete rule (Vanta memory engine :648-651): delete at least ~20% of messages.
    let deleted_so_far: usize = starts.get(cut_unit).copied().unwrap_or(total);
    let min_delete = total.saturating_mul(20).saturating_add(99) / 100;
    if deleted_so_far < min_delete {
        while cut_unit < units.len() && eligible(cut_unit) && starts[cut_unit] < min_delete {
            cut_unit += 1;
        }
    }

    if cut_unit == 0 {
        return (units.concat(), None, Vec::new());
    }
    // FIND-294: every message this pass deletes is reported to the sink with
    // its content, immediately before it is dropped. Messages the mild cascade
    // already stubbed were spilled there (their ORIGINAL payload was reported),
    // so only intact ones are reported here - see `is_compaction_stub`.
    if let Some(sink) = as_sink(&mut spill) {
        for msg in units[..cut_unit].iter().flatten() {
            if is_compaction_stub(&msg.content) {
                continue;
            }
            sink.spill(msg, &msg.content);
        }
    }
    // FIND-691: one entry per deleted unit, partitioning exactly the messages
    // that leave the history (see `deleted_unit_entry`).
    let discarded: Vec<DiscardedUnit> = units[..cut_unit]
        .iter()
        .enumerate()
        .filter_map(|(i, unit)| deleted_unit_entry(unit, starts[i]))
        .collect();
    let kept: Vec<ChatMessage> = units[cut_unit..].concat();
    let boundary = AggressiveBoundary::new(starts[cut_unit], &kept);
    (kept, boundary, discarded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn est() -> TokenEstimator {
        TokenEstimator::default()
    }

    fn cfg() -> AssembleConfig {
        AssembleConfig::default()
    }

    /// Test sink: records every replacement the engine reports.
    #[derive(Default)]
    struct CollectSink {
        events: Vec<(Option<String>, ChatRole, String)>,
    }

    impl SpillSink for CollectSink {
        fn spill(&mut self, message: &ChatMessage, original: &str) {
            self.events
                .push((message.id.clone(), message.role, original.to_string()));
        }
    }

    #[test]
    fn assemble_rejects_zero_budget() {
        let err = assemble(vec![], 0, &est(), 0, &AssembleConfig::default(), None);
        assert!(matches!(err, Err(ContextError::InvalidConfig)));
    }

    #[test]
    fn stub_guard_reverts_when_stub_not_shorter() {
        let mut msg = ChatMessage::new(ChatRole::User, "x".repeat(19));
        // "[compacted v1 19 chars]" = 23 chars ≥ 19 → revert, no original.
        assert_eq!(stub_message(&mut msg), None);
        assert_eq!(msg.content, "x".repeat(19));
        let mut long = ChatMessage::new(ChatRole::User, "y".repeat(300));
        assert_eq!(stub_message(&mut long), Some("y".repeat(300)));
        assert_eq!(long.content, "[compacted v1 300 chars]");
    }

    /// MGR-14: the legacy stub (persisted before versioning) parses as v1, so
    /// the version gate is backward compatible with `__assembled` payloads.
    #[test]
    fn summary_version_parses_legacy_and_versioned_stubs() {
        assert_eq!(
            summary_version("[compacted 300 chars]"),
            Some(1),
            "legacy = v1"
        );
        assert_eq!(summary_version("[compacted v1 300 chars]"), Some(1));
        assert_eq!(summary_version("[compacted v2 300 chars]"), Some(2));
        assert_eq!(summary_version("plain content"), None);
        assert_eq!(
            summary_version("[compacted x chars]"),
            None,
            "non-numeric length"
        );
        assert_eq!(
            summary_version("[compacted v 300 chars]"),
            None,
            "empty version"
        );
    }

    /// MGR-14: a compaction summary is terminal state, not a compression
    /// candidate. Re-stubbing it would overwrite the recorded original length
    /// (`[compacted 300 chars]` → `[compacted 20 chars]`) and count payload
    /// already reported to spill as fresh loss.
    #[test]
    fn summary_is_terminal_never_restubbed() {
        let mut legacy = ChatMessage::new(ChatRole::User, "[compacted 300 chars]");
        assert_eq!(stub_message(&mut legacy), None);
        assert_eq!(legacy.content, "[compacted 300 chars]");

        let mut versioned = ChatMessage::new(ChatRole::Assistant, "[compacted v2 500 chars]");
        assert_eq!(stub_message(&mut versioned), None);
        assert_eq!(versioned.content, "[compacted v2 500 chars]");
    }

    /// MGR-14: the mild cascade consumes the summary version when it
    /// recompresses — existing summaries survive a pass that still has to
    /// stub other units.
    #[test]
    fn mild_cascade_never_restubs_existing_summaries() {
        let mut msgs = vec![
            ChatMessage::new(ChatRole::ToolResult, "[compacted 900 chars]"),
            ChatMessage::new(ChatRole::ToolResult, "[compacted v2 900 chars]"),
        ];
        for i in 0..4 {
            msgs.push(ChatMessage::new(
                ChatRole::User,
                format!("big{i} {}", "u".repeat(900)),
            ));
        }
        msgs.push(ChatMessage::new(ChatRole::User, "final"));

        let (out, _) = mild_cascade::<CollectSink>(msgs, 100, &est(), 0, 2, None, None);

        assert_eq!(
            out[0].content, "[compacted 900 chars]",
            "v1 summary must not be re-summarized"
        );
        assert_eq!(
            out[1].content, "[compacted v2 900 chars]",
            "v2 summary must not be re-summarized"
        );
        assert!(
            out.iter()
                .skip(2)
                .any(|m| m.content.starts_with("[compacted ")),
            "fixture must stub something to prove the pass ran"
        );
    }

    /// MEMG-06: every message the mild cascade replaces is reported to the
    /// sink BEFORE the stub lands, with its full pre-compaction content.
    #[test]
    fn spill_sink_receives_original_before_stub() {
        // Same shape as the mild contract test: old big tool units score
        // highest and get stubbed; recent messages survive.
        let mut msgs = Vec::new();
        for i in 0..3 {
            msgs.push(
                ChatMessage::new(ChatRole::ToolCall, format!("call{i} {}", "c".repeat(300)))
                    .with_id(format!("call_{i}")),
            );
            msgs.push(ChatMessage::new(
                ChatRole::ToolResult,
                format!("res{i} {}", "r".repeat(300)),
            ));
        }
        for i in 0..4 {
            msgs.push(ChatMessage::new(
                ChatRole::User,
                format!("recent{i} {}", "u".repeat(300)),
            ));
        }
        msgs.push(ChatMessage::new(ChatRole::User, "final question"));
        let originals = msgs.clone();

        let mut sink = CollectSink::default();
        let out = assemble_with_recall(
            msgs,
            400,
            &est(),
            0,
            &cfg(),
            None,
            None,
            None,
            None,
            None,
            Some(&mut sink),
        )
        .expect("valid budget");

        assert_eq!(out.report.mode, CompactionMode::Mild);
        // Mild replaces in place (no deletions), so output[i] still
        // corresponds to originals[i].
        let stub_count = out
            .messages
            .iter()
            .filter(|m| m.content.starts_with("[compacted "))
            .count();
        assert!(stub_count > 0, "mild must stub at least one unit");
        assert_eq!(
            sink.events.len(),
            stub_count,
            "one sink report per replaced message, no spurious reports"
        );
        for (i, m) in out.messages.iter().enumerate() {
            if m.content.starts_with("[compacted ") {
                let orig = &originals[i];
                assert!(
                    sink.events.iter().any(|(id, role, content)| {
                        *id == orig.id && *role == orig.role && content == &orig.content
                    }),
                    "stub at {i} has no sink event with its original content"
                );
            }
        }
    }

    /// MEMG-06: nothing compacted → the sink is never called (opt-in is
    /// byte-identical for hosts that pass a sink but stay under budget).
    #[test]
    fn spill_sink_silent_when_nothing_is_compacted() {
        let msgs = vec![ChatMessage::new(ChatRole::User, "u".repeat(300))];
        let mut sink = CollectSink::default();
        let out = assemble_with_recall(
            msgs,
            10_000,
            &est(),
            0,
            &cfg(),
            None,
            None,
            None,
            None,
            None,
            Some(&mut sink),
        )
        .expect("valid budget");
        assert_eq!(out.report.mode, CompactionMode::None);
        assert!(sink.events.is_empty());
    }

    /// FIND-294: the aggressive pass deletes leading units — every message it
    /// drops must reach the sink with its content, or the compaction is not
    /// reversible for hosts that keep their history nowhere else.
    #[test]
    fn spill_sink_captures_messages_deleted_by_aggressive_pass() {
        let originals: Vec<ChatMessage> = (0..30)
            .map(|i| ChatMessage::new(ChatRole::User, format!("m{i:02} {}", "y".repeat(90))))
            .collect();
        let mut sink = CollectSink::default();
        let out = assemble_with_recall(
            originals.clone(),
            150,
            &est(),
            0,
            &cfg(),
            None,
            None,
            None,
            None,
            None,
            Some(&mut sink),
        )
        .expect("valid budget");

        assert_eq!(out.report.mode, CompactionMode::Aggressive);
        let mut absent = 0;
        for orig in &originals {
            if out.messages.iter().any(|m| m.content == orig.content) {
                continue;
            }
            absent += 1;
            assert!(
                sink.events
                    .iter()
                    .any(|(_, role, content)| *role == orig.role && content == &orig.content),
                "message dropped by the aggressive pass was not spilled"
            );
        }
        assert!(absent > 0, "fixture must delete messages to prove capture");
        // A stub must never be stored in place of the payload it stands for.
        assert!(
            sink.events
                .iter()
                .all(|(_, _, content)| !is_compaction_stub(content)),
            "the sink received a [compacted N chars] placeholder as content"
        );
    }

    /// FIND-691: every stub the mild cascade writes is reported with its
    /// unit range and the exact payload lost.
    #[test]
    fn mild_pass_reports_stubbed_units() {
        use crate::context_engine::types::DiscardReason;

        let mut msgs = Vec::new();
        for i in 0..3 {
            msgs.push(
                ChatMessage::new(ChatRole::ToolCall, format!("call{i} {}", "c".repeat(300)))
                    .with_id(format!("call_{i}")),
            );
            msgs.push(ChatMessage::new(
                ChatRole::ToolResult,
                format!("res{i} {}", "r".repeat(300)),
            ));
        }
        for i in 0..4 {
            msgs.push(ChatMessage::new(
                ChatRole::User,
                format!("recent{i} {}", "u".repeat(300)),
            ));
        }
        msgs.push(ChatMessage::new(ChatRole::User, "final question"));
        let originals = msgs.clone();

        let out = assemble(msgs, 400, &est(), 0, &cfg(), None).expect("valid budget");

        assert_eq!(out.report.mode, CompactionMode::Mild);
        assert!(
            !out.report.discarded.is_empty(),
            "mild must report the units it stubbed"
        );
        for d in &out.report.discarded {
            assert_eq!(d.reason, DiscardReason::Stubbed);
            assert!(d.unit_start + d.unit_len <= originals.len());
            assert_eq!(out.messages[d.unit_start].role, d.role);
            let lost: usize = (d.unit_start..d.unit_start + d.unit_len)
                .filter(|&i| out.messages[i].content.starts_with("[compacted "))
                .map(|i| originals[i].content.chars().count())
                .sum();
            assert!(lost > 0, "every event carries a real loss");
            assert_eq!(d.chars_lost, lost);
        }
        let tool_event = out
            .report
            .discarded
            .iter()
            .find(|d| d.role == ChatRole::ToolCall)
            .expect("the old tool-call units score highest");
        assert_eq!(
            tool_event.unit_len, 2,
            "a tool-call unit includes its tool result"
        );
    }

    /// FIND-691: the aggressive cut reports every unit it deletes, and the
    /// reported ranges partition exactly the messages that left the history.
    #[test]
    fn aggressive_pass_reports_deleted_units() {
        use crate::context_engine::types::DiscardReason;

        let originals: Vec<ChatMessage> = (0..30)
            .map(|i| ChatMessage::new(ChatRole::User, format!("m{i:02} {}", "y".repeat(90))))
            .collect();
        let out = assemble(originals.clone(), 150, &est(), 0, &cfg(), None).expect("valid budget");

        assert_eq!(out.report.mode, CompactionMode::Aggressive);
        let deleted_len: usize = out
            .report
            .discarded
            .iter()
            .filter(|d| d.reason == DiscardReason::Deleted)
            .map(|d| d.unit_len)
            .sum();
        assert!(deleted_len > 0, "aggressive must report its deletions");
        assert_eq!(
            deleted_len,
            out.report.msgs_before - out.report.msgs_conserved,
            "deleted units partition exactly the messages that left the history"
        );
        for d in &out.report.discarded {
            assert!(d.unit_start + d.unit_len <= originals.len());
        }
    }

    /// FIND-691: a unit stubbed by mild and later deleted by aggressive must
    /// not count its payload twice — the delete entry carries `chars_lost` 0
    /// because the stub event already reported the original content.
    #[test]
    fn deleted_stub_units_do_not_double_count_payload() {
        use crate::context_engine::types::DiscardReason;

        let originals: Vec<ChatMessage> = (0..30)
            .map(|i| ChatMessage::new(ChatRole::User, format!("m{i:02} {}", "y".repeat(90))))
            .collect();
        let out = assemble(originals, 150, &est(), 0, &cfg(), None).expect("valid budget");
        assert_eq!(out.report.mode, CompactionMode::Aggressive);

        let stubbed: Vec<usize> = out
            .report
            .discarded
            .iter()
            .filter(|d| d.reason == DiscardReason::Stubbed)
            .map(|d| d.unit_start)
            .collect();
        let deleted_after_stub: Vec<_> = out
            .report
            .discarded
            .iter()
            .filter(|d| d.reason == DiscardReason::Deleted && stubbed.contains(&d.unit_start))
            .collect();
        assert!(
            !deleted_after_stub.is_empty(),
            "fixture must stub and then delete at least one unit"
        );
        for d in deleted_after_stub {
            assert_eq!(
                d.chars_lost, 0,
                "payload already reported as stubbed must not be counted again"
            );
        }
    }

    /// FIND-691: nothing compacted (ratio gate) → no discard entries.
    #[test]
    fn noop_pass_reports_no_discards() {
        let msgs = vec![ChatMessage::new(ChatRole::User, "short")];
        let out = assemble(msgs, 10_000, &est(), 0, &cfg(), None).expect("valid budget");
        assert_eq!(out.report.mode, CompactionMode::None);
        assert!(out.report.discarded.is_empty());
    }

    /// FIND-691: the discard list is deterministic for identical input.
    #[test]
    fn discard_report_is_deterministic() {
        let msgs: Vec<ChatMessage> = (0..12)
            .map(|i| ChatMessage::new(ChatRole::User, format!("m{i} {}", "z".repeat(120))))
            .collect();
        let first = assemble(msgs.clone(), 200, &est(), 0, &cfg(), None).expect("valid budget");
        let second = assemble(msgs, 200, &est(), 0, &cfg(), None).expect("valid budget");
        assert!(!first.report.discarded.is_empty(), "fixture must discard");
        assert_eq!(first.report, second.report);
    }
}
