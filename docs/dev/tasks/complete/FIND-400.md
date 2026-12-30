---
title: "FIND-400: README afirma entorno de benchmark versionado"
kind: task
status: completed
description: "README.md:534 afirmaba «environment versioned in-repo» para las cifras §1 del Stress Protocol, cuando BENCHMARKS.md:20 dice que GitHub rota el hardware del runner y los valores son run-scoped. Se corrige SOLO esa línea: harness y comando versionados; runner CI-hosted ubuntu-latest run-scoped, con link al ancla §1 de BENCHMARKS."
---

# FIND-400: README afirma entorno de benchmark versionado

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md (Task 2)
- **Fuente:** Backlog.md:202 (fila FIND-400) · Origen: docs/dev/reviews/audit-deep-w5-docs-20261020-033416.md:46
- **Esfuerzo:** 🟢 2h
- **Prioridad:** 🟡 Media
- **Tipo:** Docs
- **Turns estimados:** 3
- **Medición:** `rg -n "environment versioned in-repo" README.md` → `README.md:534`
- **Creado:** 2026-12-17T00:28
- **last-synced:** 2026-12-17T00:32
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Lectores del README (§ Benchmarks & Performance Baseline, tabla 10K×128d) |
| Callees | `docs/user/operations/BENCHMARKS.md` §1 (caveat en :20), `tests/certification/stress_protocol.rs`, `.github/workflows/certification.yml:107` |
| Implicaciones | Solo cambia prosa del README. No cambian las cifras (§1: 0.9560, 1.2 ms, 4.88x), no cambia la API, no se toca `BENCHMARKS.md`, no cambia el harness |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `README.md` (621 L), `docs/user/operations/BENCHMARKS.md` (:1-60), `.github/workflows/certification.yml` (:85-134), `.gitignore` (:55-84), `tests/certification/stress_protocol.rs` (:1-60), `scripts/docs/check-links.mjs` (:1-80)
- **Archivos referenciados hacia dentro:** `README.md:534` enlaza a `docs/user/operations/BENCHMARKS.md` (§1/§2); `BENCHMARKS.md:22` referencia el job `stress-protocol` de `certification.yml`
- **Archivos que referencian a los editados:** `rg -n "BENCHMARKS\.md#"` → `docs/user/COMPARISON.md:61` ya usa el ancla `#-1-core-engine-certification-results-rust` (convención verificada); `rg -n "versioned in-repo"` → solo `README.md:534` (sin frase gemela en `README_ES.md`)
- **Veredicto impacto:** bajo — una línea de prosa en `README.md`; ninguna cifra ni documento normativo cambia.

## Contrato

"`rg -n 'versioned in-repo' README.md` ya no afirma que el entorno está versionado: `README.md:534` dice que están versionados el harness y el comando, que el runner es CI-hosted y run-scoped (GitHub-hosted `ubuntu-latest`, hardware rotativo) y enlaza la caveat de §1; `docs/user/operations/BENCHMARKS.md` queda intacto; `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` pasan."

## Spec

N/A — tarea 100% docs: no agrega símbolos ni contratos públicos. La redacción ya está fijada por el contrato y por `BENCHMARKS.md:20` (run-scoped), así que no hay decisión técnica abierta.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** las cifras publicadas (§1: 0.9560, 1.2 ms, 4.88x) no se tocan; no se promete reproducibilidad del runner; `BENCHMARKS.md` no se edita; ningún archivo de otro carril entra en el commit.
- **Comandos de verificación:** `rg -n "versioned in-repo" README.md` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `git diff --stat` (solo `README.md` + task file).
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-400: ...` |
| `lastAction` | Último step ✅ |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido: línea corregida + `rg` sin la afirmación de entorno + gates de docs verdes |
| **Commit** | Commit atómico (1 línea de README + task file), conventional commit, índice aislado, verificación por contenido |
| **Release** | N/A — tarea docs sin release (justificado en Notas) |

## Herramientas necesarias
- shell (`rg`, `node scripts/docs/*.mjs`)
- **Skills cargadas (SDP):** campaign-executor · progreso · performance-optimization (pin) · incremental-implementation · test-driven-development · context-engineering · source-driven-development · doubt-driven-development

## Investigation Notes

- `BENCHMARKS.md:20`: «GitHub rotates the underlying runner hardware — treat these values as run-scoped certification output, not a fixed-machine baseline.» El README decía lo contrario.
- `certification.yml:107`: el job `stress-protocol` corre en `runs-on: ubuntu-latest`.
- `.gitignore:70`: `/data/*` (con `!/data/README.md`) → los datos del runner no están versionados.
- `stress_protocol.rs` genera los datasets on the fly con RNG sembrado (SEED=2024): el harness y el comando son reproducibles; la máquina no.
- Ancla de §1 usada por `docs/user/COMPARISON.md:61`: `#-1-core-engine-certification-results-rust`.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: solo prosa en README; sin input de usuario, auth, dependencias ni storage.
- [ ] **PERFORMANCE** — no aplica: no se toca ningún hot path del motor (cambio documental). El pin SDP `performance-optimization` se cumple leyendo la evidencia de la caveat (runner rotativo, no baseline), sin benchmark que correr.

## Steps

### Step 1: Corregir la línea 534
- **Archivos:** `README.md`
- **Acción:** reemplazar «bench file + environment versioned in-repo» por la redacción harness/comando versionados + runner CI-hosted run-scoped, con link al ancla §1 de `BENCHMARKS.md`.
- **Verify:** `rg -n "versioned in-repo" README.md` → solo habla de harness y comando
- **Estado:** ✅ COMPLETED

### Step 2: Gates de documentación
- **Archivos:** `README.md`
- **Acción:** correr los gates offline de docs y confirmar que no hay otros "versioned in-repo".
- **Verify:** `node scripts/docs/check-docs.mjs` → exit 0 · `node scripts/docs/check-links.mjs --max-broken=1` → exit 0 (el `broken=1` es pre-existente, fuera de zona: `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`)
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 0).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** P2-01 exige contexto distinto; este carril no puede lanzar subagentes (toolset sin `subagent`) → fallback declarado: `doubt-driven-development` **degradado** (prompt adversarial sobre ARTIFACT + CONTRATO, sin CLAIM) + escalado al owner. Waiver: owner Eros, ref `FIND-400` (carril docs wave 0). No se registra como review fresh.
- **Premisa (H-07):** confirmada — antes: `rg -n "environment versioned in-repo" README.md` → `:534`; ahora: `rg -n "versioned in-repo" README.md` → `:534` solo «the harness and its command are versioned in-repo; the runner environment is not»; contraste intacto: `rg -n "not a fixed-machine baseline" docs/user/operations/BENCHMARKS.md` → `:20`.
- **Enfoque:** corregir solo la línea que miente. Alternativa cara (versionar un JSON de entorno de referencia) descartada: `ubuntu-latest` rota el hardware igual y el número seguiría sin ser baseline reproducible.
- **Cómo se probó:** `git diff --stat README.md` → 1 insertion(+), 1 deletion(-) · `node scripts/docs/check-docs.mjs` → exit 0 · `node scripts/docs/check-links.mjs --max-broken=1` → exit 0 · `BENCHMARKS.md` sin tocar por este carril.
- **Hallazgos adversariales:** (1) el ancla §1 no la valida `check-links` (strippea el fragmento) → convención ya usada en `docs/user/COMPARISON.md:61`; trade-off aceptado. (2) `check-links` sin budget falla por un link roto pre-existente fuera de zona (`docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`) → no accionable acá; se declara y escala. (3) `campaign_verify_cmd` devolvió `exitCode: -1` → verificación por shell declarada arriba.
- **Veredicto:** ✅ approve **degradado** (no fresh-context) — pendiente de confirmación del owner.

## Notas
- Release N/A: el cambio es documental; no altera binarios ni API.
- `README_ES.md` no contiene la frase (rg) → no hay gemela fuera de zona.
