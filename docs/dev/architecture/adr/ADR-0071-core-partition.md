---
title: "ADR-0071: Core partition evaluation — cut criteria, measured coupling, and options"
kind: adr
status: proposed
description: "Evaluates a future partition of the vantadb core into crates: measures the 298-file src/ (one crate, one workspace edge, scope-dependent graph clusters, a red acyclic gate whose first reported cycle varies), fixes seven cut criteria, prices six options, and recommends keeping one crate through 1.0 with an ordered post-1.0 re-evaluation. No code moves; the owner decides."
tags: [vantadb, architecture, adr, core, partition, crate-boundary]
---

# ADR-0071: Core partition evaluation

> **PROPOSED — the owner decides (Regla 5, `AGENTS.md`).** This ADR records the
> evidence and a recommendation; it does not decide the partition. The IA articulates
> nothing on the owner's behalf: §Decision outcome is a proposal.
>
> **Prerequisite: post-1.0 (evaluation only).** This ADR moves **zero code**: no
> change under `src/` (plan `2026-12-21-batch-01-prioridad-alta.md`, row CORE-03:
> "solo evaluación + ADR, NO mover código pre-1.0"). Row origin: `CORE-03` in
> `docs/dev/Backlog.md` (surface-reduction analysis, 2026-10-08 §2).

## Context and problem statement

The VantaDB core is `src/` inside the root crate `vantadb` (v0.10.0): one publishable
crate, 27 features, and 74 top-level `mod` declarations in `src/lib.rs`. It has grown
to the point where the Backlog asks whether it should be partitioned into several
crates. The question is not aesthetic: a partition changes who can depend on what,
what is versioned together, and what a build must recompile.

The row's figures were stale (measured 2026-11-27). Re-measured 2026-12-22:

| Metric | Row says | Measured now | Command |
|---|---|---|---|
| Rust files in `src/` | 268 | **298** | `(Get-ChildItem src -Recurse -File -Filter *.rs).Count` |
| `src/config.rs` | 99 KB | **176 742 B / 4 313 L** | `(Get-Item src/config.rs).Length` |
| `src/sdk/api/memory.rs` | 111 KB | **320 597 B / 7 285 L** | `(Get-Item src/sdk/api/memory.rs).Length` |
| Numbered ADRs | 69 | **71 before this ADR, 72 after** (README counts 72 entries before incl. `DECISIONS-NOT-TAKEN`, 73 after) | `(Get-ChildItem docs/dev/architecture/adr -File -Filter 'ADR-*.md').Count` |
| No partition ADR | (claim) | **holds** (measured before writing this ADR) | `rg -il "partici" docs/dev/architecture/adr` → 3 files (ADR-0055, ADR-0057, ADR-0070), all foreign prose; `rg -c "CORE-03" docs/dev/architecture` → 0 |

Whole-core size, same date: **298 files · 7 514 412 B · 195 090 lines** (`Get-Content`
line count over every `src/**/*.rs`).

### Why a partition is on the table

- **God files** (total lines, `(Get-Content <file>).Count`): `sdk/api/memory.rs`
  7 285 L, `wal.rs` 4 910 L, `config.rs` 4 313 L, `executor.rs` 3 450 L, `llm.rs`
  2 517 L, `crypto.rs` 2 482 L, `planner.rs` 2 230 L, `wal_sharded.rs` 2 161 L.
- **Graph fragmentation.** On the repo-wide graph, `src` appears in **6 Leiden
  clusters, cohesion 0.6151–0.7445** (`codebase-memory-mcp_get_architecture
  aspects=[clusters]`, no path scope, 2026-12-22). Path-scoped (`path=src`) the same
  tool reports **12 clusters, cohesion 0.5592–0.8755**: the number depends on the
  scope, which is itself evidence that clusters are not a partition frontier (O7).
  ADR-0035 measured 0.5237–0.7107 on 2026-08-30 and decided to document, not
  consolidate.
- **The acyclic gate is red, and its first reported cycle is not stable.**
  `cargo modules dependencies -p vantadb --lib --acyclic` → **exit 1** on every run,
  but the cycle it names first varies between runs: observed
  `alloc::vec::Vec ↔ vantadb::vec::Vec::zeroize` (`impl Zeroize for Vec<u8>`,
  `src/crypto.rs:176`), `vantadb::crypto::Zeroizing ↔ Zeroizing::new`, and
  `vantadb::crypto::registry::Artifact ↔ Artifact::code`. All observed ones are the
  item-level artefact class (`new() -> Self` / impl on a foreign type) already signed
  for `GraphAccumulator` in `BOUNDARIES.md:96-110`; none is a module-level
  architectural cycle, and the tool stops at the first one so the whole graph is
  never printed.
- **Recompiles.** 27 feature keys; each distinct `--features` combination recompiles the
  dependency graph into a new fingerprint (`pipeline-run.md` §CUPOS POR RECURSO).

### What already constrains the answer

| Source | What it already decided |
|---|---|
| [`BOUNDARIES.md`](../BOUNDARIES.md) | "Physical reorganization does not pay; explicit boundaries pay." Phase-3 physical moves are **deferred** until acyclic is green, `sdk↔planner`/`sdk↔query` cycles are broken, M1 metrics fall, and the document is signed (`:212-230`). |
| [ADR-0035](./ADR-0035-src-cluster-fragmentation.md) | The cluster fragmentation is **legitimate domain diversity**: "Documentar fronteras, NO consolidar." Leiden IDs are snapshots. |
| [ADR-0034](./ADR-0034-no-src-to-agents-skills-boundary.md) | `src/skills/` is a core module, not agent tooling; aggregate graph metrics need path-prefix disambiguation. |
| [ADR-0057](./ADR-0057-encryption-at-rest.md) | The wrapped-DEK key registry lives in the **core**: "One hierarchy, not two" (`:229`). |
| [ADR-0070](./ADR-0070-governance-placement.md) | Three-layer rule: persistence/contract → core, policy → `vanta-memory`, transport → MCP/server. `vantadb → vanta-memory` is **permanently prohibited** (`:142`). The core is the Apache-2.0 published surface; a new crate was priced and rejected for a 40-line case (§O4). |
| `clean-code-clean-architecture.md` Apéndice V.1 | `src/` is flat by technical module today; **do not reorganize folders without an ADR**; audit dependency direction, not folder shape. |

## Measured coupling

Lexical matrix over `use crate::<top>` statements, aggregated by the top-level module
of the file (tests included; this counts use statements, not item-level edges):

| Module | Files | Bytes | Inbound uses | Outbound uses | Role evidence |
|---|---|---|---|---|---|
| `node` | 9 | 79 649 | **191** | low | shared kernel (most reused types) |
| `error` | 1 | 54 275 | **149** | low | shared kernel |
| `config` | 1 | 176 742 | **97** | low | shared kernel, 52-field god struct of reads (`BOUNDARIES.md:41`, decision C2D0 pending) |
| `storage` | 38 | 1 246 010 | **86** | **176** | adapter + canonical data (biggest consumer) |
| `backend` | 1 | 42 695 | **76** | 15 | KV trait hub |
| `sdk` | 54 | 1 660 704 | 48 | **140** | public boundary (largest module) |
| `index` | 32 | 612 430 | 10 | 56 | derived indexes |
| `api` | 2 | 4 271 | low | low | tiny facade |

Edges that decide the frontier (each verified prod vs test by reading the hits):

- `sdk → storage`: 14 use statements, mostly **prod** (`StorageEngine` direct imports in
  `sdk/version_history.rs:20`, `sdk/builder.rs:6`, `sdk/search/*.rs`, `sdk/serialization/*.rs`
  — the BND-02 grandfathered list plus its kind). `storage → sdk`: **4, all tests**
  (`storage/engine/delete.rs:360`, `storage/engine/tests/*.rs`). One-way in production.
- `index → storage`: 9, of which **prod only 3 files** and only `vfile`/`vfile_mmap`
  primitives (`index/port_impl.rs:14`, `index/graph/types.rs:6`, `index/serialize/file.rs:5`);
  the rest are tests. `storage → index`: **4, all tests**; production crosses through the
  neutral leaf `index_port` (8 uses in `storage`) per ADR-0042. One-way in production.
- `backend ↔ backends`: `backend → backends` is **14, all inside test modules**;
  `backends → backend` is prod trait imports. One-way in production.
- `vfile` is the shared persistence primitive:
  `rg -l "storage::vfile|vfile::" src --glob '*.rs'` → **26 files across 9 top-level
  modules** (`storage` 14, `index` 4, `node` 2, plus `crypto.rs`, `hardware`,
  `index_port.rs`, `lib.rs`, `lsm.rs`, `migration.rs` 1 each). Other regexes over the
  word "vfile" count differently (it appears in many identifiers); the qualitative
  conclusion (it crosses layers) holds for all of them.

Reproduce the matrix:

```powershell
$m=@{}; Get-ChildItem src -Recurse -File -Filter *.rs | ForEach-Object {
  $rel=$_.FullName.Substring((Get-Location).Path.Length+5); $p=$rel -split '[\\/]'
  $src=if($p.Count -gt 1){$p[0]}else{$p[0] -replace '\.rs$',''}
  Select-String -Path $_.FullName -Pattern 'use crate::([A-Za-z_][A-Za-z0-9_]*)' -AllMatches |
    ForEach-Object Matches | ForEach-Object { $t=$_.Groups[1].Value
      if($t -ne $src){$k="$src -> $t"; $m[$k]=1+($m[$k]??0)}}}
$m.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 20
```

### Workspace shape (the real dependency graph)

`cargo tree -p vantadb --no-default-features --depth 1` → the only workspace crate the
core depends on is **`vantadb-code`**. Six crates depend on the core (`vanta-memory`,
`vanta-proxy`, `vantadb-code`, `vantadb-mcp`, `vantadb-python`, `vantadb-server`);
`vantadb-ffi-core` is an independent std-only leaf. The core sits at the **base** of the
workspace DAG, and ADR-0070 forbids inverting that.

### Public contract

`tests/api/public-api.txt`: **12 675 lines** of snapshot. Source-side:
`rg -c '^\s*pub (fn|struct|enum|trait|type|const|mod|use)' src --stats` → **2 221**
matches across 226 files, vs `rg -o 'pub\(crate\)' src --stats` → **1 156** across 131
files. A stricter item-only regex gives ~2 272: the count depends on the regex, the
order of magnitude does not. Any partition either keeps this contract in one crate or
must re-export it exactly (Hyrum's Law; BND-04's one-minor `pub use` shim is the
precedent).

## Cut criteria

A candidate partition must satisfy all seven. They are measurable, and today's value
is stated so the next evaluation does not start from zero:

| # | Criterion | Gate / measure | Today |
|---|---|---|---|
| C1 | **Graph gate green** | `cargo modules dependencies -p vantadb --lib --acyclic` exit 0, or every remaining cycle signed as an analyzer artefact with cause + scope (precedent `BOUNDARIES.md:96-110`) | **RED** (exit 1; first cycle varies: `Vec↔zeroize`, `Zeroizing↔Zeroizing::new`, `Artifact↔Artifact::code`) |
| C2 | **Frontier shape** | The candidate is a down-set or an up-set: every production edge points one way (lexical matrix, each edge verified prod vs test) | storage/index/sdk/backend all one-way in prod; kernel is the only pure down-set |
| C3 | **Size pays the price** | ≥ ~20 files or ≥ ~10k L, AND removes either measurable compile scope (`cargo build --timings`) or an enforced boundary | not measured yet |
| C4 | **Public contract not split** | `tests/api/public-api.txt` stays behind one crate, or exact re-export parity (BND-04) | 12 675 lines in one crate |
| C5 | **Key registry stays in core** | ADR-0057 `:229`; `rg -n 'registry' src/crypto*` still resolves inside `vantadb` | satisfied |
| C6 | **Workspace direction not inverted** | `cargo tree -p vantadb --depth 1` shows no consumer; `vantadb → vanta-memory` absent | satisfied |
| C7 | **Feature matrix not multiplied** | A new crate adds no new `--features` combination to the per-wave build set | 27 features today |

## Considered options

### O1 — Status quo documented (one crate; BOUNDARIES.md remains the map)

- **What:** no move. This ADR only fixes criteria and the current numbers.
- **Pros:** cost 0, reversible, matches `BOUNDARIES.md`, ADR-0035 and Apéndice V.1; the DAG is already clean; nothing in the public contract moves.
- **Cons:** the god files keep growing (`config.rs` +78% since the row: 99 KB → 176 742 B; `memory.rs` ×2.9: 111 KB → 320 597 B); the acyclic gate stays red; recompiles unchanged.
- **Cost:** 0 LOC. **Risk:** drift.

### O2 — Kernel crate (`vanta-kernel`: `node/`, `error.rs`, `config.rs`, `binary_header.rs`, `search_profile.rs`)

- **What:** extract the shared kernel every other module imports.
- **Pros:** the only pure down-set (inbound `node` 191 / `error` 149 / `config` 97, near-zero outbound); stabilizes the most reused types; smallest DAG cut.
- **Cons:** it **carries most of the published contract** ( `Error`, `Config`, `UnifiedNode`, `NodeFlags`, `FieldValue` are all re-exported from `lib.rs`) → C4 at risk; every kernel change becomes a cross-crate version bump; `config.rs` is a pending god-struct decision (C2D0) and moving it freezes the wrong shape.
- **Cost:** ~15 files / ~400 KB + re-export shims. **Risk:** contract churn.

### O3 — Storage crate (`vanta-storage`: `storage/`, `backends/`, `backend.rs`, `wal*.rs`, `lsm.rs`, `vfile*`)

- **What:** extract the persistence layer.
- **Pros:** the biggest mass (~50 files / ~1.6 MB) and the biggest consumer (outbound 176); it is the adapter layer per Apéndice V.1; a trait boundary already exists (`StorageBackend`, `IndexPort`); the storage↔index cycle is already closed through a neutral leaf (ADR-0042).
- **Cons:** `vfile` is used by 9 modules in 3+ layers → it cannot travel with storage without splitting `index`; the WAL is the durability heart with its own ADR chain (0038, 0051, 0052…) and gates; moving the engine moves the layer where every durability invariant lives.
- **Cost:** high. **Risk:** durability contract.

### O4 — Index crate (`vanta-index`: `index/`, `vector/`, `search_profile`, `index_port`)

- **What:** extract the derived/rebuildable indexes.
- **Pros:** `BOUNDARIES.md:37` already calls it "derived ANN/lexical indexes, rebuildable from canonical data"; inbound is low (10) → few consumers would break.
- **Cons:** it depends on `storage::vfile*` in production (3 files) → needs the same `vfile` leaf first; it is the hot path (HNSW parameters, ADR-0005) and would need the benchmark gate (Regla 9) on every move; low inbound means low pressure.
- **Cost:** medium-high. **Risk:** performance regression on the hot path.

### O5 — Adapter extraction (`server/`, `cli_handlers/`, `cli.rs`, `cli_server.rs`, `cli_complete`, `console`, `tui/`, `circuit_breaker`, `connection_pool`)

- **What:** move the HTTP/CLI/TUI adapters out of the library crate.
- **Pros:** pure up-set (no library module depends on them); already feature-gated (17 top-level modules, `server` 18 `cfg`, `cli_handlers` 17); removes `axum`/`tokio`/`clap` from the core's default dependency graph; **no public-contract surgery** and no durability risk (C4/C5 untouched).
- **Cons:** they are already isolated by features, so the compile win is partial; the binary lives in `src/bin/` and `vantadb-server` is already a separate crate; one more crate to version for a boundary the features already enforce.
- **Cost:** ~45 files / ~900 KB. **Risk:** low.

### O6 — Full layered split (kernel + storage + index + sdk = 4–5 crates)

- **What:** the complete realization of the `BOUNDARIES.md` §2 layer diagram.
- **Pros:** maximal enforcement; each layer a crate.
- **Cons:** 4–5 versions, licenses, docs.rs pages, release order and feature matrices (C7); the public contract becomes a re-export chain (C4); massive churn right before/after 1.0; the ADR-0070 §O4 precedent rejected a new crate for a 40-line case, and ponytail rung 1 (YAGNI) applies here with more force, not less.
- **Cost:** very high. **Risk:** high.

### O7 — Partition by Leiden cluster

- **What:** make each graph community a crate/module boundary.
- **Rejected by evidence:** cluster members span crates (packages column includes `docs;src;vanta-memory;tests`), IDs change between graph regenerations (ADR-0035 §Consequences), and cohesion 0.61–0.74 means no cluster is a clean module. Not a frontier.

### Price compared

| Option | Cost | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Evidence for | Evidence against |
|---|---|---|---|---|---|---|---|---|---|---|
| O1 | 0 | ✗ (unchanged) | ✓ | n/a | ✓ | ✓ | ✓ | ✓ | DAG clean, ADR-0035, V.1 | god files grow |
| O2 | ~15 files | ✓ | ✓✓ | ? | ✗ | ✓ | ✓ | ✓ | pure down-set | contract is in the kernel |
| O3 | ~50 files | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ? | mass + trait boundary | `vfile`, WAL gates |
| O4 | ~38 files | ✓ | ✓ | ? | ✓ | ✓ | ✓ | ? | derived layer | needs `vfile`, hot path |
| O5 | ~45 files | ✓ | ✓✓ | ✓ | ✓✓ | ✓ | ✓ | ✓ | pure up-set, gated | features already isolate |
| O6 | all | ✓ | ✓ | ✓ | ✗ | ✓ | ✓ | ✗ | maximal | YAGNI, ADR-0070 §O4 |

## Decision outcome (proposed — the owner decides)

```
Through 1.0: O1. One crate, no code moves. This ADR is the map, not the move.

Post-1.0, only if a trigger fires (measured compile-time pain via
`cargo build --timings`, or a boundary violation the feature gates cannot
prevent), evaluate in this order:
  1. Prerequisite: C1 green (resolve or sign the item-level artefacts).
  2. O5 adapters (lowest risk: pure up-set, no contract, no durability).
  3. O3 storage, only after `vfile` is a neutral leaf (26 files, 9 modules).
  4. O4 index, after O3.
  5. O2 kernel last: it partitions the published contract.

Never, in any option:
  - move the wrapped-DEK key registry out of the core (ADR-0057 :229);
  - invert `vantadb -> vanta-memory` (ADR-0070 :142);
  - split `tests/api/public-api.txt` without exact re-export parity (C4);
  - cut by Leiden clusters (O7).

The owner decides (Regla 5). Until then, status stays `proposed`.
```

### What this ADR fixes regardless of the decision

These hold with today's measurements and do not depend on which option wins:

1. **The core stays the base of the workspace DAG.** `cargo tree -p vantadb --depth 1`
   shows `vantadb-code` only; no consumer appears.
2. **The key registry stays in the core.** ADR-0057 already decided it; no partition
   may move it without superseding that ADR.
3. **The god-file problem is not a partition problem.** `config.rs` (4 313 L) and
   `sdk/api/memory.rs` (7 285 L) are reduced by module splits *inside* the crate
   (FIND-1153, Plan 4) and by `vanta-memory` work (FIND-1166, Plan 5). A crate boundary
   does not shrink a file; it only changes who can import it.
4. **No partition claims "no new cycle" while C1 is red** — the tool stops at the first
   cycle, so the current graph is not fully known.

## Consequences

### Positive consequences

- The partition debate now starts from measured numbers and seven criteria instead of
  a stale row (268/99KB/111KB/69 were all wrong one day after the plan was written).
- The stale-figure trap is documented: the row is re-measured, and the ADR is the place
  where the drift was caught.
- No code churn: Regla 6 net debt 0; ADR-0035/`BOUNDARIES.md`/ADR-0070 stay coherent.

### Negative consequences

- While no crate is split, the god files keep growing and the acyclic gate stays red.
- A 200-line ADR about a non-decision can read as a decision; the banner and the
  `proposed` status are the mitigation.
- The coupling measure is lexical (`use crate::X`, tests included), not item-level: it
  over- and under-counts, and it is stated as such. The acyclic tool is the item-level
  check, and it is red.
- The cluster IDs and cohesion numbers are a snapshot and will drift (ADR-0035 §Risks).

## Verification

```bash
node scripts/docs/check-links.mjs          # exit 0
node scripts/docs/check-docs.mjs           # exit 0
git diff --stat -- src                     # empty: this ADR moves no code
cargo tree -p vantadb --no-default-features --depth 1   # vantadb-code only
cargo modules dependencies -p vantadb --lib --acyclic  # today exit 1; first cycle varies
rg -n '^status: proposed$' docs/dev/architecture/adr/ADR-0071-core-partition.md  # 1
```

## References

- Task file: [docs/dev/tasks/CORE-03.md](../../tasks/complete/CORE-03.md)
- Plan: [2026-12-21-batch-01-prioridad-alta.md](../../plans/archive/2026-12-21-batch-01-prioridad-alta.md) (Task 14, wave 2)
- [BOUNDARIES.md](../BOUNDARIES.md) — ownership map, BND-01…BND-08, Phase-3 gate
- [ADR-0035](./ADR-0035-src-cluster-fragmentation.md) · [ADR-0034](./ADR-0034-no-src-to-agents-skills-boundary.md) · [ADR-0042](./ADR-0042-f3x-pub-signatures-major.md) · [ADR-0043](./ADR-0043-f3c-split-config-datos.md)
- [ADR-0057](./ADR-0057-encryption-at-rest.md) (`:229` key registry) · [ADR-0063](./ADR-0063-host-wiring-home-vanta-memory.md) · [ADR-0070](./ADR-0070-governance-placement.md)
- `.opencode/references/clean-code-clean-architecture.md` Apéndice V.1 · `.opencode/rules/README.md`
- Overlapping work (consumes the map, not this decision): FIND-1153 (god files), FIND-1166 (`vanta-memory`)
