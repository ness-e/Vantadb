---
title: "Memory interchange format (JSONL v2)"
kind: reference
status: active
description: "The JSONL v2 contract shared by VantaDB export, import and the third-party importers (Mem0, Zep/Graphiti, Letta): mapping tables, integrity manifest, frontier-format mapping, declared limits"
tags: [api, memory, import]
---

# Memory interchange format (JSONL v2)

> **Canonical reference.** One line per memory record; the same file format is
> written by `export_all`/`export_namespace`, consumed by `import_file`,
> `vanta-cli import` and the MCP `import` tool, and emitted by the
> [importers](#importers-mem0--zep--letta).

## Line format

`MemoryExportLine` serialized as JSON, one object per line
(`vantadb/src/sdk/types/record.rs`). `schema_version` is the only required
discriminator: the importer accepts `1..=2` (v1 lines are normalized with the
backfill defaults below) and rejects anything newer with
`unsupported memory export schema_version`.

| Field | Type | Notes |
|-------|------|-------|
| `schema_version` | u32 | `2` is what export writes and what the importers emit; `1` accepted (normalized). |
| `namespace` | string | `A-Z a-z 0-9 . _ / -`, ≤128 bytes. Scopes the key. |
| `key` | string | Unique per namespace, ≤512 bytes, no NUL. The deterministic node id is `xxh3_128(namespace, key)`. |
| `payload` | string | The memory text. Empty payloads are legal but discouraged. |
| `metadata` | object | `Fields = { string → Value }` with **externally tagged** values: `{"String":"x"}`, `{"Int":7}`, `{"Bool":true}`, `{"Float":1.5}`, `{"ListString":["a"]}`, `{"ListInt":[…]}`, `{"ListDateTime":[…]}`, `{"Null":null}`, and the recursive composites `{"Map":{…}}` / `{"Array":[…]}`. Keys starting with `__vanta_` are reserved. |
| `vector` | `[f32]?` | Dense embedding, if any. Export files of the supported sources carry none. |
| `sparse_vector` | object? | Sparse embedding (ADR-0019). |
| `created_at_ms`, `updated_at_ms` | u64 | Unix milliseconds. `0` is the documented "unknown" sentinel. |
| `version` | u64 | Monotonic per key; `import` preserves the transported value. |
| `expires_at_ms` | u64? | TTL deadline. |
| `superseded_by`, `superseded_at_ms` | ? | Explicit supersession link (ADR-0028): the old record is soft-dead, recoverable. |
| `valid_at_ms`, `invalid_at_ms` | u64, u64? | **Valid time** window (ADR-0046 §D3): since when the claim holds, and until when. |
| `confidence_class` | enum | `"Asserted"` (direct claim) or `"Derived"` (computed from parents). |
| `confidence` | f32 | `[0,1]`. Default `1.0` (D_a); derived records discount their parents (`0.9`). |
| `last_validated_at_ms` | u64? | Last successful re-validation. |
| `derived_from` | `[string]` | Parent **keys** (same namespace). Non-empty iff `Derived`. |
| `quarantined_at_ms`, `quarantine_reason`, `quarantined_by`, `quarantine_review_due_ms` | ? | Quarantine state (MGR-13); import with `quarantine: true` marks records that arrive without state. |
| `property_sources` | `{string → string}` | Optional field-level provenance map (`field_name → source_id`, MEMG-22). Persisted in node storage under the reserved `__vanta_property_sources` JSON-string field only when non-empty. Backward-compatible (`#[serde(default)]`; omitted on serialization when empty so existing v2 exports stay byte-identical). Absent in v1 lines ⇒ empty map. |

## Semantics

### Temporal

- `created_at_ms`/`updated_at_ms` are **transaction time** (when VantaDB learned
  the record); `valid_at_ms`/`invalid_at_ms` are **valid time** (when the claim
  was true). Queries can ask for the state at a valid-time point (`as_of_ms`,
  SCH-03).
- v1 normalization on import: `valid_at = created_at`,
  `invalid_at = superseded_at` when superseded, `confidence_class = Asserted`,
  `confidence = 1.0`, `last_validated = None`, `derived_from = []`, no
  quarantine, `property_sources = {}`. Export always writes v2.
- `valid_at > invalid_at` is rejected. The transport deliberately tolerates
  `invalid_at != superseded_at` (the future retroactive setter may diverge
  them) and preserves both verbatim.

### Dedup and conflict

- A record is identified by `(namespace, key)`; the node id is a deterministic
  hash of both. Importing the same key again **updates** — it never duplicates.
- Conflicting content for the same key is last-write-wins on import; to keep
  history, write the new claim under a new key and link the old one with
  `superseded_by` (both records survive).
- The raw transport keeps arrival-order LWW for third-party files. Multi-writer
  convergence between writers (devices/agents) has a **declared policy** in the
  merge path: `Embedded::merge_record` resolves by explicit LWW over
  `(updated_at_ms, canonical content bytes)` with conflict detection -
  deterministic for any arrival order (ADR-0055).
- `Derived` records declare ≥1 `derived_from` parent key and a `confidence`
  bounded by the parents' (`min(parents) × 0.9` when computed by the engine).
  The transport validates shape (non-empty parents, class consistency,
  `[0,1]` range) — not parent existence.

### Import behavior

`import_file` reads JSONL line by line; empty lines are `skipped`, malformed
lines increment `errors` and do not abort the run. `ImportReport` returns
`inserted`, `updated`, `skipped`, `errors`, `quarantined`, `duration_ms`.
Import goes through the raw transport (`put_record_exact`), which re-validates
the confidence boundary and the validity window. `import_records` and
`import_file` are audited (`import_records`/`import_file` audit events).

### Limits of what is preservable

- **No transaction-time end.** Zep's `expired_at` (when the system learned the
  fact was no longer valid) has no field; only the valid-time window is kept.
- **Nested values.** Object/array metadata from third-party exports is stored
  as a JSON **string** (arrays of strings become `ListString` so they stay
  filterable).
- **No credentials, no network.** Importers read export files only; they never
  call the source system's API.
- **Vectors.** None of the supported export files carry embeddings into the
  import (AIMEM embeddings are dropped and counted, preserving their model
  metadata); attach `vector` per line before importing if semantic search is
  required.

## Integrity manifest

File exports (`export_namespace` / `export_all`, and `vanta-cli export`) write a
sidecar **integrity manifest** next to the JSONL file: `<path>.manifest.json`.
The manifest is deterministic (no wall-clock fields, `namespaces` sorted), so
re-exporting unchanged data is byte-identical — the same git-friendly property
as the MD export.

| Field | Type | Notes |
|-------|------|-------|
| `schema_version` | u32 | Manifest schema version (`1`). |
| `format` | string | `"vantadb-memory-jsonl"` discriminator. |
| `export_schema_version` | u32 | JSONL schema version covered (`2`). |
| `records` | u64 | Records in the export file. |
| `namespaces` | [string] | Namespaces included (sorted, deduplicated). |
| `sha256` | string | Hex digest over the exact bytes of the export file. |
| `limits` | [string] | Declared limits — always present, never silent. |

`ExportReport` carries the same digest (`sha256`) and the sidecar path
(`manifest_path`). Verify a file against its manifest with
`Embedded::verify_export_integrity(path)`: it recomputes the digest and reports
`ok` (match), `mismatch` (diverged) or `no_manifest` (pre-manifest export —
never reported as `ok`). A corrupt sidecar, a sidecar from another format, or a
missing export file returns an error — never a status.

**Declared limits — integrity, not authenticity.** The manifest is an sha256
self-hash: an actor who edits the file *and* recomputes the manifest is not
detected; there is no engine key and no digital signature (the same contract as
the VER-02 certificates; cryptographic signing is a vanta-audit decision). The
manifest covers the JSONL file bytes only — it does not bind the exporting
database instance, the import target, or edits made after export. `import_file`
does not enforce the manifest; verification is explicit. Transports that carry
only the JSONL (e.g. the MCP inline `export` tool) do not carry the sidecar.

## Importers (Mem0 / Zep / Letta / AMP / AGENTS.md / AIMEM)

`vantadb::sdk::importers::{mem0, zep, letta, amp, agents_md, aimem}` — each exposes
`convert_str(&str)` / `convert_file(path)`. A conversion is pure: it returns
`Conversion { lines, stats }` where `stats` counts converted records, skipped
records (no textual payload) and **explicit discards** (source field →
occurrences). Shared normalization: timestamps accept RFC 3339, date-only
(UTC midnight) and epoch seconds/milliseconds/nanoseconds; a missing
`created_at` becomes the `0` sentinel, a missing `updated_at` becomes
`created_at`, an inverted pair keeps `created_at`, and `valid_at_ms` is
materialized to `created_at_ms` on conversion so the export roundtrip is
byte-stable. Then either:

```rust
// Import directly (validates through the canonical transport):
db.import_records(conv.into_records()?, /* quarantine */ false)?;

// Or write the interchange file and use the CLI / any binding:
conv.write_jsonl("vantadb-memory.jsonl")?;
// $ vanta-cli import --in vantadb-memory.jsonl
```

`write_jsonl` is a plain file helper — it writes exactly the path you give it
(no sandbox). The engine's own import/export paths apply
`Config::export_base_dir` / `..`-traversal protection
(`resolve_export_path`, WIRE-09) once the file is fed through
`import_file`/`vanta-cli import`.

Counters are **record-level**. Envelope-level transport metadata is not
imported and not counted; each source lists what it ignores at that level:
Mem0 wrapper keys of a `{results|data|memories}` envelope (`status`, `command`,
`count`, `scope`, `duration_ms`, …); Zep root keys other than
`user_id`/`graph_id`/`episodes`/`facts`/`edges` (artifact groups such as `nodes`/`communities`/`observations`/`*_summaries` are **counted** — see Zep table); Letta root `metadata` and
`created_at`; AIMEM envelope fields other than `tenant_id`/`producer`/`embedding_*`
(`format`, `version`, `exported_at`, `scope`, `since`, `checksum`); AGENTS.md and
AMP have no envelope (one document / one node per conversion). Droppable *data* at envelope level is counted (Zep `edges` when
`facts` is also present).

### Mem0

Accepts a JSON array, `{"results":[…]}` (OSS `get_all`) or `{"data":[…]}` (CLI
`--agent` envelope).

| Mem0 field | Destination |
|---|---|
| `memory` (alt: `text`, `content`, `data`) | `payload` (required; record skipped without it) |
| `id` (alt: `memory_id`, `uuid`) | `key`, `metadata.source_id`; without id → deterministic `mem0-<xxh3>` content key |
| `user_id`, `agent_id`, `run_id`, `app_id` | `metadata` (same names) + namespace scope `mem0/<scope>` |
| `created_at`, `updated_at` | `created_at_ms`, `updated_at_ms` (RFC 3339, date-only, epoch s/ms/ns) |
| `metadata` (object) | `metadata."mem0.metadata"` (JSON string) |
| `categories` | `metadata."mem0.categories"` (`ListString`) |
| `hash` | `metadata."mem0.hash"` |
| other fields | `metadata."mem0.<field>"` |
| `score`, `relevance`, `selection_rank` | **discarded** (retrieval-time) |

`confidence_class = Asserted`, whose confidence is `1.0`.

### Zep / Graphiti

Accepts `{"user_id"|"graph_id", "episodes":[…], "facts":[…]|"edges":[…]}` (bulk
list-method dumps). Namespace `zep/<scope>`.

| Zep field | Destination |
|---|---|
| episode `uuid`, `content`, `created_at` | `key`, `payload`, `created_at_ms` (asserted) |
| episode `source`, `source_description`, `role`, `role_type`, `thread_id`, `document_id`, `metadata` | `metadata."zep.*"` |
| fact `uuid`, `fact`, `created_at` | `key`, `payload`, `created_at_ms` |
| fact `valid_at`, `invalid_at` | `valid_at_ms`, `invalid_at_ms` |
| fact `episodes` | `derived_from` (parent keys) + `confidence_class = Derived` (`confidence = 0.9`); parents are filtered to the episodes actually converted (skipped/absent uuids are counted as `fact.episodes_unresolved`); a fact without resolvable parents → declared downgrade to `Asserted` (`fact.episodes_missing` when the source list was empty) |
| fact `name`, node uuids/names/labels, `attributes`, `scope`, `hyperedge_uuid` | `metadata."zep.*"` |
| `expired_at` | **discarded** (transaction time; no v2 field) |
| `score`, `relevance`, `selection_rank` | **discarded** |
| `edges` when `facts` is also present | **discarded** (the `facts` array wins) — counted as `edges` |
| root `nodes`, `communities`, `observations`, `*_summaries` | not imported (counted) |

### Letta (`.af`)

Accepts a Letta Agent File. Blocks → `letta/blocks` (one record per block, its
`letta.agents` metadata lists every agent referencing it); message history →
`letta/<agent>/messages`. Namespace components are sanitized to the namespace
charset.

| `.af` | Destination |
|---|---|
| `blocks[].value` | `payload`; key = block id (fallback: label, then content hash) |
| `blocks[].label`, `description`, `limit`, `read_only`, `metadata` | `metadata."letta.label" | "letta.description" | "letta.limit" | "letta.read_only" | "letta.block_metadata"` |
| `agents[].messages[].content` | `payload`: a string, or an array of content parts — text parts are joined (`\n`), non-text parts are counted (`message.content_parts`); empty or text-less arrays (tool-call messages, real `.af` shape `content: []`) are skipped |
| `agents[].messages[].id`, `created_at`, `role`, `type`, `model`, `in_context` | `key`, `created_at_ms`, `metadata."letta.*"` |
| agent `name` | namespace component + `metadata."letta.agent"`; key fallback = content hash |
| agent `system`, `llm_config`, `embedding_config`, tool rules, … | not imported (agent configuration, counted as `agent.*`) |
| `files`, `sources`, `tools`, `groups`, `mcp_servers` | not imported (counted) |
| block/message other fields | `metadata."letta.<field>"` |

Known upstream limits (declared, not silently dropped): `.af` does not carry
archival-memory passages nor data-source file contents, and exported secrets are
`null` by design.

### AMP (Agent Memory Protocol)

Accepts **one AMP memory node file** (Markdown + YAML frontmatter,
`spec/02-memory-nodes.md` of <https://github.com/agentmemoryprotocol/agentmemoryprotocol>,
spec v0.1); a store directory is imported node by node. Namespace
`amp/<scope>` (`amp` when the node declares no scope).

| AMP field | Destination |
|---|---|
| `id` | `key`, `metadata.source_id`; without id → deterministic `amp-<xxh3>` content key |
| Markdown body after the frontmatter | `payload` (required; a node without body is skipped) |
| `created`, `modified` | `created_at_ms`, `updated_at_ms` |
| `scope` | namespace component + `metadata."amp.scope"` |
| `confidence` in `[0,1]` | `confidence` (class `Asserted`); an out-of-range value cannot reach the v2 transport → preserved as `metadata."amp.confidence"` and counted (`amp.confidence_out_of_range`) |
| `[[wiki-links]]` in the body + frontmatter `links` entries parsed as strings | `metadata."amp.links"` (`ListString`, order of first appearance) |
| other frontmatter keys (`type`, `author`, `source`, `status`, `tags`, `ttl`, `superseded_by`, …) | `metadata."amp.<key>"` |
| frontmatter lines outside the parsed YAML subset (nested maps, object/typed links) | `metadata."amp.frontmatter_raw"` (verbatim, never dropped) |

Declared: the store manifest (`amp.yaml`) and the computed `index/` are not
consumed; `status`/`superseded_by` stay metadata (no invented v2 supersession);
wiki-link targets are not resolved (a conversion has no database).

### AGENTS.md

Accepts one [AGENTS.md](https://agents.md/) file: plain Markdown, no required
fields. It has no memory schema, so this converter mirrors the Markdown lane
(`vanta_memory::seed::md_import`): the file is split into heading-delimited
sections (fenced code blocks are content, never structure) and each section
becomes one record in namespace `agents-md`, so retrieval returns the relevant
instruction instead of the whole file.

| AGENTS.md | Destination |
|---|---|
| heading breadcrumb | `key` — slug of `H1 / H2 / H3`, disambiguated `-2`, `-3`… when a heading repeats |
| heading line + section body | `payload`; heading-only sections are counted (`section.empty`) |
| heading breadcrumb, level | `metadata."agents_md.heading"`, `metadata."agents_md.level"` |
| section ordinal | `metadata."agents_md.section"` |
| timestamps | the format carries none → `0` sentinel |

### AIMEM bundle

Accepts an AIMEM Bundle (`draft-vu-aimem-bundle-00`, 2026-06-14, JSON): `format`
`aimem-bundle` (legacy `memoryai-bundle` accepted), `version` `"1"` (a future
major version is rejected). Chunks map to records in namespace
`aimem/<tenant_id>` (fallback `aimem/<producer>`); edges, entities and
chunk-entity links are preserved as JSON text on the chunk they relate to.

| AIMEM | Destination |
|---|---|
| envelope `checksum` | **verified** before mapping (RFC 8785 JCS + sha256; mismatch → error, non-string → error). A bundle without checksum is tolerated and counted (`bundle.checksum_missing`) |
| `chunks[].id` (URN) | `key`, `metadata.source_id` |
| `chunks[].content` | `payload` (required; chunk skipped without it) |
| `chunks[].content_hash` | verified; a mismatch skips the chunk and counts `chunk.content_hash_mismatch` |
| `chunks[].created_at` | `created_at_ms` = `updated_at_ms` |
| `chunks[].embedding` | **discarded** and counted (`chunk.embedding`), preserving `embedding_model`/`embedding_dim` as metadata — §2.7 allows a consumer to drop embeddings for an unsupported model, and `base64` is not a default dependency of this crate |
| other chunk fields (`memory_type`, `zone`, `is_pinned`, `tags`, …) | `metadata."aimem.<field>"` |
| `edges[]` | `metadata."aimem.graph.edges"` on the source chunk (JSON text of the edge objects); endpoints absent from the bundle are counted (`edge.source_unresolved`, `edge.target_unresolved`) |
| `entities[]` + `chunk_entities[]` | `metadata."aimem.graph.entities"` on the linked chunk (JSON text of the entity objects); links/entities without a destination are counted (`chunk_entity.*`, `entity.unlinked`) |
| duplicate chunk `id` inside one bundle | first wins; the duplicate is counted (`chunk.duplicate_id`) |
| COSE_Sign1 detached signature | **not verified** — signing is delegated (FIND-309); the checksum is the integrity layer this converter checks |

Declared limit of the checksum verifier: object keys are sorted by UTF-16 code
units, strings escaped per JCS, and numbers follow ECMAScript for the shapes
memory data uses (integral floats render without `.0`, `-0` as `0`, positive
exponents with `+`). Exotic magnitudes may still pick a different notation than
ECMAScript; that surfaces as a checksum mismatch, never as a silent accept.

## Determinism and idempotency

- Conversion output is deterministic: same input file → identical lines.
- Source ids become keys; id-less records get
  `xxh3_128(namespace, payload)` content keys. Re-importing the same export
  therefore **updates** records (`ImportReport.updated`) instead of duplicating
  them — the same content-hash idempotency used by the Markdown seed importer.

## Versioning and migration

- **JSONL schema (`schema_version`):** export always writes `2`; import accepts
  `1..=2` and normalizes v1 lines with the backfill defaults above. Anything
  newer is rejected (`unsupported memory export schema_version`) — a v1 reader
  never silently misreads a future line. Additive fields keep the same version;
  a breaking change bumps it.
- **Manifest schema (`schema_version`):** independent of the JSONL schema (`1`
  today). New manifest fields are additive; unknown fields are ignored by
  readers.
- **Migration:** v1 → v2 is handled on import (normalization), no manual step.
  Export → import is the supported path to move data between instances or
  versions; keep the sidecar manifest with the file to retain verifiability.

## Frontier formats (2026-10-05 survey)

How this format relates to the memory-portability formats active when this
section was written. The 2026 drafts mutate; each row carries its status and
date, and the mapping is a snapshot, not a frozen contract.

| Format | What it defines | Relation to JSONL v2 | Status |
|--------|-----------------|----------------------|--------|
| [AGENTS.md](https://agents.md/) | Plain-Markdown instructions for coding agents (no memory schema). | Complementary: instructions live in Markdown; VantaDB memory is data. Converted by `importers::agents_md` (one record per heading section); the MD export lane (`--format md`) covers the human-readable repo-memory side. | Stable de-facto format (stewarded by the Agentic AI Foundation, Linux Foundation). |
| [MCP](https://modelcontextprotocol.io/) | Tool-call transport; "memory servers" are a server category, not a canonical memory format. | VantaDB exposes memory tools over MCP (`export` / `import` inline JSONL); MCP standardizes transport, the interchange format is this document. | Active standard; no memory wire format to adopt. |
| [AAIF](https://datatracker.ietf.org/doc/draft-schemacommons-aaif/) | Portable agent *definition* + Agent State checkpoints (SHA-256 checksum of canonical JSON; signature field). | Different layer (agent definition/state, not memory records). Its checkpoint checksum aligns with this manifest's integrity approach. | IETF individual draft — v00, 2026-06-25, expires 2026-12-27 (work in progress). |
| [AIMEM](https://datatracker.ietf.org/doc/draft-vu-aimem-bundle/) | Memory interchange *bundle* (chunks/edges/entities), sha256 checksum over canonicalized JSON, COSE_Sign1 detached signature, idempotent re-import. | Closest frontier format: shared direction on checksum + deterministic idempotent keys. Converted by `importers::aimem`: checksum verified, chunks keyed by URN, graph preserved as metadata; embeddings dropped (counted). Signatures still delegated (FIND-309). | IETF individual draft — v00, 2026-06-14, expires 2026-12-16 (work in progress). |
| [ALF](https://github.com/agent-life/agent-life-data-format) | ZIP container of agent durable state: memory partitions (JSONL), identity, principals, encrypted credentials. | Same memory lane (JSONL partitions + manifest); VantaDB keeps memory only — identity/credentials are out of scope. **Not converted yet:** `.alf` is a ZIP archive and this crate has no ZIP dependency (adding one is an owner decision, FIND-311). | Release candidate (1.0.0-rc.5). |
| [AMP](https://github.com/agentmemoryprotocol/agentmemoryprotocol) | Markdown-first, graph-native memory nodes with wiki-links. | Complementary lane: human-editable Markdown (similar to the MD export lane); JSONL remains the machine transport. Converted by `importers::amp` (one node file per conversion, frontmatter mapped, unknown lines preserved raw). | Community draft (spec v0.1). |
| [W3C CG AI Agent Memory Interop](https://www.w3.org/groups/cg/ai-agent-memory-interop/) | Protocol-level memory cell: encrypted unit, post-quantum identity binding (ML-DSA-65), per-cell DEK envelopes, tamper-evident audit trails, cryptographic erasure. | Future-facing: encryption and PQC signatures are out of current scope (signature delegated to vanta-audit; encryption is a separate track). | Community Group; v1.0 charter adopted 2026-06-19. Its normative home is the SAIHM draft below — the CG publishes reports, not standards. |
| [SAIHM](https://datatracker.ietf.org/doc/draft-saihm-memory-protocol/) | Memory-layer protocol companion to MCP: encrypted cells (per-cell DEK), ML-DSA-65 identity binding, CBOR cells/receipts, sharing contracts with revocation, cryptographic erasure (GDPR Art.17); eight MCP tools. | Future-facing protocol layer: VantaDB's export carries records + sha256 integrity; signing/encryption/erasure receipts are separate tracks (FIND-309 / MEMG-17). | IETF individual draft — v01, 2026-05-27, expires 2026-11-28 (work in progress). |
| [Portable Agent Memory](https://arxiv.org/abs/2605.11032) | Cryptographically-verified memory transfer: content-addressable entries linked by a Merkle-DAG provenance graph (tamper-evidence), capability-based scoped disclosure, injection-resistant rehydration, JSON-first + optional CBOR. | Same direction as this manifest (tamper-evidence over exported memory); a Merkle-DAG is an alternative to per-file signatures for the deferred signing decision (FIND-309). | Research preprint — arXiv:2605.11032, 2026-05-10 (Apache-2.0 reference SDK). |
| [memorywire](https://arxiv.org/abs/2606.01138) | Operations wire format: JSON-Schema 2020-12 for five memory operations (remember / recall / forget / merge / expire) over four memory types, a MemoryStore interface, provenance field, optional HITL governance. | Complementary operations layer (not a storage format); composes with MCP, which VantaDB already speaks. | Research preprint — arXiv:2606.01138 v4, 2026-08-12 (reference implementation). |

Adoption boundary: this document (the interchange format) is the adopted
contract. Among the frontier rows, **AGENTS.md, AMP and AIMEM are converted**
by the SDK importers (`src/sdk/importers/`): they map into this format,
preserve unknown fields and count every discard. **ALF remains mapped, not
converted** (it is a ZIP container and adding a ZIP dependency is an owner
decision). The cryptographic layers are still delegated, not implemented:
AIMEM's COSE signature (FIND-309), SAIHM cells and the W3C CG's encryption/PQC
identity (MEMG-17). Where adopted, the integrity approach aligns with AIMEM's
checksum direction (sha256 over canonical bytes).

Industry baseline (Major Labs, *The State of Agent Memory*, June 2026): none of
the six leading systems (Letta, Mem0, Zep, LangMem, model-native memory,
Cognee) signs memory or ships full-fidelity export portability — a portable,
signed, verifiable memory record is still unshipped market-wide.

## See also

- [Migrating from Mem0](../user/tutorials/migrating-from-mem0.md)
- [Migrating from Zep / Graphiti](../user/tutorials/migrating-from-zep.md)
- [Migrating from Letta](../user/tutorials/migrating-from-letta.md)
- [Embedded SDK reference](./EMBEDDED_SDK.md#export--import)
