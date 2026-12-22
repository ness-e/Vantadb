# Contributing to VantaDB

Thank you for contributing to VantaDB! This guide outlines the development setup, testing standards, commit conventions, and pull request workflow.

## Prerequisites

- **Rust stable** (pinned in `rust-toolchain.toml`)
- **cargo-nextest**: `cargo install cargo-nextest`
- **Python 3.11+** with `venv` support (required for Python SDK bindings)

### Python SDK Setup

Python development uses an isolated hermetic environment under `target/audit-venv`:

```bash
# Windows
powershell -ExecutionPolicy Bypass -File dev-tools/setup_venv.ps1
target/audit-venv/Scripts/python -m pytest vantadb-python/tests/test_sdk.py -v

# Unix / macOS
./dev-tools/setup_venv.sh
target/audit-venv/bin/python -m pytest vantadb-python/tests/test_sdk.py -v
```

## Building & Running Tests

All contributions must pass the verification gate before submission. You can run all checks using `just verify` or execute individual commands:

```bash
# Run test suite with the audit profile
cargo nextest run --profile audit --workspace --build-jobs 2

# Code formatting check
cargo fmt --check

# Linter checks across all features and targets
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Dependency security and license checks
cargo deny check
```

## Commit Convention

VantaDB follows **Conventional Commits**. Commit messages drive automated semantic versioning and changelog generation via `release-plz`:

| Prefix | Semver Bump | Description | Example |
|--------|-------------|-------------|---------|
| `feat:` | minor | New feature | `feat: add cosine distance metric` |
| `fix:` | patch | Bug fix | `fix: handle empty slice in buffer` |
| `docs:` | none | Documentation changes (no release) | `docs: update quickstart guide` |
| `test:` | none | Adding or modifying tests (no release) | `test: add boundary check for hnsw` |
| `perf:` | none | Performance improvements (no release) | `perf: avoid allocation in search path` |
| `refactor:` | none | Code refactoring without behavior changes | `refactor: extract graph builder` |
| `chore:` | none | Maintenance tasks, dependencies | `chore: update dependencies` |

Only `feat:`/`fix:` (plus `!`/`BREAKING CHANGE:` → major) trigger releases (`release_always = false` in `release-plz.toml`).

Use `feat!:` or `BREAKING CHANGE:` in the commit body to denote breaking changes.

## Pull Request Workflow

1. **Branching model**:
   - `develop`: Integration branch where all feature and bugfix PRs must be targeted.
   - `main`: Production release branch. Releases are automated.
2. **Automated releases**:
   - Do **not** manually edit versions in `Cargo.toml`.
   - Do **not** edit `CHANGELOG.md` (root) or create release git tags manually.
   - When PRs merge into `main` from `develop`, `release-plz` automatically calculates the version bump, updates the changelog, and opens release PRs.
3. **Pre-flight checks**:
   - Ensure `just verify` passes cleanly with no warnings or formatting diffs.
   - Keep pull requests focused on a single concern.

## Documentation Claims: `REAL` / `PARCIAL` / `PROPUESTA`

Every capability claim in documentation carries one of three marks. The marks are the repository's honesty contract: they let a reader tell what runs today from what is only designed. Marks written before this contract are re-checked when their document is next touched — no retroactive rewrite.

| Mark | Meaning | Evidence required to publish |
|------|---------|------------------------------|
| `[REAL]` | Runs today | The code path exists in this repository and is cited by `file:line` (a test, example, or command demonstrating it is the strongest evidence; add one when you touch the claim). |
| `[PARCIAL]` | Partially true | Say exactly what works and what does not. The working side needs `[REAL]`-level evidence; the gap needs a reproducible demonstration (failing test, command) or a tracked finding ID. The headline must not imply the whole. |
| `[PROPUESTA]` | Designed, not built | Cite the design (ADR, spec, backlog item). No code evidence for the capability exists by definition. |

Boundary `[PARCIAL]` vs `[PROPUESTA]`: if any part of the capability is wired and reachable, it is `[PARCIAL]` and the gap is named; `[PROPUESTA]` only when nothing is wired.

Rules:

1. **Never present `[PROPUESTA]` as `[REAL]`.** Hard rule — it breaks Regla 11 (every claim verified against code or a cited external source).
2. A mark without evidence is a review blocker: `[REAL]` with no cited code path, `[PARCIAL]` without the gap spelled out, or `[PROPUESTA]` without a cited design does not merge.
3. Marks go stale. When behavior changes, update the mark in the same PR; a capability that stopped working keeps no `[REAL]`.
4. The marked document owns its marks. Capability matrices (for example `docs/specs/SPEC.md`), roadmaps, and status sections carry them; do not copy a marked table into a second document — single source.

Release checklist (documentation marks) — run before opening a release PR:

- [ ] Every `[REAL]` in the docs touched by the release still has its cited code path present on the release commit (run the cited test or command where one exists).
- [ ] Confirm each capability that started or stopped working since the last release already has its mark updated in the merged PRs; if not, fix it before tagging.
- [ ] No `[PROPUESTA]` appears inside a section presented as current state.
- [ ] Every `[PARCIAL]` in the docs touched by the release states its gap in text, not only in the mark.

Origin: Propuesta Anexo A (Notion, 2026-09-14) · rule text: `docs/dev/strategy/ROADMAP-v0.7.md` §Regla de marcas · `docs/dev/strategy/NOTION-SYNC-2026-09-24.md` (Regla 11, marks always).

## AI-Generated Contributions Policy

AI-assisted contributions are welcome under these rules:

1. **Human ownership and review**: whoever opens the PR owns the entire diff — they must have read and understood every change, including its security implications, and be able to defend it in review.
2. **Zero fictitious APIs**: do not introduce nonexistent imports, dependencies, feature flags, or symbols. A PR with invented APIs will be closed.
3. **Local checks per affected language**: run the checks that match what the diff touches — `cargo fmt`, `cargo clippy`, and `cargo nextest run` scoped to the package only when Rust changes; `pytest`/`ruff` when Python changes; `npx markdownlint-cli2` when docs change — plus tests covering any behavior change. Never claim a check passed if you did not run it.
4. **Justification and AI disclosure**: the PR must explain the problem it solves and the test method used, and **must declare which AI tools were used and which parts of the change they produced or assisted**, together with evidence of human verification and the actual gate results.

## Fuzzing

Resilience testing uses `cargo-fuzz` under the `fuzz/` directory (requires Rust nightly):

```bash
cd fuzz
cargo +nightly fuzz run fuzz_parser -- -max_total_time=300
cargo +nightly fuzz run fuzz_node_deserialize -- -max_total_time=300
```

Available targets include `fuzz_parser`, `fuzz_node_deserialize`, `fuzz_wal`, and `fuzz_archive`. When triaging crashes, isolate the reproducer into a regression test in `tests/`.
