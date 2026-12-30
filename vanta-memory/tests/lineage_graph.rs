// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-756 / ADR-0066: the lineage endpoints are the memory record nodes.
//!
//! Every assertion here reads the **graph** (`get_node(..).edges`), never the
//! log: the log has been silent by design since `FIND-747`, which is exactly
//! what made the missing edges invisible.
//!
//! Ids: `scene:/persona:/episode:/record:` are a phantom space nothing
//! materializes (A5). The real address of every record is
//! `memory_node_id(namespace, key)` — the one `put` assigns.

use vanta_memory::core::abstractions::{
    DedupAction, DedupDecision, ExtractedMemory, LlmError, LlmRunParams, LlmRunner, MemoryRecord,
    MemoryType,
};
use vanta_memory::core::persona::{generate_persona, PersonaGenerateParams};
use vanta_memory::core::profile::{sync_persona_to_scope, ProfileIsolation};
use vanta_memory::core::prompts::l1_extraction::PromptMode;
use vanta_memory::core::record::l1_writer::{audit_lineage, backfill_lineage};
use vanta_memory::core::record::{apply_dedup_batch, l1_reader::l1_namespace, put_record};
use vanta_memory::core::scene::{scene_namespace, upsert_scene_with_sources};
use vantadb::config::Config;
use vantadb::graph::TraversalDirection;
use vantadb::sdk::{
    memory_node_id, EdgeRecord, Embedded, ForgetMode, ForgetTarget, MemoryInput, MemoryMetadata,
    Value,
};

const SESSION: &str = "s1";

fn open_db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn record(id: &str, provenance: &[&str]) -> MemoryRecord {
    MemoryRecord {
        id: id.into(),
        content: format!("memory {id}"),
        memory_type: MemoryType::Persona,
        priority: 50,
        scene_name: "alpha".into(),
        source_message_ids: Vec::new(),
        metadata: if provenance.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::json!({ "source_episode_ids": provenance })
        },
        timestamps: vec!["2026-01-01T00:00:00.000Z".into()],
        created_at: "2026-01-01T00:00:00.000Z".into(),
        updated_at: "2026-01-01T00:00:00.000Z".into(),
        version: 1,
        session_key: SESSION.into(),
        session_id: SESSION.into(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: None,
        vector: None,
        heat: 0,
        superseded_by: None,
    }
}

fn write_l1(db: &Embedded, id: &str, provenance: &[&str]) {
    put_record(db, &l1_namespace(SESSION), &record(id, provenance), None).expect("put_record");
}

fn l1_node(id: &str) -> u128 {
    memory_node_id(&l1_namespace(SESSION), id)
}

fn scene_node(name: &str) -> u128 {
    memory_node_id(&scene_namespace(SESSION), name)
}

fn edges_of(db: &Embedded, id: u128) -> Vec<EdgeRecord> {
    db.get_node(id)
        .expect("get_node")
        .map(|n| n.edges)
        .unwrap_or_default()
}

fn forward(db: &Embedded, from: u128, to: u128, label: &str) -> usize {
    edges_of(db, from)
        .iter()
        .filter(|e| e.target == to && e.label == label && !e.reverse)
        .count()
}

fn reverse(db: &Embedded, from: u128, to: u128, label: &str) -> usize {
    edges_of(db, from)
        .iter()
        .filter(|e| e.target == to && e.label == label && e.reverse)
        .count()
}

fn derived_forward(db: &Embedded, id: u128) -> usize {
    edges_of(db, id)
        .iter()
        .filter(|e| e.label == "derived_from" && !e.reverse)
        .count()
}

/// MEMG-03 residual (a) - the scoped parents query as a host composes it
/// today: the forward `derived_from` parents of `profile/{scope}/persona`
/// (the `superseded_by` successor is reached by the same forward walk; the
/// scope property is per direction, not per label).
///
/// No new public symbol (ADR-0066 §Relation closes it with the existing API,
/// as the session-layer query did in MEMG-03). Forward-only is the scope
/// boundary, not a style choice: the reverse halves on the episodes point at
/// every scope that derives from them, so a direction-less walk would answer
/// with another scope's persona.
fn scoped_derived_parents(db: &Embedded, isolation: &ProfileIsolation) -> Vec<u128> {
    let ns = vanta_memory::core::profile::profile_namespace(
        &vanta_memory::core::profile::build_profile_isolation_scope(isolation),
    );
    let persona = memory_node_id(&ns, "persona");
    edges_of(db, persona)
        .into_iter()
        .filter(|e| !e.reverse && e.label == "derived_from")
        .map(|e| e.target)
        .collect()
}

/// A1/A2/A3/A5 — an L2 scene pass creates one forward edge per source episode,
/// the record carries the reverse half, the count is exact, and the phantom id
/// space stays empty.
#[test]
fn scene_pass_links_its_episodes() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    write_l1(&db, "m_b", &[]);

    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into(), "m_b".into()],
    )
    .expect("scene");

    let scene = scene_node("alpha");
    for ep in ["m_a", "m_b"] {
        assert_eq!(
            forward(&db, scene, l1_node(ep), "derived_from"),
            1,
            "scene → {ep} forward edge must exist exactly once"
        );
        assert_eq!(
            reverse(&db, l1_node(ep), scene, "derived_from"),
            1,
            "{ep} must carry the reverse half exactly once"
        );
    }
    assert_eq!(
        derived_forward(&db, scene),
        2,
        "exactly one edge per episode"
    );

    // A5 — the fix materializes nothing: the phantom ids were never nodes.
    for phantom in [
        vanta_memory::core::ontology::entity_node_id("scene:s1:alpha"),
        vanta_memory::core::ontology::entity_node_id("episode:s1:m_a"),
    ] {
        assert!(
            db.get_node(phantom).unwrap().is_none(),
            "a phantom lineage id must never become a node"
        );
    }
}

/// A4 — re-running the same scene write does not accumulate edges.
#[test]
fn scene_rewrite_does_not_duplicate_edges() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    let sources = vec!["m_a".to_string()];

    for _ in 0..3 {
        upsert_scene_with_sources(&db, SESSION, "alpha", "summary", "content", sources.clone())
            .expect("scene");
    }

    assert_eq!(derived_forward(&db, scene_node("alpha")), 1);
    assert_eq!(
        reverse(&db, l1_node("m_a"), scene_node("alpha"), "derived_from"),
        1
    );
}

/// A7 — an L1 record links to the episodes it was extracted from.
#[test]
fn l1_record_links_to_its_source_episode() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    write_l1(&db, "m_c", &["m_a"]);

    assert_eq!(
        forward(&db, l1_node("m_c"), l1_node("m_a"), "derived_from"),
        1,
        "record → source episode edge"
    );
    assert_eq!(
        reverse(&db, l1_node("m_a"), l1_node("m_c"), "derived_from"),
        1
    );
}

/// A9 — a parent that is not a record is skipped: no edge, no panic, and no
/// invented node.
#[test]
fn missing_parent_is_skipped_without_inventing_nodes() {
    let db = open_db();
    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["no_existe".into()],
    )
    .expect("scene");

    assert_eq!(derived_forward(&db, scene_node("alpha")), 0);
    assert!(db.get_node(l1_node("no_existe")).unwrap().is_none());
}

/// A12 — a `Soft`-forgotten episode is still a node, so the edge is created:
/// graph existence and recall visibility are different things (ADR-0066 D9).
#[test]
fn soft_forgotten_episode_is_still_a_valid_target() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    db.forget(
        &l1_namespace(SESSION),
        ForgetTarget::Key("m_a".into()),
        ForgetMode::Soft,
    )
    .expect("soft forget");

    assert!(
        db.get_node(l1_node("m_a")).unwrap().is_some(),
        "Soft forget reinserts the node"
    );

    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");

    assert_eq!(
        forward(&db, scene_node("alpha"), l1_node("m_a"), "derived_from"),
        1
    );
}

/// A10 — after a **Hard** forget the episode's node is gone, so the guard skips
/// the edge: no panic, no node invented. `Soft` would not do (it reinserts the
/// node, A12).
#[test]
fn hard_forgotten_episode_produces_no_edge() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");
    assert_eq!(
        derived_forward(&db, scene_node("alpha")),
        1,
        "edge before forget"
    );

    db.forget(
        &l1_namespace(SESSION),
        ForgetTarget::Key("m_a".into()),
        ForgetMode::Hard,
    )
    .expect("hard forget");
    assert!(
        db.get_node(l1_node("m_a")).unwrap().is_none(),
        "Hard forget removes the node"
    );

    // A later pass over a source that no longer exists must be a declared skip.
    upsert_scene_with_sources(
        &db,
        SESSION,
        "beta",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");
    // Without this the zero below would also hold for a `beta` that was never
    // written, making the assertion vacuous under a future refactor.
    assert!(
        db.get_node(scene_node("beta")).unwrap().is_some(),
        "beta must exist for the zero to mean anything"
    );
    assert_eq!(
        derived_forward(&db, scene_node("beta")),
        0,
        "no edge can exist to a deleted node"
    );
    assert!(db.get_node(l1_node("m_a")).unwrap().is_none());

    // FIND-1018: `delete_inner` now detaches the counterpart halves too, so no
    // edge survives pointing at the deleted node. The assertion below used to
    // pin the dangling edge as declared debt; it is now the regression gate.
    assert_eq!(
        derived_forward(&db, scene_node("alpha")),
        0,
        "no edge survives to a deleted node (FIND-1018)"
    );
}

/// A11 — the path the pipeline actually uses: `apply_dedup_batch` (never
/// `put_record_with_options`). Without this assertion the batch flush stays
/// unlinked while every other test passes.
#[test]
fn batch_flush_links_records() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);

    let memory = ExtractedMemory {
        content: "user prefers dark mode".into(),
        memory_type: MemoryType::Persona,
        priority: 80,
        source_message_ids: vec!["m_a".into()],
        scene_name: "alpha".into(),
        metadata: serde_json::Value::Null,
    };
    let decision = DedupDecision {
        record_id: "m_batch".into(),
        action: DedupAction::Store,
        target_ids: vec![],
        contradicts: vec![],
        merged_content: None,
        merged_type: None,
        merged_priority: None,
        merged_timestamps: None,
    };

    apply_dedup_batch(
        &db,
        SESSION,
        SESSION,
        &[memory],
        &[decision],
        1_700_000_000_000,
        None,
    )
    .expect("batch flush");

    assert_eq!(
        forward(&db, l1_node("m_batch"), l1_node("m_a"), "derived_from"),
        1,
        "the batch path must link its records to their source episodes"
    );
}

/// Fake runner returning one fixed payload (same shape as `tests/persona.rs`).
struct Fixed(String);

impl LlmRunner for Fixed {
    fn run(&self, _params: &LlmRunParams) -> Result<String, LlmError> {
        Ok(self.0.clone())
    }
}

/// A6 — L3 persona pass links to its episodes **and** to its scenes.
fn generate_persona_for(db: &Embedded) {
    let output = format!(
        "{{\"persona\":\"{}\"}}",
        "# User Narrative Profile\n\nArchetype: builder.".replace('\n', "\\n")
    );
    let result = generate_persona(
        db,
        &Fixed(output),
        &PersonaGenerateParams {
            session_key: SESSION,
            total_processed: 2,
            prompt_mode: PromptMode::Chat,
            trigger_info: None,
        },
    );
    assert!(
        result.success,
        "persona generation failed: {:?}",
        result.error
    );
    assert!(result.updated);
}

#[test]
fn persona_links_to_episodes_and_scenes() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");

    generate_persona_for(&db);

    let persona = memory_node_id(
        &vanta_memory::core::persona::persona_namespace(SESSION),
        "persona.md",
    );
    assert_eq!(
        forward(&db, persona, l1_node("m_a"), "derived_from"),
        1,
        "persona → episode"
    );
    assert_eq!(
        forward(&db, persona, scene_node("alpha"), "derived_from"),
        1,
        "persona → scene"
    );
}

/// A8 — the scoped persona (D5): the fifth write site, which had no edge at all.
#[test]
fn scoped_persona_links_to_episodes() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");
    generate_persona_for(&db);

    let isolation = ProfileIsolation::default();
    let outcome = sync_persona_to_scope(&db, SESSION, &isolation).expect("sync");
    assert!(outcome.updated, "scoped persona must be written");

    // `PERSONA_KEY` in `profile_sync` is the literal `"persona"` (private,
    // but the fixture key is already sanitized).
    let scoped = memory_node_id(
        &vanta_memory::core::profile::profile_namespace(
            &vanta_memory::core::profile::build_profile_isolation_scope(&isolation),
        ),
        "persona",
    );
    assert_eq!(
        forward(&db, scoped, l1_node("m_a"), "derived_from"),
        1,
        "scoped persona → episode"
    );
}

/// MEMG-03 residual (a) - the scoped layer's lineage query, with its scope
/// boundary pinned. Both scopes derive from the same episodes, so the forward
/// halves are identical and only the reverse ones distinguish them: that is
/// exactly why the query is forward-only.
#[test]
fn scoped_persona_lineage_query_stays_inside_its_scope() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    upsert_scene_with_sources(
        &db,
        SESSION,
        "alpha",
        "summary",
        "content",
        vec!["m_a".into()],
    )
    .expect("scene");
    generate_persona_for(&db);

    let iso_a = ProfileIsolation {
        team_id: "team-a".into(),
        agent_id: "agent-1".into(),
    };
    let iso_b = ProfileIsolation {
        team_id: "team-b".into(),
        agent_id: "agent-1".into(),
    };
    for iso in [&iso_a, &iso_b] {
        let outcome = sync_persona_to_scope(&db, SESSION, iso).expect("sync");
        assert!(outcome.updated, "fresh scope must be written");
    }

    let persona_a = memory_node_id(
        &vanta_memory::core::profile::profile_namespace(
            &vanta_memory::core::profile::build_profile_isolation_scope(&iso_a),
        ),
        "persona",
    );
    let persona_b = memory_node_id(
        &vanta_memory::core::profile::profile_namespace(
            &vanta_memory::core::profile::build_profile_isolation_scope(&iso_b),
        ),
        "persona",
    );

    let parents = scoped_derived_parents(&db, &iso_a);
    assert_eq!(
        parents,
        vec![l1_node("m_a")],
        "scope A answers with its own parent"
    );
    assert!(
        !parents.contains(&persona_b),
        "scope B's persona is never a parent of scope A"
    );

    // Non-vacuous: B's persona is one reverse hop from the shared episode.
    assert_eq!(
        reverse(&db, l1_node("m_a"), persona_b, "derived_from"),
        1,
        "the leak surface exists on the episode"
    );
    let both = db
        .graph_bfs(&[persona_a], 2, TraversalDirection::Both)
        .expect("bfs both");
    assert!(
        both.contains(&persona_b),
        "a direction-less query would cross scopes: {both:?}"
    );
    let forward_walk = db
        .graph_bfs(&[persona_a], 2, TraversalDirection::Forward)
        .expect("bfs forward");
    assert!(
        !forward_walk.contains(&persona_b),
        "forward walk cannot cross scopes: {forward_walk:?}"
    );
}

/// A record written straight through the SDK: provenance in metadata, no
/// lineage edge (the `memory_put`-direct bypass, FIND-772).
fn legacy_record(db: &Embedded, id: &str, parents: &[&str]) {
    let mut metadata = MemoryMetadata::new();
    if !parents.is_empty() {
        metadata.insert(
            "derived_from".into(),
            Value::ListString(parents.iter().map(|p| (*p).to_string()).collect()),
        );
    }
    db.put(MemoryInput {
        namespace: l1_namespace(SESSION),
        key: id.into(),
        payload: format!("{{\"id\":\"{id}\"}}"),
        metadata,
        ..Default::default()
    })
    .expect("direct put");
}

/// FIND-772 B1/B2 - the backfill rebuilds the edges a record written outside
/// the lineage sites never got, and a second pass creates none.
#[test]
fn backfill_links_legacy_records_idempotently() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    legacy_record(&db, "m_legacy", &["m_a"]);

    let before = audit_lineage(&db).expect("audit");
    assert_eq!(
        before.without, 1,
        "the legacy record declares a parent and has no edge"
    );

    let first = backfill_lineage(&db).expect("backfill");
    assert_eq!(first.edges_created, 1);
    assert_eq!(first.skipped_missing_parent, 0);

    let second = backfill_lineage(&db).expect("backfill twice");
    assert_eq!(
        second.edges_created, 0,
        "idempotent: no edge on the second pass"
    );
    assert_eq!(second.edges_present, 1);

    let after = audit_lineage(&db).expect("audit after");
    assert_eq!(after.without, 0);
    assert_eq!(after.with_derived, 1);
    assert_eq!(after.duplicated, 0, "no double edge (D7)");
    assert_eq!(
        forward(&db, l1_node("m_legacy"), l1_node("m_a"), "derived_from"),
        1
    );
}

/// FIND-772 B3 - a Hard-forgotten parent is a declared skip: no edge, no
/// invented node, no panic (the guard inside `ensure_lineage_edge`).
#[test]
fn backfill_skips_hard_forgotten_parent() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    db.forget(
        &l1_namespace(SESSION),
        ForgetTarget::Key("m_a".into()),
        ForgetMode::Hard,
    )
    .expect("hard forget");
    legacy_record(&db, "m_legacy", &["m_a"]);

    let report = backfill_lineage(&db).expect("backfill");
    assert_eq!(report.edges_created, 0);
    assert_eq!(report.skipped_missing_parent, 1);
    assert!(
        db.get_node(l1_node("m_a")).unwrap().is_none(),
        "no node invented"
    );
    assert_eq!(derived_forward(&db, l1_node("m_legacy")), 0);
}

/// FIND-772 B4 - a persona declares its scenes as well as its episodes: the
/// pass links the scene parent and the census does not call it a duplicate.
#[test]
fn backfill_links_persona_scene_parents() {
    let db = open_db();
    upsert_scene_with_sources(&db, SESSION, "alpha", "summary", "content", vec![]).expect("scene");
    let persona_ns = vanta_memory::core::persona::persona_namespace(SESSION);
    db.put(MemoryInput {
        namespace: persona_ns.clone(),
        key: "persona.md".into(),
        payload: serde_json::json!({
            "content": "p",
            "source_episode_ids": [],
            "source_scene_names": ["alpha"],
        })
        .to_string(),
        ..Default::default()
    })
    .expect("direct persona put");

    let before = audit_lineage(&db).expect("audit");
    assert_eq!(before.without, 1);
    assert_eq!(before.duplicated, 0);

    let report = backfill_lineage(&db).expect("backfill");
    assert_eq!(report.edges_created, 1);
    assert_eq!(
        backfill_lineage(&db).expect("backfill twice").edges_created,
        0
    );

    let after = audit_lineage(&db).expect("audit after");
    assert_eq!(after.without, 0);
    assert_eq!(after.with_derived, 1);
    assert_eq!(after.duplicated, 0);
    assert_eq!(
        forward(
            &db,
            memory_node_id(&persona_ns, "persona.md"),
            scene_node("alpha"),
            "derived_from"
        ),
        1,
        "persona -> scene edge rebuilt"
    );
}

/// FIND-772 B5 - a raw L0 turn in `source_message_ids` is unlinkable by
/// design: the census separates it from the real gap and the pass skips it.
#[test]
fn audit_classifies_unlinkable_l0_turns() {
    let db = open_db();
    db.put(MemoryInput {
        namespace: l1_namespace(SESSION),
        key: "m_turn".into(),
        payload: serde_json::json!({ "id": "m_turn", "source_message_ids": ["turn-1"] })
            .to_string(),
        ..Default::default()
    })
    .expect("direct put");

    let audit = audit_lineage(&db).expect("audit");
    assert_eq!(audit.declared, 1);
    assert_eq!(audit.without, 0, "no resolvable parent is not a gap");
    assert_eq!(audit.unlinkable, 1);
    assert_eq!(audit.unresolved_parents, 1);

    let report = backfill_lineage(&db).expect("backfill");
    assert_eq!(report.edges_created, 0);
    assert_eq!(report.skipped_missing_parent, 1);
}

/// FIND-772 B6 - a half-linked record is `partial`, and the pass completes it
/// without duplicating the edge that already existed.
#[test]
fn backfill_completes_partial_lineage() {
    let db = open_db();
    write_l1(&db, "m_a", &[]);
    write_l1(&db, "m_b", &[]);
    legacy_record(&db, "m_legacy", &["m_a", "m_b"]);
    db.add_edge(
        l1_node("m_legacy"),
        l1_node("m_a"),
        "derived_from",
        None,
        Some(1),
    )
    .expect("half edge");

    let before = audit_lineage(&db).expect("audit");
    assert_eq!(before.partial, 1);

    let report = backfill_lineage(&db).expect("backfill");
    assert_eq!(report.edges_created, 1);
    assert_eq!(report.edges_present, 1);

    let after = audit_lineage(&db).expect("audit after");
    assert_eq!(after.partial, 0);
    assert_eq!(after.with_derived, 1);
    assert_eq!(after.duplicated, 0);
}
