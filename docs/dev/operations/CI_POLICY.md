---
title: "VantaDB CI & Certification Policy"
kind: runbook
status: active
description:
  To maintain a rapid development iteration cycle and guarantee mathematical precision in our HNSW
tags: [vantadb, operations]
---

# VantaDB CI & Certification Policy

To maintain a rapid development iteration cycle and guarantee mathematical precision in our HNSW
engine, VantaDB enforces a split Continuous Integration architecture.

## CI Workflow Inventory

VantaDB has **20 active workflow files** in `.github/workflows/`. Each workflow is documented below.
That number is not prose: the inventory gate of `docs-gates.yml` greps it and compares it with
`find .github/workflows -maxdepth 1 -name '*.yml' | wc -l`, so it changes in the same commit as the tree.
See `docs/dev/workflow/README.md` (inventory) and `docs/dev/workflow/TRIGGERS.md` (trigger matrix -
source of truth is each file's `on:` block; matrix covers active files).

### Local Verification Scripts — Rutas Canónicas

The CI/Hooks integration table in `.opencode/AGENTS.md` lists the local verification scripts. Their
canonical paths are:

| Script                               | Assertion scope                                                                                                                                                                                                                                                                                                                                                                                        |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `dev-tools/verify_changed.ps1`       | Quick verify (~30s): fmt → check → clippy on `vantadb` core. Runs the docs-coverage gate only when `git diff --name-only HEAD` touches `src/`, bindings (`vantadb-python`, `vantadb-ts`, `vantadb-wasm`) or `docs/api/`; otherwise silently skips.                                                                                                                                                     |
| `dev-tools/verify.ps1`               | Full pre-flight (measured: **209.5s warm** — 10 steps, coverage moved to the nightly; see §"Fast Gate wall-time measurement"): fmt → check → clippy → audit → deny → tests → docs-coverage → cli-probes → consumo guard → daily backup check. Coverage report+budget on-demand with `-IncludeCoverage` (nightly owns the default enforcement). Runs the docs-coverage gate whenever the script exists. |
| `scripts/validate-docs-coverage.ps1` | Docs coverage gate (Regla 3, mecánica): valida símbolos públicos SDK/config/error/CLI/Python/MCP contra `docs/api/*`. `-ReportOnly` imprime gaps sin fallar; sin el flag, los métodos sin documentar devuelven exit 1 y fallan el script host.                                                                                                                                                         |

`scripts/validate-docs-coverage.ps1` is the **single shared docs gate**, referenced from both
`dev-tools/verify_changed.ps1` and `dev-tools/verify.ps1`. The two verify scripts form a hierarchy
(quick → full), not alternative locations for the same gate — this is the canonical map so the
AGENTS.md CI/Hooks table and this policy reconcile at the next docs sync: Regla 3 ("docs al día") is
enforced mechanically by the docs-coverage gate, not by convention.

**`--build-jobs` in the local gate is derived, not fixed (FIND-951).** `dev-tools/verify.ps1`
computes `$Jobs` once (`:380`) as `min(logical cores, 4)` at ≥ 16 GB of installed RAM (at most 2
at ≥ 4 GB, else 1), then caps it by *free* RAM (`:388-390`): under 6 GB free → 1, under 10 GB → at most 2.
All five nextest invocations use it (`:525` core suite, `:563` the command it prints when
downstream does not run, `:578` downstream, `:679` downstream rerun, `:705` public API) and every
run prints `j=<n> (free <n>GB)`. Two limits are declared on purpose: free RAM is a snapshot, not
the commit limit (the abort it guards against is `FIND-956`'s), and `-j 1` in the consumo guard
(`cargo check --benches`, `:736`) is fixed with its own reason (R4: `check` does no codegen or
linking). The two `--build-jobs 1` commands that remain in this file are measurements, not the
gate's setting: the `mcp_tests` cost entry (§1, below) and the coverage command (§Coverage).

### 1. Fast Gate (`ci-rust.yml`)

The fast gate is triggered automatically on every pull request and push to the `main` branch.
**Goal:** Deliver PR feedback in under 5 minutes.

The fast gate validates the production-facing MVP boundary only: embedded core behavior, stable
SDK/CLI flows, durability, namespace and metadata indexes, vector retrieval, BM25, Hybrid Retrieval
v1, rebuild/audit, and local deterministic integration tests. Historical or experimental surfaces
such as IQL/LISP/DQL, MCP, LLM/Ollama integration, graph traversal beyond stored local edges, and
governance semantics are excluded from the default fast lane.

**Jobs:**

| Job                  | Description                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `fmt`                | Format Check — `cargo fmt --check`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `clippy`             | Clippy Lints — `cargo clippy -- -D warnings`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `test`               | Tests (Linux) — nextest audit profile. **The only *required* lane built with `encryption` (FIND-1015):** 169 tests exist *only* with the feature (`src/lib.rs:62`→`crypto`, `backends/mod.rs:6`→`kv_crypto`, `storage/engine/tests/mod.rs:27`→`encryption`, two whole-file test files, the inline `#[cfg(all(test, feature = "encryption"))]` modules and 20 per-test gated) and they gated nothing: `miri` (`:1609/:1651`) compiles the feature but filters by the `miri` test name, and CERT (`snapshot-certification.yml:259,:264,:313`) runs a 14-test slice, path-filtered and not required. 149 tests now gate. Cost: **+1.5-4 min once** (`aes-gcm` + `ring` if absent + the rebuild of `vantadb` and `vantadb-server`) and **≤1 min warm**; a dedicated job would cost **+6-12 min per push** (1.5-3 min of setup plus a cold graph or cache thrash on `linux-stable`). Windows/macOS keep the plaintext combination on purpose: 4 `cfg(not(feature = "encryption"))` tests (`index/serialize/file.rs:964`, `src/server/bootstrap.rs:1106`) assert the "encrypted file without the feature" path. **Además, desde 2026-12-06 dos steps `Feature-gated suite — …` ejecutan las suites que ningún gate corría:** los 2 tests del witness ERR-011 (`chaos_migration`, `FIND-1017`) y los 13 de la TUI (`FIND-1006`), sobre una única huella de features (`tui,failpoints`, **+31** crates normales medidos con `cargo tree`: 132→163). Son **dos invocaciones** a propósito: el review de `FIND-1006` probó que con una sola unión `--no-tests=fail` sólo cubre la unión (`1 passed`, exit 0 con la otra mitad vacía), así que cada suite tiene su `-E` y su `--no-tests=fail` (~2 s de arranque extra, cero compilación). Verificado por ejecución: `Summary 15 tests run: 15 passed`, **12.178 s**; el fingerprint nuevo recompila la lib y re-linkea los 106 targets de test (~**+1.5-4 min once**, análogo `FIND-1015`; medir en el primer run verde) |
| `test-windows`       | Tests (Windows) — nextest ci-windows profile                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `test-macos`         | Tests (macOS) — nextest audit profile                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `msrv`               | MSRV Check (1.95.0)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `minimal-versions`   | Minimal Versions Check (`-Zminimal-versions`, nightly, continue-on-error)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `coverage`           | Code Coverage (`cargo-llvm-cov`, gate root crate ≥80% por ADR-0018)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `audit`              | Security Audit (`cargo audit`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `deny`               | License & Policy (`cargo deny check`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `semver-checks`      | Public API Semver (RELEASE-01) — `cargo semver-checks -p vantadb` (sin flag: el bump se deriva del par de versiones; `--release-type minor` lo reintrodujo `FIND-960` como falso verde) vs última publicada en crates.io. `continue-on-error` retirado el 2026-11-28: **puede** ponerse rojo, y el PR `develop→main` es su primera víctima legítima — comando y lectura por resultado en `docs/dev/workflow/PUBLISH.md` § "El check Semver Checks en el PR develop→main". **Scope: `main` solamente.** El aviso en `develop` lo da `API delta` del job `public-api-golden` (ver § «API pública en `develop`» abajo)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `miri`               | Miri UB Detection (nightly) — dos alcances: `-p vantadb` (patrones unsafe del core, sin `roaring`) y `-p vanta-memory --test cascade_compaction_count` (FIND-826 D3; hasta 2026-11-29 ese test **nunca** pasó por el checker)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `deny`               | Dependency Policy Check (`cargo deny`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `experimental-check` | Experimental Crates Check (continue-on-error, non-blocking)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `sanitizer-asan`     | AddressSanitizer (nightly, continue-on-error). Medido 2026-11-29 sobre 20 pushes: 18 verdes con el step en verde (10m46s del presupuesto de 75m), **2 rojos reales** (`certified_delete` SIGABRT) — uno de ellos tapado por la tolerancia en el run `46105912226`. Cero falsos positivos en la ventana: retirar la clave es decisión de gate pendiente, no un arreglo mecánico                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `sanitizer-tsan`     | ThreadSanitizer with an **instrumented `std`** (`-Zbuild-std`, nightly pinned) — **dispatch only**, never on PR/push; the verdict is "no report carries an engine frame", not a warning count (FIND-737)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `release-combo`      | Release Combo Check — `cargo check --release` of `vanta-cli` (`server,jemalloc`) + `vantadb-server` (`jemalloc`) with `RUSTFLAGS=-D warnings`; the exact combo of `release-binaries.yml` (FIND-231)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

> **Note (ERR-OBS-01):** the `test` job exercises error-observability behavior in `error::tests`
> (backtrace capture is env-gated via `RUST_BACKTRACE`/ `RUST_LIB_BACKTRACE` and asserted against
> whatever status CI provides — the test is deterministic under both). Structured log levels and
> error envelopes are covered by `server::errors` tests under the `server` feature. See
> `docs/user/operations/OBSERVABILITY.md`.

**Strict Rules for the Fast Gate:**

- **Deterministic:** Tests must not rely on random timing or external networking.
- **Local:** No external dependencies are allowed (e.g., no external LLM services, no Ollama
  required).
- **Fast:** Any test exceeding a few seconds must be moved to heavy certification or heavily
  optimized.

#### TSan lane — blind without an instrumented `std`; rebuilt 2026-11-28 (FIND-737; retired 2026-11-25 by FIND-734, previously FIND-714)

**A ThreadSanitizer job runs in CI again, and this time it can carry a verdict.** The lane was
retired because, without `-Zbuild-std`, it could not adjudicate a single one of its 243 reports. It
is back with an instrumented `std`, which is what closes that blindness. The history below is kept
because it is the *reason* the job now looks the way it does — what was measured, why the instrument
was blind, and why a suppression file alone could not fix it. The procedure that is actually
implemented follows in [§ How the lane comes back](#how-the-lane-comes-back-implemented-2026-11-28).

**What was measured.** Run `45668284667`, job `139404898566` (partition 1/4, `b7a5d2eab`). For the
first time the lane ran its corpus instead of dying after four tests:
`822 tests run (selected == executed)`, no abort, the FIND-714 assertion green — while reporting
`race reports: 243` and `suppression hits: 0`. All 243 belong to one class, and in every one of them
**both disputed accesses sit inside uninstrumented `std`/`core`/`alloc`**, which is why TSan cannot
adjudicate any of them. That is a statement about the instrument, not a clean bill of health for the
engine:

| Reports | Signature                                                                                                                                  | What it actually is                                                    |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------- |
| 176     | `Arc<Mutex<Option<test::run_test::{closure#0}>>>::drop` vs `compiler_move` (`library/test/src/lib.rs:687`)                                 | libtest's own event plumbing, guarded by a `std::sync::Mutex`          |
| 58      | `free`/`dealloc_nonnull` vs `Atomic<usize>::fetch_sub` on `Arc<flume::Hook<fjall::worker_pool::WorkerMessage, flume::signal::SyncSignal>>` | an `Arc` refcount during fjall/flume teardown — all of it inside `std` |
| 8       | tokio `blocking::pool`: 7 shutdown (`ThreadManagementState::begin_shutdown`), 1 spawn (`VecDeque::push_back_mut`)                          | a `std::sync::Mutex` doing its job, invisibly                          |
| 1       | `OnceLock<DistanceKernels>` init (`kernels.rs:275`)                                                                                        | the futex-based `Once`                                                 |

Note what that table does *not* say. 67 of the 243 reports do carry `vantadb::` frames — the drop
chain of `FjallBackend`/`StorageEngine`, `gc::spawn_memory_ttl_sweeper`, the test bodies — but in
every one the *conflicting pair* is `free`/`Atomics`/`MaybeUninit` in `std`. A real double-free or
use-after-free in `FjallInner`'s teardown would print the same shape, and with `std` uninstrumented
TSan cannot tell them apart. That is the reason to retire the lane, not evidence that the engine is
race-free.

**Root cause — the lane cannot see any synchronization.** TSan learns about synchronization from two
sources: libc interception (`pthread_mutex_lock`) and compile-time instrumentation of atomics.
VantaDB's synchronization arrives by neither route. Rust's `std::sync::Mutex`, `Once`/`OnceLock` and
`Arc` refcounts are futex- and atomic-based *inside `std`*; `std` is not instrumented here (no
`-Zbuild-std`, it ships precompiled); and a futex is not a `pthread_mutex`, so the libc interceptor
never fires. The log says it directly: the stack runs through
`<std::sys::sync::once::futex::Once>::call`. The Rust Unstable Book is explicit — *"Using it without
instrumenting all the program code can lead to false positive reports"*, and *"It is strongly
recommended to combine sanitizers with recompiled and instrumented standard library, for example
using cargo `-Zbuild-std` functionality"*
([`sanitizer`](https://doc.rust-lang.org/nightly/unstable-book/compiler-flags/sanitizer.html)).

**Why a suppression file alone could not fix it.** The mechanism itself works: `race:` is matched
against function *and* file names of the reporting stack and of the previous-access stack, the
string being a substring with `*` implied (see
[ThreadSanitizerSuppressions](https://github.com/google/sanitizers/wiki/ThreadSanitizerSuppressions)
and `IsSuppressed` in
[`tsan_suppressions.cpp`](https://github.com/llvm/llvm-project/blob/main/compiler-rt/lib/tsan/rtl/tsan_suppressions.cpp)).
Two things blocked it, and neither is the format.

*The list expires faster than a nightly cycle.* FIND-714's two entries were loaded by this very run
— `Using suppressions: …/tsan-suppressions.txt (2 entries)` — and scored `suppression hits: 0`
within ~24 h, because libtest replaced its event channel with a different internal type.
`suppression hits` exists to make that rot visible, and it did its job.

*Some signatures can only be named by naming engine types.* Per-family tokens do exist
(`test::run_test::{closure#0}` would cover 176), but warn #42 — the 42nd `WARNING` in that
partition's log — carries no harness and no dependency frames at all:

```
Read of size 8 at 0x5555577e3420 by thread T4:
  #0 vantadb::index::distance::kernels::f32_dot_and_norm_b_sq  src/index/distance/kernels.rs:275
  #1 vantadb::index::distance::metrics::f32_l2_norm            src/index/distance/metrics.rs:14
Previous write of size 8 at 0x5555577e3420 by thread T3:
  #0 <core::mem::maybe_uninit::MaybeUninit<DistanceKernels>>::write
  #1 <std::sync::once_lock::OnceLock<DistanceKernels>>::initialize   once_lock.rs:574
```

`select_kernels()` is `KERNELS.get_or_init(..)` — correct code; the acquire happens in the
uninstrumented `Once`. Silencing that one report means writing a suppression naming
`OnceLock<vantadb::index::distance::kernels::DistanceKernels>` — an engine type — or `MaybeUninit<`.
The remaining 67 are fjall's write queue and tokio's pool, i.e. the queue that carries our writes to
disk. A green reachable only by naming engine and storage types is the `race:std` failure mode
FIND-227 rejected, one level down — and it has to be re-earned every time those internals move,
which the 24-hour expiry already demonstrated.

That analysis is about the *fix*, not about the file. The rebuilt lane does ship a suppression file,
but it ships one entry per class instead of one per report, and the fix it relies on is the
instrumentation: an instrumented `std` sees its own futexes, which is why those classes are expected
to score zero hits. A file that names engine types would still be the failure above; a file that
names the four measured classes is a tripwire that turns a regression into one named line. The job's
verdict does not depend on it either way — see the rule below.

#### How the lane comes back (implemented 2026-11-28)

The prerequisite is an instrumented `std`, not a suppression. That is what the job `sanitizer-tsan`
in `.github/workflows/ci-rust.yml` does — one job, one leg, Linux x64 only.

| Piece           | What it is                                                                                                                            | Why exactly that                                                                                                                                                                                                                                                                                                                                                                          |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Trigger         | `workflow_dispatch` only (`if: github.event_name == 'workflow_dispatch'`)                                                             | Heavy lane: it must never be a red check on every pull request. A dispatch of `ci-rust.yml` runs the whole gate **plus** this leg — no silent skip, so nobody can believe it measured when it did not (the `FIND-787` lesson: `skipped` counts as success)                                                                                                                                |
| Toolchain       | `nightly-2026-10-02` = `1.101.0-nightly (c36f14571)`, pinned in the `toolchain:` input of `./.github/actions/rust-setup`              | `-Zsanitizer` and `-Zbuild-std` break between nightlies. This is the exact toolchain the cost above was measured on (verified: `https://static.rust-lang.org/dist/2026-10-02/channel-rust-nightly.toml`). Never `toolchain: nightly`, and never `cargo +nightly`: `rust-setup` exports `RUSTUP_TOOLCHAIN` with the pin (`FIND-701`) and `+nightly` would override it with today's channel |
| Instrumentation | `rust-src` component + `RUSTFLAGS="-Zsanitizer=thread -Cunsafe-allow-abi-mismatch=sanitizer"`                                         | `rust-src` is what `-Zbuild-std` compiles `std` from; the ABI flag is the documented TSan pairing                                                                                                                                                                                                                                                                                         |
| Compile target  | `cargo nextest run -p vantadb --profile audit --features "cli,arrow,tls,opentelemetry" -Zbuild-std --target x86_64-unknown-linux-gnu` | Build-std requires an explicit `--target`. Scoped to the engine crate: the rule below is about `src/**`. No `--locked`: build-std resolves std's own dependency set from `rust-src`, which the workspace lockfile does not pin (same reason the `miri` job omits it for the sysroot)                                                                                                      |
| Timeout         | `120 min`                                                                                                                             | A timeout kill is not a verdict. Measured cost of instrumented `std` alone: 3.2 min / 164 MB cold; the engine graph and the suite under TSan's slowdown are the rest                                                                                                                                                                                                                      |

**The suppressions file is `.github/tsan-suppressions.txt`, one entry per CLASS, never per report.**
TSan matches a suppression as a substring (with `*` implied, `^`/`$` anchoring the whole name)
against function *and* file names of the reporting stack and, for races, of the previous-access
stack. The four entries are the four measured classes — libtest's own `Arc<Mutex<…>>` plumbing (176
of the 243), the `std::sync::Mutex` futex path (58 + 8), the `Once`/`OnceLock` futex init (1, warn
#42) and `Arc` refcounts (the drop path) — each with its reason written in the file.

Two rules make the file safe rather than tape:

1. **Never suppress a name containing `vantadb` or a `src/` file.** That hides exactly the report
   this lane exists to find, and makes the rule below unmeasurable.
2. **A firing class is announced, not absorbed.** TSan prints `Suppressions used:` at exit; the job
   parses it and emits a `::warning::` naming the class. With an instrumented `std` these classes
   are expected to fire **zero** times — they are there to make a regression arrive as one named
   line instead of a wall of warnings (the `suppression hits: 0` lesson: `FIND-714`'s two-entry list
   expired in 24 h, and the counter is what made that visible).

**The measurable rule — this is the whole contract, and it is deliberately not a warning count:**

```
after the std class is suppressed, if ANY report's stack names engine code (vantadb:: or a src/ file)
→ the job FAILS. If none does → it passes.
```

Mechanically, the verdict step reads the TSan log line by line and keeps only the reports whose
frames match `vantadb::` or a path token starting at `src/`:

```awk
/^WARNING: ThreadSanitizer/ { engine = 0; next }
/^ *#[0-9]+ / { if ($0 ~ /vantadb::|(^|[[:space:]])src\//) engine = 1; next }
/^SUMMARY: ThreadSanitizer/ { if (engine) print }
```

The `(^|[[:space:]])` prefix is the difference between a verdict and a false alarm: without it,
`library/std/src/sync/once_lock.rs` matches `src/` and every std-internal frame becomes an "engine
frame". The rule was dry-run offline against fixtures cut from the measured log — warn #42's exact
shape (flagged), a std-only report (not flagged), `library/std/src/…` and `vantadb_py/src/…` (not
flagged) — before the job ever ran.

Two guards keep a green from meaning nothing: an empty log, or a log without nextest's
`Summary … N tests run` line, fails the job with "the suite did not finish, so this run has no
verdict". Volume itself is printed and never gates.

`TSAN_OPTIONS` carries `exitcode=0` on purpose: TSan exits non-zero when it reports anything, which
would make harness noise red before the verdict step could separate it from an engine finding. The
exit status is not the gate; the rule above is.

**Declared debt — what the first run confirms, not what this document assumes:**

1. **The job has never executed.** It is designed and validated by `actionlint` (exit 0) and the
   rule above was dry-run offline; the first dispatch is the confirmation. Four things ride on it:
   that `-Zbuild-std` + TSan links on `ubuntu-latest` with the pinned nightly, that the wall time
   fits 120 min, that the four classes fire zero times, and that the engine-frame count is zero.
2. **No schedule yet.** The lane is dispatch-only. Scheduling it needs either a `schedule:` cron on
   `ci-rust.yml` — which would drag all 20+ jobs nightly — or a dispatch step in `nightly.yml`, i.e.
   a different workflow. Neither is in this task's zone; `FIND-737` leaves it as the next step, and
   the dispatch exists so the lane is usable today.
3. **Timing-bound tests under TSan slowdown** are uncurated. The `audit` profile already excludes
   the Heavy tier; if a test's own time budget cannot hold under TSan (the ASan precedent:
   `multi_namespace_stress`, 265 s vs its 60 s assert), the first run names it and it joins the
   existing RESOURCE-GUARD table instead of being silently skipped.

#### API pública en `develop` — el aviso barato (FIND-1010, 2026-12-06)

El único job con veredicto de API (`semver-checks`) tiene `if:` de `main`: un breaking que entra en
`develop` no avisa hasta el PR `develop→main`. Dos (`FIND-286`, `FIND-495`) llevaban horas ahí sin
que ningún check se pusiera amarillo.

**El aviso vive en `public-api-golden`** (job de `develop`), en el step `API delta since the base`,
que ya existía como informativo desde `FIND-967`:

|                                         |                                                                                                                                                                                                                                                                                                                                                         |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Regla                                   | `check-api-delta.mjs --base <base del cambio> --strict` → exit 1 con breaking. Si el delta **está registrado** (`docs/api/COMPATIBILITY.md` aparece como **A**gregado o **M**odificado en el diff **y** aporta al menos una línea añadida con contenido) → `::notice::` y verde; si no → `::error::` y rojo                                             |
| Base                                    | `pull_request.base.sha` en PR · `event.before` en push (antes: `HEAD~1`, que en un push de varios commits sólo mira el último) · `HEAD~1` si el base no resuelve, con `::notice::`                                                                                                                                                                      |
| Coste medido                            | **0.176 s** (`node scripts/docs/check-api-delta.mjs --base v0.9.0`, 2026-12-06). Sin job nuevo, sin compilación                                                                                                                                                                                                                                         |
| Por qué no `semver-checks` en `develop` | **14.6 min** de runner por push (cifra del propio workflow, `ci-rust.yml:447`) compilando dos revisiones — y contra `v0.9.0` **daría verde igual**: `develop` ya es `0.10.0` y el tool deriva el bump del par de versiones (`Checking vantadb v0.9.0 -> v0.10.0 (major change)` → `no semver update required`, `FIND-960`). 14.6 min para no decir nada |
| Por qué no se gatea el acumulado        | `--base v0.9.0` mide **217 breaking / 855 additive** (2026-12-06): pre-release el acumulado siempre es breaking ⇒ rojo permanente, el ruido que motivó el scope a `main`. Se juzga el delta del cambio                                                                                                                                                  |

**Bypass declarado:** el gate pide *registro*, no calidad del registro — un PR puede escribir una
línea de prosa cualquiera en `docs/api/COMPATIBILITY.md` y pasar. Lo que **no** pasa es un toque
vacío (`--diff-filter=AM` + «una línea añadida con contenido», verificado en bash: `+   ` y `+\t`
dan 0, `+texto` da 1, el header `+++` no cuenta). Cerrar del todo la calidad exige parsear la tabla
(frágil) o comparar nombres con el delta (el script no expone nombres en formato estable). La
entrada la revisa el PR; el gate sólo impide el «nadie se enteró».

**`public-api-golden` sigue NO siendo required** (`ci-rust.yml:555-564` documenta la historia que le
falta). El rojo es visible desde hoy y se vuelve bloqueante el día que el owner lo agregue al
ruleset `23692587`, sin tocar una línea.

**Exit 2 (`CANNOT EVALUATE`) es ROJO**, no verde: si la base no resuelve o el golden no está, el
step propaga el código y el job falla. Un gate que no puede evaluar no certifica nada.

### Fast Gate Test Exclusions

The local fast gate (`dev-tools/verify.ps1`, `nextest` and `coverage` steps) applies an explicit
`-E` nextest filter that removes three tests. These exclusions are **not** flakiness waivers — all
three tests are deterministic and still run in full local suites and Heavy Certification; they are
removed only from the fast lane because they deliberately stress runner resources.

**Category taxonomy:** these use a dedicated runner-risk category, alongside the existing
EXPERIMENTAL / BEST-EFFORT / NON-CRITICAL / INFORMATIONAL categories used for `continue-on-error:`
annotations in `.github/workflows/`. A test in this category is one whose input is intentionally
large or hostile enough to threaten the runner itself (OOM, page-file exhaustion), not one that is
broken or slow by accident. The category tag is rendered in the table column below.

| Excluded test                            | Lives in source         | Why excluded                                                                                                                                                                                                                | Category       | Where the exclusion is enforced                                                                              |
| ---------------------------------------- | ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ------------------------------------------------------------------------------------------------------------ |
| `deserialize_absurd_node_count`          | `src/index/core.rs:414` | Deserializes a crafted buffer with `u64::MAX` node count — designed as a memory bomb for the deserializer path; allocating it on a shared runner risks OOM-killing unrelated jobs                                           | RESOURCE-GUARD | `dev-tools/verify.ps1` `-E` filter (`nextest` + `coverage` steps) and the non-nextest fallback `--skip` list |
| `test_search_with_bizarre_text_query`    | `tests/security.rs:639` | Feeds giant malformed text queries (100KB strings, NUL bytes, astral-plane chars) into search; robust behavior against such inputs belongs to the dedicated fuzzing lane (`certification.yml` fuzz jobs), not the fast gate | RESOURCE-GUARD | Same                                                                                                         |
| `test_malformed_payload_extremely_large` | `tests/security.rs:324` | Ingests a 1MB payload plus 10KB of metadata; same rationale — hostile-input coverage is delegated to fuzzing                                                                                                                | RESOURCE-GUARD | Same                                                                                                         |

**Structural exclusions in `.config/nextest.toml`:** the `default-filter` of the `audit` profile
additionally excludes **55** heavy test binaries (measured: `binary(` atoms inside the
`default-filter` block → 55; it was 56 before `concurrency_primitives` was promoted on 2026-12-15)
via package-qualified `not (package(X) and binary(Y))` clauses (BND-06 scope-safe form). That list
implements the two-tier split documented in this file (Fast Gate vs Heavy Certification) and
changes only together with `certification.yml`.

**Coverage contract for every exclusion (FIND-1036).** An exclusion is a claim that the binary is
exercised *elsewhere*. The claim is only true if a named lane executes it, so every excluded binary
maps here to the lane that runs it and when:

| Lane | When | Excluded binaries it executes |
|------|------|-------------------------------|
| `certification.yml` `failpoint-tests` / `nightly.yml` `failpoint-tests` | weekly Sun 03:00 UTC + dispatch / daily | `chaos_integrity`, `wal_resilience`, `crash_injection` |
| `certification.yml` `storage-persistence` / `nightly.yml` `storage-persistence` | weekly + dispatch / daily | `backend_tests`, `storage`, `durability_recovery`, `derived_index_recovery`, `index_reconstruction`, `fjall_cold_copy_restore`, `property_durability`, `file_locking_stress`, `schema_evolution`, `gc`, `mmap_index`, `mutations`, `antilocality_layout`, `tombstone_ann_vstore`, `multi_process_lock`, `operational_metrics`, `prefetch_benchmark`, `regression_certification` |
| `certification.yml` `text-index` / `nightly.yml` `text-index` | weekly + dispatch / daily | `text_index_recovery` |
| `certification.yml` `chaos` | weekly + dispatch | `chaos_migration` (also in the required lane, below) |
| `certification.yml` `memory-concurrency` | weekly + dispatch | `concurrency_parity`, `edge_cases`, `memory_brutality`, `memory_export_import`, `memory_api`, `memory_telemetry`, `fuzz_proptest` |
| `certification.yml` `other-heavy` | weekly + dispatch | `cli_tests`, `structured_api_v2`, `python_sdk_boundary`, `hybrid_ranking_metrics`, `hybrid_retrieval_quality`, `basic_node`, `hardware_profiles`, `vector_scale_check`, `integration`, `multilingual_tokenizer_integration`, `benchmark_internal`, `mcp_integration`, `e2e`, `benchmarks`, `server` |
| `certification.yml` `hnsw-validation`, `hnsw-recall`, `stress-protocol`, `multi-namespace-stress`, `security-audit` | weekly + dispatch | `hnsw_validation`, `hnsw_recall_certification`, `stress_protocol`, `multi_namespace_stress`, `security_audit` |
| `certification.yml` `benchmark-datasets` | weekly + dispatch | `benchmark_datasets`, `glove_dimension_scale` |
| `certification.yml` `sift-validation` | dispatch + `include_sift` (manual only, default off) | `sift_validation` |
| `certification.yml` `competitive-bench` | dispatch + `include_competitive` (manual only, default off) | `competitive_bench` |
| `nightly.yml` `hnsw-validation`, `hnsw-recall` | daily | `hnsw_validation`, `hnsw_recall_certification` |
| `snapshot-certification.yml` | push/PR filtered to `src/**` + dispatch | `snapshot_certification` |
| `ci-rust.yml` required lane (`test`, Linux) | every push/PR | `concurrency_primitives` (promoted 2026-12-15) |

`chaos_migration` is also executed by the required Linux lane: the `Feature-gated suite — chaos
witness` step runs the `chaos` nextest profile with `--ignore-default-filter` (`ci-rust.yml`), which
is why it appears twice.

**Reachability (measured in the workflow `if:` blocks, not assumed):** apart from the required lane,
none of these is PR-reachable. `certification.yml` runs weekly (Sunday 03:00 UTC) and on
`workflow_dispatch` (its `push` trigger is `main` only); `nightly.yml` runs daily on
schedule/dispatch and never on pull requests; `snapshot-certification.yml` is path-filtered to
`src/**` on push/PR. On a `develop` push or PR the only lanes that execute are the required ones in
`ci-rust.yml` — so a binary listed against certification/nightly is covered on that cadence, not on
every push. That is the declared two-tier design; the required lane is where the always-on coverage
lives.

**Rules:**

1. A new exclusion lands **with its covering lane** in the same change, and with a row in this table.
2. A binary excluded from the required filter and executed by no lane is a **defect**, not a
   judgement call — the `mcp_tests` precedent below is what happens when it is left.
3. The textual half of the table is checked mechanically: the `Nextest exclusions are covered by a
   lane` step in `ci-rust.yml` (Linux, required) parses the `default-filter` and fails unless every
   excluded name appears as `--test <bin>` (any workflow) or as `binary(<bin>)`/`test(<bin>)` inside
   a step that also passes `--ignore-default-filter` (a selector is intersected with the profile
   filter otherwise, FIND-186). Declared ceilings: the match is textual, so job-level `if:`
   expressions are not evaluated (a dead lane still counts), a `--test` mention does not tell
   `cargo test` from `cargo nextest run`, and `scripts/**` is not scanned.
4. Promoting a binary to the required lane is a **measured** decision, never a guess: run it on the
   audit profile first and compare with the ~3 min ceiling this file already uses for exclusion
   decisions. `concurrency_primitives` was promoted on 2026-12-15 after measuring **6 tests,
   0.18-0.20 s of execution and ~1.9 s wall** across three consecutive runs (6/6 passed; `ci-windows`
   profile 0.187 s). `regression_certification` (15 tests, 5.158 s execution / 8 s wall, opens real
   engines and file locks) was wired into `storage-persistence` instead of promoted, where it runs
   serialized (`--test-threads=1`) next to its storage siblings.

**`(package(vantadb-mcp) and binary(mcp_tests))` left that list on 2026-11-30, and the reason is a
defect class, not a preference.** While it was excluded, the two `FIND-908` tests — the ones that
stop `initialize` from lying about the number of tools — ran in **no** gate on `develop`:
`profile.audit` inherits the `default-filter`, so the local pre-push `verify.ps1` and the
audit-profile CI jobs skipped the whole binary, and CERT phase 07 counted it as `skipped`. It only
ran in `HEAVY: Certification` (`push[main]` + PR + schedule). **A guard that never runs is not a
guard.** `ci-rust.yml` already runs `-p vantadb-mcp` in the audit profile, so the guard now executes
on every push to `develop`.

- **Population, measured 2026-11-30**
  (`cargo nextest list -p vantadb-mcp --test mcp_tests --profile audit`): **126 tests in the
  `mcp_tests` binary**, both `FIND-908` guards among them
  (`test_initialize_tool_count_matches_tools_list`, `test_tool_catalog_total_matches_its_families`).
  The **268** figure is the whole `vantadb-mcp` package (25 binaries); `FIND-908`'s "206 passed / 1
  skipped" was the package at that commit, not this binary — do not use 206 as the binary's
  population.
- **Cost, measured 2026-11-30**
  (`cargo nextest run -p vantadb-mcp --test mcp_tests --profile audit --build-jobs 1`, Windows,
  `test-threads = 2`; the `1` belongs to this measurement — a serial build keeps the 461 s
  compile figure attributable and is the conservative side, it is **not** the gate's setting,
  which is `$Jobs`): **184.6 s of test execution**, 126/126 passed, 0 skipped — plus **461 s of
  compilation** when the test targets are stale (646.3 s wall from a cold-ish target;
  `cargo nextest list` of the *package* alone, which builds all 25 test targets, was 312.9 s).
- **Verdict against the ~3 min budget: it does not fit.** 184.6 s of execution with no compilation
  is already at the ceiling, and every lane pays it on every `src/**`-and-mcp push. The guard stays
  (an excluded guard is the defect this entry exists for), so the alternative is a **dedicated
  profile** selected explicitly by the mcp-aware CI job and by `verify.ps1`'s `downstream` step,
  instead of `-p vantadb-mcp` inheriting it everywhere. Not adopted yet: adopting it needs the
  wall-time proof above in one hot green run, and the tree was red with foreign WIP the whole
  session that removed the exclusion.
- **CERT side effect:** with the binary no longer excluded, the `05-mcp` phase of
  `certification.yml` changes what it counts; its `listed == executed` guard is what says so, and
  the number in that run is authoritative (not a cell in this file).

**Rules for any new exclusion:**

1. Every fast-gate test exclusion must be listed in this table with its category and rationale.
2. Exclusions must be traceable: `dev-tools/verify.ps1` carries an inline comment pointing back to
   this policy (Regla 2 traceability).
3. **Who can add or revert an exclusion:** only the project lead (`vanta-lead`) after review;
   re-enabling a runner-risk-category test in the fast gate requires evidence that the input size
   was reduced below runner-risk thresholds (e.g. bounded allocations in the test itself).

#### Fast Gate wall-time measurement (HARD-02, 2026-09-27)

`pwsh dev-tools/verify.ps1` (local pre-push gate) measured on a Windows MSVC box (32GB / 12 cores,
`CARGO_TARGET_DIR=target/session-api01`) with parallel sessions running on the host (load 67–100%):

| Run | Gate state                                                                              | Wall time         | Verdict                             |
| --- | --------------------------------------------------------------------------------------- | ----------------- | ----------------------------------- |
| #1  | 11 steps (coverage in-line), semi-cold (Cargo.toml touched by parallel work → rebuilds) | 1397s (23.3m)     | not representative (rebuild + load) |
| #2  | 11 steps (coverage in-line), warm (steady state)                                        | 509.4s (8.5m)     | > 300s target → FIND-163            |
| #3  | **10 steps (coverage moved to nightly — owner decision (c))**, warm                     | **209.5s (3.5m)** | **✅ < 5 min target met**           |

Command: stopwatch around `pwsh dev-tools/verify.ps1` (equivalent to `Measure-Command`); logs:
`target/session-api01/hard02-verify.log`, `hard02-verify-warm.log`, `hard02-verify-r3.log`.

**Resolution (owner decision (c), 2026-09-27):** the coverage report+budget was the dominant
marginal cost of the local lane (the suite ran twice: plain `nextest` + instrumented `coverage`
re-run). It now lives in `nightly.yml` job `coverage-budget` (`dev-tools/coverage-budget.ps1`); the
local gate keeps `-IncludeCoverage` for on-demand use. Measured result: **509.4s → 209.5s warm** (<5
min target met; ADR-0031 §9 / STABLE-00 honored). FIND-163 is resolved by this change; residual
note: run #3 was taken under the same host load as #2.

**2026-11-30 — the `downstream` step stopped being opt-in, and 209.5 s is no longer the warm ceiling
for a push that carries `src/**`.** `dev-tools/verify.ps1` already resolved the six crates that
depend on `vantadb` (`cargo tree -i vantadb --workspace --depth 1`) and then measured `-p vantadb`
alone — the resolution was wired and its output discarded. `FIND-903` is that shape: the engine
changed, `vanta-memory` started deleting records with `vector: None`, and CI found it **44 minutes
later on all three OSes**. The step now runs whenever the range carries `src/**`, and the trigger is
the range, never the worktree (RULES §10): the pre-push hook passes `-IncludeDownstream`, or
`-NoDownstream` when the range has no `src/`, so another lane's uncommitted `src/` cannot make a
docs-only push pay for a consumer build.

| Range                                    | Delta                                              | Note                                                                                                                                                                                                                                                                                                                                           |
| ---------------------------------------- | -------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| no `src/**`                              | **+0 s** (0.9 s warm / 2.6 s cold of `cargo tree`) | the step names itself as not-run and prints the exact command                                                                                                                                                                                                                                                                                  |
| `src/**`                                 | **≥ 294 s measured, lower bound**                  | dependency compilation of the 6-consumer feature set, incomplete: the tree's foreign WIP killed the run twice that day. Inside it, measured separately: `-p vantadb-mcp` builds 25 test targets in 312.9 s and `mcp_tests` executes in 184.6 s. A green wall time is **declared debt** — measure it on the first hot run and replace this cell |
| `src/**`, consumer that does not compile | same build cost                                    | reported as **SKIP** with the crate and the compiler's first error line, never as a red: that is another lane's file, not this push's verdict. A consumer that **compiles and fails** is a red                                                                                                                                                 |

Owner accepted the trade on 2026-11-30: the local gate pays minutes so CI does not pay three OSes ×
44 minutes.

### Experimental Crate Circuit Breaker

The workspace includes several **experimental crates** that are not part of the core MVP:

| Crate               | Description                                                                       | Status       |
| ------------------- | --------------------------------------------------------------------------------- | ------------ |
| `vantadb-server`    | Local HTTP server + MCP stdio binary                                              | Experimental |
| `vantadb-mcp`       | Model Context Protocol interface (lib-only; served by `vanta-cli server --mcp`)   | Experimental |
| `vantadb-wasm`      | WASM bindings for JS/TS SDK                                                       | Experimental |
| `providers/openai`  | OpenAI embedding adapter (NOT a workspace member — checked via `--manifest-path`) | Experimental |
| `providers/ollama`  | Ollama embedding adapter (idem)                                                   | Experimental |
| `providers/litellm` | LiteLLM embedding adapter (idem)                                                  | Experimental |

**Providers release channel (PROV-12, 2026-10-04):** `providers/{openai,ollama,litellm}` ship as
PyPI wheels (`vantadb-openai` / `vantadb-ollama` / `vantadb-litellm`) via `release-providers.yml` —
maturin matrix 3 providers × 4 platforms (linux x86_64 + aarch64, macOS, Windows), tag namespace
`providers-v*.*.*`, TestPyPI dry-run via `workflow_dispatch`. The circuit-breaker rules below are
unchanged: the release workflow does not touch `default-members`, workspace clippy or coverage.

**Circuit breaker rules:**

1. **Removed from `default-members`** in root `Cargo.toml` — `cargo check`, `cargo build`, and
   `cargo test` without `--workspace` skip them entirely.
2. **Excluded from `--workspace` clippy** — the `--exclude` flag is used for all three platforms
   (Linux, Windows, macOS) so lint failures in experimental code do not block CI.
3. **Excluded from `--workspace` coverage** — the `cargo llvm-cov nextest` step uses `--exclude` so
   compilation or test failures in experimental code do not block coverage reporting.
4. **Dedicated `experimental-check` job** — runs `cargo check` on all experimental crates with
   `continue-on-error: true`. This provides visibility into experimental crate health without
   blocking the fast lane.

**To promote an experimental crate to stable**, remove it from the exclusion list in `ci-rust.yml`
and re-add it to `default-members` in `Cargo.toml`. The full promotion DoD (10 checks, per-crate
cost table, wall-time budget and reversibility) is defined in
**[ADR-0031: Promotion to default-members](../../dev/architecture/adr/ADR-0031-default-members-promotion.md)**
— no crate may be promoted without passing ADR-0031 in 3 consecutive clean runs; see ADR-0031
§Question to Owner for the Fast Gate `<5 min` vs Heavy threshold gate (STABLE-00).

#### Promotion to `default-members` — ADR-0031 DoD (STABLE-00, P47)

`default-members` today is
`[ ".", "vantadb-python", "vanta-memory", "vantadb-server", "vantadb-mcp" ]` (`Cargo.toml`) —
`vanta-proxy`/`vantadb-wasm` promoted to members but stay out of defaults (STABLE review below).
Candidates `vanta-memory`, `vanta-proxy`, `vantadb-server`, `vantadb-mcp`, `vantadb-wasm` (Rust) and
`vantadb-ts`/`vantadb-node` (npm, equivalent gate) must each pass the **10-check DoD** before
promotion; the checks and their exact commands are the single source of truth in ADR-0031 (gates
1-10: `cargo check`+`fmt`+`clippy -D warnings`, `cargo nextest --profile audit`, `cargo deny check`,
`validate-docs-coverage`, workflow `paths:` + no `continue-on-error` + `timeout-minutes <5 min`
measured, `cargo package --dry-run`, `wasm-pack`/`wasm32` for `wasm`, `napi` 2-target matrix
(pre-pub recorte de 7) + `npm pack` for `node`, `verify.ps1` wall time `<5 min` with all crates
included, ADR with cost + rollback). **Rollback is 1 line:** `git revert` of `Cargo.toml:636` (the
`publish = false` crates never affect `cargo publish`).

Until ADR-0031 is `accepted` (Owner answers STABLE-00 question A vs B on `<5 min` vs Heavy),
promotion is **blocked** — STABLE-01..08 may validate per-crate gates but STABLE-09 must not merge.
Gate #9 is measured on branch `test/default-all` with expanded `default-members` (`verify.ps1` /
`just verify` cold cache).

**Review 2026-08-05 (TECH-08):** Decision: **keep `vantadb-server`, `vantadb-mcp`, `vantadb-wasm`
EXPERIMENTAL** — not promoted to `default-members`. Evidence: all three compile together
(`cargo check -p vantadb-server -p vantadb-mcp -p vantadb-wasm` → OK, 49s) and their test suites are
green, but the circuit-breaker policy is deliberate: a failure in an experimental crate must not
block core CI, and the planned desktop build (`DESKTOP-01b`) depends on being able to consume these
crates with an empty `[workspace]` decoupling. Re-evaluate after desktop ships.

#### STABLE-09 promotion 2026-09-09 — subset keeping Fast Gate <5min (Owner A)

ADR-0031 `accepted` (Owner chose A 2026-09-09: `<5 min` hard). Full-7 expansion measured Heavy
(STABLE-08: `just verify` cold 8.26m), so only the subset that keeps `<5 min` is promoted; the rest
stays experimental with Heavy justification:

```toml
default-members = [
    ".",
    "vantadb-python",
    "vanta-memory",
    "vantadb-server",
    "vantadb-mcp",
]
```

Excluded (stay in `experimental-check`, non-default): `vanta-proxy` — heaviest Rust compile, Heavy
wall time documented STABLE-02 + ADR-0031 §2 cost table; `vantadb-wasm` —
`wasm32`/`wasm-pack`/`binaryen` toolchain extra, Tier 3 (`wasm-test` BEST-EFFORT
`continue-on-error`). `ts`/`node` never enter `default-members` (npm packages; equivalent gate
`release-npm.yml`).

Subset measurement 2026-09-09, Windows MSVC box (same host class as STABLE-08): `cargo check`
(default-members) cold 132s ✅; `cargo nextest run --profile audit` (default-members, as
`ci-rust.yml:test`) warm 296s / 2831 passed ✅ (<5min, steady-state second run; first warm 368s with
link churn); `cargo package -p <memory,server,mcp> --list --allow-dirty` exit 0 ×3 ✅. Cold
test-target compile on Windows MSVC is Heavy (core alone ~785s first build) — pre-existing for the
current default too, not marginal to this promotion; CI `ubuntu-latest` + sccache warm mitigates
(~1.5–2× faster per STABLE-08). `members` unchanged, `Cargo.lock` delta 0, `publish = false` intact
→ `cargo publish` unaffected. **Rollback (1 line):** `git revert <promotion-commit>` (restores
`default-members = [".", "vantadb-python"]`).

#### STABLE-08 measurement 2026-08-27 — branch `test/default-all`, `default-members` expanded, wall time & Heavy verdict (P47 gate 9)

Branch `test/default-all` expands `Cargo.toml:636` to 7 members:

```toml
default-members = [
    ".",
    "vantadb-python",
    "vanta-memory",
    "vanta-proxy",
    "vantadb-server",
    "vantadb-mcp",
    "vantadb-wasm",
]
```

`members` unchanged (7 Rust crates already in `[workspace].members`; `Cargo.lock` delta 0).
Simulation measured **locally** on Windows (no `ubuntu-latest` runner yet); wall times are
`Measure-Command` per job with `cargo clean`/`npm ci` cold cache where noted. 3 cold runs:
`cargo clean` + `just verify` / `verify_changed.ps1` — 0 failed, no flaky
(`nextest --profile audit --workspace --build-jobs 2` + `cargo test -p vantadb-server/vanta-memory`
already validated STABLE-01/03: 473/473, 42/42).

**Environment (measurement host):** `cargo 1.95.0`, `rustc 1.95.0`, `just 1.55.1`, `pwsh 7.6.5`,
`node v24.16.0`, `npm 11.6.0`,
`MSVC 14 (BuildTools 2022) + LLVM 19 (LIBCLANG_PATH=C:\Program Files\LLVM\bin)`,
`Windows 11 (win32)`,
`RAM 31.77 GB (34120724480) / 12 cores → Jobs=4 (gate-common.ps1 Get-AdaptiveJobs)`,
`RUST_MIN_STACK 33554432 (verify.ps1) / 16777216 (verify_changed.ps1)`,
`rust-toolchain.toml 1.94.1`, `sccache off (cold = cargo clean deletes target/)`. CI `ubuntu-latest`
wall times will differ (~1.5-2× faster on Linux sccache warm, slower on cold due to no MSVC
overhead) — numbers below are order-of-magnitude baseline for ADR-0031 §2 cost table.

**`just verify` (Justfile `verify: fmt clippy test deny` — uses `--workspace` directly, so
`default-members` expansion does NOT change its `--workspace` check; measured with expanded
`Cargo.toml` to confirm Heavy is clippy/nextest compile, not default-members filtering):**

| Job                     | Command (gate)                                                         | Warm (target present)                                                                                                                                                                                                                                | Cold (cargo clean)                                                                                                                                                                                                         | Timeout (ci-rust.yml)                                                           | Verdict                                                                           |
| ----------------------- | ---------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `fmt`                   | `cargo fmt --check`                                                    | 2.54s                                                                                                                                                                                                                                                | 2.11s (cold fmt unaffected)                                                                                                                                                                                                | 10m                                                                             | Fast                                                                              |
| `clippy`                | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 10.73s (incremental)                                                                                                                                                                                                                                 | **>600s timeout (10 min)** — cold full rebuild with `all-features` across 7 crates (tantivy + roaring + server/mcp/wasm) timed out at 600s; warm after cold is 10.7s. Estimated cold ~650-900s on Windows without sccache. | 15m                                                                             | **Heavy** (cold >5 min, even warm clippy 10s <5 but full pipeline cold dominates) |
| `test`                  | `cargo nextest run --profile audit --workspace --build-jobs 2`         | 234.92s (3.91m)                                                                                                                                                                                                                                      | not re-measured cold separately (warm already 3.91m; cold + clippy compile share target, estimated 400-500s). Full `just verify` cold first run measured 495.5s (8.26m) total (fmt+clippy+test+deny) — see below.          | 30m (test Linux)                                                                | Cold >5 min                                                                       |
| `deny`                  | `cargo deny check`                                                     | 1.75s                                                                                                                                                                                                                                                | 1.75s                                                                                                                                                                                                                      | 5m                                                                              | Fast                                                                              |
| `audit`                 | `cargo audit` (not in `just verify`, but in `verify.ps1`)              | 4.91s                                                                                                                                                                                                                                                | 4.91s                                                                                                                                                                                                                      | 5m                                                                              | Fast                                                                              |
| **Total `just verify`** | `fmt + clippy + test + deny` (sequential local)                        | **~249s (4.15m) incremental warm** (fmt 2.5 + clippy 10.7 + test 234.9 + deny 1.75) — after initial cold build; **first run after clean 495.5s (8.26m)** `Measure-Command { just verify }` (`C:\Users\Eros\AppData\Local\Temp\just-verify-warm.log`) | **Cold >5 min (8.26m first run, clippy cold >10m)**                                                                                                                                                                        | Fast Gate <5 min invariant (ADR-0031 §9, `docs/dev/operations/CI_POLICY.md` §1) | **Heavy** (cold fails <5)                                                         |

**`dev-tools/verify_changed.ps1` (quick gate, `fmt → check -p vantadb → clippy -p vantadb`, `-j 2`,
`Get-CoreFeatures cli,fjall,memmap2,fs2,roaring`):**

| Run                            | Cache                | Wall time       | Verdict         |
| ------------------------------ | -------------------- | --------------- | --------------- |
| 1                              | Cold (`cargo clean`) | 115.14s (1.92m) | **<5 min Fast** |
| 2                              | Warm (incremental)   | 8.08s           | Fast            |
| 3                              | Warm                 | 8.41s           | Fast            |
| Warm baseline (prior to clean) | Warm                 | 7.15s           | Fast            |

`verify_changed.ps1` stays <5 min even cold (115s) — it checks only `-p vantadb` (single crate, 5L
job), not `--workspace`. It is **not** the Heavy gate; `just verify`/`verify.ps1` with `--workspace`
is.

**`cargo check` baseline (default-members impact):**

| Command                                                                                                    | Members                                                                                                                                                       | Cache                    | Wall time                                                                         |
| ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ | --------------------------------------------------------------------------------- |
| `cargo check` (no args → uses `default-members`)                                                           | `[ ".", "vantadb-python"]` (current) vs `[ ".", "vantadb-python", "vanta-memory", "vanta-proxy", "vantadb-server", "vantadb-mcp", "vantadb-wasm"]` (expanded) | Warm                     | 71.65s (1.19m) with expanded (vs ~5.3s for `cargo check -p vantadb` single crate) |
| `cargo check -p vantadb --no-default-features --features cli,fjall,memmap2,fs2,roaring` (gate-common core) | single                                                                                                                                                        | Warm 0.43s / Cold 53.39s | Fast                                                                              |
| `cargo check --workspace --all-targets`                                                                    | all 7                                                                                                                                                         | Warm 3.52s (incremental) | Fast warm, cold dominated by clippy                                               |

**`cargo nextest` expanded cost (all crates, `--workspace`):**
`cargo nextest run --profile audit --workspace --build-jobs 2` warm 234.9s already includes
`vanta-memory` 473 tests + `vantadb-server` 42 + `vantadb-mcp` 62 + `vantadb-wasm` + root suite.
Cold would be + clippy compile time (>600s) sharing target, so total pipeline cold >800s if measured
fully cold.

**`web` gate (`release-npm.yml:tests`, `npm ci + tsc --noEmit + vitest run`):**

| Job                                                    | Warm              | Cold (`npm ci` fresh)                                   |
| ------------------------------------------------------ | ----------------- | ------------------------------------------------------- |
| `npm ci --prefix web`                                  | 70.47s            | 70.47s (cold includes download; sccache not applicable) |
| `npx tsc --noEmit`                                     | 13.98s            | 13.98s                                                  |
| `npx vitest run` (264 tests per `release-npm.yml` 27s) | 18.98s (measured) | 18.98s                                                  |
| **Total web `tests`**                                  | **~103s (1.72m)** | ~103s                                                   | Fast <5 |

**3 corridas `cargo clean` + `npm ci` sin flaky (STABLE-01/03 gates 1-6 already 0 failed):** Runs
1-3 above (verify_changed cold/warm/warm + just verify warm 2.5s/10.7s/234.9s + web 103s) all 0
failed, 0 flaky (nextest 473/473 vanta-memory, 42/42 server, deny ok, fmt ok, clippy -D warnings 0).
Heavy gate is **not** flaky — deterministic cold compile time, not test instability.

**Verdict gate 9 (ADR-0031 §9):** `just verify` /
`cargo clippy --workspace --all-targets --all-features` + `nextest --workspace` **exceeds `<5 min`
on cold cache** (495.5s first run, clippy cold >600s timeout) on Windows 32GB/12c host without
sccache. Warm incremental (<5: 249s 4.15m) passes, but **cold fails** — per ADR-0031 §Question to
Owner, this requires **Heavy label with justification** (or scoped promotion). Measurement on
`ubuntu-latest` with sccache warm will be faster but cold without sccache will still be >5 (7 Rust
crates + `all-features` + tantivy WASM). Until Owner answers STABLE-00 question **A (<5 hard — do
not promote slow crate)** vs **B (<5 soft — re-label Fast Gate to ~8 min)**, promotion in STABLE-09
stays **blocked**; this crate set must stay `CATEGORY: EXPERIMENTAL` / `experimental-check`
non-blocking. If Owner chooses A, promote only subset that keeps `<5` cold (e.g.,
`[ ".", "vantadb-python", "vantadb-server", "vantadb-mcp"]` without
`vanta-memory`/`vanta-proxy`/`vantadb-wasm`) and re-measure; if B, update `CI_POLICY.md` Fast Gate
invariant to `~8 min`, bump `ci-rust.yml:clippy`/`test` `timeout-minutes` and `dev-tools/verify.ps1`
comments.

*STABLE-08 measurement recorded 2026-08-27, branch `test/default-all` (local simulation, not
pushed). `Cargo.toml` revert before STABLE-09; `Cargo.lock` delta 0 (already members).*

### Experimental Suite

Experimental tests are retained for local/manual diagnostics but do not define the v0.1.x MVP. Run
them explicitly with:

```bash
cargo nextest run --profile experimental --workspace --features experimental
```

Failures in this suite should be triaged, but they do not block the Fast Gate unless the failure is
caused by a change to production-facing MVP behavior.

### 2. Heavy Certification (`certification.yml`)

The heavy certification suite validates the engine's capability to run under production stress,
ensuring recall guarantees and scaling limits. **Goal:** Validate engine stability, recall, and
scale capabilities without bottlenecking daily development.

> Renamed from `heavy-certification.yml`/`heavy-certification-50.yml`; the real file is
> `certification.yml` (weekly CRON, dispatch, and path-filtered PRs).

**Jobs:**

| Job                   | Description                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `stress-protocol`     | Dynamic scaling (10K, 50K, 100K vectors), persistence, latency, 0.95+ Recall@10                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `hnsw-validation`     | HNSW validation                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `hnsw-recall`         | HNSW recall certification                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `sift-validation`     | SIFT-1M validation (manual opt-in)                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `competitive-bench`   | Competitive benchmarks vs FAISS/HNSWlib (manual opt-in)                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `failpoint-tests`     | `chaos_integrity`, `wal_resilience`, `crash_injection` — crash recovery with `--features failpoints`                                                                                                                                                                                                                                                                                                                                                                                            |
| `storage-persistence` | Storage persistence & recovery (backend, durability, GC, schema evolution, etc.)                                                                                                                                                                                                                                                                                                                                                                                                                |
| `text-index`          | Text index recovery (`text_index_recovery`)                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `memory-concurrency`  | Memory & concurrency heavy tests (concurrency, memory brutality, fuzz proptest)                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `other-heavy`         | Remaining heavy tests: CLI, benchmarks, hybrid ranking, MCP (`vantadb-mcp`), columnar, `concurrent_insert_preserves_hnsw_invariants`                                                                                                                                                                                                                                                                                                                                                            |
| `mutation-test`       | **Gate on a pinned surface** (FIND-717) — `cargo mutants --file <pinned> -p vantadb` **runs `cargo test --lib` per mutant**; threshold is **0 survivors** (exit 2 = red), budget 90 min step / 105 min job. Measured on the pinned surface: 9 mutants, 7 caught, 2 missed (the two are named exclusions with a documented test to write). The crate-wide inventory (12,676 mutants) is published as context, never as coverage. See §"FIND-717 — the mutation gate, and what it does not cover" |
| `light-benchmarks`    | Bench series, daily 02:00 cron (`hnsw_pure`, `hybrid_queries`, `canonical_p99`, `ingestion_concurrent`, …). Recovered by FIND-716 (job-level `concurrency` collision removed); cap 240 min. FIND-716                                                                                                                                                                                                                                                                                            |
| `high-density`        | `high_density` bench at the highest density profile, daily 02:00 cron. Recovered by FIND-716; cap 360 min                                                                                                                                                                                                                                                                                                                                                                                       |
| `analyze`             | Merges the bench result dirs and publishes the comparison (`always()`, tolerates missing dirs)                                                                                                                                                                                                                                                                                                                                                                                                  |
| `critcmp-regression`  | Opt-in critcmp comparison against a previous `critcmp-baseline` artifact (`enable_critcmp` input)                                                                                                                                                                                                                                                                                                                                                                                               |

**Why are these tests separated?** Running `stress_protocol` can take close to 2 hours on hosted
runners and requires significant system resources (AVX2 plus heavy swap). It runs in its own
scheduled/manual job with a 150 minute step timeout so it can complete without blocking the other
certification checks. Running this on every PR would paralyze development velocity.

#### FIND-328 triage — the three red jobs (2026-11-24)

The backlog row named `heavy-certification.yml`, a file that no longer exists (the tier is
`certification.yml` since `a4c290914`, 2026-10-15). The triage command from the row returned
`HTTP 404: workflow heavy-certification.yml not found`, which is why a 9-day red stayed invisible:
nobody was looking at the file that actually runs. Use `gh run list --workflow certification.yml`
and `gh run view <id> --log-failed`.

Verdicts, evidenced on 25 consecutive scheduled runs (2026-11-06 → 2026-11-24, per-job conclusions
read from `gh api .../runs/<id>/jobs`):

| Job                  | Verdict                                                                                                                                                                                                                                                     | Evidence                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `memory_concurrency` | **Already green — no change.** Not retired: it is the concurrency gate Regla 8 requires.                                                                                                                                                                    | `success` on all 25 scheduled runs since 2026-11-06 (e.g. run 45388973797, 11:57:56 → 12:06:32). Job body is identical to the pre-consolidation `heavy-certification.yml` (only `timeout-minutes` 120→180 differs), so the fix landed in code/tests, not CI (candidates in the original red window: `6b8002c1c`, `23c594f4f`, `8aad0cac1` on `tests/edge_cases.rs` — batch 1 of this job). Exact commit not isolable: the deleted workflow's runs are no longer enumerable.                                |
| `other_heavy`        | **Fixed (CI).** TBH-01 gate scoped to the dataset this job consumes and moved after the download.                                                                                                                                                           | Failure was `=== verify_datasets: 5 missing / 5 expected ===` + exit 1 at 11:59:58, i.e. before the step that provides GloVe-100. The 5-dataset gate was unsatisfiable on a hosted runner (SIFT-1M / GloVe-300 / ground-truth subsets belong to the opt-in `sift-validation` / `competitive-bench` jobs). `scripts/verify_datasets.sh` keeps its exit 0/1 contract for local and opt-in use.                                                                                                               |
| `mutation_test`      | **Fixed (CI) + re-categorized `INFORMATIONAL`** *(superseded by FIND-717, which turned it into a gate on a pinned surface — see the row above and §"FIND-717")*. Invalid action pin replaced; the step now produces an inventory instead of a fake "score". | It died in "Set up job" every run: `Unable to resolve action actions/upload-artifact@4e7e4d1bb8e5ae8b5b8e6dad68a47e8afbd4d76a` — that SHA does not exist (v4.5.0 is `6f51ac03…`; the repo-wide valid pin is `cf430e03…` = v7.0.2). Second defect: `--check` only cargo-checks mutants ("don't actually run the tests") and `--output-json` is not a flag, so even with a valid pin the step would have exited non-zero (cargo-mutants maps a clap usage error to `ExitCode::Usage` = 1) and the trailing ` |     | true` would have turned the job **green with no artifact**. |

**Category rule for this job (`mutation-test`):** it is a **gate** since FIND-717, so it carries no
`continue-on-error` and no `|| true` (Regla 2); `if-no-files-found: error` keeps the "green but did
nothing" mode closed. What changed is what it *measures*: `--check` never ran a test (it only
cargo-checks each mutant), so the old job could not produce a mutation score even with a valid
action pin. Contract and numbers: §"FIND-717 — the mutation gate, and what it does not cover".

#### FIND-717 — the mutation gate, and what it does not cover (2026-11-26)

`mutation-test` now measures. Selection is a **pinned surface** (`env.MUTANTS_FILES`), the run
executes the tests **per mutant**, and the threshold is **0 survivors**.

Why a pinned surface and not "mutation coverage" — measured in this repo with `cargo-mutants` 27.1.0
(`--list` parses, it does not compile, so counting is cheap):

| Scope                    | Mutants                               | Command                                                                                           |
| ------------------------ | ------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Crate `-p vantadb`       | **12,676** (231 files)                | `cargo mutants --list -p vantadb`                                                                 |
| Diff since `v0.9.0`      | **3,741** (167 files, +37,520/−4,341) | `git diff v0.9.0..HEAD -- 'src/**'` → `--list --in-diff`                                          |
| Pinned surface (2 files) | **9** listed → **7 tested**           | `--list -f src/physical_plan/dedup.rs -f src/index/search/pool.rs --exclude-re <known survivors>` |

The cost per mutant is **not** the test suite (74 s for `cargo test --lib -p vantadb` warm): it is
the recompile of the mutated crate — 183–443 s per mutant measured on Windows 12c/32 GB, plus the
baseline build before the first mutant. A crate-wide score is weeks of CPU, and the diff since the
last release is still ~3,700 mutants, so the budget fixes the **number of mutants**:

| Knob                                          | Value                                                    | Why                                                                                                                                                                                                                                                                 |
| --------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `MUTANTS_FILES`                               | `src/physical_plan/dedup.rs`, `src/index/search/pool.rs` | 9 mutants, high-value (query dedup, search pool), unit tests in the same modules                                                                                                                                                                                    |
| `MUTANTS_KNOWN_SURVIVORS`                     | 2 named mutants                                          | measured survivors (real test gaps) excluded so "0 survivors" keeps meaning "no NEW survivor"; each one is deleted in the PR that adds its test — see FIND-717 §Deuda                                                                                               |
| `MUTANTS_MIN_SURFACE` / `MUTANTS_MAX_SURFACE` | `6` / `12`                                               | two-sided guard: the floor stops the surface from being trimmed to a single file, the ceiling fails in seconds (with the reason) instead of timing out 90 min later; the margin above today's 7 absorbs a new branch in the pinned files                            |
| step timeout                                  | 90 min                                                   | 12 × 4.4 min + baseline ≈ 57 min worst case measured, and the exact command on today's 7 mutants took **35 min** (exit 0)                                                                                                                                           |
| job timeout                                   | 105 min                                                  | step + checkout/install/inventory                                                                                                                                                                                                                                   |
| `--timeout`                                   | **not set**                                              | the flag caps the **test** phase only, and a fixed 90 s cap classified a healthy mutant as `TIMEOUT` on a loaded machine (measured: the same mutant took 42–64 s in one run and died at 90 s in another). The default — 5× the baseline test — adapts to the runner |
| `--build-timeout`                             | 900 s                                                    | `--in-place` disables build timeouts entirely and `--cap-lints=true` can make rustc hang; 900 s is ~2× the slowest measured per-mutant build (443 s)                                                                                                                |
| threshold                                     | **0 survivors**                                          | a survivor is an untested behaviour; no invented percentage. Measured: 9 mutants → 7 caught + 2 missed (exit 2); with the 2 named exclusions, the shipped command runs 7 mutants → 7 caught, **35 min, exit 0**                                                     |

**What it does not cover, said out loud:** 7 of 12,676 mutants under the threshold, and
`cargo test --lib` only. It is a starter surface with a hard threshold, not crate coverage — the
step summary prints `surface` and the excluded count next to `crate` so the green cannot be misread.

Growth paths, cheapest first: add a file after measuring it (`--list` count × 4.7 min); shard
(`--shard k/n` + matrix, [mutants.rs/shards](https://mutants.rs/shards.html)) to grow the surface
without growing wall-time; `--iterate` to skip mutants caught in a previous run (needs `mutants.out`
persisted between runs).

Traps recorded for whoever touches this next:

- **`--check` does not measure** ("Cargo check generated mutants, but don't run tests") — it is the
  original TBH-07 command, and it is still the reason the old job could never produce a score.
- **`--in-diff` needs a tree that matches the diff**: with uncommitted edits cargo-mutants aborts
  with exit **5**, "the new side of the `--in-diff` diff doesn't match the text in the tree"
  (reproduced against this repo's dirty `src/`).
- **`--jobs` is incompatible with `--in-place`**: parallelism comes from shards, one process each.
- **A fixed `--timeout` is a false-negative machine**: it bounds the test phase only, so the value
  has to scale with the machine that runs it. Leave it on the default multiplier.
- **A flaky test can fabricate a false `caught`** (measured: `dedup.rs:63` read as `caught` in one
  run and `MISSED` in the next, because an unrelated `..._probe_timeout` test fell over under CPU
  load). `--baseline=run` protects the baseline, not the individual mutants: the signal is only
  trustworthy when the suite is deterministic.

**Resolved (FIND-716, `9e4e04d70`):** `Light benchmarks` and `High density` used to fail on
**every** run with **zero steps** and `runner_name: none` — they were failed **8 s after start**,
not queued: four jobs in this file declared a job-level `concurrency:` block reusing the workflow's
own group, so each job waited on a slot its own run held. The four blocks were removed (the
workflow-level `cancel-in-progress: false` is the single authority); `failpoint-tests` and `fuzz-pr`
keep theirs because they use distinct groups. Cost ceiling when the lanes run again: 7 × (240 + 360)
min + ~70 min/week ≈ 71 h of runner capacity — not billed on a public repo, but real in concurrency
and artifact retention. Original note kept below for context. Four jobs in this file declare a
job-level `concurrency:` block that **reuses the workflow-level group**
`${{ github.workflow }}-${{ github.ref }}` (`light-benchmarks` L416, `high-density` L489, `analyze`
L524, `critcmp-regression` L697). GitHub keeps at most one running job or workflow per concurrency
group, so a job in that group waits for a slot its own run holds until the run ends; `queue: single`
then cancels the older pending entry, which is why two of them die before step 1 and the other two
only surface when their `if:` is true (`analyze` on dispatch, `critcmp-regression` with its input
enabled). The other two `concurrency:` blocks in the file are fine (`failpoint-tests` uses
`failpoints-${{ github.ref }}`, `fuzz-pr` appends `${{ github.job }}`). The four colliding blocks
are also redundant (the workflow-level block already sets `cancel-in-progress: false`). Fix is
deleting three lines in each of the four — held for an owner decision because it re-enables a 2 h
and a 6 h bench lane.

### 2a. Linux Snapshot Certification (`snapshot-certification.yml`)

The [isolated snapshot lane](../../../.github/workflows/snapshot-certification.yml) explicitly runs
the snapshot binary excluded by the fast nextest filter. It triggers on snapshot-related push and
pull-request changes to `main` and `develop`; `workflow_dispatch` is available once registered on
the default branch. It does not dispatch the general heavy benchmark/fuzz workflow.

One native Linux job runs seven phases in series: core snapshot/pending-restore units without and
with encryption, complete selected snapshot certification without and with encryption, the real
RocksDB checkpoint round trip, `vanta-memory` snapshot/rollback consumers, and MCP snapshot tools.
The build profile is Cargo `ci`, the runner is nextest `audit`, with two build jobs and one test
thread. The existing 180-second per-test limit, datasets and assertions are unchanged. The 90-minute
job budget also includes the cold native C++ build.

The artifact contains execution context, per-phase TXT logs, exit codes and JUnit XML. An empty test
selection fails; a failure stops subsequent phases. An old nextest report is moved aside before each
phase so cached XML cannot stand in for an unexecuted run. Artifacts upload even on failure.
In-process snapshot coherence is enforced by the FIND-651 `insert_lock` barrier; quiesced writers
are required only for out-of-process / raw file mutation.

### 2b. Nightly Certification Subset (`nightly.yml`, HARD-02)

Added 2026-09-27 (HARD-02, owner decision 2026-09-26 (c)). The heavy certification suite above
remains the **weekly full** lane; `nightly.yml` runs a **daily subset** of the deterministic core
certification jobs so a regression in crash recovery / durability / HNSW correctness / text-index
recovery surfaces in ≤24h instead of ≤7d:

| Job (nightly.yml)     | Mirrors certification.yml                                                                                                                                      | Timeout |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| `failpoint-tests`     | same job (`chaos_integrity`, `wal_resilience`, `crash_injection`)                                                                                              | 30m     |
| `storage-persistence` | same job (16 binaries, `--release --features cli`)                                                                                                             | 90m     |
| `hnsw-validation`     | same job                                                                                                                                                       | 120m    |
| `hnsw-recall`         | same job (`hnsw_recall_certification`)                                                                                                                         | 40m     |
| `text-index`          | same job (`text_index_recovery`)                                                                                                                               | 60m     |
| `memory-cycle-e2e`    | NEW (MEM-73-NIGHTLY, 2026-11-25) — the composed L0→L3 cycle e2e (`vantadb-mcp/tests/l0_l3_cycle_e2e.rs`, `#[ignore]`) through `dev-tools/e2e-memory-cycle.ps1` | 30m     |
| `coverage-budget`     | NEW (owner decision (c) 2026-09-27) — `dev-tools/coverage-budget.ps1`: coverage report + per-directory budget (see §Coverage)                                  | 60m     |
| `release-dry-run`     | NEW — `cargo publish -p vantadb --dry-run` (packaging + verify, **never uploads** — release-plz remains the only publisher)                                    | 45m     |

- **Why a separate file, not a daily `certification.yml`** (decision evidence): the full suite
  contains jobs that are deliberately weekly — `stress-protocol` (~2h), `memory-concurrency`,
  `mutation-test` (non-gating by design) — and running them daily multiplies flake exposure without
  adding per-day signal. The nightly subset covers the failure-critical lanes; the full suite stays
  weekly (see §"Running Heavy Certification Manually").
- **Reception point for slow gates:** gates measured >5min in the fast gate are moved here (HARD-01
  stop condition; e.g. future `cargo semver-checks` / public-api snapshot steps land as jobs in
  `nightly.yml`).
- **Coverage (owner decision (c) 2026-09-27):** the per-directory coverage budget runs here (job
  `coverage-budget`); the local gate keeps it on-demand only (`verify.ps1 -IncludeCoverage`) — see
  §"Coverage — Report & Per-Directory Budget".
- **Schedule:** daily 05:00 UTC — deconflicted (FIND-141): bench nightly 02:00, full cert Sun 03:00,
  OCR nightly 04:00.
- **Notification:** on failure, `notify-failure` opens (or comments on) the auto-issue
  `[Nightly] Heavy certification subset failed` listing the failed jobs; `issues: write` is granted
  **only** on that job (RULES.md §4). Badge: README (`nightly.yml` workflow badge).
- **Command coupling:** the job commands are copies of their `certification.yml` counterparts - a
  test-binary list change edits both files together (same coupling rule as `.config/nextest.toml`
  structural exclusions).
- **Composed memory cycle (MEM-73-NIGHTLY, 2026-11-25):** job `memory-cycle-e2e` runs the
  `#[ignore]`d L0→L3 e2e (`vantadb-mcp/tests/l0_l3_cycle_e2e.rs`) — one real `vantadb-server --mcp`
  process, JSON-RPC over stdio, a scheduler tick, then L0→L1→L2→L3 and `memory_recall` without any
  `memory_put`. It closes the recommendation from the MEM-73 review: an e2e that only runs when
  somebody remembers it rots in silence.
  - **Not in push/PR** (class `FIND-727`/`FIND-739`): it spawns a child process and a scripted LLM
    endpoint on an ephemeral port, and this file's `pull_request:` trigger matches `src/**` — hence
    `if: github.event_name != 'pull_request'`.
  - **Single entry point:** the YAML calls `pwsh -NoProfile -File dev-tools/e2e-memory-cycle.ps1`
    (build → FIND-741 SHA gate → `nextest --run-ignored`). No command is inlined, so build/gate/test
    cannot drift between the manual lane and CI.
  - **No `continue-on-error`** (Regla 2): a red run here means the composed cycle is broken; the
    test gets fixed, the job is not muted.
  - **Linux only:** the e2e is OS-agnostic (spawns the binary, `git`, a loopback port); the Windows
    lane is the developer's local run of the same script, so a second runner adds spawn/socket flake
    surface without new signal.
  - **The model is scripted by design** (no ollama, no key in CI): the runner path
    (`VANTADB_INGEST_*` → `ConcreteRunner::Ollama` → HTTP → parse) is real; what is proven is the
    composition, not model quality.
  - **Budget:** 30 min. The e2e is measured (1.45 s local; MEM-73 recorded 3.5-4.2 s wall). The
    build is not: 525 s is a local **warm** run of the exact job command (2026-11-25, Windows/MSVC)
    — a floor, not the CI figure. A cold checkout adds a dependency compile, so the CI number stays
    an estimate until the first run records it. The build half is larger than one binary because
    nextest builds all 27 `vantadb-mcp` test targets before filtering. 30 min is ~3.4x that floor
    and matches this file's ceiling for compile-heavy jobs (`failpoint-tests`: 30 min, with fewer
    target binaries than this one). Tighten after the first scheduled run.
  - **Who looks when it fails:** it is in `notify-failure`'s `needs`, so a red run opens (or
    comments on) the `[Nightly] Heavy certification subset failed` auto-issue listing this job.

### 2c. Excluded-binary coverage ledger (FIND-752, 2026-11-26)

The `default-filter` of `.config/nextest.toml` excludes 55 heavy binaries by name (the full
lane contract for all of them is §"Structural exclusions"; this ledger keeps the test-count detail
for the seven it tracked). For six of them
the exclusion was *documented but never measured*: nobody had counted how many tests they hold, or
whether a healthy lane runs them at all. Counted on 2026-11-26 against `gh`, the answer is **154
tests in the six binaries, of which 118 (77 %) had no lane that executes them** — **0 after
`FIND-766`**, in three steps: `FIND-768` recovered the 14 that `snapshot_certification`'s selector
silently skipped, `FIND-767` wired the 6 of `security_audit`, and `FIND-766` took the remaining 98
(96 `cli_tests` + 2 benchmarks) out from behind a dataset gate they never consumed. A seventh row,
`chaos_migration`, did not come from that count: it joined on 2026-12-06 with `FIND-1017`, because
its exclusion had *one* lane (weekly) and none in development. "Wired", not "measured": none of the
three has produced a run at the time of writing, so the rows of those three below state what the
lane now selects, and the task file of each one says what is still unproven. No row says "does not
run" any more — that is the whole point of the ledger.

| Binary                   |                                                                                   Tests | Lane today                                                                                                                                                                              | Last real result                                                                                                                                  | Verdict                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------ | --------------------------------------------------------------------------------------: | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `benchmark_internal`     |                                                                                       1 | `certification.yml` → job `other-heavy`, phase `02-vantadb-dataset-free` (since `FIND-766`)                                                                                             | run `45800950632` (2026-11-26): **failure at the TBH-01 dataset gate, both test steps `skipped`** → 0 success / 37 failure over 39 scheduled runs | **wired to run** 1 of 1 — **no run yet** (this lane has never produced one). It never needed the dataset it was gated on: it builds its own 10k synthetic corpus (`tests/benchmark_internal.rs:40`, zero references to `data/benchmark`)                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `benchmark_datasets`     |                                                                                       1 | `certification.yml` → job `benchmark-datasets`, **own job and own `name:`** (since `FIND-766`)                                                                                          | same run: never executed                                                                                                                          | **wired to run** 1 of 1 — **no run yet**. It is the only test that reads `data/benchmark`. A missing GloVe now reds a job named after the dataset instead of the job that owns every other test; without the dataset it returns early in green (`tests/benchmark_datasets.rs:18`), which is why the TBH-01 gate sits in front of it                                                                                                                                                                                                                                                                                                                                          |
| `cli_tests`              |                                                                                      96 | `certification.yml` → job `other-heavy`, phase `01-vantadb-cli-tests` — **its own phase, one count, since `FIND-766`**                                                                  | same run: never executed                                                                                                                          | **wired to run** 96 of 96 — **no run yet**. When it runs it proves itself: the phase counts its population with `nextest list` and compares it against its JUnit (`listed == executed`, the `FIND-768` pattern), and the phase exists for this binary alone so emptying it cannot hide behind ten siblings. CI and the local nextest gate still exclude the binary, which is why this lane is its only home                                                                                                                                                                                                                                                                  |
| `concurrency_parity`     |                                                                                       5 | `certification.yml` → job `memory_concurrency`                                                                                                                                          | run `45598671538`: **success** → 36 success / 0 failure / 3 skipped in 30 d                                                                       | **runs** 5 of 5 — `test_triple_backend_parity_validation` is `#[cfg_attr(not(feature = "rocksdb"), ignore)]` and this lane passes `--features rocksdb`, so the ignore is not applied                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `snapshot_certification` | 56 with `--features failpoints` (59 in phase 04, which adds 3 `encryption`-gated tests) | `snapshot-certification.yml` phases 03/04/05                                                                                                                                            | run `45802050950` (2026-11-26): **success** → 39 success / 6 failure / 3 cancelled in 30 d                                                        | **runs the whole binary** since `FIND-768` (2026-11-26): phases 03/04 select `binary(snapshot_certification)` instead of `test(snapshot) or test(pending_restore) or test(schedule)`, which matched only 42 of 56 and left 14 unexecuted (4 `export_format_*`, `find319_child_flag_ignores_empty_values`, 5 `vantafile_*`, 4 `wal_*`). `run_phase` now counts the **target** with `nextest list` before running and fails when the phase's JUnit reports a different number (`listed == executed`, one line per phase in `listed-vs-executed.txt` — that file, not this cell, is the authoritative per-phase count); `--no-tests fail` only ever covered the empty selection |
| `security_audit`         |                                                                                       6 | `certification.yml` → job `security-audit` (`FIND-767`)                                                                                                                                 | new lane, weekly (Sun 03:00) + dispatch; first run pending                                                                                        | **runs** 6 of 6 - own job at the end of the file, isolated from `other-heavy`; `--ignore-default-filter` cancels the exclusion and `--no-tests fail` turns an empty selection **red**. Measured 63-89 s, which is why it is not a per-PR lane                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `chaos_migration`        |                                                             2 (`--features failpoints`) | `ci-rust.yml` → job `test` (Linux, **required**), step `Feature-gated suite — chaos witness`, `--profile chaos` — **since `FIND-1017`**; `certification.yml:1257` keeps the weekly copy | before `FIND-1017`: **0 executions in any `develop` gate**; the only lane was the weekly one                                                      | **runs** 2 of 2 on every Rust push, in its own `nextest run` with its own `--no-tests=fail` (review O1 de `FIND-1006`: una unión comparte el chequeo y deja verdes las mitades vacías). Cost, measured 2026-12-06: `+1` crate (`fail`, 132→133 normal deps by `cargo tree`), **4.1 s** of execution (3.7 + 0.4, measured by `FIND-186`), **+1.5-4 min once** for its feature fingerprint (the `FIND-1015` analog), shared with the TUI suite so only one rebuild is paid. No `retries` since `FIND-1063` (2026-12-20, owner decision): this profile declares no `junit`, so a passing retry leaves no evidence of the failed attempt and hides a race; `[profile.audit]` keeps `retries = 1` because its junit records the failed attempt. `certification.yml:1241` still records the suite as flaky-prone, so pre-existing flakes now show red on purpose                                                                                                     |

**How these numbers were obtained** (repeatable; the full evidence lives in
[`docs/dev/tasks/FIND-752.md`](../tasks/complete/FIND-752.md)):

```bash
# inventory — the default filter is what hides them, hence --ignore-default-filter
cargo nextest list -p vantadb --ignore-default-filter --run-ignored all \
  -E 'binary(benchmark_internal) or binary(benchmark_datasets) or binary(cli_tests) \
      or binary(concurrency_parity) or binary(snapshot_certification) or binary(security_audit)'
# 154 tests (1 + 1 + 96 + 5 + 45 + 6)

# what the snapshot lane actually selects, with the features that lane builds
cargo nextest list -p vantadb --ignore-default-filter --run-ignored all \
  --features failpoints --test snapshot_certification \
  -E 'test(snapshot) or test(pending_restore) or test(schedule)'
# 42 of 56

# per-job conclusions for every scheduled run in the window
gh run list --workflow certification.yml --created ">=2026-10-27" --limit 200 \
  --json databaseId,event,conclusion
gh api repos/{owner}/{repo}/actions/runs/<id>/jobs --jq '.jobs[] | "\(.conclusion) \(.name)"'
```

**The three states this ledger separates.** From outside, "excluded from the fast filter" looks the
same whether the test (1) runs in another lane and passes, (2) runs and fails, or (3) does not run
anywhere. Only (3) is the hole. `other_heavy` is the reason the distinction matters: it has not
produced a single green run in 30 days, and it fails **before** the test step, so its three binaries
are not "failing tests" — they are tests nothing executes. The immediate cause is `FIND-328`'s fix
(download before the dataset gate) sitting in `develop` 552 commits ahead of `main`, which is the
tree the schedule actually runs. `FIND-766` closed that hole on 2026-11-26: the dataset moved to its
own job, the tests no longer sit behind it, and **those two jobs** now check out `develop` on
`schedule` (the other ~20 jobs of that workflow still measure `main` — declared as debt in that task
file). No run has confirmed any of it yet: the scheduled lane runs the YAML of the default branch,
so until this lands on `main` the cron keeps executing the single-job version, and only a
`workflow_dispatch` on `develop` can exercise it. The sentence above therefore records the state
that motivated this ledger, not its current one.

**Rule for the next exclusion:** a binary added to `default-filter` must appear in this table with
the lane that runs it and the command that counts it. An exclusion without a named green lane is the
fast gate quietly shrinking.

### Coverage — Report & Per-Directory Budget (nightly) + CI canonical gate (HARD-02)

**Decisions (owner):** 2026-09-26 (a) — the local gate no longer blocks on a global line-coverage
threshold; coverage becomes a **report + per-directory budget** (ratchet). 2026-09-27 (c) — the
report+budget **moves out of the local fast gate** into the nightly lane (`nightly.yml` job
`coverage-budget`, script `dev-tools/coverage-budget.ps1`), restoring the local fast-gate `<5 min`
target (see §"Fast Gate wall-time measurement"). The CI canonical gate (**ADR-0018: root crate
≥80%**, `ci-rust.yml` coverage job) is **unchanged** by both decisions. Rationale (R1): a single
global threshold is a lossy gate — a per-directory ratchet keeps the signal localized and loud, and
the coverage re-run was the dominant cost of the local lane.

**Where it runs:**

| Lane                     | Command                                                                                                 | Semantics                                                                                                   |
| ------------------------ | ------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Nightly (enforcement)    | `pwsh dev-tools/coverage-budget.ps1` — `nightly.yml` job `coverage-budget` (ubuntu-latest, timeout 60m) | JSON report + budget; exit 1 only on explicit bucket violation; JSON uploaded as `coverage-report` artifact |
| Local on-demand          | `pwsh dev-tools/coverage-budget.ps1` (or `pwsh dev-tools/verify.ps1 -IncludeCoverage`)                  | same script, same budgets                                                                                   |
| CI canonical (unchanged) | `ci-rust.yml` coverage job                                                                              | root crate ≥80% (ADR-0018)                                                                                  |

**Command (exact — regenerates the report artifact):**

```bash
cargo llvm-cov nextest --profile audit -p vantadb \
  --no-default-features --features cli,fjall,memmap2,fs2,roaring \
  --build-jobs 1 \
  -E "not test(/deserialize_absurd_node_count/) and not test(/test_search_with_bizarre_text_query/) and not test(/test_malformed_payload_extremely_large/)" \
  --json --output-path <target-dir>/coverage-report.json
```

`--build-jobs 1` is the flag `dev-tools/coverage-budget.ps1:77` (the nightly job) runs: coverage
is a report compared against a baseline measured with this exact command, the job budget is
60 min, and wall time is not what it gates. Raising it is a new measurement, not a default to
inherit.

Without re-running tests, the JSON can be re-generated from collected profdata with
`cargo llvm-cov report --json --output-path <target-dir>/coverage-report.json`.
`dev-tools/coverage-budget.ps1` runs the full command, aggregates `data[0].files` by directory
(`src/<dir>`; `src/<file>.rs` → `src (root files)`) and compares each bucket against the budget
table. **Fail rule:** a budgeted directory below its budget fails the script (explicit ratchet
violation); non-budgeted directories are report-only.

**Per-directory budget** (baseline measured 2026-09-26, Windows MSVC box, full pass 2263/2263 with
the command above; re-checked 2026-09-27 via `cargo llvm-cov report --json` aggregation — stable;
budget = baseline rounded − 1.0 pt; the mechanical copy lives in `dev-tools/coverage-budget.ps1`
`$CoverageBudget` and mirrors this table — update both together. Platform note: the nightly runs on
ubuntu-latest while the baseline is Windows; expected delta <1pt (only 24 `cfg(windows/unix)` lines
across `src/`) — if the first ubuntu run legitimately differs, recalibrate the baseline from the
uploaded `coverage-report` artifact and record it here):

| Directory          | Baseline (lines) | Budget | Command                                   |
| ------------------ | ---------------- | ------ | ----------------------------------------- |
| `src (root files)` | 91.0%            | 90.0%  | command above (via `coverage-budget.ps1`) |
| `src/vector`       | 95.7%            | 94.7%  | idem                                      |
| `src/index`        | 87.4%            | 86.4%  | idem                                      |
| `src/storage`      | 84.3%            | 83.3%  | idem                                      |
| `src/sdk`          | 90.1%            | 89.1%  | idem                                      |
| `src/parser`       | 97.2%            | 96.2%  | idem                                      |

**2026-12-31 recalibration (`src/storage` only):** the first enforced nightly run after the
nightly concurrency repair (`53055551942`, job `coverage-budget`) measured `src/storage` at 84.3%
(6525/7736 lines) against the 88.0% budget calibrated on 2026-09-26. In the 3 months since, the
directory grew to 7736 lines with low-coverage new code (`snapshot.rs` 66.2%, `init.rs` 77.4%,
`coordinators.rs` 61.3%, `probe.rs` 24.1%). The quarterly review was due 2026-12-26; the owner
signed off (question 2026-12-31) recalibrating the baseline to the measured 84.3% and the budget
to 83.3% (baseline -1.0 pt), recorded from the uploaded `coverage-report` artifact. All other
buckets were within budget and unchanged. Next review: 2027-03-31.

**History / supersession:** this replaces the P2-06 local wiring (`--fail-under-lines 60` blocking
in `verify.ps1`, removed 2026-09-27 by HARD-02), re-anchors the TBH-21 review cadence (previously
tied to the `60` literal), and supersedes HARD-02's interim placement of the report+budget in
`verify.ps1` (owner decision (c) moved it to the nightly the same day). P2-06's original intent
(mechanical coverage enforcement) survives as the per-directory budget + the untouched ADR-0018 CI
gate.

**Review cadence (TBH-21, re-anchored):**

| Field               | Value                                                              |
| ------------------- | ------------------------------------------------------------------ |
| **Budgets**         | per-directory table above (baseline − 1.0 pt)                      |
| **Review cadence**  | **Quarterly** (every 90 days)                                      |
| **Last reviewed**   | 2026-12-31 (revision trimestral vencida 2026-12-26; owner sign-off) |
| **Next review due** | 2027-03-31 (or earlier if a budget violation is observed)          |
| **Owner**           | `vanta-lead` (release/CI orchestrator)                             |
| **Source of truth** | This section + `dev-tools/coverage-budget.ps1` (`$CoverageBudget`) |

**What "review" means:** at each checkpoint, regenerate the report with the command above (or
download the nightly `coverage-report` artifact) and compare each budgeted directory against its
baseline. If a bucket climbed materially (e.g. ≥+5 pt), ratchet baseline/budget upward in both
places. Lowering a budget requires a documented justification and the same owner sign-off as the
original decision. If `cargo-llvm-cov` is missing, the script prints a warning and exits 0 (missing
tool never blocks `just verify`).

**Test exclusion:** cargo-llvm-cov excludes `tests/` directories and `*_tests.rs` files from the
report by default; bench files outside `src/` are excluded from budgets by the `src/*` bucket
filter. The `-E` filter is the same RESOURCE-GUARD exclusion set documented in §"Fast Gate Test
Exclusions" (single source: `dev-tools/gate-common.ps1` `Get-FastGateFilter`).

**Policy decision (COV-004, 2026-08-09):** the strategic coverage policy — root crate vs workspace
aggregate vs per-runner binding measurement — is decided in
[ADR-0015](../../dev/architecture/adr/ADR-0015-coverage-policy.md) (accepted, owner TBD). In force:

- Gate canónico (ADR-0018, supersede ADR-0015 §D1): root crate antadb ≥ 80% line (baseline 81.40%).
  Workspace aggregate (root + antadb-python, 72.76% medida) se reporta solo para visibilidad. Nunca
  bajar el umbral de 80% para acomodar un baseline. to accommodate a baseline.
- Bindings are measured on their native runners: Python wrapper coverage ≥ 85% via pytest;
  WASM/MCP/server carry no coverage gate while experimental (Tier 3).
- No new `--fail-under` gate is added for the aggregate. Revisit on release or when a binding
  graduates from experimental.

### 3. Docs Gate (`docs-gates.yml`)

Gate de documentación (no existe `gate-docs.yml`; el workflow real es `docs-gates.yml`): links internos, frontmatter/orphans
(`scripts/docs/check-docs.mjs`), índices generados, estructura, `markdownlint-cli2` con baseline 0,
superficie de API pública, ejemplos Python, docstrings, secretos, rustdoc y doctests, más los gates de
versión (API/packaging/manifests) y el inventario de workflows (compara el número declarado en este
fichero contra `.github/workflows/`). Los jobs son los del fichero y no se enumeran acá (una lista
copiada envejece): ver `docs/dev/workflow/docs-gates.md` y
`rg -n '^  [a-z][a-z0-9-]*:$' .github/workflows/docs-gates.yml`.

Corren en push/PR a `main`+`develop` **sin filtro de `paths:`** (`FIND-765` en `pull_request`,
`FIND-816` en `push`): un workflow que no dispara no reporta nada, y sus contexts *required* quedan en
`Expected` para siempre. Los patrones de scope viven ahora en el `env.PATTERNS` del job
`docs-scope`, que decide si corren los 3 jobs caros (`doc-examples`, `doctests`, `rustdoc`). También
corre en schedule semanal y dispatch.

**Required checks:** los decide el ruleset de GitHub, no el repo. De este workflow hoy son required 4
en `develop` (`Internal links resolve`, `Frontmatter schema, kind agreement, orphans`, `Generated
indexes are current`, `Generate API reference (rustdoc)`) y 7 en `main` (los 4 + `Check npm package
versions match workspace`, `Check API Docs Version`, `actionlint (workflows lint + inventory
gate)`). Se leen con
`gh api repos/ness-e/Vantadb/rulesets/<id> --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'`;
agregarlos o quitarlos es acción del owner (patrón `FIND-1012`).

**`ci-rust.yml` quedó igual** (`FIND-770`): `paths` fuera de `on.pull_request`, `on.push` con sus 24
intactos, y el filtro **dentro** con un job `rust-scope` *fail-open* que alimenta la guarda de
`clippy`/`semver-checks`/`public-api-snapshot`; los **9** jobs con `needs: clippy` se omiten por
dependencia. Así los **14** contexts de `develop` se reportan siempre. Coste medido del arreglo:
**~570 s (6,3 %)** frente a los **9062 s / 69 min** que costaría quitar el filtro sin más. El
precio, declarado: en un PR sólo-docs, **6 de los 10** contexts de Rust quedan `skipped` **sin
medir**.

### 4. Platform ops (`platform-ops.yml`)

Análisis CodeQL para Rust (push/PR a `main` + semanal), dependency review y los gates de seguridad
de plataforma (SBOM, OSV). Sustituye a los antiguos `sec-codeql.yml`/`sec-codeql-30.yml`.

### 5. Fuzzing (dentro de `certification.yml`)

Los 4 targets de `cargo fuzz` (`fuzz_parser`, `fuzz_wal`, `fuzz_node_deserialize`, `fuzz_archive`)
se ejecutan como jobs de `certification.yml` (semanal/dispatch). **No hay `fuzz.yml`**; el harness
vive en `fuzz/` y su lock sigue gitignored (FIND-404).

### 6. Benchmarks (dentro de `nightly.yml` y `certification.yml`)

**No hay `heavy-bench-nightly.yml`.** Los benches ligeros corren en `certification.yml`
(`light-benchmarks`) y la serie pesada + `analyze`/`bench_regression` en `nightly.yml` (job
`bench-informational`). El gate `perf-bench.yml` se retiró el 2026-10-29 (ver
`docs/user/operations/BENCHMARKS.md` §20).

#### FIND-317 — `bench-canonical-p99-informational.yml` retirado; presupuesto del sucesor

**Decisión: el archivo standalone queda retirado y no se resucita. La capacidad vive en
`nightly.yml` como dos jobs —`toolchain-check` en la lane de PR y `bench-informational` en la lane
programada— con presupuesto medido y `CATEGORY: INFORMATIONAL`.**

Por qué el archivo no puede volver: la fila original decía "30+ corridas canceladas, check rojo
permanente" y el comando de triage que traía **no podía encontrar nada**, porque el workflow ya no
existe. `gh run list --workflow bench-canonical-p99-informational.yml` devuelve
`HTTP 404: workflow … not found on the default branch`; el archivo se borró en `2ba62d46f`
(2026-10-15) al absorberlo CI-08/SRV-10 en `nightly.yml` (`nightly.yml:29-33`). Es la misma clase de
fallo que `FIND-328`: una fila que nombra un archivo inexistente deja el rojo invisible. Un nombre
de workflow que apunta al vacío no puede ser un check.

Evidencia de que el sucesor **sí** completa y **sí** publica (corridas 44228761011 y 44228771621,
2026-11-18, leídas con `gh run view <id> --json jobs`):

| Job                                             | Duración medida       | Conclusión |
| ----------------------------------------------- | --------------------- | ---------- |
| `Toolchain compiles bench (release, no run)`    | 9m42s / 9m06s         | success    |
| `Run canonical_p99 vs baseline (informational)` | **159m39s / 145m02s** | success    |

La hipótesis "hang vs lentitud extrema" queda resuelta del lado de **lentitud**, con el número del
propio runner: `insert_100k_1536d` tarda `698.16 s` por iteración y Criterion necesita 10 muestras ⇒
`7030 s` estructurales (117 min), más 86 s de compilación y 40 s de search. El step no se cuelga:
recolecta sus muestras y termina.

**Presupuesto declarado** (Regla 9: medido, no estimado):

| Gate                  | Timeout | Máximo medido | Margen |
| --------------------- | ------- | ------------- | ------ |
| `bench-informational` | 240 min | 159m39s       | 1.5×   |
| `toolchain-check`     | 30 min  | 9m42s         | 3.0×   |

Reglas que se derivan:

- **Must:** `bench-informational` corre en `schedule`/`workflow_dispatch`, nunca en la lane de PR
  (`if: github.event_name != 'pull_request'`). Un gate de 2h30 no es una señal de PR, y en PR
  publicaba `stable_count: 0` — sin baseline comparable, la maquinaria de regresión no podía
  disparar nunca.
- **Must:** el job lleva `concurrency` propio con `cancel-in-progress: false` (misma forma que
  `failpoint-tests`), para que un merge a `main` no mate un bench de 2h30 a mitad de vuelo. **Must
  not:** reutilizar el grupo de concurrencia del workflow — esa colisión es la causa raíz de
  `FIND-716`.
- **Must:** `toolchain-check` (compile-gate `--no-run`, 9 min) se queda en la lane de PR: es el
  `consumo guard` de `BENCHMARKS.md` §11 y es barato.
- **Must not:** subir el `timeout-minutes: 240` sin una medición nueva que lo justifique. El margen
  actual es 1.5×; se subió 90 → 240 en 2026-10-07 (`93b201a76`) y esa fue la última vez que se tocó
  sin medición.
- **Must not:** recrear `bench-canonical-p99-informational.yml`. Si hace falta un check nuevo de
  bench, se añade como job de `nightly.yml` o de `certification.yml`, que es donde el inventario y
  esta política lo esperan.
- **Categoría:** `INFORMATIONAL` (Regla 2 de `AGENTS.md`). Todos los `continue-on-error` del job
  llevan su `# CATEGORY: INFORMATIONAL`; esta decisión **no añade ninguna exención nueva**.

**Dos deudas vivas que esta decisión no paga** (fuera del alcance de `FIND-317`):

1. `docs/user/operations/BENCHMARKS.md:454` todavía cita el archivo retirado como el lugar donde se
   evalúa el `>10%`; el destino real es el job `bench-informational`.
2. `main` sigue sirviendo el bench `1536d` (`const DIM: usize = 1536;`) mientras `develop` ya tiene
   GloVe-100d (`2b821184a`). Mientras no se sincronicen, la serie programada mide el corpus que
   `BENCHMARKS.md` §11 declara superseded y el comparador seguirá reportando `stable_count: 0` (sin
   baseline ⇒ nunca hay regresión que reportar). Owner: `vanta-tuner`.

### 7. Release verification (`release-verify.yml`)

Verificación post-release de assets y registries; renderiza su lista esperada desde
`release-manifest.json` (nunca hardcodea).

### 8. Demo acceptance (`demo-acceptance.yml`)

Smoke E2E del flujo demo/showcase (dispatch y paths de `examples/`, `vantadb-server/`).

### 9. MCP registry (`publish-mcp-registry.yml`)

Publica `server.json` en el registro MCP (dispatch). Requiere `MCP_REGISTRY_TOKEN`.

### 10. CI Fleet (`ci-fleet.yml`) y `ci-gate.yml`

`ci-fleet.yml` corre la matriz de jobs complementarios; `ci-gate.yml` es el agregador que exige
todos los checks requeridos (su lista `REQUIRED` **no** es el gate de merge: el que bloquea es el
ruleset de GitHub —`main` 16844590, `develop` 23692587—, y `REQUIRED` es un espejo manual que hay
que mantener alineado (con la excepción declarada en el header del propio workflow), porque un
context declarado solo allí reporta y no bloquea; `FIND-1012`).

### 11. Python Wheel Build & Publish (`release-wheels.yml`)

Builds the Python SDK on Linux (x86_64 and aarch64 cross via maturin-action's manylinux_2_28 cross
container), macOS, and Windows with `maturin`, installs the generated wheel by resolved path, and
runs the Python SDK smoke suite (native targets only — the aarch64 cross wheel is validated by its
platform tag and the PyPI install verify job). Manual TestPyPI upload is available only through an
explicit workflow input and the `TEST_PYPI_API_TOKEN` secret. Production PyPI publication and
signing remain deferred.

### 12. Weekly Adoption Metrics Collector (`metrics-collector.yml`)

Runs on a weekly schedule (`0 6 * * 1`) and via `workflow_dispatch` to collect ecosystem adoption
telemetry (stars, forks, PyPI/npm download stats) via `scripts/collect_adoption_metrics.py` and
commit the snapshot to `docs/dev/metrics/adoption.json` with `[skip ci]`.

### 13. Main Ancestry Gate (`main-ancestry.yml`)

Dedicated unfiltered workflow (`on.pull_request.branches: [main]`, no `paths:`/`paths-ignore:`) that
checks out `github.event.pull_request.head.sha` with `fetch-depth: 0` and verifies
`git merge-base --is-ancestor origin/main HEAD` on every PR targeting `main` (exempting
`release-plz-*` branches), preventing `develop → main` merges from reverting hotfixes that only
exist on `main` (FIND-455, FIND-633).

### 14. Electron native load (`ci-electron.yml`, DIST-21)

Compila `vantadb-node` en 3 OSes, carga el `.node` dentro de un proceso **Electron real**
(put/get/close/reopen sobre disco) y empaqueta con `electron-builder --dir` para verificar que
`asarUnpack: ["**/*.node"]` deja el binario fuera de `app.asar`. Dos fallos que ni vitest ni
`release-npm.yml` ven: ABI drift (`dlopen` falla en el cliente, no en CI) y `.node` dentro del asar.
`paths:` acotado a `vantadb/native/**`; el check **no** es required, porque con filtro de paths
quedaría `Pending` en todo PR que no toque el binding.

Dos detalles medidos en el primer run que llegó a Electron (`5a614422e`, 1/3):

- **Linux corre con el sandbox de Chromium desactivado.** Los runners de GitHub no pueden configurar
  el SUID sandbox (`setuid_sandbox_host.cc:172` → `chrome-sandbox … mode 4755` → `SIGTRAP`), así que
  los dos steps de Linux llevan `ELECTRON_DISABLE_SANDBOX: '1'`. Electron lo lee en
  `BasicStartupComplete()` (`shell/app/electron_main_delegate.cc`) antes de arrancar el sandbox —
  equivale a `--no-sandbox` — y al ser `env:` lo heredan los procesos hijos, incluido el ejecutable
  empaquetado que lanza el check de asar. Sólo en la ruta de test de CI: el paquete publicado y el
  `main` de un usuario conservan el sandbox, y aquí el proceso carga el `.node` propio en un runner
  efímero sin navegar contenido de terceros.
- **El artefacto de `--dir` no tiene la misma forma en las 3.** Windows `dist/win-unpacked/`, Linux
  `dist/linux-unpacked/` (`linux-arm64-unpacked` si el arch es no-default), macOS
  `dist/mac-arm64/<Producto>.app/` — un nivel **más abajo**, con `Contents/Resources/app.asar` en
  vez de `resources/app.asar`. Lo resuelve una tabla declarativa en
  `vantadb/native/tests/electron/artifact-layout.cjs` (referencias a `app-builder-lib` en la cabecera,
  self-check offline con fixtures de las tres formas) que exige **exactamente una** coincidencia
  completa; el JSON de éxito emite `artifactShape`. Las tres aserciones de asar (`.node` en
  `app.asar.unpacked/`, entrada sin `offset` + `unpacked: true` con tamaño de disco, ejecutable
  empaquetado que arranca y lee) son idénticas en macOS.

### 9. Release Workflows

| Workflow              | File                                                                      | Trigger                                                                                                                                                                                                                 |
| --------------------- | ------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Release Automation    | `release.yml`                                                             | Push to `main` — `release-plz` auto-version, changelog, tag, publish                                                                                                                                                    |
| Python Wheels         | `release-wheels.yml`                                                      | `workflow_dispatch` via fanout de `release.yml` sobre tag `v*.*.*` (FIND-467, `push.tags` eliminado por doble disparo), `pull_request` to `main` (paths src/python), o `workflow_dispatch` manual                       |
| NPM Publish (WASM+TS) | `release-npm.yml`                                                         | Tag `v*.*.*`, `pull_request` (paths wasm/ts), or `workflow_dispatch` — includes Fast Gate job `tests` (`npm ci && npm run build && npx vitest run`, measured 27s <5min, no `continue-on-error`, PR+tags gate per TS-06) |
| NPM Publish (Node)    | `release-npm.yml`                                                         | Tag `node-v*.*.*`, `pull_request` (paths node), or `workflow_dispatch`                                                                                                                                                  |
| PyPI Adapters         | `release-adapters.yml`                                                    | Tag `adapters-v*.*.*` or `workflow_dispatch` (TestPyPI)                                                                                                                                                                 |
| Binary Builds         | `release-binaries.yml`                                                    | Release published or `workflow_dispatch`                                                                                                                                                                                |
| SBOM Generation       | step en `release-binaries.yml` (ex `release-sbom.yml`, fusionado pre-pub) | Release con upload                                                                                                                                                                                                      |

## External Dependencies (Ollama/LLMs)

VantaDB integrates with external LLMs for embeddings and semantic queries. However, **integration
tests requiring network access to LLMs (like Ollama) are strictly excluded from the Fast Gate.**
They are either marked with `#[ignore]` or gated behind environment variables (e.g.,
`VANTADB_RUN_LLM_TESTS=1`). This ensures the core engine can be built and tested completely offline.

## Running Heavy Certification Manually

The `certification.yml` workflow runs automatically via a CRON schedule (weekly on Sundays at 03:00
UTC). The scheduled lane runs the local deterministic core certification jobs. SIFT-1M validation
and competitive benchmarks are manual opt-ins because they require external datasets. You can also
trigger it manually from the GitHub Actions UI:

1. Navigate to the **Actions** tab in the repository.
2. Select **HEAVY: Certification — All Tests** from the left sidebar.
3. Click **Run workflow**.
4. You can optionally check the boxes to include `SIFT-1M validation` or `Competitive benchmarks`.

## Docker Image Publishing — retired (2026-10-02)

Docker support was removed repo-wide by owner decision: the `docker-image` job was deleted from
`release-binaries.yml`, the Dockerfiles/compose files were removed, and deployment docs no longer
cover containers.

## Two measured non-findings - do not spend hours here (2026-11-28)

Both were investigated to the end and closed without a code change. They are written down so the
next agent does not re-derive them.

### The Windows cache DOES hit (it is not a cache bug)

Measured in runs `46146244316` and `46116019992`: `Cache hit for: v0-rust-windows-...`,
`Restored ... full match: true`, about **821 MB**. The roughly 13 min of `Tests (Windows)` is the
compilation of the workspace crates under the **test** profile, which `rust-cache` excludes **by
design** (`cache-workspace-crates: false`). `sccache` does not cover them either: on Windows it
registers `Compile requests 0`. Do not chase a lost cache - there is none. Only action taken:
`use-sccache` removed from every `rust-setup` call in `ci-rust.yml` (5 min saved, about -1 GB/day of
cache churn; measured 0 hits on Linux too, 0/218).

### Backlog rows with more than 11 pipes are CORRECT

Of 250 rows, 241 have exactly 11 pipes and 9 have more. The excess are `\|` ESCAPED inside a cell,
which is how CommonMark escapes a pipe in a table: **no cell is lost and no column shifts**. A check
that counts raw pipes would create 9 false reds. The harness contract splits on UNESCAPED pipes only
(`splitCells` in `dev-tools/check-harness-contract.mjs`, FIND-779 c) for exactly this reason.
