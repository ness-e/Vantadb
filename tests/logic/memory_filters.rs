// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! FIND-1133 — equivalence between the IQL memory-record view filters and the
//! SDK search/list request fields.
//!
//! The SDK is the reference: every assertion compares the IQL spelling against
//! `db.list(...)` on the SAME fixture (the list path applies the four filters at
//! `src/sdk/api/namespaces.rs:203-234`, the search path at
//! `src/sdk/search/page.rs:443-489`). Reference dates come from the records
//! themselves (no sleeps, no `now()` in assertions), the same technique
//! `tests/time_travel.rs` uses.

use tempfile::tempdir;
use vantadb::{
    Embedded, ForgetMode, ForgetTarget, MemoryInput, MemoryListOptions, QueryResult, ValidWindow,
};

const NS: &str = "mf";

fn open_db() -> (tempfile::TempDir, Embedded) {
    let dir = tempdir().expect("tempdir");
    let db = Embedded::open(dir.path()).expect("open db");
    (dir, db)
}

/// SDK reference: the key set `db.list` returns for `options`, sorted.
fn sdk_keys(db: &Embedded, options: MemoryListOptions) -> Vec<String> {
    let mut keys: Vec<String> = db
        .list(NS, options)
        .expect("list")
        .records
        .into_iter()
        .map(|record| record.key)
        .collect();
    keys.sort();
    keys
}

/// IQL side: the `__vanta_key` set of a read statement, sorted.
fn iql_keys(db: &Embedded, iql: &str) -> Vec<String> {
    let mut keys: Vec<String> = match db.query(iql).expect("query") {
        QueryResult::Read(rows) => rows
            .into_iter()
            .filter_map(|row| match row.fields.get("__vanta_key") {
                Some(vantadb::Value::String(key)) => Some(key.clone()),
                _ => None,
            })
            .collect(),
        other => panic!("expected Read, got {other:?}"),
    };
    keys.sort();
    keys
}

/// `old` valid from 1000, superseded by `new`; returns
/// (`invalid_at` of old, `valid_at` of new) as stored. `new` was created before
/// `old` was superseded, so `new_valid_at <= old_invalid_at` (equal when the
/// clock lands on the same millisecond).
fn seeded_pair(db: &Embedded) -> (u64, u64) {
    db.put(MemoryInput {
        valid_at_ms: Some(1000),
        ..MemoryInput::new(NS, "old", "temporal old")
    })
    .expect("put old");
    db.put(MemoryInput::new(NS, "new", "temporal new"))
        .expect("put new");
    db.supersede(NS, "old", "new").expect("supersede");
    let old = db.get(NS, "old").expect("get old").expect("old present");
    let new = db.get(NS, "new").expect("get new").expect("new present");
    let end = old.invalid_at_ms.expect("supersede sets invalid_at");
    (end, new.valid_at_ms)
}

// ─── valid_window: overlap, not a point-in-time probe ────────────────────

#[test]
fn valid_window_overlap_matches_the_sdk() {
    let (_dir, db) = open_db();
    let (end, new_start) = seeded_pair(&db);
    assert!(new_start <= end, "new is created before old is superseded");

    // A window that ends inside `old`'s validity: only `old` overlaps.
    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            valid_window: Some(ValidWindow {
                from_ms: 1000,
                to_ms: 1500,
            }),
            ..Default::default()
        },
    );
    let iql = iql_keys(&db, "FROM mf VALID FROM 1000 TO 1500");
    assert_eq!(iql, sdk, "IQL window must match the SDK window");
    assert_eq!(sdk, vec!["old".to_string()]);

    // A window that ends where `new` starts: `old` still overlaps, `new` does
    // not (half-open: valid_at == from is not inside).
    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            valid_window: Some(ValidWindow {
                from_ms: 1000,
                to_ms: new_start,
            }),
            ..Default::default()
        },
    );
    let iql = iql_keys(&db, &format!("FROM mf VALID FROM 1000 TO {new_start}"));
    assert_eq!(iql, sdk);
    assert_eq!(sdk, vec!["old".to_string()]);

    // A window starting after `old` ended: only `new` overlaps.
    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            valid_window: Some(ValidWindow {
                from_ms: end + 1,
                to_ms: end + 2,
            }),
            ..Default::default()
        },
    );
    let iql = iql_keys(
        &db,
        &format!("FROM mf VALID FROM {} TO {}", end + 1, end + 2),
    );
    assert_eq!(iql, sdk);
    assert_eq!(sdk, vec!["new".to_string()]);
}

#[test]
fn valid_window_is_not_two_as_of_probes() {
    let (_dir, db) = open_db();
    let (end, _new_start) = seeded_pair(&db);

    // `old` is valid on [1000, end): strictly between the probes 999 and `end`.
    assert!(!iql_keys(&db, "FROM mf AS OF 999").contains(&"old".to_string()));
    assert!(!iql_keys(&db, &format!("FROM mf AS OF {end}")).contains(&"old".to_string()));
    // The window catches it: this is the difference the two probes cannot see.
    assert!(iql_keys(&db, &format!("FROM mf VALID FROM 999 TO {end}")).contains(&"old".to_string()));

    // Same on the SDK reference: both probes miss it, the window catches it.
    assert!(!sdk_keys(
        &db,
        MemoryListOptions {
            as_of_ms: Some(999),
            ..Default::default()
        }
    )
    .contains(&"old".to_string()));
    assert!(sdk_keys(
        &db,
        MemoryListOptions {
            valid_window: Some(ValidWindow {
                from_ms: 999,
                to_ms: end
            }),
            ..Default::default()
        }
    )
    .contains(&"old".to_string()));
}

// ─── min_confidence: per-request floor, not the fixed 0.4 ────────────────

#[test]
fn min_confidence_matches_the_sdk() {
    let (_dir, db) = open_db();
    db.put(MemoryInput {
        confidence: Some(0.9),
        ..MemoryInput::new(NS, "hi", "confident")
    })
    .expect("put hi");
    db.put(MemoryInput {
        confidence: Some(0.2),
        ..MemoryInput::new(NS, "lo", "unsure")
    })
    .expect("put lo");

    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            min_confidence: Some(0.5),
            ..Default::default()
        },
    );
    let iql = iql_keys(&db, "FROM mf MIN CONFIDENCE 0.5");
    assert_eq!(iql, sdk);
    assert_eq!(sdk, vec!["hi".to_string()]);

    // No floor: both, on both surfaces.
    assert_eq!(iql_keys(&db, "FROM mf").len(), 2);
    assert_eq!(sdk_keys(&db, MemoryListOptions::default()).len(), 2);
}

// ─── include_quarantined: the SDK default is the INVERTED name ───────────

#[test]
fn quarantine_view_matches_the_sdk_both_polarities() {
    let (_dir, db) = open_db();
    db.put(MemoryInput::new(NS, "plain", "normal"))
        .expect("put");
    db.put(MemoryInput {
        quarantine: true,
        ..MemoryInput::new(NS, "held", "quarantined")
    })
    .expect("put quarantined");

    // SDK default (`include_quarantined: false`) = EXCLUDE.
    let sdk_default = sdk_keys(&db, MemoryListOptions::default());
    assert_eq!(sdk_default, vec!["plain".to_string()]);
    assert_eq!(iql_keys(&db, "FROM mf HIDE QUARANTINED"), sdk_default);
    // IQL default (no clause) is no filter: the quarantined record is shown.
    assert_eq!(iql_keys(&db, "FROM mf").len(), 2);

    // SDK opt-in (`true`) = INCLUDE: both.
    let sdk_all = sdk_keys(
        &db,
        MemoryListOptions {
            include_quarantined: true,
            ..Default::default()
        },
    );
    assert_eq!(sdk_all.len(), 2);
    assert_eq!(iql_keys(&db, "FROM mf KEEP QUARANTINED"), sdk_all);
}

// ─── exclude_superseded: default keeps, opt-in hides ─────────────────────

#[test]
fn supersession_view_matches_the_sdk_both_polarities() {
    let (_dir, db) = open_db();
    seeded_pair(&db);

    // SDK default (`exclude_superseded: false`) = KEEP everything.
    let sdk_default = sdk_keys(&db, MemoryListOptions::default());
    assert_eq!(sdk_default.len(), 2);
    assert_eq!(iql_keys(&db, "FROM mf KEEP SUPERSEDED"), sdk_default);

    // SDK opt-in (`true`) = drop the superseded record.
    let sdk_hidden = sdk_keys(
        &db,
        MemoryListOptions {
            exclude_superseded: true,
            ..Default::default()
        },
    );
    assert_eq!(sdk_hidden, vec!["new".to_string()]);
    assert_eq!(iql_keys(&db, "FROM mf HIDE SUPERSEDED"), sdk_hidden);
}

/// The `invalid_at <= now` arm of `HIDE SUPERSEDED` is independent of the
/// supersession link: a soft-forgotten record has a closed window and **no**
/// `superseded_by`. A regression that kept only the link check would pass every
/// other fixture (there the dropped record carries both).
#[test]
fn supersession_view_drops_ended_windows_without_a_supersession_link() {
    let (_dir, db) = open_db();
    db.put(MemoryInput {
        valid_at_ms: Some(1000),
        ..MemoryInput::new(NS, "ended", "ended window")
    })
    .expect("put ended");
    db.put(MemoryInput::new(NS, "live", "still valid"))
        .expect("put live");
    db.forget(NS, ForgetTarget::Key("ended".to_string()), ForgetMode::Soft)
        .expect("soft forget");

    let ended = db.get(NS, "ended").expect("get ended").expect("present");
    assert!(
        ended.invalid_at_ms.is_some(),
        "soft forget closes the window"
    );
    assert!(
        ended.superseded_by.is_none(),
        "and sets no supersession link"
    );

    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            exclude_superseded: true,
            ..Default::default()
        },
    );
    assert_eq!(sdk, vec!["live".to_string()]);
    assert_eq!(iql_keys(&db, "FROM mf HIDE SUPERSEDED"), sdk);
    // `KEEP` is the SDK default: the ended window stays visible.
    assert_eq!(iql_keys(&db, "FROM mf KEEP SUPERSEDED").len(), 2);
}

// ─── The four compose, on both spellings ─────────────────────────────────

#[test]
fn all_filters_compose_like_the_sdk() {
    let (_dir, db) = open_db();
    let _ = seeded_pair(&db);
    db.put(MemoryInput {
        confidence: Some(0.9),
        valid_at_ms: Some(1200),
        ..MemoryInput::new(NS, "mid", "middle")
    })
    .expect("put mid");
    db.put(MemoryInput {
        quarantine: true,
        ..MemoryInput::new(NS, "held", "quarantined")
    })
    .expect("put held");

    let sdk = sdk_keys(
        &db,
        MemoryListOptions {
            valid_window: Some(ValidWindow {
                from_ms: 1000,
                to_ms: 1500,
            }),
            min_confidence: Some(0.5),
            include_quarantined: false,
            exclude_superseded: true,
            ..Default::default()
        },
    );
    let iql = iql_keys(
        &db,
        "FROM mf VALID FROM 1000 TO 1500 MIN CONFIDENCE 0.5 HIDE QUARANTINED HIDE SUPERSEDED",
    );
    assert_eq!(iql, sdk);
    assert_eq!(sdk, vec!["mid".to_string()]);

    // SELECT spelling shares the same post-plan pipeline.
    let select = iql_keys(
        &db,
        "SELECT * FROM mf VALID FROM 1000 TO 1500 MIN CONFIDENCE 0.5 HIDE QUARANTINED HIDE SUPERSEDED",
    );
    assert_eq!(select, sdk);
}
