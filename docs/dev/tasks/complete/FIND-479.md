---
title: FIND-479 - transformNodeLockJson identifica las entradas del lockfile por clave, no por posicion
kind: task
status: completed
description: El transform del package-lock contaba apariciones de "version" y sustituia las dos primeras; un lockfile reordenado escribia la version del workspace en la dependencia y dejaba packages[""] atras
tags: [release, packaging, npm, versioning]
---

# FIND-479 - `transformNodeLockJson` por clave, no por contador posicional

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (CI, release & packaging · Baja · 1h)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-479` — auditoría profunda v0.9.0 (2026-10-20), subagente S1
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED
- **Medición:** `node scripts/docs/sync-workspace-version.mjs --self-test` → antes `15/18 assertions passed — 3 FAILED` (exit 1) · después `18/18 assertions passed` (exit 0). Lock real **reordenado en memoria** (el lock commiteado sí tiene el orden correcto: L3 raíz, L9 `packages[""]`; el defecto es latente, no activo): con una dependencia antes de `""`, HEAD escribía `9.9.9` en `"../vantadb-node"` y dejaba `packages[""]` en `0.10.0`; el transform por clave escribe raíz + `packages[""]` y deja la dependencia en `0.9.0`. Sin cambio de versión el transform devuelve el fichero **byte-idéntico** (111 355 B y 237 286 B, los dos locks del repo).
- **Workflow:** bug-fix (C0)
- **SDP:** campaign-executor · progreso · writing-guidelines · writing-plans · incremental-implementation · test-driven-development · context-engineering · source-driven-development

## Objetivo

`transformNodeLockJson` sustituía las **dos primeras** apariciones de `"version":` del
`package-lock.json`, asumiendo que son la raíz y `packages[""]`. La premisa es
puramente posicional: la identidad de una entrada del lockfile es su **clave**
(`packages` es un mapa ruta → descriptor y el proyecto raíz vive bajo `""`, npm
docs: <https://docs.npmjs.com/cli/v11/configuring-npm/package-lock-json>), no su
orden en el texto. Un `packages` reordenado —o un lock sin `version` raíz— hacía
que el bump escribiera la versión del workspace **en la dependencia** que ocupara
el segundo lugar y dejara el propio paquete sin tocar.

## Contrato

```
node scripts/docs/sync-workspace-version.mjs --self-test && node scripts/docs/sync-workspace-version.mjs --check
```

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/docs/sync-workspace-version.mjs` (844 L) · `docs/dev/Backlog.md` fila `FIND-479` · `docs/dev/plans/2026-12-04-correcciones-lote.md` (sección CI/release) · `.opencode/rules/release-ci.md` · `docs/_schema/frontmatter.schema.json` · `scripts/docs/lib.mjs:426-467` (`validateFrontmatter`) · `vantadb-ts/package-lock.json` (estructura: `lockfileVersion: 3`, `packages[""]`, `"../vantadb-node"`).
- **Referencias hacia dentro (imports):** `node:fs`, `node:child_process`, `./lib.mjs` (`ROOT`, `abs`). Exporta `parseNodeLockVersion` y `transformNodeLockJson`; el único consumidor es el propio módulo (`buildTargetSpecs` → spec `vantadb-ts/package-lock.json`, `selfTest`).
- **Referencias entrantes (quién ejecuta el script):** `.github/workflows/docs-gates.yml:356-359` (`--self-test` + `--check`, gate de CI) · `.github/workflows/release.yml:140` (`--write` sobre la rama `release-plz-*`) · `justfile:171` / `Justfile:171` (bump) · `.githooks/pre-push` → `dev-tools/readiness.ps1`. Ninguno depende del formato interno: el contrato es exit code + los 22 manifiestos en `--check`.
- **Veredicto de impacto:** cambio contenido en dos funciones puras del módulo; ninguna otra parte del repo parsea el lock (único hit de `package-lock` en `scripts/`: este fichero). El reserializado se validó byte-idéntico en los dos locks reales antes de escribir el código.

## Blast Radius

| Consumidor | Qué se rompe si el orden de `packages` cambia |
|---|---|
| `release.yml:140` (`--write` en el Release PR) | Con el contador posicional, el lockfile publicado dentro del tarball npm (`vantadb`) quedaba con la versión del workspace en `"../vantadb-node"` y la suya propia sin actualizar. `npm ci` no lo detecta y ningún gate lo comprobaba antes de este cambio. |
| `docs-gates.yml:357` (`--self-test`) | Es el gate que ahora prueba el caso reordenado; sin las 3 aserciones nuevas el defecto vuelve sin que nada lo note. |
| `docs-gates.yml:359` (`--check`) | Sigue leyendo raíz + `packages[""]`; ahora por clave, así que un lock reordenado se audita igual (antes podía reportar "sincronizado" mirando una dependencia). |
| `justfile` / `Justfile:171`, `.githooks/pre-push` | N/A: invocan el script, no su lógica. |

## Implementación (2 funciones + 3 aserciones)

1. `nodeLockOwnVersions(text)` (nuevo helper privado): `JSON.parse` → `lock.version` +
   `lock.packages[""].version`. Un lock ilegible devuelve `null` (nunca un valor parcial).
2. `parseNodeLockVersion`: lee las dos versiones propias por clave; devuelve `null` si no
   hay ninguna, el valor común si coinciden, y `"a, b"` cuando divergen (señal de drift
   que consume el loop principal, FIND-639).
3. `transformNodeLockJson`: `JSON.parse` → asigna `lock.version` (solo si existía) y
   `lock.packages[""].version` → `JSON.stringify(lock, null, 2) + "\n"`. JSON malformado
   se devuelve intacto: el loop principal re-parsea y falla cerrado (FIND-468), así que no
   puede escribir un bump a medias.

## Steps

### Step 1: RED — aserciones del orden y del lock sin `version` raíz

- **Archivos:** `scripts/docs/sync-workspace-version.mjs` (`selfTest`)
- **Acción:** 3 assertions nuevas: (a) dependencia antes de `packages[""]`, (b) lock sin
  `version` raíz, (c) JSON malformado intacto.
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` → `15/18 … 3 FAILED`, exit 1.
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — transform y parse por clave

- **Archivos:** `scripts/docs/sync-workspace-version.mjs`
- **Verify:** `--self-test` → `18/18 assertions passed`, exit 0 · `--check` → `OK: All 22 manifests synchronized`.
- **Estado:** ✅ COMPLETED

### Step 3: Medición sobre el lock real

- **Verify:** transform de los dos locks reales con su propia versión → byte-idéntico;
  con `9.9.9` → exactamente 2 líneas cambiadas (raíz + `packages[""]`), `"../vantadb-node"` intacto.
- **Estado:** ✅ COMPLETED

### Step 4: Documentación y gates de docs

- **Archivos:** `docs/dev/tasks/FIND-479.md`
- **Verify:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` (sin violaciones nuevas de este fichero).
- **Estado:** ✅ COMPLETED

## Herramientas

`node` (runner del repo para `scripts/docs/*`: `--self-test` embebido, sin framework externo) · `codegraph_codegraph_explore` (blast radius) · `rg` (callers y workflows).

## Review

- **Agente:** `vanta-review` (P2-01, contexto distinto al del implementador; sesión `ses_dbbdd4390ffeTmxa0bv2wz1Nul`).
- **Veredicto:** **approve** (2026-12-04).
- **Tier:** Fast (`scripts/docs/**` + `docs/dev/tasks/**`, sin paths adversariales).

Evidencia del revisor, reproducida de forma independiente:

- **Premisa:** reconstruyó las dos funciones de `HEAD` y las corrió sobre el lock real reordenado en memoria → HEAD `root=9.9.9`, `packages[""]=0.10.0` (intacto), `packages["../vantadb-node"]=9.9.9`; NEW `root=9.9.9`, `packages[""]=9.9.9`, dep en `0.9.0`.
- **Contrato:** `node scripts/docs/sync-workspace-version.mjs --self-test && node scripts/docs/sync-workspace-version.mjs --check` → `18/18 assertions passed` + `OK: All 22 manifests synchronized`, exit 0; `node --check` exit 0.
- **Sin residuo posicional:** `rg "seen\s*<=|ownCount|slice\(0,"` → 0 hits.
- **Round-trip medido, no asumido:** 111 355 B y 237 286 B byte-idénticos; con bump cambian exactamente 2 líneas (raíz + `packages[""]`).
- **RED reproducido:** los 3 checks nuevos fallan contra `HEAD` (15/18) y pasan en el working tree (18/18).
- **Fail-closed:** lock malformado → intacto + re-parse del loop (`:857-863`); drift raíz vs `packages[""]` → `"0.10.0, 0.9.0"` → DRIFT.

Hallazgos no bloqueantes del revisor y su disposición:

| Hallazgo | Disposición |
|---|---|
| La medición decía "lock real reordenado" pudiendo leerse como lock del repo roto | corregido (`## Metadata`, "reordenado en memoria") |
| `nodeLockOwnVersions` tiene un solo call site | se conserva: nombra la regla de identidad una sola vez y cita la doc de npm en el punto donde se decide |
| Falso "synced" patológico: `packages[""]` con `version` no-string se filtra y el parse no lo ve | se declara como deuda (inalcanzable con un lock emitido por npm v2/v3) |
| `vantadb-ts/package-lock.json` tiene `packages["../vantadb-node"].version = "0.9.0"` vs `vantadb-node/package.json` en `0.10.0`, invisible para `--check` | fuera de scope (ZONE EXCLUSIVE: no se edita el lock); va como deuda con fila `FIND-*` propuesta |

## Notas

- No se tocó el formato de los ficheros en disco: con la versión ya correcta el transform
  devuelve la entrada byte a byte (verificado sobre 111 KB y 237 KB), así que el `--write`
  del Release PR no introduce churn.
- `parseNodeLockVersion` comparte la premisa con el transform (era el mismo contador
  implícito): se arreglaron las dos, porque dejar el parser posicional habría reportado
  drift falso sobre un lock que el transform ya sincronizaba bien.

## Context Save Point

- **Fecha:** 2026-12-04
- **Branch:** `develop`
- **CI pendiente:** no (cambio local, sin push por H-03)
- **Decisiones:** reserializar con `JSON.stringify(lock, null, 2)` en vez de un regex
  anclado a `packages` — el round-trip es byte-idéntico en los dos locks reales y la
  identidad pasa a ser la clave por construcción, no por patrón.
- **Problemas conocidos:** `node scripts/docs/check-docs.mjs` ya sale 1 en `develop` por
  `docs/dev/tasks/FIND-245.md` y `FIND-261.md` (description > 400) — ajeno a esta tarea.
- **Próxima tarea:** ninguna (tarea única).
