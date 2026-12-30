---
title: Error Observability — VantaDB
kind: runbook
status: active
description: "Every vantadb::Error (the Rust core error enum; surfaced to Python as an"
tags: [vantadb, operations, observability, errors]
---

# Error Observability — VantaDB

> Added by ERR-OBS-01 (2026-09-02). Companion to `docs/api/ERROR_HANDLING.md`
> (code contract) — this doc covers **capture and operation**: what an error
> carries, how to get it, how to watch for it.

## 1. The error chain

Every `vantadb::Error` (the Rust core error enum; surfaced to Python as an
`Error` subclass and to TS as a `DbError`) carries a full debugging chain. From
the client surface outward, in stable order:

| Layer | Surface | Contract |
|-------|---------|----------|
| `Display` | `e.to_string()`, HTTP bodies, `PyErr`/`JsValue` messages | Human-readable English message. Cross-language text — **never** parse it, never add telemetry to it. |
| `code()` | `VANTADB_*` one of ten canonical codes | Stable machine contract for branching/retry/alerting (`ERROR_HANDLING.md` §1). |
| `is_retriable()` / `recovery_hint()` | retry policy + operator guidance | See `ERROR_HANDLING.md` §2–§3. |
| `source()` | underlying cause chain (`#[source]`, `ChainedError::source`) | `anyhow` bins print the whole chain via `Debug` (`{:?}` = context + causes). |
| **backtrace** | `ChainedError::backtrace()` / `backtrace_str()` | Captured at construction (ERR-OBS-01). In `Debug` output only — deliberately **not** in `Display`, which would pollute cross-language error strings. |

The backtrace lives on `ChainedError` — the catch-all context carrier
(`Generic`, `WalError`, `BackendError`, `RestoreError`, `BackupError`,
`IqlError`, `CliError`, `SearchError`, `RuntimeError`). Simple variants like
`NodeNotFound` are fully explained by their fields + `code()`, so they carry
no backtrace by design.

## 2. Enabling backtraces

Backtrace capture is env-gated by the standard library (`std::backtrace`,
stable since Rust 1.65 — no nightly needed):

```sh
RUST_BACKTRACE=1    # classic gate
RUST_LIB_BACKTRACE=1 # library-only override (wins over RUST_BACKTRACE)
```

- When enabled, every `ChainedError::msg(..)` / `with_source(..)` holds a
  `Captured` backtrace — visible in `{:?}` and via `backtrace_str()`.
- When disabled, capture is a cheap cached env check returning `None`; there
  is no per-error cost in production default configs.
- Capture happens **in the error constructors only**. Errors are the cold
  path (~µs per capture); the design note and upgrade path are marked
  `// ponytail:` in `src/error.rs`.

## 3. Structured log levels (HTTP server)

`src/server/errors.rs` logs every `vantadb::Error` crossing the HTTP boundary
with stable, bounded fields:

```
WARN  error.code=VANTADB_NOT_FOUND   error.retriable=false error.hint="…"  vanta request failed
ERROR error.code=VANTADB_IO_ERROR    error.retriable=true  error.hint=""   vanta request failed
```

| Status class | Level | Meaning | On-call action |
|--------------|-------|---------|----------------|
| 4xx | `WARN` | client mistake | watch trends, don't page |
| 5xx | `ERROR` | server-side invariant broke | investigate |

Panicked query tasks map through `panic_error_response` → `ERROR` + sanitized
generic 500 body (AUDREP-32: panic detail stays server-side).

Fields never carry message text, node IDs, or user content — only the ten
canonical codes — so pipelines and the §4 metric label stay low-cardinality.
Telemetry init: `src/server/telemetry.rs` (`init_telemetry`, JSON/fmt/OTEL).

## 4. Error-rate metric (`vantadb_errors_total`)

Wired on the **in-tree** registry `src/metrics/`
(`prometheus` crate — no external `metrics` dep was added). One counter,
incremented at the single HTTP error choke point
`src/server/errors.rs::log_vanta_error`, so both error envelopes
(`query_error_response`, `vanta_error_response`) feed the same series exactly
once per served error:

```
vantadb_errors_total{code="VANTADB_NOT_FOUND"} 12
vantadb_errors_total{code="VANTADB_IO_ERROR"} 3
```

`code` is the only label and takes one of the ten canonical `VANTADB_*` codes
from `Error::code()` (enum-derived — cardinality ≤ 10, safe for scrape
and alerting). Registration lives in `src/metrics/core/registry.rs`
(`ERRORS_TOTAL`); the increment helper is `crate::metrics::record_vanta_error`.

**Feature gate:** the counter (like every registry metric) is behind
`--features prometheus`; serve the scrape with `--features server,prometheus`.
Without the feature the call is a no-op and error rates stay derivable from
the structured `ERROR`/`WARN` log lines in §3.

## 5. Alerting example

Symptom-based, per the plan's rollout gate (§ Error-handling excellence) —
implementable on `vantadb_errors_total` (§4):

```yaml
# page when server-side failures spike over the 7-day baseline
- alert: VantaServerErrorRateSpike
  expr: |
    sum(rate(vantadb_errors_total{code=~".+"}[5m])) > bool 2
    *
    (sum(rate(vantadb_errors_total{code=~".+"}[7d])) / 2016)
  for: 5m
  labels: { severity: page }
  annotations:
    summary: "5xx error rate > 2× baseline"
    runbook: docs/user/operations/OBSERVABILITY.md
```

Without the `prometheus` feature build, the equivalent log-pipeline query is
the count of level=ERROR lines with `error.code` present. Alert on the 5xx
class (or the total rate); never alert per individual code — the codes are
dashboard slices, not page conditions.

## 6. Panic boundaries (catch_unwind evidence)

Verified 2026-09-02 (ERR-OBS-01): every FFI/process boundary already traps
panics — no new `catch_unwind` wrappers were needed.

| Boundary | Mechanism | Evidence |
|----------|-----------|----------|
| **Python (PyO3 0.29)** | every `#[pyfunction]`/`#[pymethods]` call is wrapped in `std::panic::catch_unwind` and re-raised as `pyo3_runtime.PanicException` (derives `BaseException`) | `pyo3-0.29.0/src/impl_/trampoline.rs:301` (`PanicTrap` + `catch_unwind`), `pyo3-0.29.0/src/panic.rs` |
| **WASM (wasm-bindgen)** | a Rust panic becomes a wasm trap (`unreachable`) — surfacing in JS as a catchable `WebAssembly.RuntimeError` — with the message/stack logged to `console.error` via `console_error_panic_hook` (no unwind; instance must be recreated after a trap) | `vantadb/wasm/src/lib.rs:2245` (`console_error_panic_hook::set_once()` inside `init()`, `2243-2253`); JS callers `try/catch` the trap — see §6.1 |
| **HTTP server** | query tasks run in `tokio::spawn`; panics are caught by tokio's task boundary (`JoinError`) and mapped to the sanitized `panic_error_response` | `src/server/handlers.rs:129,192,678` |
| **CLI / server bins** | `anyhow::Result` main + `.context()` prints the full chain (context + sources) on stderr | `src/bin/vanta-cli.rs:26`, `vantadb-server/src/main.rs:31` |

`vantadb::Error` → binding conversions (`map_vanta_error`, `to_js_err`) route
*expected* failures as typed errors/exceptions; the rows above cover the
*unexpected* (panic) path only.

### 6.1 WASM panic policy & fuzzing evaluation (FIND-1140)

- **Trap semantics (`wasm32-unknown-unknown`):** Rust panics do not unwind on
  the default `wasm32-unknown-unknown` target; they execute the WASM
  `unreachable` instruction, which JS observes as a catchable
  `WebAssembly.RuntimeError`. `console_error_panic_hook::set_once()`
  (`vantadb/wasm/src/lib.rs:2245`) only logs diagnostics to `console.error`
  before the trap — it does **not** catch or recover from panics, and
  `std::panic::catch_unwind` cannot intercept them.
- **Post-trap contract:** Because no Rust destructors run on a trap, internal
  state and locks inside the trapped WASM instance may be left inconsistent.
  After catching a `WebAssembly.RuntimeError`, JS callers **must** discard the
  `Client` / module instance and recreate it rather than continuing to call
  methods on it.
- **No-panic production boundary:** Expected failures in `vantadb-wasm` return
  `Err(JsValue)` via `to_js_err` (never `panic!`, `unwrap()`, `expect()`, or
  `unreachable!` in production code). The `FIND-152` guard in
  `vantadb/wasm/src/worker.rs:237-243` follows the same rule (note: its comment
  states a panic "aborts the host"; in browser JS it throws a catchable trap
  and poisons the instance rather than aborting the tab).
- **Hook-override caveat:** `console_error_panic_hook::set_once()` invokes
  `std::panic::set_hook` unconditionally on its first run, replacing any
  previously installed hook (including `wasm-bindgen-test`'s own panic-capture
  hook for `#[should_panic(expected = "...")]` when `Client::new` runs first).
- **Tests:** `vantadb/wasm/tests/wasm_tests.rs` verifies both trap delivery
  after `init()` (`test_wasm_panic_traps_after_init`,
  `test_wasm_panic_trap_surfaces_as_runtime_error_in_js`) and non-trapping
  error returns on invalid inputs
  (`test_wasm_invalid_inputs_return_err_not_trap`).
- **Fuzzing decision:** No `vantadb-wasm` target was added to
  `fuzz/Cargo.toml` because:
  1. `cargo-fuzz` / `libfuzzer-sys` is Linux-nightly-only (cannot build/run on
     Windows hosts).
  2. `vantadb-wasm` depends unconditionally on `wasm-bindgen`, `js-sys`,
     `serde-wasm-bindgen`, and `vantadb` (`features = ["wasm"]`), so its
     `JsValue` entry points cannot be driven by raw `&[u8]` on host.
  3. The pure-Rust parsers and deserializers reachable from WASM (`query()` /
     `parse()` → `parse_query` / `parse_statement` / `parse_iql`, node/WAL and
     HNSW archive deserialization) are already fuzzed by
     `fuzz/fuzz_targets/fuzz_parser.rs`, `fuzz_node_deserialize.rs`, and
     `fuzz_archive.rs`.
  4. The only crate-local binary parser in `vantadb-wasm` is the 4-byte IEEE
     CRC-32 footer check in `vantadb/wasm/src/opfs.rs:465-487` (trivial
     `data.len() < 4` guard coupled to async OPFS `JsFuture`), which does not
     justify extracting artificial pure helpers just to fuzz it.

## 7. Verifying your instrumentation

- Force a 4xx (bad IQL) and a 5xx (e.g. closed DB) against the server →
  confirm one `WARN` / one `ERROR` line with `error.code=` present
  (`cargo test -p vantadb --lib --features server server::errors` covers the
  envelope + level-mapping logic).
- `RUST_LIB_BACKTRACE=1 cargo test -p vantadb --lib error::tests` → the
  backtrace test exercises the `Some` branch.
