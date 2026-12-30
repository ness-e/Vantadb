// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! `$or` filter group (`FilterAny`, FIND-180) over the real `Embedded` surface.
//!
//! Contract:
//!  - `list_with_filter_any` returns the union of the branches, each record
//!    once (a record matching 2 branches is not duplicated).
//!  - `count_with_filter_any` counts the union (never double-counts).
//!  - `delete_by_filter_with_any` deletes the union.
//!  - AND↔OR parity: `Any([A])` ≡ the flat `A`, and `Any([A, B])` ≡ the union
//!    of the flat lists.
//!  - The flat filter and the `$or` group are ANDed.
//!  - The branch cap (64) and empty groups are `Error::Validation`.

use vantadb::config::Config;
use vantadb::{
    Embedded, Error, FilterAny, FilterOp, MemoryFilter, MemoryFilterItem, MemoryInput,
    MemoryListOptions, MemoryMetadata, Value, MAX_FILTER_ANY_BRANCHES,
};

const NS: &str = "filter-or-ns";

fn open_in_memory_db() -> (tempfile::TempDir, Embedded) {
    let dir = tempfile::tempdir().expect("tempdir");
    let config = Config {
        storage_path: dir.path().to_string_lossy().into_owned(),
        ..Default::default()
    };
    let db = Embedded::open_with_config(config).expect("open in-memory db");
    (dir, db)
}

/// r1 kind=note lang=en · r2 kind=task lang=en · r3 kind=message lang=es · r4 kind=note lang=es
fn seed(db: &Embedded) {
    for (key, kind, lang) in [
        ("r1", "note", "en"),
        ("r2", "task", "en"),
        ("r3", "message", "es"),
        ("r4", "note", "es"),
    ] {
        let mut metadata = MemoryMetadata::new();
        metadata.insert("kind".into(), Value::String(kind.into()));
        metadata.insert("lang".into(), Value::String(lang.into()));
        db.put(MemoryInput {
            namespace: NS.into(),
            key: key.into(),
            payload: format!("payload {key}"),
            metadata,
            ..Default::default()
        })
        .expect("put");
    }
}

fn eq(field: &str, value: &str) -> MemoryFilter {
    vec![MemoryFilterItem {
        field: field.into(),
        op: FilterOp::Eq,
        value: Value::String(value.into()),
    }]
}

fn list_keys(
    db: &Embedded,
    filter_ops: Option<MemoryFilter>,
    filter_any: Option<FilterAny>,
) -> Vec<String> {
    let mut keys = Vec::new();
    let mut cursor = None;
    loop {
        let page = db
            .list_with_filter_any(
                NS,
                MemoryListOptions {
                    filter_ops: filter_ops.clone(),
                    limit: 100,
                    cursor,
                    ..Default::default()
                },
                filter_any.clone(),
            )
            .expect("list_with_filter_any");
        keys.extend(page.records.iter().map(|r| r.key.clone()));
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    keys.sort();
    keys
}

#[test]
fn list_or_returns_the_union_without_duplicates() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    // r1 matches both branches (kind=note AND lang=en) but appears once.
    let any = FilterAny::Any(vec![eq("kind", "note"), eq("lang", "en")]);
    assert_eq!(list_keys(&db, None, Some(any)), ["r1", "r2", "r4"]);
}

#[test]
fn count_or_counts_each_record_once() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    let any = FilterAny::Any(vec![eq("kind", "note"), eq("lang", "en")]);
    // r1 is in both branches: the union is 3, not 4.
    assert_eq!(
        db.count_with_filter_any(NS, None, Some(any.clone()))
            .expect("count_with_filter_any"),
        3
    );
    // Same number with the default page size (1 page).
    assert_eq!(
        db.count_with_filter_any(NS, Some(eq("kind", "note")), Some(any))
            .expect("count flat AND or"),
        2, // kind=note ∩ (note ∪ en) = {r1, r4}
    );
}

#[test]
fn and_or_parity_with_the_flat_filter() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    let a = eq("kind", "note");
    let b = eq("lang", "en");

    // Any([A]) ≡ A
    assert_eq!(
        list_keys(&db, None, Some(FilterAny::Any(vec![a.clone()]))),
        list_keys(&db, Some(a.clone()), None),
    );
    // Any([A, B]) ≡ union of the flat lists
    let mut union = list_keys(&db, Some(a.clone()), None);
    union.extend(list_keys(&db, Some(b.clone()), None));
    union.sort();
    union.dedup();
    assert_eq!(
        list_keys(&db, None, Some(FilterAny::Any(vec![a, b]))),
        union
    );
}

#[test]
fn flat_filter_and_or_group_are_anded() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    let any = FilterAny::Any(vec![eq("kind", "note"), eq("kind", "message")]);
    assert_eq!(
        list_keys(&db, Some(eq("lang", "en")), Some(any)),
        ["r1"],
        "flat lang=en AND (kind=note OR kind=message) = r1 only"
    );
}

#[test]
fn delete_by_any_removes_the_union() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    let deleted = db
        .delete_by_filter_with_any(
            NS,
            Vec::new(), // no flat filter: the $or group alone is a valid filter
            Some(FilterAny::Any(vec![eq("kind", "note"), eq("lang", "en")])),
        )
        .expect("delete_by_filter_with_any");
    assert_eq!(deleted, 3, "r1, r2 and r4 are deleted exactly once");
    assert_eq!(list_keys(&db, None, None), ["r3"]);
}

#[test]
fn delete_by_filter_without_any_still_rejects_an_empty_filter() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);
    let err = db
        .delete_by_filter_with_any(NS, Vec::new(), None)
        .expect_err("empty filter must be rejected");
    assert!(matches!(err, Error::InvalidInput(_)), "got {err:?}");
}

#[test]
fn oversized_or_group_is_a_validation_error() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    let branch = eq("kind", "note");
    let oversized = FilterAny::Any(vec![branch; MAX_FILTER_ANY_BRANCHES + 1]);
    let err = db
        .list_with_filter_any(
            NS,
            MemoryListOptions {
                limit: 10,
                ..Default::default()
            },
            Some(oversized),
        )
        .expect_err("65 branches must be rejected");
    assert!(
        matches!(err, Error::Validation { ref field, .. } if field == "filter_any"),
        "got {err:?}"
    );
}

#[test]
fn empty_or_group_and_empty_branch_are_validation_errors() {
    let (_dir, db) = open_in_memory_db();
    seed(&db);

    for bad in [FilterAny::Any(vec![]), FilterAny::Any(vec![vec![]])] {
        let err = db
            .list_with_filter_any(
                NS,
                MemoryListOptions {
                    limit: 10,
                    ..Default::default()
                },
                Some(bad),
            )
            .expect_err("empty group/branch must be rejected");
        assert!(
            matches!(err, Error::Validation { ref field, .. } if field == "filter_any"),
            "got {err:?}"
        );
    }
}

/// Review H1 (FIND-180): a selective `$or` must not stop at the first scan
/// window that post-filters to fewer than `limit` records. With 1100 records,
/// one of them necessarily sits beyond the first 1000-candidate window;
/// counting and deleting by that record's unique `kind` must still find it.
#[test]
fn selective_or_is_complete_beyond_one_scan_window() {
    let (_dir, db) = open_in_memory_db();
    const TOTAL: usize = 1100;
    let pairs: Vec<(String, String)> = (0..TOTAL)
        .map(|i| (format!("k{i}"), format!("r{i:04}")))
        .collect();
    for (kind, key) in &pairs {
        let mut metadata = MemoryMetadata::new();
        metadata.insert("kind".into(), Value::String(kind.clone()));
        db.put(MemoryInput {
            namespace: NS.into(),
            key: key.clone(),
            payload: format!("payload {key}"),
            metadata,
            ..Default::default()
        })
        .expect("put");
    }

    let first_window: std::collections::HashSet<String> = db
        .list(
            NS,
            MemoryListOptions {
                limit: 1000,
                ..Default::default()
            },
        )
        .expect("list first window")
        .records
        .into_iter()
        .map(|r| r.key)
        .collect();
    let (target_kind, target_key) = pairs
        .iter()
        .find(|(_, key)| !first_window.contains(key))
        .expect("with 1100 records one lies outside the first 1000 window");

    let any = FilterAny::Any(vec![eq("kind", target_kind)]);
    assert_eq!(
        db.count_with_filter_any(NS, None, Some(any.clone()))
            .expect("count_with_filter_any"),
        1,
        "branch matches exactly one record ({target_key}), even beyond the first scan window"
    );
    assert_eq!(
        db.delete_by_filter_with_any(NS, Vec::new(), Some(any))
            .expect("delete_by_filter_with_any"),
        1,
        "delete must reach the same record"
    );
}
