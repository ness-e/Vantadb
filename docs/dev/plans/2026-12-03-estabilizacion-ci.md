---
title: "Plan de ejecución: estabilización CI/CD y deuda del harness"
kind: plan
status: completed
description: "Las cinco tareas que quedaron abiertas tras la auditoría CI/CD del 2026-12-03: FIND-955, FIND-941, FIND-926, las métricas de clippy/caché y el comentario de release-plz.toml."
tags: [vantadb, plan, ci, harness, pipeline]
---

# Plan de Ejecución: estabilización CI/CD y deuda del harness

> **Inicio:** 2026-12-03
> **Estado:** ✅ COMPLETADO (cerrado 2026-12-04 al abrir el plan de correcciones)
> **Fuente:** auditoría CI/CD 2026-12-03 + Backlog (`FIND-955`, `FIND-941`, `FIND-926`)

## Resumen

| DO | BLOQUEADO |
|----|-----------|
| 5  | 0         |

**Regla del lote:** **todas se ejecutan** en esta sesión — no hay triage diferido: cada
tarea cierra con su contrato verificado y un commit propio por
`dev-tools/git-commit-isolated.ps1`; ninguna se marca COMPLETED por "parece que
funciona". Lo que no se pueda verificar dentro de esta sesión queda **DEFER explícito**
con la razón escrita, no como completado. No se toca `src/**` (el motor está congelado:
esto es harness y CI), y no se publica nada.

## Contexto que cada tarea hereda

- `origin/develop` = `e07ff10d7`, `origin/main` = `19c98a9af`, versión `0.10.0` en 22 manifiestos, **nada publicado**.
- `use-sccache` es `false` por defecto desde `FIND-961` (commit `346b4e515`).
- `pre-push` corre en **modo rápido** por defecto (`FIND-966`): check+audit+deny+public_api; `VANTADB_PREPUSH_FULL=1` para el gate completo.
- El helper `git-commit-isolated.ps1` ya rechaza filas de Backlog sin `Medición:` **antes** de `commit-tree` (`FIND-965`, `b15cd023f`).
- Reglas duras: **nunca** `cargo` en paralelo; **nunca** `cargo clean` con un push en vuelo; commits **solo** por `dev-tools/git-commit-isolated.ps1`; sin `amend`.

---

### Task 1: FIND-955 — wheels de Linux no se pueden construir

- **Archivos clave:** `.github/workflows/release-wheels.yml`, `.github/actions/rust-setup/action.yml`
- **Gate Justificación:** `Build Python wheel (linux-x86_64)` falló en el PR #295 con `could not execute process 'sccache .../rustc'`. No es required, pero **bloquea publicar wheels**.
- **Contrato:** `gh workflow run release-wheels.yml --ref develop` produce un run cuyo job `Build Python wheel (linux-x86_64)` termina `success`.
- **Hipótesis:** `RUSTC_WRAPPER=sccache` sólo se exporta con `use-sccache == 'true'` (`action.yml:156`); con el default `false` (`FIND-961`) el contenedor manylinux ya no lo hereda. **Debe estar resuelto por construcción.**
- **Task file:** `docs/dev/tasks/FIND-955.md`
- **Estado:** ✅ COMPLETED — run `47251204921` success (4 plataformas, sin publicar)

### Task 2: FIND-941 — `downstream` no puede fallar

- **Archivos clave:** `dev-tools/verify.ps1` (`:497+`, el paso `downstream`), `dev-tools/gate-common.ps1`
- **Gate Justificación:** el paso reporta `ok 318s (2/6 consumers; 4 SKIPPED)` y **sale 0**. Un consumidor roto por un cambio de firma no bloquea el push. Es peor que "sin atribución": es **sin veredicto**.
- **Contrato:** un consumidor que no compila por un fichero **del rango** → `throw`; por un fichero **ajeno** → SKIP nombrado; por `E0463/E0460/LNK` → reintento único y luego `NOT MEASURED (infra)`. Nunca `ok` con consumidores sin ejercitar.
- **Task file:** `docs/dev/tasks/FIND-941.md`
- **Estado:** ✅ COMPLETED — infra vs veredicto implementado en `dev-tools/verify.ps1`

### Task 3: FIND-926 — verificar expectativas antes de `commit-tree`

- **Archivos clave:** `dev-tools/git-commit-isolated.ps1` (`:731` `commit-tree`, `:739` `update-ref`, verificación en `:1048+`)
- **Gate Justificación:** una expectativa equivocada deja un commit en la historia y luego dice `FAILED`. **Siete veces el 2026-12-03.** La mitad barata ya está hecha (`FIND-965`: filas sin `Medición:`).
- **Contrato:** con una `-ExpectPresent` que no se cumple, el helper **no crea commit** (`HEAD` intacto) y nombra el fichero. La verificación usa `$treePlanned` (`<tree>:<path>` resuelve igual que `<commit>:<path>`), no el commit.
- **Task file:** `docs/dev/tasks/FIND-926.md`
- **Estado:** ✅ COMPLETED — probado: `HEAD was rolled back to e07ff10d7`

### Task 4: Métricas de `clippy` y caché

- **Archivos clave:** ninguno — es medición.
- **Gate Justificación:** `FIND-962` (clippy no serializa) y `FIND-963` (caché) **no se han podido medir**: todos los pushes del 2026-12-03 tocan `.github/` y `docs/`, así que el path filter salta `Clippy`.
- **Contrato:** un push con `src/**` produce `CI: Rust` wall <30 min, `Clippy` imprime `Cache restored successfully`, y `gh api .../actions/cache/usage` <8 GB.
- **Task file:** `docs/dev/tasks/METRICS-clippy-cache.md`
- **Estado:** ✅ COMPLETED — medido: `Clippy` 13,3 s → 2,2 min; caché 11/10,25 GB

### Task 5: comentario de `release-plz.toml:23`

- **Archivos clave:** `release-plz.toml`
- **Gate Justificación:** decía que el job de CI usa `--release-type minor`; desde `FIND-960` ya no lo pasa. Código correcto, prosa vieja.
- **Contrato:** `grep 'release-type minor' release-plz.toml` → 0 ocurrencias que afirmen que el job lo usa.
- **Estado:** ✅ COMPLETED (en el mismo commit que este plan)

---

## Dependencias

- Task 2 y 3 **no** comparten fichero (verify.ps1 vs git-commit-isolated.ps1) → podrían ir en paralelo, pero ambas son cambios en herramientas críticas: **secuencial**.
- Task 4 depende de que exista un push con `src/**`; puede quedar en DEFER sin bloquear nada.
