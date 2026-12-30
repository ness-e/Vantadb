#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Smoke tests for the public `SkillStore` surface (FIND-403).
//!
//! In-memory engine only (pattern: `src/skills/tests.rs:12-19` and
//! `vantadb-mcp/tests/skills_tests.rs:29-34`): the deep multi-version suite
//! already lives inline; this proves the store is usable from another crate.

use std::collections::BTreeMap;

use vantadb::config::Config;
use vantadb::error::Error;
use vantadb::sdk::{SkillCreateInput, SkillListOptions, SkillUpdateInput};
use vantadb::skills::SkillStore;
use vantadb::storage::{BackendKind, StorageEngine};

fn in_memory_engine() -> StorageEngine {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        read_only: false,
        ..Config::default()
    };
    StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory engine")
}

fn create_input(name: &str, content: &str) -> SkillCreateInput {
    SkillCreateInput {
        name: name.into(),
        description: format!("desc {name}"),
        content: content.into(),
        owner_agent: "agent-1".into(),
        metadata: BTreeMap::new(),
        ttl_secs: None,
    }
}

#[test]
fn create_get_head_and_list_roundtrip() {
    let engine = in_memory_engine();
    let store = SkillStore::new(&engine);

    let created = store
        .create(create_input("greeter", "return 'hello'"))
        .expect("create");
    assert!(!created.idempotent);
    assert_eq!(created.record.version, 1);
    assert!(created.record.is_head);
    assert!(created.record.skill_id.starts_with("skl-"));
    assert!(!created.record.content_hash.is_empty());

    let head = store
        .get_head(&created.record.skill_id)
        .expect("get head")
        .expect("head exists");
    assert_eq!(head, created.record);

    let page = store.list(SkillListOptions::default()).expect("list");
    assert_eq!(page.total, 1);
    assert_eq!(page.items, vec![created.record.clone()]);

    // Owner / prefix filters and the pagination window.
    assert_eq!(
        store
            .list(SkillListOptions {
                owner_agent: Some("agent-1".into()),
                ..SkillListOptions::default()
            })
            .expect("list by owner")
            .total,
        1
    );
    assert_eq!(
        store
            .list(SkillListOptions {
                owner_agent: Some("other".into()),
                ..SkillListOptions::default()
            })
            .expect("list by other owner")
            .total,
        0
    );
    assert_eq!(
        store
            .list(SkillListOptions {
                name_prefix: Some("gree".into()),
                ..SkillListOptions::default()
            })
            .expect("list by prefix")
            .total,
        1
    );
    assert_eq!(
        store
            .list(SkillListOptions {
                name_prefix: Some("zzz".into()),
                ..SkillListOptions::default()
            })
            .expect("list by missing prefix")
            .total,
        0
    );
    let paged = store
        .list(SkillListOptions {
            limit: 1,
            offset: 1,
            ..SkillListOptions::default()
        })
        .expect("offset past the end");
    assert_eq!(paged.total, 1, "total is pre-pagination");
    assert!(paged.items.is_empty());
}

#[test]
fn create_is_idempotent_for_the_same_content() {
    let engine = in_memory_engine();
    let store = SkillStore::new(&engine);

    let first = store.create(create_input("same", "body")).expect("create");
    let second = store
        .create(create_input("same", "body"))
        .expect("create again");
    assert!(second.idempotent);
    assert_eq!(second.record.skill_id, first.record.skill_id);
    assert_eq!(second.record.version, 1);
}

#[test]
fn create_same_owner_name_with_different_content_conflicts() {
    let engine = in_memory_engine();
    let store = SkillStore::new(&engine);
    store.create(create_input("dup", "v1")).expect("create");

    let err = store
        .create(create_input("dup", "v2"))
        .expect_err("must conflict");
    assert!(
        matches!(err, Error::ExecutionConflict { .. }),
        "unique (owner, name) index, got: {err}"
    );
}

#[test]
fn update_appends_a_version_and_demotes_the_previous_head() {
    let engine = in_memory_engine();
    let store = SkillStore::new(&engine);
    let created = store
        .create(create_input("versioned", "v1"))
        .expect("create");
    let skill_id = created.record.skill_id.clone();

    let updated = store
        .update(
            &skill_id,
            1,
            SkillUpdateInput {
                description: "d2".into(),
                content: "v2".into(),
                metadata: None,
            },
        )
        .expect("update");
    assert!(!updated.idempotent);
    assert_eq!(updated.record.version, 2);
    assert_eq!(updated.record.skill_id, skill_id);
    assert_eq!(store.get_head(&skill_id).expect("head").unwrap().version, 2);

    let v1 = store
        .get_version(&skill_id, 1)
        .expect("v1")
        .expect("exists");
    assert!(!v1.is_head, "the old head is demoted");
    assert_eq!(
        store.list(SkillListOptions::default()).expect("list").total,
        1
    );

    let versions = store.list_versions(&skill_id, 10, 0).expect("versions");
    assert_eq!(versions.total, 2);
    assert_eq!(versions.items.first().unwrap().version, 2, "newest first");
}

#[test]
fn update_with_a_stale_expected_version_is_rejected() {
    let engine = in_memory_engine();
    let store = SkillStore::new(&engine);
    let created = store.create(create_input("locked", "v1")).expect("create");

    let err = store
        .update(
            &created.record.skill_id,
            0,
            SkillUpdateInput {
                description: "d".into(),
                content: "v2".into(),
                metadata: None,
            },
        )
        .expect_err("stale version must fail the optimistic lock");
    assert!(matches!(err, Error::ExecutionConflict { .. }), "got: {err}");
    // Nothing was written: the head is still v1 with the old content.
    let head = store
        .get_head(&created.record.skill_id)
        .expect("head")
        .unwrap();
    assert_eq!((head.version, head.content.as_str()), (1, "v1"));
}
