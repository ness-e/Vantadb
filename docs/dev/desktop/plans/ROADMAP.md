---
title: Vanta Studio — Roadmap
kind: plan
status: active
description: Phased execution plan for the Vanta Studio redesign, with per-phase exit criteria and task IDs, ordered so each phase is shippable on its own
tags: [desktop, plan]
---

# Vanta Studio — Roadmap

**Inputs:** [AUDIT](../reports/AUDIT-2026-10.md) · [REDESIGN](REDESIGN.md) · [DESIGN-SYSTEM](../architecture/DESIGN-SYSTEM.md)

Sizing is relative (`S` ≈ half a session, `M` ≈ one session, `L` ≈ two or more), not a date
promise. Every phase ends with a green gate and is independently shippable: no phase leaves the
app in a state that cannot run.

---

## Phase 0 — Unfreeze and foundations ✅ (2026-10-29)

**Goal:** the app lives at `desktop/`, is tested in CI, and the docs tell the truth.

| ID | Task | State |
|---|---|---|
| P0-1 | `git mv feature-freez/desktop desktop`; delete `feature-freez/` | done |
| P0-2 | Re-path the 9 living references to the old location | done |
| P0-3 | Restore desktop CI: 5 jobs in `platform-ops.yml` (`desktop-frontend`, 3 OS bundles, `desktop-e2e`) | done |
| P0-4 | Dependabot entries for `desktop/` (npm) and `desktop/src-tauri` (cargo), alerts-only per repo policy | done |
| P0-5 | Fix the suite: ambient wasm types, vitest resolution stub, Node-resolvable imports | done |
| P0-6 | Run the 9 orphaned `node:test` files — `npm test` now = `test:node` + `test:unit` | done |
| P0-7 | Audit + redesign + design-system + research docs under `docs/dev/desktop/` | done |
| P0-8 | Document the restored jobs in `CI_POLICY.md` | done |

**Exit criteria:** `npm run typecheck`, `npm test` (177 tests), `npm run build` all green;
docs gate green; workflow inventory count unchanged (18).

**Deliberately deferred:** the Playwright suite needs a `vanta-cli` build; it runs in CI but
has not been exercised locally with the new wiring yet. Treat the first CI run as the proof.

---

## Phase 1 — Platform layer

**Goal:** the app behaves like an installed desktop application, not a web page in a frame.
Depends on nothing else and unblocks a public build.

| ID | Task | Size | Notes |
|---|---|---|---|
| P1-1 | `tauri-plugin-log` + panic hook + "copy diagnostics" on next start | M | no network, file log in `app_log_dir` |
| P1-2 | `tauri-plugin-updater` + minisign artefacts + channels `stable`/`beta` | L | needs key generation and a backup procedure documented in `UPDATER_ENABLEMENT` |
| P1-3 | `tauri-plugin-dialog` + `tauri-plugin-fs` with scoped permissions | M | native import/export pickers replace the blob-download hack in `CommandPalette.tsx:79-90` |
| P1-4 | **Keychain**: `keyring` service + IPC; migrate existing `localStorage` tokens on first run, then delete them | L | closes audit S1 #2 |
| P1-5 | Platform-correct window chrome (macOS overlay + left traffic lights, Windows extended frame + Mica, Linux native) | L | close/verify `window_state.rs` monitor clamp |
| P1-6 | Root + per-route error boundaries | S | closes audit S1 #4 |
| P1-7 | CSP narrowing: drop `https://*`, inject the configured remote origin per window | M | closes audit S3 |
| P1-8 | Signing pipeline: Authenticode (Azure Trusted Signing) + macOS notarisation | L | can run in parallel; blocks only the public release |
| P1-9 | Portable mode (`--portable`) | S | differentiator for a local-first memory tool |

**Exit criteria:** an installed build updates itself from a signed manifest; a crash produces a
readable log; no credential exists in `localStorage`; the titlebar obeys each OS; the window
survives being restored onto a disconnected monitor.

---

## Phase 2 — IPC manifest, jobs, capabilities

**Goal:** the 39-vs-88 gap becomes structurally impossible.

| ID | Task | Size | Notes |
|---|---|---|---|
| P2-1 | `ipc!` macro + manifest with family/risk/transport metadata | L | single source of truth |
| P2-2 | Codegen → `shared/ipc/generated.ts` + `docs/dev/desktop/IPC-SURFACE.md` | M | `npm run gen:ipc` |
| P2-3 | CI gate: generated files must be current | S | same pattern as the docs index gate |
| P2-4 | Job registry (`services/jobs.rs`) + `job://*` events | L | progress, ETA, cancel, result |
| P2-5 | Route every `expensive`/`destructive` command through jobs | M | import, reindex, vacuum, snapshot, wiki ingest |
| P2-6 | `TransportCapabilities` probe + UI gating (disabled control + reason) | M | native/http/wasm parity |
| P2-7 | Add the missing commands, family by family, against the §4 parity table | L | ~40 commands to reach full coverage |

**Exit criteria:** `IPC-SURFACE.md` lists the same commands as the manifest, generated; every
engine tool is either exposed or listed in REDESIGN §4 "deliberate exclusions"; no UI action
fails with "unknown command".

---

## Phase 3 — Shell, routing, theme

**Goal:** replace the 1,453-line `WorkspaceShell` with a routed skeleton that can host the
features. Nothing user-facing improves yet except navigation and theming.

| ID | Task | Size | Notes |
|---|---|---|---|
| P3-1 | Tokens: rewrite `index.css` to the DESIGN-SYSTEM scale (light + dark as separate ramps) | M | keeps the brand, changes application |
| P3-2 | Theme provider: 3 preferences, live `system`, `prefers-contrast`, `forced-colors`, reduced motion | M | |
| P3-3 | TanStack Router route tree (REDESIGN §2.2) + redirects from the old surfaces | M | each route restorable |
| P3-4 | Providers: QueryClient, theme, i18n, toasts | S | |
| P3-5 | `AppShell` = TitleBar + Rail (7) + Sidebar + main + StatusBar | L | replaces `WorkspaceShell` |
| P3-6 | `shared/ui` primitives (Button, Input, Select, Checkbox, Badge, Tooltip, Kbd, Tabs, Panel, SplitPane, Drawer, Dialog, Toast, Banner, EmptyState, Skeleton) | L | Ark UI underneath |
| P3-7 | Command palette v2: destinations + actions + records + `?` shortcut map | M | |
| P3-8 | StatusBar + JobChip wired to Phase 2 jobs | S | |
| P3-9 | Settings route with all 10 sections; config schema + migration from the 5 `localStorage` keys | L | replaces 5 ad-hoc stores |
| P3-10 | i18n: JSON catalogues, ICU plurals, `Intl` formatters, no hardcoded JSX strings (lint rule) | L | |
| P3-11 | Delete `WorkspaceShell.tsx`, `preferences.ts`, the legacy surface union | S | after the last feature migrates |

**Exit criteria:** every old surface is reachable at a real URL; theme switches live with the
OS; `prefers-reduced-motion` is honoured; a record can be linked (`?inspect=`) and survives a
reload; the shell route loads ≤200 kB gzip.

---

## Phase 4 — Data surface

**Goal:** the highest-frequency screen, and the one the current card grid fails at.

| ID | Task | Size | Notes |
|---|---|---|---|
| P4-1 | `DataTable` on TanStack Table + Virtual (sticky header, columns, zebra, selection) | L | reuses `batchSelection` |
| P4-2 | Records tab with cursor pagination + client sort/filter + server filter promote | L | reuses `filters-core` |
| P4-3 | Inspector drawer (General/Metadata/Vector/Payload) over `?inspect=` | M | port existing tabs |
| P4-4 | Ingest wizard: Source → Map → Run, dry-run, job progress | L | CSV/JSON/JSONL/`.vdbdump`/Parquet |
| P4-5 | Schema tab (`analyze_namespace`: fields, types, null rate) | M | new capability |
| P4-6 | Trash tab (restore, purge, retention) | S | |
| P4-7 | Bulk actions bar (export selection, delete, re-embed, copy) | M | |

**Exit criteria:** 10 000 rows scroll at 60 fps; a bulk import of 100 k rows is cancellable and
reports progress; deleting 500 records offers undo.

---

## Phase 5 — Search surface

**Goal:** the product's signature screen — the one thing no competitor does.

| ID | Task | Size | Notes |
|---|---|---|---|
| P5-1 | Playground: mode segmented control, `top_k`, threshold, filter builder, saved queries | L | adds `search_with_method`/`search_multi` |
| P5-2 | Result list with `ScoreChip` → decomposition (vector/BM25/RRF/graph/rerank) | L | uses `explain` |
| P5-3 | Projection pane sharing selection state with the result list | L | `useProjection` + worker already exist |
| P5-4 | "Find similar", copy-as (JSON/JSONL/cURL/Python/TS) | M | extends `copy-as.ts` |
| P5-5 | Per-stage latency readout | M | new telemetry from the engine call |
| P5-6 | Saved queries (persisted, shareable via `vanta://`) | M | differentiator: nobody ships it |

**Exit criteria:** selecting a result in the table highlights its point in the projection and
vice versa; every result can state why it ranked where it did; a saved query re-runs identically
after a restart.

---

## Phase 6 — Graph surface

| ID | Task | Size | Notes |
|---|---|---|---|
| P6-1 | Canvas: layout selector, depth, node limit + budget counter, colour/size-by, minimap | L | keep three/r3f, add limits |
| P6-2 | `ResultSet` with 4 renderers (Graph/Table/JSON/Plan) preserving selection | L | the P2 principle |
| P6-3 | IQL console: CodeMirror, autocomplete, history, parameters, saved queries | M | |
| P6-4 | Stage-by-stage traversal inspector | L | differentiator |
| P6-5 | Graph algorithms: PageRank, degree, DAG, topo-sort, neighbours, remove-edge | M | unexposed today |
| P6-6 | Persisted Perspectives (node/edge scope, styling, saved phrases) as a versionable JSON file | L | Bloom-style, reviewable |

**Exit criteria:** > 2 000 nodes shows a warning and offers aggregation rather than freezing; a
multi-hop query shows per-hop cardinality; switching renderer never loses selection.

---

## Phase 7 — Health surface

| ID | Task | Size | Notes |
|---|---|---|---|
| P7-1 | Metrics tab: p50/p95 latency, QPS, cache, WAL, mmap, storage + sparklines | M | extends `useMetricsPoll` |
| P7-2 | Indexes tab with actions: rebuild, repair text index, audit text index | M | closes the read-only lens |
| P7-3 | Maintenance tab: flush, compact WAL, compact layout, vacuum, purge expired, rehydrate | M | all as jobs with cost warnings |
| P7-4 | Snapshots tab: create/list/restore with typed confirmation | M | |
| P7-5 | Audit tab with filters + export | S | |
| P7-6 | "Needs attention" derivation for the Overview | M | real signals only |

**Exit criteria:** every maintenance operation available in the engine is reachable, cancellable
where safe, and reports a structured result; restoring a snapshot requires typing the label.

---

## Phase 8 — Memory and Agents surfaces

| ID | Task | Size | Notes |
|---|---|---|---|
| P8-1 | Scenes: list, current, read, query, **edit/write** | L | adds `scene_write`/`scene_edit` |
| P8-2 | Threads: list, read, send, delete, TTL purge | L | entirely unexposed today |
| P8-3 | Dreams: runs, promote/discard, consolidation diff | M | |
| P8-4 | Review queue: contradictions + duplicates, merge/split/forget, keyboard-first | L | the market gap |
| P8-5 | Agents/MCP: server state, transport, port/bind, copyable client snippets | M | |
| P8-6 | API keys: create/name/revoke/scopes | M | |
| P8-7 | Wiki: folder ingest, per-file log, chunk viewer + re-embed | L | |
| P8-8 | Skills: list/view/patch/create | M | |
| P8-9 | Code: index a repo, search/explore the graph | M | |

**Exit criteria:** an agent-facing capability exists in the UI with the same reach as the MCP
tool, and every snippet is copy-paste correct for at least Claude Desktop, Cursor and opencode.

---

## Phase 9 — Hardening and release

| ID | Task | Size | Notes |
|---|---|---|---|
| P9-1 | `axe-core` in Playwright on every route; zero serious/critical | M | automated a11y gate |
| P9-2 | Keyboard-only pass through the critical flow; shortcut map complete | M | |
| P9-3 | Visual regression baselines (light + dark, 3 densities) | M | |
| P9-4 | Performance budget assertions in CI (chunk sizes, cold start) | M | |
| P9-5 | Rust↔TS contract pair test (the generated client against real command output) | M | closes the last test gap |
| P9-6 | `docs/user/desktop/` user guide (install, first run, per-surface how-to, troubleshooting) | L | the README links to it today and it does not exist |
| P9-7 | Installer smoke checklist per OS (`INSTALLER_SMOKE_CHECKLIST` equivalent) | M | |
| P9-8 | Public release: signed installers, updater manifest, download page | L | |

**Exit criteria:** WCAG 2.2 AA verified (automated + manual), performance budget green, a clean
machine can install, update and uninstall the app on all three OS families.

---

## Dependency graph

```
P1 ─┐
    ├─► P2 ─► P3 ─┬─► P4 ─► P5 ─► P6
    │             ├─► P7
    │             └─► P8
    └─────────────────────► P9 (needs P3+ to be meaningful)
```

P1 and P2 are independent of each other and of the UI; they can run in parallel with P3's token
and router work.

## Ordering rationale

1. **Platform first** (P1) — an app that cannot update, log or hold a secret is not shippable no
   matter how good the table is.
2. **Contract second** (P2) — every later phase consumes generated clients; doing it after the
   features means rewriting them.
3. **Shell third** (P3) — the token/theme work is a prerequisite for judging every screen after
   it, and it is what makes the app feel different on day one.
4. **Data before Search before Graph** (P4 → P6) — frequency of use, and each reuses the previous
   one's primitives (`ResultSet` starts in P5 and is generalised in P6).
5. **Memory and Agents last** (P8) — largest surface, least used by a new user, and it benefits
   from every primitive built before it.
