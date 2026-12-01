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
    memory_node_id, memory_record_to_node_owned, metadata_hash_bit, value_canonical_repr,
};
use crate::sdk::types::MemoryRecord;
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
