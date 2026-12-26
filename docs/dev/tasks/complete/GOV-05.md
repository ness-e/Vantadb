---
title: "GOV-05: Split del manual estratégico (negocio vs técnico)"
kind: task
status: completed
description: Separar el contenido de negocio del Manual Estratégico Unificado (docs/business/) del estado técnico (Anexo VI, docs/dev/strategy/), con banner de deprecación y sin reescribir el análisis
---

# GOV-05: Split del manual estratégico según recomendación F2 (negocio vs técnico)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 5)
- **Fuente:** `docs/dev/Backlog.md:240` (fila GOV-05, ex GOV-TK5) · plan batch-02 Task 5
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟠 Media
- **Tipo:** Docs
- **Turns estimados:** 20
- **Medición:** `(Get-Item docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md).Length` → `164241` (al iniciar) · `git ls-tree -r 167a8d4c3^ -- docs/business/` → `11 ficheros` (al iniciar). El cierre re-ejecuta ambos comandos: el primer número cambia POR DISEÑO (el monolito queda como stub deprecado; ver `MEDICION` del RESULTADO).
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (la única quedó resuelta en Discovery: el árbol histórico `docs/business/` NO se restaura; ver Notas)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Referencias entrantes al monolito: `docs/dev/Backlog-negocio.md:72` (texto, no link), `docs/dev/architecture/adr/ADR-0050-napi-rs-node-bindings.md:21` (texto), `docs/index.md` (link generado), `docs/dev/tasks/closed/DEF-01.md` (texto, histórico). Nada ejecuta este documento. |
| Callees | Ninguno — es prosa; no importa nada. La única dependencia externa citada es `docs/dev/research/manual-estrategico-validacion-2026-09-14.md`, que NO existe en el repo (verificado 2026-12-22). |
| Implicaciones | Recrear `docs/business/` agrega una sección nueva al índice generado (`docs/business/index.md` se genera solo). El frontmatter del monolito tiene claves fuera del schema (`subtitle`, `author`, `date`, `version`, `context`, `horizon`, `meta`) → warning, no error; el split normaliza a schema. No hay contrato de código afectado. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md` (1088L; Anexo VI 1028-1063 leído íntegro) · `docs/_schema/frontmatter.schema.json` · `scripts/docs/lib.mjs` (§deriveKind/validateFrontmatter) · `scripts/docs/gen-index.mjs` (§generadores) · `scripts/docs/check-docs.mjs` · `scripts/validate-docs-coverage.ps1` · `docs/dev/avance/meta.md` (18-37) · `docs/dev/avance/activo/ci-cd.md` (588-612) · `docs/dev/architecture/adr/ADR-0000-adoptamos-adrs.md` (150-199) · `docs/dev/strategy/ROADMAP-2026-07-archive.md` (1-40) · `docs/dev/master-index.md` (1-30)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (prosa). Dependencia documental citada y ausente: `docs/dev/research/manual-estrategico-validacion-2026-09-14.md`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "VantaDB_Manual_Estrategico_Unificado|Manual_Estrategico" -g '*.md'` → `docs/dev/Backlog-negocio.md:72`, `docs/index.md:191`, `docs/dev/architecture/adr/ADR-0050-napi-rs-node-bindings.md:21`, `docs/dev/tasks/closed/DEF-01.md:33,95`, planes archivados (históricos, no se tocan).
- **Veredicto impacto:** bajo. La ruta original se conserva como stub deprecado → ninguna referencia entrante se rompe. El único cambio global es el índice regenerado.

## Contrato
`node scripts/docs/check-links.mjs` (0 broken markdown) · `node scripts/docs/check-docs.mjs` (gating clear) · `node scripts/docs/gen-index.mjs --check` (índices frescos) · `pwsh scripts/validate-docs-coverage.ps1` (0 gaps) → los cuatro exit 0.

## Spec (SDD)

- **ref:** docs-only, no feature-add (no agrega símbolos públicos, tools, endpoints ni métodos de binding).
- **delta:** sin decisiones técnicas. Archivos tocados: `docs/business/manual-estrategico.md` (nuevo) · `docs/business/index.md` (generado) · `docs/dev/strategy/VantaDB_Estado_Tecnico.md` (nuevo) · `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md` (stub deprecado) · `docs/index.md` y `llms.txt` (regenerados) · `docs/dev/Backlog.md` (fila GOV-05 al cierre) · `docs/dev/tasks/GOV-05.md` (este task file).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. El análisis histórico no se reescribe: el texto movido es byte-a-byte el original (solo se corta y se le anteponen frontmatter/banner).
  2. La ruta original `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md` sigue existiendo (stub) → ningún link/referencia entrante queda roto.
  3. No se toca WIP ajeno: `docs/dev/Backlog-negocio.md`, el plan file (fila EN PROGRESO del orquestador) y `docs/dev/tasks/DIST-07.md`.
- **Comandos de verificación:** los 4 del contrato + comparación de líneas de los bloques verbatim contra el original (`git show HEAD:docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md`).
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo documentación; no introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de 4 comandos exit 0 + bloques verbatim verificados contra el original |
| **Commit** | Commit atómico `docs(GOV-05): …`, verificación por contenido vía `git-commit-isolated.ps1` |
| **Release** | N/A — cambio docs-only sin impacto en binarios/versionado (justificado en Notas) |

## Herramientas necesarias
- docs gates (`node scripts/docs/*.mjs`, `pwsh scripts/validate-docs-coverage.ps1`)
- `gen-index.mjs --write` (regeneración de índices)
- `git-commit-isolated.ps1` (índice aislado + verificación por contenido)

**Skills cargadas (SDP):** `documentation-skill` (estándar de frontmatter/links/kinds para docs/), `documentation-and-adrs` (registro de decisiones y banners), `spec-driven-development` (estructura de task file y contrato verificable).

## Investigation Notes
- F2 (auditoría 2026-09-02) recomendó canonizar/archivar/dividir el manual de 164 KB. El informe `auditoria-zonas-intocadas-2026-09-02.md` no está en el repo; la decisión vive resumida en `docs/dev/Backlog.md:240`: «Negocio→`docs/business/` con banner snapshot; estado técnico fuera; archivar monolito» y en `docs/dev/avance/meta.md:25` («contenido negocio → `docs/business/` con banner snapshot»).
- El árbol histórico `docs/business/` (11 ficheros en `167a8d4c3^`) es de la era ConnectomeDB (nombre anterior del proyecto): `strategy.md`, `roadmap_v2.md`, `monetization*.md`, `investor_pitch.md`, `gtm_timeline.md`, `marketing.md`, `benchmarks_public.md`, `docs_strategy.md` + 2 PNG. Se borró en `167a8d4c3` (limpieza deliberada). Recuperable por git si se quiere; NO se restaura (ver Notas).
- El research citado por el frontmatter (`docs/dev/research/manual-estrategico-validacion-2026-09-14.md`) no existe en el repo (búsqueda por nombre en todo el árbol, 2026-12-22: 0 ficheros).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la única (destino del árbol histórico) se decidió por evidencia: contenido pre-VantaDB superseded, borrado deliberado, restaurarlo importaría reescribir 9 docs viejos para el gate |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% (incógnitas 0) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo documentación, sin input, auth, datos, dependencias ni código ejecutable.
- [x] **PERFORMANCE** — no aplica: ningún hot path, benchmark ni serialización.

## Steps

### Step 1: Crear `docs/business/manual-estrategico.md` (contenido de negocio verbatim)
- **Archivos:** `docs/business/manual-estrategico.md`
- **Acción:** frontmatter válido (title/H1, kind: concept, status, description) + banner de snapshot + líneas 14-1027 y 1064-1088 del original sin reescribir; marcar la cita al research inexistente.
- **Verify:** `node scripts/docs/check-docs.mjs` sin errores nuevos para el archivo + bloque verbatim idéntico al original (script de comparación).
- **Estado:** ✅ DONE

### Step 2: Crear `docs/dev/strategy/VantaDB_Estado_Tecnico.md` (Anexo VI verbatim)
- **Archivos:** `docs/dev/strategy/VantaDB_Estado_Tecnico.md`
- **Acción:** frontmatter válido + banner de extracción + Anexo VI (líneas 1028-1063) verbatim.
- **Verify:** `node scripts/docs/check-docs.mjs` + conteo de líneas del bloque (36) y comparación contra el original.
- **Estado:** ✅ DONE

### Step 3: Reemplazar el monolito por stub deprecado
- **Archivos:** `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md`
- **Acción:** frontmatter `status: deprecated` (coherente con el banner, regla ADR-0000 §"Three sources of status must agree") + banner con punteros a negocio y técnico. Sin contenido duplicado.
- **Verify:** `node scripts/docs/check-links.mjs` (0 broken) + `Test-Path` de las dos rutas destino.
- **Estado:** ✅ DONE

### Step 4: Regenerar índices y correr el contrato completo
- **Archivos:** `docs/index.md`, `llms.txt`, `docs/business/index.md` (generados)
- **Acción:** `node scripts/docs/gen-index.mjs --write` y luego los 4 comandos del contrato.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check; pwsh scripts/validate-docs-coverage.ps1` → todos exit 0.
- **Estado:** ✅ DONE

### Step 5: Review + commit aislado con verificación por contenido
- **Archivos:** todos los del step 1-4 + `docs/dev/Backlog.md` (fila) + task file archivado
- **Acción:** self-review adversarial (review de agente distinto DEGRADADO con waiver por falta de tool `subagent`), luego `& ./dev-tools/git-commit-isolated.ps1 -Message "docs(GOV-05): split del manual estratégico (negocio vs técnico)" -Paths <rutas> -ExpectPresent "<path>::<fragmento>"`.
- **Verify:** `git show --stat HEAD` acotado a mis rutas + relectura del fragmento desde HEAD.
- **Estado:** ✅ DONE

## Dependencias
- Campaña docs-consolidation (prerequisito declarado): su plan ya no está en `docs/dev/plans/` y los gates de docs están en 0 → se asume consolidada. Los índices se regeneran igual en el Step 4, así que el choque posible queda cubierto.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` → NO disponible en este entorno (subagente hoja sin tool `subagent`) → **DEGRADADO** con waiver (`owner: Eros`, `ref: GOV-05 batch-02, review self-adversarial registrado abajo`).
- **Premisa (H-07):** confirmada al iniciar — `164241` B y `11 ficheros` (comandos de la fila re-ejecutados). Al cerrar el primer número cambia por diseño (split); ver `MEDICION` del RESULTADO.
- **Enfoque:** split verbatim + stub en la ruta original (preserva links entrantes) en vez de mover/duplicar el monolito.
- **Cómo se probó:** 4 gates del contrato exit 0 + comparación mecánica de bloques verbatim (reconstrucción idéntica al blob de HEAD) + `gen-index --check`.
- **Self-review adversarial (degradado, 9 chequeos):** (1) premisa re-medida; (2) verbatim reconstruido byte a byte (153 302 + 7 659 chars; única normalización: una línea en blanco inicial); (3) check-links 0 broken; (4) WIP ajeno intacto (Backlog-negocio.md, plan file, DIST-07.md fuera del commit); (5) frontmatter `deprecated` del stub coherente con su banner; (6) índice regenerado y 0 orphans; (7) cita muerta marcada, no borrada; (8) basenames únicos (sin duplicados nuevos); (9) sin claves de frontmatter fuera del schema en los archivos nuevos.
- **Veredicto:** ✅ approve (degradado). Objeciones anticipadas y resueltas en Notas: «archivar» como stub, manual de negocio en un solo archivo (Nygard), `status: active` en snapshots (precedente ROADMAP-2026-07-archive).

## Notas
- **Decisión (uphill resuelta) — árbol histórico `docs/business/`:** NO se restaura. Evidencia: contenido de la era ConnectomeDB (`strategy.md`, `roadmap_v2.md`…) superseded por el manual y por el estado actual; fue borrado deliberadamente en `167a8d4c3`; restaurarlo exigiría escribir frontmatter nuevo sobre 9 docs viejos (reescritura) y reintroduciría fuentes obsoletas en el índice. Sigue recuperable: `git checkout 167a8d4c3^ -- docs/business/`.
- **Decisión — "archivar monolito":** se implementa como stub `deprecated` en la ruta original, no como copia completa en un directorio `archive/`. Motivo: (a) el contenido se redistribuye verbatim en 2 archivos → una copia archivada sería una tercera fuente del mismo texto; (b) git preserva el original (`git log --follow`); (c) el stub mantiene resueltas las referencias entrantes y satisface el banner de deprecación del schema (status `archived` exigiría vivir bajo `archive/`).
- **Decisión — cita al research inexistente:** se marca (no se borra) en el banner del archivo de negocio: el texto de validación sobrevive inline en el manual; el research no está en el repo.
- Release N/A: no hay binarios, versión ni changelog involucrados (docs-only).
- **Lección (para `memory/lessons.md`; el MCP `campaign_memory_write` no está disponible en este entorno):** `gen-index` no es idempotente en una pasada cuando crea un section index nuevo (`docs/business/index.md`): la primera `--write` no lo incluye en `docs/index.md`; correr `--write` dos veces antes de `--check`. Y para mover contenido histórico sin reescribirlo, verificar con reconstrucción mecánica (blob de HEAD == archivos nuevos sin frontmatter/banner) en vez de inspección visual.
