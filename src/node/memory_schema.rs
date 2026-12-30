//! Pure memory-record node schema constants and helpers shared by `executor`
//! and `sdk::serialization`.
//!
//! Kept as a dependency leaf under `crate::node` (no dependency on
//! `crate::sdk`, `crate::executor`, or `crate::storage`) so `executor` can
//! read/validate/project memory-record fields without introducing an
//! `sdk <-> executor` module cycle. `crate::sdk::serialization` re-exports
//! these items verbatim to keep the existing surface unchanged.

use super::tsfmt;
use super::{FieldValue, UnifiedNode};
use crate::error::{Error, Result};
use web_time::{SystemTime, UNIX_EPOCH};

/// Internal field name used to store the namespace on a memory record node.
pub const FIELD_NAMESPACE: &str = "__vanta_namespace";
/// Internal field name used to store the record key on a memory record node.
pub const FIELD_KEY: &str = "__vanta_key";
/// Internal field name used to store the payload text on a memory record node.
pub const FIELD_PAYLOAD: &str = "__vanta_payload";
/// Internal field name storing the Unix-ms creation timestamp.
pub const FIELD_CREATED_AT_MS: &str = "__vanta_created_at_ms";
/// Internal field name storing the Unix-ms last-update timestamp.
pub const FIELD_UPDATED_AT_MS: &str = "__vanta_updated_at_ms";
/// Internal field name storing the monotonic version counter.
pub const FIELD_VERSION: &str = "__vanta_version";
/// Internal field name storing the key of the record that supersedes this one (ADR-028).
pub const FIELD_SUPERSEDED_BY: &str = "__vanta_superseded_by";
/// v2 (ADR-046 §D2): start of the validity window. Presence of this field also
/// marks a node as v2 — a v1 node lacks it and normalizes `valid_at := created_at`.
pub const FIELD_VALID_AT_MS: &str = "__vanta_valid_at_ms";
/// v2 (ADR-046 §D2): end of the validity window (exclusive).
pub const FIELD_INVALID_AT_MS: &str = "__vanta_invalid_at_ms";
/// v2 (ADR-046 §D5): quarantine entry timestamp (`Some` = quarantined).
pub const FIELD_QUARANTINED_AT_MS: &str = "__vanta_quarantined_at_ms";
/// FIND-485: why an `INSERT` with an auto-embedded `text` field ended up
/// **without** a vector. Present only on degraded writes; **absent** means the
/// auto-embedding never ran (explicit `VECTOR`, no `text`, or empty text).
///
/// Values: `failed` (provider errored — e.g. no provider reachable),
/// `synthetic` (provider has no real model session, so the vector is not
/// semantic) and `unavailable` (build without the `remote-inference` feature,
/// so there is no provider at all).
///
/// A plain relational key so it round-trips through storage and every read
/// surface that returns raw fields shows it (`vanta-cli query … --json` lists
/// all of them); the error detail stays in the adjacent `tracing::warn!`.
/// It is listed in `RESERVED_FIELDS`, so the SDK memory API keeps it out of
/// `MemoryRecord.metadata`.
///
/// Applying an explicit `VECTOR` clears it (FIND-711): a node that now has a
/// valid vector must not keep a stale degradation mark.
pub const FIELD_EMBED_STATUS: &str = "__vanta_embed_status";
/// FIND-485: [`FIELD_EMBED_STATUS`] value — the provider returned an error.
#[cfg(feature = "remote-inference")]
pub const EMBED_STATUS_FAILED: &str = "failed";
/// FIND-485: [`FIELD_EMBED_STATUS`] value - the provider has no real model
/// session, so the vector it produced is not semantic. Both write paths
/// (`INSERT` and `INSERT MESSAGE`) **drop** it and mark the record
/// (FIND-710: one policy, not two).
#[cfg(feature = "remote-inference")]
pub const EMBED_STATUS_SYNTHETIC: &str = "synthetic";
/// FIND-485: [`FIELD_EMBED_STATUS`] value — the build has no `remote-inference`
/// feature, so there is no provider at all.
#[cfg(not(feature = "remote-inference"))]
pub const EMBED_STATUS_UNAVAILABLE: &str = "unavailable";

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Deterministic 64-bit metadata hash bit for Bloom-like filter matching.
/// Uses 64-bit FNV-1a modulo 64.
pub fn metadata_hash_bit(key: &str, val_repr: &str) -> usize {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET_BASIS;
    for byte in key.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= b'=' as u64;
    hash = hash.wrapping_mul(FNV_PRIME);
    for byte in val_repr.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    (hash % 64) as usize
}

/// Canonical string representation of a node [`FieldValue`] for consistent
/// Bloom hashing. Must stay byte-identical to
/// `crate::sdk::serialization::value_canonical_repr` across all variants.
pub(crate) fn field_value_canonical_repr(v: &FieldValue) -> String {
    match v {
        FieldValue::String(s) => format!("s:{s}"),
        FieldValue::Int(i) => format!("i:{i}"),
        FieldValue::Float(f) => {
            let bits = if *f == 0.0 {
                0.0f64.to_bits()
            } else {
                f.to_bits()
            };
            format!("f:{bits:016x}")
        }
        FieldValue::Bool(b) => {
            if *b {
                "b:1".to_string()
            } else {
                "b:0".to_string()
            }
        }
        FieldValue::DateTime(dt) => {
            format!("d:{}", tsfmt::rfc3339_micros_z(*dt))
        }
        FieldValue::ListString(list) => format!("ls:{list:?}"),
        FieldValue::ListInt(list) => format!("li:{list:?}"),
        FieldValue::ListFloat(list) => {
            let bits: Vec<u64> = list
                .iter()
                .map(|f| {
                    if *f == 0.0 {
                        0.0f64.to_bits()
                    } else {
                        f.to_bits()
                    }
                })
                .collect();
            format!("lf:{bits:?}")
        }
        FieldValue::ListBool(list) => format!("lb:{list:?}"),
        FieldValue::ListDateTime(list) => {
            let dts: Vec<String> = list.iter().map(|dt| tsfmt::rfc3339_micros_z(*dt)).collect();
            format!("ld:{dts:?}")
        }
        FieldValue::Null => "n:".to_string(),
        // EGO-10: recursive over the scalar reprs (never `Debug`): f64 equality
        // treats `-0.0 == 0.0` and the scalar arm normalizes the signed zero on
        // purpose, so a Debug-based repr would hash equal maps differently and
        // drop hits on the cold path. Length prefixes keep it unambiguous.
        FieldValue::Map(map) => {
            let mut repr = String::from("m:");
            for (key, value) in map {
                repr.push_str(&format!("{}:{key}", key.len()));
                let nested = field_value_canonical_repr(value);
                repr.push_str(&format!("{}:{nested}", nested.len()));
            }
            repr
        }
        FieldValue::Array(items) => {
            let mut repr = String::from("a:");
            for value in items {
                let nested = field_value_canonical_repr(value);
                repr.push_str(&format!("{}:{nested}", nested.len()));
            }
            repr
        }
    }
}

/// Keep a node's Bloom projection in sync with a relational mutation.
///
/// The projection is written once by `memory_record_to_node_owned`; a path
/// that mutates `relational` and persists the node **without** re-running that
/// constructor leaves the *old* bits behind (`FIND-937`: IQL `UPDATE` in
/// `execute_update`). A query mask over the new value then rejects the node
/// before its payload is read, and the hit is lost on the cold path only —
/// a cache hit never consults the mask.
///
/// Setting the bit of the new `(key, value)` is enough: the old bit only makes
/// the mask more permissive, never less.
///
/// Known residual (review, optional, not handled here): the namespace slot is
/// hashed by the writer and by the query as the **raw** string under `__ns__`
/// (`metadata_hash_bit("__ns__", namespace)`), while a mutation of
/// [`FIELD_NAMESPACE`] through here would hash its canonical `Value` repr. It
/// only matters if `__vanta_namespace` is mutated by IQL *and* the text index is
/// rebuilt afterwards; the namespace is not a field the APIs mutate.
pub fn project_relational_field(node: &mut UnifiedNode, key: &str, value: &FieldValue) {
    // A partial projection is worse than none: `bitset == 0` means "unknowable"
    // and the mask never rejects it, while a bitset holding one field's bit but
    // not the namespace's is rejected by every filtered query (the mask always
    // carries the namespace). A node that arrives with no projection keeps none.
    if node.bitset.is_empty() {
        return;
    }
    let repr = field_value_canonical_repr(value);
    node.bitset.set_bit(metadata_hash_bit(key, &repr));
}

/// Validate a vector dimension against the dimension established by the
/// vector index (`expected = None` → the index holds no vector yet, so
/// there is nothing to validate against).
///
/// FIND-411: a vector index holds vectors of **one** dimension. A vector
/// (or a query vector) of a different length used to be accepted and then
/// scored as a *perfect* match — the distance kernels returned `0.0` for two
/// vectors of different lengths, which is the best possible Euclidean
/// score. The mismatch is now rejected at the entry point.
pub(crate) fn validate_vector_dimension(expected: Option<usize>, got: usize) -> Result<()> {
    match expected {
        Some(expected) if expected != got => Err(Error::dimension_mismatch(expected, got)),
        _ => Ok(()),
    }
}
