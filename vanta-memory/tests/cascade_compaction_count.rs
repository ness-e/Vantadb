// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-826 D3: a cascade forget must rewrite the byte store **once**, not once
//! per deleted record.
//!
//! The measured number is the count of `compact_wal` spans. One `compact_wal`
//! is one compaction cycle: `Embedded::compact_purged` calls it and
//! `compact_layout` back to back, so counting one counts the pair (and
//! `compact_layout` carries no `#[instrument]`, so it cannot be counted
//! separately without adding instrumentation to production code).
//!
//! RED (before the fix): the cascade called `delete_certified` once per record,
//! so a cascade that erases 5 records produced **5** rewrites of the same
//! journal/vstore. GREEN: **1**.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use vantadb::config::Config;
use vantadb::sdk::{Embedded, ForgetMode, MemoryInput, MemoryMetadata};
use vantadb::storage::BackendKind;

use vanta_memory::core::abstractions::{MemoryRecord, MemoryType, PersonaMode};
use vanta_memory::core::ontology::triplets_namespace;
use vanta_memory::core::persona::persona_generator::{persona_namespace, PERSONA_KEY};
use vanta_memory::core::persona::PersonaRecord;
use vanta_memory::core::record::cascade_forget::{forget, put_l3_axiom};
use vanta_memory::core::record::l1_reader::l1_namespace;
use vanta_memory::core::record::put_record;
use vanta_memory::core::scene::scene_index::upsert_scene_with_sources;

/// Counts `new_span` for spans named `compact_wal`.
#[derive(Clone, Default)]
struct CompactionCounter {
    compactions: Arc<AtomicUsize>,
    next_id: Arc<AtomicU64>,
}

impl CompactionCounter {
    fn count(&self) -> usize {
        self.compactions.load(Ordering::SeqCst)
    }
}

impl Subscriber for CompactionCounter {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, span: &Attributes<'_>) -> Id {
        if span.metadata().name() == "compact_wal" {
            self.compactions.fetch_add(1, Ordering::SeqCst);
        }
        // Id 0 is invalid for `tracing`; ids only have to be unique here.
        Id::from_u64(self.next_id.fetch_add(1, Ordering::SeqCst) + 1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, _event: &Event<'_>) {}

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

fn open_db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        read_only: false,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn seed_episode(db: &Embedded, session: &str, id: &str, scene_name: &str) {
    let now = vantadb::sdk::tsfmt::to_rfc3339(jiff::Timestamp::now());
    let record = MemoryRecord {
        id: id.to_string(),
        content: format!("PII payload of {id}"),
        memory_type: MemoryType::Episodic,
        priority: 90,
        scene_name: scene_name.to_string(),
        source_message_ids: vec![format!("msg_{id}")],
        metadata: serde_json::json!({ "is_episodic": true }),
        timestamps: vec![now.clone()],
        created_at: now.clone(),
        updated_at: now,
        version: 1,
        session_key: session.to_string(),
        session_id: session.to_string(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: None,
        vector: None,
        heat: 1,
        superseded_by: None,
    };
    put_record(db, &l1_namespace(session), &record, None).expect("put l1 record");
}

/// Seeds 5 certified-erasable records reachable from `ep_a`: the L1 episode, its
/// L2 scene, its L3 axiom, the session persona and a bitemporal triplet.
/// `ep_b` (a second episode and scene that do **not** derive from `ep_a`) is the
/// witness that must survive.
fn seed_session(db: &Embedded, session: &str) {
    seed_episode(db, session, "ep_a", "scene_a");
    seed_episode(db, session, "ep_b", "scene_b");

    upsert_scene_with_sources(
        db,
        session,
        "scene_a",
        "Scene A summary",
        "Scene A content",
        vec!["ep_a".to_string()],
    )
    .expect("upsert scene_a");
    upsert_scene_with_sources(
        db,
        session,
        "scene_b",
        "Scene B summary",
        "Scene B content",
        vec!["ep_b".to_string()],
    )
    .expect("upsert scene_b");

    put_l3_axiom(db, session, "axiom_a", "Axiom A", vec!["ep_a".to_string()]).expect("put axiom_a");

    let mut persona_meta = MemoryMetadata::new();
    persona_meta.insert(
        "source_episode_ids".into(),
        vantadb::sdk::Value::ListString(vec!["ep_a".to_string()]),
    );
    let persona = PersonaRecord {
        content: "Persona of ep_a".to_string(),
        mode: PersonaMode::First,
        generated_at_ms: 1000,
        generated_at: vantadb::sdk::tsfmt::to_rfc3339(jiff::Timestamp::now()),
        scene_versions: None,
        source_episode_ids: vec!["ep_a".to_string()],
        source_scene_names: vec!["scene_a".to_string()],
    };
    db.put(MemoryInput {
        namespace: persona_namespace(session),
        key: PERSONA_KEY.to_string(),
        payload: serde_json::to_string(&persona).expect("serialize persona"),
        metadata: persona_meta,
        ..Default::default()
    })
    .expect("store persona");

    // 5th erasable record: a bitemporal triplet derived from `ep_a`.
    let mut triplet_meta = MemoryMetadata::new();
    triplet_meta.insert(
        "source_episode_ids".into(),
        vantadb::sdk::Value::ListString(vec!["ep_a".to_string()]),
    );
    db.put(MemoryInput {
        namespace: triplets_namespace(session),
        key: "trip_a".to_string(),
        payload: r#"{"subject":"ep_a","predicate":"mentioned_in","object":"scene_a"}"#.to_string(),
        metadata: triplet_meta,
        ..Default::default()
    })
    .expect("store triplet");
}

#[test]
fn the_pre_fix_path_is_measured_not_assumed() {
    // FIND-826 D3 baseline: the cascade used to call `delete_certified` once per
    // record (one loop per level). This measures that path directly — 5 records
    // ⇒ 5 rewrites — so the "1" asserted below is a real delta and not a number
    // chosen to fit. It also proves the span counter tracks the number of
    // compactions rather than always returning 1.
    let db = open_db();
    let session = "find826-d3-baseline";
    seed_session(&db, session);

    let counter = CompactionCounter::default();
    let _default = tracing::subscriber::set_default(counter.clone());
    tracing::callsite::rebuild_interest_cache();

    let targets = [
        (l1_namespace(session), "ep_a".to_string()),
        (
            vanta_memory::core::scene::scene_index::scene_namespace(session),
            "scene_a".to_string(),
        ),
        (persona_namespace(session), PERSONA_KEY.to_string()),
        (l1_namespace(session), "axiom_a".to_string()),
        (triplets_namespace(session), "trip_a".to_string()),
    ];
    for (namespace, key) in &targets {
        db.delete_certified(namespace, key)
            .expect("per-key certified delete");
    }

    assert_eq!(
        counter.count(),
        targets.len(),
        "the pre-fix call shape (delete_certified once per record) rewrites the \
         byte store once per record"
    );
}

#[test]
fn certified_cascade_compacts_once_not_once_per_record() {
    let db = open_db();
    let session = "find826-d3-session";
    seed_session(&db, session);

    let counter = CompactionCounter::default();
    let _default = tracing::subscriber::set_default(counter.clone());
    // The callsite interest may have been cached as "never" before this thread
    // installed a subscriber; force a re-evaluation.
    tracing::callsite::rebuild_interest_cache();

    let receipt =
        forget(&db, session, "ep_a", ForgetMode::Certified).expect("certified cascade forget");

    let compactions = counter.count();
    assert_eq!(receipt.status, "erased");
    assert_eq!(
        receipt.certificates.len(),
        5,
        "the cascade must attest exactly the 5 erased records \
         (L1 + L2 + L3 + persona + triplet), got {}",
        receipt.certificates.len()
    );
    // A counter that never fires would make the assertion below vacuous.
    assert!(
        compactions > 0,
        "the compaction counter never fired — the measurement is broken"
    );
    assert_eq!(
        compactions,
        1,
        "cascade forget rewrote the byte store {compactions} times for {} records; \
         the rewrite is database-wide, so it must run once at the end (FIND-826 D3)",
        receipt.certificates.len()
    );

    // The witness survives: one rewrite must not erase what was not deleted.
    let survivor = db
        .get(&l1_namespace(session), "ep_b")
        .expect("read witness")
        .expect("witness ep_b must survive the cascade");
    assert!(
        survivor.payload.contains("PII payload of ep_b"),
        "witness payload changed: {}",
        survivor.payload
    );
}
