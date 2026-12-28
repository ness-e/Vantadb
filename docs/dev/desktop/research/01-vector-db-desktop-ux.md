---
title: Vector Database Desktop UX — Competitive Teardown
kind: research
status: active
description: "Teardown of 13 vector-database GUIs (Attu, Qdrant, Weaviate, Chroma, Pinecone, LanceDB, Vespa, Atlas, Kibana, Redis Insight, Typesense, Supabase) plus the OSS vector-explorer ecosystem: navigation models, collection and record browsing, search playgrounds, bulk import, monitoring, and the gaps worth exploiting"
tags: [research, desktop, ux, information-architecture, vector-search]
---
# Vector DB GUIs: Information Architecture, UX and Feature Set

> Research input for the Vanta Studio redesign (Tauri desktop app over a hybrid engine:
> vector + BM25 + graph relations + memory records + collections/namespaces).
> Compiled 2026-10-29. Every claim below is tied to a product surface that was actually
> inspected; source URLs are listed at the end. Where a claim is an inference from an
> *absence* in that product's documentation, it is marked **(inferred)**.

---

## 0. Method and scope

Products inspected: Attu 3.0 (Milvus/Zilliz), Qdrant Web UI + Qdrant Cloud, Weaviate Cloud
Console (Explorer + Collections tool), Chroma (Cloud console + `chroma browse` CLI),
Pinecone console, LanceDB / LanceDB Enterprise, Vespa Cloud console, MongoDB Atlas Vector
Search, pgvector surfaces (Supabase Studio, pgAdmin), Redis Insight, Elastic Kibana,
Typesense Dashboard, Meilisearch UI, and OSS Chroma/Qdrant explorers.

Sources used: official docs pages, product pages, public GitHub repos **and their issue
trackers** (issue titles are the single best evidence of UX failure modes — they are
written by users, not marketing), and HN comment threads.

---

## 1. Per-product teardown

### 1.1 Attu 3.0 — the reference implementation (Milvus / Zilliz Cloud)

This is the most feature-complete vector-DB admin GUI in existence and the closest analogue
to Vanta Studio. Apache-2.0, shipped as web app (Docker/K8s/standalone Node server) **and**
as a desktop app (macOS `.dmg`, Linux `.AppImage`/`.deb`, Windows `.exe`).

**Primary navigation model.** A persistent left sidebar holds the **connection/cluster list**,
not the resource tree. "Add, edit, and switch between connections in the sidebar. Each
cluster has its own dedicated workspace with independent monitoring, agent sessions, and
preferences." Within a connection the top-level sections are: Databases, Collections,
Vector Search, Cluster Overview/Monitoring, Backup & Restore, REST API Playground, RBAC
(Users/Roles), Resource Groups, Slow Requests, Configuration & Environment, Task Queue,
Audit Logs, AI Agent.

Key IA lesson: **connection is a first-class object with its own workspace state**, not a
modal you pass through once. Dev/staging/prod are "side by side" by design.

**Collection management.** Create Collection wizard; per-collection tabs include Schema,
Data, and (from Alibaba Cloud's Attu guide) a Vector Search tab. The Schema tab is where
indexes are created per field ("On the Schema tab, create an index for the required
fields"), and v3 adds **schema evolution** — add/remove supported fields, edit
descriptions, manage Function Fields and analyzers/dictionaries as reusable file resources.

**Lifecycle vocabulary that Vanta should copy verbatim:** `Load` / `Release` / `Drop`.
Load = bring into memory, Release = unload but retain on disk ("data is retained on disk,
but you cannot search the collection until it is loaded again"), Drop = permanent,
irreversible. This is a three-way distinction most GUIs flatten into a single delete, and
users get burned by it.

**Data explorer.** Databases and collections browser, inline cell editing, "smart filters,
syntax highlighting, complete data viewing", and import/export in **CSV, JSON and Parquet**.
v3 adds chunked import of large files and full-collection export.

**Vector search.** A dedicated tab per collection: paste/provide a target vector, configure
search parameters, run. Filter expressions are entered as an **expression string** via a
filter icon in the toolbar rather than a visual builder. v3 adds configurable embedding
providers so you can type *text* and have it vectorized (OpenAI, Cohere, Jina, VoyageAI) —
i.e. the GUI owns the query-embedding step, not the user's notebook.

**Search & analytics (v3).** Query and Search **aggregations**, group and order results,
paginate large result sets, **Function Score reranking**, MinHash/LSH near-duplicate
detection from raw text.

**Monitoring.** Real-time cluster health, Prometheus metrics dashboard with **16+ metrics**,
interactive **topology visualization**, slow-request analysis, segment query inspection,
node/segment/task monitoring, task queue for background import/export/backup/copy jobs.

**Ops surfaces.** Full + incremental backup to S3/MinIO/GCS/Azure Blob, download as ZIP,
restore from uploaded archive; RBAC with users, roles, privilege groups; resource groups;
runtime config + env var viewer; audit logs with `ATTU_AUDIT_RETENTION_DAYS` (default 90).

**AI agent.** Chat-driven management with "50+ tools": create collections, run queries,
manage users, analyze performance. Providers: OpenAI, Anthropic, DeepSeek, Gemini,
OpenRouter, custom endpoints. Conversations persist in Attu's SQLite DB.

**Connection/auth patterns.** Connect dialog takes database + username + password; env vars
`MILVUS_ADDRESS`, `MILVUS_NAME`, `MILVUS_DATABASE` pre-seed a default connection for
co-deployed deployments. `MILVUS_GRPC_TIMEOUT` (15000 ms) and `LOG_LEVEL` are operator
knobs. App state (connections, agent conversations, preferences) lives in SQLite at
`/data/attu.db` — a desktop-friendly pattern, directly transferable to Tauri.

**Known failure modes** (from its own issue tracker, see §4): missing horizontal scrollbar
in the data grid, "Collection properties display missing", TCP connections to Milvus growing
unbounded with TLS, heavy idle CPU ("Attu后台偷跑占用大量CPU"), raw JS errors surfaced as
`Cannot read properties of undefined (reading 'success')`, incomplete collection export,
Windows installer falsely reporting "Attu cannot be closed" during upgrade, Prometheus URL
path discarded (breaks VictoriaMetrics), metrics page aggregating all clusters instead of
the selected one. And the loudest structural complaint: **"Are there plans to open-source
Attu again?"** — i.e. the reference GUI is now closed source.

**UX details worth stealing.** Per-cluster isolated preferences; embedding-provider picker
inline in search; test-data import as a first-class button on the collection row;
load/release as distinct states with distinct affordances; task queue as an explicit
surface for every long-running op.

---

### 1.2 Qdrant Web UI / Qdrant Cloud console

Self-hosted, served by Qdrant itself at `http://host:6333/dashboard`; explicitly positioned
as "similar to Kibana for Elasticsearch, but does not require any additional services".

**Navigation.** Deliberately thin: **Collections**, **Console**, **Tutorial** (deep-linkable
at `#/tutorial`). Cloud console (`cloud.qdrant.io`) is a separate product for cluster
lifecycle/billing; the Web UI is the data plane.

**Collections page.** Card/list of collections with a **search input** and **pagination**,
plus snapshot upload per collection. Two long-running issues: search state is lost on
refresh and page numbers don't work while a search filter is active; the page "unexpectedly
breaks when searching" while typing. Page size is not configurable (repeated feature
requests for "Configurable Pagination Size" / "Custom Page Size of Collections View").
"Show the alias of a collection" is still an open request — aliases are invisible.

**Collection detail.** Tabs include Overview, Points, **Visualize**, **Graph**, Cluster,
Snapshots. Points view shows a point card with id, payload and vector; the **similarity
score is not shown in the point card** ("please add option to show the similarity score in
the Point Card whenever available") — a striking gap for a search product.

**Vector visualisation — the standout feature.** A 2D scatter plot produced by running
**t-SNE or UMAP** dimensionality reduction in-browser over sampled points, with point
selection, colour coding via `color_by` (including nested payload paths) and filtering.
Issue history shows how hard this is: multi-vector collections fail when vector counts
differ across documents, `color_by` assigns identical colours to all categories for nested
paths, "Points disappear after running in Visualize", errors from the distance-matrix API,
and a proposal to move t-SNE to WASM.

**Graph view.** Force-directed network of vector-similarity relationships with dynamic node
expansion and point inspection — i.e. an ego-network explorer over kNN edges. This is the
closest thing in the market to a graph-native browse experience, and it is *derived* from
vector similarity, not from stored relations.

**Console.** Raw REST editor with autocomplete; the primary path for anything the UI doesn't
model (e.g. creating a collection was, for a long time, only possible via Console — "please
add option to create collection from UI").

**Snapshots.** Upload/download per collection, with known bugs where the operation is sent
without the API key (fails on secured clusters) and names with dots are rejected.

**UX details worth stealing.** The Visualize tab as a first-class top-level tab (not a
buried "advanced" item); `color_by` on an arbitrary payload path; deep-linkable tabs; a
built-in tutorial route; self-hosted-by-default posture.

---

### 1.3 Weaviate Cloud Console — Explorer + Collections

**Navigation.** Cloud console left sidebar is built around a **CLUSTER selector** ("click the
`+` button next to the CLUSTER label … to create a new cluster") followed by tools:
**Collections**, **Explorer**, **Query Agent**. Explorer is scoped to one cluster, then one
collection.

**Explorer — the best search playground in the category.** Five explicit modes, presented as
a single segmented control above the results:

| Mode | Behaviour |
|---|---|
| Browse | page-by-page listing of raw objects |
| Hybrid | keyword + vector blended in one search |
| Semantic | rank by meaning, from text **or** a raw vector |
| Keyword | BM25 relevance |
| Aggregate | metric over the collection instead of objects |

Copy-worthy specifics:

- **Hybrid exposes the alpha slider** ("Keyword ↔ vector balance") starting at 0.5, with a
  link to the parameter docs. Hybrid is not a hidden boolean — it is a visible, tunable axis.
- **`in:` selector** restricts which properties are searched (both Hybrid and Keyword).
  Keyword reads every property by default.
- **Aggregate reads as a sentence**: "Show *metric* of *target* grouped by *property*", with
  Count/Min/Max/Mean/Median/Mode/Sum, then a **Calculate** button. This is the single best
  example of progressive disclosure of a query DSL anywhere in this research.
- **Vectors are shown by name and dimension count**, collapsed; expanding reveals *part* of
  the vector, with a **copy full vector** button. Named-vector awareness is built in.
- Hover a property name → tooltip with its type. Metadata vs vectors are **colour-coded
  property groups** that expand on click.
- Pagination at the bottom with a **per-page dropdown that also shows total object count**, and
  a refresh button pinned at the top.
- **Filters exist in every mode** ("Add condition" → "Apply"), but **sorting only in Browse**
  ("Filter & Sort"), because search modes order by relevance. Correct and honest.
- **Inference keys are prompted inline, per search, never stored**: "the key is used for this
  search only and never stored". Excellent trust pattern for a local-first desktop app.
- Result hover reveals exactly two actions: **Find similar** and **Show JSON**. Find similar
  is the pivot primitive: from any result, move to its neighbourhood.

**Collections tool.** "New Collection" forks into: sample collection, **upload CSV / Excel /
PDF**, or custom config. CSV import maps columns to properties, sets per-property types and
descriptions, and lets you choose **which properties get vectorized**. Custom config exposes
multi-tenancy toggle, default vectorizer + model config, "Vectorize collection name" toggle,
nested object sub-properties.

**Validation is strict and visible**: collection names must begin with a capital letter,
letters/numbers/underscores only; property names must begin lowercase. (Contrast with Qdrant,
where naming rules surface as opaque errors.)

**Strategic note.** Weaviate **removed its Query tool on 2026-09-14** and replaced it with
Explorer, explicitly to cover "keyword, semantic, and hybrid search, aggregations, filters,
and inference keys" without writing a query. The industry is converging on
*one playground that can express every retrieval mode*, not separate tools per mode.

---

### 1.4 Chroma (Cloud console + `chroma browse`)

Chroma's official inspection surface is a **terminal UI**, and it is thoughtfully designed:

- `chroma browse <collection>` with `--local`, `--host`, `--path` (spawns a local server on an
  available port), `--db`, `--theme light|dark`.
- Theme is persisted to `~/.chroma/config.json` — "you only need to provide this argument
  once". Small, correct detail: **terminal theme is a stored preference, not a per-invocation flag**.
- Main view is a **table of record IDs, documents, metadata**; arrow-key navigation; `Return`
  expands a cell; **100 records loaded initially, next batch loads on scroll** (virtualised
  paging in a TUI).
- `s` opens a query editor that submits `get()` queries; `e` enters edit mode; `space` toggles
  the metadata operator; `c` clears; `Esc` backs out. The editor **persists edits after submit**.
- Cloud DB is chosen from a prompt driven by the active CLI **profile**.

Despite this, there is **no official browser GUI**: the Chroma repo carries a feature request
titled "Chroma administration - CLI and/or GUI". The vacuum is filled by third parties
(`chromadb-admin`, ChromaUI, ChromaDB Dashboard, phpMyChroma), which universally ship
collection CRUD + metadata filtering + light/dark toggle and little else.

**Lesson:** the Chroma keyboard grammar (single-letter verbs, persistent form state,
incremental loading on scroll) is the best available template if Vanta Studio wants a
**command/keyboard-first** mode rather than a mouse-first admin panel.

---

### 1.5 Pinecone console

Console lives at `app.pinecone.io`; the documented object model is
project → index → namespace → record, with the 2026-07 API reshaping `describe_index` around
`deployment`, `read_capacity` and a **`schema` object** (dense/sparse vector fields now carry
`dimension`/`metric` themselves).

Documented console/control-plane surface: index creation with naming rules, cloud/region,
similarity metric, hosted embedding models; `deletion_protection: "disabled"|"enabled"`
(an explicit, per-index safety switch); free-form **`tags`** for environment attribution;
per-index `status.ready` / `status.state`.

**The gap:** Pinecone's full documentation index (41 KB of `llms.txt`, hundreds of pages)
contains **no page describing a data browser or point inspector**. Marketing claims "explore
your data … from a clean, fast console", but every read/write/data-plane operation is
documented as SDK or REST. **(inferred)** there is no mature point-level browser; users
inspect records in notebooks. For a hybrid engine this is exactly the gap Vanta can win.

Two patterns worth taking: per-index **deletion protection**, and `tags` rendered as a
first-class column/filter in the index list.

---

### 1.6 LanceDB / LanceDB Enterprise

Docs index (44 KB) has **no GUI page at all**. OSS is an embedded library; Enterprise is
control-plane/compute/storage separated, with:

- **Branches** — "fork isolated, writable lines of table history … run experiments, backfills,
  and index rebuilds without disturbing production reads on main".
- **Time travel** as a first-class retrieval pattern ("Time-Travel RAG with versioned data …
  for regulatory compliance and audit trails").
- Geneva: UDFs, distributed backfills, **job lifecycle states** and **job metrics
  (diagnostics)** for real-time troubleshooting.
- SQL as a first-class query surface (`search/sql`), plus OTel monitoring of object-store
  request counts/bytes/latency/errors/throttles.

**Implication:** the "table versioning / branch / time-travel" mental model is now expected
in lakehouse-adjacent engines. If Vanta's collections are snapshottable, a **branch
selector in the top bar** (main / experiment-*) is a genuine differentiator, and LanceDB is
the proof that users understand it.

---

### 1.7 Vespa Cloud console + `vespa-cli`

Console is deployment-centric, not data-centric. Navigation is tenant → application →
instance → (deployment, metrics, logs). Deployment is a **convergence process** you watch:
"after the `deployment` command has succeeded … it happens through a distributed convergence
process that you can track from the command line or console". Metrics dashboard + memory
visualizer are separate named surfaces. Query authoring happens in **YQL** via the query API
or CLI; there is no document browser.

**Pattern worth taking:** model deployment/rollout as a **state machine with visible phases**
and per-node convergence status, rather than a spinner. Vespa is the only product here that
treats a config change as a multi-minute, observable, partially-failed operation.

---

### 1.8 MongoDB Atlas Vector Search

Vector search is a **section inside a general-purpose DB UI**, which produces the best
"index definition" UX in the group:

- Index editor is dual-mode: **visual builder + JSON editor** over the same definition.
- Index definition indexes the embedding field *and* declares which scalar fields are
  pre-filterable ("filter on boolean, date, ObjectId, numeric, string and UUID values,
  including arrays of these types").
- Hard limits surfaced in the definition flow: **≤ 8192 dimensions**.
- Query authoring is via an **aggregation pipeline builder** (`$vectorSearch` as a stage) plus
  the **Search Tester** for ad-hoc queries.
- Explicit ANN (HNSW) vs ENN choice in the same index type.
- `autoEmbed` index type: pick an embedding model and the DB generates/synchronises
  embeddings on write and query — embeddings are an **index property**, not app code.

**Lesson for Vanta:** the vector field and the *filterable* fields belong in **one schema
editor**; and the query surface should be a **pipeline of named stages** users can see,
reorder and save — not a form.

---

### 1.9 pgvector surfaces: Supabase Studio, pgAdmin

There is no vector-specific UI. Vectors appear as `extensions.vector(384)` columns rendered
as long numeric arrays in the table editor; similarity requires SQL (`<->`, `<#>`, `<=>`)
and, on Supabase, an `rpc()` wrapper because PostgREST doesn't support the operators.

This is the **baseline users are escaping from**: a general SQL console technically shows
the data but cannot answer "what does this vector mean / what is near it". Any vector-native
GUI wins on this alone.

What Supabase Studio does have that is worth copying structurally: a **left rail of product
areas** (Table Editor, SQL Editor, Database, Auth, Storage, Logs, Advisors), each with its
own full-width workspace, and an **Advisors** surface that proactively lists problems
(security/perf) instead of waiting to be asked.

---

### 1.10 Redis Insight

The mature "browse any data model" desktop app: cross-platform, free, and its differentiators
are operational rather than analytical —

- **Key browser** with type-aware trees, filter, TTL management.
- **Workbench** with CLI and **interactive tutorials**, including vector similarity search
  tutorials that walk a user from `VADD` → `VCARD/VDIM` → `VEMB` → KNN query.
- **Profiler / slowlog**, memory analysis with contextualised recommendations to "optimize
  performance and memory usage".
- Vector sets are a native type with `VCARD` (count), `VDIM` (dimensions), `VEMB` (retrieve
  approximate vector values) — i.e. the command surface itself distinguishes
  *count / dimensionality / contents*, which is exactly the three-level disclosure a vector
  browser needs.

**Lesson:** tutorials-as-content *inside* the app (not a docs link) is how Redis Insight
onboards; the vector tutorial lives in the same Workbench where you run the commands.

---

### 1.11 Elastic Kibana

Kibana's "Query tools" hub is the strongest precedent for a **tool-shed** navigation model:
**Saved queries**, **Console** (REST with inline API docs), **Search Profiler**, **Grok
Debugger**, **Painless Lab**, **Agent Builder** (chat over your data with custom agents,
tools, skills). Alongside: Discover (documents + facets), Index Management (mappings,
per-index documents tab), Dashboards.

**Copy this:** *Saved queries* as a first-class, named, re-runnable object; *Search Profiler*
(a query becomes an explainable artefact with timings); *Console with inline docs* as the
escape hatch for 100% API coverage; *Agent Builder* as a chat layer that is **one tool among
many**, never the default entry point.

Vector search is `dense_vector` + kNN — queryable, not browsable. The GUI never pretends to
understand the embedding.

---

### 1.12 Typesense Dashboard and Meilisearch UI (the "search engine GUI" archetype)

Both are community-built, single-purpose, Electron-or-web admin panels. Their feature sets
are near-identical and constitute the *minimum viable* search-DB GUI:

Typesense Dashboard (`bfritscher`): collections browsing, document browse + **search with
`filter_by`**, JSON document editing, **import/export**, API key management, cluster/server
stats, **multiple servers** configured in `config.json` (or `TYPESENSE_DASHBOARD_CONFIG`
base64 env var), autologin, **bookmarks/history**, per-cluster tagging, docker + static build,
and an explicit note that the *web* build has limits on import/export file size (the Electron
build doesn't).

Meilisearch UI (`eyeix`): indexes CRUD, search documents, documents management, index
settings, **multiple instances**, **credentials stored in the browser**, docker, singleton
mode for embedding in another app, i18n (en/zh) — and a blunt warning: *"This app has not
achieved responsive design totally, so mind that only use this app on desktop."*

**Lesson:** both prove the demand for a *local, multi-instance, credential-holding desktop*
admin app, and both are unmaintained side projects. A polished, first-party desktop client is
an open lane.

---

### 1.13 OSS "vector explorer" ecosystem (what people build when the vendor ships nothing)

Recurring minimal feature set across `chromadb-admin`, `ChromaUI`, `ChromaDB-Dashboard`,
`phpMyChroma`, `qdrant-web-ui` forks:

1. connection form (URL / host+port / API key), often with auth support,
2. collection list with create/delete,
3. document/record table with metadata filtering,
4. **semantic search box** returning docs + scores,
5. add/edit/delete record with JSON/metadata editor,
6. light/dark toggle,
7. export current view.

Nothing in this ecosystem does vector visualisation, hybrid query composition, bulk upsert
with validation, or saved queries. That is the white space.

---

## 2. Consolidated feature matrix

Legend: **●** shipped first-party · **◐** partial / limited / third-party · **○** absent.
Status: **M** must-have (industry standard) · **S** should-have (expected) · **D** differentiator

| Capability | Attu | Qdrant | Weaviate | Chroma | Pinecone | LanceDB | Vespa | Atlas | Kibana | Redis Insight | Status |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Multi-connection / cluster switcher in nav | ● | ◐ (cloud console) | ● (cluster select) | ◐ (CLI profiles) | ● (projects) | ○ | ● (tenant→app) | ● | ◐ (spaces) | ● | **M** |
| Per-connection isolated workspace/prefs | ● | ○ | ● | ◐ | ◐ | ○ | ● | ● | ● | ● | **S** |
| Collection/index list with search + pagination | ● | ● (buggy) | ● | ● (CLI) | ● | ◐ (SDK) | ○ | ● | ● | ◐ | **M** |
| Create collection from GUI (schema designer) | ● | ◐ (recent) | ● | ○ | ● | ○ | ○ (config files) | ● | ◐ | ○ | **M** |
| Field types + per-field index params editor | ● | ◐ | ● | ◐ | ● (schema) | ○ | ○ (schema files) | ● | ● (mappings) | ○ | **M** |
| Schema evolution (add/remove fields post-create) | ● (v3) | ◐ | ◐ | ○ | ◐ | ● (branches) | ◐ | ● | ● | n/a | **S** |
| Naming/validation rules surfaced inline | ◐ | ○ | ● | ◐ | ● | ○ | ○ | ● | ● | ○ | **S** |
| Record/point table with virtualised scroll | ● | ● | ● (paged) | ● (TUI 100/batch) | ○ | ○ | ○ | ● | ● | ● | **M** |
| Inline record editing | ● | ◐ | ○ | ○ | ○ | ○ | ○ | ● | ● | ● | **S** |
| Column config / resize / density | ◐ | ◐ | ◐ | n/a | ○ | ○ | ○ | ● | ● | ● | **S** |
| Metadata/attribute filter builder | ● (expression) | ● | ● (Add condition) | ◐ | ○ | ◐ (SQL) | ○ (YQL) | ● | ● | ◐ | **M** |
| Sort | ● | ● | ● (Browse only) | ◐ | ○ | ● (SQL) | ◐ | ● | ● | ● | **S** |
| Saved queries / saved searches | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ◐ | ● | ◐ | **D** |
| Semantic search playground | ● | ● | ● | ◐ (CLI get) | ○ | ○ | ○ (YQL) | ● (Tester) | ◐ | ◐ (tutorial) | **M** |
| Hybrid search with visible weighting (alpha) | ○ | ◐ (Query API) | ● (slider) | ○ | ◐ (API) | ● (API) | ◐ (rank profiles) | ◐ (pipeline) | ◐ | ○ | **S** |
| Keyword/BM25-only mode toggle | ◐ | ◐ | ● | ◐ | ◐ | ● | ● | ◐ | ● | ○ | **S** |
| Rerank / function-score control in UI | ● (v3) | ○ | ○ | ○ | ○ | ● (custom rerankers) | ● (rank profiles) | ○ | ◐ | ○ | **D** |
| Score displayed per result | ◐ | ○ (requested) | ● (metadata) | ◐ | ○ | ◐ | ● | ● | ● | ◐ | **M** |
| "Find similar" pivot from a result | ◐ | ◐ | ● | ○ | ○ | ○ | ○ | ◐ | ○ | ○ | **S** |
| Vector dimensionality shown per field | ● | ● | ● (named vectors) | ◐ | ● | ◐ | ◐ | ● | ● | ● (VDIM) | **M** |
| Vector content inspection (expand/copy) | ◐ | ● | ● (copy full) | ○ | ○ | ○ | ○ | ◐ | ◐ | ● (VEMB) | **S** |
| 2D projection (t-SNE/UMAP) scatter | ○ | ● | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ○ | **D** |
| Graph/ego-network of similarity edges | ○ | ● | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ○ | **D** |
| Aggregations (count/min/max/mean, group-by) | ● (v3) | ◐ | ● (sentence UI) | ○ | ○ | ● (SQL) | ● (grouping) | ● (pipeline) | ● | ○ | **S** |
| Bulk import from file | ● CSV/JSON/Parquet | ◐ (snapshot) | ● CSV/Excel/PDF | ◐ (SDK) | ◐ (SDK) | ◐ | ◐ | ◐ (mongorestore) | ◐ | ◐ | **M** |
| Bulk export | ● (ZIP/CSV/JSON/Parquet) | ◐ (snapshot) | ◐ | ◐ | ○ | ◐ | ○ | ● | ◐ | ◐ | **S** |
| Import mapping/preview/validation step | ◐ | ○ | ● (column→property) | ○ | ○ | ○ | ○ | ◐ | ◐ | ○ | **S** |
| Delete with typed confirmation / guardrails | ● | ● | ● | ◐ | ● (deletion protection) | ○ | ◐ | ● | ● | ● | **M** |
| Health/metrics dashboard | ● (16+) | ◐ | ◐ | ○ | ● | ◐ (OTel) | ● | ● | ● | ● | **S** |
| Latency / slow-query analysis | ● | ○ | ○ | ○ | ◐ | ● (job metrics) | ● | ● (Profiler) | ● | ● | **D** |
| Storage / shard / segment status | ● | ● (Cluster tab) | ◐ | ○ | ◐ | ◐ | ● (node states) | ● | ● | ◐ | **S** |
| Cluster topology visualisation | ● | ○ | ○ | ○ | ○ | ○ | ◐ | ○ | ○ | ○ | **D** |
| Backup / snapshot / restore in UI | ● | ● | ○ | ○ | ◐ | ◐ | ◐ | ● | ◐ | ● (RDB) | **S** |
| Task/operation queue surface | ● | ○ | ○ | ○ | ○ | ● (jobs) | ● (deploy convergence) | ◐ | ◐ | ○ | **D** |
| RBAC admin (users/roles/privileges) | ● | ◐ (API keys) | ● (RBAC) | ◐ | ● | ◐ | ● | ● | ● | ● (ACL) | **S** |
| Audit log viewer | ● | ○ | ○ | ○ | ◐ | ○ | ● | ● | ● | ○ | **D** |
| Raw API/REST console with autocomplete | ● | ● | ○ | ○ | ○ | ○ | ○ (CLI) | ◐ | ● | ● (CLI) | **S** |
| Query explain / profiler | ● (slow req) | ○ | ○ | ○ | ○ | ○ | ● | ● | ● | ● (slowlog) | **D** |
| Chat/AI agent over the data | ● (50+ tools) | ○ | ● (Query Agent) | ○ | ● (Assistant) | ○ | ◐ | ◐ | ● (Agent Builder) | ◐ | **D** |
| In-app tutorials / sample datasets | ● | ● | ● (sample collections) | ◐ | ○ | ◐ | ● | ● | ● | ● | **S** |
| Dark/light theme | ◐ | ◐ | ● | ● (CLI theme) | ● | n/a | ● | ● | ● | ● | **M** |
| i18n | ● en/zh | ○ | ○ | ○ | ○ | ○ | ○ | ◐ | ◐ | ◐ | **D** |
| Desktop app (not just web) | ● | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ● | **D** |
| Self-hosted / offline-capable | ● | ● | ○ | ● | ○ | ● | ○ | ○ | ● | ● | **S** |

**Rows that are "must-have" and still absent from at least half the market** — this is where
Vanta Studio can be both conventional *and* better: score-per-result, saved queries, bulk
import with a mapping step, column configuration, and a real delete-confirmation pattern.

---

## 3. The 20 non-negotiable features for a modern vector-DB GUI (2026)

1. **Connection manager as a left-sidebar object** with add/edit/test/switch, per-connection
   workspace state, and a visible connection-health dot. (Attu; Meilisearch UI's multi-instance.)
2. **Collection/namespace tree** under the active connection: `connection → database/schema →
   collection → {records, vector fields, indexes, snapshots}` with breadcrumbs on every leaf.
3. **Collection creation wizard** with field-by-field types, per-vector-field dimensions +
   distance metric + index params, and inline validation (capitalisation rules, dimension
   sanity, duplicate names) *before* submit. (Weaviate Collections tool; Attu Schema tab.)
4. **Schema viewer/editor with named vectors** and per-field index attachment visible at a
   glance — "which index is actually on this field" is the single most common debugging
   question in vector DBs.
5. **Virtualised record browser** with column config, inline expand of long text/JSON, and
   stable row identity; never paginate a million rows without saying how many exist.
6. **Metadata filter builder with a raw-expression escape hatch**, sharing one AST with the
   query playground so a filter can be promoted from browse to search.
7. **Search playground with explicit modes**: vector / keyword (BM25) / hybrid with a visible
   weight slider / filter-only browse. One surface, switchable modes — Weaviate's five-mode
   control is the benchmark.
8. **Score on every result row, always**, with the metric named (cosine/dot/L2/BM25/RRF) and
   the raw component scores available on demand.
9. **`top_k` + score threshold + pagination** controls, plus the returned-count-vs-requested
   readout (silent under-return is a classic confusion).
10. **Vector field inspector**: name, dimensions, dtype, metric, index type/params, plus
    expandable, copyable vector contents. (Redis `VDIM`/`VEMB`; Weaviate copy-full-vector.)
11. **"Find similar" from any record** — the primary navigation primitive in a vector DB.
12. **Bulk import wizard**: drag-drop CSV/JSON/JSONL/Parquet, column→field mapping, type
    inference with per-column override, embedding-column detection, dry-run preview with
    error rows, then a progress-tracked job.
13. **Export** of a collection or a query result (JSONL/CSV) with the applied filter and
    vector field choice recorded in the filename or manifest.
14. **Delete/truncate/drop with typed confirmation** (type the collection name), plus
    soft-guard "deletion protection" toggle for production connections. (Pinecone.)
15. **Destructive-op distinction**: unload/release vs delete/drop as separate verbs with
    separate colours and copy. (Attu Load/Release/Drop.)
16. **Task/operation queue** for every long-running action (import, snapshot, reindex, backup)
    with status, duration, cancel and error detail — never a bare spinner.
17. **Health & metrics panel**: point count, index size on disk, RAM/index saturation,
    p50/p95 query latency, QPS, and per-collection collection-level stats.
18. **Snapshot/backup + restore** from the UI, with the file name, size and timestamp visible
    and a restore-preview (what will be overwritten).
19. **Saved queries** — named, described, shareable as a link/JSON, re-runnable, parameterised.
20. **Dark/light theme that follows the OS until manually overridden, persisted**, plus a
    keyboard-first path to everything (command palette + single-letter verbs where safe).

---

## 4. The 10 most common UX failures in these tools

Evidence is taken from vendor documentation plus public issue titles.

1. **Error surfaces that leak runtime noise instead of explaining the failure.**
   Attu: `Cannot read properties of undefined (reading 'success')`. Qdrant: raw
   `Expected ',' or ']' after array element in JSON at position X`; "Truncated error message
   in notification toast". Chroma: "Database name validation fails on trailing whitespace
   without a clear error message"; "Sparse vector index not created … no error shown".

2. **Filters/searches silently reset or break the list view.** Qdrant: "Collections page:
   search filter is lost on refresh, and page numbers don't work on search results"; "the
   collections page unexpectedly breaks when searching when entering into the input field";
   "Payload search functionality is gone after 1.15.4 → 1.16.0".

3. **Destructive vs reversible actions flattened.** Attu's Load/Release/Drop is the good
   pattern; most others offer only "delete", and users lose a 40 GB collection to a misclick.
   Pinecone's `deletion_protection` exists precisely because of this.

4. **No score in the result view.** Qdrant's own issue: "Show the similarity score in the
   Point Card whenever available". Without a score, a similarity result is unverifiable and
   the playground becomes a demo, not a debugging tool.

5. **Pagination that lies or is unconfigurable.** Qdrant: multiple requests for configurable
   page size; Attu: "missing horizontal scrollbar in the data view" so wide schemas are
   physically unreachable.

6. **Deep links / routing that desynchronise from UI state.** Qdrant: "Cluster tab deep links
   unreliable: hash routing collision between route path and tab state". Any tabbed detail
   view needs URL/route truth, or "copy link to this collection tab" breaks.

7. **Long-running work with no queue and no progress.** Only Attu, LanceDB (jobs) and Vespa
   (deployment convergence) model this; everywhere else an import either blocks the UI or
   vanishes, and the user re-uploads. Attu's own export bug ("导出数据不全" — incomplete
   export) shows what happens when the job is fire-and-forget: silent partial data.

8. **Visualisation tabs that are unstable or unreadable.** Qdrant: "Points disappear after
   running in Visualize", "Visualization Fails with Multi-Vectors When Vector Counts Differ",
   "`color_by` assigns the same color to all categories when using a nested object path",
   "Colorblind-friendly optimization progress". A projection view that drops data is worse
   than none.

9. **Hidden/absent capabilities forcing a fallback to REST or a notebook.** Qdrant had no
   create-collection UI for a long time ("please add option to create collection from UI");
   aliases invisible ("Show the alias of a collection"); Pinecone documents **no browser at
   all**; Chroma has an open request for "CLI and/or GUI". The moment a GUI forces the user
   into a curl tab, it has lost.

10. **Version coupling and connection/transport fragility.** Attu: "TCP connections to Milvus
    grow without bound when TLS is on", unbounded idle CPU, and a documented pairing hazard
    ("a recent Attu against an older server … can produce missing panels or errors"); Qdrant:
    "Set API Key loop with collection restricted JWT", "Snapshot downloading is missing api
    key". Cross-version drift and auth edge cases are the #1 source of "the tool is broken"
    reports that are actually correct.

**Honourable mentions** (also common, also fixable): single-cluster metrics aggregating
across clusters (Attu), Windows installer claiming "cannot be closed" on upgrade (Attu),
non-responsive admin layouts shipped as desktop apps (Meilisearch UI warns about it
explicitly), and open-sourcing withdrawal (Attu's most-upvoted structural complaint:
"Are there plans to open-source Attu again?").

---

## 5. Best-in-class examples, with URLs

| What to study | Product | URL |
|---|---|---|
| Full admin IA for a vector DB (the benchmark) | Attu | <https://github.com/zilliztech/attu> · <https://zilliz.com/attu> |
| Search playground with 5 modes + alpha slider | Weaviate Explorer | <https://docs.weaviate.io/cloud/tools/explorer-tool> |
| Collection wizard incl. CSV/Excel/**PDF** import | Weaviate Collections tool | <https://docs.weaviate.io/cloud/tools/collections-tool> |
| Sentence-style aggregation builder | Weaviate Explorer (Aggregate) | same as above |
| 2D vector projection (t-SNE/UMAP) + `color_by` | Qdrant Visualize tab | <https://github.com/qdrant/qdrant-web-ui> |
| Force-directed similarity graph | Qdrant Graph tab | same as above |
| Keyboard-driven table browser with incremental load | `chroma browse` | <https://docs.trychroma.com/docs/cli/browse> |
| Dual-mode schema editor (visual + JSON), pre-filter fields | MongoDB Atlas Vector Search | <https://www.mongodb.com/docs/atlas/atlas-vector-search/vector-search-overview/> |
| Query tool-shed: saved queries, profiler, console, agent | Elastic Kibana Query tools | <https://www.elastic.co/docs/explore-analyze/query-filter/tools> |
| Type-aware browse + in-app tutorials for vector ops | Redis Insight | <https://redis.io/insight/> · <https://github.com/redis/RedisInsight> |
| Deployment as observable convergence | Vespa Cloud console | <https://cloud.vespa.ai/> · <https://docs.vespa.ai/en/applications/deployment.html> |
| Multi-instance local desktop admin (minimal viable) | Typesense Dashboard | <https://github.com/bfritscher/typesense-dashboard> |
| Multi-instance with browser-stored creds, i18n | Meilisearch UI | <https://github.com/eyeix/meilisearch-ui> |
| Third-party Chroma admin baseline | chromadb-admin | <https://github.com/flanker/chromadb-admin> |

---

## 6. What this means for Vanta Studio (short, actionable)

Vanta's engine has four retrieval primitives (vector, BM25, graph relations, memory records).
No product above models all four, so the IA has to be invented — but the *screens* should be
conventional:

- **Left rail:** connections (with health dots) at top, then per-connection tree:
  `Databases/Namespaces → Collections → {Records, Vector fields, Indexes, Graph, Snapshots}`.
  Bottom of rail: Tasks, Metrics, Settings, Audit.
- **Top bar:** breadcrumb + command palette (Cmd/Ctrl-K) + saved-query switcher + theme toggle
  + per-connection "environment" badge (prod connections get a coloured frame — nothing in
  the market does this and it is cheap insurance).
- **Collection detail = 6 tabs**, mirroring the strongest precedents: `Overview · Records ·
  Search · Graph · Indexes · Snapshots`. Search replaces Attu's separate Vector Search tab
  and Qdrant's separate Visualize tab by combining playground + projection in one view
  (results list left, 2D projection with the result set highlighted right — the single
  highest-value differentiator available).
- **Search surface:** mode segmented control `Vector | Keyword | Hybrid | Graph-expand`, alpha
  slider on Hybrid, `top_k`, score threshold, filter builder with raw-expression toggle,
  per-result score chip with component breakdown (vector / BM25 / graph boost / RRF), and
  **Find similar** on every row.
- **Records browser:** virtualised table, column config, JSON expand, inline edit, filter ⊆
  search promotion, export current view, import wizard with mapping + dry run.
- **Never** ship a bare spinner: every long op goes to a Tasks queue with progress, ETA,
  cancel, and a link to the affected object.
- **Errors:** never surface a raw exception string. Pattern: what failed, which object, what
  the engine said verbatim (collapsible), and the one next action.

---

## 7. Sources

Official documentation and product pages
- Attu repository & v3.0 feature list — <https://github.com/zilliztech/attu>
- Attu product page — <https://zilliz.com/attu>
- Attu user guide (Alibaba Cloud, screen-by-screen) — <https://www.alibabacloud.com/help/en/milvus/user-guide/attu-user-guide>
- Attu deployment/scope analysis — <https://www.technolynx.com/post/attu-for-milvus-what-the-admin-gui-does-and-when-to-deploy-it/>
- Qdrant Web UI docs — <https://qdrant.tech/documentation/web-ui/>
- Qdrant Web UI repository — <https://github.com/qdrant/qdrant-web-ui>
- Qdrant explore/recommend API — <https://qdrant.tech/documentation/concepts/explore/>
- Weaviate Explorer tool — <https://docs.weaviate.io/cloud/tools/explorer-tool>
- Weaviate Collections tool — <https://docs.weaviate.io/cloud/tools/collections-tool>
- Weaviate Explorer product page — <https://weaviate.io/product/explorer>
- Chroma `chroma browse` CLI — <https://docs.trychroma.com/docs/cli/browse>
- Chroma collection management — <https://docs.trychroma.com/docs/collections/manage-collections>
- Pinecone index management — <https://docs.pinecone.io/guides/manage-data/manage-indexes>
- Pinecone docs index (llms.txt) — <https://docs.pinecone.io/llms.txt>
- Pinecone quickstart — <https://docs.pinecone.io/guides/get-started/quickstart>
- LanceDB docs index — <https://docs.lancedb.com/llms.txt>
- LanceDB Enterprise overview — <https://docs.lancedb.com/enterprise/index.md>
- LanceDB branching — <https://docs.lancedb.com/tables/branching.md>
- Vespa Cloud — <https://cloud.vespa.ai/> · deployment — <https://docs.vespa.ai/en/applications/deployment.html>
- MongoDB Atlas Vector Search overview — <https://www.mongodb.com/docs/atlas/atlas-vector-search/vector-search-overview/>
- Supabase pgvector guide — <https://supabase.com/docs/guides/ai/vector-columns>
- Redis vector sets — <https://redis.io/docs/latest/develop/data-types/vector-sets/>
- Redis Insight — <https://redis.io/insight/> · <https://github.com/redis/RedisInsight>
- Elastic Kibana query tools — <https://www.elastic.co/docs/explore-analyze/query-filter/tools>
- Elastic kNN search — <https://www.elastic.co/docs/solutions/search/vector/knn>

Community / OSS explorers
- Typesense Dashboard — <https://github.com/bfritscher/typesense-dashboard>
- Meilisearch UI — <https://github.com/eyeix/meilisearch-ui>
- chromadb-admin — <https://github.com/flanker/chromadb-admin>
- ChromaUI — <https://github.com/Riko136/ChromaUI>
- ChromaDB Dashboard — <https://github.com/oGYCo/ChromaDB-Dashboard>

Issue trackers mined for UX failure modes
- Attu issues — <https://github.com/zilliztech/attu/issues>
- qdrant-web-ui issues — <https://github.com/qdrant/qdrant-web-ui/issues>
- chroma-core/chroma issues — <https://github.com/chroma-core/chroma/issues>
- Attu troubleshooting roundup (connection/login, macOS install, reverse proxy, slow UI,
  query timeout) — <https://blog.csdn.net/gitblog_00837/article/details/155155434>

Discussion threads
- HN: "I've been using ChromaDB recently … but missed a simple web GUI that runs on any LAMP
  stack" (phpMyChroma) — <https://news.ycombinator.com/item?id=44605499>
- HN: Chroma maturity/install issues — <https://news.ycombinator.com/item?id=37769676>
- HN: "The admin panel looks so slick I just assumed I would be able to click on the table and
  it would jump to the data" (generalizable browse-vs-detail expectation) —
  <https://news.ycombinator.com/item?id=9611363>
