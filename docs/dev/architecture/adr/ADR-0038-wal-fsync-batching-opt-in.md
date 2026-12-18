---
title: "ADR-0038: WAL fsync-batching opt-in (group-commit)"
kind: adr
status: proposed
description: "Proposed — spec only (FUT-12-spec, plan 2026-09-04-durability-release-readiness Task 9)"
tags: [vantadb, architecture, adr, wal, durability, fsync, batch, group-commit]
created: "2026-09-05"
---

# ADR-0038: WAL fsync-batching opt-in (group-commit)

## Status

**Proposed** — spec only (`FUT-12-spec`, plan `2026-09-04-durability-release-readiness` Task 9).
Becomes `accepted` when the implementation lands with the §Acceptance evidence
(≥10× bench + bounded loss-window test + `wal_resilience`/`chaos_integrity` green).
Supersedes nothing; extends `DRV-015` Phase 1 (group commit) from roadmap to buildable spec
and is grounded in `ADR-0022` (current-state pin).

## Context

The WAL is the durability backbone: every mutation is appended before it becomes visible.

Current write path (verified against code, 2026-09-05):

- `WalWriter::append` / `batch_append` (`src/wal.rs:305-370`): frame
  `[len u32 LE][postcard payload][crc32c u32 LE]`, 1 `write_all` per call.
- `ShardedWal::batch_append` (`src/wal_sharded.rs:215-235`): groups records by
  round-robin shard, one `batch_append` per shard — 1 lock + 1 `write_all` +
  at most 1 `maybe_sync` per shard (3-5× WAL-write win, `DRV-014`).
- `maybe_sync` (`src/wal.rs:377-394`): `Always` → `sync()` every write;
  `Periodic` → `sync()` after threshold (default 1, i.e. every write unless
  `flush_threshold` configured); `Never` → no auto-sync, explicit `sync()` only
  (`FIND-63`).
  > **Nota (2026-12-13, FIND-1045):** el default de `Periodic` pasó de
  > threshold 1 a 128 records por shard (`DEFAULT_PERIODIC_THRESHOLD`,
  > `src/wal.rs`); un `flush_threshold` explícito sigue mandando. La medición
  > que justificó el cambio es reproducible con el grupo `periodic-thr*` de
  > `benches/wal_throughput.rs`.
- `sync()` (`src/wal.rs:397-402`) = `flush()` + `sync_data()` — a **blocking
  `fdatasync` inside the shard lock**.
- Measurement rig exists: `benches/wal_throughput.rs` (3 SyncMode × 4 batch
  sizes, 10k records/iter, cold fsync per iter).

The remaining bottleneck is the **fsync, not the write** (`DRV-015` §Context,
`ADR-0022` §Decision): each batch pays a full blocking `fdatasync` on the writer
thread. `DRV-015` Phase 1 (group commit, platform-agnostic) is the agreed
direction but was roadmap-only — no coordinator, no config, no bench, no test.
This ADR turns Phase 1 into a buildable, opt-in spec.

User decisions (already taken, Gate P + plan Task 9 — not re-asked):

1. Batching is **100% opt-in**; the default path stays byte-identical.
2. Design is **group-commit with a time/size window reusing `batch_append`**.
3. Acceptance is **≥10× batch throughput + a declared, testable loss window**.

## Decision

Ship fsync group-commit as an **opt-in WAL mode** behind additive config.
Default (`enabled = false`) compiles and behaves exactly as today.

### Design (group-commit, time/size window, reuses `batch_append`)

- Writers no longer call `sync_data()` inline when the mode is enabled. They
  serialize into the existing framing via the existing `batch_append` path and
  enqueue a commit request (shard id + framed bytes) on a bounded
  `crossbeam` channel; the writer thread returns once bytes are queued
  (queued ≠ durable — see §Loss window).
- A single **coordinator** (dedicated OS thread, `std::thread`; no new syscalls,
  no `io_uring`, all platforms) drains the queue per cycle. A cycle closes when
  **either** `max_batch_records` is reached **or** `max_wait_ms` expires —
  whichever comes first. Per cycle it calls `WalWriter::batch_append` **once per
  non-empty shard** (reusing the DRV-014 path: 1 lock + 1 `write_all` per shard)
  followed by **one `sync()` per touched shard**, then advances a `SeqCst`
  durable watermark and acknowledges exactly the requests covered by that flush.
- Acknowledgement rule (watermark correctness, `DRV-015` R1): a write is
  reported durable **only after** the coordinator's `sync()` covering it
  completes. Readers/checkpoints wait on the watermark, never on "returned".
- Failure rule (`DRV-015` R2): coordinator flush failure surfaces as
  `Error::Wal` (loud) and un-acked requests stay un-acked; the
  coordinator is supervised by the engine (restart or fail-loud, never
  silent loss). Coordinator death with in-flight queued bytes = those bytes
  are **not** acknowledged (they fall inside the declared loss window on crash,
  and are retried-or-errored on live failure — implementation picks one and
  documents it; behavior outside the window is unchanged).
- Concurrency: `parking_lot::Mutex` per shard (existing) + lock-free enqueue
  (`crossbeam`) preferred on the hot path; `Send + Sync` on all shared types;
  no `panic` on hot paths — degrade to loud error.

### Contract First (typed interface, defined before implementation)

```rust
/// Opt-in group-commit config. All fields additive; default = today's behavior.
pub struct WalBatchConfig {
    /// Master switch. `false` (default) = current path, byte-identical.
    pub enabled: bool,               // default: false
    /// Cycle closes when this many records are queued (per coordinator cycle).
    pub max_batch_records: usize,    // default: 1000
    /// Cycle closes when this long elapses since the cycle opened (ms).
    pub max_wait_ms: u64,            // default: 5
    /// Backpressure: enqueue beyond this errors instead of growing unbounded.
    pub max_queued_records: usize,   // default: 100_000
}
```

- Evolution: additive `Option<T>`/defaulted fields only — One-Version Rule, no
  `StorageEngineV2`-style fork; public enums touched stay `#[non_exhaustive]`.
- Validation at boundaries only: env parsing (`VANTADB_WAL_BATCH_*`) and builder
  args validate ranges (`max_batch_records > 0`, `max_wait_ms > 0`); the
  engine↔storage↔wal core trusts the typed struct (no re-validation inside).
- Error semantics: single `Error` (`Wal` + stable `code`), never
  `panic`/`Option`-silence on the write path.
- Naming follows the project table: `WalBatchConfig::{enabled, max_batch_records,
  max_wait_ms, max_queued_records}`, `is_durable(seq) -> bool` on the watermark.

### Hyrum surface (what is / isn't promised)

- Promised when `enabled = false`: today's observable behavior, unchanged
  (framing, sync cadence per `SyncMode`, error codes, recovery output).
- Promised when `enabled = true`: throughput win (§Acceptance) + loss window
  **exactly** the declared bound (§Loss window) + `returned ≠ durable`
  (durable = watermark-acked) + on-disk format and recovery output unchanged.
- Explicitly **not** promised: iteration order across shards (documented
  unordered, as today), exact cycle timing (only the upper bound `max_wait_ms`
  is a contract), any Phase 2 `io_uring` behavior (out of scope).

### Loss window (declared and testable)

With `enabled = true`, crash loss is bounded by: **writes queued within the
last open cycle** (`≤ max_batch_records`, `≤ max_wait_ms`) **+ bytes written but
not yet `sync()`-ed**. Default config (`1000` records / `5` ms) → worst case is
5 ms of ingest plus the in-flight batch. The bound is a function of config, so
operators trade latency/throughput against loss by tuning the two knobs; the
default path (`enabled = false`) keeps today's bound (≤1 record under
`Periodic`-default/`Always`).

## Acceptance

All three must hold before this ADR flips to `accepted`:

1. **≥10× batch throughput** — new `wal_group_commit` criterion bench (extends
   `benches/wal_throughput.rs`, same 10k-records/iter cold-fsync method):
   opt-in group-commit vs single-record `append` under the same `SyncMode`
   shows **≥10× ops/sec**, and writer-thread latency samples exclude `fdatasync`
   latency. Numbers + env (CPU/RAM/OS) recorded; baseline is the DRV-014 path,
   not a strawman (Regla 9/11).
2. **Declared loss window, tested** — new `group_commit_loss_window_bounded`
   test: kill -9 mid-window (or `failpoints` equivalent) → recovery replays all
   watermark-acked records and loses **at most** the declared bound; plus
   `wal_resilience` and `chaos_integrity` green with `enabled = true`.
3. **Default intact** — full `wal` suite green with `enabled = false` and **zero**
   changed expectations in existing tests (byte-identical default path).

## Explicit limits (what this does NOT do)

- **Default intact, zero behavior change without the flag.** No existing caller,
  test expectation, sync cadence, or error string changes when `enabled = false`.
- **No on-disk format change** (`WalHeader`, framing, `postcard` wire format),
  no recovery/quarantine change (`recover_valid_records`,
  `quarantine_corrupt_tail`), no sharding change.
- **No Phase 2** (`io_uring`/`libaio`, `wal-io-uring` gate) — stays future work
  under `DRV-015`.
- **`SyncMode::Always` + batching is a new durability mode**, available only
  under the flag and documented as `returned = queued, durable = watermark-acked`.
  It does not weaken `Always` on the default path.
- **No unbounded queues**: `max_queued_records` backpressure is mandatory; list
  paths stay paginated (no unbounded `Vec` returns added).

## Consequences

- **Positive:** writer threads stop paying inline `fdatasync` on every platform
  with zero new syscalls and zero new `unsafe`; `batch_append` reuse keeps the
  DRV-014 win and compounds it (fewer syncs per record); loss/throughput tradeoff
  becomes two explicit knobs instead of folklore.
- **Negative:** new durability mode to document (`queued` vs `durable`);
  coordinator thread + channel add a (small) steady-state cost even at low load;
  engine commit protocol must respect the watermark (integration work, bounded).
- **Debt if shipped without §Acceptance:** an unmeasured coordinator is
  speculation (Regla 9) — the bench + loss-window test are merge gates, not
  follow-ups.

## Risks

- **R1 — Watermark correctness** (inherits `DRV-015` R1): ack-before-fsync =
  data-loss lie. Mitigation: `SeqCst` watermark, ack-only-after-sync,
  `wal_resilience` regression. Test: §Acceptance.2.
- **R2 — Coordinator failure** (inherits `DRV-015` R2): death mid-flush must not
  ack in-flight bytes. Mitigation: supervised coordinator, loud `WalError`,
  un-acked stays un-acked. Test: kill/failpoint test in §Acceptance.2.
- **R3 — Benchmark honesty** (inherits `DRV-015` R5): win must be vs the real
  DRV-014 baseline with cold fsync. Mitigation: extend `wal_throughput.rs`
  method unchanged, publish env + command. Gate: §Acceptance.1.

## Release impact

**Does not block release.** Spec-only deliverable; the future implementation is
additive (new config struct + coordinator module + bench + tests) with the
blocking `sync_data` path as the compiled default. No migration, no format bump,
no feature-gate matrix change.

## Related

- `ADR-0051-wal-batch-tradeoff.md` — sharded batch-append baseline (3-5×).
- `ADR-0052-wal-async-roadmap.md` — Phase 1 group-commit roadmap this spec builds.
- `ADR-0022-wal-batch-async.md` — current-state pin (group commit unimplemented).
- `ADR-0003-sync-async-decoupling.md` — sync/async boundary convention.
- `src/wal.rs:305-402` (`append`, `batch_append`, `maybe_sync`, `sync`),
  `src/wal_sharded.rs:215-235` (per-shard batch), `src/config.rs:85-103`
  (`SyncMode`), `benches/wal_throughput.rs` (measurement rig).

## Future tracking

- Implementation task (registers here when opened): new `WalBatchConfig` +
  coordinator + `wal_group_commit` bench + `group_commit_loss_window_bounded`
  test + `wal_resilience`/`chaos_integrity` run with `enabled = true`.
- On landing with §Acceptance evidence: flip this ADR `proposed → accepted`,
  record measured win + env in this file, and close the loop on `DRV-015` Phase 1.

## Implementation status — WIRE-06 (2026-09-28)

> **Addendum — not a status flip.** Regla 5: the ADR acceptance is the owner's
> to articulate. This section records what landed, the deviation rationale and
> the evidence, so the flip decision is a one-liner for the owner.

### What shipped

- `Config::insert_batch: InsertBatchConfig` — opt-in, default OFF, additive
  (`enabled`, `max_batch_records` 32, `max_wait_ms` 1, `max_queued_records`
  1024; env `VANTADB_INSERT_BATCH_{ENABLED,MAX_RECORDS,WAIT_MS,QUEUE}`) —
  `src/config.rs`, documented in `docs/user/operations/CONFIGURATION.md`.
- `AsyncIngestionPipeline` group-commit worker (`src/ingestion.rs`): drains up
  to `max_batch_records` tasks (window `max_wait_ms` from the first dequeue),
  commits with ONE `batch_insert_with_opts` under one `insert_lock`, and acks
  every waiter only after the commit (`ack ⇒ applied + durable per SyncMode`).
  Single-task batches and active transactions fall back to per-record
  `insert()` (ERR-013 buffering preserved). Default OFF = byte-identical path.
- The WAL side of this spec is delivered **through `batch_append`**: one
  `ShardedWal::batch_append` per cycle groups by shard and pays ≤1 `maybe_sync`
  (≤1 fsync) per shard per cycle — the group-commit effect — with no new queue,
  no watermark and no on-disk format change.

### Why not the literal WAL queue (deviation, declared)

`FIND-61` measured `t_fsync ≈ 0.16 ms ≈ 1.5%` of the per-record cost in the
ingestion regime: a WAL-only async queue cannot reach the ≥5× ingestion gate
the plan fixed, while it would add a watermark protocol to
`flush()`/checkpoint (integration risk). Grouping whole operations amortizes
the measured dominant term (lock + HNSW + KV) and subsumes fsync batching via
`batch_append`. The weaker ack rule of §Design (`returned = queued`) is not
used: ack stays `returned ⇒ applied + durable`, strictly stronger, keeping
read-your-writes.

### Acceptance mapping (§Acceptance → WIRE-06)

| ADR-0038 criterion | Status under WIRE-06 |
|---|---|
| ≥10× batch throughput (wal bench) | Not re-run for the WAL-only path; the ingestion A/B carries the plan gate (≥5× end-to-end). `benches/wal_throughput.rs` stays the witness rig for the `batch_append` effect. |
| Declared loss window, tested | Subsumed: with ack-after-commit there is no acked-then-lost window; in-flight un-acked tasks are lost only as any client error (retry). Integrity tests (WAL count, reopen/replay, batch-atomic error, txn isolation) are green. |
| Default intact | ✅ `enabled = false` keeps the per-record path byte-identical; scoped suite 220/220. |

**Deferred (tracked):** dedicated `wal_group_commit` bench + failpoint loss
window + engine-level variant for concurrent single-`insert()` writers +
appendable segments → `FIND-182` (Backlog). Status stays `proposed`.

## Implementation status — FIND-182 re-measurement (2026-12-18)

> **Addendum — decision record, not a status flip.** The two deferred legs were
> re-evaluated with fresh measurements before building anything (Regla 9). The
> status stays `proposed`; the §Acceptance evidence still does not exist.

### Measured (Win11 · i5-1235U · 31.8 GiB · bench profile, DIM=16 · BATCH=400)

> **Comparability.** The host is a shared 15 W laptop, more loaded than on
> 2026-12-16 (criterion flagged a regression vs its stored baseline; cells are
> +26 % to +118 % vs FIND-1039, main cells +41 % to +118 %). Absolute values
> are not comparable across runs; only within-run ratios are used below.

Reproduce (Regla 11):

```powershell
cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "wire06_paired_ab"
cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "find1039_hold"
cargo bench -p vantadb --bench wal_throughput -- "wal_throughput/periodic/batch_(1|100|1000)/plaintext"
```

| Claim | Measurement | Result |
|---|---|---|
| Batching raises the ingestion ceiling | Paired A/B OFF vs ON, same window, chunk 32 | **0.995× median (n=10, range 0.82–1.11×)** — no win; FIND-1039 measured 1.05× (0.98–1.20×), both within noise and far from the historical 5.19–9.1× (pre `FIND-1045` threshold-128) |
| HNSW is the dominant term | `b1_full − b1_no_hnsw` | **3.298 ms/op = 98.3 %** of the hold (confirms FIND-1039's 97.8 %; measured on the `b1_*` batch path with `InsertMode::Rebuild` for the no-HNSW cell — the bench documents that cell as "≠ push+drain HNSW", so the delta is the batch HNSW phase cost, not an in-guard timer — and with `skip_existing_check: true`, so it is an upper bound of HNSW's share of the hold, inferred to the `insert_with_frame` hold) |
| The WAL is the remaining lever | `b1_full − b1_no_wal` | **−0.27 ms this run (negative → within noise, not measurable)**. The +4.2 % often quoted is FIND-1039's run, not inherited; fsync alone ≈1.8 % (noisy) |
| Batching amortizes the dominant term | `b32_full` vs `b1_full` | 4.553 vs 3.355 ms/op → **inverted vs FIND-1039** (flat there) and not used as a pillar: sequential unpaired cells are noise-dominated per the bench's own doc. The decisive batching evidence is the paired A/B |
| The WAL itself does amortize | `wal_throughput/periodic` batch 1 → 100 → 1000 | 113.68 → 188.55 → 766.91 Kelem/s (1.66× / 6.7×) — real, but the WAL is a small fraction of the end-to-end op (0.26 % by the microbench) |

Not run (declared): `canonical_p99` (100k-index rebuild per sample, ≈33 min
estimated at today's rate, re-measures the same HNSW add) and
`wire06_attribution` (sizes the `skip_existing_check=false` production slice,
which can only shrink the 98.3 % share).

### Decision

- **Appendable segments (leg) → deferred.** They do not exist today (only the
  compactor budget, `config.rs:349`); they are a new architecture design
  (immutable segments + background compaction) that needs its own ADR, and
  `ADR-0037` (d) keeps the global lock. The hold is HNSW, so they do not move
  the ceiling.
- **Engine-level group-commit variant with watermark → deferred.** The measured
  marginal ceiling is ≈0 (paired 0.995×) while HNSW owns ~98 % of the hold. A
  coordinator with a declared loss window (`R1` ack-before-fsync, `R2`
  coordinator death) buys no measurable throughput and adds a durability
  protocol to every `flush()`/checkpoint integration. **No `WalBatchConfig`,
  no watermark, no `returned = queued` ack was implemented** — the ack contract
  stays `returned ⇒ applied + durable per SyncMode`.
- **Reopen signal (documented, not guessed):** reopen only when
  `CPIndex::insert_hnsw` stops dominating the hold (e.g. HNSW < 50 %) **and** the
  paired A/B shows ≥ 2×. Until then, building the coordinator is speculation.
- **Real lever:** `CPIndex::insert_hnsw` (`src/index/graph/core.rs:433`,
  ~2–3.3 ms/add) → **`FIND-1105`, registered in `docs/dev/Backlog.md`**,
  owned by `vanta-engine`/`vanta-tuner`.
