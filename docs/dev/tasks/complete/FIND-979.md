---
title: "FIND-979: el lock de examples declara una versión vieja del paquete vecino y el check no lo ve"
kind: task
status: completed
description: "El lock de examples entra al sync de versiones con claves filtradas (sin subárboles node_modules) y un negativo sembrado lo demuestra: pkg-node 0.9.0 -> 0.10.0, --self-test 23/23, --check exit 0."
id: FIND-979
---

# FIND-979: el lock de examples declara una versión vieja del paquete vecino y el check no lo ve

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (Task 12, wave 3)
- **Fuente:** fila `FIND-979` del Backlog (re-definida por el Paso 0 del plan: la fila original la resolvió FIND-980)
- **Esfuerzo:** 🟡 2-4h (1d appetite)
- **Prioridad:** 🟡 Alta
- **Tipo:** JS/Mixto (script de sync + lockfile npm)
- **Turns estimados:** 8
- **Medición:** `node scripts/docs/sync-workspace-version.mjs --check` → exit 0 (no ve examples) y `node -e "const l=require('./examples/typescript/package-lock.json');console.log(l.packages['../../vantadb/wasm/pkg-node'].version)"` → `0.9.0` (el resto de las entradas propias: 0.10.0). Al cerrar: el mismo comando de versiones propias del lock de examples → todas 0.10.0 y `--check` exit 0.
- **Creado:** 2026-12-15T21:27
- **last-synced:** 2026-12-15T21:45
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.github/workflows/docs-gates.yml:356-359` (self-test + `--check`), consumidores del sync: `release.yml`, `.githooks/pre-push` (FIND-958), flujo de release de `docs/dev/workflow/PUBLISH.md:221-255` |
| Callees | `scripts/docs/lib.mjs` (`ROOT`, `abs`), `node:fs`, `node:child_process` (regen en `--write`), `examples/typescript/package-lock.json`, `examples/typescript/package.json:16` |
| Implicaciones | `--check` pasa a auditar el lock de examples (nuevo target); `--write` solo puede reescribir claves propias (sin `node_modules`); el exit code del gate no cambia en estado sano; `vantadb/ts/package-lock.json` no se toca (FIND-980 cerrado) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/docs/sync-workspace-version.mjs` (1171 líneas), `examples/typescript/package.json` (18), `examples/typescript/package-lock.json` (estructura: 586 entradas `packages`, lockfileVersion 3, round-trip JSON byte-idéntico medido), `.opencode/rules/release-ci.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `scripts/docs/lib.mjs` (`ROOT`, `abs`); `node:fs`, `node:child_process`.
- **Archivos que referencian a los editados (referencias entrantes):** `.github/workflows/docs-gates.yml:356-359` (invoca `--self-test` y `--check`); `docs/dev/workflow/PUBLISH.md:221-255` (documenta `--write`/`--check`/`--self-test`); `release.yml`/`.githooks/pre-push` como consumidores del gate. `codegraph_codegraph_explore` confirma 1 caller de `nodeLockOwnVersions` y 2 de `transformNodeLockJson`/`buildTargetSpecs`, todos dentro del mismo script, sin tests externos que los cubran (el `--self-test` es la única cobertura).
- **Veredicto impacto:** medio-bajo. Cambia la clasificación de claves en dos funciones compartidas por los dos locks; el estado sano queda verde y el único efecto negativo posible (falso positivo masivo o reescritura de terceros) queda cubierto por el negativo y por el self-test.

## Contrato

"`node scripts/docs/sync-workspace-version.mjs --self-test` pasa; `node scripts/docs/sync-workspace-version.mjs --check` sale exit 0 en estado sano auditando el lock de examples; un negativo sembrado (`../../vantadb/wasm/pkg-node` = 0.9.0) hace exit 1 nombrando ESA entrada y ninguna `node_modules/*`; `--write` no puede reescribir versiones de terceros (mismo filtro en parse y transform)."

## Spec (SDD)

No es feature-add: no agrega símbolos públicos nuevos (el helper de filtro queda módulo-interno, sin export; el target nuevo es una entrada de datos en `buildTargetSpecs`, no API pública). Igual se dejan las decisiones con su evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo distinguir claves propias en `packages` | A: filtro de ruta `key.startsWith("..") && !segmento node_modules` (simple, no necesita el set interno) / B: solo claves cuyo `name` esté en el set interno de crates (más preciso pero acopla el parse del lock al set de crates y no cubre entradas linkadas sin `name` propio) | A | ✅ decidido-por-evidencia (ref: `examples/typescript/package-lock.json` tiene 583 claves `..`, 579 con `node_modules`; las 4 claves de ruta pura son los paquetes del workspace) |
| 2 | ¿El lock de examples va como spec propio o comparte el del ts? | A: spec propio con el mismo parse/transform (una entrada por fichero, el label del drift ya distingue) / B: agrupar en una lista de locks del mismo tipo (abstracción para 2 usos) | A | ✅ decidido-por-evidencia (ref: `buildTargetSpecs` ya repite el patrón por crate en `:513-528`) |
| 3 | ¿Agregar `benchmarks/package-lock.json` y `vantadb/native/package-lock.json`? | A: no (fuera de la zona exclusiva de esta tarea) / B: sí (más cobertura) | A | ✅ decidido-por-evidencia: benchmarks no tiene entradas propias (parse → `null`, no juzgable) y native no está en la zona; se anota como fuera de scope en Notas |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) una clave de `packages` que atraviesa `node_modules` NUNCA se clasifica como propia ni se reescribe; (2) `vantadb/ts/package-lock.json` queda en 0.10.0 y no se toca (FIND-980 cerrado); (3) el exit code del gate en estado sano sigue siendo 0 y el de drift 1; (4) el lock de examples se re-serializa byte-idéntico salvo la línea sincronizada (round-trip medido: byte-idéntico — 177937 B antes del bump, 177938 B commiteado).
- **Comandos de verificación:** `node scripts/docs/sync-workspace-version.mjs --self-test` → exit 0 · `node scripts/docs/sync-workspace-version.mjs --check` → exit 0 en estado sano · negativo sembrado → exit 1.
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-979: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS · `OK` ↔ ✅ COMPLETED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea del plan (wave 3 restante) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (el fix reduce deuda: hoy el drift del lock de examples es invisible y el filtro `..` es un falso positivo latente).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | `--self-test` ✅ + `--check` ✅ + negativo sembrado exit 1 ✅ |
| **Commit** | commit atómico, conventional (`fix(docs): FIND-979 …`), verificación mecánica |
| **Release** | N/A — sin publish; el gate `docs-gates.yml` corre el self-test + check en CI |

## Herramientas necesarias

- Terminal Node (`node scripts/docs/sync-workspace-version.mjs …`)
- `codegraph_codegraph_explore` (blast radius), `codebase-memory-mcp_check_index_coverage`

**Skills cargadas (SDP):** `test-driven-development` (RED→GREEN del filtro con fixture), `incremental-implementation` (slice: filtro → spec → lock → negativo), `source-driven-development` (formato de `packages` en lockfile v3), `context-engineering` (jerarquía de contexto del discovery). Base del SDP (no re-cargadas, ya vigentes por AGENTS.md/prompt): `campaign-executor`, `progreso`, `writing-guidelines`, `writing-plans`. `pinned: []`.

## Investigation Notes

- `examples/typescript/package-lock.json`: lockfileVersion 3, 586 entradas en `packages`, 583 claves empiezan con `..`; solo 4 NO contienen `node_modules` (`../../vantadb/native` 0.10.0, `../../vantadb/ts` 0.10.0, `../../vantadb/wasm/pkg` 0.10.0, `../../vantadb/wasm/pkg-node` **0.9.0**). La raíz no tiene `version` ni `packages[""] .version` (paquete privado).
- Las 579 claves restantes son `../../vantadb/native/node_modules/<dep>` con versiones de terceros: `key.startsWith("..")` las clasificaría como propias → drift falso masivo y, en `--write`, reescritura de versiones de terceros.
- `vantadb/ts/package-lock.json`: 4 claves `..` sin `node_modules`, todas 0.10.0 → el check actual sale exit 0 (`ok vantadb/ts/package-lock.json: 0.10.0`).
- `benchmarks/package-lock.json`: 3 entradas, sin `version` en raíz ni `packages[""]`, sin claves `..` → parse devuelve `null`, no juzgable. `vantadb/native/package-lock.json`: raíz 0.10.0, sin claves `..` → juzgable pero fuera de la zona de esta tarea.
- `vantadb/wasm/pkg-node/package.json` local dice 0.9.0 pero el directorio es artefacto de build git-ignorado (`vantadb/wasm/pkg-node/.gitignore:1: *`): el lock es tracked y debe seguir la versión del workspace, igual que el resto de entradas propias. No es un hallazgo de código (se regenera al rebuildear).
- Round-trip de re-serialización del lock de examples: `JSON.stringify(JSON.parse(text), null, 2) + "\n"` === texto original (177937 B pre-cambio; 177938 B tras el bump de 1 byte) → `--write` no produce diff masivo.
- npm lockfile v3: `packages` "maps package locations to an object containing the information about that package. The root project is typically listed with a key of `""`" (documentación citada en el comentario de `sync-workspace-version.mjs:286-291`); las entradas de paquetes enlazados llevan `{resolved, link:true}` en `node_modules/<name>` y la versión en la clave destino.
- Consumidores del sync: `.github/workflows/docs-gates.yml:356-359` corre `--self-test` y `--check`; `docs/dev/workflow/PUBLISH.md:221-255` documenta los tres modos.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 100% |

## Evidencia de ejecución (comandos → salida real)

| Step | Comando | Salida | Exit |
|------|---------|--------|------|
| 1 (RED) | `node scripts/docs/sync-workspace-version.mjs --self-test` | `FAIL package-lock.json: a node_modules subtree under a path key is not own -- third-party entry leaked into own versions: got ../native=0.9.0, ../native/node_modules/dep=0.8.0` · `21/22 assertions passed — 1 FAILED` | 1 |
| 2 (GREEN) | idem | `22/22 assertions passed` | 0 |
| 3 (RED del spec) | idem (con la aserción de cobertura) | `FAIL node lock: buildTargetSpecs covers both workspace node locks -- missing node lock spec examples/typescript/package-lock.json` · `22/23` | 1 |
| 3 (GREEN + negativo natural) | `node scripts/docs/sync-workspace-version.mjs --check` | `DRIFT examples/typescript/package-lock.json: found '../../vantadb/native=0.10.0, ../../vantadb/ts=0.10.0, ../../vantadb/wasm/pkg=0.10.0, ../../vantadb/wasm/pkg-node=0.9.0', expected '0.10.0'` · sin ninguna clave `node_modules/*` | 1 |
| 4 (lock sincronizado) | `node scripts/docs/sync-workspace-version.mjs --check` | `ok examples/typescript/package-lock.json: 0.10.0` · `OK: All 27 manifests synchronized with workspace version 0.10.0.` | 0 |
| 4 (negativo sembrado) | sembrar `pkg-node` 0.9.0 + `--check` | mismo `DRIFT` de arriba, solo esa entrada | 1 |
| 4 (restaurado) | `--check` | `OK: All 27 manifests …` | 0 |
| verify | `node --check scripts/docs/sync-workspace-version.mjs` | sin salida | 0 |
| verify | `prettier --check scripts/docs/sync-workspace-version.mjs` | `All matched files use Prettier code style!` | 0 |
| verify | `git diff --stat examples/typescript/package-lock.json` | `1 file changed, 1 insertion(+), 1 deletion(-)` | — |
| verify (self-test final) | `--self-test` | `23/23 assertions passed` | 0 |

Pre-existentes ajenos al cambio (no introducidos por esta tarea): `node scripts/docs/check-docs.mjs` sigue en exit 1 por el frontmatter ausente de `docs/dev/tasks/complete/FIND-173.md` (fichero de otro carril; los task files FIND-1055/1103 y el mío solo quedan en la lista "reporting only"); `gen-index.mjs --check` por drift del índice de avance; `validate-docs-coverage.ps1` por el espejo de skills (`vantadb-mcp`). Ninguno menciona este script ni el lock de examples.

`campaign_verify_cmd` devolvió `exitCode: -1` sin stdout/stderr (bug intermitente del server, ya registrado por FIND-173): los comandos se corrieron por shell y se declaran aquí.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: el cambio no acepta input de usuario, no toca auth/datos de usuario ni dependencias; el único riesgo es clasificar mal claves del lock (cubierto por el negativo).
- [x] **PERFORMANCE** — no aplica: script de gate, no hot path; el coste añadido es parsear un JSON de 178 KB una vez por ejecución.

## Steps

### Step 1: RED — fixture del filtro en `--self-test`
- **Archivos:** `scripts/docs/sync-workspace-version.mjs` (self-test, junto a 9c)
- **Acción:** agregar la aserción 9d: lock con `../native` = 0.9.0 (propia, correcta) + `../native/node_modules/dep` = 0.8.0 (tercero) → `parseNodeLockVersion` === "0.9.0" (hoy devuelve drift falso), el transform no toca la dep, y un lock cuyas únicas claves `..` son anidadas bajo `node_modules` → parse `null` (no juzgable).
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` → FALLA hoy por la razón correcta (falso positivo).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — filtrar claves propias por ruta pura
- **Archivos:** `scripts/docs/sync-workspace-version.mjs` (`nodeLockOwnVersions`, `transformNodeLockJson`)
- **Acción:** helper módulo-interno `isOwnPathKey(key)` = `key.startsWith("..")` y ningún segmento `node_modules`; usarlo en ambas funciones (parse y transform comparten el criterio, sin divergencia posible).
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` → exit 0.
- **Estado:** ✅ COMPLETED

### Step 3: spec del lock de examples + negativo real
- **Archivos:** `scripts/docs/sync-workspace-version.mjs` (`buildTargetSpecs` + aserción de cobertura)
- **Acción:** agregar `examples/typescript/package-lock.json` con el mismo parse/transform; aserción en el self-test de que el spec existe.
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --check` → exit 1 nombrando `examples/typescript/package-lock.json: found '…pkg-node=0.9.0…'` (drift real, negativo natural antes del fix del lock).
- **Estado:** ✅ COMPLETED

### Step 4: sincronizar el lock, negativo sembrado y verify final
- **Archivos:** `examples/typescript/package-lock.json`
- **Acción:** cambiar la única línea `"version": "0.9.0"` de `../../vantadb/wasm/pkg-node` a 0.10.0; luego sembrar de nuevo 0.9.0, correr `--check` (exit 1), restaurar 0.10.0 y confirmar exit 0. Confirmar `git diff` del lock = 1 línea.
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` ✅ · `--check` ✅ · negativo sembrado exit 1 ✅ · `git diff --stat examples/typescript/package-lock.json` = 1 line change.
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-980: cerrada (`29516d242`, extendió `nodeLockOwnVersions` a claves `..*` en `vantadb/ts/package-lock.json`) — se parte de HEAD, no se reabre.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador.

- **Revisor:** `vanta-review` (subagente en contexto fresco, sesión `ses_d83840ee1ffeHhLO4PM3QOM6En`) — tier Fast (`scripts/**` + `examples/**` no están en la lista Adversarial)
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor, no por el implementador: `git show HEAD:examples/typescript/package-lock.json` → `../../vantadb/wasm/pkg-node` = 0.9.0 (diff 1 línea a 0.10.0; las 4 entradas propias hoy 0.10.0) · `node scripts/docs/sync-workspace-version.mjs --self-test` → 23/23 exit 0 · `--check` → exit 0 (`ok examples/typescript/package-lock.json: 0.10.0`, 27 manifests) · negativo sembrado por el revisor (0.10.0→0.9.0, restaurado en `finally`, sha256 idéntico) → exit 1 con `DRIFT` nombrando solo `../../vantadb/wasm/pkg-node=0.9.0` y ninguna clave `node_modules/*`; restaurado → exit 0.
- **Enfoque:** ok — `isOwnPathKey` (ruta `..` sin segmento `node_modules`) es el discriminador correcto: el filtro por set de nombres de crate se descartó con evidencia (los nombres npm no son los de Cargo, `vantadb-wasm` mapea a 2 claves de ruta distintas y acopla el parse al set). Parse y transform comparten el helper → no pueden divergir; `--write` re-parsea antes de escribir (fail-closed).
- **Cómo se probó:** evidencia mecánica re-ejecutada por el revisor: self-test (fixture de subárbol node_modules: excluido del parse, no reescrito por el transform, lock con solo claves anidadas → `null`), aserción de cobertura del spec, negativo sobre el fichero real, y round-trip byte-idéntico (`examples` 177938 B, `ts` 112139 B). `vantadb/ts/package-lock.json` sin tocar.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (el rojo de `check-docs` restante es ajeno: `complete/FIND-173.md`).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): SKILLS_CARGADAS cubre el dominio (TDD + incremental + source-driven + context-engineering; `pinned: []`).
- **Veredicto:** ✅ approve (ronda 1: cambios requeridos → frontmatter del task file y conteo de bytes corregidos → ronda 2: approve)

## Notas

- Re-definición del Paso 0: la fila original (check de links del lock de `vantadb/ts`) ya la resolvió FIND-980; el residuo es la MISMA clase de drift en otro lock del workspace, con fix acotado y negativo posible.
- `NOTICED BUT NOT TOUCHING`: `vantadb/native/package-lock.json` sería juzgable por raíz (0.10.0) y `benchmarks/package-lock.json` no es juzgable (sin entradas propias) — fuera de la zona exclusiva de esta tarea; si se quiere extender cobertura, es una fila nueva.
- `vantadb/wasm/pkg-node/package.json` local está en 0.9.0 por ser artefacto de build git-ignorado y viejo; se regenera con wasm-pack. El lock es tracked y es lo que se sincroniza.
- Gate D no disparado (sin símbolos públicos nuevos) · Gate V no disparado (sin fallos repetidos) · Gate C evaluado al cierre.
