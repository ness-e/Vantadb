---
title: "DIST-18: Cerrar contradicción PROXY-01 y preparar publicación v0.10.0"
kind: task
status: completed
description: "Cerrada PROXY-01 (owner A4 → wontfix-archive.md), rotos ciclo dev-dep code_index, preparados vanta-proxy y vantadb-code para v0.10.0 y alineados release-plz.toml, release-manifest.json, PUBLISH.md, SURFACE_MANIFEST.md y release.yml."
id: DIST-18
---

# DIST-18 — Cerrar contradicción `PROXY-01` y preparar publicación `v0.10.0`

## Metadata

- **Plan:** `docs/dev/plans/2026-12-26-final-v0.10.0-cierre.md` (Wave 1, Task 9)
- **Prioridad:** 🟠 Alta · **Esfuerzo:** 🟡 1d
- **Review tier:** Adversarial (`docs/api/SURFACE_MANIFEST.md`, `.github/workflows/release.yml`)
- **Estado:** ✅ COMPLETED (2026-12-27)

## Cambios aplicados

- **Contradicción `PROXY-01` cerrada:** fila retirada de `docs/dev/Backlog.md` → `docs/dev/avance/activo/wontfix-archive.md` (decisión owner A4 2026-12-26); limpiadas referencias freeze/attic en `vanta-proxy/README.md`, `docs/user/operations/EXPERIMENTAL_FEATURES.md`, `docs/wiki/modules/proxy.md`, `scripts/setup-embeddings.ps1:426`, `scripts/docs/gen-surface-manifest.mjs` y `docs/api/SURFACE_MANIFEST.md`.
- **Ciclo dev-dep resuelto:** `benches/code_index.rs` movido a `vantadb-code/benches/code_index.rs` (comentario `:17` actualizado a `-p vantadb-code`); eliminados `vantadb-code = { workspace = true }` (`Cargo.toml:277`) y `[[bench]] name = "code_index"` (`Cargo.toml:381`).
- **Metadatos y holds `v0.10.0`:** quitado `publish = false` en `vanta-proxy/Cargo.toml` y `vantadb-code/Cargo.toml` con `repository`, `readme`, `keywords`, `categories`, `description`, `exclude`; creado `vantadb-code/README.md`; añadido `"vantadb-code"` a `WORKSPACE_DEP_TARGETS` en `scripts/docs/sync-workspace-version.mjs`; alineados holds `release = false` en `release-plz.toml`, `release-manifest.json` y `docs/dev/workflow/PUBLISH.md` (§DIST-06, 11 `publish = false` verificados).
- **Fan-out `release.yml`:** reactivados los 3 dispatches (`release-adapters.yml`, `release-providers.yml`, `release-binaries.yml`) con `-R "${{ github.repository }}"`.

## Verificación mecánica

- `node scripts/docs/gen-surface-manifest.mjs --write && --check` → `OK` (`25 surfaces`, `0.10.0`)
- `node scripts/docs/sync-workspace-version.mjs --check` → `OK: All 27 manifests synchronized with workspace version 0.10.0.`
- `pwsh -NoProfile -File scripts/validate-frontier.ps1` → `✅ 15 production rows · 7 doc features · 8 members — all resolved`
- `actionlint -shellcheck="" .github/workflows/release.yml` → exit `0`
- `cargo package --no-verify --allow-dirty` (`vantadb`, `vantadb-code`, `vanta-memory`, `vanta-proxy`) → exit `0` (4/4)
- `cargo check -p vantadb-code --benches` → exit `0` (`20.85s`)
- `node scripts/docs/check-links.mjs` (`0` broken markdown) + `node scripts/docs/check-docs.mjs` (`GATING: all clear`)

## Review (GATE - agente distinto, P2-01)

- **Tier:** Adversarial
- **Revisor:** subagente `research` independiente (`4e184fcd-5aa3-46a8-81f3-20ddc3e7111a`)
- **Ronda 1:** `REQUEST_CHANGES` — `PROXY-01` aún en `Backlog.md` (y observación sobre `Backlog-negocio.md`, que es WIP ajeno pre-existente).
- **Corrección:** retiradas `PROXY-01` y `DIST-18` de `Backlog.md` (`23 → 21`) y actualizado comentario `vantadb-code/benches/code_index.rs:17`. `Backlog-negocio.md` preservado intacto (ajeno).
- **Ronda 2:** **`APPROVE`** — ciclo dev-dep roto, metadatos y holds coherentes (`11` `publish = false`), fan-out `release.yml` reactivado con `-R`, sin `CARGO_REGISTRY_TOKEN` en `env:`, `DIST-18` y `PROXY-01` retiradas de `Backlog.md` (`23 → 21`).
