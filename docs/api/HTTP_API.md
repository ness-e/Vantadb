---
title: VantaDB HTTP API
kind: reference
status: active
description: "Default: http://127.0.0.1:8080"
tags: [vantadb, api]
---

# VantaDB HTTP API

> REST interface for the VantaDB HTTP server (optional, enabled via `vanta-cli server --http` or the `server` Cargo feature).
>
> **Specification rule:** [`openapi.yaml`](./openapi.yaml) is the formal, machine-readable
> specification (OpenAPI 3.1) and the single source of truth for request/response schemas.
> This document is the **narrative guide** — it explains how to use the API and shows
> worked examples. When this page and `openapi.yaml` disagree, fix one of them in the same
> PR that changes a route: do not let them drift (parity is enforced by
> `scripts/check_openapi_parity.mjs`).

## Base URL

```
http://<host>:<port>
```

Default: `http://127.0.0.1:8080`

## Authentication

Endpoints under `/api/` require a Bearer token when `api_key` (or `jwt_secret`) is configured:

```
Authorization: Bearer <VANTADB_API_KEY>
```

Without an API key **and** without a JWT secret the server fails closed: protected
requests are rejected with `401`. The explicit dev override `--allow-insecure`
(`allow_insecure: true`) restores unauthenticated local serving and logs a warning
once. `/health` is always public (liveness).

### Three identity levels

| Level | Credential | Notes |
|-------|-----------|-------|
| **L1 — transport** | `Authorization: Bearer <token>` | The token is matched against `api_key` / `alt_api_key` (or a JWT via `jwt_secret`). |
| **L2 — service** | Bearer token **plus** `x-vanta-service-id: <id>` | Registry-gated: a service id is only honored against a configured service registry. None exists today, so the header is rejected with `401` and never grants an identity. |
| **L3 — user** | Bearer token **plus** `x-vanta-user-key: <user key>` | The key is resolved against the `user` principal (`src/server/state.rs`, `USER_KEY_HEADER`). Resolution is **deny-by-default**: a missing or unknown key fails closed with `401` and the hint `"Provide a valid x-vanta-user-key header."` |

`x-vanta-user-key` is declared as the `userKey` security scheme in
[`openapi.yaml`](./openapi.yaml) (`components.securitySchemes.userKey`).

## Multi-tenant (namespace-scoped credentials)

**Tenant model:** a **namespace is a tenant boundary** (the namespace is the
keyspace partition: `node_id = H(namespace, key)`). There is no separate tenant
entity; isolation is enforced at the API layer, on top of the RBAC that
authorizes it.

**Credentials:** a Bearer token can be mapped to a role via
`rbac.token_role_map` (`Config.rbac_config`, programmatic today — no env/TOML
loader yet). Two tenant credentials can be provisioned per server (primary
`VANTADB_API_KEY` + rotation/alt `VANTADB_ALT_API_KEY`); N-credential
provisioning is future work (FIND-304). Namespace-scoped roles are declared in
`rbac.roles` (role name → `namespace_read` / `namespace_write` /
`namespace_delete` lists) and are registered **in addition to** the built-in
`admin`/`reader`/`writer` roles — built-in names cannot be overridden.

**Enforcement.** A credential whose role holds no global permission can only
touch its granted namespaces. The namespace is read from the request path
(`/api/v2/records/{ns}/…`), the query string (`?namespace=`) **and, on the
surfaces below, from the JSON body** — the union is enforced (a matching
`?namespace=` never masks a foreign body namespace). Any request whose
namespace cannot be determined falls back to the global permission check,
which a namespace-scoped role cannot pass (**fail closed**). Denials return
`403` and are audited (`auth_rbac`; metadata only — role + namespace + action,
never the token).

Two clarifications on the semantics:

- **Empty body declarations fail closed.** On a body-declared surface, a body
  that declares no namespace (blank/missing field, empty body, all-namespaces
  export, path import) **additionally requires the coarse global permission**
  (path/query namespaces, if any, are still checked) — otherwise a scoped
  credential could ride `?namespace=own` while the handler treats the empty
  namespace as "all namespaces" (e.g. `search_all`).
- **`writer`/`reader` role-bearing tokens are tightened.** They hold no
  `Namespace*` grants, so a namespaced surface (path, query **or body**) is
  denied — the same semantics SRV-05 already applied to path namespaces.
  Upgrade note: pre-0.9.0 a body-only namespace on `POST /records` fell through
  to the coarse global check and was allowed; it now returns `403`.
- `POST /api/v2/search` is a read operation: it requires a **read** grant
  (`namespace_read`), not a write grant.
- **Delete is its own action (FIND-301).** `DELETE` requires
  `namespace_delete` for the namespace; a role that does not declare it keeps
  deleting through `namespace_write` (backward compatibility). The coarse
  global check for delete stays write-class, so the built-in `writer` role
  keeps its global semantics.

| Surface | Namespace source | Scoped credential |
|---|---|---|
| `GET /api/v2/records/{ns}/{key}` (+`/versions`) | path | enforced |
| `POST /api/v2/records/{ns}/{key}/quarantine` | path | enforced (`apply`/`promote`/`reject` are namespace-scoped like the record ops) |
| `POST /api/v2/records` | body (`namespace`) | enforced |
| `POST /api/v2/records/batch` | body (every item) | enforced — any foreign namespace denies the whole batch |
| `POST /api/v2/records/merge` | body (`namespace`) | enforced |
| `DELETE /api/v2/records/{ns}/{key}` | path | enforced |
| `DELETE /api/v2/records?namespace=&filter=` | query | enforced |
| `GET /api/v2/list?namespace=` | query | enforced; no `namespace` → denied (all-namespaces fan-out needs a global role) |
| `POST /api/v2/search` | body (`namespace`) | enforced |
| `POST /api/v2/export` | body (`namespace`) | enforced; no `namespace` → denied (all-namespaces export needs a global role) |
| `POST /api/v2/import` | body (`records[].namespace`) | enforced; a `path` import declares no namespace → denied |
| `/api/v2/query` (IQL), graph, maintenance, threads, skills, snapshots | — | not enabled for scoped credentials (global roles only) |

**Per-namespace record quota (opt-in).** `VANTADB_MAX_RECORDS_PER_NAMESPACE`
(or `Config::with_max_records_per_namespace`) caps the number of records per
namespace (`0`/unset = unlimited). Fresh inserts over the cap are rejected with
a resource-limit error and an explicit message (surfaces: `POST /records`,
`POST /records/batch`, JSONL import; the `.vdbdump` bulk import is exempt in
0.9.0 — FIND-304); updates of existing keys do not count; deletes free slots;
`put_batch` is pre-checked (all-or-nothing). The
rejection is audited (`put`/`put_batch`, outcome `err`, reason
`quota_rejected: …`). The quota is a resource control (best-effort under
concurrent writers) — the isolation barrier is the namespace-scoped RBAC above.

**Billing boundary.** The engine does **not** bill: no metering or billing
logic ships in `vantadb` (0.9.0). Per-tenant metering is exportable from the
existing audit log (per-namespace `put`/`delete`/`auth_rbac` events); billing
belongs to the host/proxy layer (see `vanta-proxy` cost tracking).

## Response conventions

- **Success envelope:** write endpoints return `{ "success": true, ... }`.
- **Errors:** engine/handler failures return RFC 9457 Problem Details as
  `application/problem+json` (`type`/`title`/`status`/`detail`, plus the canonical
  `VANTADB_*` `code` as an extension member). The auth/rate-limit middleware still
  returns the legacy `{ "success": false, "error": "<message>" }` envelope with an
  optional `"hint"`. See [Error responses](#error-responses).
- **Metadata values are typed.** Record metadata values are tagged enums:
  `{"topic": {"String": "intro"}}`; nested values use recursive
  `{"Map": {…}}` / `{"Array": […]}`. The valid variants are `String`, `Int`, `Float`,
  `Bool`, `DateTime`, `ListString`, `ListInt`, `ListFloat`, `ListBool`, `ListDateTime`,
  `Null`, `Map`, `Array`; plain JSON values are accepted on input and normalized to
  that tagged form (EGO-05/EGO-10).
- **Namespaces may contain `/`** (e.g. `agent/main`) — URL-encode path segments as
  `agent%2Fmain`.
- **Rate limiting:** configurable via `rate_limit_rpm` (default 600 req/min). Exceeding it
  returns HTTP 429 with a `Retry-After` header.
- **Pagination:** list-style endpoints accept `limit` plus an opaque `cursor` (the
  `next_cursor` of the previous page — pass it back verbatim, never parse it) and return
  `{ …, next_cursor, has_more }`. An invalid cursor returns 400.
- **CORS:** off by default; enable via `VANTADB_ALLOWED_ORIGINS`.

## Quickstart (verified transcript)

The following session was executed against a real server (`vanta-cli server --http --port
18099 --db <tmp-dir>`); outputs below are verbatim:

```bash
# Liveness
curl http://127.0.0.1:18099/health
# → {"success":true,"data":"OK"}

# Put a record
curl -X POST http://127.0.0.1:18099/api/v2/records \
  -H "Content-Type: application/json" \
  -d '{"namespace":"agent/main","key":"note-1","payload":"VantaDB is a vector-native knowledge graph","metadata":{"topic":{"String":"intro"}},"vector":[0.1,0.2,0.3,0.4],"ttl_ms":null}'
# → {"namespace":"agent/main","key":"note-1",...,"version":1,"node_id":"258969631918792983342456585065684593810","vector":[0.1,0.2,0.3,0.4],...}

# Get it back
curl http://127.0.0.1:18099/api/v2/records/agent%2Fmain/note-1

# List records in a namespace
curl "http://127.0.0.1:18099/api/v2/list?namespace=agent/main"
# → {"records":[...],"next_cursor":null,"has_more":false}

# Hybrid search (text/BM25) — `ensure_indexes_current()` runs once at server
# startup only. Records written afterwards via the record API still need one
# `POST /api/v2/maintenance/index-rebuilds` before `text_query` works on a
# fresh DB (else `text_index not found: bm25`); single memory PUTs are indexed
# incrementally. Verified live-fire (campaign task GOV-B5).
curl -X POST http://127.0.0.1:18099/api/v2/search \
  -H "Content-Type: application/json" \
  -d '{"namespace":"agent/main","query_vector":[],"filters":{},"text_query":"vector-native","top_k":10,"distance_metric":"Cosine","explain":false}'
# → {"records":[{"record":{...},"score":0.57536423,"explanation":null}],"next_cursor":null,"has_more":false}

# IQL query (keywords are UPPERCASE)
curl -X POST http://127.0.0.1:18099/api/v2/query \
  -H "Content-Type: application/json" \
  -d '{"query":"INSERT NODE#7 TYPE note {title: \"hello\"} VECTOR [0.5, 0.5]"}'
# → {"success":true,"data":"Mutated 1 nodes: Node 7 inserted.","node_id":7}
curl -X POST http://127.0.0.1:18099/api/v2/query \
  -H "Content-Type: application/json" \
  -d '{"query":"FROM note"}'
# → {"success":true,"data":"Read 1 nodes.","nodes":[{"id":7,...}]}
```

## System

### `GET /health`

Liveness check. Unauthenticated.

```bash
curl http://127.0.0.1:8080/health
```

```json
{ "success": true, "data": "OK" }
```

### `GET /metrics`

Prometheus/OpenMetrics text format (`text/plain; version=0.0.4`), for scraping by
Prometheus or any OpenMetrics-compatible collector.

```text
# HELP vantadb_http_requests_total Total HTTP requests
# TYPE vantadb_http_requests_total counter
vantadb_http_requests_total{method="GET",route="/health",status="200"} 42
```

### `GET /api/v2/health`

Same liveness probe as `/health`, served behind auth middleware.

### `GET /api/v2/metrics`

Engine metrics as JSON for the web console: operational snapshot
(`VantaOperationalMetrics` — HNSW node count, WAL replay stats, memory breakdown,
query/import counters) plus per-namespace collection counts.

```json
{
  "metrics": {
    "startup_ms": 772,
    "wal_replay_ms": 0,
    "wal_records_replayed": 0,
    "hnsw_nodes_count": 3,
    "hnsw_logical_bytes": 268439356,
    "process_rss_bytes": 24449024,
    "records_imported": 0
  },
  "namespaces": {
    "agent/main": { "count": 1, "expiring_soon": 0, "expired": 0 }
  }
}
```

### `GET /api/v2/audit`

Query the audit event log written when auditing is enabled. Query parameters: `namespace`,
`op`, `outcome`, `limit` and the opaque `cursor`. Returns a newest-first page
(`{events, next_cursor, has_more}`); a `404` problem (`application/problem+json`) if
the audit log is not configured.

Audit events carry an optional `request_id` field: when the caller sends
`x-request-id`, `x-tracing-id` or `traceparent` (first match wins, truncated to
256 chars), the id is echoed on the audit events that request produces (auth
and server-side events), correlating log lines with HTTP requests.

The audit JSONL rotates by size: once the active file reaches
`audit_max_bytes` (default 10 MiB, env `VANTADB_AUDIT_MAX_BYTES`) it is renamed
to `<path>.1`, older archives shift to `.2`..`.N`, and files beyond
`audit_max_files` (default 5, env `VANTADB_AUDIT_MAX_FILES`) are deleted.

## Query

### `POST /api/v2/query`

Execute an IQL (Interactive Query Language) statement against the database.

**Request body:** `{ "query": "<IQL statement>" }`

**IQL keywords are case-sensitive uppercase.** Verified grammar summary:

| Operation | Syntax |
|-----------|--------|
| Read | `FROM <entity> [WHERE <field> ~ "<text>" \| <field> = <value> \| <field> ~ "<text>", min = <score>] [RANK BY <field> [DESC]] [FETCH <field>,...] [PROFILE keyword\|vector\|hybrid]` |
| Insert | `INSERT NODE#<id> TYPE <type> {<key>: <value>,...} [VECTOR [<f32>,...]]` |
| Update | `UPDATE NODE#<id> SET <key>=<value>,...` or `UPDATE NODE#<id> SET VECTOR [...]` |
| Delete | `DELETE NODE#<id>` |
| Relate | `RELATE NODE#<src> --"<label>"--> NODE#<dst> [WEIGHT <n>]` |

**Read response:**

```json
{
  "success": true,
  "data": "Read 1 nodes.",
  "node_id": null,
  "nodes": [
    {
      "id": 7,
      "semantic_cluster": 0,
      "relational": {
        "title": { "String": "hello" },
        "type": { "String": "note" }
      },
      "hits": 1,
      "confidence_score": 0.5
    }
  ]
}
```

**Write response:**

```json
{
  "success": true,
  "data": "Mutated 1 nodes: Node 7 inserted.",
  "node_id": 7,
  "nodes": null
}
```

Parse failures return a `400` problem (`application/problem+json`) whose `detail` is
`"Execution Error: IQL parse error ..."` and whose `code` is `VANTADB_VALIDATION_ERROR`.

## Records

### `POST /api/v2/records`

Create or overwrite a record (upsert by namespace+key). Body mirrors the SDK
`VantaMemoryInput`: `namespace`, `key`, `payload`, `metadata`, `vector` (nullable),
`sparse_vector` (nullable term-weight map), `ttl_ms` (nullable; null/omitted inherits the
namespace default TTL if configured, otherwise the record never expires).

```json
{
  "namespace": "agent/main",
  "key": "note-1",
  "payload": "VantaDB is a vector-native knowledge graph",
  "metadata": { "topic": { "String": "intro" } },
  "vector": [0.1, 0.2, 0.3, 0.4],
  "ttl_ms": null
}
```

Response is the stored record wire shape:

```json
{
  "namespace": "agent/main",
  "key": "note-1",
  "payload": "VantaDB is a vector-native knowledge graph",
  "metadata": { "topic": { "String": "intro" } },
  "created_at_ms": 1787432535128,
  "updated_at_ms": 1787432535128,
  "version": 1,
  "node_id": "258969631918792983342456585065684593810",
  "vector": [0.1, 0.2, 0.3, 0.4],
  "sparse_vector": null,
  "expires_at_ms": null,
  "superseded_by": null,
  "superseded_at_ms": null
}
```

### Namespace default TTL

A namespace ("collection") can declare a default TTL for its records via
`VANTADB_MEMORY_DEFAULT_TTL_MS` — comma-separated `namespace:ms` pairs, e.g.
`VANTADB_MEMORY_DEFAULT_TTL_MS="notes:86400000,chat:3600000"`.

- Applied to record writes (`put`/`put_batch`) that omit `ttl_ms` (or send `null`); an explicit `ttl_ms`
  always wins. Bulk import restores records as-given (no namespace default applied).
- Only new writes inherit the default — existing records are never backfilled
  when the default is configured (or changed) later.
- Namespaces without a configured default keep the never-expires semantics.

```bash
# New writes to "notes" expire 24h after they are stored.
curl -X POST http://127.0.0.1:8080/api/v2/records \
  -H 'content-type: application/json' \
  -d '{"namespace":"notes","key":"n1","payload":"remember this for a day"}'
# → "expires_at_ms": <now + 86400000>
```

### `DELETE /api/v2/records?namespace=<ns>&filter=<json>`

Delete all records in a namespace whose metadata matches the JSON-encoded filter passed
as query parameter.

```bash
curl -X DELETE "http://127.0.0.1:8080/api/v2/records?namespace=agent/main&filter=%7B%22op%22%3A%22Eq%22%7D"
```

### `POST /api/v2/records/batch`

Upsert multiple records in one call. Body is an array of the same record objects used by
`POST /api/v2/records`; the response is an array of stored records.

### `POST /api/v2/records/merge`

Multi-writer merge (`MEMG-05`, [ADR-0055](../dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md)):
resolves an incoming writer's record against the stored one with explicit last-write-wins over
`(updated_at_ms, canonical content bytes)` and conflict detection at equal time.

The body is a **complete** `MemoryRecord` — the shape `GET /api/v2/records/{ns}/{key}` returns, so a
sync client can read from one store and merge into another unchanged. It carries the **writer's**
`updated_at_ms` (the clock that decides the order). `node_id` is re-derived from namespace+key;
`created_at_ms` and `version` are store-local bookkeeping (on update the stored creation time is
kept and the version advances past the record it replaces; on first insert the incoming values are
persisted as-is, so a sync client should send the source record verbatim).

```bash
curl -X POST http://127.0.0.1:8080/api/v2/records/merge \
  -H 'content-type: application/json' \
  -d '{"namespace":"agent/main","key":"note-1","payload":"v2","metadata":{},
       "created_at_ms":0,"updated_at_ms":1787432600000,"version":1,"node_id":"0",
       "vector":null,"expires_at_ms":null}'
```

The response is the non-silent decision:

```json
{ "outcome": "updated", "conflict": false, "winner_updated_at_ms": 1787432600000 }
```

`outcome` is one of `inserted` (no current record), `updated` (incoming won), `stale_rejected`
(stored record is newer or won the tie-break — the incoming record was **not** stored), or
`already_current` (identical content, older/equal clock — no write). `conflict: true` marks an
equal-time collision resolved by the deterministic content tie-break.

Declared limits (ADR-0055): wall-clock skew between writers can invert the true causal order; the
equal-time tie-break is arbitrary-but-convergent, not semantic; and `put` racing a merge on the same
key is outside v1 coverage (the merge lock serializes merge-vs-merge only).

### `GET /api/v2/records/{ns}/{key}`

Fetch a single record by namespace and key (URL-encode `/` inside the namespace as
`%2F`). Returns the same wire shape as the PUT response; missing records return a
`404` problem (`application/problem+json`) with `detail` `"record not found: <key>"`.

### `DELETE /api/v2/records/{ns}/{key}`

Soft-delete (tombstone) a record.

```json
{ "deleted": true }
```

A subsequent GET returns `record not found`.

### `GET /api/v2/records/{ns}/{key}/versions?version=<n>`

Version history of a record. Returns an array of every **retained** revision,
oldest first; with `version` returns only that revision.

There is no `limit`/`cursor` here, by decision (`FIND-158`, API-03). The
response is a per-key window with a ceiling configured server-side:
`version_history_limit` (default **32**, FIFO-evicted on every write). It is
unbounded only when an operator disables the cap
(`VANTADB_VERSION_HISTORY_LIMIT=0`). Paginating would turn this array into a page
object — the `limit` + `cursor` + `has_more` scheme that `/list` and `/search`
use — and break every array consumer, to guard a configuration the operator
opted into. Use `?version=<n>` for a point-read. Revisit if a deployment with
the cap disabled shows histories large enough to matter.

### `POST /api/v2/records/{ns}/{key}/quarantine`

The way **out** of quarantine (`FIND-188`, ADR-0046 §D5). `POST /records` already
accepts the write flag (`quarantine: true`, T1) and `POST /search` the
`include_quarantined` view (T3), so without these ops a client could create and
see quarantined content but never resolve it — and a quarantined record is
excluded from the default **search/list/recall** paths **and never purged by
TTL**, i.e. retained forever (the point-read `GET` still returns it with the
state visible; ADR-0046 §D5).

Body: `op` (required) plus an optional `reason` for `apply`.

| `op` | Clause | Effect |
|------|--------|--------|
| `apply` | T1d | Quarantines an existing record post-hoc. `reason` defaults to `explicit_write` (`unreviewed_import`, `derived_promotion`, `policy_match` are the other stable codes); the applier is `system:quarantine_apply` and the review deadline comes from config. Idempotent: an already-quarantined record is returned as-is. |
| `promote` | T2 | Clears the four quarantine fields so the record is visible to default retrieval again. A **state** change, not a content change: `version` is untouched. If its TTL already lapsed, the next sweep may purge it. |
| `reject` | T4 | **Deletes** the record (destructive — the call itself is the confirmation). Both the delete and the rejection are audited. |

`reject` is not a duplicate of `DELETE /api/v2/records/{ns}/{key}`: the generic
DELETE also removes a quarantined record, but `reject` is the only path that
**guards** on the state (a non-quarantined record is an error, not a silent
delete) and resolves a record hidden by a lapsed TTL (`get_including_expired`,
`FIND-250`) so T4 stays a real exit for the pathological case. The audit trail
differs too (`quarantine_reject` on top of `delete`).

```json
{ "op": "apply", "reason": "policy_match" }
```

`apply`/`promote` respond with the resulting state; `reject` reports the deletion:

```json
{
  "namespace": "agent/main",
  "key": "imported-note",
  "op": "apply",
  "quarantined_at_ms": 1765000000000,
  "quarantine_reason": "policy_match",
  "quarantined_by": "system:quarantine_apply",
  "quarantine_review_due_ms": 1767592000000,
  "version": 3
}
```

An unknown `op` is a `400` with the supported list — never a silent no-op. The
response shape matches the MCP `memory_quarantine` tool.

### `GET /api/v2/list?namespace=<ns>&limit=100&cursor=<cursor>&filter_ops=<json>&include_quarantined=<bool>`

Cursor-paginated listing of records in a namespace. `cursor` is the opaque
`next_cursor` from the previous page; `has_more` mirrors `next_cursor != null`.

`include_quarantined` (`FIND-188`, ADR-0046 §D5; default `false`) opts in to the
quarantine view: quarantined records are excluded from the default **search,
list and recall** paths. `GET /api/v2/records/{ns}/{key}` still returns such a
record with its quarantine state visible — never a 404 by design. This
is the enumeration path for the review queue — `list` is the only endpoint that
enumerates without a query — and the records it surfaces are resolved with
`POST /api/v2/records/{ns}/{key}/quarantine`.

```json
{
  "records": [ { "...record wire shape..." : "" } ],
  "next_cursor": null,
  "has_more": false
}
```

When called **without `namespace`** (all-namespaces fan-out), each namespace is
listed with an internal per-namespace window of `cursor + limit + 1` records —
the extra record is the `has_more` probe the handler adds, exactly like the
single-namespace path — and the response carries one additional additive field:

```json
{
  "records": [ ... ],
  "next_cursor": null,
  "has_more": false,
  "truncated_namespaces": ["big-ns"]
}
```

`next_cursor` remains a **single global position** over the merged window, not a
composite cursor: a per-namespace position would have to be versioned into the
wire and would need the namespace list to be stable across pages, to fix a case
that is already signalled. `truncated_namespaces` lists the namespaces whose own
page was capped and may hold more records than this response contains; it is
empty when no namespace was truncated. That field **is** the contract — clients
must treat a non-empty value as "request these namespaces individually for
complete results" (`FIND-158`).

### `POST /api/v2/export`

Export records to a JSONL file on the server. Body: `path` (required), optional
`namespace` and `filter` (array of AND-combined metadata filter objects).

### `POST /api/v2/import`

Import records inline (`records`) or from a server-side file (`path`). With a file, set
`format` to `jsonl` (default) or `bulk` for `.vdbdump` bulk files. `records` and `path`
are mutually exclusive.

`quarantine` (`FIND-188`, ADR-0046 §D5, T1c; default `false`): mark every imported
record that does not already carry quarantine state as `unreviewed_import`
(applier `system:import`). Records imported with their own state keep it verbatim —
an export/import roundtrip reproduces the state exactly. Rejected with `400` on
`format: "bulk"` (raw engine-path ingest, no per-record validation): a trust
control that cannot be honoured fails closed instead of returning 200.

Both `POST /api/v2/export` and `POST /api/v2/import` keep a **verb path, by
decision** (`FIND-158`): they are one-shot actions around data that crosses the
server boundary (`export` writes a file, `import` reads one), not stored
collections. The plural rule applies to collections you can `GET`; there is no
`/exports` or `/imports` resource to list or fetch, and inventing one just to
pluralize the path would document a resource that does not exist.

## Search

### `POST /api/v2/search`

Vector / sparse / BM25 hybrid similarity search over a namespace. Wire format mirrors the
SDK's `VantaMemorySearchRequest` plus cursor pagination: `limit` = page size (defaults to
`top_k`) and `cursor` = the opaque `next_cursor` from the previous page. An empty
`query_vector` skips dense search; `text_query` drives BM25 lexical scoring.
`distance_metric` is one of `Cosine`, `Euclidean`, `SparseDot`; `explain: true` adds a
`VantaSearchExplanation` per result.

SCH-07 query params (ADR-0046, all optional): `min_confidence` (`[0, 1]`; rejects
out-of-range at the boundary), `as_of_ms` (valid-time point), `valid_window`
(`{from_ms, to_ms}` half-open overlap), `include_quarantined` (default `false`:
quarantined records are excluded). An empty `namespace` searches **all**
namespaces (merged by score).

> Text search works on fresh databases out of the box: the server ensures index state
> at startup (MOD-12). `POST /api/v2/maintenance/index-rebuilds` remains available for
> explicit rebuilds of existing data.

**Request:**

```json
{
  "namespace": "agent/main",
  "query_vector": [],
  "filters": {},
  "text_query": "vector-native",
  "top_k": 10,
  "distance_metric": "Cosine",
  "explain": false
}
```

**Response:**

```json
{
  "records": [
    {
      "record": { "...record wire shape (incl. v2 valid-time/confidence/quarantine fields)..." : "" },
      "score": 0.57536423,
      "explanation": null
    }
  ],
  "next_cursor": null,
  "has_more": false,
  "abstained": false,
  "abstention_reason": null
}
```

`abstained`/`abstention_reason` are the selective-abstention signal (ADR-0046 §D2):
when the server runs with `VANTADB_CONFIDENCE_THRESHOLD` set and every candidate
falls below it, `abstained` is `true` and `abstention_reason` reports the stable
code (`no_candidates_above_threshold` | `all_quarantined`) — never a silent empty
page. The signal is produced on the single-namespace path; the all-namespaces
fan-out merges per-namespace rankings without a page object, so it reports
`false`/`null` (N/A). With the threshold unset (default) the response behaves
exactly as before: `abstained` travels as `false` and `abstention_reason` as
`null`, the two additive fields being the only difference.

### `GET /api/v2/autocomplete?prefix=<prefix>`

IQL completion suggestions for a prefix.

```bash
curl "http://127.0.0.1:8080/api/v2/autocomplete?prefix=FR"
```

```json
["FROM"]
```

## Graph

All graph endpoints share a generic traversal request body rooted at numeric node ids:

| Method | Path | Description |
|--------|------|-------------|
| `POST` | `/api/v2/graph/bfs` | Breadth-first traversal |
| `POST` | `/api/v2/graph/dfs` | Depth-first traversal |
| `POST` | `/api/v2/graph/degree` | In/out degree map per node |
| `POST` | `/api/v2/graph/centrality` | Centrality scores per node |
| `POST` | `/api/v2/graph/pagerank` | PageRank scores per node |
| `POST` | `/api/v2/graph/v2/bfs` | BFS (v2 engine, WEB-02 extended SDK surface) |
| `POST` | `/api/v2/graph/v2/dfs` | DFS (v2 engine) |
| `POST` | `/api/v2/graph/v2/degree` | Degree (v2 engine) |

**Request (verified):**

```json
{ "roots": [7], "max_depth": 2 }
```

> `roots` are numeric node IDs and `max_depth` is required in practice; string roots or a
> missing `max_depth` return a 400 deserialization error.

**Traversal response (bfs/dfs):** array of visited nodes in visit order.

```json
[7]
```

**Degree response:** map of node id to `[in_degree, out_degree]`.

```json
{ "7": [0, 0] }
```

Centrality/PageRank return a score object keyed by node id.

## Maintenance

### `DELETE /api/v2/maintenance/expired-records`

Removes expired (TTL elapsed) records. Physically deletes the node plus its
derived/scalar/text index entries - not just hiding it from reads. `purged` is
the number of records actually removed: a record re-written between the expiry
scan and the delete is skipped and deferred to a later sweep (FIND-245), so the
count can be lower than the number of expired records.

Records in quarantine are skipped: TTL never takes a record out of quarantine
(ADR-046 §D5 — only `quarantine_promote`/`quarantine_reject` do). They stay
hidden from reads while the deadline is lapsed.

```json
{ "purged": 0 }
```

Expiry is enforced twice: lazily on reads (an expired record is hidden from `GET`,
`search` and `list` immediately) and physically by this purge. The server runs the
same purge automatically in the background (`VANTADB_TTL_SWEEP_INTERVAL_MS`, default
`60000`, `0` disables; skipped on read-only engines); this endpoint stays available
for on-demand cleanup and tests.

### `POST /api/v2/maintenance/compactions`

Compacts underlying storage layers. Returns a result acknowledgement object.

### `POST /api/v2/maintenance/flushes`

Forces pending WAL/memory writes down to durable storage. Returns a result object.

### `POST /api/v2/maintenance/index-rebuilds`

Rebuilds secondary indexes (text/HNSW) for the database. Long-running: served under the
extended request timeout.

```json
{
  "scanned_nodes": 1,
  "indexed_vectors": 1,
  "skipped_tombstones": 0,
  "duration_ms": 0,
  "derived_rebuild_ms": 0,
  "index_path": "<db>/data/vector_index.bin",
  "success": true
}
```

### `GET /api/v2/snapshots`

Lists snapshot names available on this database.

```json
["demo-snap"]
```

### `POST /api/v2/snapshots/{name}`

Creates a named snapshot of the current database state.

```json
{
  "name": "demo-snap",
  "path": "<db>/data/snapshots/demo-snap"
}
```

## Threads

Conversation threads store role-tagged messages as auto-embedded nodes.

### `GET /api/v2/threads?limit=<n>&cursor=<cursor>`

Lists threads as a cursor page (`cursor` is the opaque `next_cursor`).

```json
{
  "threads": [
    {
      "thread_id": "310279622029206533993990662647183162021",
      "title": "demo thread",
      "messages": [],
      "created_at": 1787432771,
      "updated_at": 1787432771,
      "metadata": {}
    }
  ],
  "next_cursor": null,
  "has_more": false
}
```

### `POST /api/v2/threads`

Creates a thread (HTTP 201). Body: `{ "title": "<human-readable title>" }`.

```json
{ "thread_id": "310279622029206533993990662647183162021" }
```

### `GET /api/v2/threads/{id}`

Fetches a thread with its messages.

```json
{
  "thread_id": "310279622029206533993990662647183162021",
  "title": "demo thread",
  "messages": [
    {
      "role": "user",
      "content": "hello thread",
      "timestamp": 1787432790463,
      "metadata": {}
    }
  ],
  "created_at": 1787432771,
  "updated_at": 1787432790,
  "metadata": {}
}
```

### `POST /api/v2/threads/{id}/messages`

Appends a role-tagged message (auto-embedded). Body requires `role` and `content`.

```json
{ "sent": true }
```

### `DELETE /api/v2/threads/{id}`

Deletes the thread and its messages.

## MCP proxy (MCP-35)

### `POST /api/v2/mcp/proxy`

MCP-over-HTTP escape hatch. The body is a JSON-RPC request object
(`{method, params}`); the route forwards the two methods that need storage:

| `method` | Forwarded to | Notes |
|----------|--------------|-------|
| `tools/call` | `handle_tools_call` | `params` is `{name, arguments}` |
| `resources/read` | `handle_resources_read` | `params` is `{uri}` |

Any other method answers `-32601` (`proxy: method not supported: <method>`).

The response envelope is `{success: true, data: <result>}` on success and
`{success: false, error: {code, message, data}}` on failure.

> **Scope note:** this route lives in the **MCP server's** HTTP router
> (`vantadb-mcp/src/server.rs`), not in `src/server/router.rs`. It is
> loopback-only and, when `api_key`/`alt_api_key` is configured, requires a
> matching `Authorization: Bearer` header (a mismatch answers `401` with
> `-32005`). Since FIND-446 `scripts/check_openapi_parity.mjs` scans both
> routers and `openapi.yaml` documents the path as `x-internal: true` (internal
> route, not part of the public surface).

## Code indexing (R11)

### `POST /api/v2/code/index`

Indexes a source tree into a memory namespace and returns the pass report.
Same pipeline as the MCP `code_index` tool (`vantadb-code`): chunks files by
symbol (`.rs`, `.py`, `.ts`, `.tsx`, `.js`, `.jsx`), writes `file:`/`sym:`
records plus `defines` edges, and is idempotent by content hash (unchanged
files are skipped, changed files reconcile stale symbols).

Request:

```json
{ "namespace": "code", "path": "src", "max_files": 200 }
```

`namespace` and `path` are required; `max_files` is optional (default `200`,
hard cap `2000`). Response (`200`):

```json
{
  "namespace": "code",
  "root": "src",
  "indexed_files": 1,
  "skipped_unchanged": 0,
  "symbols_indexed": 3,
  "stale_symbols_removed": 0,
  "orphans_removed": 0,
  "files_skipped": 0,
  "truncated": false,
  "symbols_truncated": false
}
```

Errors: `400` for an invalid body or path, `401`/`403` from the auth/RBAC
layers, `503` when this server has no indexer mounted (read-only deployments),
and the standard `5xx` problem for engine failures. Engine/handler errors are
`application/problem+json` (RFC 9457); auth-layer errors keep the legacy JSON
envelope.

> **Security note.** `path` arrives over the network, so it is validated as
> untrusted input before touching the filesystem: empty paths, NUL bytes and
> `..` components are rejected, and the path must be an existing directory.
> It is still a **server-local** path (the endpoint has the server's own
> filesystem trust, like the other `/api/v2/*` write routes) — expose the
> server only on loopback or behind the configured auth.
>
> Long-running: served under the extended request timeout. The indexing
> pipeline is injected by `vantadb-server` (`ServerHooks::code_index`); the
> core crate cannot depend on `vantadb-code` (Cargo cycle).

## Web Console (stable)

### `GET /dashboard` and `GET /dashboard/{path}`

Web console entry point and static asset fallback for Vanta Studio. Requires starting the
server with `--dashboard-dir <dir>`; otherwise `/dashboard` responds 404 with a hint.

> **No authentication.** These routes are mounted by `mount_dashboard` **after**
> the auth middleware (`src/server/router.rs`), so they are **public on
> loopback** even when `require_auth` guards `/api/v2/*`. `openapi.yaml` declares
> them with `security: []` on purpose.

> Promoted from experimental to stable 2026-08-25: covered by e2e tests and served as the
> Vanta Studio admin surface (ADR-0026/ADR-0027).

## Experimental endpoints

> ⚠️ **Experimental** - these routes are marked `x-experimental: true` in
> `openapi.yaml`. They are unstable and may change without notice.

### `POST /api/v2/conversations`

Conversational ingestion (MEM-55 data plane): auto-selects or creates a thread and
appends a turn (HTTP 201). Body requires `role` and `content`; optional `thread_id`
(omitted creates/reuses the default thread), `title` and `ttl_secs`.

### `GET /api/v2/skills?limit=<n>&cursor=<cursor>`

Lists skill head rows (lean view — no content body; capped at 200 items, default limit
50), filtered by `owner_agent` and/or `name_prefix`. Cursor-paginated page:
`{items, total, next_cursor, has_more}`.

### `POST /api/v2/skills`

Creates a versioned skill (version 1). Body: `owner_agent`, `name`, `content`,
optional `description`, `metadata`, `ttl_secs`. Idempotent when the same
`(owner_agent, name)` + content already exists (`idempotent: true` in the
response). Duplicate name with different content → 409.

### `PUT /api/v2/skills/{skill_id}?owner_agent=<a>&expected_version=<n>`

Replaces description and content, appending a new immutable version. A stale
`expected_version` returns 409 (optimistic lock). A foreign `owner_agent`
returns the same 404 as a missing skill (anti-enumeration).

### `PATCH /api/v2/skills/{skill_id}?owner_agent=<a>&expected_version=<n>`

Partial update — only provided fields (`description`, `content`, `metadata`)
change. Same optimistic-lock and ownership semantics as PUT.

### `DELETE /api/v2/skills/{skill_id}?owner_agent=<a>&expected_version=<n>`

Removes every version plus the head index row.

## Distribution

The HTTP server is bundled in the `vanta-cli` binary. The standalone
`vantadb-server` crate is **not** published to `crates.io` (`publish = false`),
so installation always goes through one of the following paths:

| Path | What you get | Use when |
|------|--------------|----------|
| [`vanta-cli`](https://github.com/ness-e/Vantadb/releases) binary from **GitHub Releases** (precompiled tarballs: `vantadb-x86_64-unknown-linux-gnu.tar.gz`, `vantadb-windows-x86_64.zip`, etc.) | `vanta-cli` with `server` feature enabled | You want zero toolchain friction — download the asset for your platform from the latest [GitHub Release](https://github.com/ness-e/Vantadb/releases) |
| `pip install vantadb-py` + Python launcher | Same engine, embedded | You already use the Python SDK and only need the server occasionally |
| `cargo install --git https://github.com/ness-e/Vantadb.git --bin vanta-cli --features server` | `vanta-cli` built from source with the `server` feature | Rust developers / CI builders |

> **Why no `cargo install vantadb-server`?** The server crate ships with
> `publish = false`; it is only ever built as part of the GitHub Release
> pipeline or from a local `cargo` checkout. See the research modules registry
> (`.opencode/references/research-modules.md`, local-only tooling;
> `vantadb-server` entry, last updated 2026-08-25) for the canonical
> distribution note.

Once the binary is on your `PATH`, see [Starting the Server](#starting-the-server) below.

---

## Positioning vs other vector databases

> **Honest comparison (verified 2026-08-29).** This table summarizes where
> VantaDB differs from popular alternative vector databases. Every cell is
> backed by an official source linked below — no claims without a
> reproducible reference.

| Capability | VantaDB | Qdrant | Weaviate | Milvus | Marqo (OSS) |
|---|---|---|---|---|---|
| **Local-first / embedded default** | ✅ Library-first (`vantadb` crate), HTTP server optional | ❌ Service only | ❌ Service only | ❌ Service only | ❌ Service only |
| **Default auth posture** | ✅ Refuse-to-start on non-loopback without `VANTADB_API_KEY` ([FIND-07](#security-guard-refuse-to-start-on-exposed-unauthenticated-binds-find-07)) | ⚠️ Open by default; user must set `api_key` and bind host ([source](https://qdrant.tech/documentation/security/#secure-your-instance)) | ⚠️ Anonymous access supported; opt-out via env vars ([source](https://weaviate.io/developers/weaviate/configuration/authorization#anonymous-users)) | ⚠️ Opt-in via `common.security.authorizationEnabled: true` ([source](https://milvus.io/docs/authenticate.md)) | n/a (deprecated, [README](https://github.com/marqo-ai/marqo/blob/mainline/README.md)) |
| **Rate limiting with fail-closed startup** | ✅ `GovernorLayer` build failure refuses to start (AUD-021) | ⚠️ Pluggable; no documented fail-closed invariant | ⚠️ Pluggable; no documented fail-closed invariant | ⚠️ Pluggable; no documented fail-closed invariant | n/a |
| **RBAC per namespace / collection** | ✅ `token_role_map` with `NamespaceRead` / `NamespaceWrite` (SRV-05) | ✅ JWT-based, per-collection, v1.9+ ([source](https://qdrant.tech/documentation/security/#granular-access-api-keys)) | ✅ RBAC GA from v1.29 ([source](https://weaviate.io/developers/weaviate/configuration/authorization#role-based-access-control-rbac)) | ✅ RBAC / users + roles ([source](https://milvus.io/docs/authenticate.md)) | ❌ |
| **Audit log + tracing IDs** | ✅ JSONL rotation + `x-request-id` / `traceparent` correlation (SRV-01, SRV-02) | ✅ Audit v1.17+, tracing v1.18+ ([source](https://qdrant.tech/documentation/security/#audit-logging)) | ✅ Authorization audit logging ([source](https://weaviate.io/developers/weaviate/configuration/authorization#role-based-access-control-rbac)) | ✅ External tools (Attu, Milvus Backup) | ❌ |
| **Zero-downtime key rotation** | ✅ `VANTADB_ALT_API_KEY` (SRV-04, mirrors Qdrant v1.17 `alt_api_key`) | ✅ `alt_api_key` v1.17+ ([source](https://qdrant.tech/documentation/security/#rotate-an-admin-api-key)) | ⚠️ Manual process | ⚠️ Manual process | ❌ |
| **TLS** | ✅ rustls, 1.2 + 1.3, optional cert reload | ✅ ([source](https://qdrant.tech/documentation/security/#tls)) | ✅ | ✅ | ✅ |
| **Hardened, dependency-free runtime** | ✅ Rust stdlib only, no JVM/Go runtime | ❌ | ❌ | ❌ | ❌ |
| **Runtime dependencies** | Minimal Rust stdlib + `tokio` / `axum`; no JVM/Go | C++ / Rust | Go | Go + C++ + etcd | Python + OpenSearch |

**Where VantaDB is honestly behind** (no marketing spin):

- **No distributed cluster today.** Milvus, Qdrant (distributed mode),
  Weaviate all scale horizontally; VantaDB is currently single-node. See
  `docs/dev/research/2026-08-25-vantadb-server/` for the distributed-mode
  roadmap and explicit non-goals.
- **No OIDC / SSO yet.** SRV-06 MVP ships offline HS256 JWT Bearer
  (`VANTADB_JWT_SECRET`, ADR-0039); OIDC discovery stays delegated. Until
  OIDC lands, API keys, JWT, and bearer tokens are the auth surface.
- **No mTLS for inter-node.** SRV-09 is on the roadmap. Today the HTTP
  server is single-node, so the gap is not user-visible.
- **Encryption at rest is opt-in and partial.** The `encryption` feature
  (off by default) encrypts the WAL, the VantaFile segments, the backend KV
  and the HNSW image when `VANTADB_ENCRYPTION_KEY` is set; the text index and
  the snapshots follow by transitivity. The **keys** of the backend and the
  **tokens** of the text index stay in cleartext (they are part of the key, not
  of the value), the value sizes leak, and the mode is decided from the bytes on
  disk: an existing plaintext database is never migrated in place (the key is
  ignored with a warning). Block-storage encryption remains the operator's
  responsibility. Full limits: `SECURITY.md`.

**Sources** (all verified 2026-08-29 via `webfetch`):

- VantaDB internal: this document, [`docs/user/operations/SECURITY.md`](../user/operations/SECURITY.md),
  [`docs/user/operations/hardening.md`](../user/operations/hardening.md).
- [Qdrant — Security & Access Control](https://qdrant.tech/documentation/security/) (authentication,
  alt_api_key rotation v1.17+, RBAC v1.9+, audit v1.17+, tracing v1.18+, TLS v1.2+).
- [Weaviate — Authorization](https://weaviate.io/developers/weaviate/configuration/authorization) (Admin list,
  RBAC v1.29 GA, anonymous access opt-in).
- [Milvus — Authenticate User Access](https://milvus.io/docs/authenticate.md) (`authorizationEnabled`
  config, `root:Milvus` default user).
- [Marqo — mainline README](https://github.com/marqo-ai/marqo/blob/mainline/README.md) — explicitly
  states the OSS project is deprecated and points to `marqo.ai` for the
  commercial product.

> **Last reviewed**: 2026-08-29. Re-verify in 90 days or before any
> marketing claim citing this table.

---

## Starting the Server

```bash
# HTTP server only
vanta-cli server --http --port 8080 --host 127.0.0.1 --db ./vanta_data

# MCP and HTTP are mutually exclusive modes. Passing --http --mcp together
# starts MCP only (mcp_mode = mcp && !http); HTTP is not served.
vanta-cli server --mcp --port 8080 --db ./vanta_data

# With TLS
vanta-cli server --http --port 443 --db ./vanta_data
# Requires VANTADB_TLS_CERT and VANTADB_TLS_KEY env vars
# TLS requires the `tls` Cargo feature.
```

Note: the `server` Cargo feature gates the HTTP/MCP wrapper. If your build lacks it,
rebuild with `cargo build --features server`.

### Security guard: refuse-to-start on exposed unauthenticated binds (FIND-07)

The server **refuses to start** when all of the following hold:

- The bind host is non-loopback (anything other than `127.0.0.1`, `localhost`, `::1` — e.g. `0.0.0.0`)
- No API key is configured (`VANTADB_API_KEY` unset)
- No explicit dev override is given

The startup error explains every remediation path:

```text
Refusing to start: non-loopback host without an API key
Fix either way: (1) set VANTADB_API_KEY to enable Bearer auth, or
(2) bind a loopback host (127.0.0.1/localhost/::1), or (3) pass
--allow-insecure to override this check in dev.
```

**Dev override** — `--allow-insecure` bypasses the check for local development.
The server then logs a prominent warning and starts unauthenticated:

```bash
# Explicitly opt in to an exposed, unauthenticated server (dev only)
vanta-cli server --http --host 0.0.0.0 --port 8080 --db ./vanta_data --allow-insecure
```

Loopback binds without a key keep working as before (dev mode). Setting
`VANTADB_API_KEY` makes any host acceptable; `--require-auth` additionally
refuses to start without a key regardless of host.

> **Hardening Guide**: For production deployment security (TLS, key rotation, RBAC, audit, monitoring), see [`docs/user/operations/hardening.md`](../user/operations/hardening.md).

## Route Summary

| Method | Path | Auth | Domain | Description |
|--------|------|------|--------|-------------|
| `GET` | `/health` | No | System | Liveness check |
| `GET` | `/metrics` | Bearer (if configured) | System | Prometheus metrics (OpenMetrics format) |
| `GET` | `/api/v2/health` | Bearer (if configured) | System | Authenticated health check |
| `GET` | `/api/v2/metrics` | Bearer (if configured) | System | Engine metrics as JSON |
| `GET` | `/api/v2/audit` | Bearer (if configured) | System | Audit event log |
| `POST` | `/api/v2/query` | Bearer (if configured) | Query | Execute IQL query |
| `POST` | `/api/v2/records` | Bearer (if configured) | Records | Put record (upsert) |
| `DELETE` | `/api/v2/records` | Bearer (if configured) | Records | Delete records by metadata filter |
| `POST` | `/api/v2/records/batch` | Bearer (if configured) | Records | Put records batch |
| `POST` | `/api/v2/records/merge` | Bearer (if configured) | Records | Multi-writer merge (ADR-0055) |
| `GET` | `/api/v2/records/{ns}/{key}` | Bearer (if configured) | Records | Get record |
| `DELETE` | `/api/v2/records/{ns}/{key}` | Bearer (if configured) | Records | Delete record (tombstone) |
| `GET` | `/api/v2/records/{ns}/{key}/versions` | Bearer (if configured) | Records | List record versions |
| `POST` | `/api/v2/records/{ns}/{key}/quarantine` | Bearer (if configured) | Records | Quarantine ops: apply (T1d) / promote (T2) / reject (T4) |
| `GET` | `/api/v2/list` | Bearer (if configured) | Records | Paginated record list |
| `POST` | `/api/v2/export` | Bearer (if configured) | Records | Export records to JSONL file |
| `POST` | `/api/v2/import` | Bearer (if configured) | Records | Import records (inline/file) |
| `POST` | `/api/v2/search` | Bearer (if configured) | Search | Hybrid search |
| `GET` | `/api/v2/autocomplete` | Bearer (if configured) | Search | IQL autocomplete |
| `POST` | `/api/v2/graph/bfs` | Bearer (if configured) | Graph | Breadth-first traversal |
| `POST` | `/api/v2/graph/dfs` | Bearer (if configured) | Graph | Depth-first traversal |
| `POST` | `/api/v2/graph/degree` | Bearer (if configured) | Graph | Node degree |
| `POST` | `/api/v2/graph/centrality` | Bearer (if configured) | Graph | Centrality scores |
| `POST` | `/api/v2/graph/pagerank` | Bearer (if configured) | Graph | PageRank scores |
| `POST` | `/api/v2/graph/v2/bfs` | Bearer (if configured) | Graph | BFS (v2 engine) |
| `POST` | `/api/v2/graph/v2/dfs` | Bearer (if configured) | Graph | DFS (v2 engine) |
| `POST` | `/api/v2/graph/v2/degree` | Bearer (if configured) | Graph | Degree (v2 engine) |
| `DELETE` | `/api/v2/maintenance/expired-records` | Bearer (if configured) | Maintenance | Delete expired records (was `/maintenance/purge`) |
| `POST` | `/api/v2/maintenance/compactions` | Bearer (if configured) | Maintenance | Compact storage |
| `POST` | `/api/v2/maintenance/flushes` | Bearer (if configured) | Maintenance | Flush pending writes |
| `POST` | `/api/v2/maintenance/index-rebuilds` | Bearer (if configured) | Maintenance | Rebuild indexes |
| `GET` | `/api/v2/snapshots` | Bearer (if configured) | Maintenance | List snapshots |
| `POST` | `/api/v2/snapshots/{name}` | Bearer (if configured) | Maintenance | Create snapshot (201) |
| `GET` | `/api/v2/threads` | Bearer (if configured) | Threads | List threads (cursor page) |
| `POST` | `/api/v2/threads` | Bearer (if configured) | Threads | Create thread (201) |
| `GET` | `/api/v2/threads/{id}` | Bearer (if configured) | Threads | Get thread |
| `POST` | `/api/v2/threads/{id}/messages` | Bearer (if configured) | Threads | Send message to thread |
| `DELETE` | `/api/v2/threads/{id}` | Bearer (if configured) | Threads | Delete thread |
| `GET` | `/api/v2/skills` ⚠️ experimental | Bearer (if configured) | Skills | List skill heads (cursor page) |
| `POST` | `/api/v2/skills` | Bearer (if configured) | Skills | Create skill (idempotent by content hash) |
| `PUT` | `/api/v2/skills/{skill_id}` | Bearer (if configured) | Skills | Update skill (optimistic lock) |
| `PATCH` | `/api/v2/skills/{skill_id}` | Bearer (if configured) | Skills | Patch skill fields |
| `DELETE` | `/api/v2/skills/{skill_id}` | Bearer (if configured) | Skills | Delete skill and all versions |
| `GET` | `/dashboard` | None (public on loopback) | Stable | Web console entry point |
| `GET` | `/dashboard/{path}` | None (public on loopback) | Stable | Web console static assets |
| `POST` | `/api/v2/mcp/proxy` | Bearer (if configured) | MCP | MCP-over-HTTP proxy to the writer (MCP-35) — see § MCP proxy |
| `POST` | `/api/v2/conversations` ⚠️ experimental | Bearer (if configured) | Experimental | Conversation turn ingestion |

## Error responses

Engine and handler errors are RFC 9457 Problem Details, served as
`application/problem+json`:

```json
{
  "type": "about:blank",
  "title": "Not Found",
  "status": 404,
  "detail": "record not found: note-1",
  "code": "VANTADB_NOT_FOUND"
}
```

- `type` is `about:blank` (no problem-type catalogue yet), so `title` is the HTTP
  status phrase and the status carries the semantics (RFC 9457 §4.2.1).
- `status` mirrors the HTTP status code of the response.
- `detail` is the human-readable explanation; never parse it.
- `code` is an extension member carrying the stable machine-readable code
  (`VANTADB_*` — full table in [`ERROR_HANDLING.md`](ERROR_HANDLING.md)).
  **Match on `code`**, never on `detail`.
- `instance` is omitted while there is no per-occurrence URI to point at.
- The query/IQL path used to carry its message under `data`; it now uses `detail`
  like every other problem.
- `5xx` problems are sanitized: the internal error chain stays in the server logs
  and clients receive a generic `detail` plus `code`.
- **Legacy envelope:** the auth, rate-limit and circuit-breaker middleware still
  returns `{ "success": false, "error": "<message>" }` (plus an optional `"hint"`)
  as `application/json` on `400`/`401`/`403`/`413`/`429`/`503` (the 400/413 come
  from the namespace-scoping body gate); its migration to problem details is
  tracked separately.

> **Breaking change (FIND-165):** the error body no longer carries
> `success`/`error`/`data`. Clients that parsed those members must switch to
> `detail`/`code`.

| Status | Meaning |
|--------|---------|
| `400` | Invalid request (parse error, malformed query/body) |
| `401` | Missing or invalid Bearer token |
| `403` | Authenticated but insufficient RBAC permissions |
| `404` | Referenced resource (node, record, namespace, thread) not found |
| `409` | Conflict (e.g. stale `expected_version` on a skill update) |
| `422` | Validation error (e.g. empty vector or invalid field value) |
| `429` | Rate limit exceeded (`Retry-After` header included) |
| `500` | Internal server error |
| `503` | Query pool closed/exhausted, or circuit breaker open |

## CORS

CORS is **off by default**: the server sends no CORS headers unless origins are explicitly
configured. To allow specific origins to call the HTTP API from a browser, set:

- Env var: `VANTADB_ALLOWED_ORIGINS=https://app.example.com,https://admin.example.com`
- Config API: `Config::with_allowed_origins(vec![...])`

When configured, the server mounts a `tower_http::cors::CorsLayer` as the outermost layer
(so CORS preflight `OPTIONS` are answered before authentication), echoing
`Access-Control-Allow-Origin` for the configured origins only — never `AllowOrigin::any()`.

Decision history: recorded 2026-08-05 (TECH-06); feature implemented 2026-08-06
(AUDREP-14) via `VANTADB_ALLOWED_ORIGINS`.
