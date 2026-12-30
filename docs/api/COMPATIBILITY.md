---
title: "Compatibility Matrix & 1.0 Readiness"
kind: reference
status: active
description: "What each public API surface promises, how that promise is enforced"
tags: [vantadb, api, compatibility, semver]
---

# Compatibility Matrix & 1.0 Readiness

What each public API surface promises, how that promise is enforced
mechanically today, and the verifiable exit criteria for declaring `1.0.0`.
The stability policy itself is [`VERSIONING.md`](VERSIONING.md); concrete
deprecations are registered in [`DEPRECATIONS.md`](DEPRECATIONS.md).

## Breaking-change rails (added 2026-09, HARD-01)

| Rail | Command | Scope | Placement |
|------|---------|-------|-----------|
| Rust API lint | `cargo semver-checks check-release` | `vantadb` — the only crates.io-published crate. `vantadb-wasm` is npm-distributed and has no crates.io baseline, so it is skipped by the tool | [`.github/workflows/ci-rust.yml`](../../.github/workflows/ci-rust.yml) job `semver-checks` (main pushes + PRs targeting main) + release-plz [`semver_check = true`](../../release-plz.toml) |
| Rust API snapshot | `cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` | `vantadb` public API, default features, simplified (blanket impls omitted) | CI job `public-api-snapshot`; golden file [`tests/api/public-api.txt`](../../tests/api/public-api.txt), regenerated only via `VANTADB_PUBLIC_API_UPDATE=1` |
| Tool presence check | `cargo semver-checks --version` | The semver job fails if the tool is missing (no silent skip) | Same job, step before the lint |
| Docs coverage | `pwsh scripts/validate-docs-coverage.ps1` | SDK methods, config fields, error variants, CLI commands, Python methods, MCP tools | Fast CI + local pre-commit |
| HTTP ↔ OpenAPI parity | `cargo test --test openapi_yaml_parity` | HTTP API surface (#6) | `cargo nextest` (ci-rust) |
| Cross-binding wire | `cargo test --test sdk_serialization` | `u128`-as-string, score semantics across bindings | `cargo nextest` (ci-rust) |
| Python boundary | `cargo test --test python_sdk_boundary` | Python SDK surface (#2) | `cargo nextest` (ci-rust) |

> **Reading the semver gate on `develop`:** `check-release` compares the tree
> against the latest crates.io release (0.9.0). While accepted breaks for the
> next MINOR sit unreleased on `develop`, it exits `100` with the delta list
> below — that is the decision signal at the develop→main PR. On the release
> commit (version bumped, e.g. 0.10.0) the same command exits `0`, because 0.x
> MINOR bumps may contain breaking changes ([`VERSIONING.md`
> § Pre-1.0](VERSIONING.md#pre-10-stability-contract)).

## Surface × enforcement matrix

| # | Surface | Reference doc | Primary mechanical enforcement (today) |
|---|---------|---------------|------------------------------------------|
| 1 | Rust core SDK | [`EMBEDDED_SDK.md`](EMBEDDED_SDK.md) | `cargo semver-checks` + public API snapshot + validate-docs-coverage |
| 2 | Python SDK | [`PYTHON_SDK.md`](PYTHON_SDK.md) | `python_sdk_boundary` + `sdk_serialization` + validate-docs-coverage |
| 3 | TypeScript SDK | [`TS_SDK.md`](TS_SDK.md) | `npm test` (vitest) in the release-npm workflow |
| 4 | Node.js SDK | [`NODE_SDK.md`](NODE_SDK.md) | `npm test` in the release-npm-node workflow |
| 5 | WebAssembly SDK | [`WASM_API.md`](WASM_API.md) · [`WASM_PERSISTENCE.md`](WASM_PERSISTENCE.md) · [`WASM_STANDALONE.md`](WASM_STANDALONE.md) | wasm-pack browser tests (ci-rust job `wasm-test`, BEST-EFFORT) |
| 6 | HTTP API + OpenAPI | [`HTTP_API.md`](HTTP_API.md) + [`openapi.yaml`](openapi.yaml) | `openapi_yaml_parity` |
| 7 | MCP server | [`MCP.md`](MCP.md) | validate-docs-coverage (tool ↔ doc parity) |
| 8 | IQL | [`IQL.md`](IQL.md) | `openapi_yaml_parity` (documented-syntax subset) + `IQL_VERSION` pin |
| 9 | CLI | [`CONFIGURATION.md` §4](../user/operations/CONFIGURATION.md) | validate-docs-coverage (commands ↔ doc parity) + built-in `--help` |
| 10 | LLM proxy | [`PROXY.md`](PROXY.md) | review-only — see § Gaps |
| 11 | vanta-memory (Rust crate) | [`VANTA_MEMORY.md`](VANTA_MEMORY.md) | review-only — see § Gaps |

## Pre-release deltas (vs published 0.9.0)

Accepted breaking changes merged to `develop` **after** the `v0.9.0` release
cut (2026-10-20), to ship in the next MINOR (`0.10.0`, under 0.x rules).
Detected by `cargo semver-checks` against the `0.9.0` baseline (exit 100;
**14 deny-level lint families**) — measured while `develop` was still `0.9.0`.
Once the manifest reads `0.10.0` the tool derives the bump from the version pair
and exits `0` (FIND-960), which is why the two signatures in the delta block
below needed their own gate.
All are **core-only (#1)**: the de-bloat removed the `engine` module family and
`#[doc(hidden)]`'d internal fields, plus the MCP onboarding wave changed two
`pub` signatures. The `deltas` section is the triage record the gate points at;
the machine-readable list is the job's own output.

| lint (`cargo-semver-checks`) | What changed | Where |
|---|---|---|
| `module_missing` | `mod vantadb::engine` removed (de-bloat) | `src/engine/` |
| `struct_missing` | `vantadb::engine::EngineStats` removed with the module | `src/engine/` |
| `enum_missing` | `vantadb::engine::SourceType` removed with the module | `src/engine/` |
| `struct_pub_field_missing` | fields removed alongside the `engine` family | `src/engine/` |
| `enum_marked_non_exhaustive` | `KeySource` is now `#[non_exhaustive]` | `src/crypto.rs` |
| `enum_variant_added` | `KeySource` gained variants; `Commands::Audit` added to the exhaustive CLI enum | `src/crypto.rs` · `src/cli.rs` |
| `enum_discriminants_undefined_non_unit_variant` | `KeySource` no longer has defined discriminants (non-unit variant) | `src/crypto.rs` |
| `enum_struct_variant_field_added` | a struct-variant field changed shape in the same wave | `src/sdk/` |
| `constructible_struct_adds_field` | `QueryResult::Write` gained `degraded`; no longer exhaustively constructible | `src/sdk/` |
| `struct_pub_field_now_doc_hidden` | `StorageEngine::config`, `EncryptionConfig::key_source` / `env_key` moved to `#[doc(hidden)]` (still reachable, out of the documented surface) | `src/storage/` · `src/crypto.rs` |
| `inherent_method_missing` | `File::encryption_stream` removed | `src/storage/vfile*` |
| `derive_trait_impl_removed` | `SearchProfileConfig` no longer derives `Eq` | `src/config.rs` |
| `auto_trait_impl_removed` | `CPIndex` no longer implements `UnwindSafe` | `src/index/` |
| `feature_not_enabled_by_default` | `sysinfo` is no longer a default feature; hardware detection falls back to the native `cfg(target_os)` path | `Cargo.toml` |

**Delta registered 2026-12-06 (FIND-1010 — first verdict of the `Public API
Golden` develop gate, base `e913c2757`):** two breaking signatures the lint
table above does not cover. `cargo semver-checks` cannot see them: it measures
against the published `0.9.0` and derives a major bump from the version pair, so
it exits `0` (FIND-960, measured).

| Symbol | Change | Commit |
|---|---|---|
| `vantadb::governor::ResourceGovernor::apply_temperature_limits` | `-> ()` → `-> bool`; returns whether a limit was actually applied, so `execute_plan` can report that `WITH TEMPERATURE` was a no-op (`Traverse` has no physical implementation) | `0c1b04466` |
| `vantadb::index::ivf::IvfIndex::build` | `-> Self` → `-> Result<Self>`, and now takes `dimension: usize`; a batch that does not match the declared dimension is rejected instead of silently adopting the most frequent one | `b7fcfe1df` |

Both travel in the next pre-1.0 MINOR under the [ADR-0067](../dev/architecture/adr/ADR-0067-pre-1.0-minor-carries-breaking.md)
policy — its inventory predates these two signatures, but the rule it sets (a
`0.x` MINOR is the vehicle for accepted breaks) applies unchanged; the consumer
migration note ships in the `CHANGELOG` (§ `Migration`).

- **Public signatures (not lint-covered):** `cmd_mcp_init` and
  `inject_mcp_config` now take the database path (`&str` / `&Path`) so the
  generated client config carries an **absolute** `--db`. Before, the DB landed
  relative to the IDE's working directory. `src/cli_handlers/mcp_init.rs`.
- **Disposition:** accepted under the 0.x MINOR policy. No lint level was
  weakened and `semver_check = true` stays on in `release-plz.toml`; the
  verdict on a PR that reaches `main` is still `cargo-semver-checks`'. The
  consumer-facing write-up ships in the `CHANGELOG` (§ `Migration to 0.10.0`).
- **Reproduce:** `cargo semver-checks -p vantadb` (baseline: latest crates.io
  release `0.9.0`). **No `--release-type` flag** — the tool derives the bump
  from the version pair, and in its own scale `0.x` → next minor is `(major
  change)`: measured `Checking vantadb v0.9.0 -> v0.10.0 (major change)` →
  `no semver update required`. Passing `--release-type minor` made it read the
  release as a PATCH and fail (`FIND-960`). Exit `100` on `develop` is the
  decision signal; the same command exits `0` once the version is `0.10.0`.
  Isolate with `CARGO_TARGET_DIR` when concurrent sessions share the
  `target/semver-checks` cache.
- **Still unreleased:** `0.10.0` sits on `main` but **nothing is published**
  (no crates.io/PyPI/npm artifact, no tag). This section empties only when the
  release is cut, and 1.0 readiness below depends on that.

## 1.0 Readiness — exit criteria

`1.0.0` is declared only when **all** of the following are verifiable:

- [ ] `cargo semver-checks check-release` exits `0` at the `1.0.0` release commit (the 0.9→1.0 bump licenses the major in one step).
- [ ] `cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` is green with `tests/api/public-api.txt` updated deliberately for 1.0 (the pre-release deltas section above is empty).
- [ ] [`DEPRECATIONS.md`](DEPRECATIONS.md) holds no active entry younger than one MINOR (each is removed or past its ≥1-MINOR window).
- [ ] Every surface in the matrix above has ≥1 mechanical enforcement — zero `review-only` cells in the last column.
- [ ] Version coherence: `[workspace.package] version` == published artifacts (crates.io / PyPI / npm) == `docs/api/openapi.yaml` header (rule R-2).
- [ ] This file's pre-release deltas section is empty (no accepted break sits outside a release commit).

## Gaps (tracked, not silent)

Surfaces whose repo-level mechanical enforcement is incomplete today. Closing
these is 1.0 work:

- **#10 LLM proxy, #11 vanta-memory** — no mechanical gate yet (crates are not
  crates.io-published; release-plz does not cover them).
- **#5 WebAssembly** — browser tests are BEST-EFFORT (non-blocking); a hard gate
  would need wasm-pack promoted out of the experimental tier.
- **#8 IQL** — syntax parity is covered only for the subset `openapi.yaml`
  documents; `IQL.md` itself is not mechanically diffed.

## See also

- [`VERSIONING.md`](VERSIONING.md) — policy, 11 surfaces, release mechanics.
- [`DEPRECATIONS.md`](DEPRECATIONS.md) — deprecation registry.
- [`UPGRADE.md`](../user/operations/UPGRADE.md) — per-version migration guide.
- [`CONTRIBUTING.md`](../../.github/CONTRIBUTING.md) — release workflow (release-plz + git-cliff).
