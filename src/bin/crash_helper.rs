// ponytail: crash_helper is a deliberately panicking test harness — every
// `expect` here is the intended failure mode the test watches for.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::io::Write;
use vantadb::config::{Config, SyncMode};
use vantadb::node::UnifiedNode;
use vantadb::storage::StorageEngine;

/// `always` (default) | `periodic` | `never` — the SyncMode matrix the WAL
/// durability contract is stated for (FIND-1120, `src/wal.rs` module docs).
fn parse_sync_mode(raw: Option<&str>) -> SyncMode {
    match raw.unwrap_or("always") {
        "always" => SyncMode::Always,
        "periodic" => SyncMode::Periodic,
        "never" => SyncMode::Never,
        other => {
            eprintln!("CRASH_HELPER: unknown sync mode {other:?} (always|periodic|never)");
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: crash_helper <db_path> <count> [mode] [sync] [batch]");
        eprintln!("  mode:  normal (default, 5ms delay between writes)");
        eprintln!("         tight  (no delay, maximal active-write overlap)");
        eprintln!("         txn    (explicit transactions through commit_transaction)");
        eprintln!("  sync:  always (default) | periodic | never");
        eprintln!("  batch: ops per transaction in txn mode (default 16)");
        std::process::exit(1);
    }
    let db_path = &args[1];
    let count = args[2].parse::<u32>().expect("Invalid count");
    let mode = args.get(3).map(|s| s.as_str()).unwrap_or("normal");
    let sync_mode = parse_sync_mode(args.get(4).map(|s| s.as_str()));
    let batch: u32 = args
        .get(5)
        .map(|s| s.parse::<u32>().expect("Invalid batch"))
        .unwrap_or(16)
        .max(1);

    // FIND-1123: txn mode pins ONE WAL shard. The crash test reopens with the
    // same `wal_shards` (recovery's WAL path resolution derives the file names
    // from it) and a single shard keeps recovered record order = file order,
    // the ordering the MOD-02 txn-prefix reasoning is written against.
    let config = Config {
        sync_mode,
        ..Default::default()
    };
    let config = if mode == "txn" {
        Config {
            wal_shards: 1,
            ..config
        }
    } else {
        config
    };

    let engine = StorageEngine::open_with_config(db_path, Some(config))
        .expect("Failed to open StorageEngine");

    if mode == "txn" {
        run_txn(&engine, count, batch);
        return;
    }

    let tight = mode == "tight";
    for i in 1..=count {
        let node = UnifiedNode::new(i as u128);
        if let Err(e) = engine.insert(&node) {
            eprintln!("CRASH_HELPER: FAILED_INSERT at {}: {}", i, e);
            let _ = std::io::stderr().flush();
            std::process::exit(2);
        }

        println!("WRITTEN:{}", i);
        if let Err(e) = std::io::stdout().flush() {
            eprintln!("CRASH_HELPER: FAILED_STDOUT_FLUSH at {}: {}", i, e);
            std::process::exit(4);
        }

        if i % 10 == 0 {
            if let Err(e) = engine.flush() {
                eprintln!("CRASH_HELPER: FAILED_FLUSH at {}: {}", i, e);
                let _ = std::io::stderr().flush();
                std::process::exit(3);
            }
        }

        if !tight {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    let _ = engine.flush();
    println!("CRASH_HELPER: FINISHED");
    let _ = std::io::stdout().flush();
}

/// Drive explicit transactions through the public engine API so a kill at any
/// point lands inside `commit_transaction`'s [apply → Commit marker] window
/// (WAL v2, RES-01) rather than around a plain `insert()`.
///
/// Every line is flushed: after the kill the parent drains the pipe and knows
/// exactly which txns were started (`TX_BEGIN*`) and which commits returned
/// (`ACK_*`) — the oracle's acked-prefix input.
fn run_txn(engine: &StorageEngine, count: u32, batch: u32) {
    // Phase A: inserts, one explicit transaction per batch.
    let mut seq = 0u32;
    let mut first = 1u32;
    while first <= count {
        let last = (first + batch - 1).min(count);
        seq += 1;
        println!("TX_BEGIN:{seq}");
        let _ = std::io::stdout().flush();
        let txn = engine.begin_transaction().expect("begin insert txn");
        for id in first..=last {
            let node = UnifiedNode::with_vector(id as u128, vec![0.1, 0.2, 0.3, 0.4]);
            engine
                .insert_in_txn(&node, txn)
                .expect("insert_in_txn failed");
        }
        engine.commit_transaction(txn).expect("commit insert txn");
        println!("ACK_I:{first}:{last}");
        let _ = std::io::stdout().flush();
        first = last + 1;
    }

    // Phase B: deletes, so the crash oracle crosses KV stamps, vstore
    // tombstones and HNSW removal too (not only inserts).
    let mut seq = 0u32;
    let mut first = 1u32;
    while first <= count {
        let last = (first + batch - 1).min(count);
        seq += 1;
        println!("TX_BEGIN_D:{seq}");
        let _ = std::io::stdout().flush();
        let txn = engine.begin_transaction().expect("begin delete txn");
        for id in first..=last {
            engine
                .delete_in_txn(id as u128, "crash_injection", txn)
                .expect("delete_in_txn failed");
        }
        engine.commit_transaction(txn).expect("commit delete txn");
        println!("ACK_D:{first}:{last}");
        let _ = std::io::stdout().flush();
        first = last + 1;
    }

    println!("CRASH_HELPER: FINISHED");
    let _ = std::io::stdout().flush();
}
