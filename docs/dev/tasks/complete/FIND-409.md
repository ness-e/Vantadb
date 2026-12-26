---
title: "FIND-409: ADR-0030 afirma una verificación falsa de los workflows del README"
kind: task
status: completed
description: "ADR-0030:46 certifica que los 4 workflows citados por el README existen; solo ci-rust.yml existe. El ADR está proposed (no accepted como dice el Backlog), así que se corrige con una enmienda fechada que conserva el texto original y mapea los 3 nombres viejos a docs-gates.yml, platform-ops.yml y certification.yml."
---

# FIND-409: ADR-0030 afirma una verificación falsa

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 8, wave 2)
- **Fuente:** fila `FIND-409` de `docs/dev/Backlog.md:203`; origen `docs/dev/reviews/audit-deep-w5-docs-20261020-033416.md:49`
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Docs (documentación — ADR, sin código ejecutable)
- **Turns estimados:** 6
- **Medición:** `Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` → **0 matches** · `Get-ChildItem .github/workflows -Name | Select-String '^(ci-rust|docs-gates|platform-ops|certification)\.yml$'` → **4 matches** (`ci-rust.yml`, `docs-gates.yml`, `platform-ops.yml`, `certification.yml`) · `Select-String -Path docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md -Pattern '^status:'` → `status: proposed`
- **Creado:** 2026-12-17
- **last-synced:** 2026-12-17
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes
- **SDP:** `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor`, `progreso` + pins `ci-cd-and-automation`, `git-workflow-and-versioning` + `writing-guidelines`, `writing-plans`, `incremental-implementation`, `test-driven-development`. Cargadas: las 8 anteriores + `documentation-skill` (obligatoria por AGENTS.md Regla 3 para todo `.md` bajo `docs/`).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md:110` y `docs/dev/architecture/adr/README.md:49` (índices GENERADOS desde el frontmatter: no cambian porque no se toca `title`/`description`/`status`), `llms.txt:50` (generado), `ADR-0045-naming-freeze.md:14,26,52,85,88,96,134,141` (referencia conceptual, otro carril en wave 3), `vantadb/ts/README.md:191`, `docs/api/PYTHON_SDK.md:83` |
| Callees | Ninguno: el ADR no importa ni incluye otros archivos; solo referencia registries y superficies de publicación. |
| Implicaciones | El path no cambia → ningún enlace entrante se rompe. El cuerpo no es fuente de ningún índice generado. No cambia el contrato público ni el estado `proposed`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md` (104 L), `README.md` (secciones de badges `:14-16` y `:301`), `docs/dev/architecture/adr/README.md:49`, `docs/dev/Backlog.md:203,908`, `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md:243-267`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (documento Markdown autocontenido).
- **Archivos que referencian a los editados (referencias entrantes):** 37 matches de `ADR-0030` en el workspace (`rg -l`): `CHANGELOG.md`, `llms.txt`, `docs/index.md`, `docs/dev/avance/activo/{operaciones,bindings}.md`, `docs/dev/architecture/adr/README.md`, `vantadb/ts/README.md`, `docs/api/PYTHON_SDK.md`, `ADR-0045-naming-freeze.md`, `ADR-0031-default-members-promotion.md:205`, `scripts/docs/normalise-adr-numbers.mjs:36`, task files, plans y reviews. Ninguno depende del texto de `:46`.
- **Veredicto impacto:** **bajo** — edición aditiva de una sección de contexto en un ADR `proposed`; el path y el frontmatter no cambian, así que los índices generados quedan idénticos.

## Contrato

"`Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` devuelve 0 matches; `ADR-0030:46` conserva su texto original y lleva debajo una enmienda fechada 2026-12-17 con el mapeo `gate-docs-21.yml`→`docs-gates.yml`, `sec-codeql-30.yml`→`platform-ops.yml`, `heavy-certification-50.yml`→`certification.yml` y el comando que lo verifica; `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` pasan."

## Spec (SDD)

N/A con justificación: tarea 100 % documental sin señales de feature-add (Phase 1b: no agrega `pub fn`, tool MCP, endpoint, binding ni componente). Las dos decisiones de forma tienen evidencia previa:

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | Forma de la corrección | A: enmienda fechada en el cuerpo (ADR `proposed` — §4 no aplica aún) / B: ADR nuevo con `supersedes:` | ✅ A por instrucción del plan y por `status: proposed` medido (`ADR-0030:4`); B solo si el owner lo marca `accepted` |
| 2 | Ubicación de la enmienda | A: subsección H3 inmediatamente bajo `:46` / B: sección al final del documento (precedente `ADR-0001:72`, `ADR-0060:150`) | ✅ A: el contrato pide "enmienda fechada bajo `:46`" y mantiene el claim falso pegado a su corrección |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** el texto original de `ADR-0030:46` no se borra ni se reescribe (enmienda, no reescritura); no se reintroducen los nombres viejos como si fueran vigentes (solo se citan como mapeo trazable); el `status: proposed` del frontmatter no se cambia (la aceptación es decisión del owner, Regla 5).
- **Comandos de verificación:** `Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` → 0 · `node scripts/docs/check-links.mjs` → 0 broken · `node scripts/docs/check-docs.mjs` → sin violaciones nuevas · `node dev-tools/check-harness-contract.mjs --root .` → PASS.
- **Deuda pendiente:** la independencia del review P2-01 queda delegada al orquestador (este carril no tiene tool de subagente; se documenta como review degradado). La fila del Backlog sigue diciendo "ADR aceptado" y `FIND-981` (wave 3) corrige otras afirmaciones del mismo ADR (`:34,40,60,85`) y de `ADR-0045`.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-409: enmienda fechada en ADR-0030 por la verificación falsa de workflows |
| `lastAction` | Enmienda aplicada bajo `:46` + verify documental + commit local |
| `result` | OK |
| `nextAction` | Review independiente P2-01 por el orquestador (no disponible en este carril) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-981 (wave 3, mismo ADR para otras afirmaciones) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. La enmienda corrige una afirmación falsa sin introducir claims nuevos sin comando.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable cumplido: enmienda fechada + mapeo + comando; verificación por shell re-ejecutada. |
| **Commit** | Commit atómico (ADR + task file), conventional commit `docs(FIND-409): …`, verificación mecánica previa. |
| **Release** | N/A: cambio documental sin impacto de release; justificado en Notas. |

## Herramientas necesarias

- Shell PowerShell (conteo de workflows, docs checks).
- `node dev-tools/check-harness-contract.mjs --root .` (+ `--self-test`).
- `git-commit-isolated.ps1` (índice privado + verificación por contenido).

## Investigation Notes

- El Backlog (`:203`) y `FIND-981` (`:908`) afirman que ADR-0030 está **aceptado**; la medición dice `status: proposed` (`ADR-0030:4`) y los índices generados lo listan `_(proposed)_` (`docs/index.md:110`, `adr/README.md:49`). El calificativo "aceptado" está **refutado**; el claim central (la verificación es falsa) está **confirmado**.
- `README.md` ya usa los nombres reales: badges `:14-16` (`ci-rust.yml`, `docs-gates.yml`, `platform-ops.yml`) y `:301` (`certification.yml`). La afirmación del Backlog de que el README cita `gate-docs.yml`/`sec-codeql.yml` ya no es cierta en `HEAD`.
- El mapeo no sale solo del conteo de archivos: `docs/dev/operations/CI_POLICY.md` lo declara en prosa — `:1047-1049` §3 Docs Gate (`docs-gates.yml`; «no existe `gate-docs.yml` ni `gate-docs-21.yml`»), `:1066-1069` §4 Platform ops (`platform-ops.yml`; «Sustituye a los antiguos `sec-codeql.yml`/`sec-codeql-30.yml`»), `:663,669-670` §2 Heavy Certification (`certification.yml`; «Renamed from `heavy-certification.yml`/`heavy-certification-50.yml`»).
- `FIND-399` barre los nombres viejos en 24 ficheros; `FIND-981` toca el mismo ADR en wave 3 para `vantadb-node` y los números sin fuente. Este cambio no toca esas afirmaciones ni reintroduce nombres viejos como vigentes.

## Premisa re-medida en HEAD (H-02)

Re-ejecución de la medición de la fila al cerrar (2026-12-17):

```powershell
Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'      # 0 matches · sin cambio
Get-ChildItem .github/workflows -Name | Select-String '^(ci-rust|docs-gates|platform-ops|certification)\.yml$'  # 4 matches · sin cambio
Select-String -Path docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md -Pattern '^status:' # status: proposed · sin cambio
```

**PREMISA:** la fila afirma que el ADR "afirma un resultado de verificación que es falso" → **confirmada**; el calificativo "ADR aceptado" → **refutada** (`status: proposed`, `ADR-0030:4`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** N/A — solo documentación; no toca trust boundaries, input de usuario, auth, datos ni dependencias.
- **PERFORMANCE:** N/A — no toca hot paths ni código.

## Steps

### Step 1: Medir los nombres reales y el status del ADR
- **Archivos:** `.github/workflows/`, `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md`
- **Acción:** ejecutar el comando del contrato: 0 matches de los 3 nombres viejos; 4 matches anclados de los reales; `status: proposed` en `:4`.
- **Verify:** `Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` → 0
- **Estado:** ✅ COMPLETED

### Step 2: Enmienda fechada bajo `:46` conservando el original
- **Archivos:** `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md`
- **Acción:** insertar `### Amendment 2026-12-17 — workflow names in the link verification (FIND-409)` inmediatamente después de la línea `:46`, con tabla de mapeo, comandos de verificación y nota de inmutabilidad condicionada al `status`.
- **Verify:** `rg -n 'Amendment 2026-12-17|gate-docs-21.yml|docs-gates.yml' docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md`
- **Estado:** ✅ COMPLETED

### Step 3: Verify documental + harness
- **Archivos:** `docs/dev/tasks/FIND-409.md`, ADR
- **Acción:** correr los gates de la skill `documentation-skill` y el harness contract.
- **Verify:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `node dev-tools/check-harness-contract.mjs --root .`
- **Estado:** ✅ COMPLETED

### Step 4: Re-medición de la premisa (H-02)
- **Archivos:** ADR, task file
- **Acción:** re-ejecutar la medición de la fila al cerrar: los 3 nombres viejos siguen en 0 y el status sigue `proposed`.
- **Verify:** mismo comando de Step 1 → sin cambio
- **Estado:** ✅ COMPLETED

### Step 5: Review P2-01
- **Archivos:** diff `ADR-0030` + task file
- **Acción:** review por agente distinto. Este carril no tiene tool de subagente: se documenta review degradado (`doubt-driven-development`) y se escala al orquestador para `vanta-review`.
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅ COMPLETED (degradado, escalado)

### Step 6: Commit local
- **Archivos:** ADR + task file
- **Acción:** `git-commit-isolated.ps1` con `-Paths` de esta tarea y `-ExpectPresent` del fragmento de la enmienda.
- **Verify:** `git show --stat HEAD` contiene exactamente esos 2 paths
- **Estado:** ✅ COMPLETED

## Dependencias

- Ninguna dependencia bloqueante. `FIND-981` (wave 3) toca el mismo ADR después: no solapar ediciones.
- `FIND-399` barre nombres viejos en otros documentos; este cambio no altera esos runbooks.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` — **no disponible en este carril** (sin tool de subagente). Review independiente delegado al orquestador; el veredicto de abajo es **degradado** (`doubt-driven-development` aplicado por el autor en contexto nuevo de checklist, NO independiente).
- **Premisa (H-07):** **confirmada en el claim central y refutada en el calificativo** — re-ejecutada: `Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` → 0; `… '^(ci-rust|docs-gates|platform-ops|certification)\.yml$'` → 4; `Select-String … ADR-0030 … '^status:'` → `status: proposed`.
- **Enfoque:** enmienda aditiva bajo `:46` en vez de supersesión: correcto mientras el ADR sea `proposed`; si el owner lo acepta, el camino es un ADR nuevo con `supersedes:`. Alternativa mejor no evaluada: ninguna.
- **Cómo se probó:** comandos re-ejecutados por shell (arriba) + gates documentales (Step 3).
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos.
  - [x] No saltarse la clarificación: contrato explícito del plan.
  - [x] No declarar done sin verificar contra acceptance criteria.
  - [x] No ignorar fallos (los gates se reportan con su salida real).
  - [x] No un solo intento de búsqueda: `rg` sobre todo el workspace.
  - [x] Citar supuestos: el "aceptado" del Backlog se mide, no se asume.
  - [x] Sin reintentos en bucle.
  - [x] Pasos conectados al objetivo.
  - [x] Sin degradar chequeos en paths sensibles (no aplica).
  - [x] Presupuesto acotado.
  - [x] Cobertura SDP declarada (8 SDP + `documentation-skill` por Regla 3).
- **Doubt-driven-development (degradado, mismas preguntas que haría el revisor):**
  1. *¿El mapeo se sostiene más allá de "el archivo existe"?* Sí: `CI_POLICY.md:1047-1049,1066-1069,663,669-670` declara los tres renames en prosa.
  2. *¿Se reintroducen nombres viejos como vigentes?* No: solo en la columna «Named above (stale, kept for traceability)» del mapeo.
  3. *¿Se presenta el ADR como aceptado?* No: la enmienda dice `proposed` y condiciona la inmutabilidad al `status`.
  4. *¿Hay claims nuevos sin comando?* No: README `:14-16,:301` verificado por grep; los conteos llevan su comando.
  5. *¿Se tocó texto ajeno?* No: `:46` intacto y frontmatter sin cambios; el path no cambia, así que los índices generados no cambian por este ADR.
- **Veredicto:** ✅ approve **degradado** — requiere confirmación independiente del orquestador antes del ACCEPT.

## Notas

- `documentation-skill` §4 exige inmutabilidad solo para ADRs **aceptados**; el frontmatter medido es `proposed`, así que la enmienda fechada es la corrección mínima y la supersesión queda como plan B si el owner cambia el status.
- Release N/A: no hay cambio de código, API pública ni artefacto de release.
- Coordinación: `FIND-981` (wave 3) edita el mismo ADR para `vantadb-node`/números; `FIND-399` barre nombres viejos en otros runbooks.
