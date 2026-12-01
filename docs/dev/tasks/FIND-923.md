---
title: "FIND-923: el pre-push resolvia la base de una rama nueva contra origin/HEAD y juzgaba todo el fork con main"
kind: task
status: active
description: "Una rama cortada de develop se empujaba por primera vez y el hook medía merge-base(rama, origin/HEAD)..rama; origin/HEAD apunta a main, así que el rango incluía todo lo divergido desde el fork: 134 violaciones de cierre en una rama de 12 commits cuya base real es el tip de develop. Se resolvió como 'commits que no están en ninguna rama de origin'. Con la regla 14 (develop por PR) esto bloqueaba todo PR."
---

# FIND-923: la primera push de una rama nueva medía el rango equivocado

## Metadata
- **Fuente:** el push de la rama `wave/2026-11-30` (2026-12-01)
- **Origen:** regla 14 (`develop` se actualiza por PR) — el flujo que estrenó el defecto
- **Estado:** ✅ COMPLETED (2026-12-01)

## El síntoma

Primera push de la rama con **12 commits**:

```
FAIL  FIND-430 : row removed from docs/dev/Backlog.md with NO entry in docs/dev/avance/
FAIL  FIND-432 : …
FAIL  FIND-481 : …
CLOSURE: 134 violation(s)
pre-push: readiness FAILED (exit 1). Push BLOCKED.
```

Y la misma comprobación contra la base correcta:

```
check-closure -Diff -Base origin/develop → CLOSURE OK (diff-scoped)
```

## La causa, en una línea de código

`.githooks/pre-push:120`, camino de rama nueva (`remote_sha == 0000…`):

```sh
base=$(git merge-base "$local_sha" origin/HEAD 2>/dev/null || true)
```

`origin/HEAD` apunta a **`refs/remotes/origin/main`** — la rama **por defecto del remoto**, no la rama de la que se cortó el trabajo. Una rama cortada de `develop` mide entonces:

```
merge-base(rama, origin/main)..rama   →  todos los commits desde el fork con main
```

medido: `134` violaciones de cierre; real: `12` commits.

El fallback al commit raíz era peor, no mejor: también mide todo.

## Por qué importa más de lo que parece

Con la **regla 14** el push directo a `develop` dejó de existir, así que **el camino de rama nueva es el único**. Un hook que no puede medir una rama nueva bloquea **el 100 % de los cambios**: el defecto estaba latente desde siempre y se volvió total el día que el flujo cambió.

## El cambio

La base es lo que **viaja**: los commits que **no están en ninguna rama de `origin`**.

```sh
oldest=$(git rev-list "$local_sha" --not --remotes=origin --reverse | head -1)
base=$(git rev-parse --verify --quiet "$oldest^")   # el padre del más antiguo
```

- No depende de qué rama es la "de integración" ni de a dónde apunta `origin/HEAD`.
- Si el más antiguo es el commit raíz de la rama, `oldest^` no existe y la base es ese commit.
- `VERBOSE_PUSH=1` imprime la base elegida y cuántos commits viajan, para que el próximo diagnóstico no sea a ciegas.
- Los dos fallbacks anteriores se conservan **detrás**, no delante: si `--not --remotes=origin` no devuelve nada, sigue midiendo algo en vez de pasar con un rango vacío.

## Verificación

| Medición | Antes | Después |
|---|---|---|
Base de `wave/2026-11-30` | `merge-base(HEAD, origin/main)` | **`8960cb2db`** (tip de `origin/develop`) |
Commits en el rango | los del fork con main | **12**, exactos |
`check-closure -Diff` sobre esa base | **134 violaciones** | **CLOSURE OK** |

Y el caso que no debe romperse: un push normal a una rama existente sigue usando `remote_sha` como base (camino `else`, intacto).
