---
title: "FIND-241: wasm32 entra al gate de clippy (lint ya verde)"
kind: task
status: completed
description: "wasm32 no estaba en ningún gate de clippy. Medido en HEAD: clippy wasm32 pasa (binding y core con features wasm), así que el gate se agrega sin allowlist al job de lint de ci-rust.yml."
---

# FIND-241

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-codigo-rapido.md` (Task 7, wave 1)
- **Fuente:** fila `FIND-241` del Backlog
- **Esfuerzo:** 🟢 1-2h · **Prioridad:** 🟢 Nice-to-have · **Tipo:** CI/Lint
- **Medición:** `rg -n "cargo clippy" .github/workflows/ci-rust.yml` (fila, 2026-11-27) → 3 pasos, ninguno con `--target wasm32` · HEAD 2026-12-12: `cargo clippy -p vantadb-wasm --target wasm32-unknown-unknown` → exit 0 · `cargo clippy -p vantadb --target wasm32-unknown-unknown --no-default-features --features wasm` → exit 0
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, progreso, ci-cd-and-automation (SDP pinned CI), git-workflow-and-versioning, doubt-driven-development + `.opencode/references/clean-code-clean-architecture.md` Apéndice V + `.opencode/rules/release-ci.md`.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** job de lint de `.github/workflows/ci-rust.yml` (gate que falta), `vantadb/wasm` (consumer wasm32 real).
- **Referencias salientes:** `vantadb/wasm/Cargo.toml:27` (`vantadb = { features = ["wasm"] }`) y `:45` (`getrandom` con `wasm_js`) — el feature set que el gate usa.
- **Veredicto impacto:** bajo; se agrega cobertura de un target sin gate, sin cambiar código de producto.

## Contrato

`cargo clippy -p vantadb-wasm --target wasm32-unknown-unknown` y `cargo clippy -p vantadb --target wasm32-unknown-unknown --no-default-features --features wasm` pasan con `-D warnings`, y el job de lint de CI los ejecuta.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Corregir lint o gatear el target? | Gatear: el lint ya está verde en HEAD (exit 0 en ambos comandos). La premisa "falla en file.rs:146" no se reproduce hoy: era real en 2026-10 (no gateado justamente por eso) y se resolvió en el camino. Sin allowlist porque no hay warnings. Por evidencia. |
| 2 | ¿Lintar solo el binding o también el core? | Ambos: `-p vantadb-wasm` lintea solo el binding (las deps se compilan, no se lintean); el segundo comando lintea el CORE para wasm con el feature set real que usa el binding. |

## Invariantes de dominio

- **A preservar:** los pasos de clippy existentes no cambian; el nuevo paso es aditivo y acotado al target wasm32.
- **Deuda pendiente:** el step agrega tiempo de CI (compila wasm32); aceptado por ser el único gate del target.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga un gate ausente.

## Steps

1. ✅ Medir: clippy wasm32 verde en ambos comandos (exit 0).
2. ✅ Agregar el paso `Clippy wasm32 (core + wasm binding)` al job de lint con `rustup target add` + los dos comandos con `--locked -D warnings`.
3. ✅ `actionlint` del workflow → exit 0.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (medido local) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada · avance registrado |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-12.
- **Premisa (H-07):** el lint ya no falla (exit 0 medido); el gap del gate sí sigue vivo y es lo que se cierra.
- **Enfoque:** paso aditivo en el job existente, sin allowlist, con el feature set real del binding.
- **Cómo se probó:** dos corridas de clippy wasm32 (binding + core) exit 0 · actionlint exit 0.
- **Veredicto:** ✅ APPROVE.

## Notas

- El target `wasm32-unknown-unknown` ya estaba instalado en este host (rustup target list --installed).
