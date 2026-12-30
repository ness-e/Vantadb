---
title: "ADR-0018: Coverage gate target — root crate (vantadb), not workspace aggregate"
kind: adr
status: accepted
description: "Accepted. Supersedes ADR-0015 §Decision #1 (the"
tags: [vantadb, architecture, adr, ci, coverage, quality-gates]
supersedes: docs/dev/architecture/adr/ADR-0015-coverage-policy.md
created: "2026-08-12"
owner: vanta-arch
---

# ADR-0018: Coverage gate target — root crate (vantadb), not workspace aggregate

## Status

Accepted. Supersedes [ADR-0015](./ADR-0015-coverage-policy.md) §Decision #1 (the
workspace-wide ≥ 80% gate target) — see §Decision #3 below. The remaining sections of
ADR-0015 stay in force.

> **Implementation gap (flagged 2026-09-29, closed 2026-12-15 by FIND-1062):** this ADR was
> DOC-ONLY by its own §Context — it decided the target without touching the workflow. At
> the time, the workflow enforced the **workspace aggregate**
> (`.github/workflows/ci-rust.yml` ran `cargo llvm-cov nextest --workspace` and gated
> `pct >= 80.0` over the aggregate, excluding only `vantadb-wasm/-server/-mcp`). The
> root-only scoping this ADR asked for was therefore **not implemented then**, and the step
> name cited the superseded ADR-0015 by name. The owner was not asked to treat the ADR as
> unimplemented because the decision itself is settled and in force.

> **Implemented 2026-12-15 (FIND-1062) for §Decision #1-#3:** the `coverage` job now
> enforces the gate on the root crate (`cargo llvm-cov report -p vantadb`) and the step is
> named "(>=80%, root crate, audit profile)" — the `audit profile` qualifier states the
> execution subset, §Decision #5 prescribed "(>=80%, root crate)". The workspace aggregate
> remains a report only.
> **§Decision #4 is still open:** the `audit` profile's default-filter still excludes
> `cli_tests` from execution (`.config/nextest.toml`), so the CLI suite does not lift the
> root number yet. It has no tracker yet: FIND-1036 covers durability/storage binaries, not
> `cli_tests`; a follow-up row is needed.
> The line numbers cited in the original note (`:411-424`, `:411`) were already stale when
> it closed: they do not point at the coverage job anymore. Numbers drift; the step name is
> the stable anchor.

## Context

The CI coverage gate lives in `.github/workflows/ci-rust.yml` (`coverage`
job). ADR-0015 recorded the policy but left it internally
inconsistent: its prose says "the gate stays workspace-wide ≥ 80%", while the
in-tree CI comment read "root-gate 80% en CI (bindings/wasm/server/mcp
miden en runners nativos)". The two cannot both be true, and this ADR resolves
the ambiguity.

Measured baselines (COV campaign, 2026-08-12):

- **Root crate `vantadb`: 81.40%** line coverage — above 80%.
- **Workspace aggregate (root + `vantadb-python` Rust glue): 72.76%** — below 80%.

So gating on the workspace aggregate fails the build on every run, while gating
on the root crate passes. At the time, the `coverage` job enforced `pct >= 80.0`
from `cargo llvm-cov report --json` after a `--workspace` run with
`vantadb-wasm/-server/-mcp` excluded; the in-tree comment documented the *intent*
as a root gate. The decision is to make that intent explicit and authoritative.

That task was DOC-ONLY: the CI YAML was not modified there. Implementing the gate
(scoping the measurement to the root crate) was a separate task.

## Decision

1. **Gate target = the root crate `vantadb`** at **≥ 80% line coverage**
   (`cargo llvm-cov` scoped to `-p vantadb`, or the `vantadb` package's percent
   read from the JSON). Matches the proven-passing baseline (81.40%) and is the
   meaningful quality signal — `vantadb` is the core library.
2. **The workspace aggregate (72.76%) is NOT the gate target.** It is diluted by
   binding crates whose behavior is validated more cheaply by their own native
   suites (pytest for Python, c8 for TS). Gating on it forces low-value Rust
   unit tests for binding glue and breaks CI on every run. The aggregate is
   still measured and reported for visibility.
3. **This supersedes ADR-0015 §Decision #1** ("workspace-wide ≥ 80%"): the
   authoritative gate target is the root crate.
4. **Binding policy (how bindings enter the gate):**
   - **Python (`vantadb-python`):** gated by pytest coverage on
     `vantadb_py/__init__.py` ≥ 85% in its own runner — not by llvm-cov. The
     Rust side of the binding is in the aggregate for visibility only, never
     individually gated (it is exercised by the Python suite).
   - **TypeScript (`vantadb-ts`):** measured via `c8` in `test-runner.mjs`
     (COV-002 resolved the `vitest`↔`vite-plugin-wasm` blocker). Add as an
     independent CI gate on the TS SDK (recommend start ≥ 70%, ratchet up). Not
     measured by cargo-llvm-cov (separate JS runtime).
   - **CLI binary tests (`cli_tests`, COV-003):** INCLUDE in the root coverage
     measurement. Remove any exclusion of the CLI binary / `cli_tests` from the
     coverage denominator so the ~2,500 ln of `src/cli_handlers/*` +
     `src/bin/vanta-cli.rs` count toward the root-crate gate. These are Rust in
     the root crate and must raise, not be carved out of, the root number.
   - **server / mcp / wasm:** experimental (Tier 3). Excluded from llvm-cov; no
     coverage gate until they graduate.
5. **Tooling debt (record, fix when the workflow is next edited):** the gate
   step is named "(>=70%)" but checks `pct >= 80.0`; rename it to
   "(>=80%, root crate)" and lock the enforcement to the `vantadb` package only.

## Consequences

- Pros:
  - One unambiguous, passing gate (root `vantadb` ≥ 80%) instead of a workspace
    number that fails by design.
  - Binding coverage cost allocated where cheapest (Python suite, TS c8) — no
    gaming the Rust gate to cover JS/Py glue.
  - CLI investment (COV-003) visibly lifts the root number rather than being
    excluded from it.
  - Resolves the ADR-0015 vs CI-comment contradiction for future agents.
- Cons:
  - The workspace aggregate (72.76%) has no enforced floor; a binding crate's
    Rust surface could regress without failing CI — mitigated by per-binding
    native gates (Python ≥85%, TS c8).
  - Experimental crates (server/mcp/wasm) still have no coverage signal until
    they graduate (accepted cost of the experimental policy).

## Recommended CI action (implementation — out of scope for COV-004)

1. Scope the coverage measure to the root crate:
   `cargo llvm-cov nextest --profile audit -p vantadb --features "cli,arrow,tls,opentelemetry" --lcov --output-path lcov.info --ignore-filename-regex '(tests/|benches/|packages/experimental|crash_injection)'`.
2. Enforce on the `vantadb` package percent:
   `cargo llvm-cov report --json -p vantadb ...` → `data[0].totals.lines.percent >= 80.0`.
3. Ensure `cli_tests` is NOT excluded from the root measurement.
4. Rename the gate step to "(>=80%, root crate)".

## Related

- `.github/workflows/ci-rust.yml` (`coverage` job)
- `ADR-0015-coverage-policy.md` (superseded §Decision #1; binding expectations preserved)
- `docs/dev/operations/CI_POLICY.md` (experimental crate policy)
- Plan `2026-08-12-cov-coverage` (COV-002 TS c8, COV-003 cli_tests)
