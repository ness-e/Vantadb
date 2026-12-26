---
title: VantaDB IQL Reference
kind: reference
status: active
description: The parser implements IQL version 5 (AS OF valid-time clause, LIMIT/OFFSET pagination, COUNT/SUM/GROUP BY aggregation, and the memory-record view filters valid_window/min_confidence/quarantine/supersession). The version is exposed as IQL_VERSION
tags: [vantadb, api, iql]
---

# VantaDB IQL Reference

> IQL (Interactive Query Language) is VantaDB's query language for CRUD operations, graph traversal, vector search, and hybrid queries. It is parsed by the Nom-based parser in `src/parser/` (grammar in `src/parser/grammar.rs`, lexer in `src/parser/lexer.rs`, re-exported with `IQL_VERSION` and unit tests in `src/parser/mod.rs`).

## Language Version

The parser implements **IQL version 5**. The version is exposed as `IQL_VERSION`
(`vantadb::IQL_VERSION`, re-exported at the crate root); version-gated syntax
documents its minimum version and can be feature-detected from Rust with
`vantadb::parser::iql_supports(min_version)` — a clause is guaranteed to parse
when `iql_supports(<clause minimum>)` is true at the reported version.

| Version | Grammar |
|---------|---------|
| 1 | `FROM`/`MATCH`/`SELECT` (+ `JOIN`, subqueries) · DML (`INSERT`, `UPDATE`, `DELETE`, `RELATE`, `INSERT MESSAGE`) · `PROFILE` (minimum: `IQL_VERSION_MIN_PROFILE`) · operators `=`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `~` |
| 2 | Adds the optional `AS OF <unix-ms>` valid-time clause on top-level `FROM`/`MATCH`/`SELECT` (minimum: `IQL_VERSION_MIN_AS_OF`). Version 1 statements keep parsing unchanged |
| 3 | Adds the optional `LIMIT <n>` / `OFFSET <m>` pagination clauses on top-level `FROM`/`MATCH`/`SELECT` (minimum: `IQL_VERSION_MIN_PAGINATION`). Versions 1–2 statements keep parsing unchanged |
| 4 | Adds aggregation in `SELECT`: `COUNT(*)` / `COUNT(field)` / `SUM(field)` projection functions plus the optional `GROUP BY <field>` clause (minimum: `IQL_VERSION_MIN_AGGREGATION`). Versions 1–3 statements keep parsing unchanged |
| 5 | Adds the memory-record view filters `VALID FROM <a> TO <b>`, `MIN CONFIDENCE <c>`, `KEEP\|HIDE QUARANTINED` and `KEEP\|HIDE SUPERSEDED` on top-level `FROM`/`MATCH`/`SELECT` (minimum: `IQL_VERSION_MIN_MEMORY_FILTERS`). Versions 1–4 statements keep parsing unchanged |

A clause documented in this file is guaranteed to parse at the reported version.
Wire consumers (MCP `query_iql`, HTTP `/api/v2/query`, bindings `query()`)
feature-detect by statement shape: `AS OF`, `LIMIT`/`OFFSET`, aggregation and the
memory filters are opt-in, so a version-5 parser still accepts every
version-1..4 statement — new syntax fails loudly with a parse error on older
parsers instead of being silently ignored. Exception: `GROUP` joined the reserved
keywords in version 4 and `VALID`/`CONFIDENCE`/`KEEP`/`HIDE` in version 5, so an
uppercase `GROUP`/`VALID`/`CONFIDENCE`/`KEEP`/`HIDE` can no longer be used as an
alias or field name (lowercase is unaffected) — see
[Aggregations](#aggregations-count--sum--avg--min--max--group-by--having) and
[Memory-Record View Filters](#memory-record-view-filters-sdk-parity).

## Statements

IQL supports seven statement types:

| Statement | Description |
|-----------|-------------|
| `FROM` / `MATCH` | Query nodes with optional traversal, filters, ranking |
| `SELECT` | Query with projections, `JOIN`s and scalar subqueries |
| `INSERT NODE#` | Create a new node |
| `UPDATE NODE#` | Modify existing node fields or vector |
| `DELETE NODE#` | Remove a node by ID |
| `RELATE NODE#` | Create a directed edge between two nodes |
| `INSERT MESSAGE` | Insert a message into a conversation thread |

**One read grammar, three spellings.** `FROM <entity>` and `MATCH <entity>` are
interchangeable, and `SELECT` is the same read surface with projections, `JOIN`
and subqueries. All three default the result alias to `target` and share the
same condition grammar.

## Lexical Rules

- **Keywords are case-sensitive UPPERCASE** (`FROM`, `WHERE`, `SIGUE`, …):
  lowercase spelling is a parse error, not an accepted alias. Lowercase
  grammar literals are the exceptions: `min`, `rrf_k`, `candidate_k`, and the
  `PROFILE` modes (`keyword` / `vector` / `hybrid`).
- **Only double quotes delimit strings** (`"hello"`; escapes `\"`, `\\`, `\n`,
  `\r`, `\t`). Single-quoted strings (`'hello'`) are **not supported** and fail
  with a parse error — use double quotes. (`RELATE` labels use the structural
  `--"<label>"-->` form.)
- **Numeric literals:** unquoted integers parse as `Int` (exact across the
  whole `i64` range — no precision loss above 2^53); decimal/exponent literals
  parse as `Float`; integer literals beyond `i64` fall back to `Float`
  (precision may be lost). Comparisons are **type-strict**: an `Int` literal
  matches only an `Int` field and a `Float` literal only a `Float` field —
  mixed comparisons (e.g. `x = 28` against a stored `Float(28.0)`, including
  numeric data written by pre-v1 IQL) evaluate to `false` without error, no
  coercion is applied. Write the literal in the stored type: `28` for `Int`,
  `28.0` for `Float`.

---

## Query (`FROM` / `MATCH`)

### Strict Statement Parsing (FIND-518)

An IQL statement does not allow trailing garbage: if any tokens remain after the statement,
parsing fails with an explicit **parse error** instead of silently discarding them. A single
trailing `;` is tolerated (emitted by the REPL and CLI). A malformed `WHERE` clause is also
rejected with an error — it never degrades to an unfiltered scan.

This contract is enforced consistently across HTTP, MCP, and CLI: queries that previously
executed partially now fail explicitly with a parse error (`malformed WHERE clause` or
`unexpected trailing input after the statement`).

### Syntax

```
FROM <entity> [SIGUE <min>..<max> "<label>" [TYPE <type>] [AS <alias>]] [<alias>] [AS OF <unix-ms>]
  WHERE <condition> AND <condition> ...
  FETCH <field1>, <field2> ...
  RANK BY <field> [DESC]
  WITH TEMPERATURE <float>
  ROLE "<role>"
  PROFILE keyword|vector|hybrid [rrf_k <n>] [candidate_k <n>]
  [VALID FROM <a> TO <b>] [MIN CONFIDENCE <c>]
  [KEEP|HIDE QUARANTINED] [KEEP|HIDE SUPERSEDED]
  LIMIT <n> [OFFSET <m>]
  AS OF <unix-ms>
```

### Components

| Clause | Description |
|--------|-------------|
| `FROM <entity>` / `MATCH <entity>` | Entity type to search. `FROM` and `MATCH` are interchangeable. |
| `SIGUE <min>..<max> "<label>"` | Graph traversal: follow edges with the given label, between `min` and `max` hops. Strict: `min > max` is a parse error (FIND-525), and a `SIGUE` clause that fails to parse is a loud error — never a silent "no traversal" downgrade. |
| `TYPE <type>` | Optional target type filter for traversal. |
| `AS <alias>` | Alias for traversed nodes. |
| `<alias>` | Target alias for result nodes (defaults to `"target"`). |
| `AS OF <unix-ms>` | Valid-time point (SCH-03, ADR-0046 §D3, minimum `IQL_VERSION_MIN_AS_OF` = 2): keep only records valid at that instant (`valid_at_ms <= T < invalid_at_ms`). Accepted after the table spec, before pagination, and at the end of the statement; repeating the clause is a parse error (`AS OF specified more than once`). Graph nodes without validity metadata are never excluded by it. |
| `WHERE <cond> AND <cond>...` | Filter conditions (see [Conditions](#conditions)). |
| `FETCH <field1>, <field2>` | Projection: return these fields. The **system metadata** the engine filters on (`__vanta_valid_at_ms`, `__vanta_invalid_at_ms`, `__vanta_created_at_ms`, `__vanta_namespace`, `__vanta_quarantined_at_ms`, `__vanta_superseded_by`, `type`, `_owner_role`) is kept: it is what `AS OF`, the memory-record view filters, the confidence filter and `ROLE` read, so dropping it would silently disable those filters. |
| `RANK BY <field> [DESC]` | Sort results by a field (applied before `LIMIT`/`OFFSET`). |
| `WITH TEMPERATURE <float>` | Query temperature (`0.0` = deterministic/exhaustive). **Currently a no-op**: the resource governor only caps `Traverse.max_depth` when the value is above `0.8` (`src/governor.rs`), and `Traverse` has no physical operator (`src/planner.rs`). Even with `SIGUE`, the compiled plan does not consume the cap — the clause is parsed and kept on the plan for forward compatibility, and for any `temperature > 0.0` the engine logs a debug diagnostic (`op = "iql_temperature"`, `src/executor.rs`, FIND-569). |
| `ROLE "<role>"` | RBAC owner role filter. The record must carry an `_owner_role` field equal to the role. A record **without** that field is **pruned**: the filter is **fail-closed**, so it never widens the visible set. A database whose records were never tagged with a role therefore returns **no rows** for any `ROLE` clause except `"admin"` — this is the intended behaviour, not an error. When the clause prunes **every** scanned record, the engine emits a diagnostic naming the missing `_owner_role` field; tag the records (it is part of the record's `metadata`) or drop the clause. The field survives `FETCH` projection. |
| `PROFILE keyword\|vector\|hybrid [rrf_k <n>] [candidate_k <n>]` | Search profile (MEM-01). `rrf_k` feeds RRF fusion when both arms run (default `RRF_K` = 60). `candidate_k` is the ANN candidate window of the vector arm (FIND-527): it is what the index is asked for, so a larger value trades latency for recall. When omitted the window is derived from `LIMIT` (×4, clamped to `[16, 4096]`) and defaults to 64 without `LIMIT`. An explicit `candidate_k` is raised to `LIMIT` (a window smaller than the page would starve it) and capped at 4096. It has **no effect** when a relational `WHERE` filter forces the exhaustive scan path (the ANN is not used there). |
| `VALID FROM <a> TO <b>` · `MIN CONFIDENCE <c>` · `KEEP\|HIDE QUARANTINED` · `KEEP\|HIDE SUPERSEDED` | Memory-record view filters (minimum `IQL_VERSION_MIN_MEMORY_FILTERS` = 5, FIND-1133): the IQL spelling of the SDK `valid_window` / `min_confidence` / `include_quarantined` / `exclude_superseded` request fields, with the same predicates. See [Memory-Record View Filters](#memory-record-view-filters-sdk-parity). |
| `LIMIT <n>` | Result cap (minimum `IQL_VERSION_MIN_PAGINATION` = 3): keep at most `n` rows after filters/ranking. `LIMIT 0` returns an empty result. See [Pagination](#pagination-limit--offset). |
| `OFFSET <m>` | Skip the first `m` rows of the result (minimum `IQL_VERSION_MIN_PAGINATION` = 3). Must follow `LIMIT` when both are present — the reversed order (`OFFSET` then `LIMIT`) is a parse error. See [Pagination](#pagination-limit--offset). |

> **`ROLE` is fail-closed.** A record that does not carry `_owner_role` is
> **pruned** for every role except `"admin"`. On a database whose records were
> never tagged, `ROLE "user"` returns **no rows** — the filter is a gate, not
> a filter. Tag the records with `_owner_role` in their `metadata`, or drop the
> clause.

> **`AS OF` is valid time, not transaction time.** It answers "what did the
> record say was true at T" (the valid-time axis). Transaction-time travel is
> per key (`get_version`/`versions`, bounded retention) and is not available as
> a cross-key `AS OF` in this release (v1.0).

---

## Select (`SELECT`)

```
SELECT <field>, ... | <aggregate>, ... | * FROM <entity> [<alias>] [AS OF <unix-ms>]
  [JOIN <entity> <alias> ON <left_field> = <right_field>] ...
  [WHERE <item> AND <item> ...]
  [GROUP BY <field>[, <field>...]] [HAVING <field> <op> <literal> [AND ...]]
  [WITH TEMPERATURE <float>]
  [VALID FROM <a> TO <b>] [MIN CONFIDENCE <c>]
  [KEEP|HIDE QUARANTINED] [KEEP|HIDE SUPERSEDED]
  [LIMIT <n> [OFFSET <m>]]
  [AS OF <unix-ms>]
```

| Clause | Description |
|--------|-------------|
| `SELECT <field>, ...` / `SELECT *` | Projection: named fields, or `*` for all fields (empty projection = no narrowing). Aggregate function calls (`COUNT`/`SUM`) switch the query to aggregation — see [Aggregations](#aggregations-count--sum--avg--min--max--group-by--having). |
| `GROUP BY <field>[, <field>...]` | Group key(s) for aggregation (minimum `IQL_VERSION_MIN_AGGREGATION` = 4; composite keys since FIND-316): one output row per distinct value combination, first-seen order. Requires at least one aggregate in the projection. |
| `HAVING <field> <op> <literal> [AND ...]` | Post-aggregation filter (FIND-316) over aggregate output names or group fields, applied after grouping and before `LIMIT`/`OFFSET`. `AND` only; three-valued NULL logic like `WHERE` (a `null` aggregate output never matches, not even `!=`). Unknown fields are a parse error. |
| `FROM <entity> [<alias>]` | Same scan surface as `FROM`/`MATCH`; alias defaults to `target`. |
| `AS OF <unix-ms>` | Valid-time point (SCH-03): same semantics as in `FROM`/`MATCH`. A subquery containing `AS OF` is a parse error — the clause is top-level only (no silent scoping). |
| `VALID FROM/TO`, `MIN CONFIDENCE`, `KEEP\|HIDE QUARANTINED\|SUPERSEDED` | Memory-record view filters (FIND-1133): same semantics as in `FROM`/`MATCH`; rejected with aggregation and inside subqueries. |
| `JOIN <entity> <alias> ON <left> = <right>` | Chained joins; `ON` fields are alias-qualified (`p.addr_id = a.id`). Field merge on a name collision: the **left** field wins under the bare name, and the losing right-side field stays reachable under the qualified key `<alias>.<field>` (`a.name` — the qualifier is the prefix of the `ON` right field; FIND-657). A genuinely stored dotted key still wins over the synthesized alias. |
| `WHERE` | Mixes regular conditions and scalar subqueries: `<field> <op> (SELECT ...)`. |
| `WITH TEMPERATURE <float>` | Query temperature (`0.0` = deterministic/exhaustive). **Currently a no-op**: the resource governor only caps `Traverse.max_depth` when the value is above `0.8` (`src/governor.rs`), and `Traverse` has no physical operator (`src/planner.rs`). Even with `SIGUE`, the compiled plan does not consume the cap — the clause is parsed and kept on the plan for forward compatibility, and for any `temperature > 0.0` the engine logs a debug diagnostic (`op = "iql_temperature"`, `src/executor.rs`, FIND-569). |
| `LIMIT <n> [OFFSET <m>]` | Pagination: same semantics as in `FROM`/`MATCH` (see [Pagination](#pagination-limit--offset)). |

Example:

```
SELECT name, age FROM Person p
  JOIN Address a ON p.addr_id = a.id
  WHERE a.city == "Caracas"
  LIMIT 20 OFFSET 40
```

---

## Aggregations (`COUNT` / `SUM` / `AVG` / `MIN` / `MAX` / `GROUP BY` / `HAVING`)

> Added in IQL version 4 (WIRE-13). Aggregation is a `SELECT` surface: the
> projection list may contain aggregate function calls, and the optional
> `GROUP BY <field>` clause defines the group key.

```sql
-- One row per category: group key + one field per aggregate.
SELECT COUNT(*), SUM(amount) FROM Invoice GROUP BY category

-- Global aggregate: exactly one row over the whole result set.
SELECT COUNT(email), SUM(amount) FROM Invoice WHERE total > 0
```

Functions (case-sensitive UPPERCASE):

| Function | Result field | Semantics |
|----------|--------------|-----------|
| `COUNT(*)` | `count` | Number of rows in the group. |
| `COUNT(field)` | `count_<field>` | Rows where `field` is present and not `null`. |
| `SUM(field)` | `sum_<field>` | Sum of numeric `field` values. |
| `AVG(field)` | `avg_<field>` | Mean of numeric `field` values, always `Float`; `null` with no numeric contribution. |
| `MIN(field)` | `min_<field>` | Smallest comparable scalar (`string`/`int`/`float`/`bool`); `null` when none. |
| `MAX(field)` | `max_<field>` | Largest comparable scalar; `null` when none. |

Semantics:

- **Output rows** are synthetic result rows (node `id = 340282366920938463463374607431768211455`,
  i.e. `u128::MAX` — reserved for synthetic rows; the `INSERT` and `insert_node` write paths reject
  it, FIND-570): the group key (when `GROUP BY` is present) plus one field per aggregate, using the
  result names above. A consumer must not re-insert such a row as a real node.
- **Group order** is first-seen order (the order rows arrive from the scan),
  the same contract as the `dedup` operator.
- **`GROUP BY <field>[, <field>...]`** accepts one or more fields (composite
  key, FIND-316). Rows missing a field and rows with an explicit `null` group
  together per position (SQL NULL grouping). Field names are matched exactly
  as stored — no alias-qualified resolution (`GROUP BY a.city` groups by the
  literal field name, matching plain-field projections and `WHERE`). No group
  field may collide with an aggregate output name or repeat within the key
  list (`GROUP BY count` + `COUNT(*)` is a parse error — the output row would
  otherwise overwrite the key). Float keys canonicalize `-0.0` to `0.0`, and a
  `NaN` key component groups with `null`.
- **`HAVING`** filters output groups after aggregation (before pagination):
  each condition compares an aggregate output name (`count`, `sum_amount`, …)
  or a group field against a literal; conditions combine with `AND`. A `null`
  aggregate output makes every comparison UNKNOWN, so the group is excluded
  for every operator, `!=` included. Without `GROUP BY`, `HAVING` filters the
  single global row (result: 0 or 1 rows).
- **`LIMIT`/`OFFSET` with aggregation paginate the output groups** in
  first-seen order (FIND-316) — they never cap the aggregated input.
- **Without `GROUP BY`** the result is exactly one row — even over an empty
  input: `COUNT` is `0` and `SUM`/`AVG`/`MIN`/`MAX` are `null` (SQL semantics).
  With `GROUP BY` over an empty input there are zero rows.
- **`SUM` types:** all-`Int` contributions sum to `Int` (saturating); a mixed
  `Int`/`Float` group promotes to `Float`; a group with no numeric contribution
  is `null`. Non-numeric values (`string`/`bool`/`null`/missing) are ignored —
  no coercion, consistent with the type-strict comparison rules above.
- **`AVG` types:** mean of numeric contributions only, always `Float`, `null`
  when there are none (never a division by zero).
- **`MIN`/`MAX` types:** comparable scalars only (`string`/`int`/`float`/`bool`;
  `int`↔`float` compare in the real domain). The first comparable kind seen in
  a group wins; values of other kinds (and `null`/missing/lists and non-finite
  floats `NaN`/`±inf`) are ignored in any arrival order. A group with no
  comparable contribution is `null`.
- **`WHERE` applies before aggregation** (`... WHERE total > 0 GROUP BY c`).
- **`ROLE`** does not exist on the `SELECT` surface, so RBAC pruning cannot
  interact with aggregate rows.

Restrictions (loud parse errors, never silent drops):

- Mixing plain fields and aggregates in the same `SELECT` list (group keys come
  from `GROUP BY` and are always included in each output row).
- `GROUP BY` or `HAVING` without at least one aggregate function; `HAVING` on
  a field that is neither an aggregate output name nor a group field;
  `GROUP BY` with a repeated field or one colliding with an output name.
- `AS OF` with aggregation (the valid-time filter runs after plan execution and
  would be a silent no-op over synthetic rows; valid-time-aware
  pre-aggregation remains deferred, FIND-316d).
- Memory-record view filters with aggregation (`... HIDE QUARANTINED`): same
  reason, they run post-plan over synthetic rows (FIND-1133).
- `GROUP BY` on the `FROM`/`MATCH` surface — aggregation is a `SELECT` surface.
- **No expressions or `DISTINCT` inside aggregate arguments:** every aggregate function (`COUNT`, `SUM`, `AVG`, `MIN`, `MAX`) accepts only a single field identifier — plus `*` for `COUNT` — in `src/parser/grammar.rs`. Expressions such as `SUM(price * qty)` or `AVG(a + b)` and forms like `COUNT(DISTINCT field)` are parse errors.
- Any clause placed after the aggregation surface (`... GROUP BY c WHERE ...`,
  `... GROUP BY c ORDER BY ...`) — a non-empty remainder is a parse error, the
  same strictness as pagination (WIRE-12); a trailing statement terminator
  (`;`) is tolerated.

---

## Pagination (`LIMIT` / `OFFSET`)

> Added in IQL version 3 (WIRE-12). Both clauses are optional; canonical order is
> `LIMIT <n>` then `OFFSET <m>` (SQL order). The reversed order or a duplicated
> pagination keyword is a parse error — never a silent drop.

```
FROM person WHERE age > 18 RANK BY age LIMIT 10 OFFSET 20
SELECT * FROM kb LIMIT 5
FROM person OFFSET 100
```

Semantics:

- `LIMIT <n>` caps the result at `n` rows **after** filters, traversal,
  ranking and — for hybrid searches — RRF fusion; `LIMIT 0` is a valid empty
  window. `OFFSET <m>` skips the first `m` rows of that result; combined they
  mean "skip `m`, take `n`".
- `OFFSET` without `LIMIT` skips and returns the rest; `OFFSET 0` is a no-op.
- Both are strict: `LIMIT`/`OFFSET` without a numeric count is a parse error
  (same rule as `AS OF`).
- **Vector searches:** the cap applies to the stream produced by the search
  operators. The vector candidate window of the IQL execution path is
  derived from `LIMIT` — `4 × LIMIT` clamped to `[16, 4096]`, or 64 when
  the plan carries no `LIMIT` (FIND-313) — unless `PROFILE candidate_k`
  fixes it (raised to `LIMIT`, capped at 4096; see [Components](#components)).
  The oversampling keeps post-filters (entity scope, tombstones, relational
  predicates, additional `~` conditions) from starving the page; `LIMIT` still
  caps the final stream.
- **Interaction with `AS OF` and `ROLE`:** the valid-time filter and RBAC role
  pruning run after plan execution, so a `LIMIT` page can shrink below `n` when
  those filters drop rows — the short page is the end of the walk (same
  convention as the temporal page-completeness guarantee below).

---

## Conditions

Conditions appear inside `WHERE` clauses, separated by `AND`.

### Relational Comparisons

| Operator | Meaning |
|----------|---------|
| `=` | Equals |
| `==` | Equals (alias of `=`) |
| `!=` | Not equals |
| `>` | Greater than |
| `>=` | Greater than or equal |
| `<` | Less than |
| `<=` | Less than or equal |

**Syntax:** `field <op> <value>`

Values are strings, integers, floats, `true`, `false`, or `null` (see
[Lexical Rules](#lexical-rules)).

**Missing field and `null` (FIND-568).** The engine follows SQL
three-valued logic: if the field is absent **or** holds `null`, the comparison
is UNKNOWN and the row is discarded for **every** operator — `=` and `!=`
included. `WHERE x = null` therefore matches nothing (it is never a null
test), and `WHERE x != "v"` silently drops every document without `x`. Type
mismatches (`Int` field vs `String` literal) are also a non-match: the engine
never coerces, with the sole exception of `Int`↔`Float`, compared exactly in
the real domain. This is the same "missing ≡ null" policy already documented
for `GROUP BY` and `SUM`; there is no `IS NULL` / `IS NOT NULL` operator in
this version.

### `~` — Vector Similarity vs Lexical Match (FIND-520)

The `~` operator has **two different semantics** depending on the `min`
clause — they are not interchangeable:

```
<field> ~ "<text_query>", min = <score>   -- vector similarity (HNSW ANN)
<field> ~ "<text_query>"                  -- lexical text match (no embedding)
```

**With `min = <score>`** the condition is an embedding-based vector search:
the query text is embedded and compared by **cosine similarity** against the
field's stored vectors, and `min` is the floor. `min` must be a finite float
in `[0, 1]` — non-finite (`nan`, `inf`, `1e400`) or out-of-range literals are a
**parse error** (FIND-522), never a silent zero-hit query.

The floor means the same thing on every branch: the ANN search (first `~`) and
the brute-force refine operators (later `~` predicates, or **every** `~` when a
relational filter is present) all compare against cosine similarity. The
index's configured distance metric (cosine by default, or Euclidean) only
selects and ranks the ANN candidates; with a non-cosine metric the candidates
are re-scored with cosine before `min` is applied, so a threshold tuned on one
branch keeps its meaning on the others (FIND-1131). A candidate whose stored
vector cannot be compared (no vector, dimension mismatch) never satisfies
`min`.

The embedded query vector is validated before it reaches the index
(FIND-1132): every component must be finite and, once the index holds vectors,
the vector must have the index's dimension. A query that violates either fails
with a typed error (`InvalidInput` for non-finite components,
`DimensionMismatch` carrying expected and received length) instead of the
silent zero-hit result the ANN used to produce. A **zero-norm** vector is not a
validation error: it is finite and dimension-compatible, cosine is simply
undefined for it, so the index warns and returns no rows (AUDREP-55).

**Without `min`** the condition is a **lexical** match (`PhysicalTextFilter`,
`text_contains_query`): no embedding is computed and the field's stored
vector is irrelevant. The predicate is an **AND of every term AND every
phrase** in the query (FIND-564): phrase tokens must all be present, and each
quoted phrase must also match with exact adjacency. Matching is
whitespace-tokenized and case-insensitive; an empty query matches
everything.

**Several `~` conditions compose with AND semantics** (FIND-563). For the
vector form the **first** `~` predicate drives the ANN search (scoped to the
queried entity, candidate window per [Pagination](#pagination-limit--offset))
and every later `~` predicate wraps the stream in a `PhysicalVectorRefine`
operator — brute-force cosine rescoring over the flowing rows, so the result
is the intersection of all `~` conditions with recall bounded by a single
candidate window. (When a relational `WHERE` filter is present, **every** `~`
predicate becomes a `PhysicalVectorRefine` over the filtered scan — same AND
semantics; that path uses no ANN candidate window, FIND-521/FIND-527.) A
**failed** embedding is a query error, not 0
hits (FIND-413); only a build compiled without any embedding feature passes
`~` rows through unfiltered, with a loud one-shot notice. `PROFILE keyword`
drops the vector arm entirely and `PROFILE vector` drops the lexical arm; when
either profile actually discards one or more `WHERE` clauses from the dropped
arm, the planner emits a runtime `WARN` diagnostic (`op = "iql_profile"`).

---

## Contract Differences vs the SDK Search API

`db.query()` (this language) and `db.list()` / `db.search()` (the SDK search
surface) read the same store, but they do **not** apply the same filters. This
is a contract difference, not a bug in either path — and it is **silent**, so
read it before mixing the two in one application (FIND-565).

| SDK search filter | IQL equivalent | Effect of the difference |
|---|---|---|
| `as_of_ms` | `AS OF <unix-ms>` | Equivalent when `valid_at_ms` is set. Caveat: with no `valid_at_ms` the SDK treats the record as valid from epoch, while IQL falls back to `__vanta_created_at_ms` — an `AS OF` earlier than the creation time discards the row. |
| `valid_window` (range) | `VALID FROM <a> TO <b>` (v5) | Equivalent: both are interval **overlap**. Two `AS OF` probes are **not** equivalent (a record whose validity falls strictly between the probes is missed by both) — use the window clause. |
| `confidence_threshold` (config) | none | The configurable abstention bar is **not** applied by IQL. The only confidence rule is the fixed `0.4` interception of `SemanticSummary` records, applied identically on every read spelling (`SELECT` and `FROM`/`MATCH`) — an intercepted record is dropped with a warning. |
| `min_confidence` | `MIN CONFIDENCE <c>` (v5) | Equivalent per-request floor. It does not replace the fixed `0.4` `SemanticSummary` interception above, which still applies on both spellings. |
| `include_quarantined` (default `false` → exclude) | `KEEP`/`HIDE QUARANTINED` (v5) | Equivalent **when written**: `HIDE` reproduces the SDK default, `KEEP` the opt-in. With no clause IQL applies no filter (the SDK always applies its default), so a quarantined record is returned. |
| `exclude_superseded` (default `false` → keep) | `KEEP`/`HIDE SUPERSEDED` (v5) | Same shape: `HIDE` reproduces the SDK opt-in (drops superseded and ended windows), `KEEP` the SDK default; with no clause IQL applies no filter. |
| `group_by` (max N per metadata value) | `GROUP BY <field>` (aggregation only) | Same word, different operation: IQL groups rows into aggregate output, it does not cap hits per group. |
| `range` (score band) | none (floor only via `~ …, min = <score>`) | No **max**-score bound on the IQL surface; the `min` clause covers the floor. |
| cursor (resumable page) | `LIMIT` / `OFFSET` only | IQL paging is positional; a write between pages shifts it. |
| `mmr` | none | No diversity re-ranking on the IQL surface. |

Practical consequence: with no filter clause, `SELECT * FROM <namespace>` returns
rows that the memory search surface would hide by default (quarantined,
superseded/ended, beyond the configured confidence bar) and ignores the
configured abstention threshold; the only confidence rule it applies is the
fixed `0.4` `SemanticSummary` interception shared with `FROM`/`MATCH`. Write the
filters explicitly (`HIDE QUARANTINED`, `HIDE SUPERSEDED`, `MIN CONFIDENCE <c>`,
`VALID FROM … TO …`) to reproduce the SDK view. Do not treat an IQL scan as a
memory recall — if you need the SDK's full contract (ranking, cursor, MMR,
group-by), use `db.list()` / `db.search()`.

---

## Data Manipulation

### INSERT

```
INSERT NODE#<id> TYPE <type> { <field>: <value>, ... } [VECTOR [x, y, z, ...]]
```

Creates a new node with the given type, fields, and optional embedding vector.

The `VECTOR` payload (explicit or auto-embedded) is validated before the write
(FIND-1132): every component must be finite and, once the index holds vectors,
the vector must have the index's dimension — the first indexed vector
establishes it. A rejected vector writes nothing (`InvalidInput` /
`DimensionMismatch`).

**Auto-embedding.** Without `VECTOR`, a non-empty `text` field is embedded with
the provider selected by `VANTADB_EMBEDDING_PROVIDER` (requires the
`remote-inference` feature). The insert **never fails** because of a provider
*error*: it degrades. A provider that *returns* an invalid vector (non-finite
components or the wrong dimension) is the other case: the vector is rejected as
described above, because persisting it would corrupt the index. A degraded node
is stored *without* a vector and carries the relational field
`__vanta_embed_status`:

| Value | Meaning |
|-------|---------|
| `failed` | the provider returned an error (unreachable, missing key, strict mode) |
| `synthetic` | the provider has no real model session, so the synthetic vector was dropped instead of polluting the index with false neighbours |
| `unavailable` | the build has no `remote-inference` feature: there is no provider at all |

The field is **absent** when auto-embedding did not run (explicit `VECTOR`, no
`text`, empty `text`, or a build where the provider was never consulted for a
blank field) or when it succeeded. Any surface that returns **raw relational
fields** shows it: `vanta-cli query … --json` prints all of them:

```json
{"id":"1","fields":{"__vanta_embed_status":"failed","text":"hola mundo","type":"Note"}}
```

The key and its three values are `FIELD_EMBED_STATUS` / `EMBED_STATUS_FAILED` /
`EMBED_STATUS_SYNTHETIC` / `EMBED_STATUS_UNAVAILABLE` in
`src/sdk/serialization/mod.rs`; the write paths that set them are
`auto_embed_insert` and `auto_embed_message` in `src/executor.rs`. The provider's
error text goes to the log (`tracing::warn!`), not to the record.

Two limits, by design: the key is `__vanta_`-prefixed, so it is **not** accepted
as a filter key by the SDK search/page filters (`src/sdk/search/page.rs`) —
enumerate degraded nodes by reading the field (full scan) rather than filtering;
and it is listed in `RESERVED_FIELDS`, so the SDK memory API keeps it out of
`MemoryRecord.metadata`.

`INSERT MESSAGE` follows the same rule for the message node it creates — same
values, same policy, no divergence: a synthetic vector is dropped there too
(FIND-710), because one event must not get two answers depending on the syntax.

Every write result also reports the outcome mechanically: `ExecutionResult::Write`
(and the SDK's `QueryResult::Write`, the CLI's `query --json`, the MCP write
tools) carries `degraded: bool` — `true` exactly when a mark was written,
`false` when a vector was produced (FIND-712).

### UPDATE

```
UPDATE NODE#<id> SET <field> = <value>, ...
UPDATE NODE#<id> SET VECTOR [x, y, z, ...]
```

Updates fields or the embedding vector of an existing node.

`SET VECTOR` follows the same validation as `INSERT` (FIND-1132): finite
components and the index's dimension, checked before the node is rewritten.

Applying an explicit vector **clears** `__vanta_embed_status` (FIND-711): the
node now has a real vector, so a stale `failed`/`synthetic` mark would make the
record lie about its own data.

### DELETE

```
DELETE NODE#<id>
```

Removes a node by its numeric ID.

---

## Graph Operations

### RELATE

```
RELATE NODE#<src> --"<label>"--> NODE#<dst> [WEIGHT <n>]
```

Creates a directed edge from source to target with the given label and optional weight.

### INSERT MESSAGE

```
INSERT MESSAGE <SYSTEM|USER|ASSISTANT> "<content>" TO THREAD#<id>
```

Inserts a message into a conversation thread. Roles: `SYSTEM`, `USER`, `ASSISTANT`.
The message node is auto-embedded; if that fails it is stored without a vector and
marked with `__vanta_embed_status`, and a synthetic (non-semantic) vector is also
dropped and marked `synthetic` — the same policy as `INSERT` (FIND-710). See
§INSERT for the values.

---

## Examples

### Basic query

```
FROM person WHERE name = "Alice"
```

### Query with graph traversal

```
FROM person SIGUE 1..3 "knows" TYPE place AS places p
  WHERE p.age > "25" AND p.bio ~ "engineer", min = 0.7
  FETCH name, bio
  RANK BY name
```

### Insert a node

```
INSERT NODE#42 TYPE person { name: "Bob", age: "30" } VECTOR [0.1, 0.2, 0.3]
```

### Update fields

```
UPDATE NODE#42 SET name = "Robert"
```

### Delete a node

```
DELETE NODE#42
```

### Relate two nodes

```
RELATE NODE#42 --"knows"--> NODE#7 WEIGHT 0.95
```

---

## Hybrid Search

IQL supports hybrid search combining BM25 lexical search with HNSW vector search. The `POST /api/v2/query` endpoint accepts IQL strings directly:

```bash
curl -X POST http://127.0.0.1:8080/api/v2/query \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer <api-key>" \
  -d '{"query": "FROM memory WHERE text ~ \"neural network\", min = 0.75 FETCH text, score RANK BY score DESC"}'
```

Route selection (text-only, vector-only, hybrid) is automatic based on the request payload (see [`HTTP_API.md`](HTTP_API.md)).

## Valid-Time Queries (`AS OF`)

> Added in IQL version 2 (SCH-03, ADR-0046 §D3). The equivalent request param is
> `as_of_ms` on `search`/`list`; the valid-time **window** has its own spelling
> since IQL version 5 (`VALID FROM <a> TO <b>`, see
> [Memory-Record View Filters](#memory-record-view-filters-sdk-parity)) —
> never two `AS OF` probes.

```sql
-- What did the record say was true at a given instant?
FROM mmd_s1_history AS OF 1788134400000 WHERE text ~ "deploy plan"

-- SELECT spelling; the clause may also close the statement
SELECT * FROM kb WHERE ts > 0 AS OF 1788134400000
```

Semantics (ADR-0046 §D3): the validity interval is **closed-open**
`[valid_at_ms, invalid_at_ms)` — the start instant matches, the end instant
does not; `invalid_at_ms = None` means open-ended. Records without validity
metadata (plain graph nodes) are never excluded by `AS OF`.

**Page-completeness guarantee with temporal filters:** a page that returns
fewer records than `limit`/`top_k` is the last page — clients stop when
`next_cursor` is absent. Temporal filters drop records during assembly, so a
short page may surface sooner than the raw data end; that short page is the
end of the walk for that filter (search grows its fetch window to fill
`top_k`; `list` returns the short page as final).

## Memory-Record View Filters (SDK parity)

> Added in IQL version 5 (FIND-1133). The four filters of the SDK search/list
> request (`valid_window`, `min_confidence`, `include_quarantined`,
> `exclude_superseded`) have an IQL spelling mapped to the **same predicates**
> (`src/sdk/search/page.rs` for search, `src/sdk/api/namespaces.rs` for list).
> An absent clause is no filter: a statement without them behaves exactly as
> before.

```sql
FROM ns VALID FROM 1788000000000 TO 1788200000000  -- valid_window (overlap)
FROM ns MIN CONFIDENCE 0.6                         -- min_confidence
FROM ns HIDE QUARANTINED                           -- include_quarantined = false
FROM ns KEEP QUARANTINED                           -- include_quarantined = true
FROM ns HIDE SUPERSEDED                            -- exclude_superseded = true
FROM ns KEEP SUPERSEDED                            -- exclude_superseded = false
```

The sub-clauses are optional, single-use, and live in the tail of the statement
(after `WHERE`/`GROUP BY`/`HAVING`/`PROFILE` and the late `AS OF`, before
`LIMIT`/`OFFSET`), on `FROM`/`MATCH` and `SELECT` alike.

| IQL | SDK request field | Semantics (identical to the SDK) |
|-----|-------------------|----------------------------------|
| `VALID FROM <a> TO <b>` | `valid_window: { from_ms, to_ms }` | Interval **overlap**: keep records whose `[valid_at_ms, invalid_at_ms)` intersects `[a, b)`. `a < b` is required (parse error otherwise). |
| `MIN CONFIDENCE <c>` | `min_confidence` | Keep records whose stored `confidence >= c`; `c` must be finite in `[0, 1]`. It does **not** replace the fixed `0.4` `SemanticSummary` interception, which runs first. |
| `HIDE QUARANTINED` / `KEEP QUARANTINED` | `include_quarantined: false` / `true` | The SDK field is a double negative: its **default `false` means exclude**, so `HIDE` is the SDK default and `KEEP` is the opt-in. |
| `HIDE SUPERSEDED` / `KEEP SUPERSEDED` | `exclude_superseded: true` / `false` | `HIDE` drops superseded records **and** records whose validity window ended (`invalid_at_ms <= now`). The SDK default is `false` = `KEEP`. |

Rules:

- **`VALID FROM a TO b` is not two `AS OF` probes.** A record valid on
  `[1200, 1300)` is missed by `AS OF 1100` and `AS OF 1400`, but matched by
  `VALID FROM 1100 TO 1400`.
- **The fixed `0.4` interception is separate.** `SemanticSummary` records below
  `0.4` confidence are dropped with a warning on every read spelling, before
  these filters: `MIN CONFIDENCE 0.05` cannot bring one back. The configured
  abstention bar (`confidence_threshold`) is not applied by IQL.
- **Malformed is loud.** A missing value, an inverted window, a confidence
  outside `[0, 1]`, a repeated sub-clause or one after `LIMIT`/`OFFSET` is a
  parse error — never a silently dropped filter.
- **Rejected with aggregation** (`SELECT COUNT(*) ... HIDE QUARANTINED`) **and
  inside subqueries**: the filters run after the plan, over synthetic aggregate
  rows (silent no-op) or without a memory view (sub-plans), so the combination
  fails loudly instead.
- **Non-memory nodes pass.** A node that is not a memory record (a plain graph
  node) has no quarantine/supersession/validity state, so these filters never
  exclude it — the same rule `AS OF` documents.

## AST JSON

The core AST types (`Statement`, `Query`, `SelectStatement`, …) derive
`serde::Serialize` and expose serde's default representation — externally
tagged enums with `snake_case` fields, the same convention as the SDK
`QueryResult`:

- enums carry a variant tag: `{"Query": {...}}`, `{"Insert": {...}}`,
  `{"Select": {...}}`, …;
- tuple variants become arrays: `Condition::Relational(field, op, value)` →
  `{"Relational": ["edad", "Eq", {"Int": 28}]}`;
- **ids serialize as decimal strings** (ADR-0062). The six id fields —
  `Insert.node_id`, `Update.node_id`, `Delete.node_id`, `Relate.source_id`,
  `Relate.target_id`, `InsertMessage.thread_id` — are `u128`, so they always
  cross the wire as a decimal string, never as a JSON number:
  `{"Delete": {"node_id": "123456789012345678901234"}}`. A JSON number is an
  IEEE-754 double in most decoders, and an id must be bit-exact to be usable —
  it is fed back to `delete`/`relate`, so a truncated id silently addresses the
  wrong node. Keep ids as strings (`BigInt`/decimal parser if you need
  arithmetic); do not `parseInt`/`Number()` them;
- `Int` literals serialize as `{"Int": 28}` (i64): exact in Rust and Python,
  **lossy through JavaScript decoders above `2^53`**
  (`Number.MAX_SAFE_INTEGER`) because `JSON.parse` yields doubles — the same
  limit `TS_SDK.md` documents. Floats serialize as `{"Float": 1.5}`.

Rust consumers serialize the `Statement` returned by
`vantadb::parser::parse_statement` with `serde_json`. The general shape is
pinned by `src/parser/mod.rs::tests::test_ast_json_projection_shape`; the
decimal-string ids by its sibling
`test_ast_json_projection_ids_are_decimal_strings`.

Example — `FROM Person p WHERE edad == 28 FETCH name`:

```json
{
  "Query": {
    "from_entity": "Person",
    "traversal": null,
    "target_alias": "p",
    "where_clause": [
      { "Relational": ["edad", "Eq", { "Int": 28 }] }
    ],
    "fetch": ["name"],
    "rank_by": null,
    "temperature": null,
    "owner_role": null,
    "search_profile": null,
    "as_of_ms": null,
    "limit": null,
    "offset": null
  }
}
```

`LIMIT`/`OFFSET` serialize as `limit`/`offset` (`null` when absent), e.g.
`FROM Doc LIMIT 5 OFFSET 2` → `"limit": 5, "offset": 2`.

The memory-record view filters serialize as `memory_filters` (FIND-1133) and
are **omitted when empty**, so the examples above are unchanged:
`FROM Doc VALID FROM 1 TO 2 HIDE QUARANTINED` →
`"memory_filters": {"valid_window": {"from_ms": 1, "to_ms": 2}, "include_quarantined": false}`.

Example — ids travel as decimal strings (ADR-0062), for
`INSERT NODE#123456789012345678901234 TYPE Person { name: "Ada" }`:

```json
{
  "Insert": {
    "node_id": "123456789012345678901234",
    "node_type": "Person",
    "fields": { "name": { "String": "Ada" } },
    "vector": null
  }
}
```

`DELETE NODE#123456789012345678901234` →
`{"Delete": {"node_id": "123456789012345678901234"}}`.

Aggregation fields serialize additively on `SELECT`
(`SELECT COUNT(*), SUM(amount) FROM Invoice GROUP BY category` →
`"aggregates": ["Count", {"Sum": "amount"}], "group_by": "category"`;
`"aggregates": []` and `"group_by": null` when absent). FIND-316 adds
`"Avg"`/`"Min"`/`"Max"` aggregate variants, `"group_by_fields"` (composite
keys; empty for single-field/legacy queries) and `"having"` (relational
conditions, empty when absent).

## Error Handling

Parse errors return an IQL-specific error format, in **both** paths — the
execution path (`query()` in every binding) and the pure `parse()` method:

```
IQL parse error at line <line>, col <col>: <message>
```

`line` and `col` are **1-based**; `col` counts **characters**, not bytes, so a
non-ASCII identifier or string literal before the rejected token does not shift
it. `col` points at the first character of the token the parser could not
accept (the position is measured after the statement's leading whitespace,
exactly as the execution path trims).

A *soft* failure (`Err::Error`) is reported at the statement start — line 1,
column 1 — because `parse_statement` resolves its alternatives with `alt`, which
propagates only the last alternative's error and that error begins at offset 0
(`INSERT INTO`, a known keyword with an incomplete statement, reports 1:1).
Committed failures (`Failure`: a malformed `LIMIT`/`AS OF`/`WHERE`/`SIGUE`
clause, an invalid literal, leftover input) keep their real position, and that is
where `col` is informative. The message is the parser's own text, bounded to a
snippet of the offending input.

Both paths share one formatter in the core — `vantadb::executor::parse_iql`
(FIND-722) — so a statement that fails to parse reports the same message and
position whether the caller executes it or only projects its AST. The bindings
surface the position structurally as well: `line`/`col` attributes on the
Python exception and `details.line`/`details.col` on the TypeScript `DbError`.

One deliberate asymmetry: `(`-prefixed LISP input is rejected by `query()` as
`IQL error: LISP query execution is not supported …` (an archived-surface
decision, not a parse), while `parse()` reports it as a positioned parse error
like any other unparseable statement.

Execution errors during query processing return:

```
IQL error: <description>
```

## Operator Extensibility (C2S6)

Logical operators dispatch by name through `src/operator_registry.rs`
(`OperatorRegistry`: `OperatorCompiler` + `OperatorCostModel` traits).
`LogicalOperator::Dedup { field }` is the exemplar: it compiles, costs
(passthrough, same convention as `Sort`/`Project`), and executes
(`PhysicalDedup` Volcano wrapper in `src/physical_plan/dedup.rs`) with zero
`match` edits in `planner`/`executor` — the planner catch-all routes unknown
operators to the registry, and unregistered names fail as
`Schema("SCHEMA_UNKNOWN_OPERATOR: ...")` instead of being silently dropped.
`Dedup` has no IQL producer yet (test-constructed plans only). New operators:
add the enum variant + physical file + one `register` line.

`LogicalOperator::Offset { skip }` (WIRE-12) is the second shipped extension —
same pattern (variant + `src/physical_plan/offset.rs` + one `register` line,
zero planner/executor match edits), and it has a real IQL producer: `OFFSET`
composes with the built-in `Limit` as skip-then-take (the emitted `Limit`
window is widened by the offset so the post-chain `Offset` trims the front).

`LogicalOperator::Aggregate { funcs, group_by, having }` (WIRE-13; composite
keys + `having` since FIND-316) is the third shipped
extension — same pattern (variant + `src/physical_plan/aggregate.rs` + one
`register` line, zero planner/executor match edits), with a real IQL producer:
`COUNT`/`SUM`/`AVG`/`MIN`/`MAX`/`GROUP BY`/`HAVING` in `SELECT`. It drains its
child and emits one synthetic row per group (`id = u128::MAX`, the reserved
synthetic id — FIND-570); without `GROUP BY`, exactly one row.

## Related

- [`HTTP_API.md`](HTTP_API.md) — REST API endpoints that accept IQL queries
- [`src/parser/grammar.rs`](../../src/parser/grammar.rs) — IQL parser grammar (Nom-based)
- [`src/parser/lexer.rs`](../../src/parser/lexer.rs) — IQL lexer, keywords, and literals
- [`src/parser/mod.rs`](../../src/parser/mod.rs) — Parser re-exports, `IQL_VERSION` constants, and unit tests
- [`src/query.rs`](../../src/query.rs) — Query AST and logical plan types
- [`src/executor.rs`](../../src/executor.rs) — Hybrid IQL execution engine
