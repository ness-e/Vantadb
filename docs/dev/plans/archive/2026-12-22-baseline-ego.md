---
title: "Baseline EGO v1: huecos declarados y matriz Ego↔VantaDB"
kind: plan
status: superseded
description: "Baseline EGO v1: matriz Ego↔VantaDB por fases A–G con filas reales del Backlog, huecos declarados re-medidos y contrato fijado en develop (0.10.0), no en el 0.8.0 publicado."
---

# Baseline EGO v1: huecos declarados y matriz Ego↔VantaDB

> **Archivado 2026-12-26:** 49/50 IDs completados; el único pendiente (`EGO-13`) migró a `docs/dev/plans/2026-12-26-final-v0.10.0-cierre.md`.
> **ID:** `EGO-08` · **Inicio:** 2026-12-22 · **Estado:** ✅ COMPLETADO (baseline v1)
> **Fuente:** `docs/dev/Backlog.md` fila `EGO-08` (Origen: análisis Ego-readiness 2026-10-08 §24/§27)
> **Prerequisito declarado:** contrato Ego↔VantaDB estabilizado (repo Ego externo → no verificable localmente)
> **Regla del lote:** `triage libre` — **Fuente del lote:** `orquestador (backlog)`
> **Appetite:** 1d · **Cynefin:** 🟩 claro · **Wave:** 0

## 1. Qué es y qué no es

Un **baseline de planificación**: fija el contrato Ego↔VantaDB que se asume, ordena el
trabajo por las fases A–G del análisis Ego-readiness y mapea cada fase a filas que
**existen hoy** en `docs/dev/Backlog.md`, con los huecos declarados re-medidos.

- **Es:** el documento de referencia para cortar planes futuros del track Ego; la
  definición operativa de qué significa "cubierto" por fase; el registro fechado del
  estado de los huecos `MEMG-25`, `MEMG-26` y `FIND-320`.
- **No es:** una reescritura del Backlog (no se mueven ni se crean filas), una
  implementación de código, ni una re-auditoría del contrato del repo Ego (externo,
  no clonado acá). "Reordena" significa **orden de fases para priorizar**, no edición
  masiva del Backlog.

## 2. Premisa y contrato

### Premisa (la misma de la fila, re-medida el 2026-12-22)

| Afirmación de la fila | Medición | Resultado |
|---|---|---|
| No existe baseline EGO en `docs/dev/plans/` | `(Get-ChildItem docs/dev/plans -Filter '*ego*').Count` | **0** al abrir (9 planes) → **1** al cerrar (este baseline) |
| El directorio no existía en git el 2026-11-22 | `git ls-tree --name-only 4b8f72cd -- docs/dev/plans/` | 0 líneas |
| `docs/` sí estaba trackeado | `git ls-tree --name-only 4b8f72cd -- docs/` | 9 entradas |
| La cifra "3 planes hoy" está caduca | `(Get-ChildItem docs/dev/plans -Filter *.md).Count` | **9** al abrir → **10** al cerrar (este baseline) |

La premisa que importa — "ningún plan EGO existe" — se sostuvo al abrir. El conteo de
planes es un índice del directorio que se mueve con cada lote: no es el claim.

### Contrato (el de la fila del plan)

```powershell
(Get-ChildItem docs/dev/plans -Filter *.md).Count   # 10 al cerrar (9 + este baseline)
# grep cruzado de IDs de la matriz en Backlog.md   # 45/45 presentes (§7)
```

## 3. Contrato Ego↔VantaDB (declarado, no re-derivado)

- **Qué fija:** la frontera que Ego (app Electron, repo externo) consume de VantaDB:
  bindings Node/Python/WASM, tipos del SDK, memoria (records, scopes, recall), trust y
  ciclo de vida. Ego es el consumidor; VantaDB es el sustrato.
- **Versión de referencia:** **develop estabilizado** = `0.10.0`
  (`Cargo.toml` §`[workspace.package]`). **No** el 0.8.0 publicado: el feedback
  original de Ego se escribió contra 0.8.0 (`Backlog.md` §"Alta 2026-10-08 —
  Feedback integración real Ego") y el tren de esas filas fue 0.9.0 por decisión
  del owner (misma sección del Backlog).
- **Anclas locales del contrato:** `docs/api/memory-scopes.md` (spec de `MemoryScope`,
  entregada por `MEMG-25`), la sección Ego de `../Backlog.md`, y los task files
  `../tasks/EGO-13.md` (parcial: mitad napi) / `../tasks/EGO-07.md`.
- **Prerequisito "contrato estabilizado":** **no verificable localmente** (el repo Ego
  no está en este workspace). Se asume según la fila; este baseline no re-decide el
  contrato externo, solo fija lo medible acá. Si el contrato externo cambia, este
  documento se re-evalúa (Fase C, §6).

## 4. Fases del análisis (A–G) y matriz Ego↔VantaDB

Las letras y los nombres A–G vienen de la fila `EGO-08` (análisis Ego-readiness §24/§27,
repo Ego): **A** soberanía del dato → **B** fachada → **C** project memory → **D** trust →
**E** lifecycle → **F** evaluation → **G** expansión. El análisis origen no es citable
localmente; la matriz mapea cada fase a filas verificables de este Backlog.

Leyenda: `●` fila viva en el Backlog (abierta) · `✅` cobertura cerrada (registro en
`../avance/`) · `hueco N` = hueco declarado, estado en §5.

<!-- matrix:start -->
| Fase | Capacidad | Filas del Backlog que la cubren | Cobertura cerrada (avance) | Estado medido | Hueco |
|------|-----------|----------------------------------|---------------------------|----------------|-------|
| **A** | Soberanía del dato (durabilidad, borrado real, aislamiento, anti-OOM) | ● `FIND-1120`, `FIND-1121`, `FIND-1122`, `FIND-1123`, `FIND-1150`, `FIND-1152`, `FIND-1154` | ✅ `EGO-14`, `EGO-16` | 7 vivas · 2 cerradas | — |
| **B** | Fachada (tipos SDK, bindings, errores, paridad que Ego consume) | ● `EGO-10`, `EGO-13`, `FIND-1136`, `FIND-1137`, `FIND-1138`, `FIND-1160` | ✅ `EGO-04`, `EGO-05`, `EGO-09` | 6 vivas · 3 cerradas | hueco 1 (cubierto) |
| **C** | Project memory (procedencia, convenciones, skills, memoria de ingeniería) | ● `MEMG-22`, `MGR-07`, `MGR-15`, `MGR-23`, `FIND-1166` | — | 5 vivas | hueco 2 (cubierto) |
| **D** | Trust (confianza, scope, linaje, abstención, fronteras) | ● `FIND-1132`, `FIND-1142`, `FIND-1143`, `FIND-1164` | — | 4 vivas | hueco 3 (abierto) |
| **E** | Lifecycle (vigencia, decaimiento, consolidación, poda, resúmenes) | ● `MGR-08`, `MGR-09`, `MGR-11`, `MGR-14`, `NOT-04`, `SCH-09` | — | 6 vivas | — |
| **F** | Evaluation (evals, benchmarks, gates de regresión) | ● `MEMG-23`, `MGR-18`, `FIND-314`, `FIND-1147`, `FIND-1167` | — | 5 vivas | — |
| **G** | Expansión (GraphRAG, HNSW, cuantización, IVF/SCANN) | ● `MGR-17`, `RES-16`, `FIND-1125`, `FIND-1127`, `FIND-1128`, `FIND-1129`, `FIND-1155` | — | 7 vivas | — |
<!-- matrix:end -->

**Totales:** 45 IDs únicos citados (40 filas vivas + 5 coberturas cerradas), todos
presentes en el Backlog al 2026-12-22 (§7). Orden de prioridad sugerido: A → B → C → D
→ E → F → G; **D es la única fase que no puede avanzar solo con filas existentes**
(hueco 3 sin fila viva).

> **Mantenimiento:** si una fila citada se cierra, su ID puede desaparecer del Backlog
> (las filas completadas se eliminan). Al re-evaluar el baseline: correr el grep de §7,
> reemplazar el ID por su registro en `../avance/` y actualizar el hueco si aplica.

## 5. Huecos declarados (estado re-medido el 2026-12-22)

Estos IDs **no forman parte de la matriz**: son los huecos que la fila declaró. Dos se
cerraron hoy; el tercero sigue abierto y sin fila viva. Se citan acá con su estado y
evidencia porque su presencia en el Backlog no está garantizada (al cerrarse, la fila se
elimina).

| Hueco | ID | Estado re-medido | Evidencia | ¿Fila viva en Backlog? | Próxima acción |
|---|---|---|---|---|---|
| 1 | `MEMG-25` | ✅ Cerrada (2026-12-22) | commit `76f89841b` · `../avance/activo/vanta-memory.md` §MEMG-25 · spec `../../api/memory-scopes.md` | No (removida al cerrar; solo la citaba la fila `EGO-08`) | Ninguna: cubierta |
| 2 | `MEMG-26` | ✅ Cerrada (2026-12-22) | commit `38d410ba6` · `../avance/activo/vanta-memory.md` §MEMG-26 · `../research/memg-26-event-log.md` | No (removida; ya no aparecía en el Backlog antes de esta tarea) | Ninguna: cubierta |
| 3 | `FIND-320` | ⚠️ Abierto (parcial), sin fila viva | última medición registrada 🟡 Parcial en `backlog-release-v0.10.0.md` §FIND-320 (trust_aware cableado `1afda9ad`; falta el contrato `retrieve()` unificado) · `../avance/activo/core-engine.md` lo lista VIVA | No (solo lo citaba la fila `EGO-08`) | Decisión de re-filado (owner/orquestador): este baseline **no crea filas** |

**Por qué no están en la matriz:** el contrato exige que cada ID de la matriz exista en
`Backlog.md`; los huecos cerrados dejan de existir ahí por diseño. `MEMG-26` ya era
ausente antes de esta tarea, así que la matriz nunca podría citarlo de forma estable.

## 6. Fases de entrega A/B/C

| Fase | Step | Acción | Verificación | Estado |
|---|---|---|---|---|
| **A** | A1 | Fijar el contrato Ego↔VantaDB asumido (§3) y el orden A–G (§4) | Contrato citado de la fila + `Cargo.toml` 0.10.0 | ✅ |
| **A** | A2 | Escribir este baseline en `docs/dev/plans/` | `(Get-ChildItem docs/dev/plans -Filter *.md).Count` → 10 | ✅ |
| **B** | B1 | Re-medir los 3 huecos declarados | §5 con commit/evidencia por hueco | ✅ |
| **B** | B2 | Grep cruzado de IDs de la matriz contra el Backlog | §7: 45/45 presentes | ✅ |
| **C** | C1 | Definir el disparador de re-evaluación: contrato Ego cambia, se cierra una fila citada, o nuevo lote | Regla de mantenimiento §4 + §3 | ✅ (regla escrita) |
| **C** | C2 | Cierre del track en el Backlog | Fila `EGO-08` removida; registro en este plan | ✅ |

## 7. Verificación

Ejecutado el 2026-12-22 desde la raíz del repo:

```powershell
# conteo de planes (contrato)
(Get-ChildItem docs/dev/plans -Filter *.md).Count        # 10 (9 al abrir + este baseline)

# grep cruzado: IDs de la matriz (bloque matrix:start..end) contra el Backlog
$plan    = Get-Content 'docs/dev/plans/2026-12-22-baseline-ego.md' -Raw
$block   = [regex]::Match($plan, '(?s)<!-- matrix:start -->(.*?)<!-- matrix:end -->').Groups[1].Value
$ids     = [regex]::Matches($block, '\b[A-Z]{2,6}-\d+\b') | ForEach-Object Value | Sort-Object -Unique
$backlog = Get-Content 'docs/dev/Backlog.md' -Raw
$missing = $ids | Where-Object { $backlog -notmatch [regex]::Escape($_) }
"IDs en la matriz: $($ids.Count) · ausentes en Backlog: $(@($missing).Count) $(@($missing) -join ',')"
```

Salida esperada y obtenida:

```text
IDs en la matriz: 45 · ausentes en Backlog: 0
```

Gates de documentación (Definition of Done de `documentation-skill`):

| Gate | Comando | Resultado |
|---|---|---|
| Links internos | `node scripts/docs/check-links.mjs` | ⚠️ 5 broken markdown, **ninguno de este cambio**: los 5 existen en `HEAD` en archivos ajenos (memg-26-event-log, ADR-0070, ADR-0071, investigaciones) |
| Schema/frontmatter/kind | `node scripts/docs/check-docs.mjs` | ✅ 0 gating (exit 0) |
| Índice generado | `node scripts/docs/gen-index.mjs --check` | ✅ fresh (exit 0) |
| Cobertura docs | `pwsh scripts/validate-docs-coverage.ps1` | ✅ 0 gaps |
| Markdownlint | `npx markdownlint-cli2 --config .github/markdownlint-cli2.yaml ...` | N/A: `docs/dev/plans/**` está excluido por el config del repo (0 files) |

> **IDs fuera de la matriz:** este documento nombra además `EGO-08` (esta tarea,
> cuya fila se cerró), los 3 huecos de §5 (`MEMG-25`, `MEMG-26`, `FIND-320`) y
> `EGO-15` (§9, plantilla). Pueden no existir ya en el Backlog: el contrato de §2
> aplica **solo** a los IDs del bloque de la matriz.

## 8. Riesgos y pre-mortem

| Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
|---|---|---|---|
| 🟠×🟠 | conflicto por `Backlog.md` caliente (`FIND-792`) | fila tratada como cierre serial; diff acotado a una fila | commit |
| 🟡×🟠 | matriz con IDs fantasma | grep cruzado obligatorio (§7) + huecos fuera de la matriz (§5) | cierre |
| 🟡×🟠 | mezclar el contrato de 0.8.0 con develop | §3 fija 0.10.0 (`Cargo.toml`) y cita el origen 0.8.0 como histórico | review |
| 🟡×🟡 | baseline antes de estabilizar el contrato externo | el baseline solo fija lo medible localmente; el prereq se declara no verificable (§3) y se re-evalúa en Fase C | re-evaluación |

**Pre-mortem:** un plan que duplica filas del Backlog · IDs que no existen (fantasma) ·
contrato mezclado 0.8.0/develop · un baseline que se lee como reescritura del Backlog.
Mitigaciones: no se crean ni mueven filas; huecos separados de la matriz; versión de
referencia única; §1 declara el alcance.

## 9. Dependencias y referencias

- **Depende de:** contrato Ego↔VantaDB estabilizado (repo Ego externo, no verificable acá).
- **Relacionadas:** `EGO-10` y `EGO-13` (filas EGO vivas del batch 2/3), `EGO-07`
  (parcial, `../tasks/EGO-07.md`).
- **Plantilla de plan:** `archive/2026-12-21-batch-01-prioridad-alta.md`.
- **Plantilla de task file:** `../tasks/complete/EGO-15.md`.
- **Sistema de tareas:** `.opencode/references/task-system.md`.

## 10. Notas

- `MEMG-25` y `MEMG-26` se cerraron el 2026-12-22 en el Plan 1 (`76f89841b`,
  `38d410ba6`): de huecos declarados pasaron a cobertura cerrada. `FIND-320` sigue
  abierto (parcial) y sin fila viva.
- La cifra de la fila ("3 planes hoy") estaba caduca: al abrir había 9 planes.
- No se tocó `Backlog-negocio.md` ni ningún task file ajeno (WIP de otros carriles en el
  árbol compartido).
