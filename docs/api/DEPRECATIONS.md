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

- **Surface:** 1 — Rust core SDK
- **Deprecated in:** v0.9.1 (2026-10-20)
- **Removal target:** v0.10.0 — ≥ 1 MINOR after deprecation (earliest possible)
- **Replacement / migration:** `EncryptionStream` frames as
  `[u32 len][nonce][ct+tag]` — it expresses **no AAD, no slot and no epoch**,
  so a ciphertext moved to another position would still authenticate
  (ADR-0057 C-6). At-rest encryption uses
  `Cipher::encrypt_with_nonce` / `decrypt_with_nonce` with a caller-chosen
  nonce, plus `crypto::registry::AadBuilder` to bind the ciphertext to its
  slot. The type is kept (not removed) because `storage::vfile` still exposes
  it to its own test; it is retired with the VantaFile wave.
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [0.9.1]
- **Code/doc marker:** `#[deprecated]` attribute in `src/crypto.rs`

### `VantaHeader` → `Header`

- **Surface:** 1 — Rust core SDK
- **Deprecated in:** v0.8.0 (pending release — release-plz sets the date)
- **Removal target:** v0.9.0 — ≥ 1 MINOR after deprecation (earliest possible)
- **Replacement / migration:** use `Header`; `VantaHeader` remains a
  `#[deprecated(since = "0.8.0")]` type alias, so existing code keeps
  compiling during the window
- **Changelog:** [`CHANGELOG.md`](../../CHANGELOG.md) § [0.8.0]
- **Code/doc marker:** `#[deprecated]` attribute in `src/binary_header.rs`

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

> Before v0.7.0 the only deprecated public item was the Python import alias
> above (PY-03, v0.6.0); it stayed unregistered until FIND-118 registered it.
> No other item on the [11 surfaces](VERSIONING.md#the-11-public-api-surfaces)
> was deprecated before v0.7.0.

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
