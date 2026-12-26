//! Record-domain SDK types: memory inputs/records, filters, listing, export.
//!
//! Pure move of the record items from `super` (FIND-49). Public paths
//! `crate::sdk::types::X` are preserved via re-exports in `super`.

use super::{u128_serde, MemoryMetadata, Value};
use crate::admission::{CONTENT_KIND_KEY, ORIGIN_KEY};
use crate::node::SparseVector;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Comparison operators for metadata filters ([`MemoryFilterItem`]).
///
/// Evaluation compares the **stored** metadata value (`actual`) against the
/// filter value with the derived [`PartialOrd`] on [`Value`] (see
/// `sdk::serialization` filter evaluation):
///
/// - Same-variant comparisons are natural: `String`/`ListString` compare
///   lexicographically, `Int`/`Float`/`ListInt`/`ListFloat` numerically,
///   `Bool`/`ListBool` by value, `DateTime`/`ListDateTime` chronologically.
/// - Cross-variant comparisons fall back to the `Value` declaration order
///   (`String < Int < Float < Bool < DateTime < … < Null`) — use same-typed
///   filter values to avoid surprises.
///
/// Values come from [`Value`] (e.g. `Value::Int(42)`), never from raw JSON
/// numbers; the CLI/adapter layers normalize before constructing a filter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FilterOp {
    /// Field equals the filter value (`==`). Any [`Value`] variant.
    Eq,
    /// Field differs from the filter value (`!=`). Any [`Value`] variant.
    Neq,
    /// Field is strictly greater than the filter value (`>`). Requires
    /// ordering — prefer same-variant values (see enum docs).
    Gt,
    /// Field is strictly less than the filter value (`<`). Requires
    /// ordering — prefer same-variant values (see enum docs).
    Lt,
    /// Field is greater than or equal to the filter value (`>=`). Requires
    /// ordering — prefer same-variant values (see enum docs).
    Gte,
    /// Field is less than or equal to the filter value (`<=`). Requires
    /// ordering — prefer same-variant values (see enum docs).
    Lte,
}

/// Un filtro individual: campo + operador + valor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryFilterItem {
    pub field: String,
    pub op: FilterOp,
    pub value: Value,
}

/// Lista de filtros combinados con AND lógico.
pub type MemoryFilter = Vec<MemoryFilterItem>;

/// Maximum number of branches accepted inside one [`FilterAny`] group
/// (FIND-180). Groups above the cap are rejected with
/// [`Error::Validation`](crate::error::Error::Validation) at the boundary and
/// again at evaluation time.
pub const MAX_FILTER_ANY_BRANCHES: usize = 64;

/// OR of AND-clauses (FIND-180), additive to the flat AND [`MemoryFilter`].
///
/// Each branch is a full AND clause ([`MemoryFilter`]); a record matches the
/// group when it matches **any** branch. When combined with a flat
/// `MemoryFilter` / `filter_ops`, both groups are ANDed.
///
/// Wire (JSON, untagged): the bare array of clauses, e.g.
/// `[[{field,op,value}, ...], ...]`. The bindings' `$or` DSL
/// (`{"$or": [{"kind": "note"}, {"kind": "message", "lang": "en"}]}`)
/// normalizes to exactly this shape.
///
/// `#[non_exhaustive]`: more group kinds (`And`, `Not`) may be added without a
/// breaking change (api-contract R-6). The untagged wire is stable only while
/// this enum has a single variant: a second group kind must land with an
/// explicitly tagged wire (a breaking wire change) or a redesign, never as a
/// silent untagged ambiguity. Nesting is NOT representable today: a branch is
/// a flat AND clause.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FilterAny {
    /// OR of AND-clauses (each clause is a [`MemoryFilter`]).
    Any(Vec<MemoryFilter>),
}

impl FilterAny {
    /// The AND-clauses of this group.
    pub fn branches(&self) -> &[MemoryFilter] {
        match self {
            FilterAny::Any(branches) => branches,
        }
    }

    /// Validate the group at a trust boundary (FIND-180):
    ///
    /// - at least one branch,
    /// - at most [`MAX_FILTER_ANY_BRANCHES`] branches,
    /// - no empty branch (an empty AND clause would match everything).
    ///
    /// Returns [`Error::Validation`](crate::error::Error::Validation) with
    /// `field = "filter_any"` on violation; bindings map it to their native
    /// error type.
    pub fn validate(&self) -> crate::error::Result<()> {
        match self {
            FilterAny::Any(branches) => {
                if branches.is_empty() {
                    return Err(crate::error::Error::Validation {
                        field: "filter_any".into(),
                        reason: "$or requires at least one branch".into(),
                    });
                }
                if branches.len() > MAX_FILTER_ANY_BRANCHES {
                    return Err(crate::error::Error::Validation {
                        field: "filter_any".into(),
                        reason: format!(
                            "$or accepts at most {MAX_FILTER_ANY_BRANCHES} branches, got {}",
                            branches.len()
                        ),
                    });
                }
                if branches.iter().any(|branch| branch.is_empty()) {
                    return Err(crate::error::Error::Validation {
                        field: "filter_any".into(),
                        reason: "each $or branch must contain at least one filter item".into(),
                    });
                }
                Ok(())
            }
        }
    }
}

/// Half-open valid-time query window `[from_ms, to_ms)` (ADR-046 §D3, SCH-03).
///
/// Semantics: a record matches when its own validity window
/// `[valid_at_ms, invalid_at_ms)` **intersects** this window — the record was
/// valid at some instant inside `[from_ms, to_ms)`. Empty or inverted windows
/// (`from_ms >= to_ms`) are rejected at the request boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ValidWindow {
    /// Start of the query window, inclusive (unix ms).
    pub from_ms: u64,
    /// End of the query window, exclusive (unix ms). Must be `> from_ms`.
    pub to_ms: u64,
}

/// Semantic default confidence for `asserted` records (D_a, ADR-046 §D4c):
/// "trust the writer". Used by `#[serde(default = "default_confidence")]` so a
/// v1 record/line without the field normalizes to `1.0` instead of `0.0`.
pub fn default_confidence() -> f32 {
    1.0
}

/// Derivation discount applied to `min(parent scores)` for `derived` records
/// (ADR-046 §D4a): `score = clamp(min(padres) × DERIVATION_DISCOUNT, 0, 1)`.
/// Module constant — no config in 0.8.0 (VER-08 may promote it).
pub const DERIVATION_DISCOUNT: f32 = 0.9;

/// Maximum accepted derivation-chain depth for `derived` records (V3,
/// ADR-046 §D4): longer chains are rejected with `Error::Validation`.
pub const MAX_DERIVATION_DEPTH: usize = 16;

/// Standard EU AI Act Art. 50 provenance metadata field names (TEC-12).
pub const META_AI_GENERATED: &str = "ai_generated";
pub const META_SYNTHESIZER_MODEL: &str = "synthesizer_model";
pub const META_CONFIDENCE_SCORE: &str = "confidence_score";
pub const META_PROMPT_HASH: &str = "prompt_hash";

/// Writer-declared content class of a memory record (proof-of-write §4.1):
/// `content` | `instruction` | `unclassified`. Stored in the reserved metadata
/// key [`crate::admission::CONTENT_KIND_KEY`]; absent or unrecognized value ⇒
/// [`ContentKind::Unclassified`] (a valid state, not a violation — D3).
/// `#[non_exhaustive]` — the vocabulary may grow without a breaking change.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    /// Plain content.
    Content,
    /// An instruction; its declared origin is read via [`MemoryRecord::origin`].
    Instruction,
    /// No class declared, or an unrecognized value (e.g. a legacy record).
    Unclassified,
}

/// Provenance class of a memory record (ADR-046 §D2):
/// `Asserted` = direct claim from a writer; `Derived` = computed by the engine
/// from `derived_from` parents. `#[non_exhaustive]` — may grow (e.g.
/// `observed`, `inferred`) without a breaking change.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ConfidenceClass {
    /// Direct claim from a writer (human/agent/import).
    #[default]
    Asserted,
    /// Computed by the engine as a function of ≥1 existing records.
    Derived,
}

impl ConfidenceClass {
    /// Wire name matching the serde representation (`"Asserted"`/`"Derived"`);
    /// used for the persisted `__vanta_confidence_class` relational field.
    /// Drift against serde is guarded by a unit test.
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            Self::Asserted => "Asserted",
            Self::Derived => "Derived",
        }
    }

    /// Parse the persisted wire name produced by [`Self::as_wire_str`].
    pub(crate) fn from_wire_str(value: &str) -> Option<Self> {
        match value {
            "Asserted" => Some(Self::Asserted),
            "Derived" => Some(Self::Derived),
            _ => None,
        }
    }
}

/// Outcome of a recalled memory as reported by the host after a recall pass
/// (MEMG-02, outcome loop): the explicit signal that feeds
/// [`crate::Embedded::reinforce`]. `#[non_exhaustive]` — the vocabulary may
/// grow (e.g. a future `PartiallyUsed`) without a breaking change.
///
/// The host declares the outcome; the engine never infers it (no silent
/// feedback). Semantics per variant are declared policy — see
/// `docs/api/scores.md` §Reinforcement:
///
/// - [`Self::Used`] — the recall resolved with this memory: confidence bumps
///   (+0.05, saturated at 1.0) and `last_validated_at_ms` is stamped, at most
///   once per rate window (5 min).
/// - [`Self::Corrected`] — the memory was wrong and had to be corrected:
///   confidence decays (−0.10, floored at 0.0). Failures do not stamp
///   `last_validated_at_ms` (success-only, MGR-12 §3.3).
/// - [`Self::Unused`] — the memory was recalled but not used: neutral (no
///   score change). Not evidence of incorrectness; recorded in the audit
///   trail so the declaration stays falsifiable.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReinforceOutcome {
    /// The recall resolved with this memory (positive signal).
    Used,
    /// The memory was wrong and the host corrected it (negative signal).
    Corrected,
    /// The memory was recalled but not used (neutral signal).
    Unused,
}

impl ReinforceOutcome {
    /// Wire name matching the serde representation (`"used"`/`"corrected"`/
    /// `"unused"`); used for audit reasons and MCP/HTTP payloads. Drift
    /// against serde is guarded by a unit test.
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            Self::Used => "used",
            Self::Corrected => "corrected",
            Self::Unused => "unused",
        }
    }

    /// Parse a wire name produced by [`Self::as_wire_str`] (exact snake_case
    /// tokens; unknown tokens → `None` — callers reject, never infer).
    pub fn from_wire_str(value: &str) -> Option<Self> {
        match value {
            "used" => Some(Self::Used),
            "corrected" => Some(Self::Corrected),
            "unused" => Some(Self::Unused),
            _ => None,
        }
    }
}

/// Stable persistent memory payload accepted by external SDKs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MemoryInput {
    /// Namespace to scope the record under.
    pub namespace: String,
    /// Unique key within the namespace.
    pub key: String,
    /// Payload text content.
    pub payload: String,
    /// Arbitrary metadata key-value pairs.
    pub metadata: MemoryMetadata,
    /// Optional embedding vector.
    pub vector: Option<Vec<f32>>,
    /// Optional sparse term-weight vector (e.g. raw-keyword weights). Sparse
    /// vectors participate in sparse-dot search alongside the dense vector.
    #[serde(default)]
    pub sparse_vector: Option<SparseVector>,
    /// Time-to-live in milliseconds from now.  The system computes
    /// ``expires_at_ms = now_ms() + ttl_ms`` server-side during ``put()``.
    /// ``None`` means the record never expires.
    pub ttl_ms: Option<u64>,
    /// Start of the validity window (ADR-046 §D8). ``None`` defaults to the
    /// record's ``created_at_ms``. ``Some(0)`` is rejected: ``0`` is the v1
    /// "unset" sentinel and is normalized to ``created_at_ms`` on read.
    #[serde(default)]
    pub valid_at_ms: Option<u64>,
    /// Provenance class (ADR-046 §D2). ``None`` = asserted (system default).
    /// ``Some(Derived)`` requires a non-empty ``derived_from`` (V1) and forbids
    /// ``confidence`` (D4b).
    #[serde(default)]
    pub confidence_class: Option<ConfidenceClass>,
    /// Declared confidence range for asserted writes; must be finite in
    /// ``[0,1]``. ``None`` = D_a (1.0) for asserted; forbidden for derived
    /// (score is computed from parents).
    #[serde(default)]
    pub confidence: Option<f32>,
    /// Same-namespace parent keys. Required (non-empty) when class = Derived;
    /// forbidden (must be ``None``/empty) when asserted (V1).
    #[serde(default)]
    pub derived_from: Option<Vec<String>>,
    /// Quarantine write-time flag (ADR-046 §D2/§D5, T1): when ``true`` a new
    /// record enters quarantine (`reason=explicit_write`) and is excluded from
    /// default retrieval until explicitly promoted. Sticky: a plain re-write
    /// of an already-quarantined key preserves the state either way (I2).
    #[serde(default)]
    pub quarantine: bool,
    /// Reason code stamped when this write enters quarantine (T1b, ADR-046
    /// §D5): the stable set is ``explicit_write`` | ``unreviewed_import`` |
    /// ``derived_promotion`` | ``policy_match`` (open: lowercase snake_case,
    /// validated at the boundary; ``policy_match`` is reserved for admission
    /// decisions). Validated whenever declared, consumed only when the write
    /// actually enters quarantine (the flag above or an admission decision);
    /// ``None`` keeps the historical default (``explicit_write`` for the
    /// flag). An admission decision always wins over a caller-declared value.
    #[serde(default)]
    pub quarantine_reason: Option<String>,
    /// Principal that applied the quarantine, paired with
    /// [`Self::quarantine_reason`] (e.g. ``system:dream_promote``). Like a
    /// writer's `origin`, it is a **declaration, not an identity**
    /// (proof-of-write D1/D3). ``None`` keeps the historical default
    /// (``system:put`` / ``system:put_batch``); a declared value must be a
    /// non-empty, control-character-free principal of at most 128 bytes.
    #[serde(default)]
    pub quarantine_by: Option<String>,
    /// Optional merge policy for multi-writer / update resolution.
    #[serde(default)]
    pub merge_policy: Option<crate::sdk::merge::MergePolicy>,
    /// Optional deduplication policy (FastGate).
    #[serde(default)]
    pub dedup_policy: Option<DedupPolicy>,
    /// Optional optimistic-concurrency check (CAS): when `Some(v)`, the write
    /// only commits if the current record version equals `v` (`Some(0)` = the
    /// record must not exist yet); otherwise it fails with
    /// `Error::ExecutionConflict` and leaves the record untouched. When set,
    /// dedup short-circuits are skipped so the version check is authoritative.
    /// `None` preserves the existing upsert behavior.
    #[serde(default)]
    pub expected_version: Option<u64>,
}

/// Policy for duplicate detection and FastGate pre-LLM routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DedupPolicy {
    /// No deduplication check. Standard KV upsert.
    #[default]
    Off,
    /// Fast exact duplicate detection (normalized content hash + namespace).
    /// If identical content exists in the namespace, reinforces existing record without creating a new node.
    Exact,
    /// FastGate semantic duplicate detection.
    /// Evaluates exact match, cosine similarity, and token Jaccard similarity.
    /// Routes to NoopReinforce, Supersede, or Add.
    Semantic,
}

impl MemoryInput {
    /// Create a new memory input with the given namespace, key, and payload.
    ///
    /// Metadata defaults to empty, vector is `None`, and TTL is `None` (no expiry).
    pub fn new(
        namespace: impl Into<String>,
        key: impl Into<String>,
        payload: impl Into<String>,
    ) -> Self {
        Self {
            namespace: namespace.into(),
            key: key.into(),
            payload: payload.into(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            valid_at_ms: None,
            confidence_class: None,
            confidence: None,
            derived_from: None,
            quarantine: false,
            quarantine_reason: None,
            quarantine_by: None,
            merge_policy: None,
            dedup_policy: None,
            expected_version: None,
        }
    }

    /// Set the deduplication policy.
    pub fn with_dedup_policy(mut self, policy: DedupPolicy) -> Self {
        self.dedup_policy = Some(policy);
        self
    }

    /// Set the merge policy.
    pub fn with_merge_policy(mut self, policy: crate::sdk::merge::MergePolicy) -> Self {
        self.merge_policy = Some(policy);
        self
    }

    /// Set the vector.
    pub fn with_vector(mut self, vector: Vec<f32>) -> Self {
        self.vector = Some(vector);
        self
    }

    /// Inject EU AI Act Art. 50 provenance metadata (TEC-12).
    pub fn with_art50_provenance(
        mut self,
        synthesizer_model: impl Into<String>,
        confidence_score: f32,
        prompt_hash: impl Into<String>,
    ) -> Self {
        self.metadata
            .insert(META_AI_GENERATED.to_string(), Value::Bool(true));
        self.metadata.insert(
            META_SYNTHESIZER_MODEL.to_string(),
            Value::String(synthesizer_model.into()),
        );
        self.metadata.insert(
            META_CONFIDENCE_SCORE.to_string(),
            Value::Float(confidence_score as f64),
        );
        self.metadata.insert(
            META_PROMPT_HASH.to_string(),
            Value::String(prompt_hash.into()),
        );
        self
    }
}

/// Stable persistent memory view returned to external SDKs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryRecord {
    /// Namespace the record belongs to.
    pub namespace: String,
    /// Unique key within the namespace.
    pub key: String,
    /// Payload text content.
    pub payload: String,
    /// Arbitrary metadata key-value pairs.
    pub metadata: MemoryMetadata,
    /// Unix-ms creation timestamp.
    pub created_at_ms: u64,
    /// Unix-ms last-update timestamp.
    pub updated_at_ms: u64,
    /// Monotonic version counter.
    pub version: u64,
    /// Deterministic node id derived from namespace and key.
    #[serde(with = "u128_serde")]
    pub node_id: u128,
    /// Optional embedding vector.
    pub vector: Option<Vec<f32>>,
    /// Optional sparse term-weight vector persisted alongside the dense vector.
    #[serde(default)]
    pub sparse_vector: Option<SparseVector>,
    /// Absolute Unix-ms timestamp after which the record is considered
    /// expired.  ``None`` means the record never expires.
    pub expires_at_ms: Option<u64>,
    /// Key (same namespace) of the record that supersedes this one (ADR-028).
    /// ``None`` means the record is current. Superseded records stay in
    /// storage (soft-dead, recoverable) but can be hidden via
    /// ``exclude_superseded`` on search/list.
    #[serde(default)]
    pub superseded_by: Option<String>,
    /// Unix-ms timestamp when the supersession was recorded (ADR-028).
    #[serde(default)]
    pub superseded_at_ms: Option<u64>,
    /// Start of the validity window `[valid_at_ms, invalid_at_ms)` — when the
    /// content reflects reality per the writer (ADR-046 §D3). Appended v2
    /// field: absent in v1 data ⇒ normalized to `created_at_ms` (the `0`
    /// value is the "unset" sentinel of the v1 boundary).
    #[serde(default)]
    pub valid_at_ms: u64,
    /// End of validity (exclusive); `None` = open (∞). Can be set
    /// retroactively (API v1.0); in 0.8.0 `supersede()` keeps it aligned with
    /// `superseded_at_ms` (ADR-046 §D3).
    #[serde(default)]
    pub invalid_at_ms: Option<u64>,
    /// Provenance class (asserted/derived) — v2 field (ADR-046 §D2).
    #[serde(default)]
    pub confidence_class: ConfidenceClass,
    /// Declared/computed confidence in `[0,1]` (a range, NOT a calibrated
    /// probability). Absent in v1 data ⇒ D_a = 1.0 (ADR-046 §D4c).
    #[serde(default = "default_confidence")]
    pub confidence: f32,
    /// Last SUCCESSFUL re-validation (None = never; failures do not touch it).
    #[serde(default)]
    pub last_validated_at_ms: Option<u64>,
    /// Same-namespace parent keys of a `derived` record (empty for asserted).
    #[serde(default)]
    pub derived_from: Vec<String>,
    /// Quarantine state: `None` = active; `Some(t)` = quarantined since `t`
    /// (sticky — a re-write preserves it; ADR-046 §D5).
    #[serde(default)]
    pub quarantined_at_ms: Option<u64>,
    /// Stable reason code: `explicit_write` | `unreviewed_import` |
    /// `derived_promotion` | `policy_match` (reserved). The code set is open
    /// (N3): producers validate lowercase snake_case; future codes don't
    /// require a schema change.
    #[serde(default)]
    pub quarantine_reason: Option<String>,
    /// Principal that applied the quarantine, or `system:<op>`.
    #[serde(default)]
    pub quarantined_by: Option<String>,
    /// Review-deadline signal (never auto-promotes; ADR-046 §D5d).
    #[serde(default)]
    pub quarantine_review_due_ms: Option<u64>,
    /// Multi-source field-level provenance mapping (`field_name -> source_id`,
    /// MEMG-22). Preserved across storage round-trips, JSONL v2 export/import,
    /// and deterministic LWW merges (`merge_record` unions keys without
    /// altering the `payload + metadata` conflict fingerprint).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub property_sources: BTreeMap<String, String>,
}

impl Default for MemoryRecord {
    /// Builder/test convenience mirroring the v1-normalization defaults:
    /// `confidence` = [`default_confidence`] (D_a), everything else zero/empty.
    /// `valid_at_ms: 0` is the documented "unset" sentinel (normalized to
    /// `created_at_ms` by the read/write boundaries).
    fn default() -> Self {
        Self {
            namespace: String::new(),
            key: String::new(),
            payload: String::new(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 0,
            updated_at_ms: 0,
            version: 0,
            node_id: 0,
            vector: None,
            sparse_vector: None,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            valid_at_ms: 0,
            invalid_at_ms: None,
            confidence_class: ConfidenceClass::Asserted,
            confidence: default_confidence(),
            last_validated_at_ms: None,
            derived_from: Vec::new(),
            quarantined_at_ms: None,
            quarantine_reason: None,
            quarantined_by: None,
            quarantine_review_due_ms: None,
            property_sources: BTreeMap::new(),
        }
    }
}

impl MemoryRecord {
    /// ADR-046 §D3 predicate (verbatim): the record is valid at `t_ms` iff
    /// `valid_at_ms <= t_ms < invalid_at_ms`; `invalid_at_ms = None` means the
    /// window is open-ended (valid forever after `valid_at_ms`).
    pub fn is_valid_at(&self, t_ms: u64) -> bool {
        self.valid_at_ms <= t_ms && self.invalid_at_ms.is_none_or(|inv| inv > t_ms)
    }

    /// True when the record's validity window `[valid_at_ms, invalid_at_ms)`
    /// intersects the query window `[from_ms, to_ms)` (ADR-046 §D3, SCH-03).
    /// Callers validate `from_ms < to_ms` at the request boundary.
    pub fn validity_overlaps(&self, from_ms: u64, to_ms: u64) -> bool {
        self.valid_at_ms < to_ms && self.invalid_at_ms.is_none_or(|inv| inv > from_ms)
    }

    /// Whether this record carries EU AI Act Art. 50 provenance metadata (TEC-12).
    pub fn is_ai_generated(&self) -> bool {
        self.metadata
            .get(META_AI_GENERATED)
            .and_then(|v| match v {
                Value::Bool(b) => Some(*b),
                _ => None,
            })
            .unwrap_or(false)
    }

    /// The Art. 50 synthesizer model name if present (TEC-12).
    pub fn synthesizer_model(&self) -> Option<&str> {
        self.metadata
            .get(META_SYNTHESIZER_MODEL)
            .and_then(|v| match v {
                Value::String(s) => Some(s.as_str()),
                _ => None,
            })
    }

    /// The Art. 50 calibrated confidence score if present (TEC-12).
    pub fn confidence_score(&self) -> Option<f32> {
        self.metadata
            .get(META_CONFIDENCE_SCORE)
            .and_then(|v| match v {
                Value::Float(f) => Some(*f as f32),
                Value::Int(i) => Some(*i as f32),
                _ => None,
            })
    }

    /// The Art. 50 prompt hash if present (TEC-12).
    pub fn prompt_hash(&self) -> Option<&str> {
        self.metadata.get(META_PROMPT_HASH).and_then(|v| match v {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        })
    }

    /// Writer-declared content class (proof-of-write §4.1). Reads the reserved
    /// [`crate::admission::CONTENT_KIND_KEY`] metadata; absent or unrecognized
    /// value ⇒ [`ContentKind::Unclassified`] (a legacy record reads
    /// `unclassified` with no migration).
    pub fn content_kind(&self) -> ContentKind {
        match self.metadata.get(CONTENT_KIND_KEY).and_then(|v| match v {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        }) {
            Some("content") => ContentKind::Content,
            Some("instruction") => ContentKind::Instruction,
            _ => ContentKind::Unclassified,
        }
    }

    /// The declared origin of an `instruction` record, if present (proof-of-write
    /// §4.1). Reads the reserved [`crate::admission::ORIGIN_KEY`] metadata
    /// verbatim; the origin is a writer declaration, not an identity (D1/D3).
    pub fn origin(&self) -> Option<&str> {
        self.metadata.get(ORIGIN_KEY).and_then(|v| match v {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        })
    }

    /// Record the provenance source for a specific field (MEMG-22).
    /// Overwrites any previous source recorded for `field`.
    pub fn track_property_source(&mut self, field: impl Into<String>, source: impl Into<String>) {
        self.property_sources.insert(field.into(), source.into());
    }

    /// Builder-style helper that records the provenance source for a specific
    /// field and returns `self` (MEMG-22).
    pub fn with_property_source(
        mut self,
        field: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        self.track_property_source(field, source);
        self
    }

    /// Returns the recorded provenance source for `field`, if any (MEMG-22).
    pub fn property_source(&self, field: &str) -> Option<&str> {
        self.property_sources.get(field).map(String::as_str)
    }
}

/// Stable list options for namespace-scoped memory records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryListOptions {
    /// Metadata key-value filters to narrow results (legacy).
    #[deprecated(note = "Use filter_ops instead")]
    #[serde(default)]
    pub filters: MemoryMetadata,

    /// Advanced metadata filters with operators.
    #[serde(default)]
    pub filter_ops: Option<MemoryFilter>,

    /// Maximum number of records to return.
    pub limit: usize,
    /// Zero-based cursor for pagination. `None` starts from the beginning.
    pub cursor: Option<usize>,
    /// When true, records that are no longer current are dropped: superseded
    /// records (ADR-028) **and** records whose validity window ended at or
    /// before now (`invalid_at_ms <= now`, ADR-046 §D3-6, SCH-03). Defaults to
    /// false: superseded/ended records remain visible.
    #[serde(default)]
    pub exclude_superseded: bool,
    /// Valid-time point (ADR-046 §D3, SCH-03): when set, only records whose
    /// validity window contains `as_of_ms` are listed
    /// (`valid_at_ms <= as_of_ms < invalid_at_ms`; `None` window end = open).
    /// `None` = no temporal filter (default unchanged).
    #[serde(default)]
    pub as_of_ms: Option<u64>,
    /// Valid-time window overlap filter (ADR-046 §D3, SCH-03): only records
    /// valid at some instant inside `[from_ms, to_ms)`. Boundary-validated
    /// (`from_ms < to_ms`). `None` = no filter (default unchanged).
    #[serde(default)]
    pub valid_window: Option<ValidWindow>,
    /// SCH-05 (ADR-046 §D5): when `false` (default) quarantined records are
    /// excluded from the page — same post-filter position as
    /// `exclude_superseded`. Opt-in with `true` to inspect the quarantine queue.
    #[serde(default)]
    pub include_quarantined: bool,
    /// Opt-in confidence filter (ADR-046 §D2, SCH-07): keep only records whose
    /// `confidence` is `>= min_confidence` (finite, within `[0, 1]` — validated
    /// at the boundary, never clamped). `None` = no filter (default unchanged).
    #[serde(default)]
    pub min_confidence: Option<f32>,
}

impl Default for MemoryListOptions {
    fn default() -> Self {
        Self {
            #[allow(deprecated)]
            filters: MemoryMetadata::new(),
            filter_ops: None,
            limit: 100,
            cursor: None,
            exclude_superseded: false,
            as_of_ms: None,
            valid_window: None,
            include_quarantined: false,
            min_confidence: None,
        }
    }
}

/// Stable list page returned by namespace-scoped scans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryListPage {
    /// Records in the current page.
    pub records: Vec<MemoryRecord>,
    /// Cursor for the next page, or `None` if this was the last page.
    pub next_cursor: Option<usize>,
}

/// Default "expiring soon" window for [`NamespaceStats`]: 24 hours.
pub const DEFAULT_EXPIRING_SOON_WINDOW_MS: u64 = 24 * 60 * 60 * 1000;

/// Per-namespace memory statistics for overview UIs (e.g. Vanta Studio HOME).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamespaceStats {
    /// Total number of records in the namespace.
    pub count: u64,
    /// Records whose TTL expires within the "expiring soon" window.
    pub expiring_soon: u64,
    /// Records whose TTL has already passed (expired).
    pub expired: u64,
    /// Number of records that have a live vector attached (TEC-14).
    #[serde(default)]
    pub live_vector_count: u64,
    /// Estimated memory/storage size in bytes for the records in this namespace (TEC-14).
    #[serde(default)]
    pub estimated_bytes: u64,
}

/// Map of namespace → [`NamespaceStats`], in BTreeMap (key-sorted) order.
pub type NamespaceStatsMap = BTreeMap<String, NamespaceStats>;

/// Stable report returned by JSONL memory export operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportReport {
    /// Number of records written to the export file.
    pub records_exported: u64,
    /// Namespaces that were included in the export.
    pub namespaces: Vec<String>,
    /// Filesystem path to the export file.
    pub path: String,
    /// Duration of the export in milliseconds.
    pub duration_ms: u64,
    /// Hex sha256 of the exact bytes written to the export file (MEMG-15).
    /// Empty when deserializing a report produced before the integrity
    /// manifest existed (`#[serde(default)]` keeps old JSON parseable).
    #[serde(default)]
    pub sha256: String,
    /// Path of the integrity manifest sidecar (`<path>.manifest.json`).
    #[serde(default)]
    pub manifest_path: String,
}

/// Export integrity manifest schema version (v1, MEMG-15).
pub const EXPORT_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Format discriminator written in the integrity manifest (MEMG-15).
pub const EXPORT_MANIFEST_FORMAT: &str = "vantadb-memory-jsonl";

/// Integrity manifest sidecar for a JSONL export (`<export>.manifest.json`).
///
/// Deterministic by construction: no wall-clock fields and `namespaces` is
/// sorted, so re-exporting unchanged data yields a byte-identical manifest
/// (git-friendly, VER-06 precedent). `sha256` is an **integrity** self-hash,
/// not a signature — see `limits` for the declared boundary (VER-02 contract:
/// an actor who edits the file and recomputes the manifest is not detected).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportManifest {
    /// Manifest schema version ([`EXPORT_MANIFEST_SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Format discriminator ([`EXPORT_MANIFEST_FORMAT`]).
    pub format: String,
    /// JSONL interchange schema version covered by this manifest (`2`).
    pub export_schema_version: u32,
    /// Number of records in the export file.
    pub records: u64,
    /// Namespaces included in the export (sorted, deduplicated).
    pub namespaces: Vec<String>,
    /// Hex sha256 over the exact bytes of the export file.
    pub sha256: String,
    /// Declared limits — always present, never silent (VER-02 contract).
    pub limits: Vec<String>,
}

/// Result of verifying an export file against its integrity manifest (MEMG-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportIntegrityVerification {
    /// Manifest schema version when a manifest was read (`0` otherwise).
    pub schema_version: u32,
    /// Path of the verified export file.
    pub path: String,
    /// `ok` (digest match), `mismatch` (digest diverged) or `no_manifest`
    /// (pre-manifest export — not verifiable, never reported as `ok`).
    pub status: String,
    /// Digest recorded in the manifest, when present.
    pub expected_sha256: Option<String>,
    /// Digest computed from the file bytes now.
    pub actual_sha256: String,
    /// Record count declared by the manifest (`0` when absent).
    pub records: u64,
    /// Namespaces declared by the manifest (empty when absent).
    pub namespaces: Vec<String>,
    /// Declared limits echoed from the manifest (empty when absent).
    pub limits: Vec<String>,
}

/// Stable report returned by JSONL memory import operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// Number of new records inserted.
    pub inserted: u64,
    /// Number of existing records updated.
    pub updated: u64,
    /// Number of lines skipped (empty lines during file import).
    pub skipped: u64,
    /// Number of records that failed to import.
    pub errors: u64,
    /// Number of records that entered quarantine because of the import
    /// `quarantine` option (T1c, ADR-046 §D5; additive v2 field).
    #[serde(default)]
    pub quarantined: u64,
    /// Duration of the import in milliseconds.
    pub duration_ms: u64,
}

/// A single JSONL export line representing one memory record at a point in time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryExportLine {
    /// Export format schema version for forward compatibility.
    pub schema_version: u32,
    /// Namespace the record belongs to.
    pub namespace: String,
    /// Unique key within the namespace.
    pub key: String,
    /// Payload text content.
    pub payload: String,
    /// Arbitrary metadata key-value pairs.
    pub metadata: MemoryMetadata,
    /// Optional embedding vector.
    pub vector: Option<Vec<f32>>,
    /// Optional sparse vector.
    #[serde(default)]
    pub sparse_vector: Option<SparseVector>,
    /// Unix-ms creation timestamp.
    pub created_at_ms: u64,
    /// Unix-ms last-update timestamp.
    pub updated_at_ms: u64,
    /// Monotonic version counter.
    pub version: u64,
    /// Optional Unix-ms expiry deadline.
    pub expires_at_ms: Option<u64>,
    /// Key (same namespace) of the record that supersedes this one (ADR-028).
    #[serde(default)]
    pub superseded_by: Option<String>,
    /// Unix-ms timestamp when the supersession was recorded (ADR-028).
    #[serde(default)]
    pub superseded_at_ms: Option<u64>,
    /// Start of the validity window (v2). Absent/0 in v1 lines ⇒ normalized to
    /// `created_at_ms` by `record_from_export_line` (ADR-046 §D7).
    #[serde(default)]
    pub valid_at_ms: u64,
    /// End of validity (v2); v1 normalization derives it from `superseded_at_ms`.
    #[serde(default)]
    pub invalid_at_ms: Option<u64>,
    /// Provenance class (v2); v1 normalization ⇒ Asserted.
    #[serde(default)]
    pub confidence_class: ConfidenceClass,
    /// Confidence in `[0,1]` (v2); v1 normalization ⇒ D_a = 1.0.
    #[serde(default = "default_confidence")]
    pub confidence: f32,
    /// Last successful re-validation (v2); v1 normalization ⇒ None.
    #[serde(default)]
    pub last_validated_at_ms: Option<u64>,
    /// Parent keys for derived records (v2); v1 normalization ⇒ empty.
    #[serde(default)]
    pub derived_from: Vec<String>,
    /// Quarantine fields (v2); v1 normalization ⇒ None ×4.
    #[serde(default)]
    pub quarantined_at_ms: Option<u64>,
    /// Stable quarantine reason code (v2).
    #[serde(default)]
    pub quarantine_reason: Option<String>,
    /// Principal that applied the quarantine (v2).
    #[serde(default)]
    pub quarantined_by: Option<String>,
    /// Review-deadline signal (v2).
    #[serde(default)]
    pub quarantine_review_due_ms: Option<u64>,
    /// Multi-source field-level provenance mapping (`field_name -> source_id`,
    /// MEMG-22). Absent in v1 lines ⇒ empty map; omitted on serialization when
    /// empty so existing v2 exports remain byte-identical.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub property_sources: BTreeMap<String, String>,
}

impl Default for MemoryExportLine {
    /// Test/builder convenience mirroring the v1-normalization defaults
    /// (`confidence` = [`default_confidence`], rest zero/empty/`None`).
    fn default() -> Self {
        Self {
            schema_version: 1,
            namespace: String::new(),
            key: String::new(),
            payload: String::new(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            created_at_ms: 0,
            updated_at_ms: 0,
            version: 0,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            valid_at_ms: 0,
            invalid_at_ms: None,
            confidence_class: ConfidenceClass::Asserted,
            confidence: default_confidence(),
            last_validated_at_ms: None,
            derived_from: Vec::new(),
            quarantined_at_ms: None,
            quarantine_reason: None,
            quarantined_by: None,
            quarantine_review_due_ms: None,
            property_sources: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// MEMG-25: multi-level memory scope (spec: docs/api/memory-scopes.md)
// ---------------------------------------------------------------------------

/// Default `agent` coordinate of a [`MemoryScope`]: matches the
/// `ProfileIsolation.agent_id` default (`"default"`) used by vanta-memory.
fn default_scope_agent() -> String {
    "default".to_string()
}

/// Multi-level scope descriptor for memory records and queries (MEMG-25,
/// spec: `docs/api/memory-scopes.md`).
///
/// A **pure descriptor**: it says where a record belongs (tenant → org →
/// project → principal → agent → session → task) and carries advisory
/// visibility/trust/authority/provenance/validity/retention/owner/writer
/// coordinates. The engine stores and echoes it; it does **not** gate reads or
/// writes on it until MGR-04 / FIND-301. It never alters identity: a record is
/// still addressed by `memory_node_id(namespace, key)`.
///
/// It complements, and does not replace, the isolation types it maps onto
/// (all in vanta-memory):
/// - `RecallScope` (`Session`/`Agent`/`Team`) is the cross-session *reach* of
///   the L1 recall pool that a host derives from [`Self::session`] /
///   [`Self::agent`].
/// - `ProfileIsolation` (`team_id`, `agent_id`) is the L2/L3 tenancy;
///   [`Self::agent`] shares its `"default"` default.
/// - `InjectionPolicy` + `RecallGovernance` are the real injection ACL;
///   [`Self::visibility`] / [`Self::trust`] are advisory inputs, never a
///   permission.
///
/// Wire: a flat JSON object under the `scope` key (unknown keys ignored,
/// missing keys take the defaults below). Every field is additive and
/// defaulted, so a legacy record reads as an all-defaults scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryScope {
    /// Top isolation root. Empty = unset. Maps to the namespace root by
    /// convention (`{tenant}/...`).
    pub tenant: String,
    /// One level below tenant. Empty = tenant scope.
    pub org: String,
    /// One level below org. Empty = org scope.
    pub project: String,
    /// `user:{id}` / `service:{id}`. Empty = unattributed (legacy records).
    pub principal: String,
    /// Agent within the principal. Defaults to `"default"` (the
    /// `ProfileIsolation.agent_id` default).
    pub agent: String,
    /// Session key (L1 `l1/<session>` semantics). Empty = none.
    pub session: String,
    /// Host task id. Empty = outside any task.
    pub task: String,
    /// Advisory reach. Never a permission: the ACL is `InjectionPolicy`.
    pub visibility: ScopeVisibility,
    /// Advisory trust of the content. Feeds future ranking (FIND-320),
    /// never gates injection.
    pub trust: ScopeTrust,
    /// The writer's declared standing, not a permission.
    pub authority: ScopeAuthority,
    /// Lineage coordinates (mirrors the MEMG-03 edges).
    pub provenance: MemoryScopeProvenance,
    /// Valid-time window (mirrors the v2 record fields, ADR-046 §D3).
    pub validity: MemoryScopeValidity,
    /// Advisory retention. No sweeper reads it yet.
    pub retention: MemoryScopeRetention,
    /// Owning principal. Empty = unowned.
    pub owner: String,
    /// Last writer. Empty = unknown (legacy).
    pub writer: String,
}

impl Default for MemoryScope {
    fn default() -> Self {
        Self {
            tenant: String::new(),
            org: String::new(),
            project: String::new(),
            principal: String::new(),
            agent: default_scope_agent(),
            session: String::new(),
            task: String::new(),
            visibility: ScopeVisibility::default(),
            trust: ScopeTrust::default(),
            authority: ScopeAuthority::default(),
            provenance: MemoryScopeProvenance::default(),
            validity: MemoryScopeValidity::default(),
            retention: MemoryScopeRetention::default(),
            owner: String::new(),
            writer: String::new(),
        }
    }
}

/// Lineage coordinates of a [`MemoryScope`] (MEMG-25): the serialized mirror
/// of the MEMG-03 lineage edges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryScopeProvenance {
    /// Namespace (or URI) the content came from. Empty = unknown.
    pub source: String,
    /// Parent keys this record derives from (same shape as
    /// [`MemoryRecord::derived_from`]).
    pub derived_from: Vec<String>,
}

/// Valid-time window of a [`MemoryScope`] (MEMG-25): mirrors the v2 record
/// [`MemoryRecord::valid_at_ms`] / [`MemoryRecord::invalid_at_ms`] fields
/// (ADR-046 §D3). `invalid_at_ms = None` is open-ended; `valid_at_ms = 0` is
/// the "unset" sentinel of the v1 boundary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryScopeValidity {
    /// Start of the window, inclusive (unix ms).
    pub valid_at_ms: u64,
    /// End of the window, exclusive (unix ms); `None` = open.
    pub invalid_at_ms: Option<u64>,
}

/// Advisory retention of a [`MemoryScope`] (MEMG-25): no sweeper reads it yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryScopeRetention {
    /// Declared time-to-live in ms; `None` = no expiry declared.
    pub ttl_ms: Option<u64>,
    /// What the host intends to do when the TTL elapses.
    pub policy: ScopeRetentionPolicy,
}

impl Default for MemoryScopeRetention {
    fn default() -> Self {
        Self {
            ttl_ms: None,
            policy: ScopeRetentionPolicy::Keep,
        }
    }
}

/// Advisory visibility of a [`MemoryScope`] (MEMG-25). Never a permission: the
/// injection ACL is `InjectionPolicy` in vanta-memory.
///
/// `#[non_exhaustive]`: the vocabulary may grow without a breaking change
/// (api-contract R-6).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScopeVisibility {
    /// Only the writer's own scope (default).
    #[default]
    Private,
    /// The writer's team.
    Team,
    /// The whole organization.
    Org,
    /// Anyone who can read the namespace.
    Public,
}

/// Advisory trust class of a [`MemoryScope`] (MEMG-25): feeds future ranking
/// (FIND-320), never gates injection (`InjectionPolicy` decides that).
///
/// `#[non_exhaustive]`: the vocabulary may grow (api-contract R-6).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScopeTrust {
    /// Declared but not verified (default).
    #[default]
    Unverified,
    /// Verified by the host.
    Verified,
    /// Authoritative source for its subject.
    Authoritative,
}

/// The writer's declared standing in a [`MemoryScope`] (MEMG-25): a
/// declaration, not a permission.
///
/// `#[non_exhaustive]`: the vocabulary may grow (api-contract R-6).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScopeAuthority {
    /// Owns the scoped data.
    Owner,
    /// Writes into the scope (default).
    #[default]
    Writer,
    /// Reads only.
    Reader,
}

/// Advisory retention policy of a [`MemoryScope`] (MEMG-25).
///
/// `#[non_exhaustive]`: the vocabulary may grow (api-contract R-6).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScopeRetentionPolicy {
    /// Keep until explicitly removed (default).
    #[default]
    Keep,
    /// Expire when the TTL elapses.
    Expire,
    /// Archive instead of deleting.
    Archive,
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    // ---- MemoryInput ----

    #[test]
    fn test_memory_input_new() {
        let input = MemoryInput::new("ns1", "key1", "payload text");
        assert_eq!(input.namespace, "ns1");
        assert_eq!(input.key, "key1");
        assert_eq!(input.payload, "payload text");
        assert!(input.metadata.is_empty());
        assert!(input.vector.is_none());
        assert!(input.ttl_ms.is_none());
        assert!(!input.quarantine, "T1 flag defaults off (zero breaking)");
    }

    #[test]
    fn test_memory_input_clone() {
        let input = MemoryInput::new("ns", "k", "p");
        let cloned = input.clone();
        assert_eq!(input, cloned);
    }

    // ---- MemoryListOptions ----

    #[test]
    fn test_memory_list_options_default() {
        let opts = MemoryListOptions::default();
        #[allow(deprecated)]
        let _ = opts.filters.is_empty();
        assert!(opts.filter_ops.is_none());
        assert_eq!(opts.limit, 100);
        assert!(opts.cursor.is_none());
    }

    // ---- MemoryListPage ----

    #[test]
    fn test_memory_list_page_empty() {
        let page = MemoryListPage {
            records: vec![],
            next_cursor: None,
        };
        assert!(page.records.is_empty());
        assert!(page.next_cursor.is_none());
    }

    // ---- Reports ----

    #[test]
    fn test_export_report() {
        let r = ExportReport {
            records_exported: 500,
            namespaces: vec!["ns1".into()],
            path: "/tmp/export.jsonl".into(),
            duration_ms: 250,
            sha256: String::new(),
            manifest_path: String::new(),
        };
        assert_eq!(r.records_exported, 500);
        assert_eq!(r.namespaces, vec!["ns1"]);
    }

    #[test]
    fn test_import_report() {
        let r = ImportReport {
            inserted: 100,
            updated: 10,
            skipped: 2,
            errors: 1,
            duration_ms: 300,
            quarantined: 3,
        };
        assert_eq!(r.inserted, 100);
        assert_eq!(r.updated, 10);
        assert_eq!(r.errors, 1);
        assert_eq!(r.quarantined, 3);
    }

    // ---- MemoryRecord ----

    #[test]
    fn test_memory_record_fields() {
        let rec = MemoryRecord {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 1000,
            updated_at_ms: 2000,
            version: 1,
            node_id: 42,
            vector: None,
            sparse_vector: None,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        assert_eq!(rec.namespace, "ns");
        assert_eq!(rec.node_id, 42);
        assert_eq!(rec.version, 1);
    }

    // ---- MemoryExportLine ----

    #[test]
    fn test_export_line() {
        let line = MemoryExportLine {
            schema_version: 1,
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            created_at_ms: 1000,
            updated_at_ms: 1000,
            version: 1,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        assert_eq!(line.schema_version, 1);
        assert_eq!(line.namespace, "ns");
    }

    // ---- MemoryInput with vector and ttl ----

    #[test]
    fn test_memory_input_with_vector_ttl() {
        let input = MemoryInput {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: [("lang".into(), Value::String("en".into()))].into(),
            vector: Some(vec![0.1, 0.2, 0.3]),
            sparse_vector: None,
            ttl_ms: Some(60000),
            ..Default::default()
        };
        assert_eq!(input.namespace, "ns");
        assert!(input.vector.is_some());
        assert_eq!(input.vector.as_ref().unwrap().len(), 3);
        assert_eq!(input.ttl_ms, Some(60000));
        assert_eq!(
            input.metadata.get("lang").unwrap(),
            &Value::String("en".into())
        );
    }

    // ---- MemoryRecord with expiry ----

    #[test]
    fn test_memory_record_with_expiry() {
        let rec = MemoryRecord {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 1000,
            updated_at_ms: 2000,
            version: 5,
            node_id: 42,
            vector: Some(vec![0.5, 0.6]),
            sparse_vector: None,
            expires_at_ms: Some(99999),
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        assert_eq!(rec.version, 5);
        assert_eq!(rec.expires_at_ms, Some(99999));
        assert_eq!(rec.vector.as_ref().unwrap().len(), 2);
    }

    #[test]
    fn test_memory_record_clone() {
        let rec = MemoryRecord {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 1000,
            updated_at_ms: 2000,
            version: 1,
            node_id: 42,
            vector: None,
            sparse_vector: None,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        let cloned = rec.clone();
        assert_eq!(rec, cloned);
    }

    // ---- MemoryListOptions custom ----

    #[test]
    fn test_memory_list_options_custom() {
        let opts = MemoryListOptions {
            #[allow(deprecated)]
            filters: [("type".into(), Value::String("doc".into()))].into(),
            filter_ops: None,
            limit: 50,
            cursor: Some(10),
            exclude_superseded: false,
            as_of_ms: None,
            valid_window: None,
            include_quarantined: false,
            min_confidence: None,
        };
        assert_eq!(opts.limit, 50);
        assert_eq!(opts.cursor, Some(10));
        #[allow(deprecated)]
        let _ = opts.filters.get("type").unwrap() == &Value::String("doc".into());
    }

    // ---- SCH-03: valid-time helpers + ValidWindow ----

    fn record_with_window(valid_at_ms: u64, invalid_at_ms: Option<u64>) -> MemoryRecord {
        MemoryRecord {
            valid_at_ms,
            invalid_at_ms,
            ..Default::default()
        }
    }

    #[test]
    fn is_valid_at_is_inclusive_at_start_exclusive_at_end() {
        let rec = record_with_window(1000, Some(2000));
        assert!(!rec.is_valid_at(999), "before start is invalid");
        assert!(rec.is_valid_at(1000), "start is inclusive");
        assert!(rec.is_valid_at(1999), "inside the window");
        assert!(!rec.is_valid_at(2000), "end is exclusive");
        assert!(!rec.is_valid_at(2001), "after end is invalid");
    }

    #[test]
    fn is_valid_at_open_ended_window_never_expires() {
        let rec = record_with_window(1000, None);
        assert!(!rec.is_valid_at(999));
        assert!(rec.is_valid_at(1000));
        assert!(rec.is_valid_at(u64::MAX));
    }

    #[test]
    fn validity_overlaps_is_half_open_intersection() {
        let rec = record_with_window(1000, Some(2000));
        assert!(!rec.validity_overlaps(0, 1000), "window ends at start");
        assert!(rec.validity_overlaps(999, 1001));
        assert!(rec.validity_overlaps(1500, 1501));
        assert!(rec.validity_overlaps(1999, 2000), "touching at end");
        assert!(!rec.validity_overlaps(2000, 3000), "window starts at end");

        let open = record_with_window(1000, None);
        assert!(
            open.validity_overlaps(0, 1001),
            "open window reaches any query window extending past valid_at"
        );
        assert!(
            !open.validity_overlaps(0, 1000),
            "query window ending exactly at valid_at does not intersect"
        );
    }

    #[test]
    fn valid_window_serialization_roundtrip_and_hash() {
        let window = ValidWindow {
            from_ms: 10,
            to_ms: 20,
        };
        let json = serde_json::to_string(&window).unwrap();
        let back: ValidWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(back, window);
        let mut set = std::collections::HashSet::new();
        assert!(set.insert(window), "ValidWindow must be hashable");
    }

    #[test]
    fn memory_list_options_temporal_fields_default_to_none_and_roundtrip() {
        let opts = MemoryListOptions::default();
        assert_eq!(opts.as_of_ms, None);
        assert_eq!(opts.valid_window, None);

        let opts = MemoryListOptions {
            as_of_ms: Some(42),
            valid_window: Some(ValidWindow {
                from_ms: 1,
                to_ms: 2,
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&opts).unwrap();
        let back: MemoryListOptions = serde_json::from_str(&json).unwrap();
        assert_eq!(back, opts);

        // Legacy JSON (pre-SCH-03) deserializes with `None` temporal defaults.
        let legacy = r#"{"filters":{},"filter_ops":null,"limit":10,"cursor":null,"exclude_superseded":true}"#;
        let back: MemoryListOptions = serde_json::from_str(legacy).unwrap();
        assert_eq!(back.as_of_ms, None);
        assert_eq!(back.valid_window, None);
        assert!(
            !back.include_quarantined,
            "legacy JSON defaults to the default-exclude view (SCH-05)"
        );
        assert!(back.exclude_superseded);
    }

    // ---- ExportReport clone ----

    #[test]
    fn test_export_report_clone() {
        let r = ExportReport {
            records_exported: 100,
            namespaces: vec!["ns1".into()],
            path: "/tmp/x.jsonl".into(),
            duration_ms: 50,
            sha256: String::new(),
            manifest_path: String::new(),
        };
        let cloned = r.clone();
        assert_eq!(r, cloned);
    }

    // ---- ImportReport clone ----

    #[test]
    fn test_import_report_clone() {
        let r = ImportReport {
            inserted: 10,
            updated: 5,
            skipped: 1,
            errors: 0,
            duration_ms: 100,
            quarantined: 0,
        };
        let cloned = r.clone();
        assert_eq!(r, cloned);
    }

    // ---- MemoryExportLine all fields ----

    #[test]
    fn test_export_line_full() {
        let line = MemoryExportLine {
            schema_version: 2,
            namespace: "ns".into(),
            key: "k".into(),
            payload: "text".into(),
            metadata: [("score".into(), Value::Float(9.5))].into(),
            vector: Some(vec![0.1, 0.2]),
            sparse_vector: None,
            created_at_ms: 1000,
            updated_at_ms: 2000,
            version: 3,
            expires_at_ms: Some(99999),
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        assert_eq!(line.schema_version, 2);
        assert_eq!(line.version, 3);
        assert!(line.vector.is_some());
        assert!(line.expires_at_ms.is_some());
    }

    // ---- MemoryListPage with data ----

    #[test]
    fn test_memory_list_page_with_data() {
        let rec = MemoryRecord {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "p".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 1,
            updated_at_ms: 2,
            version: 1,
            node_id: 1,
            vector: None,
            sparse_vector: None,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        };
        let page = MemoryListPage {
            records: vec![rec],
            next_cursor: Some(1),
        };
        assert_eq!(page.records.len(), 1);
        assert_eq!(page.next_cursor, Some(1));
    }

    // ---- v2 field defaults (ADR-046 §D2: #[serde(default)] en TODO campo nuevo) ----

    #[test]
    fn memory_record_json_v1_payload_normalizes_defaults() {
        // A v1 record JSON (13 fields, no v2 fields) deserializes with the
        // D2 defaults: confidence = D_a (1.0), class Asserted, valid_at 0
        // (unset sentinel), all Option fields None.
        let json = r#"{
            "namespace": "docs", "key": "k", "payload": "p", "metadata": {},
            "created_at_ms": 1000, "updated_at_ms": 2000, "version": 1,
            "node_id": "42", "vector": null, "expires_at_ms": null
        }"#;
        let record: MemoryRecord = serde_json::from_str(json).expect("v1 record JSON parses");
        assert_eq!(record.confidence, 1.0, "v1 absent confidence ⇒ D_a");
        assert_eq!(record.confidence_class, ConfidenceClass::Asserted);
        assert_eq!(
            record.valid_at_ms, 0,
            "0 = unset sentinel, normalized on read"
        );
        assert_eq!(record.invalid_at_ms, None);
        assert_eq!(record.last_validated_at_ms, None);
        assert!(record.derived_from.is_empty());
        assert_eq!(record.quarantined_at_ms, None);
        assert_eq!(record.quarantine_reason, None);
        assert_eq!(record.quarantined_by, None);
        assert_eq!(record.quarantine_review_due_ms, None);
    }

    #[test]
    fn memory_input_json_v1_payload_defaults_new_fields() {
        let json = r#"{"namespace": "ns", "key": "k", "payload": "p", "metadata": {}, "vector": null, "ttl_ms": null}"#;
        let input: MemoryInput = serde_json::from_str(json).expect("v1 input JSON parses");
        assert_eq!(input.valid_at_ms, None);
        assert_eq!(input.confidence_class, None);
        assert_eq!(input.confidence, None);
        assert_eq!(input.derived_from, None);
        assert!(!input.quarantine, "v1 absent quarantine flag ⇒ false (T1)");
        assert_eq!(
            input.quarantine_reason, None,
            "v1 absent reason ⇒ historical default (T1b)"
        );
        assert_eq!(
            input.quarantine_by, None,
            "v1 absent applier ⇒ historical default (T1b)"
        );
    }

    #[test]
    fn memory_input_declared_quarantine_stamps_roundtrip() {
        // T1b (ADR-046 §D5): a caller may declare the reason/applier of a
        // quarantine entry; both are additive wire fields.
        let input = MemoryInput {
            quarantine: true,
            quarantine_reason: Some("derived_promotion".into()),
            quarantine_by: Some("system:dream_promote".into()),
            ..MemoryInput::new("ns", "k", "p")
        };
        let json = serde_json::to_string(&input).unwrap();
        let back: MemoryInput = serde_json::from_str(&json).unwrap();
        assert!(back.quarantine);
        assert_eq!(back.quarantine_reason.as_deref(), Some("derived_promotion"));
        assert_eq!(back.quarantine_by.as_deref(), Some("system:dream_promote"));
    }

    #[test]
    fn memory_export_line_json_v1_defaults_confidence_to_d_a() {
        let json = r#"{"schema_version":1,"namespace":"ns","key":"k","payload":"p","metadata":{},"vector":null,"created_at_ms":1,"updated_at_ms":1,"version":1,"expires_at_ms":null}"#;
        let line: MemoryExportLine = serde_json::from_str(json).expect("v1 line parses");
        assert_eq!(line.confidence, 1.0);
        assert_eq!(line.confidence_class, ConfidenceClass::Asserted);
        assert_eq!(line.valid_at_ms, 0);
        assert_eq!(line.quarantined_at_ms, None);
    }

    #[test]
    fn confidence_class_wire_str_matches_serde() {
        // Drift guard: the persisted relational field value must equal the
        // serde wire name.
        for class in [ConfidenceClass::Asserted, ConfidenceClass::Derived] {
            let json = serde_json::to_string(&class).expect("serialize class");
            assert_eq!(json, format!("\"{}\"", class.as_wire_str()));
            assert_eq!(
                ConfidenceClass::from_wire_str(class.as_wire_str()),
                Some(class)
            );
        }
        assert_eq!(ConfidenceClass::from_wire_str("bogus"), None);
    }

    #[test]
    fn reinforce_outcome_wire_str_matches_serde() {
        // Drift guard: the audit/MCP wire names must equal the serde
        // representation, and `from_wire_str` must round-trip them.
        for outcome in [
            ReinforceOutcome::Used,
            ReinforceOutcome::Corrected,
            ReinforceOutcome::Unused,
        ] {
            let json = serde_json::to_string(&outcome).expect("serialize outcome");
            assert_eq!(json, format!("\"{}\"", outcome.as_wire_str()));
            assert_eq!(
                ReinforceOutcome::from_wire_str(outcome.as_wire_str()),
                Some(outcome)
            );
        }
        assert_eq!(
            ReinforceOutcome::from_wire_str("bogus"),
            None,
            "unknown tokens are rejected, never inferred"
        );
    }

    #[test]
    fn memory_record_default_uses_d_a_confidence() {
        let record = MemoryRecord::default();
        assert_eq!(record.confidence, default_confidence());
        assert_eq!(record.confidence_class, ConfidenceClass::Asserted);
        assert_eq!(record.valid_at_ms, 0);
    }

    #[test]
    fn confidence_class_default_is_asserted() {
        assert_eq!(ConfidenceClass::default(), ConfidenceClass::Asserted);
    }

    // ---- proof-of-write §4.1: content_kind / origin accessors ----

    fn record_with_meta(entries: &[(&str, &str)]) -> MemoryRecord {
        let mut meta = MemoryMetadata::new();
        for (k, v) in entries {
            meta.insert((*k).into(), Value::String((*v).into()));
        }
        MemoryRecord {
            metadata: meta,
            ..Default::default()
        }
    }

    #[test]
    fn content_kind_reads_content_instruction_unclassified() {
        assert_eq!(
            record_with_meta(&[(CONTENT_KIND_KEY, "content")]).content_kind(),
            ContentKind::Content
        );
        assert_eq!(
            record_with_meta(&[(CONTENT_KIND_KEY, "instruction")]).content_kind(),
            ContentKind::Instruction
        );
        assert_eq!(
            record_with_meta(&[]).content_kind(),
            ContentKind::Unclassified,
            "absent reserved key reads as unclassified (legacy record, no migration)"
        );
    }

    #[test]
    fn content_kind_unrecognized_or_non_string_is_unclassified() {
        assert_eq!(
            record_with_meta(&[(CONTENT_KIND_KEY, "bogus")]).content_kind(),
            ContentKind::Unclassified
        );
        let mut meta = MemoryMetadata::new();
        meta.insert(CONTENT_KIND_KEY.to_string(), Value::Int(7));
        assert_eq!(
            MemoryRecord {
                metadata: meta,
                ..Default::default()
            }
            .content_kind(),
            ContentKind::Unclassified
        );
    }

    #[test]
    fn origin_reads_declared_origin_or_none() {
        assert_eq!(
            record_with_meta(&[
                (CONTENT_KIND_KEY, "instruction"),
                (ORIGIN_KEY, "vanta-memory:skills"),
            ])
            .origin(),
            Some("vanta-memory:skills")
        );
        assert_eq!(
            record_with_meta(&[(CONTENT_KIND_KEY, "content")]).origin(),
            None
        );
    }

    // ---- FilterAny (FIND-180) ----

    fn eq_item(field: &str, value: Value) -> MemoryFilterItem {
        MemoryFilterItem {
            field: field.into(),
            op: FilterOp::Eq,
            value,
        }
    }

    #[test]
    fn filter_any_serde_wire_is_untagged_array_of_clauses() {
        let any = FilterAny::Any(vec![
            vec![eq_item("kind", Value::String("note".into()))],
            vec![
                eq_item("kind", Value::String("message".into())),
                eq_item("lang", Value::String("en".into())),
            ],
        ]);
        let json = serde_json::to_value(&any).expect("serialize FilterAny");
        assert!(
            json.is_array(),
            "wire is the bare array of clauses (untagged), got {json}"
        );
        assert_eq!(json.as_array().map(Vec::len), Some(2));
        let back: FilterAny = serde_json::from_value(json).expect("deserialize FilterAny");
        assert_eq!(back, any);
    }

    #[test]
    fn filter_any_validate_enforces_nonempty_and_branch_cap() {
        let branch = vec![eq_item("kind", Value::String("note".into()))];

        assert!(
            FilterAny::Any(vec![]).validate().is_err(),
            "an empty $or group is rejected, never a silent no-op"
        );
        assert!(
            FilterAny::Any(vec![vec![]]).validate().is_err(),
            "an empty AND branch matches everything - rejected"
        );
        assert!(
            FilterAny::Any(vec![branch.clone(); MAX_FILTER_ANY_BRANCHES])
                .validate()
                .is_ok(),
            "the cap itself is accepted"
        );
        let err = FilterAny::Any(vec![branch; MAX_FILTER_ANY_BRANCHES + 1])
            .validate()
            .expect_err("65 branches exceed the cap");
        assert!(matches!(
            err,
            crate::error::Error::Validation { ref field, .. } if field == "filter_any"
        ));
    }

    // ---- MEMG-25: MemoryScope (spec: docs/api/memory-scopes.md) ----

    /// Every field set, mirroring the spec's example object.
    fn full_scope() -> MemoryScope {
        MemoryScope {
            tenant: "acme".into(),
            org: "atlas".into(),
            project: "ego-desktop".into(),
            principal: "user:ada".into(),
            agent: "sub-ego-3".into(),
            session: "sess-9f2".into(),
            task: "task-51".into(),
            visibility: ScopeVisibility::Team,
            trust: ScopeTrust::Verified,
            authority: ScopeAuthority::Owner,
            provenance: MemoryScopeProvenance {
                source: "l1/sess-9f2".into(),
                derived_from: vec!["ns:parent".into()],
            },
            validity: MemoryScopeValidity {
                valid_at_ms: 1_760_572_800_000,
                invalid_at_ms: None,
            },
            retention: MemoryScopeRetention {
                ttl_ms: Some(86_400_000),
                policy: ScopeRetentionPolicy::Expire,
            },
            owner: "user:ada".into(),
            writer: "sub-ego-3".into(),
        }
    }

    #[test]
    fn memory_scope_defaults_match_the_spec_table() {
        let scope = MemoryScope::default();
        assert_eq!(scope.tenant, "");
        assert_eq!(scope.org, "");
        assert_eq!(scope.project, "");
        assert_eq!(scope.principal, "");
        assert_eq!(
            scope.agent, "default",
            "matches the ProfileIsolation.agent_id default"
        );
        assert_eq!(scope.session, "");
        assert_eq!(scope.task, "");
        assert_eq!(scope.visibility, ScopeVisibility::Private);
        assert_eq!(scope.trust, ScopeTrust::Unverified);
        assert_eq!(scope.authority, ScopeAuthority::Writer);
        assert_eq!(scope.provenance, MemoryScopeProvenance::default());
        assert_eq!(scope.validity.valid_at_ms, 0);
        assert_eq!(scope.validity.invalid_at_ms, None);
        assert_eq!(scope.retention.ttl_ms, None);
        assert_eq!(scope.retention.policy, ScopeRetentionPolicy::Keep);
        assert_eq!(scope.owner, "");
        assert_eq!(scope.writer, "");
    }

    #[test]
    fn memory_scope_json_roundtrips_every_field() {
        let scope = full_scope();
        let json = serde_json::to_string(&scope).expect("scope serializes");
        let back: MemoryScope = serde_json::from_str(&json).expect("scope parses");
        assert_eq!(back, scope);
    }

    #[test]
    fn memory_scope_missing_keys_take_defaults_and_unknown_keys_are_ignored() {
        // Wire rule: missing keys take the defaults (no sparse-map special
        // cases); unknown keys are ignored (forward compatibility).
        let back: MemoryScope = serde_json::from_str("{}").expect("empty scope parses");
        assert_eq!(back, MemoryScope::default());

        let partial: MemoryScope =
            serde_json::from_str(r#"{"tenant":"acme","future_field":{"nested":1}}"#)
                .expect("partial scope parses");
        assert_eq!(partial.tenant, "acme");
        assert_eq!(partial.agent, "default");
        assert_eq!(partial.visibility, ScopeVisibility::Private);
        assert_eq!(partial.retention.policy, ScopeRetentionPolicy::Keep);
    }

    #[test]
    fn memory_scope_wire_is_a_flat_object_with_the_spec_fields() {
        // The scope itself is flat: only provenance/validity/retention nest.
        // No identity field ever appears here (identity stays
        // memory_node_id(namespace, key)).
        let json = serde_json::to_value(full_scope()).expect("scope to json");
        let object = json.as_object().expect("scope is a JSON object");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "agent",
                "authority",
                "org",
                "owner",
                "principal",
                "project",
                "provenance",
                "retention",
                "session",
                "task",
                "tenant",
                "trust",
                "validity",
                "visibility",
                "writer",
            ]
        );
        assert!(!object.contains_key("node_id"));
        assert!(!object.contains_key("memory_node_id"));
    }

    /// Asserts the wire string and the parse roundtrip of one enum value.
    fn assert_wire_roundtrip<T>(value: T, wire: &str)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        assert_eq!(serde_json::to_string(&value).expect("serialize enum"), wire);
        let back: T = serde_json::from_str(wire).expect("parse wire back");
        assert_eq!(back, value);
    }

    #[test]
    fn memory_scope_enums_use_lowercase_wire_and_reject_unknown_tokens() {
        assert_wire_roundtrip(ScopeVisibility::Private, "\"private\"");
        assert_wire_roundtrip(ScopeVisibility::Team, "\"team\"");
        assert_wire_roundtrip(ScopeVisibility::Org, "\"org\"");
        assert_wire_roundtrip(ScopeVisibility::Public, "\"public\"");
        assert_wire_roundtrip(ScopeTrust::Unverified, "\"unverified\"");
        assert_wire_roundtrip(ScopeTrust::Verified, "\"verified\"");
        assert_wire_roundtrip(ScopeTrust::Authoritative, "\"authoritative\"");
        assert_wire_roundtrip(ScopeAuthority::Owner, "\"owner\"");
        assert_wire_roundtrip(ScopeAuthority::Writer, "\"writer\"");
        assert_wire_roundtrip(ScopeAuthority::Reader, "\"reader\"");
        assert_wire_roundtrip(ScopeRetentionPolicy::Keep, "\"keep\"");
        assert_wire_roundtrip(ScopeRetentionPolicy::Expire, "\"expire\"");
        assert_wire_roundtrip(ScopeRetentionPolicy::Archive, "\"archive\"");

        // Unknown tokens and non-lowercase casing are rejected at parse time,
        // never inferred (spec §Wire rules).
        assert!(serde_json::from_str::<ScopeVisibility>("\"bogus\"").is_err());
        assert!(serde_json::from_str::<ScopeTrust>("\"bogus\"").is_err());
        assert!(serde_json::from_str::<ScopeAuthority>("\"bogus\"").is_err());
        assert!(serde_json::from_str::<ScopeRetentionPolicy>("\"bogus\"").is_err());
        assert!(serde_json::from_str::<ScopeVisibility>("\"Team\"").is_err());
        assert!(serde_json::from_str::<ScopeTrust>("\"Verified\"").is_err());
        assert!(serde_json::from_str::<ScopeAuthority>("\"Owner\"").is_err());
        assert!(serde_json::from_str::<ScopeRetentionPolicy>("\"Keep\"").is_err());

        // Nested objects are defaulted field by field too.
        let nested: MemoryScope = serde_json::from_str(
            r#"{"retention":{"policy":"expire"},"validity":{"valid_at_ms":5}}"#,
        )
        .expect("partial nested scope parses");
        assert_eq!(nested.retention.ttl_ms, None);
        assert_eq!(nested.retention.policy, ScopeRetentionPolicy::Expire);
        assert_eq!(nested.validity.valid_at_ms, 5);
        assert_eq!(nested.validity.invalid_at_ms, None);
    }
}
