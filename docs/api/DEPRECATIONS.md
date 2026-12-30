---
title: Deprecations Registry
kind: reference
status: active
description: Concrete deprecations of the public API surfaces and their removal windows
tags: [vantadb, api, deprecation]
---

# Deprecations Registry

Concrete deprecations of the public API surfaces and their removal windows.
The policy itself lives in [`VERSIONING.md` § Deprecation policy](VERSIONING.md#deprecation-policy) —
this page registers instances, it does not restate the policy:

- A deprecated API stays functional for **at least one MINOR release**.
- Removal ships in a later MINOR with a `feat!:` / `BREAKING CHANGE:` marker.

## Active deprecations

### `utils::confidence_metrics::OriginCollisionTracker` → `compute_confidence_friction`

- **Surface:** 1 — Rust core SDK
- **Deprecated in:** v0.10.0 (2026-12-04)
- **Removal target:** v0.11.0 — ≥ 1 MINOR after deprecation (earliest possible)
- **Replacement / migration:** `compute_confidence_friction(&HashMap<String, (u64, f32)>)`
  — the same logarithmic term `Σ (log2(collision_count + 1) * confidence)` with no
  state to keep. The tracker has **zero production callers**: `rg -n
  'OriginCollisionTracker' --glob '*.rs' .` returns only the file that defines
  it (the public-api golden lists it too, which is a surface snapshot, not a
  consumer). It is reachable only through the deep path (it is **not**
  re-exported at `vantadb::utils`), and the three capabilities its docs
  advertised — per-agent weighting, source-aware retrieval, session tracking —
  were never implemented.
  It stays functional for one MINOR because it sits in the public-api golden and
  is classified production-ready (`docs/user/operations/EXPERIMENTAL_FEATURES.md`
  § Extracted Utilities), so it is **not** exempt as experimental
  ([`VERSIONING.md` § What is NOT covered](VERSIONING.md#what-is-not-covered)).
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) — release-plz picks up the
  deprecation commit
- **Code/doc marker:** `#[deprecated]` attribute in `src/utils/confidence_metrics.rs`;
  surface checked by the module's own gate test
  (`every_top_level_pub_item_is_referenced_or_allowlisted`), which fails if a new
  top-level `pub` item of that module has no reference and no written reason

### `crypto::EncryptionStream` → per-artefact AEAD envelope

- **Surface:** 1 — Rust core SDK (`encryption` feature; not in the default
  public-api snapshot)
- **Deprecated in:** the v0.10.0 line (marker in `src/crypto.rs:1101`). The
  attribute says `since = "0.9.1"`, but **v0.9.1 never shipped**:
  `git tag --list 'v0.9*'` returns only `v0.9.0`, and `CHANGELOG.md` has no
  `[0.9.1]` section.
- **Removal target:** the VantaFile wave (unscheduled; no version assigned).
  The previous v0.10.0 target was contradictory: this entry keeps the type,
  and v0.10.0 is the current version. It stays while `storage::vfile` uses it
  (`src/storage/vfile.rs:17,1582`), and it is retired with that wave in a
  MINOR carrying a `feat!:` marker.
- **Replacement / migration:** `EncryptionStream` frames as
  `[u32 len][nonce][ct+tag]` — it expresses **no AAD, no slot and no epoch**,
  so a ciphertext moved to another position would still authenticate
  (ADR-0057 C-6). At-rest encryption uses
  `Cipher::encrypt_with_nonce` / `decrypt_with_nonce` with a caller-chosen
  nonce, plus `crypto::registry::AadBuilder` to bind the ciphertext to its
  slot.
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [Unreleased]
  ("Migration to 0.10.0") — the `[0.9.1]` reference did not exist
- **Code/doc marker:** `#[deprecated]` attribute in `src/crypto.rs:1101`

### `VantaHeader` → `Header`

- **Surface:** 1 — Rust core SDK
- **Deprecated in:** v0.8.0 (2026-10-02) — shipped; `CHANGELOG.md` § [0.8.0]
  carries the date (the previous "pending release" was stale)
- **Removal target:** v0.11.0 (re-dated 2026-12-16; the v0.9.0 target
  expired). v0.9.0 shipped on 2026-10-20 without the removal, and the alias
  is still public: `tests/api/public-api.txt:788` and `:11806`
  (`src/lib.rs:197` re-exports it). Removing it is a breaking change: it
  needs a MINOR with `feat!:` / `BREAKING CHANGE:`, the public-api golden
  re-blessed (`VANTADB_PUBLIC_API_UPDATE`; the golden is only validated with
  nightly in CI) and `cargo semver-checks`. v0.11.0 is the next MINOR after
  the current v0.10.0; if it ships without the removal, re-triage this entry
  in the version-bump PR instead of re-dating it silently.
- **Replacement / migration:** use `Header`; `VantaHeader` remains a
  `#[deprecated(since = "0.8.0")]` type alias, so existing code keeps
  compiling during the window
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [0.8.0]
- **Code/doc marker:** `#[deprecated]` attribute in `src/binary_header.rs:151`

### `import vantadb_py` → `import vantadb` (Python import name)

- **Surface:** 2 - Python SDK (`vantadb-python`, PyPI `vantadb-py`)
- **Deprecated in:** v0.6.0 (2026-09-20)
- **Removal target:** v1.0.0 — a **deferral**, not a VERSIONING constraint. A
  0.x MINOR removal is legal ([`VERSIONING.md` §Pre-1.0](VERSIONING.md#pre-1-0-stability-contract)
  allows breaking changes in MINOR), but removing the name means renaming the
  native module: `module-name` in `vantadb-python/pyproject.toml`, `#[pymodule]`
  in `vantadb-python/src/lib.rs`, 52 import sites, and the workflows that
  validate `import vantadb_py`. Deferral pending owner sign-off (FIND-118).
  The previously advertised target (v0.6.0) was unreachable by construction:
  the deprecation itself shipped *in* 0.6.0, a zero-release window against this
  page's one-MINOR rule.
- **Replacement / migration:** `import vantadb` — same objects, same
  distribution, no code change beyond the import line. The alias keeps working
  (and warning) until its removal target.
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) - [0.6.0]
- **Code/doc marker:** module docstring + `warnings.warn(DeprecationWarning)`
  in `vantadb-python/vantadb_py/__init__.py`; contract pinned by
  `vantadb-python/tests/test_import_alias.py` (silent canonical import, warning
  with the removal target, and `vantadb_py.Client is vantadb_py.vantadb_py.Client`)
  and documented in [`PYTHON_SDK.md` Import name](PYTHON_SDK.md#import-name)

### `integrations` module (`vantadb::integrations`) → framework adapters / `vantadb::server`

- **Surface:** 1 — Rust core SDK
- **Deprecated in:** v0.11.0 line, marker added 2026-12-16 (`since = "0.11.0"`;
  the release carrying it is still pending). If the release train ships it under
  another MINOR, re-date the marker and this entry in that release PR (both
  directions) instead of letting them drift.
- **Removal target:** v0.12.0 — ≥ 1 MINOR after deprecation (earliest possible)
- **Replacement / migration:** the framework adapters live in their own
  packages (`integrations/langchain`, `integrations/llamaindex`, …) and the real
  HTTP surface is `vantadb::server` (`src/server/`). The module is a sketch:
  `search_handler` returns `results: vec![]` with a fixed `latency_ms: 5`, so no
  in-tree behavior is lost. Its only code consumer is
  `tests/logic/integration.rs` (certification), which keeps
  `#[allow(deprecated)]` scoped to the import and the test fn on purpose so the
  surface is proven functional during the window. The 57 golden lines (`tests/api/public-api.txt:4090-4146`) are a
  surface snapshot, not a consumer, and stay untouched: deprecation is not a
  surface change.
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [Unreleased] at marker
  time; release-plz moves it under the version that ships the `feat(api):`
  commit
- **Code/doc marker:** `deprecated` attribute on the four public items of
  `src/integrations.rs`; module note at the `pub mod integrations` declaration
  (`src/lib.rs`)

### `python` module (`vantadb::python`, feature `python_sdk`) → `vantadb-python` package

- **Surface:** 1 — Rust core SDK (non-default feature `python_sdk`,
  `Cargo.toml`; not in the default public-api snapshot)
- **Deprecated in:** v0.11.0 line, marker added 2026-12-16 (`since = "0.11.0"`
  on the `pub mod python` declaration, `src/lib.rs`; release pending). Re-date
  marker + entry together if the release train differs.
- **Removal target:** v0.12.0 — ≥ 1 MINOR after deprecation. Removal also
  retires the `python_sdk` feature; while the module exists the feature must
  stay declared (`scripts/validate-frontier.ps1` classifies every Cargo feature
  against `Cargo.toml`).
- **Replacement / migration:** the shipped Python bindings are
  `vantadb-python` (PyPI `vantadb-py`, import module `vantadb_py`). This
  in-crate bridge (`ClientEngine` plus its own `#[pymodule] fn vantadb`) is not
  imported by that crate and has zero consumers:
  `rg -n 'vantadb::python|crate::python' --glob '*.rs' .` returns nothing.
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [Unreleased] at marker
  time; release-plz moves it under the shipping version
- **Code/doc marker:** `deprecated` attribute on the `pub mod python`
  declaration (`src/lib.rs`); feature comment in `Cargo.toml`; module note in
  `src/python.rs`

> **History.** The Python import alias above (v0.6.0) was the first entry
> registered here (FIND-118), not the first deprecated public item: the v0.5.0
> anti-stutter aliases below predate the registry. Every `#[deprecated]` marker
> in `src/` is now accounted for: 17 markers = the 8 in the 5 active Rust
> entries above (VantaHeader, EncryptionStream, OriginCollisionTracker, the 4
> of `integrations`, the 1 of `python`) + the 9 items below. The Python alias
> has no Rust marker.

## Legacy aliases (deprecated before this registry)

One-line forwarding aliases (and one legacy field) kept for source
compatibility. They are listed here, not under *Active deprecations*, because
no removal is scheduled: each is a zero-cost forward, and removing any of them
is a breaking change of the Rust SDK that needs its own `feat!` wave.

| Item | Replacement | Marker | Status |
|------|-------------|--------|--------|
| `UnifiedNode::memory_size` | `UnifiedNode::size` | `since = "0.5.0"` (`src/node/unified.rs:173`) | Deferred to v1.0.0 |
| `VectorRepresentations::memory_size` | `VectorRepresentations::size` | `since = "0.5.0"` (`src/node/vector_data.rs:278`) | Deferred to v1.0.0 |
| `memory_record_from_node` | `record_from_node` | `since = "0.5.0"` (`src/sdk/serialization/mod.rs:529`) | Deferred to v1.0.0 |
| `StorageEngine::get_memory_stats` | `StorageEngine::stats` | `since = "0.5.0"` (`src/storage/engine/stats.rs:107`) | Deferred to v1.0.0 |
| `StorageEngine::check_memory_pressure` | `StorageEngine::check_pressure` | `since = "0.5.0"` (`src/storage/engine/stats.rs:209`) | Deferred to v1.0.0 |
| `MemoryListOptions::filters` | `MemoryListOptions::filter_ops` | no `since` (`src/sdk/types/record.rs:537`) | Deferred to v1.0.0 |
| `OllamaProvider::from_env` | `OllamaProvider::new(&LlmCfg)` | no `since` (`src/llm.rs:1306`) | Exempt — experimental |
| `OpenAIProvider::from_env` | `OpenAIProvider::new(&LlmCfg)` | no `since` (`src/llm.rs:1391`) | Exempt — experimental |
| `LlmClient::from_env` | `LlmClient::new(&LlmCfg)` | no `since` (`src/llm.rs:1502`) | Exempt — experimental |

The six deferred aliases are public in the default surface
(`tests/api/public-api.txt`: `:3679`, `:4836`, `:7226`, `:8089`, `:8651`,
`:8655`), so their removal is a breaking MINOR; the v1.0.0 horizon mirrors the
Python import alias deferral and is pending owner sign-off. The three LLM
constructors are exempt under
[`VERSIONING.md` § What is NOT covered](VERSIONING.md#what-is-not-covered):
the providers are marked experimental (`labs`) in
`docs/user/operations/EXPERIMENTAL_FEATURES.md` and compile only with the
non-default `remote-inference` feature.

## Entry shape (fill for every new deprecation)

### Template — `old_name` → `new_name`

- **Surface:** <number + name from the 11-surface table>
- **Deprecated in:** v0.X.0 (YYYY-MM-DD)
- **Removal target:** v0.Y.0 — ≥ 1 MINOR after deprecation (earliest possible)
- **Replacement / migration:** <what consumers should do instead>
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [0.X.0]
- **Code/doc marker:** <deprecation attribute / doc note / release-note marker>

## Process

1. **Deprecate** — in the same PR that marks the item (attribute, doc note or
   reference-doc note): add the changelog entry, update the affected surface
   doc, and fill an entry above.
2. **Remove** — at or after the removal target, in a MINOR release with a
   `feat!:` / `BREAKING CHANGE:` marker; delete the entry above.
3. **Mechanical line** — the rails in [`COMPATIBILITY.md`](COMPATIBILITY.md)
   (semver-checks + public API snapshot) fail any removal that skips the
   marker/registers, so this registry cannot silently rot.
