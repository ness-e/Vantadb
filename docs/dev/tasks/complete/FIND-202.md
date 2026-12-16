---
title: "FIND-202: COMPARISON.md §2 afirma que el bench está FROZEN cuando ya fue regenerado"
kind: task
status: completed
description: "El blockquote de 'Removed' en COMPARISON.md decía FROZEN pre-SIMD y citaba 57 ms @10k de §11; BENCHMARKS.md §2 fue regenerado el 2026-09-30 y §11 no contiene ese número, así que las tres afirmaciones stale se corrigieron contra la fuente o se eliminaron"
---

# FIND-202: COMPARISON.md §2 afirma que el bench está FROZEN cuando ya fue regenerado

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-202`, docs · Baja · Wave 4)
- **Fuente:** `docs/dev/Backlog.md:193` fila `FIND-202` (Origen: review DEF-06)
- **Esfuerzo:** 🟢 30 min
- **Prioridad:** 🟢 Baja
- **Tipo:** Documentation (afirmación stale vs fuente canónica — Regla 11)
- **Creado:** 2026-12-04T00:00
- **last-synced:** 2026-12-04T00:00
- **Estado:** ✅ COMPLETED
- **Medición:** `git show HEAD:docs/user/COMPARISON.md | rg -n 'FROZEN pre-SIMD|57 ms @10k|FND-10\.md'` → 3 hits (L51, L54, L55) · después: `rg -n 'FROZEN|57 ms @10k|FND-10\.md|pending regeneration' docs/user/COMPARISON.md` → **0 hits** (exit 1)
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 1 → `FIND-1000` (tabla §4 del mismo doc cita constantes que el código desmiente; fuera del contrato de esta fila)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | 20 documentos enlazan a `docs/user/COMPARISON.md` (`docs/index.md`, `docs/user/index.md`, `AI_IDES.md`, `FRAMEWORKS.md`, `PRIVACY.md`, `IS_IT_FOR_ME.md`, `concepts/what-is-vantadb.md`, `docs/dev/master-index.md`, `strategy/*`, `tasks/ACT-02.md`, `tasks/closed/ICP-0*`, `tasks/closed/VER-09.md`, `reviews/audit-deep-w7-*`, `plans/archive/*`). Ninguno **repite** la afirmación stale: `rg -n 'FROZEN pre-SIMD\|pending regeneration\|regen pending' docs --glob '*.md'` devuelve sólo `COMPARISON.md:55` (el defecto), `docs/dev/Backlog.md:193` (la fila) y el plan (`:122`). Cero propagación. |
| Callees | `docs/user/operations/BENCHMARKS.md` §2 (fuente canónica de los números SDK), §3 (comando de regeneración), §11 (baseline `canonical_p99`). `docs/dev/tasks/FND-10.md` y `FND-13-F1.md` — **referencia saliente muerta**: no existen en el árbol (`rg --files -g 'FND-1*' docs` → 0) ni en el repo; fueron purgados en `cb22b4636` ("purga 70 task files completados"). |
| Implicaciones | Sin cambio de comportamiento (docs). El efecto es que la página deja de decirle al lector que "regenere antes de citar" un bench que ya está regenerado, y deja de citar `57 ms @10k` como cifra de §11 — una cifra que §11 no contiene. La sección §2.2 (tabla SDK) ya citaba la corrida correcta del 2026-09-30; el único texto que la contradecía era el blockquote. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `docs/user/COMPARISON.md` (239 L, completo)
  - `docs/user/operations/BENCHMARKS.md` — §2 (`:55-124`, completo: Latest Local Run 2026-09-30, tabla, entorno, retired series), §11 (`:440-484`), §Conclusiones `:3136`
  - `docs/dev/plans/2026-12-04-correcciones-lote.md` (`:110-149`, fila y orden de waves)
  - `docs/dev/tasks/FIND-262.md` (plantilla de task file de la misma wave)
- **Referencias hacia dentro:** 20 docs enlazan a `COMPARISON.md` (§Blast Radius). Ninguno copia el texto stale; el enlace es a la página, no a la línea. Romper el texto no rompe ningún enlace.
- **Referencias salientes:** `operations/BENCHMARKS.md` (dos anclas, verificadas por `check-links.mjs`), `FND-10.md` / `FND-13-F1.md` (muertas — se eliminan), `benches/canonical_p99.rs`, `benchmarks/vantadb_local_bench.py`.
- **Búsqueda global del patrón:** `rg -n 'FROZEN pre-SIMD\|57 ms @10k\|pending regeneration' docs` → 1 hit en prosa (`COMPARISON.md:55`) + la fila del Backlog + el plan. No hay segunda copia que arreglar.
- **Veredicto impacto:** **bajo**. Un blockquote, un fichero. El riesgo real es el inverso: dejarlo hacía que la página se contradijera con su propia §2.2.

## Hipótesis (confirmada)

La sección se escribió **antes** de la regeneración y nadie la re-ejecutó.

- `git log --format='%h %cs %s' -S'**Removed (2026-09-29):**' -- docs/user/COMPARISON.md` → el blockquote entra el **2026-09-29** (`bb6b8329a`).
- `git log -S'regenerated single local run'` → el texto de §2.2 (que sí cita la corrida del **2026-09-30**) aparece en `01f49309c` (2026-11-23, "reconcile cross-doc drift").
- `BENCHMARKS.md:59` ("Latest Local Run — 2026-09-30 (regenerated, DEF-06)") y `:3136` ("Regeneración §2 (DEF-06): ✅ ENTREGADO 2026-09-30 … banner FROZEN retirado") confirman que el banner FROZEN ya no existe.

Corolario verificado — las dos afirmaciones numéricas del blockquote tampoco se sostienen:
- "§11 records the `canonical_p99` p50 as **57 ms @10k**": §11 (`:450`) registra `search p50 **0.8036 ms**` (100k GloVe-100d, 2026-10-29) e `insert 176.3 s`. `rg -n '57 ms|@10k' docs/user/operations/BENCHMARKS.md` → 0 hits con ese sentido. Número **sin fuente**.
- "the numbers survive only in `docs/dev/tasks/FND-10.md` and `FND-13-F1.md`": ambos paths no existen. Referencia **muerta**.

Descartada la variante "el defecto está en `:74`": `:74` es la línea de atribución de §2.2 y **ya** citaba la corrida correcta del 2026-09-30; el texto FROZEN vive en `:55`. La fila del plan arrastraba un rango de líneas desactualizado.

## Contrato

```bash
# premisa: las afirmaciones stale existen
rg -n 'Removed|FROZEN|pre-SIMD|regen pending' docs/user/COMPARISON.md
# fuente canónica: §2 regenerada, sin banner FROZEN
rg -n 'Latest Local Run|FROZEN' docs/user/operations/BENCHMARKS.md
# el número 57 ms @10k no existe en §11
rg -n '57 ms|@10k' docs/user/operations/BENCHMARKS.md
# cierre
node scripts/docs/check-links.mjs
node scripts/docs/check-docs.mjs
```

Resultados:
- `check-links.mjs` → **broken markdown links: 0** (3883 enlaces internos chequeados; las dos anclas nuevas de `BENCHMARKS.md` resuelven).
- `check-docs.mjs` → sale 1 por **1 violación preexistente de otro carril** (`docs/dev/tasks/FIND-245.md` description 401 chars; fichero sin trackear y fuera de esta zona). `docs/user/COMPARISON.md` y este task file: 0 violaciones (no aparecen en el reporte).

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | Verificar premisa contra `HEAD` (`rg` de las 4 marcas) | ✅ |
| 2 | Verificar el estado real de `BENCHMARKS.md` §2/§11/§3136 (regen 2026-09-30, banner FROZEN retirado) | ✅ |
| 3 | Verificar los 4 números de §2.2 contra `BENCHMARKS.md:68-71` (13.510/18.153/19.454 · 75 ops/s · 6.00 s · 2.372/3.016/3.329 · 422 qps · 5.593/6.931/12.025 · 179 qps) | ✅ coinciden, no se tocan |
| 4 | Reescribir el blockquote: quitar FROZEN + `57 ms @10k` + los dos paths muertos; apuntar a §2 (2026-09-30) y §2.2 con anclas | ✅ |
| 5 | `check-links.mjs` (0 broken) + `check-docs.mjs` (sin violaciones propias) | ✅ |
| 6 | Review P2-01 (Fast tier, docs) + task file | ✅ |

## Verification

| Check | Resultado |
|-------|-----------|
| `node scripts/docs/check-links.mjs` | ✅ 0 broken markdown links (3883 internos) |
| `node scripts/docs/check-docs.mjs` | ⚠️ exit 1 por **1 violación ajena y preexistente** (`docs/dev/tasks/FIND-245.md` description 401 chars, otro carril sin trackear); este cambio: 0 |
| `rg 'FROZEN\|57 ms @10k\|FND-10' docs/user/COMPARISON.md` | ✅ 0 hits |
| Números de §2.2 vs `BENCHMARKS.md:68-71` | ✅ 4/4 filas idénticas |
| `cargo` | no se corre (fuera de alcance, §6 del contrato de la fila) |

## Review

- **Tier:** Fast (`docs/user/**` no matchea ningún glob adversarial; el glob adversarial llega a `docs/api/**` y este diff no toca `docs/api/`).
- **Reviewer:** `vanta-review`, contexto fresco real — proceso separado (`opencode run`, modelo `deepseek-v4.1-flash-free`), sin historial compartido con el autor (`ses_dbbe1bfcbffeWpw8FPfVWODtka`). No es auto-review ni waiver.
- **Veredicto:** **APPROVE**.
  - Claims del blockquote respaldados: `BENCHMARKS.md:59` (Latest Local Run 2026-09-30 regenerated), `:78-88` (entorno), `:115` (comando).
  - §11 (`BENCHMARKS.md:450`) registra `insert 176.3 s · search p50 0.8036 ms` y **no** contiene `57 ms @10k`.
  - Las 4 filas de §2.2 son idénticas a `BENCHMARKS.md:68-71`; los números retirados en el aviso aparecen en `BENCHMARKS.md` con 0 hits — que es exactamente lo que el aviso afirma, y no se presentan como claim propio.
  - 0 referencias muertas; frontmatter válido (`description` 268 chars); las 3 anclas resuelven (re-derivadas por slug, porque `check-links.mjs:220-225` trata los fragmentos como advisory).
- **Caveat del reviewer (no introducido acá):** `COMPARISON.md:64` etiqueta `0.9560` como "10K vectors" mientras `BENCHMARKS.md:28` dice 50K (y `:46-48` documenta esa misma atribución). → fila de deuda.
- Nada del reviewer requirió cambios; el diff del reviewer fue cero (`git status` sin archivos nuevos).

## Deuda

Dos filas propuestas, **no ingresadas** al Backlog (fuera de esta zona — un solo escritor del Backlog por ventana). Ambas son claims del mismo fichero que su fuente canónica desmiente, pero de otra clase que la regen de §2:

**`FIND-1000` — §4 cita constantes que el código ya no tiene ahí.**
- `:143` — "`top_k` clamped to 1,000 … `const MAX_K: usize = 1_000`" citando `vantadb-python/src/lib.rs:43`. Real: `src/config.rs:96` → `pub const MAX_K: usize = 10_000`; `vantadb-python/src/lib.rs:43` es una línea de `use` (`use vector::{Vector, VectorIter};`), no una definición. La constante se unificó en el core (ERR-022) y la línea citada quedó huérfana.
- `:144` — "No fixed cap in the Rust core": `src/config.rs:102` define `pub const MAX_VEC_DIM: usize = 10_000`.

**`FIND-1001` — §2.1 atribuye Recall@10 al dataset equivocado (levantado por el reviewer).**
- `:64` — "Recall@10 (block 1) | **10K vectors**, 128d, cosine | 0.9560". `BENCHMARKS.md:28` dice "Recall@10 (Block 1) | **50K vectors**, 128d, Cosine | 0.9560", y `:46-48` documenta explícitamente que Block 1 es "GROUND TRUTH RECALL (50K/128D)" y que las filas 10K/50K/100K vienen de Block 2. El valor coincide; la etiqueta de escala no.

No se corrigen acá: cada una exige re-verificar la tabla entera (7 filas en §4, 7 en §2.1) contra su fuente, que es una tarea propia.
