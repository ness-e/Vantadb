---
title: "Memory scopes: multi-level isolation model for hosts (MEMG-25 spec)"
kind: reference
status: proposed
description: "Scope model for memory hosts: levels, visibility, trust, authority, provenance, validity, retention, owner and writer; fields, defaults, wire and SDK types (MEMG-25); no enforcement"
tags: [vantadb, api, memory, scopes]
---

# Memory scopes (MEMG-25 spec)

> **Status:** `proposed` for *enforcement*; the SDK types are implemented
> (`MemoryScope` and its nested types/enums in `src/sdk/types/record.rs`,
> re-exported at the crate root). There is **no enforcement** in this spec;
> enforcement belongs to MGR-04 / `FIND-301` and is out of scope here.
> **Source of truth for what exists today:** the symbols cited below; everything
> under "Proposed" is design, not code.

Namespaces today are flat. Sub-Ego isolation currently lives in the host
adapter, not in the engine. This spec gives hosts (Ego models its hierarchy
`User → Org → Project → Sub-Ego → Session → Task` on top) generic scope
primitives with no Ego logic inside.

## What exists today (implemented, enforced where noted)

| Piece | Symbol | Semantics |
|-------|--------|-----------|
| Scope descriptor | `MemoryScope` + `MemoryScopeProvenance`/`MemoryScopeValidity`/`MemoryScopeRetention` + `ScopeVisibility`/`ScopeTrust`/`ScopeAuthority`/`ScopeRetentionPolicy` (`src/sdk/types/record.rs`, re-exported at the crate root) | Pure descriptor: serializes, parses and echoes with per-field defaults; **never gates** (MEMG-25) |
| Recall reach | `RecallScope::{Session, Agent, Team}` (`vanta-memory/src/core/hooks/auto_recall.rs:288`, default `Agent`) | Cross-session reach of the L1 recall pool (D22) |
| Tenancy isolation | `ProfileIsolation { team_id, agent_id }` (`vanta-memory/src/core/profile/profile_sync.rs:25`, defaults `"default"`) | L2/L3 profile scope; scope string `team:{t}\|agent:{a}` |
| Injection ACL | `InjectionPolicy` (`auto_recall.rs:136`: `allow_all` / `from_prefixes` / `trust_class`) + `RecallGovernance` (`auto_recall.rs:72`: `sources` / `denied`, denials never silent) | VER-04: which namespaces may be injected, with an always-populated governance summary |
| Trust classes | `InjectionPolicy::trust_class` (`auto_recall.rs:184`) | Per-namespace trust classification feeding the ACL |
| Namespace boundary | Server RBAC (`docs/api/SHARING.md`: org/project/team/asset mapping) | The top isolation boundary; SDK treats namespaces as opaque |
| Deterministic address | `memory_node_id(ns, key)` (`src/sdk/serialization/mod.rs:124`, public since DIST-19 S6) | Stable `u128` meeting point of memory and graph |

## Mapping to existing types (do not duplicate)

`MemoryScope` is a descriptor, not a new isolation mechanism. The concepts it
names already exist (table above) and stay authoritative:

| `MemoryScope` field | Existing authority | Relation |
|---|---|---|
| `tenant`/`org`/`project` | namespace convention + server RBAC (`SHARING.md`) | Root coordinates; the scope only declares them |
| `agent`/`session` | `ProfileIsolation.agent_id` (same `"default"` default) and L1 session keys | Shared default; the host derives `RecallScope` reach from them |
| `visibility`/`trust` | `InjectionPolicy` + `RecallGovernance` (VER-04) | **Advisory input only** — the ACL decides, the scope never grants |
| `validity` | `MemoryRecord.valid_at_ms`/`invalid_at_ms` (ADR-046 §D3) | Serialized mirror of the record window |
| `provenance.derived_from` | `MemoryRecord.derived_from` + MEMG-03 lineage edges | Serialized mirror |
| `retention` | TTL (`MemoryInput.ttl_ms` → `expires_at_ms`) | Advisory; no sweeper reads it yet |
| `authority`/`owner`/`writer` | proof-of-write declarations (`origin`, `quarantined_by`) | Declarations, not identities or permissions |

This is the mapping the agno extraction note (X-AGN-02) asks for: reuse the
existing types instead of creating a parallel IAM.

## Proposed: `MemoryScope` (spec, unenforced)

A scope is a pure descriptor attached to queries (and, once a storage shape is
decided, records). The engine stores and echoes it; it does **not** gate on it
(until MGR-04/FIND-301).

```json
{
  "tenant": "acme",
  "org": "atlas",
  "project": "ego-desktop",
  "principal": "user:ada",
  "agent": "sub-ego-3",
  "session": "sess-9f2",
  "task": "task-51",
  "visibility": "team",
  "trust": "verified",
  "authority": "owner",
  "provenance": { "source": "l1/sess-9f2", "derived_from": [] },
  "validity": { "valid_at_ms": 1760572800000, "invalid_at_ms": null },
  "retention": { "ttl_ms": null, "policy": "keep" },
  "owner": "user:ada",
  "writer": "sub-ego-3"
}
```

### Fields and defaults

| Field | Type | Default | Notes |
|-------|------|---------|-------|
| `tenant` | string | `""` (unset) | Top isolation root; maps to namespace root by convention (`{tenant}/...`) |
| `org` | string | `""` | One level below tenant; empty = tenant scope |
| `project` | string | `""` | Empty = org scope |
| `principal` | string | `""` | `user:{id}` / `service:{id}`; empty = unattributed (legacy records) |
| `agent` | string | `"default"` | Matches `ProfileIsolation.agent_id` default |
| `session` | string | `""` | Matches L1 `session_key` semantics (`l1/<session>`) |
| `task` | string | `""` | Host task id; empty = outside any task |
| `visibility` | enum `ScopeVisibility` | `"private"` | `private` \| `team` \| `org` \| `public`. Advisory only |
| `trust` | enum `ScopeTrust` | `"unverified"` | `unverified` \| `verified` \| `authoritative`. Advisory; feeds future FIND-320 ranking, never gating |
| `authority` | enum `ScopeAuthority` | `"writer"` | `owner` \| `writer` \| `reader`. Declares the writer's standing, not a permission |
| `provenance` | object `MemoryScopeProvenance` | `{}` (empty = all nested defaults) | `source` (namespace), `derived_from` (parent keys) — mirrors the MEMG-03 lineage edges, serialized |
| `validity` | object `MemoryScopeValidity` | `{ valid_at_ms: 0, invalid_at_ms: null }` | Mirrors the v2 record validity window |
| `retention` | object `MemoryScopeRetention` | `{ ttl_ms: null, policy: "keep" }` | `keep` \| `expire` \| `archive` (`ScopeRetentionPolicy`). Advisory; no sweeper reads it yet |
| `owner` | string | `""` | Owning principal; empty = unowned |
| `writer` | string | `""` | Last writer; empty = unknown (legacy) |

### Implementation (MEMG-25)

- Types live in `src/sdk/types/record.rs`: `MemoryScope` (15 fields), nested
  `MemoryScopeProvenance`, `MemoryScopeValidity`, `MemoryScopeRetention`, and
  enums `ScopeVisibility`, `ScopeTrust`, `ScopeAuthority`,
  `ScopeRetentionPolicy`.
- `#[serde(default)]` at the container level: missing keys take the defaults
  above, and unknown keys are ignored. Enums are `snake_case` on the wire and
  `#[non_exhaustive]` (api-contract R-6).
- `MemoryScope` does not replace `RecallScope`, `ProfileIsolation` or
  `InjectionPolicy` (see the mapping above); it is not an ACL and grants
  nothing.
- Unit tests live in `record.rs` (`mod tests`): defaults, JSON roundtrip,
  missing keys, unknown keys, enum wire + rejection, and the identity guard.

### Wire rules

- The scope travels as a flat JSON object under the `scope` key of recall and
  query options. Unknown keys are ignored (forward compatibility); missing keys
  take the defaults above (no sparse-map special cases).
- Enum values are lowercase `snake_case` wire strings; unknown enum tokens (or
  wrong casing) are rejected at parse time (never inferred) — same rule as
  `ReinforceOutcome` (`src/sdk/types/record.rs`).
- The scope does not alter `node_id`: identity stays `memory_node_id(ns, key)`.
  A unit test guards that the scope wire carries no identity field.
- **Record metadata limit (measured):** `MemoryMetadata` is
  `BTreeMap<String, Value>` and `Value` has no object variant
  (`src/sdk/types.rs`, `Value`), so a `scope` *object* cannot ride inside
  `MemoryRecord.metadata` today. Until MGR-04 decides the storage shape, hosts
  carry the scope in their own recall/query options; records read as
  all-defaults scope (no migration).

### Explicitly out of scope

- Enforcement (gating reads/writes by scope) → MGR-04 / FIND-301.
- Migration of existing records (they read as all-defaults scope).
- Attaching the scope as a field of `MemoryInput`/`MemoryRecord`: `MemoryRecord`
  (`record.rs:448`) is a postcard-persisted 22-field export-v2 contract and
  postcard is not self-describing, so a new field would break old snapshots.
  Additive record changes need an ADR → MGR-04.
- Server RBAC changes (SHARING.md model untouched).
