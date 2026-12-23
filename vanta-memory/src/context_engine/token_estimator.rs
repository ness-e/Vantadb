//! Deterministic token estimation and emergency context truncation.
//!
//! Autonomous memory pipeline `fast-token-estimate.ts` + `emergencyCompress`
//! (`offload/hooks/llm-input-l3.ts`), with the tool-call-pair guard from
//! `offload/mmd-injector.ts:231`.
//!
//! Decision D21 (amended, ADR-029): default is the chars/3 heuristic (no
//! deps). With the opt-in `precise-tokens` feature the estimator counts
//! exact cl100k_base BPE tokens via tiktoken-rs instead — precise for CJK
//! and code at the cost of ~2-6MB binary weight paid only by builds that
//! enable it.

use crate::context_engine::engine::{as_sink, deleted_unit_entry, is_compaction_stub, SpillSink};
use crate::context_engine::types::{
    ChatMessage, ChatRole, CompactionMode, CompactionReport, ContextError, DiscardReason,
    DiscardedUnit,
};

/// Marker appended to content cut by [`truncate_content`].
const TRUNCATION_MARKER: &str = "…[truncated]";

/// Emergency ceiling for a single message's content, in characters
/// (Vanta memory engine ~600-token guard ≈ 2000 chars at 3 chars/token).
const MAX_CONTENT_CHARS: usize = 2000;

/// Deterministic token estimator: `chars / chars_per_token`.
#[derive(Debug, Clone)]
pub struct TokenEstimator {
    pub chars_per_token: usize,
}

impl Default for TokenEstimator {
    fn default() -> Self {
        Self { chars_per_token: 3 }
    }
}

impl TokenEstimator {
    /// # Errors
    /// [`ContextError::InvalidConfig`] if `chars_per_token == 0`.
    pub fn new(chars_per_token: usize) -> Result<Self, ContextError> {
        if chars_per_token == 0 {
            return Err(ContextError::InvalidConfig);
        }
        Ok(Self { chars_per_token })
    }

    /// Unicode-safe (counts chars, never bytes). Total and deterministic.
    ///
    /// With the `precise-tokens` feature this returns the exact cl100k_base
    /// BPE token count (OpenAI gpt-4/3.5/ada-002 family); without it, the
    /// chars/3 heuristic.
    #[cfg(feature = "precise-tokens")]
    pub fn estimate_tokens(&self, text: &str) -> u64 {
        let bpe = tiktoken_rs::cl100k_base_singleton();
        bpe.encode_with_special_tokens(text).len() as u64
    }

    /// Unicode-safe (counts chars, never bytes). Total and deterministic.
    #[cfg(not(feature = "precise-tokens"))]
    pub fn estimate_tokens(&self, text: &str) -> u64 {
        (text.chars().count() / self.chars_per_token) as u64
    }

    /// Parity with Vanta memory engine `extractLlmVisibleText`: role line + content.
    pub fn estimate_message(&self, msg: &ChatMessage) -> u64 {
        let role = serde_json::to_string(&msg.role).unwrap_or_default();
        self.estimate_tokens(&format!("{role}\n{}", msg.content))
    }

    pub fn estimate_messages(&self, msgs: &[ChatMessage]) -> u64 {
        msgs.iter().map(|m| self.estimate_message(m)).sum()
    }
}

/// Cuts `content` to at most `max_chars` on a char boundary, appending the
/// truncation marker. Never panics on multi-byte boundaries.
pub fn truncate_content(content: &str, max_chars: usize) -> String {
    if content.chars().count() <= max_chars {
        return content.to_string();
    }
    let marker_len = TRUNCATION_MARKER.chars().count();
    if max_chars <= marker_len {
        // Not even room for the marker: hard-cut.
        return content.chars().take(max_chars).collect();
    }
    let mut out: String = content.chars().take(max_chars - marker_len).collect();
    out.push_str(TRUNCATION_MARKER);
    out
}

/// One atomic compaction unit: a standalone message, or a tool call plus its
/// contiguous results. The pair guard lives HERE — by construction a unit is
/// dropped whole, so a tool_call/tool_result pair can never be split.
pub(crate) fn build_units(msgs: Vec<ChatMessage>) -> Vec<Vec<ChatMessage>> {
    let mut units: Vec<Vec<ChatMessage>> = Vec::new();
    let mut iter = msgs.into_iter().peekable();
    while let Some(msg) = iter.next() {
        if msg.role == ChatRole::ToolCall {
            let mut unit = vec![msg];
            while matches!(iter.peek().map(|m| &m.role), Some(ChatRole::ToolResult)) {
                // peek() just returned Some ⇒ next() cannot be None (infallible).
                #[allow(clippy::expect_used)]
                unit.push(iter.next().expect("peeked element exists"));
            }
            units.push(unit);
        } else {
            units.push(vec![msg]);
        }
    }
    units
}

/// Emergency truncation: drop-from-front whole units until the history fits
/// `budget_tokens`, always keeping the last `min_keep` messages. If it still
/// exceeds, truncates the largest remaining message's content to
/// `MAX_CONTENT_CHARS`. LLM-free, deterministic.
pub fn emergency_truncate(
    msgs: Vec<ChatMessage>,
    budget_tokens: u64,
    estimator: &TokenEstimator,
    min_keep: usize,
) -> (Vec<ChatMessage>, CompactionReport) {
    emergency_truncate_with_spill::<dyn SpillSink>(msgs, budget_tokens, estimator, min_keep, None)
}

/// [`emergency_truncate`] reporting every payload it discards to `spill`
/// before it is lost (FIND-294). Messages the earlier passes already turned
/// into `[compacted vN M chars]` stubs were spilled there with their original
/// payload, so they are not reported again.
pub(crate) fn emergency_truncate_with_spill<S: SpillSink + ?Sized>(
    msgs: Vec<ChatMessage>,
    budget_tokens: u64,
    estimator: &TokenEstimator,
    min_keep: usize,
    mut spill: Option<&mut S>,
) -> (Vec<ChatMessage>, CompactionReport) {
    let msgs_before = msgs.len();
    let tokens_before = estimator.estimate_messages(&msgs);
    let mode = CompactionMode::Emergency;

    if tokens_before <= budget_tokens {
        return (
            msgs,
            CompactionReport {
                mode,
                msgs_conserved: msgs_before,
                msgs_before,
                tokens_before,
                tokens_after: tokens_before,
                discarded: Vec::new(),
            },
        );
    }

    let units = build_units(msgs);
    let total_msgs: usize = units.iter().map(Vec::len).sum();

    // Drop leading units while over budget, never eating into the last
    // `min_keep` messages.
    let mut kept_count = total_msgs;
    let mut idx = 0;
    while idx < units.len() && kept_count - units[idx].len() >= min_keep.max(1) {
        let candidate = &units[idx..];
        let candidate_tokens: u64 = candidate
            .iter()
            .flat_map(|u| u.iter())
            .map(|m| estimator.estimate_message(m))
            .sum();
        if candidate_tokens <= budget_tokens {
            break;
        }
        kept_count -= units[idx].len();
        idx += 1;
    }
    let mut kept: Vec<ChatMessage> = units[idx..].concat();

    // FIND-691: one entry per dropped unit, partitioning exactly the messages
    // that leave the history (see `deleted_unit_entry`).
    let mut discarded: Vec<DiscardedUnit> = Vec::new();
    let mut unit_start = 0usize;
    for unit in &units[..idx] {
        if let Some(event) = deleted_unit_entry(unit, unit_start) {
            discarded.push(event);
        }
        unit_start += unit.len();
    }

    // FIND-294: report every payload the drop step discards, before it is
    // gone. Stubs were already reported by the mild cascade with their
    // original payload (see `is_compaction_stub`).
    if let Some(sink) = as_sink(&mut spill) {
        for msg in units[..idx].iter().flatten() {
            if is_compaction_stub(&msg.content) {
                continue;
            }
            sink.spill(msg, &msg.content);
        }
    }

    // Still over? Truncate the largest remaining message's content.
    let mut tokens_after = estimator.estimate_messages(&kept);
    if tokens_after > budget_tokens {
        if let Some((pos, largest)) = kept
            .iter_mut()
            .enumerate()
            .max_by_key(|(_, m)| m.content.chars().count())
        {
            let original = largest.content.clone();
            let truncated = truncate_content(&original, MAX_CONTENT_CHARS);
            if truncated != original {
                if let Some(sink) = as_sink(&mut spill) {
                    if !is_compaction_stub(&original) {
                        sink.spill(largest, &original);
                    }
                }
                discarded.push(DiscardedUnit {
                    // Same reference as the `Deleted` entries: index in the
                    // history the pass received, not in `kept`.
                    unit_start: idx + pos,
                    unit_len: 1,
                    role: largest.role,
                    reason: DiscardReason::Truncated,
                    chars_lost: original.chars().count() - truncated.chars().count(),
                });
                largest.content = truncated;
            }
        }
        tokens_after = estimator.estimate_messages(&kept);
    }

    (
        kept.clone(),
        CompactionReport {
            mode,
            msgs_conserved: kept.len(),
            msgs_before,
            tokens_before,
            tokens_after,
            discarded,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context_engine::types::{ChatMessage, ChatRole};

    fn est() -> TokenEstimator {
        TokenEstimator::default()
    }

    /// Branch-invariant: empty input and determinism hold for both the
    /// chars/3 heuristic and the `precise-tokens` BPE branch.
    #[test]
    fn estimate_tokens_empty_and_deterministic() {
        let e = est();
        assert_eq!(e.estimate_tokens(""), 0);
        // Determinism.
        assert_eq!(
            e.estimate_tokens("héllo wörld 🚀"),
            e.estimate_tokens("héllo wörld 🚀")
        );
    }

    /// Exact chars/3 arithmetic — only meaningful without `precise-tokens`
    /// (with it, [`Self::estimate_tokens`] returns real cl100k BPE counts;
    /// see `precise_tokens_match_known_cl100k_golden_values`).
    #[cfg(not(feature = "precise-tokens"))]
    #[test]
    fn estimate_tokens_ascii_unicode_heuristic() {
        let e = est();
        assert_eq!(e.estimate_tokens("abcdef"), 2); // 6 chars / 3
                                                    // Unicode counts chars, not bytes ("ñáé" = 3 chars = 1 token).
        assert_eq!(e.estimate_tokens("ñáé"), 1);
    }

    #[test]
    fn estimator_rejects_zero_factor() {
        assert!(TokenEstimator::new(0).is_err());
    }

    #[test]
    fn truncate_content_respects_char_boundary() {
        assert_eq!(truncate_content("short", 10), "short");
        let long = "ñ".repeat(50);
        let cut = truncate_content(&long, 30);
        assert!(cut.ends_with(TRUNCATION_MARKER));
        assert!(cut.chars().count() <= 30);
        // max smaller than the marker → hard cut, still char-boundary safe.
        let tiny = truncate_content(&long, 5);
        assert_eq!(tiny.chars().count(), 5);
    }

    #[test]
    fn emergency_noop_when_under_budget() {
        let msgs = vec![ChatMessage::new(ChatRole::User, "hi")];
        let (_, report) = emergency_truncate(msgs.clone(), 100, &est(), 1);
        assert_eq!(report.mode, CompactionMode::Emergency);
        assert_eq!(report.msgs_conserved, 1);
        assert_eq!(report.msgs_before, 1);
        assert_eq!(report.tokens_after, report.tokens_before);
        assert!(report.discarded.is_empty());
    }

    /// FIND-691: the emergency pass reports both kinds of loss: dropped units
    /// (partitioning exactly the removed messages) and the truncation of the
    /// largest survivor with its exact char count.
    #[test]
    fn emergency_reports_deleted_units_and_truncation() {
        use crate::context_engine::types::DiscardReason;

        let originals: Vec<ChatMessage> = (0..6)
            .map(|i| ChatMessage::new(ChatRole::User, format!("{i} {}", "y".repeat(600))))
            .chain(std::iter::once(ChatMessage::new(
                ChatRole::Assistant,
                "z".repeat(10_000),
            )))
            .collect();
        let (kept, report) = emergency_truncate(originals, 10, &est(), 1);

        assert_eq!(report.mode, CompactionMode::Emergency);
        let deleted: usize = report
            .discarded
            .iter()
            .filter(|d| d.reason == DiscardReason::Deleted)
            .map(|d| d.unit_len)
            .sum();
        assert!(deleted > 0, "fixture must drop messages");
        assert_eq!(
            deleted,
            report.msgs_before - report.msgs_conserved,
            "dropped units partition exactly the messages that left the history"
        );
        let trunc = report
            .discarded
            .iter()
            .find(|d| d.reason == DiscardReason::Truncated)
            .expect("largest survivor is truncated");
        assert_eq!(trunc.unit_len, 1);
        assert_eq!(trunc.role, ChatRole::Assistant);
        // `unit_start` indexes the history the pass RECEIVED, like the
        // `Deleted` entries: the truncated message was the last input message.
        assert_eq!(trunc.unit_start, report.msgs_before - 1);
        assert_eq!(kept.len(), 1);
        assert_eq!(trunc.chars_lost, 10_000 - kept[0].content.chars().count());
    }

    #[test]
    fn tool_call_pair_never_split_by_truncation() {
        let e = est();
        let filler = "x".repeat(300); // 100 tokens each
        let msgs = vec![
            ChatMessage::new(ChatRole::User, filler.clone()),
            ChatMessage::new(ChatRole::Assistant, filler.clone()),
            ChatMessage::new(ChatRole::ToolCall, "{\"name\":\"search\"}"),
            ChatMessage::new(ChatRole::ToolResult, "[1,2,3]"),
            ChatMessage::new(ChatRole::ToolResult, "[4,5,6]"),
            ChatMessage::new(ChatRole::User, filler),
        ];
        // Budget forces drops but keeps the last message → the pair must die
        // or live together with whatever precedes it.
        let (kept, _) = emergency_truncate(msgs, 150, &e, 1);
        let has_call = kept.iter().any(|m| m.role == ChatRole::ToolCall);
        let results: usize = kept
            .iter()
            .filter(|m| m.role == ChatRole::ToolResult)
            .count();
        if has_call {
            assert_eq!(results, 2, "call present → both its results must survive");
        } else {
            assert_eq!(results, 0, "no call → no orphan results");
        }
        // min_keep respected.
        assert!(!kept.is_empty());
        assert_eq!(kept.last().map(|m| m.role), Some(ChatRole::User));
    }

    #[test]
    fn min_keep_final_messages_never_dropped() {
        let e = est();
        let msgs: Vec<ChatMessage> = (0..10)
            .map(|_| ChatMessage::new(ChatRole::User, "y".repeat(300)))
            .chain(std::iter::once(ChatMessage::new(ChatRole::User, "keep me")))
            .collect();
        let (kept, _) = emergency_truncate(msgs, 50, &e, 3);
        assert!(kept.len() >= 3);
        assert_eq!(kept.last().map(|m| m.content.as_str()), Some("keep me"));
    }

    #[test]
    fn oversized_single_message_content_gets_truncated() {
        let e = est();
        let huge = "z".repeat(10_000);
        let msgs = vec![ChatMessage::new(ChatRole::User, huge)];
        let (kept, report) = emergency_truncate(msgs, 10, &e, 1);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].content.contains(TRUNCATION_MARKER));
        assert!(report.tokens_after < report.tokens_before);
    }

    /// Test sink: records every payload reported before it is lost.
    #[derive(Default)]
    struct CollectSink {
        events: Vec<(ChatRole, String)>,
    }

    impl crate::context_engine::engine::SpillSink for CollectSink {
        fn spill(&mut self, message: &ChatMessage, original: &str) {
            self.events.push((message.role, original.to_string()));
        }
    }

    /// FIND-294: the emergency pass both drops leading units and truncates the
    /// largest survivor — each lost payload must reach the sink, or the
    /// compaction is not reversible for hosts with no other copy.
    #[test]
    fn emergency_capture_reports_dropped_and_truncated_messages() {
        let e = est();
        let originals: Vec<ChatMessage> = (0..6)
            .map(|i| ChatMessage::new(ChatRole::User, format!("{i} {}", "y".repeat(600))))
            .chain(std::iter::once(ChatMessage::new(
                ChatRole::Assistant,
                "z".repeat(10_000),
            )))
            .collect();

        let mut sink = CollectSink::default();
        let (kept, _) =
            emergency_truncate_with_spill(originals.clone(), 10, &e, 1, Some(&mut sink));

        let mut absent = 0;
        for orig in &originals {
            if kept.iter().any(|m| m.content == orig.content) {
                continue;
            }
            absent += 1;
            assert!(
                sink.events
                    .iter()
                    .any(|(role, content)| *role == orig.role && content == &orig.content),
                "message lost by the emergency pass was not spilled"
            );
        }
        assert!(absent > 0, "fixture must drop or truncate to prove capture");
    }

    // D21 amendment: exact cl100k golden counts. Values pinned against
    // tiktoken-rs 0.12; the "tiktoken is great!" case is documented in the
    // OpenAI Cookbook (cl100k_base → ["t","ik","token"," is"," great","!"]).
    #[cfg(feature = "precise-tokens")]
    #[test]
    fn precise_tokens_match_known_cl100k_golden_values() {
        use crate::context_engine::types::{ChatMessage as M, ChatRole as R};

        let e = est();
        assert_eq!(e.estimate_tokens(""), 0);
        // OpenAI Cookbook golden example.
        assert_eq!(e.estimate_tokens("tiktoken is great!"), 6);
        assert_eq!(e.estimate_tokens("hello world"), 2);

        // CJK: chars/3 would say 1 for 4 CJK chars; real cl100k count is 5.
        let cjk = "你好世界";
        assert_eq!(e.estimate_tokens(cjk), 5);
        assert!(
            e.estimate_tokens(cjk) > u64::try_from(cjk.chars().count()).expect("fits") / 3,
            "CJK must be more precise than chars/3"
        );

        // Code: braces/keywords tokenize differently than prose.
        let code = "fn main() { println!(\"hi\"); }";
        assert_eq!(e.estimate_tokens(code), 9);
        // Message-level estimate stays deterministic under the precise branch.
        let msg = M::new(R::User, cjk);
        assert_eq!(e.estimate_message(&msg), e.estimate_message(&msg));
    }
}
