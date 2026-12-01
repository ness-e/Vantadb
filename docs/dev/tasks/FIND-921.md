---
title: "FIND-921: el guard protege el commit y el indice, pero no el worktree de un fichero compartido"
kind: task
status: active
description: "Dos incidentes medidos el 2026-11-30. (a) Una edicion sin commitear de docs/dev/Backlog.md desaparecio del worktree entre dos commits de carriles distintos, con exit 0 y sin mensaje. (b) El helper regenera docs/index.md indexando el WORKTREE, asi que hornea documentos sin trackear: 967 documentos sobre un arbol de 965. (b) queda cerrado; (a) sigue abierto."
---

# FIND-921: el worktree de un fichero compartido no es de nadie

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-921`, Alta)
- **Origen:** cierre de `FIND-829` (2026-11-30)
- **Prioridad:** 🟠 Alta
- **Estado:** ✅ COMPLETED (2026-12-01) - los dos incidentes cerrados: (b) el indice sale del indice en uso, y (a) un commit que toca el Backlog **no pasa sin una expectativa de contenido sobre el**

## Los dos incidentes, medidos

### (a) Una edición sin commitear desaparece con exit 0

Entre el commit `0f820d989` de un carril y el `7f41791a2` de otro, la edición **sin commitear** de la fila `FIND-829` desapareció del worktree. La evidencia:

```
7f41791a2 sobre docs/dev/Backlog.md → 2 borrados, 0 inserciones   (sólo sus dos retiradas)
git show HEAD:docs/dev/Backlog.md    → la fila VIEJA
⇒ al stagear, el worktree ya llevaba el blob previo a la edición
```

Nada falló y nada lo reportó. **Le pasó tres veces el mismo día, la última al orquestador**: escribí la extensión de esta misma fila, el script confirmó, y entre ese momento y el commit el texto ya no estaba (`worktree = 0`, `HEAD = 0`). Se re-aplicó y se commiteó **en el mismo paso**.

Lo único que lo detectó fue una `-ExpectPresent`: la verificación por blob. No el guard, no el hook, no el mensaje de commit.

### (b) El helper hornea documentos que no están en la historia

`gen-index --write` indexa lo que **ve en el worktree**, y el helper lo corre y añade `docs/index.md` al commit. Un task file sin trackear de otro carril queda horneado:

```
docs/index.md en HEAD → FIND-915.md (1), FIND-916.md (1)
git ls-tree HEAD      → FIND-915.md (0), FIND-916.md (0)
gen-index             → 967 documents   (el árbol commiteado: 965)
```

⇒ el required **`Generated indexes are current`** (`docs-gates.yml:439`) queda rojo hasta que esos ficheros entran en la historia. El guard de hunk ajeno existe (`FIND-792`) pero **está acotado a `$BACKLOG_PATH`** (`:625`), así que el índice quedaba fuera de su alcance.

## Lo que se cerró (b)

El generador acepta `VANTA_INDEX_ONLY_TRACKED=1`, que construye el corpus desde **el índice en uso** (`git ls-files --cached`) — la cabeza más los paths que ese commit stagea, que es exactamente lo que CI regenera tras el push. El helper lo enciende mientras regenera y **nombra** los documentos sin trackear que quedan fuera, para que nadie se pregunte por qué no están.

No se eligió *rechazar el commit*: eso habría dejado a cualquier carril bloqueado detrás del task file nuevo de otro — el mismo punto muerto que el `Backlog.md` compartido produjo cinco veces hoy.

**Medición:** con `docs/dev/tasks/FIND-918.md` sin trackear (carril vivo) y `FIND-921.md` en el commit, el índice regenerado **incluye `FIND-921.md`**, **no incluye `FIND-918.md`**, y `gen-index --check` pasa dentro del propio helper. Antes de este cambio, ese mismo escenario produjo 967 documentos sobre un árbol de 965.

## Lo que sigue abierto (a)

**Cerrado el 2026-12-01.** De los dos caminos, se tomó el segundo, por una razón medida: **el único detector que funcionó las tres veces fue una expectativa de contenido**. Así que dejó de ser una disciplina que hay que recordar y pasó a ser un requisito del helper:

> Un commit cuyos `-Paths` incluyen `docs/dev/Backlog.md` **no se crea** si no declara al menos un `-ExpectPresent 'docs/dev/Backlog.md::<fragmento>'`. El mensaje nombra el incidente y el fichero. Escape declarado: `ALLOW_NO_BACKLOG_EXPECTATION=1`, que acepta la ceguera por escrito.

No impide la pérdida — **convierte el silencio en un rojo**. La diferencia es la que hubo entre las tres pérdidas (exit 0, sin mensaje) y el commit de hoy con la expectativa mal escrita: ése **falló y dijo qué fragmento no estaba**.

**El camino estructural (partir el `Backlog.md` por dominio) queda declarado y no hecho**, con su disparador: si dos carriles vuelven a colisionar por ese fichero, o si una expectativa mal copiada llega a bloquear un cierre legítimo más de una vez. Partirlo toca `check-closure`, `check-harness-contract`, `gen-index` y el contrato H-08 a la vez; hacerlo sin ese disparador sería el tipo de refactor que se paga con un rojo de instrumento.
