//! `FIND-937` — how much of the **live** data actually carries the metadata
//! projection, which is the question the row refuses to answer by assumption.
//!
//! The row proposes rejecting a candidate on `header.bitset` before its payload
//! is decoded. That is only sound while *every* live node carries the
//! projection: a node written before it existed has `bitset == 0`, and a strict
//! `matches_mask` against a non-empty mask would reject it, losing a hit. Two
//! lanes already paid for this class of mistake (`FIND-915` with
//! `FIELD_NAMESPACE`, `FIND-935` with a fixture that never reached the code).
//!
//! So the deliverable is the **number**, and these tests are how it stays a
//! number instead of a claim:
//!
//! 1. every node written by the memory constructor carries the projection
//!    (coverage = 100 % for data written by this build);
//! 2. the projection is **faithful** — the bits are exactly the ones the
//!    canonical `(key, value)` pair hashes to, so a query mask derived from a
//!    matching filter is always a subset of the node's bits;
//! 3. a node written *outside* that constructor lands at `bitset == 0`, which
//!    is what a store written by a released build looks like (`v0.9.0` had the
//!    mask on the query side only — `serialization/mod.rs` had no `set_bit`
//!    until `928df0970`, 2026-10-31, 201 commits after the tag). A gate must
//!    therefore treat `bitset == 0` as **not rejectable**.
//!
//! Run with `cargo nextest run -p vantadb --profile audit -E 'test(find937)'`
//! `--success-output immediate`.

use super::*;
use crate::sdk::serialization::{
    memory_node_id, memory_record_to_node_owned, metadata_hash_bit, relational_passes_memory_gate,
    value_canonical_repr, FIELD_NAMESPACE,
};
use crate::sdk::types::MemoryRecord;
use crate::storage::engine::get::bitset_admits;
use crate::MemoryMetadata;
use crate::Value;

/// The namespace the fixture writes, and the one the masks are built from.
const NS: &str = "coverage";

/// Build one memory record exactly like the SDK write path does: namespace,
/// key, payload, metadata and a non-zero-norm vector (the index rejects a
/// zero-norm vector under cosine — `FIND-935`'s first fixture lesson).
fn record(i: usize, session: &str) -> MemoryRecord {
    let mut metadata = MemoryMetadata::new();
    metadata.insert("session_id".into(), Value::String(session.into()));
    metadata.insert("turn".into(), Value::Int(i as i64));
    metadata.insert("layer".into(), Value::String("L1".into()));
    MemoryRecord {
        namespace: NS.into(),
        key: format!("k{i:04}"),
        payload: format!("payload {i}"),
        metadata,
        created_at_ms: 1,
        updated_at_ms: 1,
        version: 1,
        node_id: memory_node_id(NS, &format!("k{i:04}")),
        vector: Some(vec![1.0 + i as f32 * 0.01, 0.5, 0.25, 0.125]),
        ..Default::default()
    }
}

/// Write `n` records spread over `sessions`, through the constructor the SDK
/// uses (`memory_record_to_node_owned`), and return `(record, node_id)` pairs.
fn seed(engine: &StorageEngine, n: usize, sessions: &[&str]) -> Vec<MemoryRecord> {
    let mut written = Vec::with_capacity(n);
    for i in 0..n {
        let rec = record(i, sessions[i % sessions.len()]);
        let (node, rec) = memory_record_to_node_owned(rec);
        engine.insert(&node).expect("insert memory node");
        written.push(rec);
    }
    written
}

/// **The coverage number.** Of the live nodes this build writes, how many carry
/// the projection? Any node at `bitset == 0` is one the proposed gate could not
/// safely judge, so the count is the gate's licence — and it has to be the
/// whole set, not most of it.
#[test]
fn find937_written_nodes_carry_the_projection() {
    const N: usize = 120;
    const SESSIONS: &[&str] = &["s1", "s2", "s3", "s4", "s5"];

    let engine = in_memory_engine();
    let written = seed(&engine, N, SESSIONS);

    let ids: Vec<u128> = written.iter().map(|r| r.node_id).collect();
    let live = engine.get_many(&ids).expect("get_many");
    assert_eq!(live.len(), N, "every written node must be live");

    let projected = live.iter().filter(|n| !n.bitset.is_empty()).count();
    println!(
        "FIND-937 coverage: {projected} of {} live nodes carry the projection",
        live.len()
    );
    assert_eq!(
        projected,
        live.len(),
        "a live node without the projection forces the gate into its superset fallback"
    );

    // Faithfulness: the bits are what the canonical pair hashes to. `__ns__` is
    // the writer's namespace slot; every metadata pair is hashed verbatim.
    let ns_bit = metadata_hash_bit("__ns__", NS);
    for node in &live {
        assert!(
            node.bitset.has_bit(ns_bit),
            "node {} lacks the namespace bit",
            node.id
        );
    }
    for rec in &written {
        let node = live.iter().find(|n| n.id == rec.node_id).expect("node");
        for (key, value) in &rec.metadata {
            let bit = metadata_hash_bit(key, &value_canonical_repr(value));
            assert!(
                node.bitset.has_bit(bit),
                "node {} lacks the bit for metadata `{key}`, so a filter on it \
                 would be rejected before the payload tells the truth",
                node.id
            );
        }
    }
}

/// **The trap, made visible.** A node written by any path that does not run the
/// memory constructor lands at `bitset == 0` — exactly the shape of every node
/// in a store written by `v0.9.0`, and of the old half of a store that has been
/// reopened and appended to since. `matches_mask` against a non-empty mask
/// returns **false** for it, so a gate that does not special-case zero loses
/// every legacy hit. This test exists so that fact cannot be forgotten.
#[test]
fn find937_a_node_without_the_projection_is_indistinguishable_from_a_legacy_one() {
    let engine = in_memory_engine();

    // A raw node: no `memory_record_to_node_owned`, so no projection.
    let mut raw = UnifiedNode::new(7);
    raw.vector = crate::node::VectorRepresentations::Full(vec![1.0, 0.5, 0.25, 0.125]);
    engine.insert(&raw).expect("insert raw node");

    // And one through the constructor, for contrast in the same store.
    let written = seed(&engine, 1, &["s1"]);

    let live = engine.get_many(&[7, written[0].node_id]).expect("get_many");
    let legacy = live.iter().find(|n| n.id == 7).expect("raw node");
    let projected = live
        .iter()
        .find(|n| n.id == written[0].node_id)
        .expect("memory node");

    assert!(legacy.bitset.is_empty(), "a raw node has no projection");
    assert!(!projected.bitset.is_empty(), "a memory node carries one");
    println!(
        "FIND-937 mixed store: raw node bitset_empty={} · memory node bitset_empty={}",
        legacy.bitset.is_empty(),
        projected.bitset.is_empty()
    );

    // The mask a `(namespace, session_id)` query builds, and what each node
    // answers to it: the legacy node says **no** even though it is in the
    // namespace, which is precisely the lost hit a zero-blind gate would ship.
    let mut mask = crate::node::FilterBitset::new();
    mask.set_bit(metadata_hash_bit("__ns__", NS));
    mask.set_bit(metadata_hash_bit(
        "session_id",
        &value_canonical_repr(&Value::String("s1".into())),
    ));
    assert!(
        !legacy.bitset.matches_mask(&mask),
        "the legacy node cannot match the mask — the gate must not reject on it",
    );
    assert!(
        projected.bitset.matches_mask(&mask),
        "a projected node in the namespace matches its own mask"
    );
}

/// The projection the mask reads lives in the vstore header, so it must survive
/// a reopen: writing in one process and querying in another is the normal shape
/// of a memory store, and a header decoded fresh from disk is the only case a
/// search in a new process ever sees.
#[cfg(any(feature = "fjall", feature = "rocksdb"))]
#[test]
fn find937_mask_still_decides_after_a_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().to_str().expect("utf8 path").to_string();
    let written = {
        let engine = StorageEngine::open(&path).expect("open disk engine");
        let written = seed(&engine, 4, &["s1", "s2"]); // k0 s1 · k1 s2 · k2 s1 · k3 s2
        let mut raw = UnifiedNode::new(7);
        raw.vector = crate::node::VectorRepresentations::Full(vec![1.0, 0.5, 0.25, 0.125]);
        engine.insert(&raw).expect("insert raw node");
        engine.flush().expect("flush");
        written
    };

    let engine = StorageEngine::open(&path).expect("reopen disk engine");
    let ids = vec![
        written[1].node_id,
        written[0].node_id,
        7,
        written[2].node_id,
    ];
    let kept = engine
        .get_many_where(&ids, query_mask("s1"), |_| true)
        .expect("masked read after reopen");
    assert_eq!(
        kept.iter().map(|n| n.id).collect::<Vec<_>>(),
        vec![written[0].node_id, 7, written[2].node_id],
        "the persisted projection decides exactly as the in-process one did"
    );
}

// ─── The gate itself: mask pre-filter on `get_many_where` ─────────────────────

/// The mask `lexical_search` builds for `(NS, session_id = session)`:
/// `bitset_from_filters(ns, filters).to_u128()`. Mirrored here because the
/// builder lives on `Embedded` (`src/sdk/search/`), outside this module.
fn query_mask(session: &str) -> u128 {
    let mut mask = crate::node::FilterBitset::new();
    mask.set_bit(metadata_hash_bit("__ns__", NS));
    mask.set_bit(metadata_hash_bit(
        "session_id",
        &value_canonical_repr(&Value::String(session.into())),
    ));
    mask.to_u128()
}

/// The three-way rule of the pre-gate, as a truth table: it only rejects when
/// **both** sides carry information and the mask is not a subset.
#[test]
fn find937_bitset_gate_never_rejects_a_zero_on_either_side() {
    assert!(bitset_admits(0b1010, 0), "no mask → nothing to reject");
    assert!(
        bitset_admits(0, 0b1010),
        "a node without the projection says nothing → never reject (published stores)"
    );
    assert!(bitset_admits(0b1010, 0b0010), "mask ⊂ projection → admit");
    assert!(bitset_admits(0b1010, 0b1010), "mask == projection → admit");
    assert!(
        !bitset_admits(0b1000, 0b0010),
        "projection present but missing the mask bit → the only rejecting case"
    );
}

/// The pre-gate on the real read path: it decides with the mask alone (the
/// relational gate here accepts everything), it keeps the `bitset == 0` node,
/// and it preserves the `ids` order of `FIND-936`.
#[test]
fn find937_mask_gate_rejects_before_the_relational_gate_and_keeps_legacy_nodes() {
    let engine = in_memory_engine();
    let written = seed(&engine, 4, &["s1", "s2"]); // k0000 s1 · k0001 s2 · k0002 s1 · k0003 s2

    // A node with the namespace and the filter satisfied **relationally** but
    // no projection at all: the shape of every node of a published store.
    let mut raw = UnifiedNode::new(7);
    raw.vector = crate::node::VectorRepresentations::Full(vec![1.0, 0.5, 0.25, 0.125]);
    raw.relational.insert(
        FIELD_NAMESPACE.into(),
        crate::node::FieldValue::String(NS.into()),
    );
    raw.relational.insert(
        "session_id".into(),
        crate::node::FieldValue::String("s1".into()),
    );
    engine.insert(&raw).expect("insert raw node");

    // Cold cache: the mask gate lives on the backend path (a cache hit is
    // already materialized, nothing to save there), so the read has to reach it.
    engine.cache.volatile.write().clear();

    let ids = vec![
        written[1].node_id,
        written[0].node_id,
        7,
        written[2].node_id,
    ];
    let mask = query_mask("s1");

    // Gate accepts everything: whatever is dropped, the mask dropped it.
    let kept = engine
        .get_many_where(&ids, mask, |_| true)
        .expect("masked read");
    assert_eq!(
        kept.iter().map(|n| n.id).collect::<Vec<_>>(),
        vec![written[0].node_id, 7, written[2].node_id],
        "s2 nodes rejected by the mask alone · raw node kept · ids order kept"
    );

    // Same ids, no mask: nothing is rejected.
    let all = engine
        .get_many_where(&ids, 0, |_| true)
        .expect("unmasked read");
    assert_eq!(
        all.iter().map(|n| n.id).collect::<Vec<_>>(),
        ids,
        "mask == 0 disables the pre-gate entirely"
    );
}

/// The safety property the whole change rests on: over a mixed corpus, every
/// node the **relational** gate keeps is admitted by the mask gate. A node that
/// breaks this is a lost hit, and the recall digest is the end-to-end guard.
#[test]
fn find937_mask_gate_is_a_superset_of_the_relational_gate() {
    let engine = in_memory_engine();
    let written = seed(&engine, 12, &["s1", "s2", "s3"]);
    engine.cache.volatile.write().clear();

    let ids: Vec<u128> = written.iter().map(|r| r.node_id).collect();
    let all = engine.get_many(&ids).expect("get_many");
    assert_eq!(all.len(), ids.len(), "every written node is live");

    let mut filters = MemoryMetadata::new();
    filters.insert("session_id".into(), Value::String("s1".into()));
    let mask = query_mask("s1");

    let mut passed = 0usize;
    for node in &all {
        if relational_passes_memory_gate(&node.relational, NS, &filters) {
            passed += 1;
            assert!(
                bitset_admits(node.bitset.to_u128(), mask),
                "node {} passes the relational gate but the mask would reject it \
                 before the payload is read → lost hit",
                node.id
            );
        }
    }
    assert!(passed > 0, "fixture must exercise the passing side");
    println!(
        "FIND-937 superset: {passed} of {} nodes pass the relational gate, all admitted by the mask",
        all.len()
    );
}
