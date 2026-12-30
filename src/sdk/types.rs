//! Stable public types for the VantaDB SDK boundary.
//! All types in this module are serializable and designed for third-party bindings.

use serde::de::Error as _;
use serde::de::VariantAccess as _;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod graph;
mod record;
mod search;

pub use graph::{EdgeRecord, NodeInput, NodeRecord, QueryResult};
pub use record::{
    default_confidence, ConfidenceClass, ContentKind, DedupPolicy, ExportIntegrityVerification,
    ExportManifest, ExportReport, FilterAny, FilterOp, ImportReport, MemoryExportLine,
    MemoryFilter, MemoryFilterItem, MemoryInput, MemoryListOptions, MemoryListPage, MemoryRecord,
    MemoryScope, MemoryScopeProvenance, MemoryScopeRetention, MemoryScopeValidity, NamespaceStats,
    NamespaceStatsMap, ReinforceOutcome, ScopeAuthority, ScopeRetentionPolicy, ScopeTrust,
    ScopeVisibility, ValidWindow, DEFAULT_EXPIRING_SOON_WINDOW_MS, DERIVATION_DISCOUNT,
    EXPORT_MANIFEST_FORMAT, EXPORT_MANIFEST_SCHEMA_VERSION, MAX_DERIVATION_DEPTH,
    MAX_FILTER_ANY_BRANCHES,
};
#[cfg(any(debug_assertions, test))]
pub use search::MemorySearchDebugReport;
// NOTE (AST-002): no `VantaMemorySearchDebugReport` re-export here — debug-only
// `doc(hidden)` diagnostic that never crossed the `sdk` boundary; the def-site
// alias in `search.rs` covers the migration path. Zero users post-rename.
pub use search::{
    AbstentionReason, Bm25TermContribution, EntityBoost, EntityBoostProvenance, EntityBoostReport,
    EntityBoostedSearch, GroupByConfig, HybridFusionReport, IndexRebuildReport, MemorySearchHit,
    MemorySearchPage, MemorySearchRequest, MmrConfig, RangeFilter, SearchExplanation,
    SearchExplanationHit, SearchHit, SearchProfileConfig, SearchProfileMode, TextIndexAuditReport,
    TextIndexRepairReport,
};
pub(crate) use search::{
    DerivedIndexRebuildReport, DerivedIndexState, ExpectedTextIndexEntries, SparseIndexCounts,
    SparseIndexRebuildReport, SparseIndexState, TextIndexCounts, TextIndexMutationReport,
    TextIndexRebuildReport, TextIndexState,
};
pub(crate) mod u128_serde {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(val: &u128, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&val.to_string())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<u128, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_opt(deserializer)?
            .ok_or_else(|| serde::de::Error::custom("expected u128, found null"))
    }

    /// `Option<u128>` variant (API-01): `Some` → decimal string, `None` → null.
    pub fn serialize_opt<S>(val: &Option<u128>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match val {
            Some(v) => serializer.serialize_some(&v.to_string()),
            None => serializer.serialize_none(),
        }
    }

    /// Accepts decimal strings (preferred) and legacy `u64` numbers.
    pub fn deserialize_opt<'de, D>(deserializer: D) -> Result<Option<u128>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum U128 {
            Str(String),
            Num(u64),
        }
        match Option::<U128>::deserialize(deserializer)? {
            Some(U128::Str(s)) => s.parse().map(Some).map_err(serde::de::Error::custom),
            Some(U128::Num(n)) => Ok(Some(n as u128)),
            None => Ok(None),
        }
    }
}

/// Stable runtime profile exposed to SDKs without leaking hardware internals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeProfile {
    /// High-resource profile for enterprise-class hardware (AVX-512, 16+ GB RAM).
    Enterprise,
    /// Standard server profile (AVX2/NEON, 4+ GB RAM).
    Performance,
    /// Constrained profile for low-resource devices.
    LowResource,
}

/// Stable storage tier view for external SDKs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageTier {
    /// Hot tier for frequently accessed nodes.
    Hot,
    /// Cold tier for infrequently accessed nodes.
    Cold,
}

/// Stable field value representation for external SDKs.
///
/// Serialization is externally-tagged (`{"Int":42}`) and unchanged.
/// Deserialization branches on `is_human_readable` (EGO-05):
/// - JSON-model formats (JSON, WASM `serde-wasm-bindgen`): tolerant —
///   plain scalars are accepted in addition to the tagged form (`"s"` →
///   `String`, integral numbers → `Int`, non-integral → `Float`,
///   `true/false` → `Bool`, `null` → `Null`, homogeneous arrays →
///   `List*`). Plain strings always become `String` (never `DateTime` —
///   use the tagged form for datetimes), EXCEPT the bare `"Null"`: `Null`
///   is the only unit variant and serde serializes it wrapper-less, so
///   `"Null"` reads back as `Null` (like derived) to keep roundtrips.
///   EGO-10: any other array (mixed, nested, empty) becomes [`Value::Array`]
///   and any plain object becomes [`Value::Map`] (nested objects/arrays
///   included). An object whose first key is a variant name is still
///   read as that tagged variant (`{"Int":1}` is `Int`, never a map with the
///   key `Int`) — that precedence is the one documented ambiguity.
/// - Binary formats (postcard snapshots): the exact derived
///   externally-tagged encoding, byte-identical both ways — storage
///   bytes written before this change read back unchanged. Variants are
///   addressed by declaration index, so new variants append at the end
///   ([`Value::Map`] = 11, [`Value::Array`] = 12, after [`Value::Null`] = 10).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, PartialOrd, Serialize)]
pub enum Value {
    /// UTF-8 string value.
    String(String),
    /// Signed 64-bit integer.
    Int(i64),
    /// 64-bit floating point number.
    Float(f64),
    /// Boolean value.
    Bool(bool),
    /// RFC 3339 datetime (UTC instant). FIND-652: `jiff::Timestamp` replaces
    /// `chrono::DateTime<Utc>`; the serde bytes are unchanged via
    /// `tsfmt::ser_ts` (chrono AutoSi format).
    DateTime(#[serde(serialize_with = "crate::sdk::serialization::tsfmt::ser_ts")] jiff::Timestamp),
    /// List of UTF-8 strings.
    ListString(Vec<String>),
    /// List of signed 64-bit integers.
    ListInt(Vec<i64>),
    /// List of 64-bit floating point numbers.
    ListFloat(Vec<f64>),
    /// List of booleans.
    ListBool(Vec<bool>),
    /// List of RFC 3339 datetimes (UTC instants). Same serde contract as
    /// [`Value::DateTime`].
    ListDateTime(
        #[serde(serialize_with = "crate::sdk::serialization::tsfmt::ser_ts_vec")]
        Vec<jiff::Timestamp>,
    ),
    /// Explicit null value.
    Null,
    /// Nested string-keyed map (JSON object equivalent). `BTreeMap` keeps
    /// deterministic wire bytes and the derived `PartialOrd` (EGO-10).
    Map(BTreeMap<String, Value>),
    /// Nested array of arbitrary values (JSON array equivalent). EGO-10.
    Array(Vec<Value>),
}

impl Value {
    /// Estimate the in-memory/serialized byte footprint of this value (TEC-14).
    pub fn estimated_bytes(&self) -> usize {
        match self {
            Value::String(s) => s.len(),
            Value::Int(_) | Value::Float(_) | Value::DateTime(_) => 8,
            Value::Bool(_) => 1,
            Value::ListString(l) => l.iter().map(|s| s.len()).sum(),
            Value::ListInt(l) => l.len() * 8,
            Value::ListFloat(l) => l.len() * 8,
            Value::ListBool(l) => l.len(),
            Value::ListDateTime(l) => l.len() * 8,
            Value::Null => 0,
            Value::Map(map) => map.iter().map(|(k, v)| k.len() + v.estimated_bytes()).sum(),
            Value::Array(items) => items.iter().map(Value::estimated_bytes).sum(),
        }
    }
}

struct ValueVisitor;

/// Bare-string decoding shared by `visit_str`/`visit_string`/`visit_bytes`.
///
/// `Null` is the sole unit variant, and serde serializes unit variants
/// WITHOUT the map wrapper (`Value::Null` ⇄ `"Null"`). The bare `"Null"`
/// must therefore read back as `Null` — exactly like derived Deserialize —
/// or `Serialize`/`Deserialize` roundtrips break. Every other bare string
/// is a plain `String` (EGO-05 tolerance; `Serialize` never emits them, so
/// there is no roundtrip conflict). If a unit variant is ever added, extend
/// this match.
fn plain_string_value(v: &str) -> Value {
    if v == "Null" {
        Value::Null
    } else {
        Value::String(v.to_owned())
    }
}

impl<'de> serde::de::Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a plain scalar, array, or Value object (tagged or plain)")
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(plain_string_value(v))
    }

    fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Value, E> {
        Ok(plain_string_value(&v))
    }

    fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Value, E> {
        Ok(plain_string_value(
            std::str::from_utf8(v).map_err(E::custom)?,
        ))
    }

    fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Value, E> {
        Ok(Value::Int(v))
    }

    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Value, E> {
        i64::try_from(v)
            .map(Value::Int)
            .map_err(|_| E::custom(format!("integer {v} overflows Int (i64)")))
    }

    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Value, E> {
        if !v.is_finite() {
            return Err(E::custom("non-finite float has no Value representation"));
        }
        // JS numbers arrive as f64: integral ones (e.g. `Date.now()`) keep
        // the historical Int semantics Ego tags by hand (EGO-05).
        if v.fract() == 0.0 && v >= i64::MIN as f64 && v <= i64::MAX as f64 {
            Ok(Value::Int(v as i64))
        } else {
            Ok(Value::Float(v))
        }
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Value, A::Error>
    where
        A: serde::de::SeqAccess<'de>,
    {
        let mut items: Vec<Value> = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(item) = seq.next_element::<Value>()? {
            items.push(item);
        }
        // EGO-10: an empty array has no scalar family to infer: keep it whole.
        if items.is_empty() {
            return Ok(Value::Array(items));
        }
        // ponytail: homogeneous-only fold; Int+Float mixes promote to Float
        // (that's exactly what JS `[1, 2.5]` deserializes to: all f64).
        if items.iter().all(|v| matches!(v, Value::String(_))) {
            Ok(Value::ListString(
                items
                    .into_iter()
                    .map(|v| match v {
                        Value::String(s) => s,
                        _ => unreachable!("guarded by all()"),
                    })
                    .collect(),
            ))
        } else if items.iter().all(|v| matches!(v, Value::Int(_))) {
            Ok(Value::ListInt(
                items
                    .into_iter()
                    .map(|v| match v {
                        Value::Int(i) => i,
                        _ => unreachable!("guarded by all()"),
                    })
                    .collect(),
            ))
        } else if items
            .iter()
            .all(|v| matches!(v, Value::Int(_) | Value::Float(_)))
        {
            Ok(Value::ListFloat(
                items
                    .into_iter()
                    .map(|v| match v {
                        Value::Int(i) => i as f64,
                        Value::Float(f) => f,
                        _ => unreachable!("guarded by all()"),
                    })
                    .collect(),
            ))
        } else if items.iter().all(|v| matches!(v, Value::Bool(_))) {
            Ok(Value::ListBool(
                items
                    .into_iter()
                    .map(|v| match v {
                        Value::Bool(b) => b,
                        _ => unreachable!("guarded by all()"),
                    })
                    .collect(),
            ))
        } else if items.iter().all(|v| matches!(v, Value::DateTime(_))) {
            Ok(Value::ListDateTime(
                items
                    .into_iter()
                    .map(|v| match v {
                        Value::DateTime(dt) => dt,
                        _ => unreachable!("guarded by all()"),
                    })
                    .collect(),
            ))
        } else {
            // EGO-10: anything that is not a homogeneous scalar family (maps,
            // nested arrays, mixed scalars) keeps its full shape.
            Ok(Value::Array(items))
        }
    }

    fn visit_map<A>(self, mut map: A) -> Result<Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(tag) = map.next_key::<String>()? else {
            // EGO-10: `{}` is the empty map (it used to be an error when every
            // object had to be a tag).
            return Ok(Value::Map(BTreeMap::new()));
        };
        let tagged = match tag.as_str() {
            "String" => Some(Value::String(map.next_value()?)),
            "Int" => Some(Value::Int(map.next_value()?)),
            "Float" => Some(Value::Float(map.next_value::<f64>()?)),
            "Bool" => Some(Value::Bool(map.next_value()?)),
            "DateTime" => Some(Value::DateTime(map.next_value()?)),
            "ListString" => Some(Value::ListString(map.next_value()?)),
            "ListInt" => Some(Value::ListInt(map.next_value()?)),
            "ListFloat" => Some(Value::ListFloat(map.next_value::<Vec<f64>>()?)),
            "ListBool" => Some(Value::ListBool(map.next_value()?)),
            "ListDateTime" => Some(Value::ListDateTime(map.next_value()?)),
            "Null" => {
                map.next_value::<serde::de::IgnoredAny>()?;
                Some(Value::Null)
            }
            "Map" => Some(Value::Map(map.next_value()?)),
            "Array" => Some(Value::Array(map.next_value()?)),
            _ => None,
        };
        if let Some(value) = tagged {
            // Tagged form is exactly one key; trailing keys are a malformed payload.
            if map.next_key::<String>()?.is_some() {
                return Err(A::Error::custom(
                    "tagged Value object must have exactly one key",
                ));
            }
            return Ok(value);
        }
        // EGO-10: the key is not a variant name, so this is a plain JSON object
        // (transparent JS↔Rust metadata). The first entry is already read; the
        // rest continues normally. A map key that collides with a variant name
        // is read as that variant — the documented precedence above.
        let mut entries = BTreeMap::new();
        entries.insert(tag, map.next_value()?);
        while let Some(key) = map.next_key::<String>()? {
            entries.insert(key, map.next_value()?);
        }
        Ok(Value::Map(entries))
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // EGO-05: tolerance is a human-readable (JSON-model) affair only.
        // Binary formats (postcard snapshots) keep the exact derived
        // externally-tagged encoding — byte-identical both ways.
        if deserializer.is_human_readable() {
            deserializer.deserialize_any(ValueVisitor)
        } else {
            deserializer.deserialize_enum("Value", VARIANTS, CompactVisitor)
        }
    }
}

/// Variant names in DECLARATION order — the non-human-readable branch
/// mirrors what `#[derive(Deserialize)]` generates for an
/// externally-tagged enum (postcard addresses variants by this index).
const VARIANTS: &[&str] = &[
    "String",
    "Int",
    "Float",
    "Bool",
    "DateTime",
    "ListString",
    "ListInt",
    "ListFloat",
    "ListBool",
    "ListDateTime",
    "Null",
    "Map",
    "Array",
];

/// Highest variant index the compact (postcard) decoder accepts. Derived from
/// [`VARIANTS`] so adding a variant never leaves a stale literal behind.
const MAX_VARIANT_INDEX: u8 = (VARIANTS.len() - 1) as u8;

/// Compact-enum decoding for binary formats (postcard): variant addressed
/// by declaration index (`u32`, postcard/bincode style) or by name.
/// Payload decoding is field-for-field what the derive would do, via
/// `PhantomData` seeds — the on-disk encoding is untouched.
struct CompactVisitor;

impl<'de> serde::de::Visitor<'de> for CompactVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "a tagged Value enum (variant index 0..={MAX_VARIANT_INDEX} or name plus payload)"
        )
    }

    fn visit_enum<A: serde::de::EnumAccess<'de>>(self, data: A) -> Result<Value, A::Error> {
        use std::marker::PhantomData;
        let (tag, payload): (u8, A::Variant) = data.variant_seed(TagSeed)?;
        match tag {
            0 => Ok(Value::String(payload.newtype_variant_seed(PhantomData)?)),
            1 => Ok(Value::Int(payload.newtype_variant_seed(PhantomData)?)),
            2 => Ok(Value::Float(payload.newtype_variant_seed(PhantomData)?)),
            3 => Ok(Value::Bool(payload.newtype_variant_seed(PhantomData)?)),
            4 => Ok(Value::DateTime(payload.newtype_variant_seed(PhantomData)?)),
            5 => Ok(Value::ListString(
                payload.newtype_variant_seed(PhantomData)?,
            )),
            6 => Ok(Value::ListInt(payload.newtype_variant_seed(PhantomData)?)),
            7 => Ok(Value::ListFloat(payload.newtype_variant_seed(PhantomData)?)),
            8 => Ok(Value::ListBool(payload.newtype_variant_seed(PhantomData)?)),
            9 => Ok(Value::ListDateTime(
                payload.newtype_variant_seed(PhantomData)?,
            )),
            10 => {
                payload.unit_variant()?;
                Ok(Value::Null)
            }
            11 => Ok(Value::Map(payload.newtype_variant_seed(PhantomData)?)),
            12 => Ok(Value::Array(payload.newtype_variant_seed(PhantomData)?)),
            // Unreachable while TagSeed validates against MAX_VARIANT_INDEX:
            // adding a variant to VARIANTS without its arm lands here.
            other => Err(serde::de::Error::invalid_value(
                serde::de::Unexpected::Unsigned(u64::from(other)),
                &self,
            )),
        }
    }
}

/// Variant seed accepting a postcard-style `u32` index or a name.
/// Index order MUST match the `Value` declaration order (= `VARIANTS`).
struct TagSeed;

impl<'de> serde::de::DeserializeSeed<'de> for TagSeed {
    type Value = u8;

    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<u8, D::Error> {
        deserializer.deserialize_identifier(TagVisitor)
    }
}

struct TagVisitor;

impl serde::de::Visitor<'_> for TagVisitor {
    type Value = u8;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Value variant index (0..={MAX_VARIANT_INDEX}) or name")
    }

    fn visit_u32<E: serde::de::Error>(self, v: u32) -> Result<u8, E> {
        u8::try_from(v)
            .ok()
            .filter(|&i| i <= MAX_VARIANT_INDEX)
            .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Unsigned(u64::from(v)), &self))
    }

    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<u8, E> {
        u8::try_from(v)
            .ok()
            .filter(|&i| i <= MAX_VARIANT_INDEX)
            .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Unsigned(v), &self))
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<u8, E> {
        VARIANTS
            .iter()
            .position(|&name| name == v)
            .map(|i| i as u8)
            .ok_or_else(|| E::unknown_variant(v, VARIANTS))
    }
}

impl Value {
    /// Flatten list/array variants into individual scalar values for index
    /// storage. Nested maps are not scalar index entries and yield nothing;
    /// other variants return a single-element vector containing a clone of self.
    pub fn to_index_values(&self) -> Vec<Value> {
        match self {
            Value::ListString(vec) => vec.iter().map(|s| Value::String(s.clone())).collect(),
            Value::ListInt(vec) => vec.iter().map(|&i| Value::Int(i)).collect(),
            Value::ListFloat(vec) => vec.iter().map(|&f| Value::Float(f)).collect(),
            Value::ListBool(vec) => vec.iter().map(|&b| Value::Bool(b)).collect(),
            Value::ListDateTime(vec) => vec.iter().map(|&dt| Value::DateTime(dt)).collect(),
            Value::Array(items) => items.iter().flat_map(Value::to_index_values).collect(),
            Value::Map(_) => Vec::new(),
            other => vec![other.clone()],
        }
    }
}

/// Stable relational fields map for external SDKs.
pub type Fields = BTreeMap<String, Value>;

/// Stable metadata map for persistent memory records.
pub type MemoryMetadata = Fields;

/// Stable snapshot of operational metrics used for validation and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationalMetrics {
    /// Engine startup duration in milliseconds.
    pub startup_ms: u64,
    /// WAL replay duration in milliseconds.
    pub wal_replay_ms: u64,
    /// Number of records replayed from the WAL during startup.
    pub wal_records_replayed: u64,
    /// ANN index rebuild duration in milliseconds.
    pub ann_rebuild_ms: u64,
    /// Number of nodes scanned during the last ANN rebuild.
    pub ann_rebuild_scanned_nodes: u64,
    /// Derived (namespace/payload) index rebuild duration in milliseconds.
    pub derived_rebuild_ms: u64,
    /// Text index rebuild duration in milliseconds.
    pub text_index_rebuild_ms: u64,
    /// Total text index postings written.
    pub text_postings_written: u64,
    /// Total text index repairs triggered.
    pub text_index_repairs: u64,
    /// Total BM25 lexical queries executed.
    pub text_lexical_queries: u64,
    /// Cumulative time spent on BM25 lexical queries in milliseconds.
    pub text_lexical_query_ms: u64,
    /// Total BM25 candidates scored across all queries.
    pub text_candidates_scored: u64,
    /// Total text index consistency audits performed.
    pub text_consistency_audits: u64,
    /// Total text index consistency audits that detected drift.
    pub text_consistency_audit_failures: u64,
    /// Cumulative time spent on hybrid queries in milliseconds.
    pub hybrid_query_ms: u64,
    /// Total unique candidates fused across all hybrid queries.
    pub hybrid_candidates_fused: u64,
    /// Total queries planned as hybrid (text+vector).
    pub planner_hybrid_queries: u64,
    /// Total queries planned as text-only.
    pub planner_text_only_queries: u64,
    /// Total queries planned as vector-only.
    pub planner_vector_only_queries: u64,
    /// Total records exported.
    pub records_exported: u64,
    /// Total records imported.
    pub records_imported: u64,
    /// Total import errors encountered.
    pub import_errors: u64,
    /// Total derived index prefix scans performed.
    pub derived_prefix_scans: u64,
    /// Total fallbacks to full scan when derived index was absent.
    pub derived_full_scan_fallbacks: u64,
    /// Process resident set size in bytes (OS-reported).
    pub process_rss_bytes: u64,
    /// Process virtual memory in bytes (OS-reported).
    pub process_virtual_bytes: u64,
    /// Number of nodes in the HNSW index.
    pub hnsw_nodes_count: u64,
    /// Estimated logical footprint of HNSW allocations.
    pub hnsw_logical_bytes: u64,
    /// OS-reported resident bytes for mmap-backed files when available.
    pub mmap_resident_bytes: Option<u64>,
    /// Number of entries in the volatile hot-node cache.
    pub volatile_cache_entries: u64,
    /// Maximum capacity in bytes for the volatile cache.
    pub volatile_cache_cap_bytes: u64,
    /// Bytes allocated by jemalloc, if available.
    pub jemalloc_allocated_bytes: Option<u64>,
    /// Bytes in active pages allocated by jemalloc, if available.
    pub jemalloc_active_bytes: Option<u64>,
    /// Bytes dedicated to jemalloc metadata, if available.
    pub jemalloc_metadata_bytes: Option<u64>,
    /// Bytes in resident pages allocated by jemalloc, if available.
    pub jemalloc_resident_bytes: Option<u64>,
    /// Bytes mapped by jemalloc, if available.
    pub jemalloc_mapped_bytes: Option<u64>,
    /// Bytes in retained pages by jemalloc, if available.
    pub jemalloc_retained_bytes: Option<u64>,
    /// L1 extraction latency in milliseconds (last observed; Vanta memory engine metric-tracking-l1).
    pub l1_extraction_latency_ms: u64,
    /// L1 dedup latency in milliseconds (last observed).
    pub l1_dedup_latency_ms: u64,
    /// L2 extraction latency in milliseconds (last observed; Vanta memory engine metric-tracking-l2).
    pub l2_extraction_latency_ms: u64,
    /// L2 LLM call duration in milliseconds (last observed).
    pub l2_llm_duration_ms: u64,
    /// L3 generation latency in milliseconds (last observed; Vanta memory engine metric-tracking-l3).
    pub l3_generation_latency_ms: u64,
    /// Persona context length before L3 update.
    pub persona_length_before: u64,
    /// Persona context length after L3 update.
    pub persona_length_after: u64,
    /// Persona drift ratio scaled by 10_000 (basis points; 10_000 == 1.0).
    pub persona_drift_ratio: u64,
    /// Total recall queries that produced at least one hit.
    pub recall_hit_count: u64,
    /// Best recall hit score scaled by 10_000 (basis points; 10_000 == 1.0).
    pub recall_top_score: u64,
    /// Recall query latency in milliseconds (last observed; Vanta memory engine metric-tracking-recall).
    pub recall_latency_ms: u64,
    /// Recall strategy code used by the last query: 0=skipped, 1=keyword, 2=embedding, 3=hybrid.
    pub recall_strategy: u64,
    /// Offload (memory compaction) latency in milliseconds (last observed).
    pub offload_latency_ms: u64,
    /// FIND-1066: live gauge — records currently in quarantine (all namespaces).
    /// Computed on read, not a process counter.
    pub quarantined_records: u64,
    /// FIND-1066: live gauge — quarantined records past their review deadline.
    pub quarantine_overdue_records: u64,
}

/// Stable capabilities summary exposed to external SDKs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Current runtime performance profile.
    pub runtime_profile: RuntimeProfile,
    /// Whether the database persists data to disk.
    pub persistence: bool,
    /// Whether vector search via HNSW is available.
    pub vector_search: bool,
    /// Whether IQL query parsing and execution is available.
    pub iql_queries: bool,
    /// Whether the database is in read-only mode.
    pub read_only: bool,
}

/// A single immutable version of a skill (agent skill / memory skill).
///
/// Skills are versioned: every successful `update`/`patch` appends a new
/// version and flips `is_head` on the previous head. `content_hash` enables
/// idempotent writes (same content → no-op), `expires_at` drives TTL cleanup
/// that keeps the most recent non-head versions (KEEP_RECENT = 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRecord {
    /// Stable skill identifier (e.g. `skl-...`), immutable across versions.
    pub skill_id: String,
    /// Monotonic version number, starting at 1.
    pub version: u64,
    /// Whether this version is the current head of the skill.
    pub is_head: bool,
    /// Owning agent identifier — part of the unique `(owner_agent, name)` key.
    pub owner_agent: String,
    /// Skill name — part of the unique `(owner_agent, name)` key. Immutable.
    pub name: String,
    /// Human-readable skill description.
    pub description: String,
    /// Skill body content (e.g. the SKILL.md text).
    pub content: String,
    /// Non-cryptographic content hash (FNV-1a 64-bit, hex) for idempotency.
    pub content_hash: String,
    /// Arbitrary skill metadata.
    pub metadata: BTreeMap<String, String>,
    /// Unix seconds when this version was created.
    pub created_at: u64,
    /// Unix seconds when this version was last written.
    pub updated_at: u64,
    /// Unix seconds after which this version is eligible for TTL cleanup
    /// (`None` = never expires).
    pub expires_at: Option<u64>,
}

/// Input for creating a new skill (version 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillCreateInput {
    /// Skill name — unique per `owner_agent`. Immutable after creation.
    pub name: String,
    /// Human-readable skill description.
    #[serde(default)]
    pub description: String,
    /// Skill body content.
    pub content: String,
    /// Owning agent identifier.
    pub owner_agent: String,
    /// Arbitrary skill metadata.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
    /// Optional TTL: when set, this and future versions expire after `ttl_secs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl_secs: Option<u64>,
}

/// Input for updating a skill: replaces description and content, appends a
/// new version. `metadata: None` keeps the previous metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillUpdateInput {
    /// New description (replaces the previous one).
    pub description: String,
    /// New content (replaces the previous one).
    pub content: String,
    /// New metadata, or `None` to keep the previous metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<BTreeMap<String, String>>,
}

/// Input for patching a skill: only the provided fields change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillPatchInput {
    /// New description, or `None` to keep the previous one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New content, or `None` to keep the previous one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// New metadata, or `None` to keep the previous one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<BTreeMap<String, String>>,
}

/// Options for listing skills (heads only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillListOptions {
    /// Only list skills owned by this agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_agent: Option<String>,
    /// Only list skills whose name starts with this prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_prefix: Option<String>,
    /// Maximum number of items to return (default 50).
    #[serde(default = "default_skill_list_limit")]
    pub limit: usize,
    /// Number of items to skip.
    #[serde(default)]
    pub offset: usize,
}

fn default_skill_list_limit() -> usize {
    50
}

impl Default for SkillListOptions {
    fn default() -> Self {
        Self {
            owner_agent: None,
            name_prefix: None,
            limit: default_skill_list_limit(),
            offset: 0,
        }
    }
}

/// A page of skills returned by [`SkillListOptions`]-based listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillListPage {
    /// The listed skill heads.
    pub items: Vec<SkillRecord>,
    /// Total number of matching skills (before pagination).
    pub total: usize,
}

/// Result of a skill write. `idempotent = true` means the write was a no-op
/// because the content hash already matched the head (no new version appended).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillWriteResult {
    /// The head version after the write.
    pub record: SkillRecord,
    /// Whether the write was skipped as idempotent (no version appended).
    pub idempotent: bool,
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    // ── RuntimeProfile ──

    #[test]
    fn test_runtime_profile_variants() {
        assert_ne!(RuntimeProfile::Enterprise, RuntimeProfile::Performance);
        assert_ne!(RuntimeProfile::LowResource, RuntimeProfile::Enterprise);
    }

    // ── Value ──

    /// EGO-05: the binary (postcard) branch must roundtrip every variant
    /// byte-identically — storage snapshots written before/after this
    /// change stay mutually readable.
    #[test]
    fn test_value_postcard_roundtrips_all_variants() {
        let dt: jiff::Timestamp = "2024-05-01T12:00:00Z".parse().expect("fixture datetime");
        let variants = vec![
            Value::String("test".into()),
            Value::Int(-42),
            Value::Float(std::f64::consts::PI),
            Value::Bool(true),
            Value::DateTime(dt),
            Value::ListString(vec!["a".into(), "b".into()]),
            Value::ListInt(vec![1, -2, 3]),
            Value::ListFloat(vec![1.5, -2.5]),
            Value::ListBool(vec![true, false]),
            Value::ListDateTime(vec![dt]),
            Value::Null,
            Value::Map(BTreeMap::from([("k".to_string(), Value::Int(1))])),
            Value::Array(vec![Value::Int(1), Value::Null]),
        ];
        for v in variants {
            let bytes = postcard::to_stdvec(&v).expect("postcard encode");
            let back: Value = postcard::from_bytes(&bytes).expect("postcard decode");
            assert_eq!(v, back);
        }
    }

    /// EGO-10: the composite variants nest recursively and survive both wire
    /// formats: JSON (human-readable, tagged) and postcard (storage).
    #[test]
    fn test_value_nested_map_array_roundtrips() {
        let dt: jiff::Timestamp = "2024-05-01T12:00:00Z".parse().expect("fixture datetime");
        let nested = Value::Map(BTreeMap::from([
            (
                "list".to_string(),
                Value::Array(vec![Value::Int(1), Value::String("s".into())]),
            ),
            (
                "deep".to_string(),
                Value::Map(BTreeMap::from([("dt".to_string(), Value::DateTime(dt))])),
            ),
        ]));
        let bytes = postcard::to_stdvec(&nested).expect("postcard encode");
        let back: Value = postcard::from_bytes(&bytes).expect("postcard decode");
        assert_eq!(nested, back, "postcard roundtrip");

        let json = serde_json::to_string(&nested).expect("json encode");
        let back: Value = serde_json::from_str(&json).expect("json decode");
        assert_eq!(nested, back, "json roundtrip");
    }

    /// EGO-10: postcard addresses variants by declaration index. This pin turns
    /// an accidental insertion in the middle into a test failure, not a wire
    /// break: existing indexes never move, new variants append.
    #[test]
    fn test_value_postcard_variant_indexes_are_append_only() {
        assert_eq!(
            postcard::to_stdvec(&Value::Null).expect("encode"),
            vec![10],
            "Null must stay variant index 10"
        );
        assert_eq!(
            postcard::to_stdvec(&Value::Map(BTreeMap::new())).expect("encode"),
            vec![11, 0],
            "Map is variant 11 (empty map = index + zero length)"
        );
        assert_eq!(
            postcard::to_stdvec(&Value::Array(Vec::new())).expect("encode"),
            vec![12, 0],
            "Array is variant 12 (empty array = index + zero length)"
        );
        // An index past the last variant is an unknown tag: rejected, not guessed.
        let err = postcard::from_bytes::<Value>(&[13]);
        assert!(
            err.is_err(),
            "unknown variant index must be rejected: {err:?}"
        );
    }

    /// EGO-10: plain JSON objects/arrays map to `Map`/`Array` (transparent
    /// JS↔Rust metadata); the tagged form keeps parsing exactly.
    #[test]
    fn test_value_plain_and_tagged_composites_parse() {
        let plain: Value = serde_json::from_str(r#"{"a":1,"b":[1,"x"]}"#).expect("plain object");
        assert_eq!(
            plain,
            Value::Map(BTreeMap::from([
                ("a".to_string(), Value::Int(1)),
                (
                    "b".to_string(),
                    Value::Array(vec![Value::Int(1), Value::String("x".into())])
                ),
            ]))
        );
        let tagged: Value = serde_json::from_str(r#"{"Map":{"a":{"Int":1}}}"#).expect("tagged map");
        assert_eq!(
            tagged,
            Value::Map(BTreeMap::from([("a".to_string(), Value::Int(1))]))
        );
        let tagged: Value =
            serde_json::from_str(r#"{"Array":[{"Int":1},{"String":"x"}]}"#).expect("tagged array");
        assert_eq!(
            tagged,
            Value::Array(vec![Value::Int(1), Value::String("x".into())])
        );
    }

    /// EGO-10: a known tag with a bad payload is still an error (never a map).
    #[test]
    fn test_value_known_tag_with_invalid_payload_is_rejected() {
        let err = serde_json::from_str::<Value>(r#"{"Int":"not-an-int"}"#);
        assert!(err.is_err(), "tagged Int with a string payload must fail");
    }

    #[test]
    fn test_value_estimated_bytes_covers_composites() {
        let v = Value::Map(BTreeMap::from([(
            "k".to_string(),
            Value::Array(vec![Value::Int(1), Value::Int(2)]),
        )]));
        assert!(v.estimated_bytes() >= 16);
        assert_eq!(Value::Array(Vec::new()).estimated_bytes(), 0);
    }

    #[test]
    fn test_value_to_index_values_composites() {
        // Map is not a scalar index entry; Array flattens like the list variants.
        assert!(Value::Map(BTreeMap::new()).to_index_values().is_empty());
        let flattened = Value::Array(vec![
            Value::Int(1),
            Value::Array(vec![Value::String("a".into())]),
            Value::Map(BTreeMap::new()),
        ])
        .to_index_values();
        assert_eq!(flattened, vec![Value::Int(1), Value::String("a".into())]);
    }

    #[test]
    fn test_runtime_profile_clone_copy() {
        let p = RuntimeProfile::Performance;
        let copied = p;
        assert_eq!(p, copied);
    }

    #[test]
    fn test_runtime_profile_debug() {
        let d = format!("{:?}", RuntimeProfile::LowResource);
        assert_eq!(d, "LowResource");
    }

    // ── StorageTier ──

    #[test]
    fn test_storage_tier_variants() {
        assert_ne!(StorageTier::Hot, StorageTier::Cold);
    }

    #[test]
    fn test_storage_tier_debug() {
        let h = format!("{:?}", StorageTier::Hot);
        assert_eq!(h, "Hot");
    }

    // ── Value ──

    #[test]
    fn test_vanta_value_string() {
        let v = Value::String("hello".into());
        assert_eq!(v.to_index_values(), vec![Value::String("hello".into())]);
    }

    #[test]
    fn test_vanta_value_int() {
        let v = Value::Int(42);
        assert_eq!(v.to_index_values(), vec![Value::Int(42)]);
    }

    #[test]
    fn test_vanta_value_float() {
        let v = Value::Float(42.5);
        assert_eq!(v.to_index_values(), vec![Value::Float(42.5)]);
    }

    #[test]
    fn test_vanta_value_bool() {
        let v = Value::Bool(true);
        assert_eq!(v.to_index_values(), vec![Value::Bool(true)]);
    }

    #[test]
    fn test_vanta_value_null() {
        let v = Value::Null;
        assert_eq!(v.to_index_values(), vec![Value::Null]);
    }

    #[test]
    fn test_vanta_value_datetime() {
        let dt: jiff::Timestamp = "2025-01-01T00:00:00Z".parse().unwrap();
        let v = Value::DateTime(dt);
        let values = v.to_index_values();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0], Value::DateTime(dt));
    }

    #[test]
    fn test_vanta_value_to_index_list_string() {
        let v = Value::ListString(vec!["a".into(), "b".into(), "c".into()]);
        let values = v.to_index_values();
        assert_eq!(values.len(), 3);
        assert_eq!(values[0], Value::String("a".into()));
        assert_eq!(values[2], Value::String("c".into()));
    }

    #[test]
    fn test_vanta_value_to_index_list_int() {
        let v = Value::ListInt(vec![1, 2, 3]);
        let values = v.to_index_values();
        assert_eq!(values.len(), 3);
        assert_eq!(values[1], Value::Int(2));
    }

    #[test]
    fn test_vanta_value_to_index_list_float() {
        let v = Value::ListFloat(vec![1.0, 2.0]);
        let values = v.to_index_values();
        assert_eq!(values.len(), 2);
    }

    #[test]
    fn test_vanta_value_to_index_list_bool() {
        let v = Value::ListBool(vec![true, false, true]);
        let values = v.to_index_values();
        assert_eq!(values.len(), 3);
    }

    #[test]
    fn test_vanta_value_to_index_list_datetime() {
        let dt: jiff::Timestamp = "2025-06-15T12:00:00Z".parse().unwrap();
        let v = Value::ListDateTime(vec![dt]);
        let values = v.to_index_values();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0], Value::DateTime(dt));
    }

    #[test]
    fn test_vanta_value_to_index_empty_list() {
        let v = Value::ListString(vec![]);
        let values = v.to_index_values();
        assert!(values.is_empty());
    }

    #[test]
    fn test_vanta_value_clone() {
        let v = Value::String("test".into());
        let cloned = v.clone();
        assert_eq!(v, cloned);
    }

    #[test]
    fn test_vanta_value_debug() {
        let d = format!("{:?}", Value::Bool(false));
        assert!(d.contains("Bool") || d.contains("false"));
    }

    // ── Capabilities ──

    #[test]
    fn test_capabilities_default() {
        let caps = Capabilities {
            runtime_profile: RuntimeProfile::Performance,
            persistence: true,
            vector_search: true,
            iql_queries: false,
            read_only: false,
        };
        assert_eq!(caps.runtime_profile, RuntimeProfile::Performance);
        assert!(caps.persistence);
        assert!(caps.vector_search);
        assert!(!caps.iql_queries);
        assert!(!caps.read_only);
    }

    // ── OperationalMetrics ──

    #[test]
    fn test_operational_metrics_defaults() {
        let m = OperationalMetrics {
            startup_ms: 100,
            wal_replay_ms: 50,
            wal_records_replayed: 200,
            ann_rebuild_ms: 300,
            ann_rebuild_scanned_nodes: 1000,
            derived_rebuild_ms: 80,
            text_index_rebuild_ms: 150,
            text_postings_written: 5000,
            text_index_repairs: 1,
            text_lexical_queries: 42,
            text_lexical_query_ms: 120,
            text_candidates_scored: 10000,
            text_consistency_audits: 3,
            text_consistency_audit_failures: 0,
            hybrid_query_ms: 200,
            hybrid_candidates_fused: 500,
            planner_hybrid_queries: 10,
            planner_text_only_queries: 5,
            planner_vector_only_queries: 8,
            records_exported: 100,
            records_imported: 50,
            import_errors: 2,
            derived_prefix_scans: 30,
            derived_full_scan_fallbacks: 1,
            process_rss_bytes: 1_000_000,
            process_virtual_bytes: 2_000_000,
            hnsw_nodes_count: 500,
            hnsw_logical_bytes: 10_000_000,
            mmap_resident_bytes: Some(500_000),
            volatile_cache_entries: 100,
            volatile_cache_cap_bytes: 1_000_000,
            jemalloc_allocated_bytes: Some(2_000_000),
            jemalloc_active_bytes: Some(1_500_000),
            jemalloc_metadata_bytes: Some(100_000),
            jemalloc_resident_bytes: Some(1_800_000),
            jemalloc_mapped_bytes: Some(3_000_000),
            jemalloc_retained_bytes: Some(500_000),
            l1_extraction_latency_ms: 15,
            l1_dedup_latency_ms: 5,
            l2_extraction_latency_ms: 25,
            l2_llm_duration_ms: 80,
            l3_generation_latency_ms: 45,
            persona_length_before: 120,
            persona_length_after: 150,
            persona_drift_ratio: 2_500,
            recall_hit_count: 7,
            recall_top_score: 9_500,
            recall_latency_ms: 30,
            recall_strategy: 3,
            offload_latency_ms: 60,
            quarantined_records: 4,
            quarantine_overdue_records: 1,
        };
        assert_eq!(m.startup_ms, 100);
        assert_eq!(m.hnsw_nodes_count, 500);
        assert_eq!(m.jemalloc_allocated_bytes, Some(2_000_000));
    }

    #[test]
    fn test_operational_metrics_clone_debug() {
        let m = OperationalMetrics {
            startup_ms: 1,
            wal_replay_ms: 2,
            wal_records_replayed: 3,
            ann_rebuild_ms: 4,
            ann_rebuild_scanned_nodes: 5,
            derived_rebuild_ms: 6,
            text_index_rebuild_ms: 7,
            text_postings_written: 8,
            text_index_repairs: 9,
            text_lexical_queries: 10,
            text_lexical_query_ms: 11,
            text_candidates_scored: 12,
            text_consistency_audits: 13,
            text_consistency_audit_failures: 14,
            hybrid_query_ms: 15,
            hybrid_candidates_fused: 16,
            planner_hybrid_queries: 17,
            planner_text_only_queries: 18,
            planner_vector_only_queries: 19,
            records_exported: 20,
            records_imported: 21,
            import_errors: 22,
            derived_prefix_scans: 23,
            derived_full_scan_fallbacks: 24,
            process_rss_bytes: 25,
            process_virtual_bytes: 26,
            hnsw_nodes_count: 27,
            hnsw_logical_bytes: 28,
            mmap_resident_bytes: None,
            volatile_cache_entries: 29,
            volatile_cache_cap_bytes: 30,
            jemalloc_allocated_bytes: None,
            jemalloc_active_bytes: None,
            jemalloc_metadata_bytes: None,
            jemalloc_resident_bytes: None,
            jemalloc_mapped_bytes: None,
            jemalloc_retained_bytes: None,
            l1_extraction_latency_ms: 31,
            l1_dedup_latency_ms: 32,
            l2_extraction_latency_ms: 33,
            l2_llm_duration_ms: 34,
            l3_generation_latency_ms: 35,
            persona_length_before: 36,
            persona_length_after: 37,
            persona_drift_ratio: 38,
            recall_hit_count: 39,
            recall_top_score: 40,
            recall_latency_ms: 41,
            recall_strategy: 42,
            offload_latency_ms: 43,
            quarantined_records: 44,
            quarantine_overdue_records: 45,
        };
        let cloned = m.clone();
        assert_eq!(m, cloned);
        let dbg = format!("{:?}", m);
        assert!(dbg.contains("startup_ms"));
    }

    // ── Capabilities clone/debug ──

    #[test]
    fn test_capabilities_clone() {
        let caps = Capabilities {
            runtime_profile: RuntimeProfile::Enterprise,
            persistence: true,
            vector_search: false,
            iql_queries: true,
            read_only: false,
        };
        let cloned = caps.clone();
        assert_eq!(caps, cloned);
    }

    #[test]
    fn test_capabilities_debug() {
        let caps = Capabilities {
            runtime_profile: RuntimeProfile::Performance,
            persistence: false,
            vector_search: true,
            iql_queries: false,
            read_only: true,
        };
        let dbg = format!("{:?}", caps);
        assert!(dbg.contains("Performance"));
        assert!(dbg.contains("read_only"));
    }

    // ── Value Debug variant coverage ──

    #[test]
    fn test_vanta_value_debug_variants() {
        assert!(format!("{:?}", Value::String("a".into())).contains("String"));
        assert!(format!("{:?}", Value::Int(1)).contains("Int"));
        assert!(format!("{:?}", Value::Float(1.0)).contains("Float"));
        assert!(format!("{:?}", Value::Null).contains("Null"));
        assert!(format!("{:?}", Value::ListString(vec!["a".into()])).contains("List"));
    }
}
