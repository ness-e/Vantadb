---
title: Graph and Database GUI UX — Competitive Teardown
kind: research
status: active
description: "Teardown of 20 graph-database and general database clients (Neo4j Browser/Bloom/Aura, Memgraph Lab, FalkorDB, ArangoDB, Surrealist, Kuzu, Ratel, TigerGraph, Cosmos, DBeaver, DataGrip, Compass, Studio 3T, pgAdmin, Beekeeper): connection management, query consoles, graph visualisation, result-set handling, and the failures to avoid"
tags: [research, desktop, ux, information-architecture, graph]
---
# Graph & Database GUI Clients — Information Architecture, UX and Feature Research

**Purpose:** competitive research to redesign **Vanta Studio**, a Tauri desktop client for a hybrid engine (graph nodes/edges + traversal + Cypher-like IQL, *and* relational-style records).
**Method:** vendor documentation, open-source repositories, changelogs, issue trackers, community threads. Every claim about a specific product traces to a source in §10.
**Date:** 2026-10-29

---

## 0. Executive summary — the shape of the market

Six structural facts drive every design decision below.

1. **The market is split into two product archetypes that are converging.** *Graph explorers* (Bloom, Memgraph Lab, ArangoDB viewer) optimise for **discovery without a query language**. *Database IDEs* (DataGrip, DBeaver, Studio 3T) optimise for **precise, repeatable, versioned work against a schema**. Almost nobody does both well. The products that try (Neo4j Browser, Surrealist) are thin on one side. **This is the gap Vanta Studio occupies.**
2. **"Workspace" is the organising unit, not "connection".** The 2025–2026 generation moved to *scenes / perspectives / projects / connection templates* — saved, named, shareable units of visual context. Neo4j Bloom's **Perspective** (a business view of the graph: which labels exist, which properties are visible, how they're styled, what search phrases mean) is the single most-copied idea in the category, and the one most worth stealing wholesale.
3. **Graph visualisation has a hard performance cliff and everyone lies about where it is.** Real shipped limits: Neo4j Browser exposes an explicit *visualization node limit* on the initial query; ArangoDB defaults to **depth 2 / 250 nodes** with an explicit "load entire graph — only for small graphs" warning. Anything above a few thousand rendered nodes needs WebGL + level-of-detail, not SVG.
4. **Query editors are becoming identical.** Monaco/CodeMirror + schema-aware completion + lint + format + parameters + saved-query tree + history-with-search is now table stakes. Differentiation has moved to *what happens after you press run*: result-mode switching (graph / table / JSON / raw), plan visualisation, and whether the result is explorable.
5. **The #1 complaint category is not features — it is latency.** DBeaver, pgAdmin 4, MongoDB Compass, and Neo4j Browser are all publicly criticised for the same thing: the UI freezes while the client buffers/buffers-again the result set. Native Rust + Tauri is a genuine, marketable architectural advantage here — if the result pipeline is designed for it (streaming, bounded channels, spill-to-disk, virtualised grid, off-main-thread work).
6. **Nobody has solved "the graph is a document too."** In hybrid engines the same entity is a node, a row, and a JSON object. No surveyed client lets you flip a result between graph / table / JSON *without re-running the query and losing selection state*. That is the single biggest differentiator available.

---

## 1. Neo4j family

### 1.1 Neo4j Browser (the reference implementation)

**Note on source:** as of the 2025 rewrite, `github.com/neo4j/neo4j-browser` no longer builds the shipped Browser — the current product is built from closed-source artefacts shared with Aura Console and Neo4j Desktop. The repo remains as documentation/history. Treat the old repo as an IA reference, not a feature source of truth.

**Primary navigation / workspace model**
- Single-window, **frame-stream** model: one scrolling vertical stream of "frames"; each query execution pushes a result frame. Not tabs. The editor is pinned at the top, results accumulate below. This is a REPL-as-UI, and it is *the* thing people either love (history is spatial and permanent in the session) or hate (long sessions become unscrollable).
- No project concept. No per-workspace panel layout.

**Connection model**
- A **connection bar** with exactly three dropdowns: *connection* (status, DB version, connection details, switch instance, disconnect), *database selector* (multi-database, plus each DB's default Cypher version), *user information* (roles, change password).
- Credentials live in browser local storage for the web build / the Desktop container for the app build. No SSH tunnel, no SSL config UI, no connection folders.
- **Verdict:** this is the weakest part of the product. Multi-connection management is essentially "disconnect and reconnect."

**Query console**
- Cypher editor with syntax highlighting; the 2025 rewrite added *more accurate* highlighting, completions and **linting**.
- Client-side `:` commands are a first-class navigation surface — effectively a text command palette before command palettes were fashionable:
  `:access-mode read/write`, `:auto`, `:clear`, `:connect`, `:disconnect`, `:guide`, `:help`, `:history`, `:play`, `:param`, `:params`, `:params clear`, `:server connect|disconnect`, `:style`, `:style reset`, `:sysinfo`, `:use <db>`, `:welcome`.
- **Saved Cypher** drawer: folders, drag-to-reorder, play-in-place (hover ▶) vs. click-to-load-into-editor, export all to *Downloads* as files, upload back. Save via bookmark icon in the result frame or `Cmd/Ctrl+S`.
- **History** drawer: all executed queries, **not scoped per database**, stored in browser local storage, capped by a configurable limit, deletable individually or in bulk, exportable, click-to-load.
- **Parameters** drawer + `:param` command, with a new dedicated parameter-setting UI in 2025.
- **Cypher Reference** drawer: an embedded, searchable cheat sheet, expandable sections, each example runnable or copyable, deep links into the manual.
- Result frames render as graph / table / text / code. Export to CSV, PNG, and "copy as" formats.

**Graph visualisation**
- Force-directed canvas render (not WebGL); styling via `:style` / style sheets persisted in local storage, per-database-ish.
- **Visualization node limit** is an explicit setting controlling how many nodes the *initial* query renders; you can then expand beyond it. Setting it too high "may degrade performance" (vendor's words).
- Click node → inspector panel with properties, labels, relationships; click relationship → expand.
- Known weakness: no layout algorithm choice, no path-finding UI, no filtering by label from a legend, no minimap, no saved views. This is why Bloom exists.

**Schema/data-model browser**
- *Database Information* drawer: node labels, relationship types, property keys. Selecting one shows a **sample** as graph or table. No counts, no indexes, no constraints surfaced here — those require `:schema`-style Cypher.

**Table grid**
- Virtualised rendering is called out as a 2025 improvement ("richer table visualization with virtualized rendering to improve responsiveness at scale").
- Read-only in practice; editing is via Cypher `SET`/`MERGE`, not inline grid edit.

**Import/export**
- CSV/JSON import is delegated to Cypher `LOAD CSV`; guides (`:play`) walk you through it. No mapping wizard inside Browser — that moved to **Neo4j Desktop 2's Import tool**.

**Monitoring**
- `:sysinfo` frame: store size, ID allocation, page cache, transactions, databases. Nothing else. No slow-query log, no plan visualiser (you get raw `EXPLAIN`/`PROFILE` text output).

**Settings**
- Settings drawer: node-limit/performance, local-storage parameter persistence, editor **access mode** (read vs write — explicitly *not* a security control), history limit, theme, editor font, "enable multi-statement editor", connect-URL whitelist.

**Worth copying**
- `:` command namespace as an escape hatch for *everything* (power users get a text API to the UI).
- History/params/saved-queries as **drawers**, not modal dialogs — zero navigation cost.
- Embedded searchable language reference *inside* the app, with runnable examples.
- Explicit, user-visible node limits instead of silent freezes.

**What users complain about (sourced)**
- Freezes/lag on heavy Cypher scripts against larger datasets — reported for both Browser and Bloom on the Neo4j community forum.
- Browser "terribly slow" on Windows under Desktop 1.5.9.
- History is browser-local and not per-database → lost on cache clear, wrong scope when working across DBs.
- Frame-stream becomes unusable after ~50 results; there is no "clear but keep my editor state" beyond `:clear`.
- 76 open issues in the repo, oldest from 2022, on a product that is now closed-source — community cannot fix its own pain.

### 1.2 Neo4j Bloom (best-in-class for exploration)

**Primary navigation / workspace model**
- Full-bleed **scene** canvas is the workspace. Chrome is deliberately minimal: *Perspective drawer*, *Settings drawer*, *Legend panel*, *Search bar*, *Card list*, and a bottom **Slicer** panel.
- **Scene** = a saved visual state (graph + filters + styling + layout). Multiple scenes per user, autosaved on every change, switchable from a panel with a filter box, duplicable, renamable, deletable, shareable.

**Perspective — the key abstraction**
A Perspective defines a *business view* of the graph and controls five things:
1. Categorization of business entities (which labels group together into a "Category").
2. Property visibility and value type (what a business user is allowed to see).
3. Relationship visibility.
4. Styling: **colour, icon, caption**.
5. Custom **Search phrases** — natural-language aliases that map to Cypher.

Auto-generated on first connect by scanning the DB; for large graphs (>10M nodes+rels) a full scan is slow and a *quick scan* option samples one node per label instead.

**Query-less interaction**
- **Graph pattern search**: build a pattern step-by-step in the search bar with proactive suggestions — pick a label, then either filter by property (with datatype hints) or pick a relationship type, then an end node. Both endpoints and the relationship support the `(any)` wildcard. Or type a near-natural-language phrase.
- Property-value suggestions query the database and depend on **indexes**; a property with the same value on >10% of nodes is deliberately **not searchable** for performance. Typing is debounced and in-flight suggestion queries are cancelled on input change.
- **Search phrases** let an admin pre-bake e.g. "customers who bought beer" → saved Cypher with parameters. This is the mechanism that makes Bloom usable by non-technical staff.

**Graph visualisation**
- Expand-neighbours on click (`Ctrl+E`), *Reveal* from list/detail views, **shortest path between two selected nodes**, dismiss/dismiss-others, invert selection, select-related, fit-to-selection, duplicate node, create node/relationship **in the graph**, undo/redo.
- **Slicer**: pick up to 5 numeric or temporal properties, get a histogram timeline, scrub or **play back** the range in three modes (*slide range to end*, *start of range to end*, *within range*), nodes appear/disappear live. This is the single most under-copied feature in the category — it turns a static graph into a time-series animation.
- Deep links: `?search=…&perspective=…&run=true` boots Bloom with context from an email, ticket, or another app.

**Schema/data-model browser**
- The Perspective *is* the schema browser for business users. Admins additionally get a Perspective editor; entity categories hide the raw label list by design.

**Export / sharing**
- CSV export with **three file variants**: combined `graph-export.csv` (relationship rows with start/end node payloads), `node-export.csv`, `relationship-export.csv`, each with per-label / per-rel-type / per-property include-exclude toggles.
- Screenshot to **PNG or SVG**.
- **Share Scene** (read-only to other users of the same DB; recipients can duplicate then edit). RBAC on Perspectives and Scenes.

**Known failure modes (sourced, important)**
- Scenes reference **Neo4j internal node/relationship IDs** → a backup+restore that reuses IDs silently corrupts saved scenes.
- Pausing an Aura instance **destroys saved scenes**; the docs tell you to export first.
- Scenes, sharing and RBAC are **Enterprise-only**; licensing is genuinely confusing enough that users ask publicly "how is Bloom priced?" and hit license prompts on Enterprise installs.
- Requires property indexes to exist for value search, otherwise suggestions just don't appear (a silent, confusing dead end).

### 1.3 Neo4j Aura console

- Cloud console shell around the same Query + Explore (Bloom) + Import + Dashboards tooling as Desktop 2. Same IA family: a **left rail of instances → a workspace with tabs for Query / Explore / Import / Dashboards**.
- Notable: **Data Explorer/Query tab is the same component** as Browser; **Explore tab is Bloom**. They share connection state. This "tools over one connection" model is exactly the IA Vanta Studio should adopt.
- Distinguished by: org/project/instance hierarchy, pause/resume (with the scene-loss caveat), snapshot/restore, metrics dashboards, user management, billing.

### 1.4 Neo4j Desktop 2 (closest analogue to Vanta Studio)

- **Local DBMS instances** (5.1 → current calendar version), any number of them, each hosting multiple databases; **multiple windows running simultaneously**; remote connections to self-hosted servers and to Aura (via Aura API to discover orgs/projects/instances).
- **Desktop Studio** is the tool layer: **Import** (CSV → graph with a modelling step), **Query**, **Bloom**, **Dashboards**. Backups, instance upgrades, and plugin installation from the UI.
- Deliberately **mirrors the Aura console** — one design language for local and cloud.
- Bundles a Developer-edition licence so Enterprise features are available locally.

**What to steal:** the *instance → database → tool* hierarchy, the multi-window model, plugins installable from the UI, and the explicit local/cloud parity.

---

## 2. Memgraph Lab

Open source, Cypher-compatible, and the most complete **feature-matrixed** graph UI in the survey.

**IA:** left vertical nav rail with distinct *views* (Query, Graph, Schema, Import, Streams, Query Modules, Logs, Monitoring, Collections), each a full-screen workspace rather than tabs. Query view splits editor / results; results toggle between graph and table.

**Documented feature set (with licensing gates):**

| Feature | What it does | Desktop | Docker Community | Docker Enterprise |
|---|---|---|---|---|
| Collections | Save queries, visualizations, configurations | ✅ | ✅ | ✅ |
| CSV import | Load structured data | ✅ | ✅ | ✅ |
| Custom configuration | Config-file UI customisation | ❌ | ✅ | ✅ |
| Data modeling | Create/edit **visual graph schemas** | ✅ | ✅ | ✅ |
| GraphChat | Natural language → Cypher (LLM) | ✅ | ✅ | ✅ |
| Graph schema | Understand DB structure | ✅ | ✅ | ✅ |
| Graph Style Script (GSS) | **Reusable styling scripts** for visualisations | ✅ | ✅ | ✅ |
| Layout | Change layout dynamically | ✅ | ✅ | ✅ |
| Logs | Real-time query logs | ✅ | ✅ | ✅ |
| Monitoring | Real-time system/memory/query monitoring | 🔒 | 🔒 | 🔒 |
| Multi-tenancy | Switch databases | 🔒 | 🔒 | 🔒 |
| Query modules | Custom Cypher procedures / algorithms | ✅ | ✅ | ✅ |
| Run history | Re-run past queries | ✅ | ✅ | ✅ |
| Sharing | Share queries and styles with team | ❌ | ❌ | ✅ |
| SSO | Enterprise IdP | ❌ | 🔒 | 🔒 |
| Streams | Manage real-time Kafka/etc. streams | ✅ | ✅ | ✅ |

**Notable ideas**
- **Graph Style Script (GSS)** — a small declarative DSL for styling, saved and *shared* as a reusable artefact. Better than per-scene styling because it is diffable and portable.
- **Data modeling view** — you draw the intended schema (labels, relationship types, property types) and it becomes the reference against which the query output is validated. This is an ERD for a graph, and almost nobody else has it.
- **GraphChat** — NL→Cypher in-product. Compare Redis Copilot and Studio 3T AI Helper: this is now expected, but should always land the generated query **in the editor for review**, never auto-execute.
- Feature matrixing by *deployment mode* rather than edition alone is honest and reduces support load.

**Gaps:** no SSH tunnel story, thin connection manager, no cross-view state (a query result does not flow into the modeling view), sharing is Enterprise-only.

---

## 3. FalkorDB Browser / RedisGraph UI

- FalkorDB ships a **Browser** as a web SPA served by the module; IA is a two-pane *query editor + result canvas* with a schema sidebar. Because FalkorDB is a Redis module, the mental model is "Redis with graphs" — you get `GRAPH.QUERY` and a graph renderer, not a database IDE.
- The predecessor **RedisGraph UI** (and the current generic **Redis Insight** graph/RedisJSON browsing) is closer to a *key browser*: left key tree (with key grouping/prefix folding), right type-specific editor (list/hash/string/set/zset/stream/vector set/JSON), and a CLI tab. Redis Insight adds **Profiler, Slow Log, Database analysis, Search workspace, Bulk actions, Workbench**.
- **Lesson for Vanta Studio:** the Redis Insight *left-tree-of-keys + right-contextual-editor* pattern is excellent for relational-style records and much faster than a "schemas → tables → columns" drill-down. Combining it with a graph canvas is a genuine differentiator.

---

## 4. ArangoDB Web UI (Aardvark) + Oasis

**IA:** top-level nav of *collections / graphs / queries / services / users / logs / metrics*; each a routed page. Query page = editor + result; graph page = a dedicated **graph viewer** with its own toolbar and settings panel.

**Graph viewer — the most explicit and copyable layout/styling model in the survey:**
- **Viewport footer shows live counts**: nodes displayed, edges displayed, and **graph load time**. (Nobody else does this; it is a cheap, high-trust detail.)
- Toolbar: screenshot, fullscreen, **load full graph** (with a warning: only for small graphs), **switch between new and old viewer**, node search, settings gear.
- Settings, in three collapsible groups:
  - **General** — *Start node* (one or more `_id`s; random if empty), *Layout* (**forceAtlas2** for medium graphs, **hierarchical** for small trees), *Depth* (default 2), *Limit* (default **250** nodes; `0` = unlimited).
  - **Nodes** — label attribute (default `_key`), default colour, **colour by collection** (auto), **colour by attribute** (values → colours), show collection name, **size by connection count**, or **size by numeric attribute**.
  - **Edges** — label attribute, default colour, colour by collection, colour by attribute, show collection name, **show edge direction** (arrowheads), **line type: solid / dashed / dotted**.
- Right-click on background → *add node to database* / *add edge to database* (drag from node to node). Right-click a node → delete, and other operations. So the viewer is a **write surface**, not read-only.
- Node/edge selection shows the document `_id` and top-level attribute names at the bottom; hover an attribute name for its value as a tooltip.

**Lesson:** depth + limit + layout + styling attributes as *explicit first-class controls with sane defaults* beats auto-magic. And showing "loaded N nodes in Xms" sets honest expectations.

---

## 5. SurrealDB: Surrealist → SurrealDB Studio

**Status:** Surrealist is superseded. The repo now redirects to **SurrealDB Studio** (desktop download + `studio.surrealdb.com`); Surrealist remains MIT-licensed for historical reference. This matters: the best-in-class UX ideas are in Surrealist 2.x, and Studio is the successor to study for current direction.

**IA (Surrealist 2.x):** left sidebar (connections + nav) → **view per task**: Query, Explorer, Schema, Functions, Models, API Docs. Each connection opens its own set of query tabs. There is an always-available **sandbox** connection so you can start without configuring anything.

**Feature specifics**
- **Query playground** with table + variable autocompletion, syntax highlighting, multi-statement execution, result splitting per statement.
- **Explorer** — browse tables, edit record contents inline, and **traverse graph relations** from a record.
- **Schema designer** — define tables, fields, indexes, events, and views visually.
- **Functions view** — manage schema-defined functions (stored procedures) with an editor.
- **Models view** — upload/list SurrealML models.
- **API Docs view** — generated, personalised documentation for the connected instance.
- **Live queries** — a live-results mode *inside* the query view: run a `LIVE SELECT`, flip to Live results, watch the stream; subscriptions are managed automatically.
- **Connection templates** replaced "environments" — lighter weight, designed for people managing many related databases.
- **Command palette**: `Ctrl/Cmd+K`, full keyboard navigation, intelligent search, **recent searches shown**, also reachable from the sidebar. `Ctrl/Cmd+K` also lists all available shortcuts.

**Worth copying:** connection templates; sandbox-first onboarding; live-query inbox inside the query view; functions/models/docs as *peer views* rather than settings pages; command palette that doubles as the shortcut cheatsheet.

**Gaps:** no SSH tunnel, no query history search at Neo4j-Browser depth, graph visualisation is basic (record-centric traversal, not a full exploration canvas), no plan visualiser, no monitoring.

---

## 6. Kùzu Explorer

- Browser SPA in Docker (`kuzudb/explorer`), always on `:8000`, mounting a local DB directory.
- **Three result renderers**: **graph, table, and JSON** — switchable for the same result set. This is precisely the hybrid affordance Vanta Studio needs, and Kùzu does it with the least ceremony of anyone.
- Schema exploration is a first-class panel; the tool markets itself as being for "debugging your data model during the prototyping phase."
- **Bundled datasets**: a *Datasets* tab lets you pick a sample graph and *Load Dataset* — instant cold-start value with zero setup. (Surrealist's sandbox and Kuzu's datasets are the same idea.)
- Launch modes are explicit: `READ_ONLY`, in-memory, **WebAssembly (queries run entirely in the browser, DB lives in the tab)**; buffer-pool sizing via env var.
- Stack: Vue 3 + Bootstrap 5 + **Monaco** editor + **AntV G6** renderer. Useful proof that G6+Monaco is a viable Tauri webview stack.
- There is also a **VS Code extension** (`gaintlabs.kuzu-explorer`) providing a schema tree, spreadsheet view of rows, Cypher scratchpad and clickable graph — evidence that "database client inside the editor" is a real distribution channel.

**Critique:** no connection manager at all (one DB per container), no history UI, no saved queries, no export wizard, no auth. It is a prototyping tool, and it shows.

---

## 7. Dgraph Ratel

- Web SPA (`dgraph/ratel` Docker image), five functional areas: **Connection**, **Console** (DQL queries + mutations with result visualisation), **Schema** (update/replace DQL schema, drop data), **Cluster** (node list + node operations), **Backups** (create/restore).
- Also handles GraphQL queries and ACL administration.
- IA is a **left icon rail → full-page view**, no tabs.
- Graph rendering is a cluster-graph visualiser over JSON results; layout control is minimal.
- **Weakness:** the schema editor is a **raw text blob** with "update" / "replace" / "drop data" buttons. No structured editor, no diff, no validation-before-destroy. This is the classic graph-DB schema UX failure.

---

## 8. TigerGraph GraphStudio

**IA:** a top nav of numbered **stages** matching the graph-app lifecycle — a workflow-shaped IA rather than a tool-shaped one:

1. **Design Schema** — visual vertex/edge editor with attributes and fields per type.
2. **Load Data** — data-source → **mapping** to schema vertices/edges.
3. **Explore Graph** — search vertices, discover nearby vertices, **find paths between vertices**, run GSQL, plus a **Graph Exploration panel** to modify/augment the visualisation of results.
4. **Build Graph Patterns** — a **drag-and-drop visual query builder**; no GSQL needed.
5. **Write Queries** — text GSQL editor with **syntax validation and inline error reporting**.

**Details worth noting**
- i18n: EN / Simplified Chinese / Japanese UI.
- Session timeout configurable server-side (`GUI.ClientIdleTimeSec`), default one week.
- Documented **feature-parity gaps vs. the CLI** (a rare act of honesty): no fixed-binary types, no composite/PRIMARY KEY, GSQL-console load jobs invisible in Studio, no `USING` options, no concurrent loading, cannot define UDFs in Studio.
- Weakness: a user reported needing to disable ad blockers to load the page; browser matrix is stale (lists IE10).

**Big idea to steal:** **the numbered lifecycle nav**. Schema → load → explore → build query → write query is also the mental model of a hybrid-engine user, and no other product sequences it this explicitly.

---

## 9. Cloud consoles: Neptune Workbench, Cosmos DB Data Explorer

**Amazon Neptune Workbench** — a **Jupyter notebook** as the query console. Cells contain `%%gremlin` / `%%opencypher` magics; results render as tables and (with the graph-visualisation magic) as a graph. Strengths: notebooks are shareable, parameterisable, and mix prose with queries; the graph visualiser supports display options, layout options, and per-property styling. Weakness: Jupyter semantics leak everywhere (kernel lifecycle, cell ordering, hidden state), and there is no connection manager or schema browser.

**Azure Cosmos DB Data Explorer (Gremlin)** — the most instructive *negative* example:
- Explicitly **rudimentary Gremlin editor: no autocomplete, no syntax highlighting, no attached Gremlin documentation**. No debugger for typos.
- **Graph rendering only fires when the query returns vertices.** Return a path (which contains vertices *and* edges) and you get no graph. This is the single most damaging design error in the survey: the visualisation is coupled to the *shape of the result*, not to the *content of the result*.
- Layout options are essentially absent; only a handful of vertices fit usefully in the viewport.
- *Good* parts: vertex inspector sidebar listing all properties **and all in/out edges**, with **inline add/edit/delete of vertex properties and edges**; **RU (request-unit) charge shown for every query** — a cost meter as a first-class query-result field; raw JSON view; **custom column selector** for tabular views; and a full-screen mode that can be shared with people who have no Azure subscription or portal access.

**Lesson for Vanta Studio:** always graph-ify any result that *contains* nodes/edges/paths, regardless of the projection. And show a per-query cost/duration/touched-rows strip — users trust tools that admit what a query cost.

---

## 10. Orchestration tier: OrientDB Studio, JanusGraph tooling

- **OrientDB Studio** — a bundled web console with a *browse / query / graph* split, a schema-aware class browser, and a very dated visual language. It popularised "Studio" as the name. Still the reference for a **class/property/edge-type browser with per-class record counts**, which most modern clients omit.
- **JanusGraph** — no first-class GUI. The ecosystem uses **Gremlin Console** (REPL), **Gephi/Graphviz export** via `Io` steps, and third-party tools. **This absence is itself the finding**: a serious engine without a good GUI pushes users to export data into a different tool to see it, which is exactly the workflow Vanta Studio should eliminate.

---

## 11. General DB clients as UX benchmarks

### 11.1 DBeaver — the cautionary tale

- JVM + Eclipse RCP + JDBC in one process. Every result cell is a managed object on a managed heap; large results mean GC pauses that **stop the UI**. Database work and rendering compete for the same thread budget.
- Default result fetch is **200 rows**, so "fast first query" is partly an artefact — the `COUNT(*)` behind the row count fetches everything.
- Architecture means huge connection breadth (anything with a JDBC driver) at the cost of latency.
- **Documented complaints** (multiple, across years, unresolved): "DBeaver way too slow", "Why dbeaver is very slow?", UI paint lag on macOS and Windows, navigator scroll/click stalls in recent versions, and a competing vendor's post cataloguing "freeze complaints [that] are almost rhythmic."
- **UX failures to avoid:** modal-heavy settings; entity/property editors built as generic Eclipse forms; a navigator tree that re-queries metadata on expand; no streaming/backpressure; the app being a "kitchen sink" of adapters with no opinionated primary path.

### 11.2 DataGrip — the precision benchmark

- IntelliJ platform: real refactoring-grade **introspection** (2025.2 added *introspection by levels* for SQL Server and PostgreSQL — you choose how deep the metadata crawl goes, which is the correct answer to "the tree is slow because it loads everything").
- **Editable SELECT results** (2025.2) — the grid knows the query's provenance and can write back through it.
- Full-text search across schema objects, navigation to DDL, code completion that understands joins and aliases, AI chat with **attached database-object context**.
- **Lesson:** introspection depth as an explicit, per-datasource setting; provenance-aware editing; navigation (not browsing) as the primary interaction.

### 11.3 TablePlus — the speed-and-restraint benchmark

- Native per-OS UI (Swift/Objective-C/C++ on macOS, C# on Windows), Go server side; **libssh** and **TLS** built in.
- IA: one window per connection-ish, a **left database/table tree**, a **tab per table or query**, a data grid with inline edit, and a filter/sort bar directly above the grid. Almost no chrome. The product's entire pitch is "native, fast, and it gets out of the way."

### 11.4 Beekeeper Studio — the explicit anti-kitchen-sink position

- OSS (GPLv3 core + source-available paid features), Electron/Vue.
- Own stated UX philosophy: competitors take a **"kitchen sink" approach**, adding far too much; Beekeeper's bet is that "it's smooth, fast, and you'll actually enjoy using it."
- Shipped features: autocomplete SQL editor, **tabbed interface**, sort/filter table data, sensible keyboard shortcuts, saved queries, **query run-history**, great dark theme, import/export, backup/restore, **view data as JSON**.
- Two screens architecturally: `ConnectionInterface` and `CoreInterface`. That is a remarkably clean decomposition and worth copying literally: *connecting* and *working* are different apps.
- Note it supports **SurrealDB** as a first-class connection — a general SQL client already eats the hybrid market's lunch at the low end.

### 11.5 Studio 3T — the MongoDB IDE feature ceiling

Connection Manager supporting **SCRAM, X.509, Kerberos, OIDC, LDAP, SSH, SSL, proxy**. Then: Visual Query Builder (drag fields), Aggregation Editor (stage-by-stage with **per-stage input/output inspection**), IntelliShell (autocomplete + operator reminders + in-place edit + Explain), **Query Profiler** (slow queries with duration/frequency/timestamp), AI Helper (NL→query), Export/Import Wizards, **Query Code** (translate a query to JS/Java/Python/C#/Ruby/shell), SQL Query over MongoDB with joins, Schema Explorer with **data distributions** and exportable schema docs, collection **Compare** with colour-coded diffs, SQL migration, **Data Masking** (field-level), **Reschema** (add/delete/rename/reorder/flatten/extract fields without migration scripts), and a **Task Scheduler** for recurring import/export/compare/migrate/mask jobs.

**Lesson:** the aggregation-editor pattern — *show the shape and size of the data between every stage* — is the best "explain" UX in the industry, and the direct analogue for IQL is a **stage-by-stage traversal inspector**.

### 11.6 MongoDB Compass

- **Schema tab**: samples the collection, infers field types/frequency, visualises distributions, and lets you **filter the sample** — an auto-generated, empirical schema browser for a schemaless store. Directly applicable to a hybrid engine where records may be sparse.
- **Aggregation Pipeline Builder**: visual stage construction with preview.
- **Explain plan visualisation** and a **real-time Performance tab** (operations, network, memory, plus the ability to **kill slow operations**).
- Complaint: UI becomes unresponsive on large collections (a ~4.4M-doc / ~30 MB collection thread), and "slow fetching documents but fast query time" — because Compass fetches index/column metadata before documents.

### 11.7 Redis Insight

Connection management with **auto-discovery** (local standalone, Redis Software cluster, Redis Cloud flexible plans, Azure Managed Redis via Entra ID OAuth with background token refresh) plus manual forms for standalone/cluster/sentinel. Then: **Browser** (CRUD for every type incl. JSON, keys grouped by prefix), **Profiler**, **CLI**, **Workbench**, **Database analysis**, **Streams** support, **Search workspace**, **Bulk actions**, **Slow Log**, plugins, telemetry opt-in, log files.

**Lesson:** auto-discovery + prefix-grouped key tree + per-type editors is the most efficient "many small objects" UX. And a top-level **Slow Log** view is a cheap, high-value monitoring feature.

### 11.8 pgAdmin 4

- Feature depth is enormous: query tool with syntax highlighting, fast datagrid, **graphical query plan display**, Grant Wizard, **PL/pgSQL + EDB-SPL debugger**, **schema diff**, **ERD tool**, auto-vacuum management, **monitoring dashboard**, backup/restore/vacuum/analyze, and a **job scheduling agent** (pgAgent).
- Server mode (multi-user web) *and* desktop mode — a deployment-axis most desktop clients lack.
- Complaint: universally described as slow and clunky, "slow half a decade ago, and is still slow now"; degrades over days of uptime; slow to open even empty tables.
- **Lesson:** features do not buy goodwill if the base interaction is slow. Also: the *schema diff* and *ERD* tools are unusually good and under-copied — a **model diff** between two databases belongs in a hybrid client.

### 11.9 Supabase Studio

- Table editor (spreadsheet-like with inline edit), SQL editor, **RLS policy editor**, auth/users, storage, functions, logs, API docs, and an **advisors** panel that scans for security/performance problems and links each finding to a fix.
- **Lesson:** "advisors" — automated, ranked, actionable diagnostics surfaced in-product — is a template that maps perfectly onto graph anti-patterns (missing index for a label scan, unbounded fan-out, orphan nodes, missing constraints).

### 11.10 ClickHouse SQL Console

- A **SPA embedded into the server binary**, served at `http://host:8123/ui`, gzipped with `#embed`, all assets local (no CDN), client-side routing with an `index.html` fallback. Siblings: `/play` (lightweight SQL), `/dashboard`, `/clickstack`.
- **Lesson:** shipping the UI *inside* the engine removes version-skew entirely. For a Tauri app, the equivalent is bundling the client with the engine binary and pinning the protocol version — plus a "server/client version mismatch" banner when they diverge.

### 11.11 HeidiSQL / Navicat

- **HeidiSQL** (Windows, Delphi, open source): extremely fast, tree-based, batch-edit grids, and a **bulk table editor** where you edit many rows then commit as one statement. Small, unglamorous, fast.
- **Navicat**: breadth of data-transfer/sync/scheduling + a polished commercial shell; widely used, widely criticised for pricing.

---

## 12. Visualisation paradigms: what to build on

**Rendering tier**

| Approach | Cost ceiling | Best for | Products |
|---|---|---|---|
| SVG/DOM | ~500–1,500 nodes | crisp labels, accessibility, easy hit-testing | Neo4j Browser (canvas), Ratel, most early UIs |
| Canvas 2D | ~5k–20k nodes | dense hairball + labels with LOD | Memgraph Lab, Kuzu Explorer (G6), ArangoDB viewer |
| WebGL | 50k–500k+ (GPU-bound) | full-graph overview, hairball navigation | Sigma.js, Cosmograph, react-force-graph, NVL |

**Library landscape (2026)**

| Library | License | Sweet spot | Watch out |
|---|---|---|---|
| **Cytoscape.js** | MIT | graph *analysis*: algorithms (Dijkstra, betweenness, Markov clustering), layouts (cose, breadthfirst, concentric), styling | ~5.7 MB unpacked; large animated layouts block the main thread |
| **Sigma.js** (+ graphology) | MIT | large graphs; WebGL renderer; typed data layer | renderer only — you assemble algorithms, labels, interactions |
| **vis-network** | Apache-2.0/MIT | interactive editable network diagrams; physics; clustering; drag/drop | physics needs stabilisation; disable for static views |
| **AntV G6** | MIT | dense product UIs; used by Kuzu Explorer | smaller English ecosystem |
| **force-graph / react-force-graph** | MIT | 2D/3D/VR force layouts on WebGL/canvas | force sim cost dominates above ~5k |
| **Neo4j NVL** | — | React-idiomatic Neo4j graphs | Neo4j-shaped data |

**Layout algorithms actually shipped:** forceAtlas2 (ArangoDB, vis-network), hierarchical/breadthfirst (ArangoDB, Cytoscape), concentric, grid, circle, cose. Bloom has no exposed layout chooser (a complaint-adjacent gap); Memgraph exposes layout switching; ArangoDB exposes exactly two and labels them by scale ("works best with medium-sized graphs" / "small graphs").

**Exploration paradigms**
- **Expand-on-click neighbourhood** (Bloom, Browser, Lab, ArangoDB) — the universal primitive.
- **Shortest path between two selected nodes** (Bloom, TigerGraph) — expected.
- **Pattern search without a query language** (Bloom's proactive builder; TigerGraph's drag-and-drop pattern builder) — the two best implementations.
- **Progressive/federated loading with explicit budgets** (ArangoDB depth+limit; Neo4j node limit) — the honest approach.
- **Time-slicing** (Bloom Slicer) — unique, high-impact.
- **Server-side graph algorithms as first-class results** (Neo4j GDS + Bloom integration; Memgraph MAGE query modules) — differentiator territory.

**Performance rules the sources support**
- Do not publish universal node-count benchmarks; edge density, labels, hit-testing and layout cost dominate.
- Separate **layout** (CPU, blocking, incremental/Web-Worker-able) from **render** (GPU).
- Labels are the real killer: LOD/zoom-thresholded labels, not "always on".
- Any client that renders >5k nodes should default to **aggregated/community view** first (supernodes collapsed) rather than drawing a hairball.

---

## 13. Feature → products → priority matrix

Legend: **M** = must-have (2026 baseline), **S** = should-have (competitive parity), **D** = differentiator (win the comparison).

| Feature | Who has it well | Who has it badly / not at all | Priority |
|---|---|---|---|
| Tabbed multi-query workspace | DBeaver, DataGrip, TablePlus, Beekeeper, Surrealist | Neo4j Browser (frame stream) | **M** |
| Frame-stream REPL results | Neo4j Browser | — | S (as *an option*, not the only model) |
| Multi-connection manager w/ folders & colour tags | DataGrip, Studio 3T, DBeaver | Browser, Kuzu, Lab | **M** |
| SSH tunnel | TablePlus, Studio 3T, DBeaver, DataGrip | every graph-native client except TablePlus/3T | **M** |
| SSL/TLS + client certs | Studio 3T, DBeaver | most graph clients | **M** |
| Test-connection with actionable error | DBeaver (partial), TablePlus | most | **M** |
| Auto-discovery of local/cloud instances | Redis Insight, Neo4j Desktop 2 (Aura API) | everyone else | S |
| Connection templates (not "environments") | Surrealist | — | S |
| Sandbox / bundled datasets for zero-setup start | Surrealist, Kuzu Explorer | most | **D** (kills first-run drop-off) |
| Schema-aware autocomplete | DataGrip, Surrealist, Neo4j 2025 Browser | Cosmos Gremlin, Ratel | **M** |
| Linting / inline diagnostics | Neo4j 2025 Browser, TigerGraph GSQL, DataGrip | Cosmos | **M** |
| Query formatting | DataGrip, DBeaver | most graph clients | S |
| Saved queries w/ folders + drag reorder + export/import | Neo4j Browser, Memgraph Collections | Kuzu, Ratel | **M** |
| Query history with full-text search | Neo4j 2025 Browser, Beekeeper, DBeaver | Browser legacy (no search) | **M** |
| Parameters drawer + `:param`-style commands | Neo4j Browser | most | **M** |
| `:` command namespace / text escape hatch | Neo4j Browser | everyone else | **D** |
| In-app searchable language reference w/ runnable examples | Neo4j Browser | everyone else | **D** |
| EXPLAIN / PROFILE **visualised** (not text) | pgAdmin (query plan), Compass (explain viz), Studio 3T (aggregation stages) | Neo4j Browser (raw text), Memgraph, Surrealist | **M** (visualised = D) |
| Stage-by-stage traversal inspector | Studio 3T aggregation editor | nobody in graphs | **D** |
| Result mode switch graph ⇄ table ⇄ JSON ⇄ raw, *preserving state* | Kùzu Explorer (switch), Compass (JSON) | everyone (state is lost) | **D** |
| Virtualised data grid, streaming, spill-to-disk | ClickHouse, HeidiSQL (fast grids) | DBeaver, Compass (freeze) | **M** |
| Inline cell edit + multi-select + batch commit | TablePlus, HeidiSQL, DataGrip, Beekeeper | Neo4j Browser, Kuzu | **M** |
| Cell detail / JSON payload inspector | Compass, Beekeeper, Studio 3T | most graph clients | **M** |
| Editable SELECT-with-provenance | DataGrip 2025.2 | everyone else | S |
| Graph canvas w/ force layout | all graph clients | — | **M** |
| Layout algorithm chooser (force / hierarchical / concentric / grid) | ArangoDB (2), Cytoscape libs, Memgraph | Bloom (none), Browser (none) | **M** |
| Explicit depth + node-limit controls w/ "load more" | ArangoDB (depth 2 / 250), Neo4j node limit | everyone silently truncates | **M** |
| Node/edge styling rules (colour, size, icon, caption by attribute) | Bloom (Perspective), Memgraph (GSS), ArangoDB (attr rules) | Browser, Ratel | **M** |
| Reusable, shareable **styling script/DSL** | Memgraph GSS | Bloom (per-Perspective blob) | **D** |
| Filter by label/type from a legend | Memgraph, ArangoDB | Browser | **M** |
| Expand-on-click neighbourhood | all | — | **M** |
| Shortest path between two nodes | Bloom, TigerGraph | Browser, Kuzu, Surrealist | **M** |
| Path pattern search without query language | Bloom, TigerGraph | everyone else | **D** |
| Saved **scenes/views** (graph + filters + style + layout) | Bloom Scenes | everyone else | **D** |
| Time-slicing / playback over a numeric or temporal property | Bloom Slicer | nobody | **D** |
| Deep links into a saved view | Bloom | nobody | **D** |
| Share view read-only to a teammate | Bloom (Enterprise) | — | S |
| Minimap + zoom controls + fit-to-selection | rare (Cytoscape minimap ext) | almost nobody | S |
| Graph write surface (create node/edge, edit props in canvas) | ArangoDB, Bloom, Cosmos | Browser (Cypher only) | S |
| Schema browser: labels/edge types/property keys **with counts** | OrientDB (counts), Memgraph schema | Browser (no counts), Ratel (text blob) | **M** |
| Visual data-model / ERD editor for the graph | Memgraph data modeling, TigerGraph Design Schema, pgAdmin ERD | Browser, Ratel | **D** |
| Indexes & constraints surfaced in UI | DataGrip, DBeaver | Browser, Bloom | **M** |
| Empirical schema inference from sparse records | Compass Schema tab | graph clients | **D** (essential for hybrid) |
| CSV/JSON/JSONL import with **mapping wizard** | Neo4j Desktop Import, TigerGraph Load Data, Studio 3T Import Wizard, Memgraph CSV import | Browser, Kuzu (no wizard) | **M** |
| GraphML / Parquet / Arrow import-export | partial (Gephi via GraphML) | most | S |
| Streaming import with progress + row-level error report | Studio 3T, DBeaver | most | **M** |
| Export CSV/PNG/SVG of the current view | Bloom (3 CSVs + PNG/SVG), ArangoDB (screenshot) | Browser (limited) | **M** |
| Slow query log | Redis Insight, Studio 3T profiler, pgAdmin | graph clients | **M** |
| Real-time server metrics | Memgraph (Ent), Compass, pgAdmin, Redis Insight | most | S |
| Per-query cost/duration strip (RU, ms, rows) | Cosmos (RU), ArangoDB (load time) | everyone | **D** |
| Advisors / automated diagnostics with fixes | Supabase Studio | nobody in graphs | **D** |
| Command palette (`Ctrl/Cmd+K`) | Surrealist, DataGrip, VS Code-likes | all graph clients | **M** |
| Shortcut cheatsheet in-app | Bloom appendix, Surrealist (via palette), Neo4j `:help keys` | most | **M** |
| Keyboard-first graph navigation | Bloom (rich), everyone else weak | — | S |
| Undo/redo in the graph canvas | Bloom | everyone else | S |
| Saved panel layouts per workspace | DataGrip, DBeaver | graph clients | S |
| Session/tab persistence across restart | Beekeeper, DataGrip | Browser (local storage only for history) | **M** |
| Dirty-state guards on close / tab close | DataGrip | most | **M** |
| Theming + density + font size | Beekeeper ("great dark theme"), DataGrip, TablePlus | most | **M** |
| Telemetry **opt-in** with visible toggle | Redis Insight (telemetry section) | most (silent) | **M** |
| Read-only / access-mode toggle | Neo4j Browser, DataGrip | most | **M** |
| Multi-database + multi-tenant switching | Neo4j Browser, Memgraph (Ent), ArangoDB | Kuzu, Ratel | **M** |
| NL→query assistant that lands in the editor (never auto-runs) | Memgraph GraphChat, Redis Copilot, Studio 3T AI Helper | — | S |
| Plugins/extensions from the UI | Neo4j Desktop 2, DBeaver, Redis Insight | most | S |
| ERD / model diff between two databases | pgAdmin (schema diff), Studio 3T (compare) | nobody in graphs | **D** |
| Live-query / subscription stream view in the query pane | Surrealist | — | **D** |

---

## 14. The 20 non-negotiable features for a graph + data desktop client in 2026

1. **Multi-connection manager with folders, colour tags, duplicate, and search** — persisted, encrypted at rest, importable/exportable.
2. **SSH tunnel + TLS/client-cert + proxy auth as first-class connection fields**, with a *test connection* that returns an actionable diagnosis (DNS vs TLS vs auth vs protocol-version).
3. **Tabbed, per-connection workspaces** that survive app restart, restore scroll/cursor/selection, and prompt on unsaved work.
4. **Frame-stream REPL results as an option** (Neo4j's model) — because some work really is sequential.
5. **Monaco/CodeMirror-class editor** with schema-aware completion, linting, formatting, multi-cursor, and parameter interpolation.
6. **Query history with full-text search**, persisted locally, scoped per connection *and* globally, with pin/star and "save to query library".
7. **Saved query library**: folders, drag-reorder, tags, export/import as files, one-click run vs. load-into-editor.
8. **Command palette (`Ctrl/Cmd+K`)** that indexes every action, every saved view, every table/label, and every recent query — and doubles as the shortcut reference.
9. **Schema explorer with counts**: labels/edge types/property keys with per-label node counts, per-type edge counts, and (for records) tables/columns/types — plus indexes and constraints, each clickable to run a sample query.
10. **Graph canvas with ≥3 layouts** (force-directed, hierarchical, concentric/grid), an explicit **depth** control, an explicit **node limit** defaulting low (250), a visible "showing N of M" counter, and a **load more / load full** affordance with a warning.
11. **Styling rules engine**: colour/size/icon/caption by label, by property, by degree — saved as a **reusable, text-based style artefact** that can be committed to source control.
12. **Expand-on-click, hide/dismiss, select-related, invert, fit-to-selection, and shortest path between two selections.**
13. **Result-mode switching on the same result set** — graph ⇄ table ⇄ JSON ⇄ raw — without losing selection, scroll position, or sort.
14. **Virtualised streaming grid** with inline edit, multi-select, batch commit, per-cell detail inspector, and JSON/CBOR payload viewer.
15. **EXPLAIN/PROFILE rendered as an interactive plan** — boxes with rows/estimated-vs-actual, expandable, clickable to highlight the corresponding part of the query text.
16. **Import wizard** (CSV/JSON/JSONL, plus GraphML/Parquet where feasible) with a column→label/type/property mapping step, a dry-run preview, streaming progress, and a downloadable per-row error report.
17. **Export**: current view as PNG/SVG, current result as CSV/JSON/JSONL, whole graph/view as GraphML.
18. **Monitoring surface**: slow-query log (sortable by duration, frequency, and last seen), plus a live metrics strip (ops/s, latency p50/p95, memory, connections).
19. **Settings**: light/dark/system theme, UI density, editor font + size, keybinding remapping with conflict detection, and **telemetry opt-in that defaults to off and is visible in the nav**.
20. **Read-only / safe mode** toggle, per-connection, that also blocks write-capable client-side commands — plus a distinct visual treatment (e.g. an amber rail) when a connection is production.

---

## 15. The 10 most common UX failures in this category

1. **The result set is coupled to the projection.** Cosmos DB only draws a graph when the query returns vertices; return a path and you get nothing. *Fix: graph-ify any result containing nodes, edges, or paths.*
2. **Silent truncation.** Thousands of clients render the first N rows/nodes with no counter and no "load more". *Fix: always show `N of M`, always offer continuation.*
3. **The UI freezes while data arrives.** DBeaver (JVM/GC), pgAdmin 4 ("slow half a decade ago and still slow"), Compass (unresponsive at ~4.4M docs), Neo4j Browser ("freezing when running heavy scripts"). *Fix: engine off the UI thread, bounded channel with backpressure, spill-to-disk, virtualised grid, cancellable every query.*
4. **Metadata explosion.** Expanding a tree node triggers a full metadata crawl, so the tree lags. *Fix: DataGrip's "introspection by levels" — a depth setting per datasource.*
5. **Schema editing as a destructive text blob.** Ratel's schema page: paste text, then *update / replace / drop data*. *Fix: structured editor, diff preview, validation, confirm-by-typing-the-name.*
6. **Graphs that become hairballs with no exit.** No layout choice, no filtering by label, no aggregation, no "collapse supernodes". *Fix: default to level-of-detail + community/supernode collapse; make the legend a filter.*
7. **Settings as a modal dumping ground.** DBeaver is the archetype: hundreds of pages, no search, no reset, no per-connection override. *Fix: settings searchable, per-workspace overrides, and a small set of high-traffic settings promoted to the toolbar.*
8. **Lost work on close.** Unsaved query text, unsaved parameter changes, unsaved grid edits — silently discarded. *Fix: dirty-state guards, autosaved drafts, recovery on relaunch.*
9. **Connection failures with no diagnosis.** "Unable to connect." *Fix: staged connectivity check with the failing stage named, and a copyable diagnostic bundle.*
10. **Hidden state and no history.** Jupyter-based consoles (Neptune Workbench) let you run cells out of order against a mutated kernel; browsers keep history in local storage that a cache clear destroys. *Fix: explicit session model, server-side or app-side persisted history, and a visible "what has run in this session" log.*

**Bonus (11th, specific to graph products):** *feature gating that isn't discoverable*. Bloom's Scenes/Sharing/RBAC are Enterprise-only and users hit a licence prompt mid-workflow with no prior warning. If Vanta Studio has tiers, mark gated affordances **before** the user invests effort, not after.

---

## 16. Best-in-class examples, with URLs

**Neo4j Bloom — the exploration benchmark.** Perspective as a business view (categorization + property visibility + styling + search phrases); proactive pattern builder with `(any)` wildcards; Slicer timeline playback; scenes with autosave and read-only sharing; three-file CSV export with per-property toggles; deep links.
→ https://neo4j.com/docs/bloom-user-guide/current/ · [Perspectives](https://neo4j.com/docs/bloom-user-guide/current/bloom-perspectives/bloom-perspectives/) · [Pattern search](https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/graph-pattern-search/) · [Slicer](https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/slicer/) · [Scenes & export](https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/export-data/) · [Deep links](https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/deep-links/) · [Shortcuts](https://neo4j.com/docs/bloom-user-guide/current/bloom-appendix/bloom-appendix/)

**SurrealDB Studio / Surrealist — the workflow benchmark.** Command palette with recent searches that doubles as the shortcut list; connection templates; always-available sandbox; live-query inbox inside the query view; functions/models/docs as peer views.
→ https://surrealdb.com/studio · https://github.com/surrealdb/surrealist · [Surrealist 2.0 announcement](https://surrealdb.com/blog/surrealist-2-0)

**ArangoDB graph viewer — the control-panel benchmark.** Explicit depth (2) + limit (250) + layout choice with scale guidance; colour/size by attribute; edge direction + line style; live node/edge counts and load time in the footer; right-click-to-create in the canvas.
→ https://docs.arango.ai/arangodb/stable/components/web-interface/graphs/

**Kùzu Explorer — the hybrid-result benchmark.** One result, three renderers (graph/table/JSON); schema panel; bundled datasets; WASM mode.
→ https://kuzudb.github.io/docs/visualization/kuzu-explorer/ · https://github.com/kuzudb/explorer

**Memgraph Lab — the configuration-as-artefact benchmark.** Graph Style Script as a shareable styling artefact; visual data-model editor; feature matrix by deployment mode; GraphChat that lands queries in the editor.
→ https://memgraph.com/docs/memgraph-lab/features · https://memgraph.com/lab

**TigerGraph GraphStudio — the lifecycle-IA benchmark.** Numbered stages: Design Schema → Load Data → Explore → Build Patterns (drag-and-drop) → Write Queries (with validation).
→ https://www.tigergraph.com/docs/gui/current/graphstudio/overview

**Studio 3T — the explain UX benchmark.** Aggregation editor with per-stage input/output inspection; Query Profiler; Query Code translation; schema explorer with distributions; collection compare; task scheduler.
→ https://studio3t.com/desktop-ide/

**DataGrip — the introspection benchmark.** Introspection by levels; editable SELECT results; AI chat with DB-object context.
→ https://www.jetbrains.com/datagrip/features/ · [2025.2](https://www.jetbrains.com/datagrip/whatsnew/2025-2/)

**MongoDB Compass — the schemaless-schema benchmark.** Schema tab with filterable sampling; visual explain; live Performance tab with kill-operation.
→ https://www.mongodb.com/docs/compass/schema/

**Redis Insight — the many-small-objects benchmark.** Auto-discovery, prefix-grouped key tree, per-type editors, Slow Log, bulk actions.
→ https://redis.io/docs/latest/develop/tools/insight/

**Neo4j Desktop 2 — the local-orchestration benchmark.** Multiple DBMS instances, multiple simultaneous windows, Aura API discovery, Import/Query/Bloom/Dashboards over one connection.
→ https://neo4j.com/docs/desktop/current/

### 16.1 What DBeaver gets *wrong* (the anti-pattern list)

| DBeaver behaviour | The failure | The fix Vanta Studio should ship |
|---|---|---|
| JVM + Eclipse + JDBC in one heap | GC pauses freeze the UI on large results | Rust engine off-thread, bounded channel, spill-to-disk, GPU grid |
| 200-row default fetch | "fast" first query masks a full scan; row counts are expensive | show *estimated* vs *streamed* counts distinctly; never imply completeness |
| Generic Eclipse form editors for everything | every entity/property edit looks the same and none feel designed | purpose-built inspectors per entity kind (node / edge / record / index) |
| Navigator re-queries metadata on expand | tree stalls and scroll jank | introspection-by-levels + cached, cancellable metadata |
| Kitchen-sink adapter breadth | no opinionated happy path; new users are lost | one excellent default path per engine, breadth behind "more engines" |
| Modal-heavy, unsearchable settings | users cannot find or reset anything | searchable settings, per-workspace overrides, 8 promoted toolbar controls |

---

## 17. Implications for Vanta Studio (concrete IA proposal)

**Top-level shell**

```
┌ titlebar: [⌘K Search]  [connection chip ▾]  [database chip ▾]  [read-only badge]  [metrics strip] ┐
├ rail ┬ sidebar (per-workspace, collapsible) ┬ main area (tabs)                                     ┤
│      │                                     │                                                      │
│ Q    │ ▾ Saved queries                       │  ┌ Query tab ──────────────────────────────────────┐ │
│ G    │   ★ Customer churn                  │  │ [editor: Monaco + IQL lint + params chip]      │ │
│ S    │ ▾ History (searchable)              │  ├ [Run ▸] [Explain] [Profile] [Format] [Save]    │ │
│ D    │ ▾ Schema                            │  ├ result-mode: Graph | Table | JSON | Raw | Plan  │ │
│ I    │   ● Person (1.2M)                   │  │  <shared selection state across modes>          │ │
│ M    │   ● Company (48k)                   │  │  footer: 250 of 1.2M nodes · 62ms · 8.4k rows   │ │
│ ⚙    │   → WORKS_AT (3.1M)                 │  └──────────────────────────────────────────────────┘ │
│      │   #{email} #index                 │  ┌ Graph tab (scenes) ───────────────────────────┐   │
└──────┴─────────────────────────────────────┴──────────────────────────────────────────────────┘
```

Rail = **Query / Graph / Schema / Data / Import / Monitor / Settings**. Rationale: TigerGraph proves lifecycle nav works; Neo4j Desktop 2 proves *tools over one connection* works; Beekeeper proves that splitting connect from work is right.

**Five decisions that create the product's identity**

1. **One result, five renderers, preserved state.** Implement `ResultSet` as an immutable handle + a view-state object (selection IDs, sort, scroll anchor, filters) that all renderers read. This is the single thing no competitor does and it maps exactly onto "hybrid engine."
2. **Perspective-for-Vanta.** Adapt Bloom's Perspective to a hybrid model: a *Perspective* declares which **node labels + edge types + record tables** are in scope, which properties are visible/typed, the styling rules, and the **saved IQL phrases** with parameter slots. Persist as a **JSON file in the repo** so it can be versioned, reviewed, and diffed — this beats Bloom's opaque per-scene blobs and Memgraph's GSS in reviewability, while keeping GSS's portability.
3. **Stage-by-stage traversal inspector.** Take Studio 3T's aggregation-editor idea to IQL: for a multi-hop pattern, show the intermediate cardinality and a sample of the working set **after each hop**. This is the "explain" UX the graph world has never had, and it directly addresses the #1 graph performance mystery ("why is my 4-hop query slow").
4. **Advisors panel.** Copy Supabase: ranked, actionable diagnostics — unbounded fan-out on label X, missing index for property Y, orphan node count, missing constraint, supernode detected (degree > p99), record table with 0 graph edges. Each item has a one-click fix preview.
5. **Budget-honest canvas.** Default depth 2 / 250 nodes / aggregated supernodes, with a persistent counter, a "load more", and a hard warning before "load full". Show layout time and render time separately in the footer (ArangoDB's instinct, extended).

**What to deliberately *not* copy**
- Browser's frame-stream as the *only* result model (keep as an optional mode).
- Browser's connection bar (three dropdowns is not a connection manager).
- Ratel's text-blob schema editor.
- Cosmos's projection-coupled graph rendering.
- DBeaver's kitchen-sink settings.
- Bloom's ID-based scene storage — reference entities by **stable business keys**, and degrade gracefully when a key disappears rather than silently corrupting the view.

---

## 18. Sources

**Neo4j**
- Neo4j Browser — Visual tour: https://neo4j.com/docs/browser/visual-tour/
- Neo4j Browser — Command reference: https://neo4j.com/docs/browser/reference-commands/
- Neo4j Browser — docs home: https://neo4j.com/docs/browser/
- Neo4j Browser — product entry: https://browser.neo4j.io/
- Neo4j Browser — repository + closed-source notice: https://github.com/neo4j/neo4j-browser
- Neo4j Browser — open issues: https://github.com/neo4j/neo4j-browser/issues
- Neo4j Browser rewrite changelog ("Upcoming changes to Neo4j Browser"): https://neo4j-aura.canny.io/changelog/upcoming-changes-to-neo4j-browser
- Neo4j Browser — query parameters: https://neo4j.com/docs/browser/operations/query-parameters/
- Neo4j Bloom — user guide: https://neo4j.com/docs/bloom-user-guide/current/
- Neo4j Bloom — Perspectives: https://neo4j.com/docs/bloom-user-guide/current/bloom-perspectives/bloom-perspectives/
- Neo4j Bloom — Database scans: https://neo4j.com/docs/bloom-user-guide/current/bloom-perspectives/database-scans/
- Neo4j Bloom — Graph pattern search: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/graph-pattern-search/
- Neo4j Bloom — Slicer: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/slicer/
- Neo4j Bloom — Scenes and sharing data: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/export-data/
- Neo4j Bloom — Deep links: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/deep-links/
- Neo4j Bloom — Default actions and shortcuts: https://neo4j.com/docs/bloom-user-guide/current/bloom-appendix/bloom-appendix/
- Neo4j Bloom — Search phrases: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/search-phrases-advanced/
- Neo4j Bloom — GDS integration: https://neo4j.com/docs/bloom-user-guide/current/bloom-tutorial/gds-integration/
- Neo4j Bloom — FAQ: https://neo4j.com/product/bloom-faq/
- Neo4j Desktop 2 — docs: https://neo4j.com/docs/desktop/current/
- Neo4j Desktop 2 v2.2.0 changelog: https://neo4j-aura.canny.io/changelog/neo4j-desktop-2-v220
- Neo4j Desktop 2.0 announcement coverage: https://collabnix.com/neo4j/2025/06/11/neo4j-desktop-2-0-reimagines-the-local-developer-experience/
- Neo4j — graph visualisation tools round-up: https://neo4j.com/blog/graph-visualization/neo4j-graph-visualization-tools/
- Neo4j — pricing: https://neo4j.com/pricing/
- Community — Browser freezing on heavy scripts: https://community.neo4j.com/t/neo4j-browser-freezing-when-running-heavy-scripts-anyone-else/76418
- Community — Browser on Windows terribly slow: https://community.neo4j.com/t/neo4j-browser-on-windows-terribly-slow/67848
- Community — How is Bloom priced?: https://community.neo4j.com/t/how-is-bloom-priced/59947
- Community — Bloom licence required: https://community.neo4j.com/t/require-neo4j-bloom-license/75453
- Reddit — Neo4j downsides: https://www.reddit.com/r/Neo4j/comments/tms8g1/downsides_of_graph_databases/
- Fluree — Neo4j limitations: https://flur.ee/blog/neo4j-limitations

**Memgraph**
- Memgraph Lab — features matrix: https://memgraph.com/docs/memgraph-lab/features
- Memgraph Lab — docs home: https://memgraph.com/docs/memgraph-lab
- Memgraph Lab — product: https://memgraph.com/lab
- Memgraph Lab — features source (mdx): https://github.com/memgraph/documentation/blob/main/pages/memgraph-lab/features.mdx
- Memgraph Lab 3.0 write-up: https://www.plushcap.com/content/memgraph/blog/memgraph-memgraph-lab-30-whats-changed-and-whats-next
- Memgraph Lab 101 write-up: https://www.plushcap.com/content/memgraph/blog/memgraph-memgraph-lab-101-simplify-graph-data-exploration-with-visualization-and-querying

**FalkorDB / Redis**
- Redis Insight docs: https://redis.io/docs/latest/develop/tools/insight/
- Redis Insight repository: https://github.com/redisinsight/redisinsight/
- Redis Insight — Copilot FAQ: https://redis.io/docs/latest/develop/tools/insight/copilot-faq

**ArangoDB**
- Web interface — Graphs: https://docs.arango.ai/arangodb/stable/components/web-interface/graphs/
- Web interface — overview: https://docs.arango.ai/arangodb/stable/components/web-interface/
- Aardvark Web UI architecture: https://deepwiki.com/arangodb/arangodb/5.1-aardvark-web-ui
- ArangoDB 3.11 release (web UI changes): https://arango.ai/news/arangodb-boosts-performance-and-usability-across-search-graph-and-analytics-with-release-of-arangodb-3-11/

**SurrealDB**
- Surrealist → Studio notice + repo: https://github.com/surrealdb/surrealist
- SurrealDB Studio: https://surrealdb.com/studio
- Introducing Surrealist 2.0: https://surrealdb.com/blog/surrealist-2-0
- What's new in Surrealist 2.1: https://surrealdb.com/blog/whats-new-in-surrealist-2-1
- Surrealist core features (DeepWiki): https://deepwiki.com/surrealdb/surrealist/3-core-features
- SurrealDB graph traversal docs: https://surrealdb.com/docs/learn/data-models/graph/graph-traversal
- SurrealDB docs index (llms.txt): https://surrealdb.com/docs/llms.txt

**Kùzu**
- Kuzu Explorer docs: https://kuzudb.github.io/docs/visualization/kuzu-explorer/
- Kuzu Explorer repo: https://github.com/kuzudb/explorer
- Kuzu Explorer VS Code extension: https://marketplace.visualstudio.com/items?itemName=gaintlabs.kuzu-explorer
- Kuzu Cypher intro: https://kuzudb.github.io/docs/get-started/cypher-intro/

**Dgraph**
- Ratel UI docs: https://docs.dgraph.io/ratel/
- Ratel connection: https://docs.dgraph.io/ratel/connection
- Ratel console: https://docs.dgraph.io/ratel/console
- Ratel schema: https://docs.dgraph.io/ratel/schema
- Ratel repo: https://github.com/dgraph-io/ratel
- Ratel architecture (DeepWiki): https://deepwiki.com/dgraph-io/ratel

**TigerGraph**
- GraphStudio overview: https://www.tigergraph.com/docs/gui/current/graphstudio/overview
- GraphStudio product page: https://www.tigergraph.com/graphstudio/
- Graph Guru 39 (GraphStudio/Admin deep dive): https://info.tigergraph.com/hubfs/Graph%20Gurus/Graph%20Guru%2039%20-%20TigerGraph%203.0%20-%20GraphStudio%20and%20Admin%20Portal%20in%20Depth%20.pdf

**Cloud consoles**
- Cosmos DB Data Explorer: https://learn.microsoft.com/en-us/azure/cosmos-db/data-explorer
- Cosmos DB Gremlin overview: https://learn.microsoft.com/en-us/azure/cosmos-db/gremlin/overview
- Cosmos DB Gremlin support/differences: https://github.com/diberry/azure-databases-docs/blob/main/articles/cosmos-db/gremlin/support.md
- gdotv — Data Explorer vs gdotv comparison: https://gdotv.com/blog/azure-cosmos-db-data-explorer-vs-gdotv/

**General DB clients**
- DBeaver docs: https://dbeaver.com/docs/dbeaver/
- DBeaver — why Java clients get heavy on big data: https://sqlly.app/blog/dbeaver-slow-large-results
- DBeaver — navigator slow/stuck issue: https://github.com/dbeaver/dbeaver/issues/39861
- DBeaver — macOS UI lag issue: https://github.com/dbeaver/dbeaver/issues/7777
- Reddit — DBeaver way too slow: https://www.reddit.com/r/dbeaver/comments/1d8pv64/dbeaver_way_too_slow/
- Reddit — Why DBeaver is very slow: https://www.reddit.com/r/dbeaver/comments/1b0ccql/why_dbeaver_is_very_slow/
- HN — DBeaver startup/performance thread: https://news.ycombinator.com/item?id=25123849
- DataGrip features: https://www.jetbrains.com/datagrip/features/
- DataGrip 2025.2 what's new: https://www.jetbrains.com/datagrip/whatsnew/2025-2/
- DataGrip 2025.2 blog: https://blog.jetbrains.com/datagrip/2025/07/29/datagrip-2025-2-database-object-context-in-the-ai-chat-introspection-by-levels-for-postgresql-and-ms-sql-server-and-more/
- DataGrip turns 10 (hidden gems): https://blog.jetbrains.com/datagrip/2025/12/16/datagrip-turns-10-hidden-gems-of-datagrip/
- TablePlus: https://tableplus.com/
- TablePlus review (limits): https://codewithsql.com/sql-tools/tableplus
- Beekeeper Studio repo + UX philosophy: https://github.com/beekeeper-studio/beekeeper-studio
- Beekeeper Studio supported DBs: https://docs.beekeeperstudio.io/
- Studio 3T Desktop IDE: https://studio3t.com/desktop-ide/
- Studio 3T repo mirror: https://github.com/Studio-3T-MongoDB/Studio-3T
- MongoDB Compass schema analysis: https://www.mongodb.com/docs/compass/schema/
- MongoDB Compass performance tab: https://www.mongodb.com/docs/compass/performance/
- Compass — unresponsive on large collections: https://www.mongodb.com/community/forums/t/mongodb-compass-ui-unresponsive-when-a-collection-size-is-more-than-30mb/206563
- Stack Overflow — Compass slow fetching documents: https://stackoverflow.com/questions/76454976/mongodb-compass-slow-fetching-documents-but-fast-query-time
- pgAdmin features: https://pgadmin.org/features/
- Reddit — Is pgAdmin 4 slow and clunky: https://www.reddit.com/r/PostgreSQL/comments/13i6ijg/is_pg_admin_4_slow_and_clunky_or_is_it_my_pc/
- Stack Overflow — Why is pgAdmin 4 so slow: https://stackoverflow.com/questions/62186945/why-pgadmin-4-is-so-slow
- pgAdmin issue — slows down after days: https://github.com/pgadmin-org/pgadmin4/issues/5923
- Supabase Studio (local dev): https://supabase.com/docs/guides/local-development/studio
- ClickHouse SQL Console (embedded): https://clickhouse.com/docs/concepts/features/interfaces/sql-console
- ClickHouse SQL console (Cloud features): https://clickhouse.com/docs/products/cloud/features/sql-console-features/sql-console
- HeidiSQL: https://www.heidisql.com/
- Navicat: https://www.navicat.com/

**Visualisation libraries**
- Sigma.js: https://www.sigmajs.org/
- Cytoscape.js vs vis-network vs Sigma.js (2026): https://www.pkgpulse.com/guides/cytoscape-vs-vis-network-vs-sigma-graph-visualization-2026
- Self-hosted graph libraries comparison: https://www.pistack.xyz/posts/2026-06-09-self-hosted-graph-network-visualization-cytoscapejs-g6-visnetwork-forcegraph/
- Cosmograph — library comparison: https://cosmograph.app/library/compare/
- Cytoscape.js performance optimisation: https://deepwiki.com/cytoscape/cytoscape.js/8-performance-optimization
- Graph visualisation efficiency of web-based libraries (peer-reviewed): https://link.springer.com/article/10.1186/s42492-025-00193-y
- react-force-graph: https://github.com/vasturiano/react-force-graph
- NeoDash: https://github.com/neo4j-labs/neodash
- ipysigma: https://github.com/medialab/ipysigma
