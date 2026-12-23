//! Message and report types for the context engine.
//!
//! Host-neutral wire types consumed by MEM-22 (context compaction). Typed
//! roles instead of raw JSON so the tool-call-pair guard can discriminate
//! without parsing. Serde snake_case, matching crate conventions
//! (`core/abstractions/types.rs`).

use serde::{Deserialize, Serialize};

/// Role of a chat-history message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    System,
    User,
    Assistant,
    /// Assistant tool invocation. Must always travel with its [`ChatRole::ToolResult`]s.
    ToolCall,
    /// Result of a preceding [`ChatRole::ToolCall`].
    ToolResult,
}

/// One message of the chat history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
    /// Optional wire id (e.g. a tool-call id). The offload cursor (MEM-20)
    /// references it to mark how far the history is already compacted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl ChatMessage {
    pub fn new(role: ChatRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            id: None,
        }
    }

    /// Attach a wire id (builder-style).
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// How aggressive the last compaction pass was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionMode {
    None,
    Mild,
    Aggressive,
    Emergency,
}

/// How a compaction pass disposed of one atomic unit's payload.
///
/// One entry per unit affected by a pass, recorded in
/// [`CompactionReport::discarded`]: the structured, auditable mirror of the
/// payload losses the spill sink (`SpillSink`) already receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DiscardReason {
    /// Mild cascade replaced the content with a `[compacted vN M chars]`
    /// stub (legacy `[compacted M chars]` = v1).
    Stubbed,
    /// Aggressive or emergency pass dropped the whole unit from the history.
    Deleted,
    /// Emergency pass cut a surviving message's content to the ceiling.
    Truncated,
}

/// One atomic unit whose payload a compaction pass discarded or shortened.
///
/// Entries are per-pass events, not a partition of messages: a unit stubbed by
/// the mild cascade and later deleted by the aggressive pass appears once per
/// pass (the delete entry only counts payload not already stubbed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardedUnit {
    /// Index of the unit's first message in the history the pass received.
    pub unit_start: usize,
    /// Messages in the unit. A tool call travels with its results, so this
    /// includes every contiguous `ToolResult` of a `ToolCall`.
    pub unit_len: usize,
    /// Role of the unit's first message.
    pub role: ChatRole,
    /// What the pass did to the payload.
    pub reason: DiscardReason,
    /// Content characters taken away by this event: the full replaced content
    /// for `Stubbed`, the removed content for `Deleted` (already-stubbed
    /// payload excluded), the cut-off part for `Truncated`.
    pub chars_lost: usize,
}

/// Outcome of a compaction pass (contract expected by MEM-22 / Task 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactionReport {
    pub mode: CompactionMode,
    /// Messages that survived compaction.
    pub msgs_conserved: usize,
    pub msgs_before: usize,
    pub tokens_before: u64,
    pub tokens_after: u64,
    /// Units whose payload a pass discarded or shortened, in pass order
    /// (mild → aggressive → emergency). Empty when nothing was lost; the
    /// field is skipped on the wire so old payloads stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discarded: Vec<DiscardedUnit>,
}

/// Errors of the context engine.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ContextError {
    #[error("chars_per_token must be greater than zero")]
    InvalidConfig,
    #[error("vantadb store error: {0}")]
    Store(#[from] vantadb::error::Error),
    #[error("malformed task-memory payload: {0}")]
    Payload(#[from] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_role_serde_snake_case_roundtrip() {
        for (role, tag) in [
            (ChatRole::System, "\"system\""),
            (ChatRole::User, "\"user\""),
            (ChatRole::Assistant, "\"assistant\""),
            (ChatRole::ToolCall, "\"tool_call\""),
            (ChatRole::ToolResult, "\"tool_result\""),
        ] {
            let json = serde_json::to_string(&role).unwrap();
            assert_eq!(json, tag);
            let back: ChatRole = serde_json::from_str(&json).unwrap();
            assert_eq!(back, role);
        }
    }

    #[test]
    fn compaction_report_serde_roundtrip() {
        let report = CompactionReport {
            mode: CompactionMode::Emergency,
            msgs_conserved: 3,
            msgs_before: 10,
            tokens_before: 900,
            tokens_after: 250,
            discarded: vec![DiscardedUnit {
                unit_start: 2,
                unit_len: 2,
                role: ChatRole::ToolCall,
                reason: DiscardReason::Truncated,
                chars_lost: 120,
            }],
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"msgs_conserved\""));
        assert!(json.contains("\"emergency\""));
        let back: CompactionReport = serde_json::from_str(&json).unwrap();
        assert_eq!(back, report);
    }

    #[test]
    fn discard_reason_serde_snake_case_roundtrip() {
        for (reason, tag) in [
            (DiscardReason::Stubbed, "\"stubbed\""),
            (DiscardReason::Deleted, "\"deleted\""),
            (DiscardReason::Truncated, "\"truncated\""),
        ] {
            let json = serde_json::to_string(&reason).unwrap();
            assert_eq!(json, tag);
            let back: DiscardReason = serde_json::from_str(&json).unwrap();
            assert_eq!(back, reason);
        }
    }

    /// Reports persisted before `DiscardReason` existed must keep decoding:
    /// the new field is additive with a serde default.
    #[test]
    fn compaction_report_decodes_legacy_json_without_discarded() {
        let legacy = r#"{"mode":"mild","msgs_conserved":2,"msgs_before":5,"tokens_before":100,"tokens_after":40}"#;
        let report: CompactionReport = serde_json::from_str(legacy).unwrap();
        assert_eq!(report.mode, CompactionMode::Mild);
        assert!(report.discarded.is_empty());
    }

    /// A report with no discards keeps the old wire shape (no empty array
    /// noise) so `__assembled` payloads stay byte-identical when nothing was
    /// lost.
    #[test]
    fn empty_discarded_is_skipped_on_serialization() {
        let report = CompactionReport {
            mode: CompactionMode::None,
            msgs_conserved: 1,
            msgs_before: 1,
            tokens_before: 3,
            tokens_after: 3,
            discarded: Vec::new(),
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("discarded"));
    }
}
