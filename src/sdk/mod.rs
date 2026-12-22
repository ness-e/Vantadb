//! Public SDK surface for the VantaDB embedded client.
//! Re-exports the core types, builder, and serialization helpers.

mod api;
pub(crate) mod builder;
pub mod connect;
mod gds;
mod graph;
pub mod importers;
mod merge;
pub(crate) mod search;
pub(crate) mod serialization;
pub(crate) mod types;
pub(crate) mod version_history;

pub use api::graph::{
    CodeLinkReconcileReport, EdgeEvidence, EdgeEvidenceRecord, EdgeEvidenceReport,
    EdgeEvidenceStatus, EvidenceCandidate, EvidenceOrigin, EvidenceSpan,
};
pub use api::memory::{ForgetMode, ForgetReport, ForgetTarget};
pub use api::sharing::{
    AccessQuery, Action, GrantInput, PermDecision, ShareAssetInput, SharedOutcome, Subject,
    TeamMemberInput, TeamRole, Visibility,
};
pub use api::BulkImportReport;
pub use builder::Embedded;
pub use connect::connect;
pub use merge::{MergeOutcome, MergePolicy, MergeResult};
#[allow(deprecated)]
pub use serialization::memory_record_from_node;
/// chrono-compatible RFC 3339 rendering of `jiff::Timestamp` (FIND-652).
/// Doc-hidden: internal wire-format detail surfaced for sibling crates
/// (vanta-memory) that must emit byte-identical timestamp strings.
#[doc(hidden)]
pub use serialization::tsfmt;
pub use serialization::{
    export_line_from_record, memory_node_id, memory_record_to_node_owned, record_from_export_line,
    record_from_node, FIELD_CREATED_AT_MS, FIELD_EXPIRES_AT_MS, FIELD_KEY, FIELD_NAMESPACE,
    FIELD_PAYLOAD, FIELD_UPDATED_AT_MS, FIELD_VERSION,
};
pub use types::{
    default_confidence, AbstentionReason, Bm25TermContribution, Capabilities, ConfidenceClass,
    ContentKind, DedupPolicy, EdgeRecord, EntityBoost, EntityBoostProvenance, EntityBoostReport,
    EntityBoostedSearch, ExportIntegrityVerification, ExportManifest, ExportReport, Fields,
    FilterAny, FilterOp, GroupByConfig, HybridFusionReport, ImportReport, IndexRebuildReport,
    MemoryExportLine, MemoryFilter, MemoryFilterItem, MemoryInput, MemoryListOptions,
    MemoryListPage, MemoryMetadata, MemoryRecord, MemoryScope, MemoryScopeProvenance,
    MemoryScopeRetention, MemoryScopeValidity, MemorySearchHit, MemorySearchPage,
    MemorySearchRequest, MmrConfig, NamespaceStats, NamespaceStatsMap, NodeInput, NodeRecord,
    OperationalMetrics, QueryResult, RangeFilter, ReinforceOutcome, RuntimeProfile, ScopeAuthority,
    ScopeRetentionPolicy, ScopeTrust, ScopeVisibility, SearchExplanation, SearchExplanationHit,
    SearchHit, SearchProfileConfig, SearchProfileMode, SkillCreateInput, SkillListOptions,
    SkillListPage, SkillPatchInput, SkillRecord, SkillUpdateInput, SkillWriteResult, StorageTier,
    TextIndexAuditReport, TextIndexRepairReport, ValidWindow, Value, DERIVATION_DISCOUNT,
    EXPORT_MANIFEST_FORMAT, EXPORT_MANIFEST_SCHEMA_VERSION, MAX_DERIVATION_DEPTH,
    MAX_FILTER_ANY_BRANCHES,
};
