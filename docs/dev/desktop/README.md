---
title: Vanta Studio — Desktop Engineering
kind: index
status: active
description: Index of the desktop app's engineering docs — audit, redesign, design system, roadmap and competitive research
tags: [desktop, architecture, index]
---

# Vanta Studio — Desktop Engineering

Everything about `desktop/` (the Tauri v2 app) that is not code.

| Document | Kind | Read it when |
|---|---|---|
| [reports/AUDIT-2026-10](reports/AUDIT-2026-10.md) | report | You need to know what is actually there, with file-level evidence and severity |
| [plans/REDESIGN](plans/REDESIGN.md) | plan | You are about to build anything — IA, architecture, features, settings |
| [architecture/DESIGN-SYSTEM](architecture/DESIGN-SYSTEM.md) | concept | You are touching a pixel, a token, a component, motion or accessibility |
| [architecture/IPC-SURFACE](architecture/IPC-SURFACE.md) | concept | You are adding, renaming or gating a Tauri IPC command |
| [plans/ROADMAP](plans/ROADMAP.md) | plan | You are picking the next thing to do |
| [research/](research/README.md) | research | You want the competitive evidence behind a decision |

Application-level docs (install, per-surface usage, troubleshooting) live in
[`docs/user/desktop/`](../../user/desktop/README.md). The app's own README is
[`desktop/README.md`](../../../desktop/README.md).

---

## Unfreeze log (2026-10-29)

The app was frozen 2026-10-16 (owner decision, `FIND-341`): moved to
`feature-freez/desktop/` with no features, no fixes and no CI. It was unfrozen on branch
`develop-desktop` and returned to the repository root.

What the unfreeze did, in order:

1. **Moved** `feature-freez/desktop` → `desktop` (198 files, history preserved) and removed
   `feature-freez/`.
2. **Re-pathed 9 living references** that still pointed at the frozen location:
   `.cargo/audit.toml`, `osv-scanner.toml`, `release-plz.toml`, `docs/api/PROXY.md`,
   `docs/user/troubleshooting.md`, `vantadb-ts/README.md`, `vantadb-wasm/README.md`,
   `vantadb-wasm/e2e/e2e-persistence.mjs`, `src/backends/rocksdb_backend.rs`.
   (`CHANGELOG.md` and the dated revision note in
   `docs/user/operations/EXPERIMENTAL_FEATURES.md` are historical records and were left
   untouched.)
3. **Restored CI** in `.github/workflows/platform-ops.yml`: the three OS bundle jobs that the
   freeze deleted, **plus two jobs the app never had** — `desktop-frontend` (typecheck + unit
   tests + build) and `desktop-e2e` (Playwright against the real `vanta-cli server`). The
   workflow file count stays at 18, so the inventory gate is unaffected.
4. **Restored dependency monitoring**: Dependabot entries for `desktop/` (npm) and
   `desktop/src-tauri` (cargo, isolated workspace with its own lockfile), alerts-only to match
   the repository-wide policy in `.github/dependabot.yml`.
5. **Made the test suite runnable and gated.** It was green only on a machine that had built
   the wasm package, and nine `node:test` files were excluded from vitest and invoked by no
   script at all. Fixed with `src/types/vantadb-wasm.d.ts`, `test-stubs/vantadb-wasm.ts`, two
   explicit `.ts` imports, and `npm test` = `test:node` + `test:unit`.
6. **Documented** the restored jobs in
   [`docs/dev/operations/CI_POLICY.md`](../operations/CI_POLICY.md) §5 and fixed the app README's
   links to documentation that no longer exists.

Verified at unfreeze: `npm run typecheck` clean · `npm test` **177 tests** green (87
`node:test` assertions + 90 vitest) · `npm run build` clean · docs gate green.

Verified 2026-10-29 (Batch A+B + e2e): `npm test` **204 tests** green (87 node:test +
117 vitest) · `npm run test:e2e` **14/14 green** locally against release `vanta-cli`
(P0-9: 6 stale specs fixed, app behavior correct in all 6) · `cargo fmt --check` clean ·
`cargo clippy --all-targets -- -D warnings` clean · `cargo test` **113 passed, 0 failed**
(98 lib + 2 sidecar-spawn + 11 server-mock + 2 real-server) with the CI recipe's
sidecars built locally · `cargo test` was unrunnable on a clean clone before (tauri-build
rejects the gitignored `binaries/` globs) — sidecars are a documented local prerequisite now.

Verified 2026-10-30 (P2: manifest + jobs + capabilities + snapshots): gen-ipc --check green (50 commands, drift fails loud) - npm test 239 green (87 node:test + 152 vitest, incl. 17 mockIPC Tauri-branch tests + 1 WASM-gate test) - test:e2e 14/14 green - cargo test 124 passed, 0 failed (109 lib incl. snapshots close/swap/reopen roundtrip) - clippy zero warnings (isolated target-clippy/).

Verified 2026-10-30 (P3-5 rail+status, P3-6 seed): 7 config-driven groups (12 surfaces reachable, 18 e2e unchanged) - StatusBar (identity + jobs + version) + vanta_job_list (51 commands) - NavButton + StatusDot seed - npm test 277 green (87 node + 190 vitest) - test:e2e 18/18 - cargo test 124 passed, 0 failed.

Verified 2026-10-30 (P3-5 rail+status, P3-6/8/9/10): JobChip popover + 9 Ark primitives + 11-section Settings + appConfig schema + i18n JSON (901 keys) + ConnectionSidebar split - npm test 303 green (87 node + 216 vitest) - test:e2e 18/18 green - cargo test 124 passed (unchanged, no Rust this turn).

Verified 2026-10-30 (P3-1/P3-2/P3-3/P3-4): additive token layer (daud01 values intact) - theme.ts light/dark/system + 3-state toggle (9 tests) - TanStack single-route tree with validated search (?s=/?ns=/?inspect=/?q=) - QueryClient + useNamespaceCounts migration - npm test 263 green (87 node + 176 vitest) - test:e2e 18/18 green (incl. new rutas.spec.ts: shareable URLs, ?inspect= cold open, back/forward, invalid-?s= fallback).

## Where things are

| Path | What |
|---|---|
| `desktop/src/` | React frontend (Vite 7 + Tailwind 4) |
| `desktop/src/transport.ts` | the three-backend abstraction (IPC / HTTP / WASM) |
| `desktop/src-tauri/src/connections/` | connection supervision (native, server, sidecar) |
| `desktop/src-tauri/src/commands/` | IPC commands — one per manifest entry, no business logic |
| `desktop/src-tauri/capabilities/default.json` | window permissions |
| `desktop/e2e/` | Playwright specs + the `serve.mjs` harness |
| `desktop/DESIGN_DECISIONS.md` | binding decisions on tokens, theming and icons |

## Conventions

- **Wire contracts are tested twice**: Rust asserts the exact JSON (`connections/types.rs`),
  TypeScript asserts its mapping (`vanta-http-map.test.ts`, `vanta-wasm-map.test.ts`). Change
  one, change both.
- **Pure logic is React-free** and lives next to its consumer as `*-core.ts` with a test. That is
  what makes the frontend refactorable.
- **A new engine tool is not done until it has a manifest entry** (see
  [plans/REDESIGN §2.3](plans/REDESIGN.md)) — the gap between 82 engine tools and 39 IPC
  commands is what the manifest exists to prevent.
