---
title: "ADR-0067: A pre-1.0 MINOR is the vehicle for the 0.10.0 breaking changes"
kind: adr
status: accepted
description: "the 14 accepted breaking families ship in 0.10.0 (pre-1.0 MINOR), not in 1.0.0 and not behind deprecated shims: release-plz's semver_check and cargo-semver-checks (with no --release-type) compute the same bump, and COMPATIBILITY.md + CHANGELOG carry the migration"
tags: [vantadb, architecture, adr, api, semver, release]
created: "2026-12-04"
---

# ADR-0067: A pre-1.0 MINOR is the vehicle for the 0.10.0 breaking changes

## Status

Accepted (2026-12-04). The change is **already shipped to `main`** and **not yet
published**: no tag, no crates.io/PyPI/npm artifact. This ADR exists because
`ADR Gate (public API)` (`ci-rust.yml`, `adr-gate`) correctly refused the
`develop → main` PR #296: the surface changed and no ADR accompanied it.

It records the **policy decision**, not the implementation — the implementation
is already in the tree and listed in
[`docs/api/COMPATIBILITY.md`](../../../api/COMPATIBILITY.md) § Pre-release deltas.

## Context and problem statement

Between `v0.9.0` (2026-10-20) and the `0.10.0` cut, `develop` accumulated **14
deny-level breaking families** plus two changed `pub` signatures. They are not
one decision: they are the residue of a de-bloat (`mod vantadb::engine` and its
`EngineStats`/`SourceType` removed), a feature demotion (`sysinfo` no longer
default), documentation tightening (`#[doc(hidden)]` on internal storage/crypto
fields), and the MCP onboarding fix (`cmd_mcp_init` / `inject_mcp_config` now
take the database path so the generated client config carries an **absolute**
`--db`).

`cargo semver-checks` reports them as 14 families; the count is in
[`COMPATIBILITY.md`](../../../api/COMPATIBILITY.md) with where each one lives.

The question this ADR answers is **not "should the API change"** — that was
decided, row by row, over ten weeks — but **how the change is versioned and
announced**, because the answer decides three things at once:

1. whether `release-plz` and the CI gate agree on the bump,
2. whether a consumer is told before or after they hit a compile error,
3. whether the project claims a stability level it does not have.

`ADR Gate` forced the issue: it fails a PR that changes the surface without an
ADR, and its own escape hatch (`[no-adr]` in the PR) was never used.

## Considered options

### O1 — Ship in `0.10.0`, a pre-1.0 MINOR (chosen)

- **Pros:** it is what the tooling already computes. `release-plz`'s
  `semver_check = true` maps `SemverCheck::Incompatible` to
  `VersionIncrement::breaking`, and in `0.x` that resolves to a **Minor** bump
  (`breaking(0.9.0) -> 0.10.0`). `cargo-semver-checks` agrees independently: with
  **no** `--release-type` it prints `Checking vantadb v0.9.0 -> v0.10.0 (major
  change)` and `no semver update required`, exit `0`. Two tools, one answer, and
  neither is told what to say. It also keeps `1.0.0` available for the day the
  surface is *designed* to be stable, instead of spending it on a de-bloat.
- **Cons:** a `0.9.x` consumer who upgrades to `0.10.0` can break, and semver's
  own rules do **not** promise otherwise: in `0.x` the MINOR is the breaking
  slot. The protection is documentation, not the version number.

### O2 — Bump to `1.0.0` and call the surface stable

- **Pros:** the version number would then carry the "this may break" signal
  unambiguously, and `cargo-semver-checks` would want a major.
- **Cons:** `1.0.0` is a **promise**, not a label. It would freeze
  `mod vantadb::engine`'s removal as a contract while the de-bloat is still
  running, and `docs/api/COMPATIBILITY.md` § 1.0 Readiness lists five exit
  criteria that are not met today (the deltas section must be empty, every
  surface needs mechanical enforcement, `DEPRECATIONS.md` must hold no active
  entry younger than one MINOR, …). Spending the major on a cleanup would make
  the *next* real API redesign a `2.0.0` for no reason. Rejected.

### O3 — Keep the removed items behind `#[deprecated]` shims

- **Pros:** nobody breaks on `0.10.0`.
- **Cons:** the de-bloat **is** the goal — keeping `mod vantadb::engine` alive
  behind a shim preserves the code, the compile time and the documentation
  surface the change exists to remove, and asks every reader to believe that a
  module named "engine" is dead. `sysinfo` is the same trade in reverse: making
  it default again to avoid one `feature_not_enabled_by_default` restores a
  dependency the native `cfg(target_os)` path exists to avoid. Rejected for the
  removals; `#[deprecated]` remains the correct tool for a *shrink*, not for a
  *delete*, and `DEPRECATIONS.md` is where a future shrink starts.

### O4 — Do not break; revert the 14 families and re-ship them later

- **Pros:** `0.10.0` becomes a clean, purely additive release.
- **Cons:** it reverts decisions taken and measured across ten weeks (including
  the `--db` fix, which is the difference between a working MCP client and a
  silently wrong database path), and it would put back code the audit flagged as
  dead. It also buys nothing: the break is already recorded, and the only thing
  a revert changes is *when* a consumer learns about it. Rejected.

### O5 — Declare `[no-adr]` on the PR and skip the record

- **Pros:** the gate's own escape hatch; zero cost.
- **Cons:** the escape exists for changes whose *why* is obvious from the commit
  — a typo in a `pub` name. Fourteen families born of four different decisions
  is not that case, and the gate's error message is the only thing that forced
  anyone to look. Rejected: the escape is valid, this PR was not.

## Decision outcome

**O1** — `0.10.0` is the vehicle. The bump is a pre-1.0 **MINOR**, the delete is
final (no shims), and the consumer learns from two documents rather than from a
compiler error.

### D1 — The bump is computed, not asserted

`Cargo.toml` `[workspace.package] version = "0.10.0"`, and
`tests/api/public-api.txt` regenerated with the pinned `nightly-2026-10-01`
(`FIND-931`, `FIND-953`). Nobody types "major" or "minor" anywhere: `release-plz`
infers it from `SemverCheck::Incompatible` and `cargo-semver-checks` infers it
from the version pair. The CI gate must **not** pass `--release-type`: with
`minor`, a pre-1.0 breaking release is read as a PATCH and fails (`FIND-960`,
measured: `14 major and 0 minor`, exit `1`).

### D2 — The record lives in `COMPATIBILITY.md`, the migration in `CHANGELOG.md`

`docs/api/COMPATIBILITY.md` § *Pre-release deltas (vs published 0.9.0)* carries
the 14 lint families with `Where`, the disposition (accepted under the 0.x MINOR
policy) and the reproduce command. `CHANGELOG.md` § *Migration to 0.10.0* carries
what a consumer does about it. The ADR records **why the version is what it is**,
which neither of those does.

This split is deliberate: the deltas section empties on release (it is a
readiness criterion for `1.0.0`), while the CHANGELOG entry is permanent.

### D3 — "Not published" is a state of the record, not a footnote

`0.10.0` sits on `main` with **no artifact anywhere** today. The deltas section
says so explicitly, so a reader cannot mistake a merged version for a released
one — which is exactly the failure mode that made this section stale for two
releases (`FIND-971`: it described `0.8.0` deltas while `0.9.0` was published).

### D4 — `1.0.0` is not this release, and the exit criteria are not rewritten to fit

The five criteria in § 1.0 Readiness stand unchanged. This ADR does not lower
one to justify shipping; the deltas section will be **empty** when the release is
cut, which is criterion four, and the rest stays open.

## Positive consequences

- **Two independent tools agree** on the bump, and neither is configured to
  agree: `release-plz`'s internal `breaking(0.9.0) -> Minor` and
  `cargo-semver-checks`' `(major change)` for the same pair. The version is a
  computed fact, not a declaration someone could fudge.
- **`1.0.0` stays available** for a stability promise, which is the only thing a
  major is good for.
- **The consumer is told twice, in the right order**: `CHANGELOG` for "what do I
  do", `COMPATIBILITY.md` for "what changed and was it accepted".
- **The gate has a record to point at.** A future `develop → main` PR with API
  changes can cite this ADR instead of arguing with `ADR Gate`.

## Negative consequences

- **A `0.9.x` consumer can break on a MINOR.** That is legal in `0.x` and it is
  still a break: the version number is not the warning, the CHANGELOG is. Anyone
  who upgrades without reading it gets a compile error with no explanation in the
  error itself.
- **`#[deprecated]` was not used**, so there is no grace period. The removal is
  abrupt by design (D1), and a consumer who needed the shim has no path except
  pinning `0.9.x`.
- **`sysinfo` demotion is a silent behaviour change**, not a compile error: a
  build that relied on the default feature now uses the native path, which can
  return different values for the same machine. It is listed in the deltas, and
  it is the one family a type system cannot catch.
- **The deltas section is a manual list.** Nothing verifies that it matches the
  job's output; it can go stale again. The mitigation is that the job prints the
  authoritative list on every PR, but the file is not generated from it. This is
  the honest limit of D2, and the reason `FIND-971` happened twice.

## Measurement and its limits

Measured on 2026-12-03/04 against `crates.io` `0.9.0`:

| Claim | Evidence |
|---|---|
| 14 deny-level families | `Semver Checks (public API)` job on PR #295, `Summary: semver requires new major version: 14 major and 0 minor` |
| `0.10.0` satisfies them | `cargo semver-checks -p vantadb --default-features` → `Checking vantadb v0.9.0 -> v0.10.0 (major change)` + `no semver update required` + **exit 0** |
| `--release-type minor` is wrong for `0.x` | same command with the flag → `14 major and 0 minor` + **exit 1** (`FIND-960`) |
| `release-plz` computes the same | `release-plz.toml:42` `semver_check = true`; its comment cites `breaking(0.8.0) -> Minor -> 0.9.0`, i.e. the same rule |
| The published baseline is `0.9.0` | `crates.io` latest, and `packaging/homebrew/vantadb.rb` carries its four sha256 |
| Nothing is published yet | no tag `v0.10*`; `release-wheels` run `47251204921` built all four wheels and published nothing (`publish_testpypi` default `false`) |

**Not measured:**

- **Whether any external consumer actually breaks.** No telemetry on downstream
  builds; the claim is structural (a removed `pub mod` and a changed `pub fn`
  signature cannot compile), not observed.
- **The cost of *not* having used `#[deprecated]`.** No data on how many users
  pin `0.9.x` after this.
- **Whether the deltas section stays in sync.** Nothing enforces it; see the
  negative consequences.

## Verification

At the ADR level, the decision holds if all of these are true and checkable:

- `cargo semver-checks -p vantadb` on the release commit, **without**
  `--release-type`, exits `0`.
- `docs/api/COMPATIBILITY.md` names the published baseline (`0.9.0`) and lists
  the 14 families; its *Reproduce* line matches the command the CI job runs.
- `CHANGELOG.md` § *Migration to 0.10.0* lists every family a consumer acts on.
- `Cargo.toml` `[workspace.package] version` == `0.10.0` == the version in the 22
  packaging manifests (`sync-workspace-version --check`).
- No `v0.10*` tag and no registry artifact exist until the release is cut
  deliberately.

## References

- [`docs/api/COMPATIBILITY.md`](../../../api/COMPATIBILITY.md) § Pre-release
  deltas — the record D2 requires.
- [`CHANGELOG.md`](../../../../CHANGELOG.md) § *Migration to 0.10.0* — the
  consumer-facing migration.
- [`docs/api/VERSIONING.md`](../../../api/VERSIONING.md) § Pre-1.0 — the policy
  this applies.
- [`release-plz.toml`](../../../../release-plz.toml) `semver_check = true`.
- `FIND-960` (the `--release-type` defect), `FIND-971` (the stale deltas
  section), `FIND-953` (the unpinned snapshot job) — the three defects this
  decision had to survive.
