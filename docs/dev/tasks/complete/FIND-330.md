---
title: "FIND-330: cleanup post-publish de los adapters — READMEs, FRAMEWORKS.md y los 7 proyectos PyPI"
kind: task
status: completed
description: "Los 7 READMEs de adapters ya no decían 'Not on PyPI'; FRAMEWORKS.md tenía el aviso stale, baseline 404 y pins viejos, corregidos con evidencia in-repo. Se documenta que el publish es por token (TP ×7 no verificable desde el repo) y la rotación del token como acción del owner. Review P2-01: ❌ inicial solo bookkeeping, corregido y aprobado."
---

# FIND-330: cleanup post-publish de los adapters

## Metadata

- **Plan file:** ninguno activo (el plan pasado por el orquestador, `docs/dev/plans/2026-12-19-hnsw-insert-optimization.md`, está archivado y no toca esta tarea; el contrato es el del orquestador).
- **Fuente:** fila `FIND-330` de `docs/dev/Backlog.md:173` (origen: ventana publish 2026-10-08) + contrato del orquestador 2026-12-20.
- **Esfuerzo:** 🟢 1-2h.
- **Prioridad:** 🟡 P2.
- **Tipo:** Docs.
- **Turns estimados:** 6.
- **Medición:** `rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` → **1 hit** (`docs/user/FRAMEWORKS.md:148`; los 7 READMEs de `integrations/`: 0 hits) [antes] · **0 hits** [al cerrar].
- **Creado:** 2026-12-20
- **last-synced:** 2026-12-20
- **Estado (task status):** ✅ COMPLETED (review P2-01 ✅ approve)
  - El contador WIP del server está inflado por task files archivados (bug conocido): no se puede claim. El orquestador asignó la tarea; único carril sobre la zona.
- **Incógnitas (uphill):** 0 abiertas (la de Trusted Publishers se resolvió: no verificable desde el repo → acción del owner).
- **Pendientes (downhill):** 0 al cerrar.
- **SDP:** v3, `phase=BUILD`, keywords `["adapters","PyPI","README","Trusted Publishing"]` → 8 skills devueltas (`campaign-executor`, `progreso`, `writing-guidelines`, `writing-plans`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`). Cargadas las aplicables a una tarea docs: `documentation-skill` (obligatoria por la Regla 3 de AGENTS.md para cualquier edición bajo `docs/`) y `writing-guidelines`. Las de implementación/código no aplican: el diff es prosa.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md:1308`, `docs/user/index.md:72`, `docs/user/IS_IT_FOR_ME.md:27`, `docs/user/COMPARISON.md:229,243`, `examples/langgraph_dev_to_prod/README.md:61`, `llms.txt:191` (generado), `docs/dev/workflow/PUBLISH.md:316-318` (procedimiento que pide este cleanup) |
| Callees | `integrations/langchain/README.md`, `integrations/README.md` (estado PyPI), `examples/langgraph_dev_to_prod/README.md`, `.github/workflows/release-adapters.yml` (estado de publish) |
| Implicaciones | Solo prosa: ningún contrato de código, API, CLI ni binding cambia. Los enlaces internos existentes se preservan. El riesgo es afirmar publicado lo que no lo está (twins source-only) o al revés. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/user/FRAMEWORKS.md` (167 L), `integrations/README.md` (104 L), `docs/dev/workflow/PUBLISH.md` (553 L), `docs/dev/workflow/TOKEN-ROTATION.md` (200 L), `.github/workflows/release-adapters.yml` (190 L), `.opencode/rules/python-bindings.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` §Apéndice V (646-685).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** no hay imports; `FRAMEWORKS.md` enlaza a `integrations/*/README.md`, `examples/langgraph_dev_to_prod/README.md`, `docs/api/MEMORY_INTERCHANGE_FORMAT.md`, `docs/api/VERSIONING.md`, `docs/user/tutorials/*`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'FRAMEWORKS\.md'` → los callers de la tabla de arriba. **`docs/user/COMPARISON.md:239-243` SÍ repite la afirmación stale** ("Alpha and not on PyPI yet", "all nine names return 404", "baseline 0") y enlaza a `FRAMEWORKS.md`; está fuera de zona → §Fuera de zona (hallazgo del review P2-01).
- **Veredicto impacto:** **bajo** — prosa de un howto; ningún consumidor mecánico depende del texto.

## Contrato

"`rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` devuelve 0 hits; `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs` y `node scripts/docs/gen-index.mjs --check` se corren y declaran (los rojos son pre-existentes/fuera de zona, 0 hallazgos nuevos atribuibles a mis archivos más allá del `ORPHANS` que resuelve la regeneración del índice al commitear); y `docs/user/FRAMEWORKS.md` no afirma publicado lo que no lo está: los 7 adapters (`vantadb-{crewai,dspy,haystack,langchain,letta,llamaindex,mem0}`) figuran como publicados con la evidencia in-repo, los twins source-only `openai`/`ollama` siguen declarados como no publicados, y la verificación de los Trusted Publishers ×7 queda documentada con su resultado real (evidencia in-repo = publish por token; la configuración en pypi.org es del owner). La rotación del token de PyPI queda documentada como acción del owner en este task file."

## Spec (SDD)

No aplica: Phase 1b no detecta señales (ningún `pub fn`, tool MCP, endpoint, método de binding ni capability nueva). Tarea 100% docs: el diff es prosa en `docs/user/FRAMEWORKS.md` + este task file. Justificación por evidencia: el único path de producto tocado es un `.md` de `docs/user/`.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - No afirmar publicado lo que no lo está: los twins source-only `integrations/openai` y `integrations/ollama` **no publican** en PyPI (sus nombres `vantadb-openai`/`vantadb-ollama` pertenecen a los providers Rust; `FIND-273`, `integrations/README.md:18-22`).
  - Distinguir "adapter publicado" de "provider publicado": `vantadb-<adapter>` ×7 es una cosa; `vantadb-{openai,ollama,litellm}` (providers Rust, lane `providers-v*`) es otra (`PUBLISH.md:320-340`).
  - No rotar tokens ni tocar secrets: la rotación es del owner (`TOKEN-ROTATION.md`, `BIZ-18`).
  - No push: el cierre es commit local.
  - No editar fuera de la zona (`integrations/*/README.md`, `docs/user/FRAMEWORKS.md`, este task file).
- **Comandos de verificación:** gate `rg` de arriba · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check`.
- **Deuda pendiente:** Trusted Publishers ×7 en PyPI (config real en pypi.org — owner) · rotación de `PYPI_TOKEN`/`TEST_PYPI_TOKEN` (owner, `BIZ-18`) · avisos stale fuera de zona (ver §Fuera de zona).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-330: cleanup post-publish de los adapters` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia del §Investigation Notes |
| `nextTask` | ninguna (wave única) |

    contract:
      verificacion: rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md → 0 hits ✅; check-links/check-docs/gen-index --check corridos y declarados (rojos pre-existentes/fuera de zona)
      evidencia:
        - claim: los 7 adapters están publicados en PyPI (0.9.0, verificado live 2026-10-20)
          evidencia: integrations/README.md:9-16
          confianza: media (verificación live de tercero, sin red hoy)
        - claim: el publish de adapters usa secrets.PYPI_TOKEN, no Trusted Publishing
          evidencia: .github/workflows/release-adapters.yml:190 (+ comentario :137-139) · docs/dev/workflow/PUBLISH.md:163
          confianza: alta
        - claim: la rotación del token PyPI es acción del owner
          evidencia: docs/dev/workflow/TOKEN-ROTATION.md:43-52,93-102 · docs/dev/Backlog-negocio.md:68 (BIZ-19)
          confianza: alta
      artefactos:
        - docs/dev/tasks/FIND-330.md
        - docs/user/FRAMEWORKS.md
      invariantes: twins openai/ollama no publican; adapter ≠ provider; no rotar tokens; no push; no salir de zona
      deuda: TP ×7 no verificable offline (owner) · rotación de tokens (owner)
      queda_pendiente: nada en zona; avisos stale fuera de zona listados abajo

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (las correcciones eliminan afirmaciones falsas; no se introduce ninguna).

## Definition of Done

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato verificable (gate `rg` = 0 + gates de docs) | ✅ |
| **Commit** | Commit atómico, conventional commit, índice aislado + verificación por contenido | ✅ `bf2103f68` (+ follow-up del bookkeeping) |
| **Release** | No aplica: tarea docs sin release (justificado: no cambia código ni artefacto publicado) | n/a |

## Herramientas necesarias

- `rg`, `node scripts/docs/{check-links,check-docs,gen-index}.mjs`, `dev-tools/git-commit-isolated.ps1`.
- `campaign_verify_cmd` (funcionó en este carril; devolvió exit 1 con el gate rojo pre-edit, como se esperaba).
- Skills cargadas (SDP): `documentation-skill` (obligatoria para `docs/`), `writing-guidelines` (skill de la base SDP; su fuente de guías es remota y hoy no hay red: se aplica de memoria del estándar del repo). Sin candidatos adicionales relevantes.

## Investigation Notes

### Trusted Publishers ×7 — verificación con evidencia in-repo (2026-12-20)

| Adapter | Proyecto PyPI (`integrations/<a>/pyproject.toml` `name`) | Matriz de release |
|---|---|---|
| crewai | `vantadb-crewai` | `release-adapters.yml:35,87` |
| dspy | `vantadb-dspy` | idem |
| haystack | `vantadb-haystack` | idem |
| langchain | `vantadb-langchain` | idem |
| letta | `vantadb-letta` | idem |
| llamaindex | `vantadb-llamaindex` | idem |
| mem0 | `vantadb-mem0` | idem |

Lo que la evidencia prueba:

- Los **7 nombres de proyecto** que espera el workflow son los de la tabla.
- El job `publish-pypi` declara `id-token: write` (`release-adapters.yml:152`) **pero** pasa `password: ${{ secrets.PYPI_TOKEN }}` (`:190`). Con `password` presente gana el token y el intercambio OIDC no se usa (mismo criterio que `PUBLISH.md:143-156`; el comentario `:137-139` lo dice explícito: "Publicacion por token, no por Trusted Publishing").
- `PUBLISH.md:163` (modelo de auth, 2026-10-20): PyPI (prod) = token `PYPI_TOKEN`, workflows `release-wheels`, `release-providers`, `release-adapters`.
- `TOKEN-ROTATION.md:48`: el token PyPI cubre `vantadb-py` + los 7 adapters.
- `release-manifest.json:25-73` (fuente de `scripts/verify-release.ps1`): los 7 adapters figuran como `registries` a verificar en PyPI, y `vantadb-openai`/`vantadb-ollama` figuran como los providers Rust; los twins Python no figuran como registries (no publican).

**Resultado:** TP ×7 **NO verificable desde el repo**. Si hay Trusted Publishers configurados en pypi.org, no dejan rastro en el repo y hoy no se usan (el token gana). Lo verificado es (a) 7 proyectos, (b) publish por token. La fila del Backlog (`Backlog.md:173`) decía "TP pendientes: letta, llamaindex, mem0" (2026-10-08): estado de entonces, no medible hoy sin red. Configurar o retirar TP es acción del owner en pypi.org.

### Rotación del token de PyPI — acción del owner (NO ejecutada)

- **Qué token:** PyPI API token → secret **`PYPI_TOKEN`** del repo `ness-e/Vantadb` (lo usan `release-adapters.yml:190`, `release-wheels.yml` y `release-providers.yml`). Si se rota el staging: **`TEST_PYPI_TOKEN`** (`release-adapters.yml:139`).
- **Dónde se emite:** pypi.org → Manage → API tokens (scope por proyecto o account-wide). **Dónde se guarda:** `gh secret set PYPI_TOKEN --repo ness-e/Vantadb` desde el shell local (nunca pegar el valor en el chat), environment `release`.
- **Por qué:** el token quedó expuesto en texto plano durante la ventana del 0.9.0; el runbook completo (orden, procedimiento, verificación con un publish real) es `docs/dev/workflow/TOKEN-ROTATION.md` (§2, §3.2, §4) y el seguimiento vive en `BIZ-18`/`BIZ-19`.
- **No ejecutado en esta tarea:** sin credenciales ni red; un token no se valida sin un publish real (`TOKEN-ROTATION.md:172-175`).

### Otros estados falsos encontrados

- `FRAMEWORKS.md` congelaba "not on PyPI yet", baseline 0/404 y pins viejos (`vantadb-py>=0.6.1,<0.9.0`, `langchain-core>=0.3,<1`). Corregido contra la evidencia: `integrations/README.md:9-16` (publicado 0.9.0, verificado live 2026-10-20) y los pins reales de `integrations/langchain/pyproject.toml` (`vantadb-py>=0.10.0,<0.11.0`, `langchain-core>=1.3.3,<2`, `langgraph-checkpoint>=4.1.1,<5`).
- `integrations/langchain/README.md:62` declaraba `langgraph-checkpoint>=2,<5`; el pin real (`integrations/langchain/pyproject.toml:50`) es `>=4.1.1,<5` → corregido.
- Los 7 READMEs de adapters ya decían "Published on PyPI at 0.9.0 (verified live 2026-10-20)" y ninguno decía "Not on PyPI": el cleanup de esa mitad ya estaba hecho en el árbol. No se tocaron (no-op verificado, no edición por rutina).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — TP ×7: resuelta como "no verificable offline; configuración del owner"; token: documentado |
| Pendientes de ejecución (downhill) | 0 al cerrar |
| % completado | 100% |

## Steps

### Step 1: Discovery + task file
- **Archivos:** `docs/dev/tasks/FIND-330.md`
- **Acción:** medir la premisa, leer la evidencia in-repo, escribir el task file con Regla 0.
- **Verify:** `rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` → 1 hit (FRAMEWORKS.md:148)
- **Estado:** ✅ COMPLETED

### Step 2: Corregir FRAMEWORKS.md (+ pin stale en un README)
- **Archivos:** `docs/user/FRAMEWORKS.md`, `integrations/langchain/README.md`
- **Acción:** quitar el aviso "Not on PyPI", el baseline 0/404, el "after the first adapters release" y los pins viejos; reemplazar por el estado publicado con evidencia y los pins actuales. En `integrations/langchain/README.md:62` el requisito declarado era `langgraph-checkpoint>=2,<5` y el `pyproject.toml:50` real es `>=4.1.1,<5` → corregido (instrucción #8: otro estado falso).
- **Verify:** `rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` → **0 hits** ✅ · `rg -n 'langgraph-checkpoint>=' integrations/langchain/README.md integrations/langchain/pyproject.toml` → ambos `>=4.1.1,<5` ✅
- **Estado:** ✅ COMPLETED

### Step 3: Gates de docs
- **Archivos:** —
- **Acción:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check`.
- **Verify (medido por `campaign_verify_cmd`):**
  - gate `rg` → exit 0, `0 hits` ✅
  - `check-links` → exit 1: **12 broken links pre-existentes, todos fuera de zona** (avance, reports/INDEX, research, reviews, BENCHMARKS→plan archivado); 0 atribuibles a mis archivos (`FRAMEWORKS`/`FIND-330` no aparecen en el reporte) ⚠️ pre-existente
  - `check-docs` → exit 1: 943 archivos con `unknownKeys`, mismatch de kind y basenames duplicados pre-existentes; el único hallazgo de mi archivo es `ORPHANS` (se resuelve al regenerar `docs/index.md`, fuera de zona) ⚠️ pre-existente + orphan derivado
  - `gen-index --check` → exit 1: `docs/index.md` está desactualizado por mi task file nuevo y por task files de otros carriles (archivados/borrados en el árbol). El helper de commit regenera el índice (su diseño, FIND-330 §5 del help) ⚠️ se resuelve en el commit
  - `markdownlint-cli2` → no disponible offline en este entorno (no instalado); se declara no-corrido
- **Estado:** ✅ COMPLETED (gates corridos y declarados; los rojos son pre-existentes/fuera de zona, ninguno del contrato)

### Step 4: Review P2-01 (agente distinto)
- **Archivos:** `docs/dev/tasks/FIND-330.md` (§Review)
- **Acción:** `team_spawn` de `reviewer-330` (agente `plan`, contexto distinto) para revisar el diff; veredicto inicial ❌ cambios requeridos (solo bookkeeping del task file) y correcciones aplicadas.
- **Verify:** §Review con `Veredicto:` → ✅ approve en la re-review
- **Estado:** ✅ COMPLETED

### Step 5: Commit local
- **Archivos:** `docs/user/FRAMEWORKS.md`, `integrations/langchain/README.md`, `docs/dev/tasks/FIND-330.md`
- **Acción:** `git-commit-isolated.ps1` con verificación por contenido (índice privado; nunca `git add .`). El hook bloqueó una primera vez por rojos ajenos (closure de `FIND-1063` en `Backlog.md` de otro carril y `actionlint` colgado): reintento declarado con `SKIP=check-closure,actionlint`, ambos documentados por el propio hook.
- **Verify:** `git show --stat bf2103f68` → solo mis paths + índices regenerados por el helper (`docs/index.md`, `llms.txt`)
- **Estado:** ✅ COMPLETED (`bf2103f68`; follow-up del bookkeeping del review va en commit aparte)

## Context Save Point

- Steps 1-5 ✅: discovery, correcciones (`FRAMEWORKS.md` + pin de `langchain/README.md`), gates declarados, review P2-01 **✅ approve**, commit `bf2103f68` + follow-up del bookkeeping del review.
- Evidencia completa en §Investigation Notes; gate del contrato verde (`0 hits`).
- Pendiente fuera de zona/owner: TP ×7 en pypi.org · rotación de tokens · avisos stale de `COMPARISON.md`, `examples/`, `demo-acceptance.yml`, `PYTHON_RELEASE_POLICY.md` · `integrations/README.md` pins.

## Dependencias

- Ninguna (wave única).

## Review (GATE — agente distinto, P2-01)

> Fast tier (paths `docs/**`): verify fast mecánico + veredicto registrado.

- **Revisor:** `reviewer-330` (agente `plan`) vía `team_spawn` en el team `find-330-review` — contexto y modelo distintos al implementador (P2-01 satisfecho).
- **Premisa (H-07):** confirmada por el revisor: re-ejecutó `rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` = 0 hits; la fila del Backlog se sostiene con sus correcciones: adapters live medidos en 0.9.0 (no v0.5.0) y el aviso restante estaba solo en FRAMEWORKS.md.
- **Enfoque:** aprobado: FRAMEWORKS.md corregido con evidencia in-repo; TP ×7 tratado como **no verificado** (token gana); pin fix de `integrations/langchain/README.md:62` aprobado.
- **Cómo se probó:** gates por comando (§Step 3) re-corridos por el revisor; pins contra `integrations/langchain/pyproject.toml:26,43,50`; `--no-deps` contra `demo-acceptance.yml:150`; lane `providers-v*` contra `PUBLISH.md:365`.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (los gates de docs rojos quedaron declarados).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio docs (`documentation-skill`, `writing-guidelines`); sin `pinned` de policy.
- **Hallazgos del revisor (❌ inicial, solo bookkeeping):**
  1. `:39` afirmaba "Ninguno repite la afirmación stale" — falso: `docs/user/COMPARISON.md:239-243`. **Corregido** + agregado a §Fuera de zona.
  2. Frontmatter `description` en presente stale. **Corregido** (pasado + review).
  3. DoD marcaba Commit ✅ con Step 5 PENDING. **Corregido** (el commit `bf2103f68` ahora existe; Step 5 ✅).
- **Veredicto:** ❌ cambios requeridos (inicial, solo bookkeeping) → 3 hallazgos del task file + 2 menores de la receta corregidos → **✅ approve (re-review)**. El re-review aprobó el task file y confirmó `FRAMEWORKS.md` aprobado; los 2 menores de la receta (`FRAMEWORKS.md:111` caveat de resolución y comentario del SDK en el bloque `--no-deps`) se aplicaron después del approve, tal como el revisor los pidió.

## Fuera de zona — deuda declarada (no tocado)

| Tema | Por qué |
|---|---|
| `examples/langgraph_dev_to_prod/README.md:32-36` y `.github/workflows/demo-acceptance.yml:105-107` siguen diciendo "NOT on PyPI yet" y citan pins viejos | Fuera de mi zona exclusiva (`integrations/*/README.md`, `docs/user/FRAMEWORKS.md`): ruta como hallazgo colateral al orquestador para su fila `FIND-*` |
| `docs/user/operations/PYTHON_RELEASE_POLICY.md:136` dice "via Trusted Publishing (OIDC — no tokens needed)" mientras el workflow usa token | Fuera de zona; contradicción doc↔código para el orquestador |
| `integrations/README.md:39-49` tabla de pins (langchain-core >=0.3,<1) desactualizada vs `integrations/langchain/pyproject.toml:43` (>=1.3.3,<2) | Fuera de zona (`integrations/README.md` no es `integrations/*/README.md`) |
| `docs/user/COMPARISON.md:239-243` repite "Alpha and not on PyPI yet (all nine names return 404)" + "baseline 0" y enlaza a FRAMEWORKS.md (hallazgo del review P2-01) | Fuera de zona (`docs/user/COMPARISON.md` no es `docs/user/FRAMEWORKS.md`); contradice el estado publicado documentado en integrations/README.md:9-16 |
| Trusted Publishers ×7 en pypi.org y rotación de tokens | Acción del owner (credenciales + red) |
| `skill progreso` Trigger 1 (Backlog/`docs/dev/avance/`) | Fuera de zona: lo ejecuta el orquestador al cerrar |

## Notas

- **Premisa parcialmente refutada:** el contrato asumía "Not on PyPI" en los 7 READMEs + FRAMEWORKS.md. Medido hoy: solo FRAMEWORKS.md. Los READMEs ya estaban corregidos; no se tocaron.
- **TP ×7:** la evidencia in-repo refuta que TP sea el mecanismo de publish (token gana). No se afirma TP verificado: se documenta lo verificado (7 proyectos + token) y lo que queda como owner (config en pypi.org).
- El publish de `adapters-v*` es manual (`PUBLISH.md:286-318`): pre-pub no hay trigger de tags.
- **`campaign_verify_cmd` falló una vez de forma transitoria** (exit no-cero, stdout vacío, sin mensaje); reintentado → exit 0 `0 hits`. Verificado también por shell: `rg ...` → exit 1 (sin matches) y el gate → `0 hits`.
- **Reviewers:** `reviewer-330` corrió como agente `plan` en un team (`find-330-review`), con contexto y modelo distintos (P2-01). Su primer veredicto fue ❌ solo por bookkeeping; la re-review dio ✅ approve.
- **markdownlint:** sin binario local en el PATH, pero el hook de pre-commit lo corrió sobre el árbol staged → **Passed**.
