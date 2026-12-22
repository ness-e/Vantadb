//! Multi-writer merge policy (MEMG-05 v1): explicit last-write-wins over a
//! deterministic total order, with conflict detection.
//!
//! Scenario fixed in ADR-0055: several writers (devices/agents) edit the same
//! `(namespace, key)` record and their versions converge in one store through
//! the merge path ([`Embedded::merge_record`](crate::sdk::Embedded::merge_record)).
//! The declared policy is **explicit LWW**:
//!
//! 1. **Order key:** `(updated_at_ms, content bytes)`. The writer-side
//!    timestamp travels in the record (same as import); ties on
//!    `updated_at_ms` are broken by the lexicographic order of the canonical
//!    postcard encoding of `(payload, metadata)` — deterministic and identical
//!    on every replica, never arrival-order dependent.
//! 2. **Conflict detection:** equal `updated_at_ms` + different content is a
//!    detected conflict ([`MergeResult::conflict`]); different timestamps are a
//!    declared LWW update, not a conflict.
//!
//! Field scope: the conflict fingerprint ("content") is exactly
//! `payload + metadata`. Every other field — validity window (`valid_at_ms` /
//! `invalid_at_ms`), TTL, confidence/class, `derived_from`, `vector` /
//! `sparse_vector`, `last_validated_at_ms`, quarantine, `superseded_by`, and
//! the store-local `version` / `created_at_ms` — is NOT part of the
//! fingerprint. On a stored merge the incoming record is written as the whole
//! unit (its fields replace the stored ones), so a transport must carry
//! complete records: a missing derived field (e.g. `vector = None`) replaces
//! the stored one, same as the import path.
//!
//! Note: [`MergePolicy`] is NOT the policy of this path: it is a
//! [`MemoryInput`](crate::sdk::MemoryInput) field consumed by the put/FastGate
//! path (see its docs); `merge_record` always applies the LWW order above.
//!
//! Declared limits (see ADR-0055): wall-clock skew between writers can invert
//! the true causal order (upgrade path: vector clocks / CRDT-lite over
//! update operations); the equal-time tie-break is an arbitrary-but-convergent
//! byte order, not a semantic preference; local bookkeeping (`version`,
//! first-seen `created_at_ms`) is store-local and not convergent; `put` racing
//! `merge_record` on the same key is outside v1 coverage; the merge lock is
//! per-engine (FIND-661: the engine-owned `sdk_merge_lock`, shared by every
//! `Embedded` wrapper — same scope as `supersede_lock`), so one route per
//! engine.
//!
//! AGM/TMS reading (MGR-06 spec, `docs/dev/research/mgr-06-conflict-resolution.md`):
//! the order key is an **epistemic entrenchment** `≤_E` (Gärdenfors): the
//! record with the greater key is the more entrenched claim and survives the
//! revision; the other side of the comparison is retracted. At equal clocks
//! the byte tie-break is a **detected conflict** (`MergeResult::conflict`):
//! the two claims form a **nogood** and the tie-break is the deterministic
//! selection function over it. [`entrenchment`] names that comparison
//! (order + basis + claim identity) so the justification "why does one side
//! lose" is explicit data instead of an implied `match` arm.

use crate::error::{Error, Result};
use crate::sdk::types::MemoryRecord;
use serde::{Deserialize, Serialize};

/// Policy for resolving conflicting or concurrent writes.
///
/// Scope (measured 2026-12-22, MEMG-05): this is a [`MemoryInput`] field
/// consumed only by the single-record put/FastGate path (`put_one_with_frame`,
/// `src/sdk/api/memory.rs:1668-1688`; `put_batch` does not route through it) —
/// NOT by [`Embedded::merge_record`](crate::sdk::Embedded::merge_record), whose
/// policy is fixed LWW over `(updated_at_ms, content bytes)` per ADR-0055.
/// Wire tokens: `last_write_wins` | `supersede`.
///
/// [`MemoryInput`]: crate::sdk::MemoryInput
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MergePolicy {
    /// Opts out of the FastGate supersede branch: when semantic dedup lands
    /// in the supersede band, the near-duplicate is left in place and the new
    /// record is simply added.
    #[default]
    LastWriteWins,
    /// Requests the FastGate supersede branch (the same behavior as the
    /// default `None` field value): when semantic dedup lands in the supersede
    /// band and the key differs, the near-duplicate is marked with
    /// `superseded_by` pointing at the new record (a directed lineage edge).
    Supersede,
}

/// How an incoming multi-writer record was resolved against the stored one.
///
/// Serializes as the stable wire tokens `inserted` | `updated` |
/// `stale_rejected` | `already_current` (HTTP `/api/v2/records/merge` and the
/// MCP `memory_merge` tool): the single source of the merge wire vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MergeOutcome {
    /// No current record — the incoming record was stored.
    Inserted,
    /// The incoming record won the declared order — it replaced the stored one.
    Updated,
    /// The stored record is newer (or won the equal-time tie-break) — the
    /// incoming record was NOT stored.
    StaleRejected,
    /// The incoming content is identical to the stored record (under the
    /// `payload + metadata` fingerprint) with an older or equal clock — no write.
    AlreadyCurrent,
}

/// Non-silent decision returned by every merge
/// ([`Embedded::merge_record`](crate::sdk::Embedded::merge_record)): callers
/// always learn what won, what was rejected, or that nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MergeResult {
    /// What happened to the incoming record.
    pub outcome: MergeOutcome,
    /// `true` when both versions existed, differed and shared the same
    /// `updated_at_ms` — a detected conflict resolved by the content tie-break.
    pub conflict: bool,
    /// `updated_at_ms` of the version stored after the merge.
    pub winner_updated_at_ms: u64,
}

/// Internal policy decision (pure; see [`resolve_merge`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MergeDecision {
    /// Incoming must be stored (fresh insert, or it won the declared order).
    Store { conflict: bool },
    /// The stored record stays (incoming is stale or lost the tie-break).
    KeepExisting { conflict: bool },
    /// Content identical — nothing to write.
    Unchanged,
}

/// Canonical bytes of the record's *content* (payload + metadata). This is the
/// ONLY conflict fingerprint: every other field (validity window, TTL,
/// confidence, lineage, vectors, quarantine, `version`/`created_at_ms`) is
/// store-local or transport-carried data, not part of the claim comparison.
pub(crate) fn content_bytes(record: &MemoryRecord) -> Result<Vec<u8>> {
    postcard::to_allocvec(&(record.payload.as_str(), &record.metadata))
        .map_err(Error::serialization)
}

/// Which component of the merge order key decided an entrenchment comparison.
///
/// This is the TMS justification basis: it answers *why* the losing side is
/// OUT (a clock difference is a declared LWW update; an equal-clock byte
/// tie-break is a detected conflict between two claims).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntrenchmentBasis {
    /// `updated_at_ms` differed: the writer clock decided.
    Clock,
    /// Clocks tied: the canonical content bytes decided (deterministic
    /// selection function over the conflict nogood).
    ContentTieBreak,
}

/// AGM epistemic entrenchment of `incoming` against `existing` (`≤_E`), plus
/// the basis that decided it and whether both sides assert the same claim.
///
/// The merge order key `(updated_at_ms, content bytes)` is a total order over
/// records (a `u64` and finite byte strings), i.e. exactly the connected and
/// transitive entrenchment relation AGM requires for a deterministic
/// selection function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entrenchment {
    /// `incoming` vs `existing` under `≤_E` (`Greater` = incoming wins).
    pub(crate) order: std::cmp::Ordering,
    /// The order-key component that decided `order`.
    pub(crate) basis: EntrenchmentBasis,
    /// Both sides assert the same claim (`payload + metadata` fingerprint).
    pub(crate) same_content: bool,
}

impl Entrenchment {
    /// A detected conflict (nogood activated): two different claims at the
    /// same logical time. Identical content is never a conflict, and a clock
    /// difference is a declared LWW update, not a conflict.
    pub(crate) fn is_conflict(self) -> bool {
        !self.same_content && self.basis == EntrenchmentBasis::ContentTieBreak
    }
}

/// Compare `incoming` against `existing` under the merge entrenchment order.
///
/// Single source of the merge selection function: [`resolve_merge`] maps this
/// outcome to a decision and never re-compares. Symmetric by construction:
/// `entrenchment(b, a).order` is the reverse of `entrenchment(a, b).order`, so
/// the declared winner is independent of arrival order.
pub(crate) fn entrenchment(
    existing: &MemoryRecord,
    incoming: &MemoryRecord,
) -> Result<Entrenchment> {
    let clock = incoming.updated_at_ms.cmp(&existing.updated_at_ms);
    let incoming_bytes = content_bytes(incoming)?;
    let existing_bytes = content_bytes(existing)?;
    let same_content = incoming_bytes == existing_bytes;
    Ok(if clock == std::cmp::Ordering::Equal {
        Entrenchment {
            order: incoming_bytes.cmp(&existing_bytes),
            basis: EntrenchmentBasis::ContentTieBreak,
            same_content,
        }
    } else {
        Entrenchment {
            order: clock,
            basis: EntrenchmentBasis::Clock,
            same_content,
        }
    })
}

/// Pure merge policy: decides what to do with `incoming` given `existing`.
///
/// Total order: `(updated_at_ms, content bytes)` — lexicographic, with
/// `content_bytes(incoming) > content_bytes(existing)` winning an exact-time
/// tie. Equal content with an older or equal clock is a no-op; a newer clock
/// advances the order key. See module docs.
///
/// Single source of the comparison: [`entrenchment`]. This function only maps
/// its outcome to a [`MergeDecision`].
pub(crate) fn resolve_merge(
    existing: Option<&MemoryRecord>,
    incoming: &MemoryRecord,
) -> Result<MergeDecision> {
    let Some(existing) = existing else {
        return Ok(MergeDecision::Store { conflict: false });
    };
    let e = entrenchment(existing, incoming)?;
    Ok(if e.same_content {
        // Identical content still advances the order key when the incoming
        // clock is newer: LWW convergence needs the stored `updated_at_ms` to
        // be the max of the write set, not the first-arrival value. Without
        // this, two arrival orders of the same write set leave different
        // clocks — and cascade into different winners for later writes.
        if e.order == std::cmp::Ordering::Greater {
            MergeDecision::Store { conflict: false }
        } else {
            MergeDecision::Unchanged
        }
    } else {
        match e.order {
            // Revision: the more entrenched claim is stored, the other side is
            // retracted (OUT). A conflict is exactly an equal-clock collision.
            std::cmp::Ordering::Greater => MergeDecision::Store {
                conflict: e.is_conflict(),
            },
            std::cmp::Ordering::Less => MergeDecision::KeepExisting {
                conflict: e.is_conflict(),
            },
            // Unreachable: different content never compares equal (the content
            // tie-break is total over distinct byte strings). Defensive no-op.
            std::cmp::Ordering::Equal => MergeDecision::Unchanged,
        }
    })
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;

#[cfg(test)]
mod entrenchment_tests {
    //! AGM/TMS slice tests (MGR-06): the entrenchment order is total, its
    //! basis is explicit, and the conflict predicate is exact.
    // ponytail: blanket allow - unwraps with documented invariants.
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{entrenchment, EntrenchmentBasis};
    use crate::sdk::types::MemoryRecord;
    use std::cmp::Ordering;

    fn record(payload: &str, updated_at_ms: u64) -> MemoryRecord {
        MemoryRecord {
            namespace: "ns".into(),
            key: "key".into(),
            payload: payload.into(),
            updated_at_ms,
            version: 1,
            ..Default::default()
        }
    }

    #[test]
    fn clock_decides_when_clocks_differ() {
        let existing = record("alpha", 100);
        let incoming = record("beta", 200);
        let e = entrenchment(&existing, &incoming).expect("entrenchment");
        assert_eq!(e.order, Ordering::Greater, "newer incoming wins");
        assert_eq!(e.basis, EntrenchmentBasis::Clock);
        assert!(!e.same_content);
        assert!(
            !e.is_conflict(),
            "a clock difference is LWW, not a conflict"
        );
    }

    #[test]
    fn equal_clock_different_content_is_a_conflict() {
        let existing = record("alpha", 100);
        let incoming = record("beta", 100);
        let e = entrenchment(&existing, &incoming).expect("entrenchment");
        assert_eq!(e.basis, EntrenchmentBasis::ContentTieBreak);
        assert!(e.is_conflict(), "same logical time + different claim");
        // The tie-break is the canonical byte order, not arrival order.
        let expected = super::content_bytes(&incoming)
            .expect("incoming bytes")
            .cmp(&super::content_bytes(&existing).expect("existing bytes"));
        assert_eq!(e.order, expected);
    }

    #[test]
    fn identical_content_is_never_a_conflict() {
        let existing = record("alpha", 100);
        let incoming = record("alpha", 100);
        let e = entrenchment(&existing, &incoming).expect("entrenchment");
        assert!(e.same_content);
        assert_eq!(e.order, Ordering::Equal);
        assert!(!e.is_conflict(), "same claim is not a nogood");
    }

    #[test]
    fn entrenchment_is_antisymmetric_across_arrival_orders() {
        let a = record("alpha", 100);
        let b = record("beta", 100);
        let ab = entrenchment(&a, &b).expect("a vs b");
        let ba = entrenchment(&b, &a).expect("b vs a");
        assert_eq!(
            ab.order,
            ba.order.reverse(),
            "declared winner cannot depend on arrival order"
        );
        assert_eq!(ab.basis, ba.basis);
        assert_eq!(ab.is_conflict(), ba.is_conflict());

        let older = record("alpha", 50);
        let newer = record("beta", 150);
        let on = entrenchment(&older, &newer).expect("older vs newer");
        let no = entrenchment(&newer, &older).expect("newer vs older");
        assert_eq!(on.order, no.order.reverse());
        assert_eq!(on.order, Ordering::Greater);
        assert_eq!(no.order, Ordering::Less);
    }
}
