//! FIND-1090: SCIP import contracts, exercised through the crate's public
//! interface.
//!
//! The fixture is a REAL protobuf `Index` (scip.proto) built with the official
//! `scip` types and serialized to `index.scip` in a `TempDir`: there is no
//! opaque binary blob in the repo and every occurrence is readable here.
//!
//! Acceptance covered:
//! - a reference occurrence creates/upgrades ONE `references` edge at weight
//!   1.0 with `scip` evidence (and never duplicates on re-import);
//! - without a SCIP file nothing is written;
//! - an occurrence that cannot be mapped on both sides creates no edge.

use std::path::Path;

use protobuf::Message;
use scip::types::{Document, Index, Occurrence, SingleLineRange, SymbolRole};
use vantadb::config::Config;
use vantadb::sdk::{EdgeEvidenceStatus, Embedded};
use vantadb_code::{import_scip, index_repo, IndexError, ScipImportReport};

/// Moniker of the `callee` definition in `a.rs`.
const CALLEE_SYMBOL: &str = "rust cargo test 0.1 a/callee().";
/// Moniker the call in `b.rs` references.
const CALLEE_REFERENCE: &str = "rust cargo test 0.1 a/callee().";
/// Moniker of a symbol that is never defined by the fixture.
const GHOST_SYMBOL: &str = "rust cargo test 0.1 a/ghost().";

const NS: &str = "scip_import_ns";

fn open_in_memory() -> Embedded {
    Embedded::open_with_config(Config::in_memory()).expect("open db")
}

/// One occurrence over a 1-line range, using the typed (non-deprecated) form.
fn occurrence(symbol: &str, line: i32, roles: i32) -> Occurrence {
    let mut occurrence = Occurrence {
        symbol: symbol.to_string(),
        symbol_roles: roles,
        ..Default::default()
    };
    occurrence.set_single_line_range(SingleLineRange {
        line,
        start_character: 2,
        end_character: 6,
        ..Default::default()
    });
    occurrence
}

fn definition(symbol: &str, line: i32) -> Occurrence {
    occurrence(symbol, line, SymbolRole::Definition as i32)
}

fn reference(symbol: &str, line: i32) -> Occurrence {
    occurrence(symbol, line, SymbolRole::ReadAccess as i32)
}

fn write_index(path: &Path, index: &Index) {
    let bytes = index.write_to_bytes().expect("serialize the SCIP index");
    std::fs::write(path, bytes).expect("write index.scip");
}

/// Index a two-file tree: `a.rs` defines `callee` (1-based line 1), `b.rs`
/// calls it (1-based line 2).
fn index_fixture(root: &Path) -> Embedded {
    std::fs::write(root.join("a.rs"), "pub fn callee() {}\n").expect("write a.rs");
    std::fs::write(root.join("b.rs"), "pub fn caller() {\n    callee();\n}\n").expect("write b.rs");
    let embedded = open_in_memory();
    index_repo(&embedded, NS, root, 100).expect("index the fixture tree");
    embedded
}

/// Minimal real index: one definition in `a.rs`, one reference in `b.rs`.
fn minimal_index() -> Index {
    Index {
        documents: vec![
            Document {
                relative_path: "a.rs".into(),
                occurrences: vec![definition(CALLEE_SYMBOL, 0)],
                ..Default::default()
            },
            Document {
                relative_path: "b.rs".into(),
                occurrences: vec![reference(CALLEE_REFERENCE, 1)],
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// Weights of the forward `references` edges `source -> target`.
fn reference_weights(embedded: &Embedded, source: u128, target: u128) -> Vec<f32> {
    let node = embedded
        .get_node(source)
        .expect("get node")
        .expect("source node exists");
    let mut weights: Vec<f32> = node
        .edges
        .iter()
        .filter(|edge| !edge.reverse && edge.label == "references" && edge.target == target)
        .map(|edge| edge.weight)
        .collect();
    weights.sort_by(f32::total_cmp);
    weights
}

/// `(key, version)` of every record of the namespace: a rewrite bumps the
/// version, so an identical snapshot proves nothing was written.
fn namespace_snapshot(embedded: &Embedded, namespace: &str) -> Vec<(String, u64)> {
    let mut snapshot: Vec<(String, u64)> = embedded
        .list(
            namespace,
            vantadb::sdk::MemoryListOptions {
                limit: 100_000,
                include_quarantined: true,
                ..Default::default()
            },
        )
        .expect("list")
        .records
        .iter()
        .map(|record| (record.key.clone(), record.version))
        .collect();
    snapshot.sort();
    snapshot
}

#[test]
fn scip_import_upgrades_a_reference_to_full_confidence() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    let embedded = index_fixture(root);

    let callee = embedded
        .get(NS, "sym:a.rs#fn:callee")
        .expect("get callee")
        .expect("callee record");
    let caller = embedded
        .get(NS, "sym:b.rs#fn:caller")
        .expect("get caller")
        .expect("caller record");
    // The heuristic pass already created the 0.5 `references` edge (the
    // caller's text mentions `callee`): SCIP must upgrade THAT edge.
    assert_eq!(
        reference_weights(&embedded, caller.node_id, callee.node_id),
        vec![0.5],
        "the heuristic reference exists before the import"
    );

    let scip_path = root.join("index.scip");
    write_index(&scip_path, &minimal_index());

    let report = import_scip(&embedded, NS, Some(scip_path.as_path())).expect("import");
    assert_eq!(report.edges, 1, "{report:?}");
    assert_eq!(
        reference_weights(&embedded, caller.node_id, callee.node_id),
        vec![1.0],
        "ONE edge, upgraded to compiler-grade confidence (never duplicated)"
    );

    let evidence = embedded
        .get_edge_evidence(caller.node_id, callee.node_id, "references")
        .expect("get evidence")
        .expect("the SCIP edge declares its evidence");
    assert_eq!(evidence.evidence.strategy.as_deref(), Some("scip"));
    assert_eq!(evidence.evidence.confidence, Some(1.0));
    assert_eq!(evidence.status, EdgeEvidenceStatus::Attached);

    // Idempotent: a second import has nothing to upgrade and never duplicates.
    let again = import_scip(&embedded, NS, Some(scip_path.as_path())).expect("re-import");
    assert_eq!(again.edges, 0, "nothing to upgrade: {again:?}");
    assert_eq!(
        reference_weights(&embedded, caller.node_id, callee.node_id),
        vec![1.0]
    );
}

#[test]
fn scip_import_without_a_file_changes_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    let embedded = index_fixture(root);
    let before = namespace_snapshot(&embedded, NS);

    let no_path = import_scip(&embedded, NS, None).expect("no path is a no-op");
    assert_eq!(no_path, ScipImportReport::default());

    let missing = root.join("absent.scip");
    let missing_report =
        import_scip(&embedded, NS, Some(missing.as_path())).expect("no file is a no-op");
    assert_eq!(missing_report, ScipImportReport::default());

    assert_eq!(
        namespace_snapshot(&embedded, NS),
        before,
        "no record may be rewritten when there is no SCIP index"
    );
}

#[test]
fn scip_import_reports_a_corrupt_index() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    let embedded = index_fixture(root);
    let scip_path = root.join("index.scip");
    std::fs::write(&scip_path, b"this is not a SCIP index").expect("write garbage");

    match import_scip(&embedded, NS, Some(scip_path.as_path())) {
        Err(IndexError::Path(message)) => {
            assert!(
                message.contains("not a SCIP index"),
                "the error must name the problem: {message}"
            );
        }
        other => panic!("a corrupt index must be reported, got {other:?}"),
    }
}

#[test]
fn scip_import_never_guesses_an_unmatched_occurrence() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    let embedded = index_fixture(root);
    let callee = embedded
        .get(NS, "sym:a.rs#fn:callee")
        .expect("get callee")
        .expect("callee record");
    let callee_edges_before = embedded
        .get_node(callee.node_id)
        .expect("get node")
        .expect("node")
        .edges
        .len();

    // (a) the moniker has no definition occurrence anywhere;
    // (b) the document is not part of the indexed tree;
    // (c) the occurrence falls outside every indexed symbol span.
    let index = Index {
        documents: vec![
            Document {
                relative_path: "a.rs".into(),
                occurrences: vec![reference(GHOST_SYMBOL, 0)],
                ..Default::default()
            },
            Document {
                relative_path: "not_indexed.rs".into(),
                occurrences: vec![reference(CALLEE_REFERENCE, 0)],
                ..Default::default()
            },
            Document {
                relative_path: "b.rs".into(),
                occurrences: vec![reference(CALLEE_REFERENCE, 99)],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let scip_path = root.join("index.scip");
    write_index(&scip_path, &index);

    let report = import_scip(&embedded, NS, Some(scip_path.as_path())).expect("import");
    assert_eq!(report.edges, 0, "{report:?}");
    assert_eq!(report.references, 0, "{report:?}");
    assert_eq!(
        embedded
            .get_node(callee.node_id)
            .expect("get node")
            .expect("node")
            .edges
            .len(),
        callee_edges_before,
        "no edge and no evidence may be invented from an unmapped occurrence"
    );
}
