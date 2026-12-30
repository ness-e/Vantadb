#![allow(clippy::expect_used, clippy::unwrap_used)]
#![allow(deprecated)] // OriginCollisionTracker is deprecated (removal v0.11.0) but must stay exercised.
//! External tests for the pure logic of `src/utils` (FIND-403).
//!
//! Only the **public** surface is reachable from an integration test:
//! `env_present`/`env_value`/`env_chain` are `pub(crate)` and stay covered by
//! their inline tests (`src/utils/mod.rs:53-77`, `src/hardware/mod.rs:807-849`),
//! and `utils::fs` is `pub(crate)` end to end.

use std::collections::HashMap;

use vantadb::utils::compute_confidence_friction;
use vantadb::utils::confidence_metrics::OriginCollisionTracker;
use vantadb::utils::duplicate_prevention::{
    fast_gate_classify, hash_content, normalize_content, token_jaccard_similarity,
    DuplicatePreventionFilter, FastGateDecision, MAX_BLOOM_BITS,
};

// ── token_jaccard_similarity ───────────────────────────────────────────────

#[test]
fn jaccard_is_one_for_identical_token_sets() {
    assert_eq!(token_jaccard_similarity("", ""), 1.0);
    assert_eq!(
        token_jaccard_similarity("user prefers dark mode", "user prefers dark mode"),
        1.0
    );
    // Case and punctuation are folded away: same token set.
    assert_eq!(
        token_jaccard_similarity("Hello, WORLD!", "world hello"),
        1.0
    );
    // Underscore is a token character, not a separator.
    assert_eq!(token_jaccard_similarity("a_b", "a b"), 0.0);
}

#[test]
fn jaccard_is_zero_when_exactly_one_side_is_empty() {
    assert_eq!(token_jaccard_similarity("hello world", ""), 0.0);
    assert_eq!(token_jaccard_similarity("", "hello world"), 0.0);
    // Non-alphanumeric only still tokenizes to nothing.
    assert_eq!(token_jaccard_similarity("!!!", "x"), 0.0);
}

#[test]
fn jaccard_is_intersection_over_union() {
    // {a,b,c} ∩ {b,c,d} = 2, ∪ = 4.
    assert_eq!(token_jaccard_similarity("a b c", "b c d"), 0.5);
    // Duplicates collapse into the set: {a} vs {a}.
    assert_eq!(token_jaccard_similarity("a a a", "a"), 1.0);
}

// ── normalize_content / hash_content ──────────────────────────────────────

#[test]
fn normalize_content_trims_and_lowercases() {
    assert_eq!(normalize_content("  Hello World  "), "hello world");
    assert_eq!(normalize_content("\tA\n"), "a");
    assert_eq!(normalize_content("ÑANDÚ"), "ñandú");
    assert_eq!(normalize_content(""), "");
}

#[test]
fn hash_content_is_deterministic_and_equal_only_for_equal_content() {
    assert_eq!(hash_content("abc"), hash_content("abc"));
    assert_eq!(
        hash_content(&normalize_content("  Same  ")),
        hash_content("same"),
        "normalizing first is what makes the hash dedup-usable"
    );
    assert_ne!(hash_content("a"), hash_content("b"));
    // Not the raw-content hash: case/space matter if you skip normalization.
    assert_ne!(hash_content("a"), hash_content("A "));
    assert_eq!(hash_content(""), hash_content(""));
}

// ── FastGateDecision ──────────────────────────────────────────────────────

#[test]
fn fast_gate_thresholds_are_inclusive_at_every_boundary() {
    // cosine >= 0.92 → NoopReinforce
    assert_eq!(
        FastGateDecision::classify(0.92, 0.0),
        FastGateDecision::NoopReinforce
    );
    assert_eq!(
        FastGateDecision::classify(0.919, 0.0),
        FastGateDecision::Supersede
    );
    // jaccard >= 0.85 → NoopReinforce
    assert_eq!(
        FastGateDecision::classify(0.0, 0.85),
        FastGateDecision::NoopReinforce
    );
    assert_eq!(
        FastGateDecision::classify(0.0, 0.849),
        FastGateDecision::Add
    );
    // 0.78 <= cosine < 0.92 → Supersede
    assert_eq!(
        FastGateDecision::classify(0.78, 0.0),
        FastGateDecision::Supersede
    );
    assert_eq!(
        FastGateDecision::classify(0.779, 0.0),
        FastGateDecision::Add
    );
}

#[test]
fn fast_gate_exact_duplicate_wins_over_low_similarity() {
    assert_eq!(
        FastGateDecision::classify_with_exact(true, 0.0, 0.0),
        FastGateDecision::NoopReinforce
    );
    assert_eq!(
        FastGateDecision::classify_with_exact(false, 0.0, 0.0),
        FastGateDecision::Add
    );
}

#[test]
fn fast_gate_convenience_matches_classify() {
    for (cos, jac) in [(0.95, 0.1), (0.85, 0.2), (0.1, 0.1), (0.5, 0.9)] {
        assert_eq!(
            fast_gate_classify(cos, jac),
            FastGateDecision::classify(cos, jac)
        );
    }
}

// ── DuplicatePreventionFilter ─────────────────────────────────────────────

#[test]
fn bloom_filter_admits_once_and_reports_saturation() {
    let filter = DuplicatePreventionFilter::new_with_bits(1 << 12);
    let start = filter.saturation();
    assert_eq!(
        (start.checks, start.duplicate_hits, start.fill_ratio),
        (0, 0, 0.0)
    );

    assert!(!filter.check_and_mark(b"first sighting"));
    assert!(filter.check_and_mark(b"first sighting"));

    let after = filter.saturation();
    assert_eq!(after.checks, 2);
    assert_eq!(after.duplicate_hits, 1);
    assert!(after.fill_ratio > 0.0, "{after:?}");
    assert!(after.duplicate_hits <= after.checks);
}

// What this pins: a mark in one domain is not visible through the other for
// the same logical key. It cannot prove the two hash derivations differ (a
// unified derivation would still hash `b"42"` and `42u128` differently); the
// exact domain split is covered inline where the internals are reachable.
#[test]
fn key_domain_marks_are_invisible_to_the_bytes_domain_and_vice_versa() {
    let filter = DuplicatePreventionFilter::new_with_bits(1 << 20);
    filter.mark_processed(42u128);
    assert!(
        !filter.check_and_mark(b"42"),
        "the bytes domain must be blind to a key-domain mark"
    );

    let filter = DuplicatePreventionFilter::new_with_bits(1 << 20);
    assert!(!filter.check_and_mark(b"42"));
    assert!(
        !filter.is_duplicate(42u128),
        "the key domain must be blind to a bytes-domain mark"
    );
}

#[test]
fn bloom_filter_clamps_the_capacity_hint_on_both_sides() {
    // Below the documented floor of 100_000 bits…
    assert_eq!(DuplicatePreventionFilter::new(1).saturation().bits, 100_000);
    // …and no hint can exceed the 64 MiB ceiling.
    assert_eq!(
        DuplicatePreventionFilter::new(usize::MAX / 2)
            .saturation()
            .bits,
        MAX_BLOOM_BITS
    );
}

#[test]
fn bloom_exact_registry_is_namespaced() {
    let filter = DuplicatePreventionFilter::new(1000);
    filter.register_exact("ns-a", 7, "key-a");
    assert_eq!(filter.lookup_exact("ns-a", 7).as_deref(), Some("key-a"));
    assert_eq!(filter.lookup_exact("ns-b", 7), None, "namespaces isolate");
    assert_eq!(filter.lookup_exact("ns-a", 8), None, "hashes isolate");
}

// ── confidence metrics ────────────────────────────────────────────────────

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn confidence_friction_is_the_documented_log2_formula() {
    assert_eq!(compute_confidence_friction(&HashMap::new()), 0.0);

    let mut one = HashMap::new();
    one.insert("a".to_string(), (1u64, 1.0f32));
    assert!(approx(compute_confidence_friction(&one), 1.0)); // log2(2) * 1

    let mut half = HashMap::new();
    half.insert("b".to_string(), (3u64, 0.5f32));
    assert!(approx(compute_confidence_friction(&half), 1.0)); // log2(4) * 0.5

    let mut both = one.clone();
    both.extend(half);
    assert!(approx(compute_confidence_friction(&both), 2.0));
}

#[test]
fn origin_tracker_slash_is_permanent_until_rehabilitated() {
    let mut tracker = OriginCollisionTracker::new();
    tracker.record_collision("bad_agent", 0.9);
    assert!(!tracker.is_slashed("bad_agent"));

    tracker.slash_origin("bad_agent");
    assert!(tracker.is_slashed("bad_agent"));

    // UT-01: a later collision must not restore confidence.
    tracker.record_collision("bad_agent", 0.95);
    assert!(tracker.is_slashed("bad_agent"));

    tracker.rehabilitate_origin("bad_agent", 0.75);
    assert!(!tracker.is_slashed("bad_agent"));

    tracker.reset();
    assert_eq!(tracker.unique_origins(), 0);
    assert_eq!(tracker.compute_friction(), 0.0);
}

#[test]
fn origin_tracker_friction_matches_one_term_per_origin() {
    let mut tracker = OriginCollisionTracker::new();
    tracker.record_collision("agent_a", 1.0);
    tracker.record_collision("agent_b", 0.5);
    // One collision each: Σ log2(1+1) * confidence = 1.0 + 0.5.
    assert!(approx(tracker.compute_friction(), 1.5));
    assert_eq!(tracker.unique_origins(), 2);
}
