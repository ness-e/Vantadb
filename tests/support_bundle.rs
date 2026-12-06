// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-630: `vanta-cli support-bundle` must make a broken install diagnosable
//! **without** handing over the user's data.
//!
//! The assertions are the privacy contract, not decoration:
//!
//! | # | Claim |
//! |---|---|
//! | B1 | the payload text never appears in the bundle |
//! | B2 | a raw namespace/key name never appears — only its SHA-256 prefix |
//! | B3 | the bundle has the engine facts a maintainer needs (counts, version, platform) |
//! | B4 | it is one JSON file: no database file, WAL segment or snapshot is copied |
//! | B5 | a missing/unopenable database still produces a bundle (the case it exists for) |

use std::path::Path;

use vantadb::cli_handlers::cmd_support_bundle;

const SECRET_PAYLOAD: &str = "alice@example.com payment card 4111 1111 1111 1111";
const SECRET_NAMESPACE: &str = "tenant-acme-internal";
const SECRET_KEY: &str = "acme-private-key";

fn open_db(path: &Path) -> vantadb::sdk::Embedded {
    vantadb::sdk::Embedded::open_with_config(vantadb::config::Config {
        storage_path: path.to_string_lossy().into_owned(),
        ..vantadb::config::Config::default()
    })
    .expect("open db")
}

fn seeded() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("db");
    {
        let db = open_db(&db_path);
        db.put(vantadb::sdk::MemoryInput {
            namespace: SECRET_NAMESPACE.into(),
            key: SECRET_KEY.into(),
            payload: SECRET_PAYLOAD.into(),
            ..Default::default()
        })
        .expect("put");
    }
    let out = dir.path().join("bundle.json");
    (dir, out.to_string_lossy().into_owned())
}

#[test]
fn support_bundle_never_leaks_user_data() {
    let (dir, out) = seeded();
    let db_path = dir.path().join("db");

    cmd_support_bundle(&db_path.to_string_lossy(), Some(&out), false).expect("bundle");
    let body = std::fs::read_to_string(&out).expect("written");
    let bundle: serde_json::Value = serde_json::from_str(&body).expect("valid json");

    // B1/B2 — the privacy contract.
    assert!(!body.contains(SECRET_PAYLOAD), "payload leaked:\n{body}");
    assert!(
        !body.contains(SECRET_NAMESPACE),
        "raw namespace leaked:\n{body}"
    );
    assert!(!body.contains(SECRET_KEY), "raw key leaked:\n{body}");

    // B3 — the facts that make it diagnosable.
    assert_eq!(bundle["bundle_format"], 1);
    assert!(bundle["engine"]["version"].is_string());
    assert!(bundle["platform"]["os"].is_string());
    assert!(bundle["database"]["records"].as_u64().unwrap() >= 1);
    let buckets = bundle["database"]["namespaces"]
        .as_array()
        .expect("namespace buckets");
    assert_eq!(buckets.len(), 1);
    let hashed = buckets[0]["sha256"].as_str().expect("hash");
    assert_eq!(
        hashed,
        expected_hash(SECRET_NAMESPACE),
        "the bucket is the SHA-256 prefix of the namespace"
    );

    // B4 — one JSON file. A bundle that copies the database is a data export.
    let files: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "db")
        .collect();
    assert_eq!(
        files,
        vec!["bundle.json".to_string()],
        "extra files: {files:?}"
    );

    // The declaration of what is *not* in the bundle is part of the contract.
    let excluded = bundle["excluded"].as_array().expect("excluded list");
    assert!(excluded.len() >= 4);
}

#[test]
fn support_bundle_survives_a_missing_database() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("nope");
    let out = dir.path().join("bundle.json");

    cmd_support_bundle(
        &missing.to_string_lossy(),
        Some(&out.to_string_lossy()),
        false,
    )
    .expect("a missing db must still produce a bundle");

    let bundle: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(bundle["database"]["path_present"], false);
    assert_eq!(bundle["database"]["opened"], false);
    assert!(bundle["database"]["open_error"].is_string());
}

/// SHA-256 hex, first 16 chars — the same derivation the handler uses.
fn expected_hash(namespace: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(namespace.as_bytes());
    format!("{digest:x}")[..16].to_string()
}

/// The `open_error` string is the only value in the bundle that comes from
/// outside, and it names the database path. Pointing `--db` at a *file* opens
/// nothing yet still produces an error carrying that path, which is exactly the
/// path the redaction has to remove.
#[test]
fn support_bundle_redacts_the_path_in_open_errors() {
    let dir = tempfile::tempdir().expect("tempdir");
    let not_a_db = dir.path().join("db");
    std::fs::write(&not_a_db, b"not a database").expect("write");
    let out = dir.path().join("bundle.json");

    cmd_support_bundle(
        &not_a_db.to_string_lossy(),
        Some(&out.to_string_lossy()),
        false,
    )
    .expect("bundle");

    let body = std::fs::read_to_string(&out).expect("written");
    let bundle: serde_json::Value = serde_json::from_str(&body).expect("valid json");
    assert_eq!(bundle["database"]["opened"], false);
    let error = bundle["database"]["open_error"]
        .as_str()
        .expect("open_error");
    assert!(
        error.contains("<db-path>"),
        "the error must name the placeholder: {error}"
    );
    let user_dir = dir.path().to_string_lossy();
    assert!(
        !body.contains(user_dir.as_ref()),
        "the absolute path leaked into the bundle:\n{body}"
    );
}
