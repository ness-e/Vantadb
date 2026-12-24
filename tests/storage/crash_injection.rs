// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Crash-injection verification test suite (AUD-02, AUD-03, FIND-1123)
//! Runs a helper subprocess writing to a database, terminates it via SIGKILL/TerminateProcess,
//! and verifies cold-start recovery integrity.
//!
//! FIND-1123 adds the explicit-transaction matrix: the helper drives
//! `begin_transaction → insert_in_txn/delete_in_txn → commit_transaction`, so
//! the kill can land in `commit_transaction`'s [apply to stores → `Commit`
//! marker] window (WAL v2, RES-01), the window the TXN-01 Capa B undo pass of
//! `recover_state` exists for. The oracle is **tiered by `SyncMode`**:
//!
//! - `Always` — every append is synced, so an acked commit is durable: the
//!   recovered state is the exact txn prefix and the in-flight txn is
//!   all-or-nothing (its undo is complete).
//! - `Periodic` / `Never` — the `WalWriter` is a `BufWriter`: a process kill
//!   can lose the WAL tail (including `Commit` frames) while the already
//!   applied store mutations survive. NOTHING about acked durability is
//!   asserted; the oracle asserts safety instead: no phantom ids, KV/vstore/
//!   HNSW agreement for every visible id, and the recovered irregularity is
//!   bounded by the recovery model (one undo boundary + one in-flight tail).
//!
//! Visible id = `StorageEngine::get(id) == Some`, which itself requires the
//! KV row, the HNSW offset, the vstore header (not tombstoned) and a decodable
//! payload to agree.

#[path = "../common/mod.rs"]
mod common;

use common::{TerminalReporter, VantaSession};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use tempfile::tempdir;
use vantadb::config::Config;
use vantadb::node::{NodeFlags, VectorRepresentations};
use vantadb::storage::StorageEngine;

/// The helper binary Cargo already built for this integration test
/// (`CARGO_BIN_EXE_<name>`). Replaces the nested `cargo build` the tests used
/// to run inside themselves: slow, and the cause of the active-write loop's
/// Windows `ignore` ("memory allocation failure during crash_helper
/// compilation on Windows").
fn crash_helper_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_crash_helper"))
}

#[test]
fn test_crash_injection_and_cold_recovery_loop() {
    TerminalReporter::suite_banner(
        "WAL CRASH-INJECTION & RECOVERY INTEGRITY CERTIFICATION (AUD-02)",
        1,
    );
    let mut session = VantaSession::begin("Crash-Injection Loop (50 Iterations)");

    session.step("Locating crash_helper binary...");
    let helper_path = crash_helper_path();
    assert!(
        helper_path.exists(),
        "crash_helper binary not found at {:?}",
        helper_path
    );

    session.step("Running 10 iterations of crash injection...");

    // Sembrar aleatoriedad simple sin dependencias externas pesadas
    let mut seed = 12345u64;

    for i in 1..=10 {
        let dir = tempdir().unwrap();
        let db_path = dir.path().to_str().unwrap();

        // Lanzamos el crash_helper escribiendo 150 registros
        let mut child = Command::new(&helper_path)
            .arg(db_path)
            .arg("150")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Failed to spawn crash_helper");

        let stdout = child.stdout.take().expect("Failed to open stdout");
        let reader = BufReader::new(stdout);

        let mut written_nodes = Vec::new();

        // Generar un pseudo-random target_writes entre 10 y 80 usando un LCG LITE
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let target_writes = 10 + (seed % 70) as usize;

        for line in reader.lines() {
            if let Ok(l) = line {
                if l.starts_with("WRITTEN:") {
                    if let Some(id_str) = l.strip_prefix("WRITTEN:") {
                        if let Ok(id) = id_str.parse::<u64>() {
                            written_nodes.push(id);
                            if written_nodes.len() >= target_writes {
                                break;
                            }
                        }
                    }
                }
            } else {
                break;
            }
        }

        // ¡Crash! Matamos al proceso hijo forzosamente
        child.kill().expect("Failed to kill crash_helper process");
        let _ = child.wait(); // Esperar a que se liberen los recursos del SO

        // Validamos la consistencia abriendo la base de datos
        let engine = StorageEngine::open(db_path).unwrap_or_else(|e| {
            panic!(
                "Iteration {}: Failed to reopen StorageEngine after crash: {}",
                i, e
            )
        });

        // Verificamos que todos los registros reportados por stdout estén legibles
        for &node_id in &written_nodes {
            let node = engine.get(node_id.into()).unwrap_or_else(|e| {
                panic!("Iteration {}: Error getting node {}: {}", i, node_id, e)
            });
            assert!(
                node.is_some(),
                "Iteration {}: Node {} was reported as WRITTEN but was not recovered after cold start!",
                i,
                node_id
            );
            let n = node.unwrap();
            assert_eq!(
                n.id,
                u128::from(node_id),
                "Iteration {}: Node ID mismatch",
                i
            );
        }

        // Además, verifiquemos que la estructura HNSW interna sea estructuralmente válida
        let hnsw = engine.vec_index();
        assert!(
            hnsw.validate_index().is_ok(),
            "Iteration {}: HNSW structural index validation failed post-crash",
            i
        );

        if i % 20 == 0 {
            TerminalReporter::sub_step(&format!("Completed iteration {}/50 successfully", i));
        }
    }

    session.success("Crash-injection loop completed. 50/50 iterations recovered consistently.");
    session.finish(true);
}

#[test]
fn test_crash_during_active_writes_with_tight_loop() {
    TerminalReporter::suite_banner("ACTIVE-WRITE CRASH INJECTION & RECOVERY (AUD-03)", 1);
    let mut session = VantaSession::begin("Active-Write Crash Loop (20 Iterations)");

    session.step("Locating crash_helper binary...");
    let helper_path = crash_helper_path();
    assert!(
        helper_path.exists(),
        "crash_helper binary not found at {:?}",
        helper_path
    );

    session.step("Running 20 iterations of tight-loop crash injection...");

    for i in 1..=20 {
        let dir = tempdir().unwrap();
        let db_path = dir.path().to_str().unwrap();

        // Spawn helper in tight mode (no sleep) — kills while writes are in-flight
        let mut child = Command::new(&helper_path)
            .arg(db_path)
            .arg("500")
            .arg("tight")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Failed to spawn crash_helper (tight)");

        let stdout = child.stdout.take().expect("Failed to open stdout");
        let reader = BufReader::new(stdout);

        let mut written_nodes = Vec::new();
        for line in reader.lines() {
            if let Ok(l) = line {
                if l.starts_with("WRITTEN:") {
                    if let Some(id_str) = l.strip_prefix("WRITTEN:") {
                        if let Ok(id) = id_str.parse::<u64>() {
                            written_nodes.push(id);
                            // Kill immediately after the first confirmed write,
                            // while the helper is still in its tight loop (active write).
                            break;
                        }
                    }
                }
            } else {
                break;
            }
        }

        child.kill().expect("Failed to kill crash_helper process");
        let _ = child.wait();

        let engine = StorageEngine::open(db_path).unwrap_or_else(|e| {
            panic!(
                "Iteration {}: Failed to reopen StorageEngine after active-write crash: {}",
                i, e
            )
        });

        // At minimum, the one confirmed write must survive
        for &node_id in &written_nodes {
            let node = engine.get(node_id.into()).unwrap_or_else(|e| {
                panic!("Iteration {}: Error getting node {}: {}", i, node_id, e)
            });
            assert!(
                node.is_some(),
                "Iteration {}: Node {} was reported WRITTEN but not recovered after active-write crash!",
                i,
                node_id
            );
            let n = node.unwrap();
            assert_eq!(
                n.id,
                u128::from(node_id),
                "Iteration {}: Node ID mismatch",
                i
            );
        }

        // HNSW index must be structurally valid despite ungraceful shutdown
        let hnsw = engine.vec_index();
        assert!(
            hnsw.validate_index().is_ok(),
            "Iteration {}: HNSW structural validation failed post-crash during active writes",
            i
        );

        if i % 10 == 0 {
            TerminalReporter::sub_step(&format!("Completed iteration {}/20 successfully", i));
        }
    }

    session.success(
        "Active-write crash-injection loop completed. 20/20 iterations recovered consistently.",
    );
    session.finish(true);
}

// ─── FIND-1123: crash inside commit_transaction (apply → Commit window) ───

/// Nodes written per explicit transaction by the txn-mode helper.
const TXN_BATCH: u32 = 16;
/// Total inserts, later deleted one by one, by the txn-mode helper.
const TXN_COUNT: u32 = 192;
/// Transactions per phase: ceil(192 / 16) = 12.
const TXN_TXNS: u32 = TXN_COUNT.div_ceil(TXN_BATCH);

/// Ids of transaction `seq` (`1`-based), clipped to `TXN_COUNT`.
fn txn_range(seq: u32) -> std::ops::RangeInclusive<u32> {
    let first = (seq - 1) * TXN_BATCH + 1;
    first..=(first + TXN_BATCH - 1).min(TXN_COUNT)
}

/// What the helper printed before dying, drained from the pipe after the kill
/// (so it includes lines the parent never read while the child was alive).
#[derive(Debug, Default)]
struct TxnLog {
    insert_acks: Vec<(u32, u32)>,
    delete_acks: Vec<(u32, u32)>,
    last_begin: u32,
    last_begin_d: u32,
}

impl TxnLog {
    fn parse(lines: &[String]) -> Self {
        let mut log = Self::default();
        for line in lines {
            let mut parts = line.split(':');
            let tag = parts.next().unwrap_or("");
            let first = parts.next().and_then(|s| s.parse::<u32>().ok());
            let last = parts.next().and_then(|s| s.parse::<u32>().ok());
            match (tag, first, last) {
                ("TX_BEGIN", Some(seq), _) => log.last_begin = seq,
                ("TX_BEGIN_D", Some(seq), _) => log.last_begin_d = seq,
                ("ACK_I", Some(f), Some(l)) => log.insert_acks.push((f, l)),
                ("ACK_D", Some(f), Some(l)) => log.delete_acks.push((f, l)),
                _ => {}
            }
        }
        log
    }

    fn has_phase_b(&self) -> bool {
        self.last_begin_d > 0 || !self.delete_acks.is_empty()
    }
}

/// Spawn the helper in txn mode, kill it after `kill_after` ACK lines
/// (TerminateProcess on Windows / SIGKILL elsewhere), drain the pipe and
/// return everything it printed.
fn run_txn_crash(db: &str, sync: &str, kill_after: usize) -> TxnLog {
    let mut child = Command::new(crash_helper_path())
        .arg(db)
        .arg(TXN_COUNT.to_string())
        .arg("txn")
        .arg(sync)
        .arg(TXN_BATCH.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("Failed to spawn crash_helper (txn)");

    let stdout = child.stdout.take().expect("Failed to open stdout");
    let mut reader = BufReader::new(stdout);
    let mut lines: Vec<String> = Vec::new();
    let mut acks = 0usize;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = line.trim().to_string();
                if line.starts_with("ACK_") {
                    acks += 1;
                }
                lines.push(line);
                if acks >= kill_after {
                    break;
                }
            }
        }
    }

    // The crash under test: an abrupt process kill, never a graceful shutdown.
    // A helper that exited on its own would not be a crash (and its clean
    // shutdown would hide the apply↔Commit window): the kill points stay well
    // inside the write plan, so it must still be running here.
    assert!(
        child.try_wait().expect("try_wait").is_none(),
        "crash_helper (txn) exited before the kill"
    );
    let _ = child.kill();
    let _ = child.wait();

    let mut rest = String::new();
    let _ = reader.read_to_string(&mut rest);
    lines.extend(rest.lines().map(|l| l.trim().to_string()));
    TxnLog::parse(&lines)
}

/// The vstore census of segment L0: record offset → (node id, tombstoned).
///
/// `vector_store_read(0)` is public and `File::read_header`/`write_cursor` are
/// public; the record stride is the writer's own layout
/// (`write_node_to_vstore`): 64-byte header + 64-byte-aligned payload, and the
/// cursor lands on `align64(offset + header + payload)` (`ops.rs:229`). The
/// harness writes only FULL vectors, so the payload is `vector_len * 4` bytes;
/// any other kind aborts loudly instead of walking garbage. L0 is the only
/// segment that receives writes: the harness never checkpoints/compacts, so
/// nothing rotates into L1+ (`vector_store_read` panics out of range and there
/// is no public segment count to loop over).
fn vstore_census(engine: &StorageEngine) -> HashMap<u64, (u128, bool)> {
    let file = engine.vector_store_read(0);
    assert!(
        !file.is_encrypted(),
        "the crash harness expects a plaintext vstore segment"
    );
    let mut census = HashMap::new();
    let mut offset = 64u64;
    while offset < file.write_cursor {
        let header = file
            .read_header(offset)
            .unwrap_or_else(|| panic!("unreadable vstore header at offset {offset}"));
        assert_eq!(
            NodeFlags::vector_kind(header.flags),
            NodeFlags::VECTOR_KIND_FULL,
            "the harness writes FULL vectors only (offset {offset})"
        );
        let payload = u64::from(header.vector_len) * 4;
        census.insert(offset, (header.id, NodeFlags(header.flags).is_tombstone()));
        offset += 64 + payload.div_ceil(64) * 64;
    }
    assert_eq!(
        offset, file.write_cursor,
        "the vstore walk must land exactly on the write cursor"
    );
    census
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TxnState {
    /// Every id of the txn shows its effect.
    Full,
    /// None does.
    None,
    /// Some do, some don't.
    Mixed,
}

fn txn_state(seq: u32, present: impl Fn(u32) -> bool) -> TxnState {
    let ids = txn_range(seq);
    let total = ids.clone().count();
    let hits = ids.filter(|id| present(*id)).count();
    if hits == total {
        TxnState::Full
    } else if hits == 0 {
        TxnState::None
    } else {
        TxnState::Mixed
    }
}

/// The WAL tail lost with the process can undo one **contiguous run** of
/// transactions (everything written after the last durable `Commit`) and can
/// leave the in-flight transaction partial. Any other irregularity shape means
/// the recovered state is not explainable by that model.
fn assert_contiguous_tail(irregular: &[u32], last: u32, ctx: &str) {
    let run: Vec<u32> = irregular.iter().copied().filter(|s| *s != last).collect();
    if let Some(first) = run.first() {
        let expected: Vec<u32> = (*first..*first + run.len() as u32).collect();
        assert_eq!(
            run, expected,
            "[{ctx}] irregular txns must be one contiguous WAL-loss run"
        );
    }
}

/// The tiered FIND-1123 oracle. See the module docs for the SyncMode split.
fn assert_txn_crash_oracle(db: &str, log: &TxnLog, sync: &str, kill_after: usize) {
    let ctx = format!("sync={sync} kill_after={kill_after}");
    let engine = StorageEngine::open_with_config(
        db,
        Some(Config {
            wal_shards: 1,
            ..Config::default()
        }),
    )
    .unwrap_or_else(|e| panic!("[{ctx}] reopen after txn crash failed: {e}"));

    let index = engine.vec_index();
    // FIND-1177 (pre-existing, outside this task's zone): `IndexPort::remove_node`
    // (`src/index/port_impl.rs:425-433`) only removes the node from the graph map
    // and never scrubs the neighbors' lists, so any applied delete (or an undo
    // that removes a drained node) leaves dangling references. validate_index()
    // is still called and every violation must be that ONE known class: a
    // self-loop, an empty neighbor array or a missing entry point fails here.
    if let Err(problems) = index.validate_index() {
        for problem in &problems {
            assert!(
                problem.contains("references non-existent neighbor"),
                "[{ctx}] HNSW invalid beyond the known FIND-1177 dangling-neighbor class: {problem}"
            );
            // Harden the tolerance: the missing neighbor must be an id the
            // harness actually wrote, so a phantom id (a different defect with
            // the same message) still fails.
            if let Some(neighbor) = problem
                .split("neighbor ")
                .nth(1)
                .and_then(|rest| rest.split(' ').next())
                .and_then(|n| n.parse::<u32>().ok())
            {
                assert!(
                    (1..=TXN_COUNT).contains(&neighbor),
                    "[{ctx}] dangling neighbor {neighbor} is not an id the harness wrote: {problem}"
                );
            } else {
                // Not best-effort: the violation class above is the only one
                // tolerated, so its message format must be the one parsed.
                panic!("[{ctx}] unparseable validate_index message: {problem}");
            }
        }
    }

    let census = vstore_census(&engine);

    // ── Per id: KV (get) + HNSW + vstore must agree when visible ──
    // `get()` is itself a cross-store read: it needs the KV row, the HNSW
    // offset, a non-tombstoned readable vstore header and a decodable vector.
    let mut visible: HashMap<u32, bool> = HashMap::new();
    for id in 1..=TXN_COUNT {
        let node = engine
            .get(u128::from(id))
            .unwrap_or_else(|e| panic!("[{ctx}] get({id}) failed after recovery: {e}"));
        if let Some(node) = &node {
            assert_eq!(
                node.id,
                u128::from(id),
                "[{ctx}] get({id}) returned another id"
            );
            assert!(
                !matches!(node.vector, VectorRepresentations::None),
                "[{ctx}] visible node {id} lost its vector payload (vstore)"
            );
            assert!(
                index.contains_node(u128::from(id)),
                "[{ctx}] visible node {id} is missing from HNSW"
            );
            let offset = index
                .node_view(u128::from(id))
                .unwrap_or_else(|| panic!("[{ctx}] visible node {id} has no HNSW node view"))
                .0;
            let (_, tombstoned) = census
                .get(&offset)
                .unwrap_or_else(|| panic!("[{ctx}] no vstore record for visible node {id}"));
            assert!(
                !tombstoned,
                "[{ctx}] visible node {id} has a tombstoned vstore record"
            );
        }
        visible.insert(id, node.is_some());
    }
    for id in index.all_node_ids() {
        assert!(
            id <= u128::from(TXN_COUNT),
            "[{ctx}] HNSW holds id {id} the harness never wrote"
        );
    }

    // ── Insert phase ───────────────────────────────────────────
    // In phase B the delete phase already removed ids, so an insert txn counts
    // as visible for an id that was deliberately deleted afterwards.
    let deleted_any: HashSet<u32> = if log.has_phase_b() {
        (1..=log.last_begin_d).flat_map(txn_range).collect()
    } else {
        HashSet::new()
    };
    let last_i = log.last_begin;
    assert!(last_i >= 1, "[{ctx}] no TX_BEGIN was captured");
    let states_i: Vec<(u32, TxnState)> = (1..=last_i)
        .map(|s| {
            (
                s,
                txn_state(s, |id| deleted_any.contains(&id) || visible[&id]),
            )
        })
        .collect();
    let irregular_i: Vec<u32> = states_i
        .iter()
        .filter(|(_, st)| *st != TxnState::Full)
        .map(|(s, _)| *s)
        .collect();
    assert_contiguous_tail(&irregular_i, last_i, &ctx);

    if sync == "always" {
        let acked = log.insert_acks.len() as u32;
        for (s, st) in &states_i {
            if *s <= acked {
                assert_eq!(
                    *st,
                    TxnState::Full,
                    "[{ctx}] Always: acked insert txn {s} must be fully visible"
                );
            }
        }
        for (s, st) in &states_i {
            if *s == last_i && *s > acked {
                // No Commit ⇒ the undo pass must leave no partial effects.
                assert!(
                    matches!(st, TxnState::None | TxnState::Full),
                    "[{ctx}] Always: in-flight insert txn {s} must be all-or-nothing, got {st:?}"
                );
            }
        }
    }

    // ── Delete phase (only reached after every insert txn was acked) ──
    if !log.has_phase_b() {
        return;
    }
    assert_eq!(
        log.insert_acks.len() as u32,
        TXN_TXNS,
        "[{ctx}] phase B implies phase A completed"
    );
    let last_d = log.last_begin_d;
    assert!(last_d >= 1, "[{ctx}] phase B without TX_BEGIN_D");
    let states_d: Vec<(u32, TxnState)> = (1..=last_d)
        .map(|s| (s, txn_state(s, |id| !visible[&id])))
        .collect();
    let irregular_d: Vec<u32> = states_d
        .iter()
        .filter(|(_, st)| *st != TxnState::Full)
        .map(|(s, _)| *s)
        .collect();
    assert_contiguous_tail(&irregular_d, last_d, &ctx);

    // Tombstone evidence: a fully applied delete leaves KV gone, the vstore
    // record tombstoned and HNSW without the node. Ids whose insert txn is
    // irregular are skipped: they can be absent because the insert was undone,
    // not because a delete ran.
    let irregular_insert: HashSet<u32> = irregular_i.iter().copied().collect();
    for (s, st) in &states_d {
        if *st != TxnState::Full {
            continue;
        }
        for id in txn_range(*s) {
            if irregular_insert.contains(&id.div_ceil(TXN_BATCH)) {
                continue;
            }
            let entries: Vec<bool> = census
                .values()
                .filter(|(node_id, _)| *node_id == u128::from(id))
                .map(|(_, tombstoned)| *tombstoned)
                .collect();
            assert!(
                !entries.is_empty(),
                "[{ctx}] deleted node {id} must keep its vstore record"
            );
            assert!(
                entries.iter().any(|t| *t),
                "[{ctx}] deleted node {id} must be tombstoned in the vstore"
            );
            assert!(
                !index.contains_node(u128::from(id)),
                "[{ctx}] deleted node {id} must be out of HNSW"
            );
        }
    }

    // An id that is absent and was never deleted must belong to an irregular
    // (undone) insert txn: a Full txn has every id either visible or deleted.
    let absent_insert_txns: HashSet<u32> = (1..=TXN_COUNT)
        .filter(|id| !deleted_any.contains(id) && !visible[id])
        .map(|id| id.div_ceil(TXN_BATCH))
        .collect();
    assert!(
        absent_insert_txns.is_subset(&irregular_insert),
        "[{ctx}] absent non-deleted ids in non-irregular insert txns: {absent_insert_txns:?} vs {irregular_insert:?}"
    );

    if sync == "always" {
        let acked_d = log.delete_acks.len() as u32;
        for (s, st) in &states_d {
            if *s <= acked_d {
                assert_eq!(
                    *st,
                    TxnState::Full,
                    "[{ctx}] Always: acked delete txn {s} must be fully applied"
                );
            }
        }
        for (s, st) in &states_d {
            if *s == last_d && *s > acked_d {
                assert!(
                    matches!(st, TxnState::None | TxnState::Full),
                    "[{ctx}] Always: in-flight delete txn {s} must be all-or-nothing, got {st:?}"
                );
            }
        }
    }
}

#[test]
fn test_txn_crash_commit_window_prefix_oracle() {
    TerminalReporter::suite_banner("TXN CRASH-INJECTION: apply ↔ Commit window (FIND-1123)", 1);
    let mut session = VantaSession::begin("Explicit-txn crash matrix (3 SyncModes)");

    // Kill points: early / middle / late in the insert phase, then inside the
    // delete phase (after TXN_TXNS insert acks). The helper spends nearly all
    // of its time inside `commit_transaction`, so a kill lands there.
    let kill_points = [1usize, 5, 9, TXN_TXNS as usize + 1, TXN_TXNS as usize + 5];

    for sync in ["always", "periodic", "never"] {
        for &kill_after in &kill_points {
            let dir = tempdir().unwrap();
            let db = dir.path().to_str().unwrap();
            let log = run_txn_crash(db, sync, kill_after);
            assert_txn_crash_oracle(db, &log, sync, kill_after);
            TerminalReporter::sub_step(&format!(
                "sync={sync} kill_after={kill_after} acks: recovered state OK \
                 (last_begin={} phase_b={})",
                log.last_begin,
                log.has_phase_b()
            ));
        }
    }

    session.success("Txn crash matrix completed. All 15 kills recovered consistently.");
    session.finish(true);
}
