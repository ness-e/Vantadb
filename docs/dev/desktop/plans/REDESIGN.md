---
title: Vanta Studio — Redesign
kind: plan
status: active
description: Target architecture, information architecture, feature parity and settings surface for the Vanta Studio desktop app, derived from the 2026-10 audit and the competitive research
tags: [desktop, architecture, plan]
---

# Vanta Studio — Redesign

**Status:** specification, not implementation · **Supersedes:** nothing (first redesign) ·
**Inputs:** [AUDIT-2026-10](../reports/AUDIT-2026-10.md) + [research/](../research/README.md) (3 reports,
~36k words, 13 vector-DB GUIs, 20 graph/DB clients, 20 local-AI apps, desktop standards) ·
**Companion:** [DESIGN-SYSTEM](../architecture/DESIGN-SYSTEM.md) · [ROADMAP](ROADMAP.md)

---

## 1. What this app is

One sentence, and every screen must be derivable from it:

> **Vanta Studio is the operator's console for a hybrid memory engine: it shows you what
> the engine knows, proves why it answered, and lets you fix it — on your machine, without
> a server.**

Three consequences that decide the whole design:

1. **The engine is the product.** Chat is not the product. Agents are consumers of this app,
   not the app's front door. (This is the failure mode of LM Studio and Cursor: their real
   asset — models, memory — is invisible behind a chat box.)
2. **"Why" is the differentiator.** Every retrieval result must be able to explain itself:
   which terms matched, which vector neighbourhood, which graph hop, which filter excluded
   its neighbours, how long each stage took. Research found this surface **empty across the
   entire market** ([03 §A.11](../research/03-local-ai-and-desktop-standards.md)).
3. **Destructive and expensive operations are first-class.** Rebuild index, vacuum, compact
   WAL, restore snapshot, bulk delete. A console that cannot do these is a viewer; the current
   app is a viewer (the Indexes lens has no buttons at all).

### Design principles

| # | Principle | Test it fails if |
|---|---|---|
| P1 | **Data before chrome.** The table, the graph and the result list own the pixels; navigation is thin. | A surface's first screen has < 40% data area |
| P2 | **One object, many renderers.** A result set is a handle; table/graph/JSON/plan are views over the same selection. | Switching view resets selection, scroll or filters |
| P3 | **Every long operation is a job.** Progress, ETA, cancel, link to the affected object. | A bare spinner or a button that disables for 40 s |
| P4 | **Nothing silently degrades.** Dummy embeddings, missing stats, offline backend: state it once, in place, with the fix. | A control that produces meaningless data |
| P5 | **Keyboard is a first-class input.** Everything reachable, discoverable from one palette. | Any action reachable only by mouse |
| P6 | **Local by default, no egress.** Zero network calls the user did not ask for. | A request the user cannot see |
| P7 | **Two designed themes, not one inverted.** Light and dark are separate palettes with their own contrast work. | Dark mode is `filter: invert()` in spirit |

---

## 2. Target architecture

```
┌──────────────────────────────────────────────────────────────────────────────┐
│  WebView (React 19 + Vite 7)                                                 │
│                                                                              │
│  app/            router, providers, error boundaries, shell                  │
│  features/       overview · data · search · graph · memory · agents · health │
│  entities/       namespace · record · result-set · job · connection          │
│  shared/         ui (design system) · hooks · lib · ipc (generated client)   │
│                                                                              │
│  state:   TanStack Query (server) · Zustand (UI) · URL (view)                │
│  ipc:     ONE generated typed client  ── never hand-written invoke()         │
└───────────────────────────────┬──────────────────────────────────────────────┘
                                │ IPC manifest (generated both sides, gated)
┌───────────────────────────────▼──────────────────────────────────────────────┐
│  Tauri shell (Rust)                                                          │
│                                                                              │
│  commands/     thin, one per manifest entry, zero business logic             │
│  services/     engine · jobs · connections · secrets · updater · telemetry   │
│  connections/  UNCHANGED (native · server · sidecar · wasm-http)             │
│  events/       progress · job-state · connection-state · deep-link           │
│                                                                              │
│  ┌────────────────────────────────────────────────────────────────────────┐  │
│  │ vantadb (embedded) · vanta-memory · vanta-proxy · vantadb-wasm (opt)   │  │
│  └────────────────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 2.1 Keep, do not rewrite

These are certified by the audit and must survive intact:

| Asset | Why |
|---|---|
| `connections/` (trait, native, server, sidecar, manager) | 6.7k LOC of disciplined, tested connection supervision |
| `connections/types.rs` DTO mirrors + exact-JSON assertions | contract-first wire layer |
| `src/transport.ts` three-backend abstraction + the two mapping tables | the app runs native, remote and browser-only from one UI |
| Pure cores (`filters-core`, `consolidate-core`, `indices-core`, `retrieval-core`, `projection.worker`, `parseImport`, `batchSelection`) | React-free and tested; they are the redesign's foundation |
| `useMetricsPoll` pattern (module-level store, one interval, overlap guard) | correct, cheap, reusable |
| `DESIGN_DECISIONS.md` decisions §3 (shared fonts) and §5 (icon rule) | documented, keep the reasoning |

### 2.2 Frontend

**Framework.** React 19 + Vite 7 (keep). Add only what pays for itself:

| Addition | Replaces | Why |
|---|---|---|
| **TanStack Router** | `useState<Surface>` + `localStorage` | typed routes, per-connection URL state, deep-linkable objects, back/forward, multi-window |
| **TanStack Query** | ad-hoc `useEffect` fetches in 7 components | cache, dedupe, cancellation, retry, stale-while-revalidate, `invalidateQueries` instead of `key={gridKey}` remounts |
| **Zustand** (2 small stores) | prop drilling through `WorkspaceShell` | UI-only state: rail width, panel visibility, density, active tab per scope |
| **react-error-boundary** | nothing | one boundary per feature route + one at the root |
| **Ark UI / Radix primitives** | hand-rolled dialogs, menu, popover, tooltip | focus management, ARIA, portal, `--radix-*` positioning; the current `AppContextMenu` and `useModalFocus` re-implement this by hand |
| **Tailwind CSS 4** (keep) + CSS custom-property tokens | inline utility soup | see [DESIGN-SYSTEM](../architecture/DESIGN-SYSTEM.md) |

**Explicitly rejected:** Next.js (this is a desktop app, not a website); Redux (no
need); a component library with its own visual identity (we have one); `react-router`
(TanStack Router is type-safe and does search-param state properly, which is what
per-scope tab state needs).

**Folder structure** (feature-sliced, so a feature can be deleted without a refactor):

```
src/
  app/
    main.tsx                 # mount, theme bootstrap, error boundary
    router.tsx               # route tree
    providers.tsx            # QueryClient, theme, i18n, toasts
    shell/
      AppShell.tsx           # titlebar + rail + sidebar + main + statusbar
      TitleBar.tsx           # platform-correct chrome (see §6.4)
      Rail.tsx               # 7 primary destinations
      StatusBar.tsx          # jobs, connection health, engine mode, version
  routes/                    # one file per route; components stay thin
  features/
    overview/  data/  search/  graph/  memory/  agents/  health/  settings/
  entities/
    namespace/  record/  result-set/  job/  connection/
  shared/
    ui/                      # the design system: 24 components, no feature imports
    ipc/                     # GENERATED client + generated types
    hooks/  lib/  i18n/  styles/
```

Rule: `features/*` may import `entities/*` and `shared/*`; never another feature.
`shared/ui` imports nothing from `features` or `entities`.

**Routing model** — the URL is the state:

```
/                                    → redirect to last scope or overview
/c/:connectionId                     → overview of that connection
/c/:connectionId/ns/:namespace       → namespace scope (default tab: records)
/c/:connectionId/ns/:namespace/records?q=&filter=&sort=&cursor=&inspect=
/c/:connectionId/ns/:namespace/search?q=&mode=&alpha=&k=&filter=
/c/:connectionId/ns/:namespace/graph?node=&depth=&layout=
/c/:connectionId/memory/:tab         → scenes | threads | dreams | review
/c/:connectionId/agents/:tab         → mcp | keys | wiki | skills | code
/c/:connectionId/health/:tab         → metrics | indexes | maintenance | snapshots | audit
/settings/:tab
```

Every route is restorable, shareable (`vanta://open/...`) and multi-window capable.
`?inspect=:id` opens the inspector drawer — a record is now addressable.

### 2.3 Backend: the IPC manifest (this is the structural fix)

The 39-vs-88 gap is a **process** failure, not a coding failure: the Rust command list and
the TS wrapper list are maintained by hand, in two languages, with no gate. Fix the process.

`desktop/src-tauri/src/ipc/manifest.rs` declares every command **once**:

```rust
ipc! {
    family: Memory,
    fn vanta_memory_supersede(old: String, new: String) -> () = write;
    fn vanta_memory_reinforce(id: String, weight: f32) -> MemoryRecord = write;
    fn vanta_snapshot_create(label: String) -> Snapshot = write;   // risk: expensive
    fn vanta_vacuum() -> MaintenanceReport = write;                // risk: destructive
}
```

Each entry carries: family, argument/return types, `risk` (`read` · `write` · `destructive`
· `expensive`), and whether it is available per transport.

Codegen (`npm run gen:ipc`, checked in CI) emits:

- `shared/ipc/generated.ts` — the typed client (`ipc.memory.supersede(...)`) and the
  `IpcRisk` metadata the UI uses to decide confirmations and job routing.
- `docs/dev/desktop/IPC-SURFACE.md` — the human table (generated, so it cannot drift).

CI fails when the generated file is stale, exactly like the docs index gate. Adding an engine
tool without surfacing it becomes a deliberate act with a written reason, not an oversight.

**Additional backend services:**

| Service | Responsibility |
|---|---|
| `services/jobs.rs` | Job registry: id, kind, progress, ETA, cancel token, result, error. Emits `job://progress` events. Every `expensive`/`destructive` IPC goes through it. Survives navigation; visible in `StatusBar`. |
| `services/secrets.rs` | `keyring` crate → Windows Credential Manager / macOS Keychain / libsecret. Tokens never touch `localStorage`. Config file holds a key alias only. |
| `services/updater.rs` | `tauri-plugin-updater` + `tauri-plugin-process`, minisign artefacts, channels `stable`/`beta`, rollback via version comparator. |
| `services/logging.rs` | `tauri-plugin-log` + a panic hook that writes a crash record and offers "copy diagnostics" on next start. No network. |
| `services/telemetry.rs` | **Opt-in, off by default**, local aggregate only; a single "export diagnostics" button produces the file the user chooses to send. |
| `services/fs.rs` | `tauri-plugin-dialog` + `tauri-plugin-fs` for import/export with native pickers and scoped permissions. |
| `events/` | `job://progress`, `job://done`, `conn://state`, `deeplink://open`, `engine://log`. |

### 2.4 Transport contract (preserve the best asset, extend it)

`VantaTransport` stays. Add a **capability descriptor** so the UI can hide what a transport
cannot do instead of failing at call time:

```ts
interface TransportCapabilities {
  snapshots: boolean; maintenance: boolean; threads: boolean;
  keychain: boolean; filePickers: boolean; multiConnection: boolean;
  streaming: boolean; graphAlgorithms: boolean;
}
```

`native` → all true. `http` → depends on server version (probe `/api/v2/capabilities`).
`wasm` → snapshots/maintenance/keychain/filePickers false, and the UI renders a disabled
control **with the reason**, never a button that throws.

### 2.5 Security posture

| Item | Target |
|---|---|
| Credentials | OS keychain. Only an alias in the config file. |
| CSP | `default-src 'self'`; `connect-src` limited to `ipc:` + `http://127.0.0.1:*` + the **user's configured** base URL, injected per-window at runtime; drop `https://*`. |
| Permissions | One capability file per window. `fs` scoped to user-picked paths only. No `shell:allow-execute` unless needed for the sidecar. |
| Destructive IPC | `risk: destructive` ⇒ typed confirmation (object name) + pre-state snapshot where the engine supports it + undo entry. |
| Egress | Zero by default. No fonts, no telemetry, no CDN. Everything bundled. |
| Update integrity | minisign signature mandatory; refuse unsigned artefacts. |

---

## 3. Information architecture

### 3.1 The three levels

The current app has one level (12 peers). The target has three:

```
LEVEL 1  Connection / workspace      ← the app is about *a database*
LEVEL 2  Primary destination (rail)  ← 7, never more
LEVEL 3  Object scope (tabs)         ← namespace, collection, or a domain object
```

**Rail (7 primary destinations + Settings pinned at the bottom):**

| # | Destination | Answers |
|---|---|---|
| 1 | **Overview** | What is this database? Health, size, growth, recent activity, what needs attention. |
| 2 | **Data** | What is in it? Namespaces → records → inspect/edit/import/export/trash. |
| 3 | **Search** | Can I find it? Playground (vector/keyword/hybrid/graph) + projection, side by side. |
| 4 | **Graph** | How is it connected? Explore, traverse, IQL console with a stage-by-stage inspector. |
| 5 | **Memory** | What does it remember about me/agents? Scenes, threads, dreams, consolidation, contradiction review. |
| 6 | **Agents** | How do others use it? MCP server, API keys, wiki ingest, skills, code index, integration snippets. |
| 7 | **Health** | Is it healthy and can I fix it? Metrics, indexes, maintenance, snapshots, audit log. |
| ⚙ | **Settings** | App, appearance, keyboard, connections, embeddings, storage, updates, about. |

Why these seven and not twelve: a rail item is a *question an operator asks*, and there are
seven. Búsqueda+topbar-search collapse into Search; Índices+Consolidar+Actividad collapse
into Health and Memory; Papelera collapses into Data; PROXY becomes a tab under Agents when
present; AJUSTES leaves the peer list and becomes pinned chrome.

### 3.2 Shell layout

```
┌───────────────────────────────────────────────────────────────────────────────┐
│ TitleBar  ⌘K Search or jump      [conn chip ▾]  [read-only badge]  [─ □ ✕]    │ 32 px
├──────┬──────────────────────────┬─────────────────────────────────────────────┤
│ Rail │ Sidebar (scope tree)     │ Main                                                 │
│      │                          │ ┌ Breadcrumb · tabs · actions ─────────────┐ │
│  ◉   │ ▾ Namespaces             │ │                                          │ │
│  ▤   │   ● docs (12.4k)         │ │   data area                              │ │
│  ⌕   │   ● chat (3.1k)          │ │                                          │ │
│  ⌗   │ ▾ Saved queries          │ │                          ┌─────────────┐ │ │
│  ◈   │ ▾ Recent                 │ │                          │ Inspector   │ │ │
│  ⇄   │                          │ │                          │ (drawer)    │ │ │
│  ⛁   │                          │ └──────────────────────────┴─────────────┘ │ │
│      │                          │ ┌ filter bar ─────────────────────────────┐ │ │
│  ⚙   │                          │ │ status: rows · latency · selection · jobs│ │ │
├──────┴──────────────────────────┴─────────────────────────────────────────────┤
│ StatusBar  ● healthy  embedded · fjall   jobs 2 ▸   v0.4.0 · upd → 0.4.1      │ 24 px
└───────────────────────────────────────────────────────────────────────────────┘
```

Rules:

- **Sidebar is collapsible and resizable** (200–320 px, persisted per window).
- **Inspector is a drawer**, not a permanent third column, until ≥1440 px; then it may dock.
- **Breadcrumb is the scope contract**: `connection / namespace / record` — clicking any
  segment navigates, never opens a menu.
- **StatusBar is the job home.** No modal progress. A running job is a chip you can expand.
- **Minimum window 960×640**; below 1180 px the inspector becomes a full-height overlay.

### 3.3 Screen inventory

Every screen below names its engine backing, its empty state and its primary action.

**Overview**
- Cards: records total (with 7-day delta), namespaces, storage on disk, index status
  (HNSW/BM25/WAL), avg search latency (p50/p95 from the poll), expiring-soon count.
- "Needs attention" list — derived, not decorative: expired not purged, index stale after N
  writes, WAL size, failed jobs, unreachable remote, unembedded records.
- Recent activity (audit tail) + recent namespaces + quick actions (ingest, search, snapshot).
- Empty: first-run wizard (create/open database → ingest sample → search).

**Data**
- Tabs: **Records · Ingest · Schema · Trash**.
- Records: virtualised table (default density "compact"), columns `key · text preview ·
  namespace · tags · vector dim · version · updated · TTL`. Column chooser, per-column sort,
  filter bar (reuses `filters-core`), server-side pagination via `listPage` cursor,
  multi-select with a sticky action bar, `?inspect=id` drawer.
- Ingest: wizard with 3 steps — **Source** (file/folder/paste/sample) → **Map** (column →
  field, embedding choice, namespace, dedupe key) → **Run** (dry-run counts, then a job with
  progress). Accepts CSV · JSON · JSONL · `.vdbdump` · Parquet (via engine `bulk_import_*`).
- Schema: metadata field inventory with inferred types, frequency, and null rate
  (`analyze_namespace`).
- Trash: soft-deleted records with restore/undo and a retention note.

**Search** (the product's signature screen)
- Segmented mode: `Vector · Keyword · Hybrid · Graph-expand`.
- Controls: `top_k`, score threshold, namespace scope, filter builder (raw-expression
  toggle), saved query selector, explain toggle.
- Layout: results list (left, ~60%) + projection canvas (right, ~40%). The projection
  highlights the current result set inside the corpus; hovering a result highlights its
  point and vice versa. **Same selection state, two renderers** (P2).
- Per result: score chip that expands into the decomposition — `vector 0.81 · bm25 12.4 ·
  rrf 0.032 · graph +1 hop · rerank 0.66`, matched terms, filters that removed neighbours,
  per-stage latency. Actions: **Find similar**, open record, copy as JSON/JSONL.
- Empty: "No query yet" with three example queries drawn from the namespace's own fields.

**Graph**
- Two panes: canvas + IQL console, resizable, either collapsible.
- Canvas: layout selector (force / hierarchical / radial / grid), depth (default 2), node
  limit (default 250, hard warn before "load full"), colour-by property, size-by degree,
  label toggle, minimap, "N nodes · Xms layout · Yms render" footer.
- Expand-on-click, path finder, shortest path, degree/PageRank colouring.
- IQL console: CodeMirror with autocomplete (`vanta_iql_autocomplete`), history, saved
  queries, parameters, and a **stage-by-stage inspector** for multi-hop queries (the
  differentiator from the research: cardinality + sample after each hop).
- Result view switch: **Graph · Table · JSON · Plan** over one `ResultSet` (P2).

**Memory**
- Tabs: **Scenes · Threads · Dreams · Review**.
- Scenes: L1/L2/L3 scene list, current scene, scene read/query, editable (needs
  `scene_write`/`scene_edit`, currently unexposed).
- Threads: conversation threads with send/list/delete, TTL purge (`thread_*`).
- Dreams: consolidation runs, promote/discard, what changed.
- Review: **contradiction and duplicate queue** — the surface research found empty in every
  product. Merge with diff, split, forget, keep-both; keyboard-first (`J/K`, `E`, `M`, `X`).

**Agents**
- Tabs: **MCP · Keys · Wiki · Skills · Code**.
- MCP: server state, transport (stdio/http), port + bind, one-click **copyable snippets** for
  Claude Desktop, Cursor, opencode, VS Code, plus cURL/Python/TS for REST.
- Keys: create/name/revoke, scope per namespace and per tool family.
- Wiki: ingest a folder, per-file processing log, chunk viewer with re-embed (needs
  `wiki_ingest` + `wiki_*` read).
- Skills: list/view/patch/create (`skill_*`).
- Code: `code_index` a repo, `code_search`/`code_explore` an indexed graph.

**Health**
- Tabs: **Metrics · Indexes · Maintenance · Snapshots · Audit**.
- Metrics: latency p50/p95, QPS, cache hit, WAL size, mmap, storage; sparkline history from
  the existing poller; exportable.
- Indexes: HNSW/BM25 state, size, staleness, and **actions**: rebuild, repair text index,
  audit text index.
- Maintenance: flush, compact WAL, compact layout, vacuum, purge expired, rehydrate,
  analyze namespace — each a job with a confirmation that states cost.
- Snapshots: create (label), list (age/size), restore (destructive, typed confirmation).
- Audit: the existing event log with filters by op/namespace/outcome and export.

**Settings** — see §5.

---

## 4. Feature parity target

The engine ships 82 listed tools; the desktop exposed 39 IPC commands. The target is
**complete coverage of the operator surface**, with coordinated exclusions written down.

| Family | Engine tools | Target | Notes |
|---|---|---|---|
| Memory CRUD | 11 | **11** | adds supersede, reinforce, verify-certificate |
| Search | 4 | **4** | mode lives in one playground, not four screens |
| Recall / context | 4 | **4** | context assembly preview belongs in Search |
| IQL | 3 | **3** | adds `query_builder` as a visual mode of the console |
| Graph | 6 | **6** | adds PageRank, DAG, topo-sort, neighbours, remove-edge |
| Collections | 2 | **2** | namespace CRUD already client-side; add stats/delete parity |
| Maintenance | 10 | **10** | all as jobs |
| Snapshots | 3 | **3** | |
| Backup | 4 | **4** | adds bulk file import/stream |
| Embeddings | 2 | **2** | ships `embed-local` **on** by default; disable the button (with reason) when absent |
| Wiki | 6 | **6** | |
| Skills | 7 | **7** | |
| Scenes | 5 | **5** | adds write/edit |
| Threads | 6 | **6** | |
| Dreams | 5 | **5** | |
| Code intelligence | 3 | **3** | |
| Axioms | 3 | **2** | read/write exposed; delete stays CLI-only (deliberate: no undo path yet) |
| Introspection | 1 | **1** | capabilities |

**Deliberate exclusions** (recorded so they are decisions, not gaps): `delete_axiom` (no undo
path), `rehydrate` of archived nodes when the transport cannot report availability,
`import` of `.vdbdump` in the WASM transport (engine limitation), and prompt templates
(`prompts/*` are agent-facing, readable via MCP clients, not a GUI concern).

---

## 5. Settings surface

Settings is a route tree, not one long page. Left list = sections; right = a form with
**explicit Save** for anything that costs a restart or a rebuild.

| Section | Contents | Persistence |
|---|---|---|
| **Appearance** | Theme (Light · Dark · **System**), accent intensity, density (Compact · Comfortable · Roomy), UI scale 90–150 %, reduce motion, sidebar width reset, tab style (underline/segmented) | config |
| **Editor** | Font family (bundled mono), size 11–16, tab size, IQL autocomplete on/off, confirm destructive query text | config |
| **Keyboard** | Full map, editable bindings, conflict detection, reset to defaults, printable cheatsheet | config |
| **Connections** | Profiles (native path / remote URL+port), test-connection, token → **keychain**, default connection, auto-reconnect, read-only toggle per profile | config + keychain |
| **Embeddings** | Model, dimensions, source (local ONNX / remote), download status + disk usage, re-embed queue with progress, "generate a test vector" diagnostic | config |
| **Storage** | Data directory, size on disk per namespace, open in file manager, portable mode, backup now (snapshot), retention for trash/audit | config |
| **Jobs** | Concurrency limit, history retention, "clear finished" | config |
| **Privacy** | Telemetry (off by default), crash reports (off), "export diagnostics" | config |
| **Updates** | Channel (stable/beta), check now, last check, auto-download, version + build hash | config |
| **About** | Version, engine version, commit, licences, docs links, "copy system info" | read-only |

Rules: every setting has a one-line explanation; every setting that needs a restart says so
inline *before* you change it; a "Reset section" and a global "Reset all settings" exist; and
settings are exportable/importable as JSON (which also fixes the current five-key
`localStorage` fragmentation).

---

## 6. Cross-cutting specifications

### 6.1 Keyboard

| Shortcut | Action |
|---|---|
| `Cmd/Ctrl+K` | Command palette (also the shortcut discovery surface) |
| `Cmd/Ctrl+P` | Go to record/namespace (fuzzy) |
| `Cmd/Ctrl+Shift+F` | Focus filter bar |
| `Cmd/Ctrl+Enter` | Run query / execute |
| `Cmd/Ctrl+S` | Save query / commit inspector edit |
| `Cmd/Ctrl+Z` / `Shift+Z` | Undo / redo (trash, metadata edits) |
| `J` / `K` | Next / previous row |
| `Enter` | Open inspector |
| `Esc` | Close surface layering, in order: palette → drawer → tab |
| `[` / `]` | Previous / next result source |
| `Cmd/Ctrl+1..7` | Jump to rail destination |
| `?` | Shortcut cheatsheet |

`Cmd` on macOS, `Ctrl` elsewhere, resolved once from the platform and shown accordingly
(never "Ctrl" on macOS).

### 6.2 Jobs

Every `expensive`/`destructive` command returns a `jobId` immediately and streams
`job://progress { id, kind, done, total, unit, etaMs, phase }`. The StatusBar shows
`jobs N`; clicking opens a popover with per-job cancel. A job that ends in error surfaces a
**structured** message: what failed, which object, the engine's verbatim text (collapsible),
and the one next action. Never a raw exception string in a toast.

### 6.3 Errors and empty states

| Situation | UI |
|---|---|
| Backend unreachable | Full-width inline banner with **Retry** and the resolved endpoint; the app stays navigable |
| Transport lacks a capability | Control rendered disabled with the reason on hover/focus |
| Engine returned a domain error | Structured error block (object, operation, engine text, next action) |
| Empty namespace | Explainer + "Ingest" primary action + accepted formats |
| Empty result set | "0 results" with the filters that were applied and a one-click "relax filter" |
| Crash | Root error boundary → "something broke, your data is safe" + Copy diagnostics + Reload |
| First run | 3-step wizard, skippable, ends on a searchable sample corpus |

### 6.4 Window chrome per platform

| Platform | Approach |
|---|---|
| macOS | `titleBarStyle: Overlay`, `hiddenTitle: true`, **native traffic lights on the left** inside a 28 pt strip, content starts at x≈80 px. Do not draw your own controls. |
| Windows | Custom 32 px caption strip **with `decorations: true` extended frame** (keeps Snap Layouts, shake-to-minimise, DWM animations), Mica backdrop, native-proportioned 46×32 buttons on the right. |
| Linux | Native decorations. WebKitGTK does not have a reliable custom-chrome story; do not fight it. |

Persist `{x, y, w, h, maximized, monitorId}` and restore clamped to the current monitor set
(`window_state.rs` already sanitises; add the monitor check).

### 6.5 i18n

- One catalogue per locale as **JSON**, loaded lazily, with ICU plural/select support
  (`Intl.PluralRules` or `@formatjs/intl`), not a 1,705-line object literal.
- Locale drives `Intl.NumberFormat`/`DateTimeFormat`/`RelativeTimeFormat` for every number,
  byte size, duration and timestamp in the UI. No hand-rolled `fmtDateTime`.
- Language is an **app setting**, decoupled from the connection profile store.
- Ship ES + EN now; the key set must contain no hardcoded string (CI check: no literal text
  in `features/**` JSX longer than 24 chars — a lint rule, not a convention).
- RTL: `dir` is a document attribute set from locale from day one, even with no RTL locale
  shipped, so the layout uses logical properties (`margin-inline-start`, not `margin-left`).

### 6.6 Theming contract

Exactly three preference values: `light`, `dark`, `system` (default). `system` subscribes to
`prefers-color-scheme` **and** stays subscribed. `prefers-contrast: more` and `forced-colors`
have explicit handling. No `class="dark"` on `<html>` toggled by hand anywhere outside the
theme provider. Full token spec in [DESIGN-SYSTEM](../architecture/DESIGN-SYSTEM.md).

---

## 7. What we deliberately do not build

Recorded so future work does not drift back into these:

| Not building | Why |
|---|---|
| A chat UI | Agents consume the engine via MCP; the console's job is truth, not conversation. If chat is ever wanted, it is a separate product surface with its own IA. |
| A cloud sync / account system | Contradicts local-first and the privacy promise. |
| A general SQL client | Scope discipline; the engine has one query language (IQL). |
| A plugin system | No user has asked; it would freeze abstractions we have not validated. |
| Auto-updating *schema* migrations of user data | Engine-owned. The UI surfaces migrations, it does not invent them. |
| Gamified dashboards, decorative illustrations, marketing surfaces inside the app | P1: data owns the pixels. |

---

## 8. Migration map

| Today | Target | Action |
|---|---|---|
| 12 flat sidebar surfaces | 7 rail destinations + tabs | Re-home; no capability lost |
| `useState<Surface>` + localStorage | route tree | Port surface by surface |
| `WorkspaceShell.tsx` (1,453 LOC) | `AppShell` + per-feature routes | Delete after the last feature moves |
| 7 ad-hoc fetch sites | TanStack Query hooks per entity | Port alongside each feature |
| 5 localStorage stores | one config schema + keychain | Migrate on first run, then delete |
| 39 hand-written IPC wrappers | generated client from the manifest | Generate, then delete `vanta.ts` wrappers one family at a time |
| Read-only Indexes lens | Health → Indexes with actions | New |
| Props-drilled theme toggle | theme provider + Settings | New |
| 2 themes, no system | 3 preferences, 2 designed palettes | New |
| `prototype/` PNG reference | `docs/dev/desktop/` specs | Keep as a historical reference, do not extend |

The `prototype/vs00-*.png` screenshots stay in the repo as the "before" record; they are not
a design target any more.
