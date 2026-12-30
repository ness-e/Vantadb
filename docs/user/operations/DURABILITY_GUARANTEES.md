---
title: Durability Guarantees
kind: runbook
status: active
description: "What happens when the power goes out, the process crashes, or the disk corrupts — and what VantaDB promises in each scenario"
tags: [vantadb, operations]
---

# Durability Guarantees

> What happens when the power goes out, the process crashes, or the disk
> corrupts — and what VantaDB promises in each scenario.

---

## 1. Overview

VantaDB is an embedded database, not a client-server DBMS. Durability is
achieved through a **layered architecture** where each component handles a
specific failure mode:

| Layer | Role | Durability mechanism |
|---|---|---|
| **WAL** (`vanta.shard{0..N-1}.wal`) | Ordered journal of every mutation (round-robin across N shards) | CRC32C per record, sort-based multi-shard replay, optional per-write `fsync` |
| **Backend KV** (Fjall) | Relational fields, metadata, internal indexes | Fjall's own journal (LSM crash consistency), `PersistMode::SyncAll` on flush |
| **Vector store** (`vector_store.vanta`) | Dense vector storage (mmap) | `msync` on flush, atomic RCU rename |
| **HNSW index** (`vector_index.bin`) | In-memory vector index | Atomic RCU persist to `.bin` on flush |

The write path is: **WAL first, then data, then indexes**. If the process
crashes mid-write, the WAL contains the mutation and replay restores it.

---

## 2. Write Path

Every mutation (insert, update, delete) follows this exact order:

```
1. ShardedWal.append(record)   → vanta.shard{idx}.wal  (round-robin)
2. append_to_vstore(node)      → vector_store.vanta  (mmap)
3. backend.put(relational)     → Fjall keyspace
4. hnsw.add(node)              → HNSW in-memory index
```

All four steps must succeed for the mutation to be considered committed.
If step 1 fails (e.g. disk full), the mutation is rejected at the
application level — no partial state is written.

The WAL record carries a **CRC32C checksum** of its serialized payload.
In `SyncMode::Always`, an `fdatasync` is issued after every `append()`.
In `Periodic` mode (default), the OS page cache batches writes.

---

## 3. Flush & Checkpoint

`flush()` is the explicit durability barrier. It persists everything to
stable storage:

```
flush()
  ├── backend.flush()           ⟵ Fjall PersistMode::SyncAll (fdatasync)
  ├── vfile.flush()             ⟵ msync vector_store.vanta
  ├── read WAL record_count
  ├── save checkpoint_seq       ⟵ backend internal metadata
  ├── backend.flush()           ⟵ ensure checkpoint_seq survives
  └── save_vector_index()       ⟵ HNSW → vector_index.bin (RCU atomic rename)
```

At the end of a successful `flush()`, the system guarantees:

- All relational data is in the KV backend (Fjall SSTs)
- All vectors are in `vector_store.vanta` (flushed from mmap)
- The HNSW index is on disk as `vector_index.bin`
- `checkpoint_seq` records how many WAL entries are already flushed

### checkpoint_seq

Stored in the backend's internal metadata (`BackendPartition::InternalMetadata`,
key `b"checkpoint_seq"`). It records the **total number of WAL records** that
have been fully flushed across all shards. During crash recovery, the engine
splits `checkpoint_seq` into per-shard skip counts:

```
full_rounds = checkpoint_seq / N
remainder   = checkpoint_seq % N

Shard 0: skip first (full_rounds + (0 < remainder ? 1 : 0)) records
Shard 1: skip first (full_rounds + (1 < remainder ? 1 : 0)) records
...
```

WAL records whose global sequence number is ≤ `checkpoint_seq` are skipped —
they're already in the backend.

If `checkpoint_seq` is missing or corrupt, it defaults to `0`, causing a
_full_ WAL replay (safe but slower).

---

## 4. Crash Recovery

When `VantaDB::open()` is called after an unclean shutdown:

```
open()
  ├── acquire file lock         ⟵ .vanta.lock (exclusive for writers)
  ├── open KV backend           ⟵ Fjall crash-recovery (automatic)
  ├── load HNSW from disk       ⟵ vector_index.bin
  │   └── if missing/corrupt → rebuild from VantaFile scan
  ├── read checkpoint_seq
  ├── for each shard 0..N-1:
  │     open vanta.shard{idx}.wal
  │     read all records, compute global_seq = idx + N * local_pos
  │     skip if global_seq ≤ checkpoint_seq
  ├── sort surviving records by global_seq
  ├── replay in order:
  │     Insert → write VantaFile + HNSW add
  │     Update → write VantaFile + HNSW add
  │     Delete → tombstone VantaFile header
  ├── log replay count + duration
  └── open fresh ShardedWal
```

### Idempotency

WAL replay is **idempotent**. Replaying the same record twice produces the
same state as replaying it once:

- **VantaFile** writes use the same node ID; overwriting is safe.
- **HNSW** `add()` is idempotent for the same node.
- **Fjall** deduplicates via LSM merge.

This is validated by `test_wal_replay_idempotence` in
`tests/durability_recovery.rs`.

---

## 5. Guarantees Table

### ✅ What VantaDB Guarantees

| Guarantee | Detail | Evidence |
|---|---|---|
| **No partial writes** | Every WAL record has CRC32C. Incomplete trailing records are truncated on next open. | `src/wal.rs` scan-forward |
| **Crash consistency** | After any number of crashes (including SIGKILL), the database opens without corruption and contains all committed data. | 200+ crash injection iterations |
| **Idempotent recovery** | Reopening the same database multiple times produces identical state. | `test_wal_replay_idempotence` |
| **Atomic checkpoint** | `checkpoint_seq` is persisted after data. If crash occurs mid-flush, WAL replay covers the gap. | `src/storage/engine/maintenance.rs` (`flush`) |
| **Graceful shutdown** | SIGTERM and Ctrl+C flush all pending data before exit. | `src/cli_server.rs` |
| **Multi-process isolation** | Exclusive `.vanta.lock` prevents concurrent write access. | `src/storage/engine/init.rs:262-305` (`acquire_db_lock` / `.vanta.lock`) |
| **Middle corruption recovery** | If WAL is partially corrupt, Scan-Forward skips corrupt bytes and recovers subsequent records. | `test_wal_middle_corruption_auto_healing` |
| **Cross-shard hole = abort** | A truncated shard tail that breaks the round-robin shape fails `open()` before anything is applied (non-destructive); recovery never replays the union across a detectable hole. Salvage to the coherent prefix is opt-in (`vanta-cli wal salvage`, quarantined). Tail losses that stay inside the round-robin envelope replay short — pinned limitation (§6.8). | §6.8; `test_find1052_*` in `src/wal_sharded.rs` |
| **CRC corruption detection** | Selective CRC corruption discards only the corrupt record; adjacent records survive. | `test_wal_selective_crc_corruption_recovery` |
| **WAL compaction safety** | `compact_wal()` flushes all data before re-opening the WAL shard files; the re-open keeps the history (`test_rotate_all_reopens_files`). | `src/wal_sharded.rs` (`rotate_all`) |
| **WAL segment rotation** | A shard file that reaches 256 MiB is archived as `<shard>.wal.<millis>` and replayed on recovery; a fresh segment starts at the same path. | `src/wal.rs` (`try_auto_rotate`, `max_segment_size`) |
| **HNSW index recovery** | If `vector_index.bin` is missing or corrupt, HNSW is rebuilt from `vector_store.vanta`. | `src/storage/engine/init.rs` (rebuild HNSW from `vector_store.vanta`) |

### ❌ What VantaDB Does NOT Guarantee

| Non-guarantee | Reason | Mitigation |
|---|---|---|
| **Point-in-time recovery** | No snapshot or incremental backup API exists yet. | Manual filesystem-level snapshots (EBS, ZFS, btrfs). |
| **Replication** | VantaDB is embedded; no primary/replica WAL shipping. | Backup `vanta.wal` + data directory externally. |
| **Cross-region durability** | All data is local to the filesystem. | Use volume replication (e.g. EBS Multi-AZ). |
| **Zero data loss on `SyncMode::Periodic`** | OS page cache may lose the last few writes on power loss. | Use `SyncMode::Always` for maximum durability. |
| **WAL retention / pruning** | Rotated segments (`vanta.shard*.wal.<millis>`) are never deleted, and `compact_wal()` does not archive or truncate them — WAL disk usage grows with write history. | There is no built-in retention and no online pruning: recovery recomputes the checkpoint offsets from the files present, so a deleted segment shifts every later offset. Reclaim disk only offline after a clean shutdown (everything is already in the backend), never while the engine is running. |

---

## 6. Failure Scenarios

### 6.1 Process crash (SIGKILL, segfault, panic)

| State at crash | Outcome |
|---|---|
| During WAL append | Incomplete record truncated on next open via auto-healing. No committed data lost. |
| After WAL append, before backend write | WAL replay restores the mutation. |
| During `flush()` checkpoint_seq write | `checkpoint_seq` may be stale; WAL replay redundantly re-applies already-flushed records. Idempotent — no corruption. |
| During HNSW persist | `vector_index.bin` may be incomplete. On next open, HNSW is rebuilt from VantaFile. |

### 6.2 Power loss

- Behavior identical to SIGKILL, except OS page cache contents are lost.
- Writes acknowledged before the last `fsync()` survive.
- Writes in `SyncMode::Periodic` that were in the OS page cache but not yet
  `fsync`ed are lost. **This is the trade-off for throughput.**
- Use `SyncMode::Always` for power-loss resilience at the cost of 10-100x
  slower writes.

### 6.3 Disk full

- WAL `append()` returns `IoError`. The mutation is rejected.
- Existing data is intact. The database can still be opened read-only.
- Free disk space and retry. `compact_wal()` does **not** reclaim WAL bytes — it re-opens the same segments and resets `checkpoint_seq` to `0` (the next recovery replays the whole WAL).

### 6.4 WAL file deleted externally

- If a `vanta.shard{idx}.wal` file is deleted while the database is closed,
  all data that was **flushed** (backend + HNSW) survives; data that was
  only in the WAL is lost — but _how_ depends on which shard: deleting a
  _non-final_ shard **with no rotated siblings** aborts `open()` whenever
  a later shard still holds a record (its count reads as 0 — at least two
  below the maximum when the maximum is ≥2, otherwise a break in the
  non-increasing order: `[1,1,1]` minus `shard0` → `[0,1,1]` aborts). It
  is absorbed into the envelope, replaying short, only when its count
  reads 0, every shard after the deleted one is empty, **and** no
  surviving shard holds ≥2 records (`[1,1,0]` minus `shard1` → `[1,0,0]`).
  A shard that has rotated keeps `.wal.<millis>` siblings, so deleting
  only the live segment leaves a non-zero count and the shape can stay
  coherent: `[2,2,1]` with `shard1` = rotation(1) + live(1) → delete the
  live segment → `[2,1,1]`, absorbed, losing `shard1`'s newest record.
  Deleting the _highest-index_ shard
  file no longer shrinks the resolved shard count when the `.shards`
  sidecar exists (FIND-1121): the guard aborts on the hole (or absorbs
  it inside the round-robin envelope, §6.8). A legacy WAL
  with no sidecar still shrinks (down to replay being skipped entirely at
  `N = 1`). See §6.8 for the full policy and limitations.
- If a shard is deleted while the database is open, the engine continues writing
  to it (the file handle is still valid on most OSes). On close and reopen, the
  file is gone, and unflushed data is lost.

### 6.5 WAL file corruption

| Corruption type | Outcome |
|---|---|
| Trailing bytes (incomplete write) | Truncated to last valid record. |
| Middle bytes (garbage) | Scan-Forward skips garbage; subsequent records recovered. |
| CRC mismatch on single record | Only that record is discarded. |
| Magic/version mismatch | `IncompatibleFormat` error. Requires WAL deletion or restore from backup. |

### 6.6 External file truncation (mmap SIGBUS)

- Unix only. If `vector_store.vanta` is truncated by another process, a
  `SIGBUS` signal is raised.
- VantaDB installs a SIGBUS handler that sets an atomic flag. The application
  can detect this via `capabilities()` or operational metrics.
- The database should be closed and restored from backup.

### 6.7 Simultaneous process open

- The second process fails with `DatabaseBusy` error. Exclusive file lock
  (`try_lock_exclusive`) prevents concurrent write access from multiple
  processes.
- Multiple read-only processes can open simultaneously (shared lock).

### 6.8 Cross-shard truncated tail (recovery is all-or-nothing)

With `wal_shards > 1`, records are distributed round-robin and replay
reconstructs the global order as `global_seq = shard + N * local_pos`. If one
shard lost records from its tail (external truncation, torn rotation), the
surviving shards' records no longer line up: replaying the union would
silently displace every later `global_seq`. Within the resolved shard set
(the largest layout any evidence supports, sidecar included), recovery
therefore **never replays after a detectable hole**. The decided policy
(FIND-1052) is:

- **Default: abort, fail-closed, non-destructive.** `open()` counts the
  durable records per shard and validates the round-robin shape
  (`verify_shard_counts`, `src/wal_sharded.rs`). An incoherent shape fails
  the open with an error naming the shard counts that break the shape —
  before anything is applied, and without modifying any WAL file. Fix the
  cause (restore the file, or salvage below) and open again.
- **Opt-in salvage, never automatic.** `vanta-cli wal salvage` (preview with
  `--dry-run` first, on a copy) truncates every shard to the largest
  coherent prefix and quarantines the discarded tail next to each shard
  (`vanta.shard{idx}.wal.salvage`, numbered `.1`, `.2`… on collision)
  instead of deleting it. The discarded records are named explicitly in
  the preview. Salvage is the operator's deliberate decision to accept
  that loss — `open()` never runs it on its own.
- **Known limitation — losses inside the round-robin envelope.** The guard
  only sees the envelope: counts must be non-increasing and each within
  one of the maximum. Any tail loss that stays inside that envelope is
  indistinguishable from a shorter coherent WAL and replays silently
  short — not only the newest record (`[5, 4] → [4, 4]` when the newest
  record lives in shard 0, `[5, 4] → [4, 3]`, or `[2, 2, 2] → [2, 1, 1]`
  losing the two newest records). A hole is detected — and aborts — only when
  it pushes a shard at least two below the maximum or breaks the
  non-increasing order. Pinned by `test_find1052_*` and
  `test_verify_shard_counts_shapes` in `src/wal_sharded.rs`; tightening
  this needs an external anchor (e.g. a
  per-shard record count in the sidecar), i.e. a format change made
  deliberately, not a test tweak.
- **Known limitation — the highest-index shard file deleted (no sidecar).**
  The resolved shard count is the largest layout the evidence supports
  (FIND-1121): a monolithic `vanta.wal` resolves to `1`; otherwise the
  maximum of the `.shards` sidecar and the files present
  (`detect_shard_count`); otherwise the configured default. When the
  sidecar exists, deleting the last shard file therefore no longer shrinks
  the resolved set: the guard aborts on the hole (or absorbs it into the
  envelope, as above) instead of replaying the union over a reduced `N`
  with displaced `global_seq`. A **legacy WAL with no sidecar** still
  derives `N` from the files present: with `N ≥ 3 → N−1 ≥ 2` the guard
  validates a smaller, self-consistent layout and replay runs with
  `global_seq` computed over the reduced `N`; collapsing to `N = 1`
  (e.g. only `shard0` left) skips replay entirely (`vanta.wal` does not
  exist) and orphans `shard0`'s uncheckpointed tail. Deleting a
  _non-final_ shard file **with records and no rotated siblings** is
  caught whenever a later shard still holds a record (its count reads as
  0 and the shape breaks — even with ≤1 record per shard, `[1,1,1]` −
  `shard0` → `[0,1,1]`; only when its count reads 0, every shard after it
  is empty, and no surviving shard holds ≥2 records does the envelope
  absorb it: `[1,1,0]` − `shard1` → `[1,0,0]`). A rotated shard keeps
  `.wal.<millis>` siblings, so deleting only its live segment leaves a
  non-zero count: `[2,2,1]` with `shard1` = rotation(1) + live(1) →
  delete the live segment → `[2,1,1]`, absorbed, losing `shard1`'s
  newest record. Pinned by
  `test_find1052_detect_shard_count_shrinks_when_highest_shard_deleted`
  (the inference itself, unchanged),
  `test_find1121_sidecar_keeps_n_when_the_highest_shard_is_deleted`
  (resolution + abort) and
  `test_find1121_stale_low_sidecar_does_not_orphan_shard_files`; a
  corrupt sidecar is ignored and falls back to the inference
  (`test_find1121_corrupt_sidecar_falls_back_to_inference`).
- **`checkpoint_seq` interaction.** Salvage can discard records on both
  sides of the checkpoint. Those below it are already in the backend
  ("flushed"), so recovery stays consistent; those above it are net loss —
  they were never applied anywhere. The coherent prefix is computed over
  durable WAL counts, so after a salvage the checkpoint may overstate
  what the WAL still holds. Never salvage a WAL whose backend you intend
  to discard without understanding that the salvaged tail is gone from
  the journal.

### 6.9 Read-only opens never replay the WAL

A read-only open serves the **checkpointed** state: `init_wal` opens no
writer and `recover_state` skips the replay, because replaying writes the
backend, the vector store and the HNSW graph, and a read-only handle opens
all three without a write surface. A durable WAL record written after the
last checkpoint is therefore **invisible** to a read-only handle until a
writable open replays it. The certificate verification path
([CERTIFIED_DELETE](../../api/CERTIFIED_DELETE.md) § Durability) depends on
this: a cross-process verification needs the purge flushed before the
writer exits. Pinned by `read_only_open_does_not_replay_wal_records`
(`src/storage/engine/init.rs`): the un-checkpointed record is invisible
read-only, the WAL is left byte-identical, and a writable open applies it.

---

## 7. Configuration Trade-offs

### SyncMode

| Mode | Behavior | Write throughput | Max data loss on power loss |
|---|---|---|---|
| `Always` | `fdatasync` per WAL append | ~50-200 writes/s | 0 — every write is on disk |
| `Periodic` (default) | Syncs every N appended records (`flush_threshold`; default 128 per shard) | ~30,000 writes/s (measured on dev host; hardware-dependent) | Up to 127 unsynced records per shard (≤127 × `wal_shards` ≈ 508 by default) |
| `Never` | No explicit sync | ~50,000+ writes/s | Entire WAL since last OS sync |

### flush_threshold

Default: `None`, which means **128 records per shard** in `Periodic` mode
(no timer exists — the cadence is a record count, FIND-1045). Setting it to
`1` restores the zero-extra-loss window (fsync per append, like `Always`);
raising it widens the crash-loss window (up to `threshold - 1` unsynced
records per shard, ≤(threshold-1) × `wal_shards` across the sharded WAL)
in exchange for throughput. Note the same field also drives the index
auto-flush cadence — choose it for the WAL window you actually want.

### Compact WAL

`compact_wal()` flushes, resets `checkpoint_seq` to `0`, re-opens the WAL
shard files (same paths, history kept) and compacts the backend. Nothing is
archived or truncated, and no segment is freed: the only WAL bytes it reclaims
are the deleted nodes' payloads it physically erases (`redact_erased`,
FIND-343). Scheduling it periodically does not reclaim disk, and the checkpoint
reset makes the next recovery replay the **full** WAL rather than a shorter one.
Segment size is bounded by automatic rotation at 256 MiB per shard, and rotated
segments are kept forever (see §5, "WAL retention / pruning").

---

## 8. Backup Recommendations

### Minimal (no backup tooling)

```
cp -r /path/to/vantadb/ /backup/location/
```

Copy the entire data directory while the database is closed, or use
filesystem snapshots (ZFS, btrfs, LVM) for point-in-time consistency.

### With rotated segments

Automatic rotation already leaves `vanta.shard*.wal.<millis>` segments in the
data directory (256 MiB per shard, `src/wal.rs::try_auto_rotate`). They are part
of the journal and recovery replays them, so any backup that includes the data
directory includes them. `compact_wal()` does not create archives; do not move
or delete those segments — recovery recomputes the checkpoint offsets from the
files present.

```
# 1. Flush so checkpoint_seq covers every record written so far
db.flush()

# 2. Copy data directory (atomically if possible)
cp -r /path/to/vantadb/ /backup/location/
```

### Testing backups

Always verify a backup by opening it in a separate process:

```
Client("/backup/location/vantadb", read_only=True)
```

If it opens and queries return expected data, the backup is valid.

### What to include in a backup

| File | Required? | Notes |
|---|---|---|
| `vanta.shard{0..N-1}.wal` | Yes | Current WAL shard files (unflushed mutations). N = `wal_shards` config. |
| `vector_store.vanta` | Yes | Vector data (mmap) |
| `vector_index.bin` | Optional | Rebuilt on open if missing |
| `internal.db/` | Yes | Fjall LSM tree (relational data) |
| `vanta.wal.*` (rotated) | Recommended | Segments from automatic 256 MiB rotation; recovery replays them |
| `.vanta.lock` | No | Created on open |

---

## 9. Verified By

| Test suite | Location |
|---|---|
| Crash injection (SIGKILL) | `tests/storage/crash_injection.rs` |
| WAL corruption auto-healing | `tests/storage/wal_resilience.rs` |
| Fjall + WAL durability recovery | `tests/durability_recovery.rs` |
| Graceful shutdown | `vantadb-python/tests/` (server E2E tests) |
| Chaos testing (failpoints) | `tests/storage/chaos_integrity.rs` |
