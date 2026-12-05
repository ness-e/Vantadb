// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MEM-18 D19 — auto-recall (prepend/append split, 3 modes), memory-prompt
//! resolver/composer, and profile sync. All storage runs against an in-memory
//! VantaDB; no LLM involved (recall is LLM-free).

use vanta_memory::core::abstractions::{MemoryRecord, MemoryType, PersonaMode, SceneIndexEntry};
use vanta_memory::core::hooks::{
    perform_auto_recall, AutoRecallParams, RecallConfig, RecallMode, RecallScope,
};
use vanta_memory::core::memory_prompt::{
    compose_memory_system_prompt, resolve_memory_prompt, MemoryPromptLayer, MemoryPromptRecord,
    MemoryPromptSettingRecord, MemoryPromptSource, MemoryPromptStore, PromptStatus, ResolveTarget,
};
use vanta_memory::core::persona::persona_generator::PersonaRecord;
use vanta_memory::core::profile::{
    build_profile_isolation_scope, parse_profile_isolation_scope, read_scoped_persona,
    sync_persona_to_scope, ProfileIsolation,
};
use vanta_memory::core::record::l1_reader::l1_namespace;
use vanta_memory::core::scene::scene_navigation::generate_scene_navigation;
use vantadb::config::Config;
use vantadb::sdk::Embedded;

fn db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn record(id: &str, content: &str) -> MemoryRecord {
    MemoryRecord {
        id: id.into(),
        content: content.into(),
        memory_type: MemoryType::Persona,
        priority: 80,
        scene_name: "ui-setup".into(),
        source_message_ids: vec![],
        metadata: serde_json::Value::Null,
        timestamps: vec![],
        created_at: "2026-08-20T10:00:00Z".into(),
        updated_at: "2026-08-20T10:00:00Z".into(),
        version: 1,
        session_key: "sess-1".into(),
        session_id: "".into(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: None,
        vector: None,
        heat: 0,
        superseded_by: None,
    }
}
fn write_persona(db: &Embedded, body: &str) {
    let ns = "persona/sess-1";
    // Navigation footer in the exact format MEM-15 generates (strip depends
    // on its header).
    let nav = generate_scene_navigation(&[SceneIndexEntry {
        filename: "ui-setup".into(),
        summary: "summary".into(),
        heat: 3,
        created: "2026-08-20T10:00:00Z".into(),
        updated: "2026-08-20T11:00:00Z".into(),
    }]);
    let record = PersonaRecord {
        content: format!("{body}\n\n{nav}\n"),
        mode: PersonaMode::First,
        generated_at_ms: 1_000,
        generated_at: "2026-08-20T10:00:00Z".into(),
        scene_versions: None,
        source_episode_ids: vec![],
        source_scene_names: vec![],
    };
    use vantadb::sdk::{MemoryInput, MemoryMetadata};
    db.put(MemoryInput {
        namespace: ns.into(),
        key: "persona.md".into(),
        payload: serde_json::to_string(&record).unwrap(),
        metadata: MemoryMetadata::new(),
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .expect("put persona");
}

/// Persist an L1 record exactly as `read_session_records` expects it.
fn put_l1(db: &Embedded, record: &MemoryRecord) {
    use vantadb::sdk::{MemoryInput, MemoryMetadata};
    db.put(MemoryInput {
        namespace: l1_namespace(&record.session_key),
        key: record.id.clone(),
        payload: serde_json::to_string(record).unwrap(),
        metadata: MemoryMetadata::new(),
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .expect("put l1 record");
}

#[test]
fn recall_splits_dynamic_prepend_from_stable_append() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    write_persona(&db, "The user is a night owl.");

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("content to inject");

    // Dynamic L1 memories → prepend.
    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.starts_with("<relevant-memories>"));
    assert!(prepend.contains("[persona|ui-setup] user prefers dark mode"));
    assert!(!prepend.contains("<user-persona>"));

    // Stable persona + guide → append.
    let append = out.append_system_context.expect("append");
    assert!(append.contains("<user-persona>\nThe user is a night owl.\n</user-persona>"));
    assert!(append.contains("<memory-tools-guide>"));
    assert_eq!(out.effective_mode, RecallMode::Keyword); // hybrid degraded
    assert_eq!(out.recalled_memories.len(), 1);
    assert_eq!(out.recalled_memories[0].score, 3); // {user, dark, mode}
}

#[test]
fn empty_user_text_still_injects_persona_and_scenes() {
    let db = db();
    write_persona(&db, "Persona body only.");

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "   ",
            session_key: "sess-1",
            isolation: None,
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("persona to inject");

    assert!(out.prepend_context.is_none());
    assert!(out
        .append_system_context
        .expect("append")
        .contains("Persona body only."));
}

#[test]
fn nothing_to_inject_returns_none() {
    let db = db();
    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "anything",
            session_key: "sess-1",
            isolation: None,
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall");
    assert!(out.is_none());
}

#[test]
fn all_three_modes_declared_and_degrade_to_keyword() {
    for mode in [
        RecallMode::Keyword,
        RecallMode::Embedding,
        RecallMode::Hybrid,
    ] {
        let db = db();
        put_l1(&db, &record("m1", "user prefers dark mode"));
        let out = perform_auto_recall(
            &db,
            AutoRecallParams {
                user_text: "dark mode preferences",
                session_key: "sess-1",
                isolation: None,
                config: RecallConfig {
                    mode,
                    ..RecallConfig::default()
                },
            },
            None,
        )
        .expect("recall")
        .expect("hit");
        assert_eq!(out.effective_mode, RecallMode::Keyword);
        assert_eq!(out.recalled_memories.len(), 1);
    }
}

#[test]
fn budget_limits_total_prepended_chars() {
    let db = db();
    for i in 0..5 {
        put_l1(
            &db,
            &record(&format!("m{i}"), &format!("shared topic item{i}")),
        );
    }
    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "shared topic",
            session_key: "sess-1",
            isolation: None,
            config: RecallConfig {
                max_results: 5,
                max_total_recall_chars: Some(80),
                ..RecallConfig::default()
            },
        },
        None,
    )
    .expect("recall")
    .expect("hits");
    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.chars().count() < 200);
    assert!(out.recalled_memories.len() < 5);
}

// ── profile sync ──

#[test]
fn persona_sync_is_idempotent_and_scoped_read_works() {
    let db = db();
    write_persona(&db, "Stable persona body.");
    let iso = ProfileIsolation {
        team_id: "team-a".into(),
        agent_id: "agent-1".into(),
    };

    let first = sync_persona_to_scope(&db, "sess-1", &iso).expect("sync");
    assert!(first.updated);
    assert!(!first.skipped_no_persona);

    // Re-run: unchanged content → no rewrite.
    let second = sync_persona_to_scope(&db, "sess-1", &iso).expect("sync");
    assert!(!second.updated);

    // Scoped read returns the navigation-stripped body.
    let body = read_scoped_persona(&db, &iso).expect("read").expect("body");
    assert_eq!(body, "Stable persona body.");
    assert!(!body.contains("scene-navigation"));

    // No persona → skipped, not an error.
    let none = sync_persona_to_scope(&db, "other-session", &iso).expect("sync");
    assert!(none.skipped_no_persona);
}

#[test]
fn scope_build_parse_roundtrip() {
    let iso = ProfileIsolation {
        team_id: "t".into(),
        agent_id: "a".into(),
    };
    let scope = build_profile_isolation_scope(&iso);
    assert_eq!(parse_profile_isolation_scope(&scope), Some(iso));
}

// ── memory prompt resolver + composer ──

#[derive(Default)]
struct FakeStore {
    setting: Option<MemoryPromptSettingRecord>,
    prompt: Option<MemoryPromptRecord>,
}

impl MemoryPromptStore for FakeStore {
    fn get_setting(
        &self,
        _setting_id: &str,
    ) -> Result<
        Option<MemoryPromptSettingRecord>,
        vanta_memory::core::memory_prompt::MemoryPromptError,
    > {
        Ok(self.setting.clone())
    }

    fn get_prompt(
        &self,
        _prompt_id: &str,
    ) -> Result<Option<MemoryPromptRecord>, vanta_memory::core::memory_prompt::MemoryPromptError>
    {
        Ok(self.prompt.clone())
    }
}

fn agent_setting(layer: MemoryPromptLayer) -> (MemoryPromptSettingRecord, MemoryPromptRecord) {
    (
        MemoryPromptSettingRecord {
            setting_id: "mps:a/t/a/l1".into(),
            target_type: "agent".into(),
            team_id: Some("t".into()),
            agent_id: Some("a".into()),
            layer,
            memory_prompt_id: "mp_1".into(),
            updated_at_ms: 1,
        },
        MemoryPromptRecord {
            memory_prompt_id: "mp_1".into(),
            name: "strategy".into(),
            layer,
            prompt: "focus on rules".into(),
            version: 2,
            status: PromptStatus::Active,
            created_at_ms: 1,
            updated_at_ms: 1,
        },
    )
}

#[test]
fn resolver_finds_active_agent_prompt_and_composer_appends_it() {
    let (setting, prompt) = agent_setting(MemoryPromptLayer::L1);
    let store = FakeStore {
        setting: Some(setting),
        prompt: Some(prompt),
    };
    let resolved = resolve_memory_prompt(
        &store,
        ResolveTarget {
            team_id: Some("t"),
            agent_id: Some("a"),
            layer: MemoryPromptLayer::L1,
        },
    )
    .expect("resolve")
    .expect("resolved");
    assert_eq!(resolved.source, MemoryPromptSource::Agent);

    let composed = compose_memory_system_prompt("SYSTEM", Some(&resolved));
    assert!(composed.starts_with("SYSTEM"));
    assert!(composed.contains("focus on rules"));
    assert!(composed.contains("<SYSTEM_CUSTOM_STRATEGY_GUARD priority=\"highest\">"));
}

#[test]
fn composer_passthrough_without_resolution() {
    assert_eq!(compose_memory_system_prompt("SYSTEM", None), "SYSTEM");
}

// ── MEM-40: recall scope híbrido (D22) ──

/// L1 record with explicit cross-session scope metadata.
fn scoped_record(
    id: &str,
    content: &str,
    session_key: &str,
    team_id: Option<&str>,
    agent_id: Option<&str>,
) -> MemoryRecord {
    MemoryRecord {
        session_key: session_key.into(),
        team_id: team_id.map(Into::into),
        agent_id: agent_id.map(Into::into),
        ..record(id, content)
    }
}

fn recall_with_scope(
    db: &Embedded,
    scope: RecallScope,
    isolation: ProfileIsolation,
) -> Option<vanta_memory::core::hooks::RecallResult> {
    perform_auto_recall(
        db,
        AutoRecallParams {
            user_text: "user prefers dark mode",
            session_key: "sess-1",
            isolation: Some(isolation),
            config: RecallConfig {
                scope,
                ..RecallConfig::default()
            },
        },
        None,
    )
    .expect("recall")
}

#[test]
fn scope_session_replicates_current_behavior() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    // Same agent, different session — NOT visible under Session scope.
    put_l1(
        &db,
        &scoped_record(
            "m2",
            "user prefers dark mode too",
            "sess-2",
            None,
            Some("agent-1"),
        ),
    );

    let out = recall_with_scope(
        &db,
        RecallScope::Session,
        ProfileIsolation {
            team_id: "team-a".into(),
            agent_id: "agent-1".into(),
        },
    )
    .expect("content");

    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.contains("dark mode"));
    assert!(
        !prepend.contains("too"),
        "cross-session record leaked into Session scope"
    );
    assert_eq!(out.recalled_memories.len(), 1);
}

#[test]
fn scope_agent_finds_other_session_of_same_agent() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    put_l1(
        &db,
        &scoped_record(
            "m2",
            "user likes vim editor",
            "sess-2",
            None,
            Some("agent-1"),
        ),
    );

    let out = recall_with_scope(
        &db,
        RecallScope::Agent,
        ProfileIsolation {
            team_id: "team-a".into(),
            agent_id: "agent-1".into(),
        },
    )
    .expect("content");

    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.contains("dark mode"));
    assert!(
        prepend.contains("vim editor"),
        "same-agent cross-session record not recalled"
    );
}

#[test]
fn scope_team_filters_by_team_id_across_agents() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    // Different agent, same team — visible under Team scope only.
    put_l1(
        &db,
        &scoped_record(
            "m2",
            "user wants dark dashboards",
            "sess-3",
            Some("team-a"),
            Some("agent-9"),
        ),
    );

    let out = recall_with_scope(
        &db,
        RecallScope::Team,
        ProfileIsolation {
            team_id: "team-a".into(),
            agent_id: "agent-1".into(),
        },
    )
    .expect("content");

    let prepend = out.prepend_context.expect("prepend");
    assert!(
        prepend.contains("dashboards"),
        "same-team record not recalled under Team scope"
    );

    // Same record is invisible to a DIFFERENT team.
    let other_team = recall_with_scope(
        &db,
        RecallScope::Team,
        ProfileIsolation {
            team_id: "team-b".into(),
            agent_id: "agent-1".into(),
        },
    );
    if let Some(out) = other_team {
        if let Some(prepend) = out.prepend_context {
            assert!(!prepend.contains("dashboards"));
        }
    }
}

#[test]
fn scope_agent_isolates_other_agents_and_legacy_records() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    // Agent B's memory.
    put_l1(
        &db,
        &scoped_record(
            "mb",
            "agent b stores dark mode secrets",
            "sess-b",
            Some("team-a"),
            Some("agent-b"),
        ),
    );
    // Legacy record without metadata in another session.
    put_l1(
        &db,
        &scoped_record("ml", "legacy dark mode note", "sess-l", None, None),
    );

    let out = recall_with_scope(
        &db,
        RecallScope::Agent,
        ProfileIsolation {
            team_id: "team-a".into(),
            agent_id: "agent-a".into(),
        },
    )
    .expect("own-session content");

    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.contains("dark mode")); // own session still visible
    assert!(
        !prepend.contains("secrets"),
        "ISOLATION LEAK: agent A saw agent B's memory"
    );
    assert!(
        !prepend.contains("legacy"),
        "metadata-less record from another session must stay session-only"
    );
}

#[test]
fn search_multi_merges_hits_across_namespaces() {
    use vantadb::sdk::{MemoryInput, MemoryMetadata, MemorySearchRequest};

    let db = db();
    for (ns, key, text) in [
        ("l1/sess-a", "m1", "user prefers dark mode"),
        ("l1/sess-b", "m2", "team uses dark dashboards"),
    ] {
        db.put(MemoryInput {
            namespace: ns.into(),
            key: key.into(),
            payload: text.into(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .expect("put l1 payload");
    }

    let hits = db
        .search_multi(
            &["l1/sess-a", "l1/sess-b"],
            MemorySearchRequest {
                text_query: Some("dark".into()),
                top_k: 10,
                range: None,
                group_by: None,
                mmr: None,
                cursor: None,
                ..MemorySearchRequest::default()
            },
        )
        .expect("search_multi");

    let namespaces: std::collections::HashSet<&str> =
        hits.iter().map(|h| h.record.namespace.as_str()).collect();
    assert!(
        namespaces.contains("l1/sess-a") && namespaces.contains("l1/sess-b"),
        "search_multi did not cover both namespaces: {namespaces:?}"
    );
    for pair in hits.windows(2) {
        assert!(
            pair[0].score >= pair[1].score,
            "hits not sorted by descending score"
        );
    }
}

// ── CODEX-130: synthetic MCP session sees pipeline L1 ──

#[test]
fn mcp_synthetic_session_sees_pipeline_l1_under_default_agent_scope() {
    use vanta_memory::core::abstractions::{DedupAction, DedupDecision, ExtractedMemory};
    use vanta_memory::core::record::write_memory;

    let db = db();
    // Pipeline write path: conversation L1 for thread "42".
    let memory = ExtractedMemory {
        content: "User prefers dark mode".into(),
        memory_type: MemoryType::Episodic,
        priority: 80,
        source_message_ids: vec!["t1_0".into()],
        scene_name: "UI Preferences".into(),
        metadata: serde_json::Value::Null,
    };
    let decision = DedupDecision {
        record_id: String::new(), // pipeline defers the id to the writer
        action: DedupAction::Store,
        target_ids: vec![],
        contradicts: vec![],
        merged_content: None,
        merged_type: None,
        merged_priority: None,
        merged_timestamps: None,
    };
    write_memory(
        &db,
        "42",
        "42",
        &memory,
        &decision,
        1_700_000_000_000,
        0,
        None,
    )
    .expect("pipeline write");

    // EXACT params of vantadb-mcp `memory_recall` (tools.rs): synthetic
    // session "mcp" + default isolation + Hybrid/Agent.
    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "mcp",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig {
                mode: RecallMode::Hybrid,
                scope: RecallScope::Agent,
                max_results: 5,
                min_overlap: 1,
                max_chars_per_memory: None,
                max_total_recall_chars: None,
                core_search: false,
                ..RecallConfig::default()
            },
        },
        None,
    )
    .expect("recall")
    .expect("pipeline L1 must be visible to memory_recall");

    let prepend = out.prepend_context.expect("prepend");
    assert!(prepend.contains("dark mode"), "got: {prepend}");
}

// ── SCH-05: quarantine containment gate (ADR-046 §D5, MGR-13 §5.2) ────────

#[test]
fn quarantined_l1_records_are_never_recalled() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));

    // Same query overlap as m1, quarantined at write time (SCH-05 T1).
    let suspect = record("m2", "user prefers dark mode with leaked-secret");
    {
        use vantadb::sdk::{MemoryInput, MemoryMetadata};
        db.put(MemoryInput {
            namespace: l1_namespace(&suspect.session_key),
            key: suspect.id.clone(),
            payload: serde_json::to_string(&suspect).unwrap(),
            metadata: MemoryMetadata::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            quarantine: true,
            ..Default::default()
        })
        .expect("put quarantined l1 record");
    }

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("the active record must still be recalled");

    let injected = out.prepend_context.as_deref().unwrap_or_default();
    assert!(
        injected.contains("dark mode"),
        "active record must be recalled: {injected}"
    );
    assert!(
        !injected.contains("leaked-secret"),
        "quarantined record must never reach the prompt: {injected}"
    );
    assert!(
        out.recalled_memories
            .iter()
            .all(|m| !m.content.contains("leaked-secret")),
        "quarantined record must not appear in recalled_memories"
    );
}

// ── FIND-277: supersession gate on every recall read path ───────────────
//
// A record carrying a non-blank `superseded_by` pointer was invalidated by a
// newer fact (MEM-60 / MEMG-01 dream consolidation + contradiction marking):
// it is audit lineage, not current memory, and must never reach model
// context — same containment class as quarantine (SCH-05). Write-side and
// audit paths keep reading it through the raw readers.

/// Superseded variant of [`record`]: same session, invalidated by `new_key`.
fn superseded_record(id: &str, content: &str, new_key: &str) -> MemoryRecord {
    MemoryRecord {
        superseded_by: Some(new_key.into()),
        ..record(id, content)
    }
}

#[test]
fn superseded_l1_records_are_never_recalled() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    // Higher keyword overlap than the active record — if the supersession
    // gate were missing it would outrank m1 and reach the prompt.
    put_l1(
        &db,
        &superseded_record("m2", "user prefers dark mode obsolete fact", "m3"),
    );

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("the active record must still be recalled");

    let injected = out.prepend_context.as_deref().unwrap_or_default();
    assert!(
        injected.contains("dark mode"),
        "active record must be recalled: {injected}"
    );
    assert!(
        !injected.contains("obsolete fact"),
        "superseded record must never reach the prompt: {injected}"
    );
    assert!(
        out.recalled_memories.iter().all(|m| m.source_key != "m2"),
        "superseded record must not appear in recalled_memories"
    );
}

#[test]
fn superseded_records_are_hidden_cross_session_under_agent_scope() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    // Same agent, other session — would be visible under Agent scope if it
    // were not superseded (FIND-277 covers `read_scoped_records` too).
    let stale = MemoryRecord {
        superseded_by: Some("m3".into()),
        ..scoped_record(
            "m2",
            "agent one stores superseded vim config",
            "sess-2",
            None,
            Some("agent-1"),
        )
    };
    put_l1(&db, &stale);

    let out = recall_with_scope(
        &db,
        RecallScope::Agent,
        ProfileIsolation {
            team_id: "team-a".into(),
            agent_id: "agent-1".into(),
        },
    )
    .expect("own-session content");

    let injected = out.prepend_context.as_deref().unwrap_or_default();
    assert!(injected.contains("dark mode"));
    assert!(
        !injected.contains("vim config"),
        "superseded cross-session record leaked: {injected}"
    );
}

#[test]
fn superseded_records_are_hidden_on_the_core_search_route() {
    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    put_l1(
        &db,
        &superseded_record("m2", "user prefers dark mode obsolete fact", "m3"),
    );

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            // MEMG-11 opt-in core hybrid path (BM25 + vector + RRF).
            config: RecallConfig {
                core_search: true,
                ..RecallConfig::default()
            },
        },
        None,
    )
    .expect("recall")
    .expect("the active record must still be recalled");

    let injected = out.prepend_context.as_deref().unwrap_or_default();
    assert!(injected.contains("dark mode"));
    assert!(
        !injected.contains("obsolete fact"),
        "superseded record reached the prompt via core_search: {injected}"
    );
}

#[test]
fn blank_superseded_pointer_counts_as_active() {
    let db = db();
    // `Some("")` / whitespace-only is a corrupt pointer, not a supersession
    // (FIND-277 risk register): the record stays recallable.
    let mut blank = record("m1", "user prefers dark mode");
    blank.superseded_by = Some("   ".into());
    put_l1(&db, &blank);

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "what does the user prefer about dark mode?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("record with blank superseded_by is still current");

    assert!(out
        .prepend_context
        .as_deref()
        .unwrap_or_default()
        .contains("dark mode"));
}

#[test]
fn raw_readers_still_return_superseded_for_writer_and_audit() {
    use vanta_memory::core::record::l1_reader::{
        read_active_session_records, read_session_records,
    };

    let db = db();
    put_l1(&db, &record("m1", "user prefers dark mode"));
    put_l1(&db, &superseded_record("m2", "obsolete fact", "m3"));

    // Recall-facing view: only the current record.
    let active = read_active_session_records(&db, "sess-1").expect("active read");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].id, "m1");

    // Raw view (dedup re-reads, decay pass, cascade-forget, audit): the
    // superseded record is still there — never silently deleted.
    let all = read_session_records(&db, "sess-1").expect("raw read");
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|r| r.id == "m2"));
}

/// Seed a governance doc (ADR/convention) in a dedicated namespace — the
/// PI-2 / MGR-23 route lists `adr`/`conventions`/`architecture` via
/// `db.list` and maps records through `sdk_to_memory_record`, so these are
/// raw payloads, not L1 JSON.
fn put_governance_doc(
    db: &Embedded,
    namespace: &str,
    key: &str,
    content: &str,
    metadata: &[(&str, vantadb::sdk::Value)],
) {
    use vantadb::sdk::{MemoryInput, MemoryMetadata};
    let mut meta = MemoryMetadata::new();
    for (k, v) in metadata {
        meta.insert((*k).to_string(), v.clone());
    }
    db.put(MemoryInput {
        namespace: namespace.into(),
        key: key.into(),
        payload: content.into(),
        metadata: meta,
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .expect("put governance doc");
}

#[test]
fn superseded_governance_docs_are_never_recalled() {
    let db = db();

    // Active sibling — the only doc that may reach the prompt.
    put_governance_doc(
        &db,
        "adr",
        "adr-001",
        "[ADR: storage] use fjall as the storage backend",
        &[("category", vantadb::sdk::Value::String("adr".into()))],
    );
    // Engine-level supersession: node `superseded_by` → the ADR route's
    // `db.list(..., exclude_superseded: true)` drops it before it ever
    // enters the candidate pool.
    put_governance_doc(
        &db,
        "adr",
        "adr-000",
        "[ADR: storage] use sled as the storage backend",
        &[("category", vantadb::sdk::Value::String("adr".into()))],
    );
    db.supersede("adr", "adr-000", "adr-001")
        .expect("supersede adr-000");

    // Metadata-level supersession survives `exclude_superseded` (the node
    // itself is not flagged); `sdk_to_memory_record` lifts it into
    // `MemoryRecord.superseded_by` and the `is_active_record` guard inside
    // `search_records` must drop it.
    put_governance_doc(
        &db,
        "conventions",
        "conv-1",
        "[ADR: storage] use rocksdb as the storage backend",
        &[
            ("category", vantadb::sdk::Value::String("convention".into())),
            (
                "superseded_by",
                vantadb::sdk::Value::String("adr-001".into()),
            ),
        ],
    );

    let out = perform_auto_recall(
        &db,
        AutoRecallParams {
            user_text: "which storage backend should the engine use?",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config: RecallConfig::default(),
        },
        None,
    )
    .expect("recall")
    .expect("the active ADR must still be recalled");

    let injected = out.prepend_context.as_deref().unwrap_or_default();
    assert!(
        injected.contains("fjall"),
        "active ADR must be recalled: {injected}"
    );
    assert!(
        !injected.contains("sled"),
        "engine-superseded ADR reached the prompt: {injected}"
    );
    assert!(
        !injected.contains("rocksdb"),
        "metadata-superseded convention reached the prompt: {injected}"
    );
    assert!(
        out.recalled_memories
            .iter()
            .all(|m| m.source_key == "adr-001"),
        "superseded governance doc must not appear in recalled_memories"
    );
}
