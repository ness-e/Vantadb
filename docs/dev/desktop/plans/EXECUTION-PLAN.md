---
title: Vanta Studio — Execution Plan
kind: plan
status: active
description: Atomic, verifiable execution plan for the Vanta Studio unfreeze, audit fixes and redesign — every task names its files and its green gate
tags: [desktop, plan]
---

# Vanta Studio — Execution Plan

**Rule: no task is done until its Verify column is green.** Statuses: `[ ]` pending ·
`[~]` in progress · `[x]` done and verified · `[!]` blocked (reason recorded inline).

Verify shorthand used below:

| Shorthand | Command (run from repo root unless noted) |
|---|---|
| `t` | `cd desktop && npm run typecheck` |
| `u` | `cd desktop && npm test` (node:test + vitest) |
| `ut <f>` | `cd desktop && npx vitest run <f>` |
| `b` | `cd desktop && npm run build` |
| `rc` | `cd desktop/src-tauri && cargo check` |
| `rt` | `cd desktop/src-tauri && cargo test` |
| `rclip` | `cd desktop/src-tauri && cargo clippy -- -D warnings` |
| `dg` | `node scripts/docs/check-docs.mjs` (exit 0) |
| `dl` | `node scripts/docs/check-links.mjs` (exit 0) |
| `gi` | `node scripts/docs/gen-index.mjs --check` (exit 0) |
| `ml` | markdownlint on the touched `.md` files (0 issues) |

---

## Phase 0 — Unfreeze ✅ (2026-10-29)

| ID | Task | Verify | St |
|---|---|---|---|
| P0-1 | Move `feature-freez/desktop` → `desktop`, delete `feature-freez/` | history preserved | [x] |
| P0-2 | Re-path 9 living references | `git grep feature-freez` clean exc. history | [x] |
| P0-3 | Restore CI: `desktop-frontend` + 3 OS bundles + `desktop-e2e` | YAML valid, inventory 17 | [x] |
| P0-4 | Dependabot npm + cargo (alerts-only) | YAML valid | [x] |
| P0-5 | WASM ambient types + vitest stub + Node-resolvable imports | `t`, `u` | [x] |
| P0-6 | `npm test` = `test:node` (87) + `test:unit` (90) | `u` 177 green | [x] |
| P0-7 | Audit + redesign + design-system + research + user docs | `dg dl gi ml` | [x] |
| P0-8 | `CI_POLICY.md` §5 documents the restored jobs; inventory count 18→17 (pre-existing breakage from `ed0b3fff0`) | `dg ml` | [x] |
| P0-9 | First local e2e run (14 specs): 8 pass, 6 fail — all 6 are **stale specs, app correct**: 5× proxy-dashboard (DESKTOP-44 made PROXY always-visible + i18n retitled panels to `TurnReports`/`Sesiones`, spec still asserted hidden + `Turn reports` + `Sesiones activas`); 1× multi-perfil (after lang=en+reload the spec looked up the Spanish `Ir a AJUSTES`). Specs updated to the vigente contract, suite **14/14 green** with from-scratch `dist-web` rebuild | `npm run test:e2e` | [x] |

---

## Phase 1 — Platform layer

Goal: the app behaves like installed software. Batches A (no new deps) and B (plugins/keychain)
run in parallel; C needs the release side.

### Batch A — no new dependencies

| ID | Task | Files | Verify | St |
|---|---|---|---|---|
| P1-6a | Root `ErrorBoundary` (class component, fallback with Reload + details) + mount in `main.tsx` | `desktop/src/components/layout/ErrorBoundary.tsx` (+test), `desktop/src/main.tsx` | `t`, `ut` | [x] |
| P1-6a2 | `TitleBar`: focus-visible rings, maximised-state glyph (`□`/`❐` via `tauri://resize`), uses `APP_NAME` | `desktop/src/components/layout/TitleBar.tsx` (+test) | `t`, `ut` | [x] |
| P1-7a | CSP additive hardening: `object-src 'none'`, `frame-src 'none'`, `base-uri 'self'` in `csp` + `devCsp`. `connect-src` **deliberately unchanged**: remote server profiles need arbitrary origins and narrowing would break them — tracked in P1-7b | `desktop/src-tauri/tauri.conf.json` | JSON valid, `b` | [x] |
| P1-10 | Single product name: `src/lib/appInfo.ts` (`APP_NAME="VantaDB Studio"`, version from `package.json`); footer + `TitleBar` + README use it | `desktop/src/lib/appInfo.ts`, `WorkspaceShell.tsx:939`, `TitleBar.tsx`, `desktop/README.md` | `t`, `u`, `ml` | [x] |

Verified 2026-10-29 (Batch A): `t` clean · new tests 6/6 (`ErrorBoundary` 3 + `TitleBar` 3) ·
`tauri.conf.json` parses · `ml` 0 issues · `dg/dl/gi` green (177 docs).

> Logo (2026-10-31, pedido owner): cara del Mark como logo — `desktop/public/mark.svg` (canónico: círculo `#FF5500` r46 + 2 píldoras `#000`, fondo transparente) + favicon en `index.html` + set bundle regenerado desde master 1024 (32/128/256/512/icon.png, 9 Square, StoreLogo, `icon.ico` 7 tamaños, `icon.icns` retina). Mismos filenames → `tauri.conf.json` intacto. In-app (splash `MarkStudio`, brand block) ya usaba la misma identidad. Chrome in-app (sidebar + TitleBar) usa `/mark.svg` directo. NOTA: el icono de barra de tareas de Windows sale del exe (icon.ico incrustado en compile-time) — tras cambiar los PNG hay que recompilar Rust (`cargo build` en `src-tauri`) con la app cerrada.

### Batch B — plugins, secrets, updater wiring (one worker, Rust-shell files)

> Status 2026-10-29: **complete and verified.** Frontend: `t` clean · vitest 117 green ·
> node:test 87 green. Rust: `cargo test` **113 passed, 0 failed** (98 lib incl. 4 new
> `logging::tests` + 2 `secrets` validation tests, 2 child_process, 11 server_client_mock,
> 2 server_connection_real) · `cargo fmt --check` clean · `cargo clippy --all-targets
> -D warnings` clean (isolated `target-clippy/` — see gotcha below).
>
> Two fixes applied over the worker's delivery during integration review: capability
> `dialog:default` tightened to `dialog:allow-open` + `dialog:allow-save` (identifiers
> verified against the installed crate permission files); P1-1c (panic hook) was **not**
> delivered and was implemented directly (`logging.rs` + `commands/crash.rs` +
> `crash.ts` + `CrashNotice.tsx` + 5 i18n keys es/en).
>
> Local-dev gotcha (recorded so it is not rediscovered): `cargo clippy` and `cargo test`
> must not interleave on the same `target/` of this isolated workspace (stale-fingerprint
> E0460/E0786). CI is unaffected (one command per job). Local rule: clippy always runs
> with `CARGO_TARGET_DIR=target-clippy/`.

| ID | Task | Files | Verify | St |
|---|---|---|---|---|
| P1-1a | `tauri-plugin-log` + `log` crate: `Cargo.toml`, builder registration, `log:default` capability | `desktop/src-tauri/*`, `desktop/package.json` (`@tauri-apps/plugin-log@^2`) | `rc`, `t` | [x] |
| P1-1b | `src/lib/logger.ts` (Tauri→plugin, web→console) + test | `desktop/src/lib/logger.ts` (+test) | `t`, `ut` | [x] |
| P1-1c | Panic hook → crash record in `app_log_dir` + "copy diagnostics" affordance on next start | `desktop/src-tauri/src/lib.rs` (or `logging.rs`) | `rt` | [x] |
| P1-3a | `tauri-plugin-dialog` + `tauri-plugin-fs`: Cargo, registration, least-privilege capabilities (derive scope syntax from the installed crate sources; document if dialog-picked paths need broad read scope) | `desktop/src-tauri/*`, `@tauri-apps/plugin-dialog/fs@^2` | `rc`, `t` | [x] |
| P1-3b | `src/lib/nativeFiles.ts`: `saveTextFile`/`openTextFile` (Tauri dialog+fs, web blob fallback) + tests with jsdom stubs | `desktop/src/lib/nativeFiles.ts` (+test) | `t`, `ut` | [x] |
| P1-3c | `ExportButtons` uses `saveTextFile` (behaviour identical, native picker in Tauri) | `desktop/src/components/export/ExportButtons.tsx` | `t`, `ut` | [x] |
| P1-2a | updater+process plugins + inert `plugins.updater` config (endpoints [], empty pubkey - boots, never checks) [x config; createUpdaterArtifacts deferred to P1-2c WITH signing keys: without a key the build would fail] |
| P1-2b | `src/lib/updater.ts` (pure `UpdateState` + thin invoke wrappers) + `UpdateBanner` mounted in `App.tsx` + tests | `desktop/src/lib/updater.ts` (+test), `UpdateBanner.tsx`, `desktop/src/App.tsx` | `t`, `ut` | [x] |
| P1-4a | `keyring` backend: `commands/secrets.rs` (`vanta_secret_set/get/delete`, service `com.vantadb.desktop`), registration, tests for pure validation only (no store access — headless CI has no backend) | `desktop/src-tauri/src/commands/secrets.rs`, `lib.rs` | `rt`, `rclip` | [x] |
| P1-4b | `src/lib/secrets.ts`: thin wrappers + pure `extractTokens`/`stripTokens` + tests | `desktop/src/lib/secrets.ts` (+test) | `t`, `ut` | [x] |
| P1-4c | `Settings.tsx` token field → keychain; first-run migration moves existing `localStorage` tokens to keychain and deletes them | `desktop/src/pages/Settings.tsx` | `t`, `ut` | [x] |

### Batch C — release side (blocked on owner input where noted)

| ID | Task | Verify | St |
|---|---|---|---|
| P1-2c | Signing: minisign keypair (backup procedure), updater manifest endpoint, enable config | updater e2e against staging manifest | [ ] |
| P1-8 | Authenticode (Azure Trusted Signing) + macOS notarisation CI path | signed installers install clean on all 3 OS | [!] blocked: no certificates provisioned |
| P1-5a | macOS overlay titlebar + native left traffic lights | manual pass on macOS | [ ] |
| P1-5b/c | Per-OS window config (Windows extended frame + Mica, Linux native) via build-time `--config` merge in CI | `b` on all 3 OS | [ ] |
| P1-5d | `window_state.rs` monitor clamp (restore contained in current monitor set) | `rt` (new test) | [x] MonitorRect + clamp_to_monitors puro (4 tests nuevos, 8/8 `cargo test --lib window_state`) |
| P1-9 | Portable mode: engine `--portable` flag, data dir next to executable, documented + tested | engine unit test + manual USB-stick run | [ ] |

> First-boot lesson (2026-10-30): plugin config (`plugins.updater`) is validated at RUNTIME init, not by cargo/tauri-build. Neither `cargo test`, clippy nor `tauri build` catches a missing section - only a real boot does. The updater plugin has no `active` kill-switch (2.14.1); inert = empty endpoints + empty pubkey (check() resolves None -> silent).

---

## Phase 2 — IPC manifest, jobs, capabilities [x]

> Completed 2026-10-30. Manifest 47 commands (43 + 4 Jobs) with `--check` green;
> registry + 4 job commands + chunked ingest pilot + cancellable ImportDrop UI;
> transport capability matrix + 3 gated surfaces. P2-7 (family-by-family command
> additions) stays queued — it consumes the manifest.

> P2-7 first family (snapshots, 2026-10-30): trait defaults + native
> create/list/restore (close→swap→reopen, no restart) + manager pass-throughs +
> 3 commands + manifest (50 total) + TS wrappers + map entries (incl. closing
> the pre-existing memory/embed gap: 13 commands with no entry at all) +
> TempDir roundtrip test. Boundary honored: FIND-287 (data/-only restore —
> deletes NOT rolled back), asserted in-test, messaged to the user.
>
> P2 friction fixes (systemic): F1 — `AppState: Default`, fixtures use update
> syntax; F2 — `gen-ipc.mjs` reads the family enum FROM the schema (new
> families = schema-only change, proven with `Jobs`+`Snapshots`); F3 — no
> `///`-line may start with `+ - *` or `N.` unless it IS a list (swept clean).
>
> "Non-executable" resolution (2026-10-30): Tauri-only branches ARE testable
> headless via `@tauri-apps/api/mocks` — 17 mockIPC tests + 1 WASM-gate test.
> Genuinely manual remainder (real WebView: keychain, dialogs, updater install,
> crash e2e, Tauri job flow) → `e2e/SMOKE-MANUAL.md` checklist.

| ID | Task | Verify |
|---|---|---|

| ID | Task | Verify |
|---|---|---|
| P2-1 | `desktop/ipc-manifest.json`: every command once (family/args/returns/risk/transports, schema-validated) [x] |
| P2-2 | `npm run gen:ipc` emits generated client + IPC-SURFACE.md, cross-checked vs lib.rs [x] |
| P2-3 | CI gate `desktop-ipc` (regen + diff --exit-code) [x] |
| P2-4 | `services/jobs.rs` registry + progress/ETA/cancel/result + job://progress events [x] |
| P2-5 | Pilot: chunked ingest_batch job + cancellable ImportDrop UI [x] |
| P2-6 | TransportCapabilities matrix + 3 gated surfaces (IQL/graph/history) [x] |
| P2-7 | Missing commands, family by family (parity table REDESIGN S4): snapshots x3 **[x]** (trait+native+manager+commands+manifest+wrappers+maps+roundtrip test, FIND-287 honored); scenes x2 **[x]** (`vanta_scene_write/edit` en `commands/memory.rs` via `scene_tools`, heat bump, manifest 53, wrappers + `unsupported` http/wasm, roundtrip 7/7); memory x3, search x3, recall x2, query_builder, graph x5, maintenance x10, bulk import x2, wiki x5, threads x6, dreams x5, skills x6, code x3, axioms x1 [ ] | rt + ut per family, manifest regenerated |

---

## Phase 3 - Shell, routing, theme [~]

> P3-3/P3-4 findings (2026-10-30, all verified):
> - TanStack v1: validateSearch output is DISCARDED for state unless createRouter gets search:{strict:true}; navigate() object form needs an explicit to:/.
> - useSearch/useNavigate must be scoped (from:/ + getRouteApi); unscoped useNavigate only types reducer fns.
> - The framework does NOT decode %2F on read: cleanSearch decodes ns/inspect/q (symmetric with navigate re-encoding).
> - Effect-kill: a recreated-every-render callback (App onError) in effect deps cancels in-flight fetches via cleanup while a loaded-ref guard blocks the retry = silent death. Fixed via dlRefs + regression test (inspect-route.test.tsx).
> - Routing step 1 = search-state (?s=...), NOT per-surface PATHS (shell must never remount; basepath-proof for /dashboard/). PATHS arrive with P3-5 AppShell; REDESIGN S2.2 stays the target.
> - Toasts deferred to P3-5 (no consumer yet); P3-4 = QueryClient + first useQuery migration.

| ID | Task | Verify |
|---|---|---|
| P3-1 | Additive role layer on `index.css` (affirmed values intact per daud01/FIND-24) [x] | `ml`-equivalent token review + `ut` contrast spot-check |
| P3-2 | Theme provider `src/lib/theme.ts` (light/dark/system, live OS-follow, 3-state toggle) + contrast/forced-colors CSS [x] | manual + `ut` |
| P3-3 | Search-state routing (?s=/?ns=/?inspect=/?q=) + useSurfaceRoute + ?inspect=/?q= sync + deep-link URLs + rutas.spec (4 e2e) [x] |
| P3-4 | QueryClient provider (desktop defaults) + useNamespaceCounts useQuery migration + mockIPC-proof Tauri branches stay green [x] |
| P3-5 | Rail (7 config-driven groups, 12 surfaces reachable, zero e2e drift) + StatusBar (connection identity + jobs count + version) + vanta_job_list [x rail+status; full AppShell layout split pending] |
| P3-6 | Ark primitives: Button, TextInput, Check, Toggle, Picker, TabSet, Modal, Hint, Meter + NavButton/StatusDot seed (all tested) [x core set; Textarea/Radio/Combobox/SplitPane/Toast/Banner/Panel deferred to first consumer] |
| P3-7 | Command palette v2 (destinations + actions + records + `?` map) | `ut` | [x] grupos NAV_GROUPS, registros con debounce, `?` atajos, recientes, gate PROXY (8 tests) |
| P3-8 | JobChip popover (progress + per-job cancel + Esc/outside dismiss) wired into StatusBar + jobCancel export + refreshJobs [x] |
| P3-9 | 11-section Settings (real: appearance/connections/search/embeddings/storage/jobs/privacy/keyboard/about; placeholders: editor/updates) + appConfig schema (snapshot/apply/export/import/reset, tokens never serialize) [x] |
| P3-10 | i18n JSON catalogs (901 keys/side, parity test, Intl format helpers) + with-attributes fix for node:test [x] |
| P3-11 | Delete `WorkspaceShell.tsx`, legacy stores, dead surface union | `t`, `u`, `b` |


> P3-5/P3-6 findings (2026-10-30):
> - Rail regroup keeps every legacy button 1:1 (labels/titles/roles) - the 18 e2e passed unchanged, proving zero selector drift.
> - StatusBar jobs count needs vanta_job_list (registry already had list(); 51st command).
> - Full AppShell layout split (TitleBar+Rail+Sidebar+main out of WorkspaceShell) and JobChip popover stay queued for P3-8; WorkspaceShell deletion stays P3-11.


> P3-6/P3-8/P3-9 findings (2026-10-30):
> - Ark v5 API: flat names (TabContent/TabList/TabTrigger, NOT Tabs*); Select needs collection + SelectValueText; machines settle async (fireEvent insufficient - user-event for pointer sequences, waitFor for state).
> - jsdom gaps: no ResizeObserver/scrollTo (stub per Ark-overlay test); Node26 workers have NO localStorage global (FIND-63 per-file stub pattern confirmed).
> - node:test + JSON imports need `with { type: "json" }` (ERR_IMPORT_ATTRIBUTE_MISSING) - verified across tsc/vitest/vite-build/node:test.
> - Full AppShell layout split + palette v2 + WorkspaceShell deletion stay queued (P3-11 blocked until P4-P8 extract surfaces).
> - Evolucion A en curso: [plan 2026-10-30](./2026-10-30-evolucion-linocut.md) (tokens shadow-overlay + panel-flat/nested, overlays a 2px, paneles planos, Anton solo display).
> - Evolucion A verificación visual+web (2026-10-30, 3 workers): Playwright 4 rutas 0 errores consola; hallazgo raíz — `App.css` daba sombra global a TODOS los botones (unlayered pisa utilidades) → press pasó a opt-in; rail NavButton plano (activo 2px ink); inputs a 1px `border-control` + `surface-inset`; grupo rail Memoria→Recuerdos (duplicado con superficie MEMORIA); daud01-temas actualizado al contrato (inputs inset + testigo `.press`); e2e **18/18**.

## Phase 4 — Data `[ ]`

| ID | Task | Verify |
|---|---|---|
| P4-1 | `DataTable` (Table+Virtual, sticky header, selection, tabular numerals) | `ut` + 10k-row scroll trace |
| P4-2 | Records tab: cursor pagination, sort/filter, server filter promote | `ut` + e2e |
| P4-3 | Inspector drawer on `?inspect=` (port existing 4 tabs) | `ut` + e2e |
| P4-4 | Ingest wizard (Source→Map→Run, dry-run, job progress; CSV/JSON/JSONL/`.vdbdump`/Parquet) | e2e with 100k-row file |
| P4-5 | Schema tab (`analyze_namespace`) | `ut` |
| P4-6 | Trash tab (restore/purge/retention) | `ut` |
| P4-7 | Bulk action bar (export, delete+undo, re-embed, copy) | `ut` + e2e |

## Phase 5 — Search `[ ]`

| ID | Task | Verify |
|---|---|---|
| P5-1 | Playground (modes, `top_k`, threshold, filters, saved queries) | `ut` + e2e |
| P5-2 | Result list + `ScoreChip` decomposition via `explain` | `ut` |
| P5-3 | Projection pane sharing selection with the list (P2 principle) | manual + e2e |
| P5-4 | Find similar + copy-as (JSON/JSONL/cURL/Python/TS) | `ut` |
| P5-5 | Per-stage latency readout | `ut` |
| P5-6 | Saved queries (persisted, `vanta://`-shareable) | `ut` + restart re-run test |

## Phase 6 — Graph `[ ]`

| ID | Task | Verify |
|---|---|---|
| P6-1 | Canvas limits (depth 2 / 250 nodes default, budget counter, layout+render time footer) | manual + perf trace |
| P6-2 | `ResultSet` with Graph/Table/JSON/Plan renderers preserving selection | `ut` |
| P6-3 | IQL console (autocomplete, history, parameters, saved queries) | `ut` |
| P6-4 | Stage-by-stage traversal inspector (per-hop cardinality + sample) | `ut` + manual |
| P6-5 | PageRank, degree, DAG, topo-sort, neighbours, remove-edge | `rt` + `ut` |
| P6-6 | Persisted Perspectives as versionable JSON | `ut` round-trip |

## Phase 7 — Health `[ ]`

| ID | Task | Verify |
|---|---|---|
| P7-1 | Metrics tab (p50/p95, QPS, cache, WAL, mmap, storage, sparklines) | `ut` |
| P7-2 | Indexes tab with rebuild/repair/audit actions | `rt` + e2e |
| P7-3 | Maintenance tab (all 10 ops as jobs with cost warnings) | `rt` + manual cancel |
| P7-4 | Snapshots tab (create/list/restore, typed confirmation) | `rt` + e2e | [~] UI en IndicesLens (SnapshotsTab, FIND-287 avisado, 2/2 ut); falta e2e del flujo |
| P7-5 | Audit tab (filters + export) | `ut` |
| P7-6 | "Needs attention" derivation for Overview (real signals only) | `ut` |

## Phase 8 — Memory + Agents `[ ]`

| ID | Task | Verify |
|---|---|---|
| P8-1 | Scenes list/current/read/query/**edit+write** | `rt` + `ut` |
| P8-2 | Threads list/read/send/delete/TTL purge | `rt` + `ut` |
| P8-3 | Dreams runs + promote/discard + consolidation diff | `rt` + `ut` |
| P8-4 | Review queue (contradictions + duplicates, merge/split/forget, `J/K E M X`) | `ut` + keyboard-only pass |
| P8-5 | Agents/MCP tab (server state, transport, port/bind, copyable snippets) | snippet paste-tested per client |
| P8-6 | API keys (create/name/revoke/scopes) | `rt` + `ut` |
| P8-7 | Wiki (folder ingest, per-file log, chunk viewer + re-embed) | e2e |
| P8-8 | Skills list/view/patch/create | `rt` + `ut` |
| P8-9 | Code index + search/explore | `rt` + `ut` |

## Phase 9 — Hardening + release `[ ]`

| ID | Task | Verify |
|---|---|---|
| P9-1 | `axe-core` on every route in Playwright, zero serious/critical | e2e |
| P9-2 | Keyboard-only critical-flow pass, shortcut map complete | manual |
| P9-3 | Visual regression baselines (light + dark × 3 densities) | e2e |
| P9-4 | Perf budget assertions in CI (chunk sizes, cold start) | CI green |
| P9-5 | Rust↔TS contract pair test (generated client vs real command output) | `rt` + `u` |
| P9-6 | `docs/user/desktop/` full user guide | `dg dl gi ml` |
| P9-7 | Per-OS installer smoke checklist | manual ×3 |
| P9-8 | Public release (signed installers, updater manifest, download page) | install→update→uninstall clean ×3 |

---

## Traceability

### Audit findings → tasks

| Finding | Tasks |
|---|---|
| S1 39-vs-88 gap | P2-1…P2-7 |
| S1 plaintext tokens | P1-4a/b/c |
| S1 no updater/signing/crash reporting | P1-1a/b/c, P1-2a/b/c, P1-8 |
| S1 no error boundary | P1-6a (+P3 route boundaries) |
| S1 12 flat surfaces | P3-3, P3-5 |
| S2 no routing | P3-3 |
| S2 prop drilling + 5 stores | P3-4, P3-9 |
| S2 no request layer | P3-4 (QueryClient), P4-2 |
| S2 visual language | P3-1, P3-6 |
| S2 dark-mode inversion | P3-1, P3-2 |
| S2 a11y gaps (titlebar, motion, alert, focus) | P1-6a2, P3-2, P9-1/2 |
| S2 i18n single file | P3-10 |
| S2 suite split/ungated | P0-5/6 (done), P9-4/5 |
| S3 CSP `https://*` | P1-7a (+P1-7b design) |
| S3 dummy embeddings | P2-6 (capability gating) + REDESIGN §4 ship-on rule |
| S3 broken README links | P0-7 (done) |
| S3 naming inconsistency | P1-10 |

### Research conclusions → tasks

| Conclusion | Tasks |
|---|---|
| Explainability surface empty in every product | P5-2, P5-5, P6-4 |
| Connection-anchored nav; per-connection workspace | P3-3, P3-5 |
| One playground, switchable modes; alpha slider | P5-1 |
| Score-per-result + saved queries missing everywhere | P5-2, P5-6 |
| ResultSet renderers must preserve selection | P6-2, P5-3 |
| Ingest wizard with mapping + dry-run (RAGFlow) | P4-4 |
| Contradiction/duplicate review queue | P8-4 |
| Memory as inbox (`J/K E M X`) | P8-4 |
| MCP snippets per client, keys with scopes, request log | P8-5, P8-6 |
| Jobs with progress/ETA/cancel, never bare spinners | P2-4, P2-5 |
| Destructive-action guardrails (typed confirmation) | P7-3, P7-4, P3-6 Dialog |
| Titlebar/snap/Mica standards, minisign updater, budgets | P1-2a/b, P1-5a/b/c, P9-4 |
| WCAG 2.2 AA, 24px targets, reduced motion, keyboard map | P3-1/2/6, P9-1/2 |

### Connections work (explicit, as requested)

| ID | Item | Status |
|---|---|---|
| C-1 | Bearer tokens leave `localStorage` for the OS keychain (P1-4a/b/c) | [x] |
| C-2 | Connection profiles keep working through the keychain migration (e2e multi-perfil green) [x] |
| C-3 | TransportCapabilities probe: HTTP/WASM honestly gate what they lack (P2-6) [x] |
| C-4 | Remote-origin policy: connect-src kept wide (remote profiles need it), additive CSP hardening done, Rust-side proxy design tracked as P1-7b [x decision] |
| C-5 | First-run token migration + settings export/import/reset (appConfig, tokens never serialize) [x] |
