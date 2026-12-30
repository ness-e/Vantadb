//! Lineage census over a VantaDB database (FIND-772), read-only by default.
//!
//! The `derived_from` lineage edges are created by the write path. Records
//! written before the endpoints were fixed (`5a206d93f`), or through a path
//! that bypasses the lineage sites, keep their provenance in metadata but gain
//! no edge until rewritten. This tool measures that gap without writing:
//!
//! ```text
//! cargo run -p vanta-memory --example lineage_audit -- --db <path> [--json]
//! ```
//!
//! `--backfill` runs the single idempotent pass (it writes: open the database
//! with no other writer) and re-measures afterwards:
//!
//! ```text
//! cargo run -p vanta-memory --example lineage_audit -- --db <path> --backfill --json
//! ```
//!
//! `--probe <n>` measures the per-record cost on a throwaway database of `n`
//! legacy records (temp directory, removed afterwards) instead of a real one:
//!
//! ```text
//! cargo run -p vanta-memory --example lineage_audit -- --probe 2000
//! ```

use std::process::ExitCode;
use std::time::{Duration, Instant};

use vanta_memory::core::record::l1_writer::{audit_lineage, backfill_lineage, LineageAudit};
use vantadb::config::Config;
use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata, Value};

fn main() -> ExitCode {
    let mut db_path: Option<String> = None;
    let mut json = false;
    let mut backfill = false;
    let mut probe: Option<usize> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--db" => db_path = args.next(),
            "--json" => json = true,
            "--backfill" => backfill = true,
            "--probe" => {
                probe = match args.next().and_then(|value| value.parse().ok()) {
                    Some(n) => Some(n),
                    None => {
                        eprintln!("--probe needs a record count (try --help)");
                        return ExitCode::from(2);
                    }
                }
            }
            "-h" | "--help" => {
                println!(
                    "usage: lineage_audit --db <path> [--json] [--backfill]\n       lineage_audit --probe <n> [--json]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other} (try --help)");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(n) = probe {
        return probe_cost(n, json);
    }
    let Some(db_path) = db_path else {
        eprintln!("--db <path> is required (try --help)");
        return ExitCode::from(2);
    };

    let db = match Embedded::open_with_config(Config {
        storage_path: db_path.clone(),
        // --backfill is the only mode that writes; the census never does.
        read_only: !backfill,
        ..Config::default()
    }) {
        Ok(db) => db,
        Err(err) => {
            eprintln!("open {db_path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let before = match audit_lineage(&db) {
        Ok(audit) => audit,
        Err(err) => {
            eprintln!("audit: {err}");
            return ExitCode::FAILURE;
        }
    };

    if !backfill {
        if json {
            return print_json(&before);
        }
        print_audit("lineage", &before);
        return ExitCode::SUCCESS;
    }
    let report = match backfill_lineage(&db) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("backfill: {err}");
            return ExitCode::FAILURE;
        }
    };
    let after = match audit_lineage(&db) {
        Ok(audit) => audit,
        Err(err) => {
            eprintln!("audit after backfill: {err}");
            return ExitCode::FAILURE;
        }
    };
    if json {
        let out = serde_json::json!({
            "audit_before": before,
            "backfill": report,
            "audit_after": after,
        });
        return print_json(&out);
    }
    print_audit("before", &before);
    print_backfill(&report);
    print_audit("after", &after);
    ExitCode::SUCCESS
}

/// One `--probe` measurement (all times in milliseconds).
#[derive(serde::Serialize)]
struct ProbeMeasure {
    records: usize,
    edges_created: usize,
    audit_ms: f64,
    backfill_ms: f64,
    backfill_again_ms: f64,
    backfill_again_created: usize,
    audit_after_ms: f64,
    without_after: usize,
    duplicated_after: usize,
}

fn elapsed_ms(started: Instant) -> f64 {
    let elapsed: Duration = started.elapsed();
    elapsed.as_secs_f64() * 1000.0
}

/// `--probe <n>`: cost of the census and the pass on `n` legacy records.
///
/// Builds a throwaway fjall database: `m_0` has no parent and every `m_i`
/// declares `m_{i-1}` in metadata without any lineage edge (the pre-FIND-756
/// shape). Writes only inside a temp directory, removed afterwards.
fn probe_cost(n: usize, json: bool) -> ExitCode {
    let dir = std::env::temp_dir().join(format!("lineage-audit-probe-{}", std::process::id()));
    if let Err(err) = std::fs::create_dir_all(&dir) {
        eprintln!("probe dir {}: {err}", dir.display());
        return ExitCode::FAILURE;
    }
    let db = match Embedded::open_with_config(Config {
        storage_path: dir.to_string_lossy().into_owned(),
        ..Config::default()
    }) {
        Ok(db) => db,
        Err(err) => {
            eprintln!("probe open {}: {err}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    for i in 0..n {
        let mut metadata = MemoryMetadata::new();
        if i > 0 {
            metadata.insert(
                "derived_from".into(),
                Value::ListString(vec![format!("m_{}", i - 1)]),
            );
        }
        if let Err(err) = db.put(MemoryInput {
            namespace: "l1/probe".into(),
            key: format!("m_{i}"),
            payload: "{}".into(),
            metadata,
            ..Default::default()
        }) {
            eprintln!("probe put m_{i}: {err}");
            return ExitCode::FAILURE;
        }
    }

    let started = Instant::now();
    let before = match audit_lineage(&db) {
        Ok(audit) => audit,
        Err(err) => {
            eprintln!("probe audit: {err}");
            return ExitCode::FAILURE;
        }
    };
    let audit_ms = elapsed_ms(started);

    let started = Instant::now();
    let first = match backfill_lineage(&db) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("probe backfill: {err}");
            return ExitCode::FAILURE;
        }
    };
    let backfill_ms = elapsed_ms(started);

    let started = Instant::now();
    let second = match backfill_lineage(&db) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("probe backfill again: {err}");
            return ExitCode::FAILURE;
        }
    };
    let backfill_again_ms = elapsed_ms(started);

    let started = Instant::now();
    let after = match audit_lineage(&db) {
        Ok(audit) => audit,
        Err(err) => {
            eprintln!("probe audit after: {err}");
            return ExitCode::FAILURE;
        }
    };
    let audit_after_ms = elapsed_ms(started);

    let measure = ProbeMeasure {
        records: before.records,
        edges_created: first.edges_created,
        audit_ms,
        backfill_ms,
        backfill_again_ms,
        backfill_again_created: second.edges_created,
        audit_after_ms,
        without_after: after.without,
        duplicated_after: after.duplicated,
    };

    drop(db);
    let _ = std::fs::remove_dir_all(&dir);

    if json {
        return print_json(&measure);
    }
    println!(
        "probe: records={} edges={} · audit {:.1} ms · backfill {:.1} ms · backfill again {:.1} ms ({} edges) · audit after {:.1} ms (without={} duplicated={})",
        measure.records,
        measure.edges_created,
        measure.audit_ms,
        measure.backfill_ms,
        measure.backfill_again_ms,
        measure.backfill_again_created,
        measure.audit_after_ms,
        measure.without_after,
        measure.duplicated_after
    );
    ExitCode::SUCCESS
}

fn print_json<T: serde::Serialize>(value: &T) -> ExitCode {
    match serde_json::to_string_pretty(value) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("json: {err}");
            ExitCode::FAILURE
        }
    }
}

fn print_backfill(report: &vanta_memory::core::record::l1_writer::LineageBackfillReport) {
    println!(
        "backfill: scanned={} with_parents={} created={} present={} skipped={}",
        report.records_scanned,
        report.records_with_parents,
        report.edges_created,
        report.edges_present,
        report.skipped_missing_parent
    );
}

fn print_audit(label: &str, audit: &LineageAudit) {
    println!(
        "{label}: records={} declared={} with_derived={} partial={} without={} unlinkable={} duplicated={} unresolved_parents={}",
        audit.records,
        audit.declared,
        audit.with_derived,
        audit.partial,
        audit.without,
        audit.unlinkable,
        audit.duplicated,
        audit.unresolved_parents
    );
    for (ns, share) in &audit.by_namespace {
        if share.declared == 0 {
            continue;
        }
        println!(
            "  {ns}: records={} declared={} with_derived={} partial={} without={} unlinkable={} duplicated={} unresolved_parents={}",
            share.records,
            share.declared,
            share.with_derived,
            share.partial,
            share.without,
            share.unlinkable,
            share.duplicated,
            share.unresolved_parents
        );
    }
}
