#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MEMG-08 (MGR-25): document ingestors end-to-end — scan a directory of
//! txt/json/csv/md/html sources into `MemoryInput` chunks with mandatory
//! provenance (`source`/`page`/`chunk`), ingest them into the engine and
//! retrieve them.
//!
//! Contract under test (plan Task 52 + FIND-298):
//! - format → chunks `MemoryInput` (trait `Ingestor`, registry `default_ingestors`)
//! - `metadata.source={file,page,chunk}` on every chunk (flat keys — `Value`
//!   has no object variant; the MCP metadata parser rejects nested objects)
//! - `SOURCE_CHAR_BUDGET` (28k) counted on emitted payload, truncated declared
//! - `scan_local_sources` hands the chunker plain text: the registry renders
//!   each format (html stripped) before the budget (`FIND-1109`)
//! - deterministic keys `{rel_path}#{chunk}` → re-scan is idempotent
//! - html is accepted natively (no parser dep); pdf (`pdf-extract`, host only)
//!   and docx (`zip` + `quick-xml`) ingest through `ingest_bytes` (`FIND-1108`)

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use tempfile::tempdir;
use vantadb::config::Config;
use vantadb::storage::BackendKind;
use vantadb::wiki::{
    default_ingestors, scan_ingestable_sources, scan_local_sources, SOURCE_CHAR_BUDGET,
};
use vantadb::{Embedded, MemoryInput, MemorySearchRequest, Value};

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir parent");
    }
    fs::write(path, content).expect("write source");
}

fn write_bytes(root: &Path, rel: &str, content: &[u8]) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir parent");
    }
    fs::write(path, content).expect("write source");
}

fn meta_str(input: &MemoryInput, key: &str) -> Option<String> {
    match input.metadata.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

fn meta_int(input: &MemoryInput, key: &str) -> Option<i64> {
    match input.metadata.get(key) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

#[test]
fn scans_supported_formats_into_chunks_with_mandatory_provenance() {
    let root = tempdir().expect("tempdir");
    write(root.path(), "notes/a.txt", "alpha text about needle-topic");
    write(
        root.path(),
        "data/b.json",
        r#"{"name": "needle-topic", "qty": 3}"#,
    );
    write(
        root.path(),
        "tables/c.csv",
        "name,qty\nneedle-topic,3\nother,4\n",
    );
    write(
        root.path(),
        "skip.md",
        "markdown is handled by the wiki path, not here",
    );
    // Non-UTF-8 file with a supported extension: readable text only.
    fs::write(root.path().join("bad.txt"), [0xFFu8, 0xFE, 0xFD]).expect("write binary");

    let inputs = scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

    // MGR-25: .txt/.json/.md yield one chunk per file, CSV one chunk per data
    // row (2 rows); non-UTF-8 files are skipped.
    assert_eq!(
        inputs.len(),
        5,
        "one chunk per small file (.md included since MGR-25), one per CSV row; non-UTF-8 skipped"
    );
    for input in &inputs {
        assert_eq!(input.namespace, "docs");
        let source = meta_str(input, "source").expect("mandatory `source` metadata");
        assert!(!source.is_empty(), "source must name the origin file");
        assert_eq!(
            meta_int(input, "page"),
            Some(0),
            "page=0 for formats without pagination"
        );
        let expected_chunk = if source.ends_with(".csv") {
            input
                .key
                .rsplit('#')
                .next()
                .and_then(|n| n.parse::<i64>().ok())
        } else {
            Some(0)
        };
        assert_eq!(
            meta_int(input, "chunk"),
            expected_chunk,
            "chunk index is 0 for single-chunk files and the row index for CSV"
        );
    }
    let keys: BTreeSet<&str> = inputs.iter().map(|i| i.key.as_str()).collect();
    assert!(
        keys.contains("notes/a.txt#0"),
        "keys are `{{rel_path}}#{{chunk}}`: {keys:?}"
    );
    assert!(keys.contains("data/b.json#0"), "keys: {keys:?}");
    assert!(keys.contains("tables/c.csv#0"), "keys: {keys:?}");
}

#[test]
fn ingested_chunks_round_trip_through_the_engine_and_are_searchable() {
    let root = tempdir().expect("tempdir");
    write(
        root.path(),
        "notes/a.txt",
        "the quick brown fox about needle-topic",
    );
    write(
        root.path(),
        "data/b.json",
        r#"{"name": "needle-topic", "qty": 3}"#,
    );

    let db = Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        read_only: false,
        ..Config::default()
    })
    .expect("open in-memory engine");

    let inputs = scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");
    assert_eq!(inputs.len(), 2);
    let records = db.put_batch(inputs.clone()).expect("put_batch");
    assert_eq!(records.len(), 2);

    // Exact retrieval by deterministic key, provenance intact.
    let got = db
        .get("docs", "notes/a.txt#0")
        .expect("get")
        .expect("record exists");
    assert!(got.payload.contains("needle-topic"));
    assert_eq!(
        got.metadata.get("source"),
        Some(&Value::String("notes/a.txt".to_string()))
    );

    // Text search finds the ingested chunks; provenance rides along. The query
    // is a simple token so the assertion holds under both the basic
    // (`lowercase-alnum`) and the advanced tokenizer feature sets.
    let hits = db
        .search(MemorySearchRequest {
            namespace: "docs".to_string(),
            query_vector: Vec::new(),
            text_query: Some("needle".to_string()),
            top_k: 5,
            ..Default::default()
        })
        .expect("search");
    assert!(
        !hits.is_empty(),
        "text search must find the ingested chunks"
    );
    assert!(
        hits[0].record.metadata.contains_key("source"),
        "provenance survives the engine round-trip"
    );

    // Re-scan is idempotent: identical deterministic keys.
    let rescan =
        scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("rescan");
    let keys_before: BTreeSet<String> = inputs.iter().map(|i| i.key.clone()).collect();
    let keys_after: BTreeSet<String> = rescan.iter().map(|i| i.key.clone()).collect();
    assert_eq!(keys_before, keys_after, "re-scan must reuse the same keys");
}

#[test]
fn scan_respects_source_char_budget_and_declares_truncation() {
    let root = tempdir().expect("tempdir");
    // a.txt (20k, single paragraph) chunks as 12_000 + 8_402; b.txt (10k) then
    // crosses the remaining budget and is truncated to fit.
    write(root.path(), "a.txt", &"x".repeat(20_000));
    write(root.path(), "b.txt", &"y".repeat(10_000));
    write(
        root.path(),
        "c.txt",
        "must never be scanned: budget exhausted",
    );

    let inputs = scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

    let total: usize = inputs.iter().map(|i| i.payload.chars().count()).sum();
    assert_eq!(total, SOURCE_CHAR_BUDGET, "budget consumed exactly");
    assert_eq!(
        inputs.len(),
        3,
        "two chunks from a.txt + one truncated chunk from b.txt"
    );
    assert_eq!(
        inputs[0].payload.chars().count(),
        12_000,
        "first chunk at the chunker target size"
    );
    assert_eq!(
        inputs[2].payload.chars().count(),
        7_598,
        "crossing chunk truncated to the remaining budget"
    );
    assert!(
        inputs.iter().all(|i| !i.key.starts_with("c.txt")),
        "scan stops once the budget is exhausted"
    );
}

#[test]
fn html_and_binary_sources_are_scanned_with_their_own_provenance() {
    let root = tempdir().expect("tempdir");
    write(
        root.path(),
        "pages/index.html",
        "<html><head><title>Index</title></head><body><p>needle-topic &amp; more</p></body></html>",
    );
    write(root.path(), "pages/legacy.htm", "<p>htm is html too</p>");
    write_bytes(
        root.path(),
        "docs/report.pdf",
        &build_pdf(&["First page body", "Second page body"]),
    );
    write_bytes(
        root.path(),
        "docs/report.docx",
        &build_docx(&["Docx paragraph one", "Docx paragraph two"]),
    );

    let inputs = scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

    let keys: BTreeSet<&str> = inputs.iter().map(|i| i.key.as_str()).collect();
    assert!(keys.contains("pages/index.html#0"), "{keys:?}");
    assert!(keys.contains("pages/legacy.htm#0"), "{keys:?}");
    assert!(keys.contains("docs/report.pdf#0"), "{keys:?}");
    assert!(
        keys.contains("docs/report.pdf#1"),
        "each pdf page is its own chunk: {keys:?}"
    );
    assert!(keys.contains("docs/report.docx#0"), "{keys:?}");

    let index = inputs
        .iter()
        .find(|i| i.key == "pages/index.html#0")
        .expect("html chunk");
    assert!(
        index.payload.contains("needle-topic & more"),
        "entities decoded: {}",
        index.payload
    );
    assert_eq!(meta_str(index, "title").as_deref(), Some("Index"));

    // Real, 1-based page numbers, not the 0 of pageless formats.
    let pdf_pages: Vec<i64> = inputs
        .iter()
        .filter(|i| i.key.starts_with("docs/report.pdf"))
        .map(|i| meta_int(i, "page").expect("pdf page metadata"))
        .collect();
    assert_eq!(pdf_pages, vec![1, 2]);

    let docx = inputs
        .iter()
        .find(|i| i.key == "docs/report.docx#0")
        .expect("docx chunk");
    assert!(
        docx.payload.contains("Docx paragraph one"),
        "{}",
        docx.payload
    );
    assert_eq!(meta_int(docx, "page"), Some(0), "docx has no pagination");
}

#[test]
fn malformed_binary_sources_are_skipped_not_fatal() {
    let root = tempdir().expect("tempdir");
    write(root.path(), "keep.txt", "real content");
    write_bytes(
        root.path(),
        "docs/broken.pdf",
        b"%PDF-1.4 definitely not a pdf",
    );
    write_bytes(root.path(), "docs/broken.docx", b"PK not really a zip");

    let inputs = scan_ingestable_sources(root.path(), "docs", &default_ingestors()).expect("scan");

    let keys: BTreeSet<&str> = inputs.iter().map(|i| i.key.as_str()).collect();
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), vec!["keep.txt#0"]);
}

/// Minimal valid multi-page PDF (uncompressed content streams, Helvetica),
/// with a correct xref table computed from the actual byte offsets. Carries
/// the conventional binary comment after the header so it is not UTF-8 text
/// (a real pdf is binary; `scan_local_sources` decodes UTF-8 and must skip it).
fn build_pdf(pages: &[&str]) -> Vec<u8> {
    // Object 1 = catalog, 2 = pages, 3 = font, then per page: page, content.
    let page_ids: Vec<usize> = (0..pages.len()).map(|i| 4 + i * 2).collect();
    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for (i, text) in pages.iter().enumerate() {
        let content = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            page_ids[i] + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    // `%` + high bytes: a valid pdf comment, invalid UTF-8 (the Adobe convention).
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{obj}\nendobj\n", i + 1).as_bytes());
    }
    let xref_start = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        tail.push_str(&format!("{offset:010} 00000 n \n"));
    }
    tail.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_start}\n%%EOF\n",
        objects.len() + 1
    ));
    out.extend_from_slice(tail.as_bytes());
    out
}

/// Minimal OOXML package: the entry the docx ingestor reads, deflated.
fn build_docx(paragraphs: &[&str]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("word/document.xml", options)
            .expect("start document");
        let body: String = paragraphs
            .iter()
            .map(|p| format!("<w:p><w:r><w:t>{p}</w:t></w:r></w:p>"))
            .collect();
        zip.write_all(
            format!("<w:document xmlns:w=\"x\"><w:body>{body}</w:body></w:document>").as_bytes(),
        )
        .expect("write document");
        zip.finish().expect("finish zip");
    }
    buf
}

/// FIND-1109: `scan_local_sources` is the wiki worker's entry point
/// (`vanta-memory/src/ingest/worker.rs`) and feeds the chunker directly, so the
/// registry must render each format to plain text: html without tags,
/// script/style bodies or comments, entities decoded.
#[test]
fn scan_local_sources_hands_plain_text_to_the_chunker() {
    let root = tempdir().expect("tempdir");
    write(
        root.path(),
        "pages/index.html",
        concat!(
            "<html><head><title>Index</title><style>p { color: red; }</style></head>",
            "<body><p>needle-topic &amp; more</p>",
            "<script>leak()</script><!-- gone --></body></html>",
        ),
    );

    let files = scan_local_sources(root.path()).expect("scan");

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].rel_path, "pages/index.html");
    let content = &files[0].content;
    assert!(content.contains("needle-topic & more"), "{content}");
    assert!(
        !content.contains("leak"),
        "script body must not reach the chunker: {content}"
    );
    assert!(
        !content.contains("color: red"),
        "style body must not reach the chunker: {content}"
    );
    assert!(
        !content.contains("gone"),
        "comment must not reach the chunker: {content}"
    );
}

/// FIND-1108: the text-only scan keeps its contract even now that the registry
/// accepts binary document formats: a pdf/docx is not UTF-8, so it is skipped
/// here (the byte path is `scan_ingestable_sources`).
#[test]
fn scan_local_sources_skips_binary_pdf_docx() {
    let root = tempdir().expect("tempdir");
    write(root.path(), "keep.md", "text");
    write_bytes(root.path(), "docs/a.pdf", &build_pdf(&["hidden pdf body"]));
    write_bytes(
        root.path(),
        "docs/b.docx",
        &build_docx(&["hidden docx body"]),
    );

    let files = scan_local_sources(root.path()).expect("scan");

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].rel_path, "keep.md");
}

#[test]
fn nonexistent_root_is_a_clear_error() {
    let err = scan_ingestable_sources(
        Path::new("Z:/definitely/not/here"),
        "docs",
        &default_ingestors(),
    )
    .expect_err("scan must fail for a missing root");
    assert!(
        matches!(err, vantadb::Error::InvalidInput(_)),
        "got {err:?}"
    );
}
