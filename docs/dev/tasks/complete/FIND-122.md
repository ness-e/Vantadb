---
title: "FIND-122: router determinista de retrieval (tabla features → SearchProfileMode, opt-in)"
kind: task
status: completed
description: "Tabla pura features→SearchProfileMode (tokens, frase, dígitos/temporal, CJK, entidad) en el leaf search_profile, aplicada como fallback opt-in en fusion::search_mode solo sin search_profile explícito; con el flag apagado el modo es byte-idéntico (Hybrid)."
---

# FIND-122: Router determinista de retrieval (tabla features → SearchProfileMode, opt-in)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md` (Task 13, wave 5)
- **Fuente:** plan file task 13 / Backlog fila `FIND-122` (re-verificada en `docs/dev/tasks/complete/PARCIALES-verificacion-A.md:27`)
- **Esfuerzo:** 🟡 3-4d (appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 15
- **Medición:** `rg -n 'SearchProfileMode|RRF_K|CANDIDATE_MULTIPLIER' src/search_profile.rs` → las constantes; `rg -n 'classify\(' src --glob '!*tests*'` → 0 callers de producción
- **Creado:** 2026-12-19T03:56
- **last-synced:** 2026-12-19T03:56
- **Estado (task status):** ✅ COMPLETED (2026-12-19) — contrato, verify y review P2-01 ✅ approve (con caveat de independencia por fallback de modelo). El commit local se reporta en el RESULTADO.
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/search/mod.rs:222` (`search_impl`), `src/sdk/search/explain.rs:17`, `src/sdk/search/debug_ops.rs:223` — los 3 consumidores de `fusion::search_mode` |
| Callees | `crate::search_profile::{SearchProfileMode, SearchProfileConfig}` (leaf std+serde), `MemorySearchRequest` (`sdk/serialization/vector_types.rs:102`) |
| Implicaciones | Sin cambio de API pública (`pub(crate)`); default `Hybrid` intacto con el flag apagado (test byte-idéntico); sin cambio de serialización, formato on-disk ni migración; el path IQL (`planner.rs`) no se toca; el digest de recall `09029e78e3467e6d` no puede moverse porque el camino default no cambia |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/search_profile.rs` (92 L), `src/sdk/search/fusion.rs` (885 L), `src/planner.rs` (1188 L), `src/sdk/search/mod.rs:170-309`, `src/sdk/search/explain.rs:8-37`, `src/sdk/search/debug_ops.rs:205-244`, `src/sdk/serialization/vector_types.rs:95-184`, `src/sdk/search/tests.rs:1330-1449`, `vantadb-mcp/tests/mcp_tests.rs:1455-1514`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `fusion.rs` importa `crate::search_profile::{SearchProfileMode, CANDIDATE_MULTIPLIER, MAX_CANDIDATE_BUDGET, MIN_CANDIDATE_BUDGET, RRF_K}`; `planner.rs` importa `crate::search_profile::SearchProfileMode`; `search_profile.rs` solo `serde` (leaf C2M3: zero intra-crate deps).
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'search_mode' src` → 4 sitios (definición + 3 callers); `rg 'SearchProfileMode' src` → `fusion.rs`, `sdk/types/search.rs` (re-export BND-04), `parser/grammar.rs`, `planner.rs`; `rg 'search_profile::' src` → `api/scores.rs`, `planner.rs`, `query.rs`, `parser/grammar.rs`.
- **Veredicto impacto:** bajo. Todo lo nuevo es `pub(crate)` dentro del leaf `search_profile.rs` + cableado en `search_mode` (el único choke point de los 3 consumidores). `planner.rs` no requiere cambios: su `classify` es la semilla conceptual, no el punto de inserción del contrato.

## Contrato

"`cargo nextest run --profile audit -p vantadb -E 'test(search)'` pasa, `cargo fmt --check` y `cargo clippy -p vantadb --all-targets -- -D warnings` limpios, y existe una tabla pura `features → SearchProfileMode` testeada por feature en `search_profile.rs`, aplicada en `fusion::search_mode` SOLO cuando el caller no pasa `search_profile` y `VANTADB_SEARCH_ROUTER` está activo; con el flag apagado el modo es byte-idéntico al de hoy (`Hybrid`)."

## Spec (SDD — feature-add)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Superficie del clasificador | A: `pub(crate)` en `search_profile.rs` (sin API pública nueva, sin doc de API) / B: `pub` (contrato semver, exige `docs/api/` y Gate D) | A | ✅ decidido-por-evidencia: el plan pide tabla pura y opt-in; no hay consumidor externo (ref: `src/search_mode` es el único uso, `fusion.rs:58`) |
| 2 | Flag de activación | A: env `VANTADB_SEARCH_ROUTER` (sin tocar el schema público del request) / B: campo nuevo en `SearchProfileConfig` (choca con "solo cuando el caller NO pasa profile") / C: `Config` global (fusion no recibe `Config`) | A | ✅ decidido-por-evidencia: el fallback solo aplica sin profile, así que el flag no puede vivir ahí (ref: contrato del plan Task 13, `pipeline-full` §Cierre) + core-engine R-5 (prefijo `VANTADB_*`) |
| 3 | Punto de aplicación | A: `fusion::search_mode` (cubre search/explain/debug de una vez) / B: solo `search_impl` (explain/debug mostrarían un modo distinto al ejecutado) | A | ✅ decidido-por-evidencia: los 3 consumidores deben ver el mismo modo (ref: `mod.rs:222`, `explain.rs:17`, `debug_ops.rs:223`) |
| 4 | Features y dirección de la tabla | tokens, frase entre comillas, dígitos/palabra temporal, CJK, entidad (proxy proper-noun), `has_vector` | frase/dígitos/entidad → `Keyword`; CJK con vector → `Vector`; ≤2 tokens → `Keyword`; resto `Hybrid` | ✅ decidido-por-evidencia: adyacencia exacta solo es garantía léxica (`query-dsl.md` R-1); el tokenizer no segmenta CJK; números/entidades son tokens exactos; el default se preserva |
| 5 | "Entidad conocida" | A: proxy puro (proper noun/acrónimo) documentado con techo `ponytail:` / B: diccionario inyectado (no hay store de entidades en `search_mode`) | A | ✅ decidido-por-evidencia: `search_mode` no tiene acceso a entidades conocidas; `QueryFeatures` es dato plano, un caller con diccionario puede construirlo directo |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Con `VANTADB_SEARCH_ROUTER` apagado (default) o con `search_profile: Some(_)`, `search_mode` devuelve exactamente lo que devolvía antes: `request.search_profile.map(|p| p.mode).unwrap_or_default()`.
  - `SearchProfileMode::default() == Hybrid` (serde `#[default]` intacto).
  - `search_profile.rs` sigue siendo leaf: solo `std` + `serde` (nada de `crate::sdk` ni `crate::query`).
  - Sin API pública nueva: todo `pub(crate)`.
  - Sin cambios en `planner.rs` (el path IQL con `PROFILE` explícito no se toca).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb -E 'test(search)'` · `cargo nextest run --profile audit -p vantadb -E 'test(search_profile)'` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check` → todos verdes.
- **Deuda pendiente:** ninguna. Techo declarado (no deuda nueva): el proxy de entidad es una heurística (documentada con `ponytail:`); el router no se aplica al path IQL (`planner.rs`) porque el contrato es el fallback de `search_mode`.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-122: Router determinista de retrieval` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea de la wave 5 del plan |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda.

> El router es aditivo, opt-in y sin cambio de comportamiento default. El techo del proxy de entidad queda declarado en el código (`ponytail:`), no como deuda de backlog.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file ✅ + `search_profile`/`fusion` tests ✅ + fmt/clippy ✅ |
| **Commit** | Commit atómico, conventional (`feat:`), índice aislado + verificación por contenido (`git-commit-isolated.ps1`) |
| **Release** | N/A — cambio interno opt-in, sin superficie pública nueva; el verify full del workspace corre en el cierre del plan |

## Herramientas necesarias
- Terminal Rust (`cargo nextest` / `clippy` / `fmt`) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_check_index_coverage`
- `vanta-review` (subagente distinto) para el gate P2-01

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ponytail`, `source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` (SDP v3: `pinned: []`, base fija + lifecycle BUILD; `api-and-interface-design` y `documentation-and-adrs` mapeadas por keyword quedaron fuera del corte de 8).

## Investigation Notes

- `search_mode` es el ÚNICO choke point del modo: `search_impl` (`mod.rs:222`), `explain_memory_search` (`explain.rs:17`) y `debug_memory_search_plan_for_tests` (`debug_ops.rs:223`) lo llaman y después aplican el `match mode` (Keyword → null vector+sparse; Vector → null text). Router ahí = comportamiento consistente en los tres.
- `planner::classify` (`planner.rs:147`) clasifica OTRO eje (canales disponibles → `SearchRoute`), no el modo de fusión; no se cablea (no tiene caller de producción, premisa medida del plan).
- Tests existentes que fijan modos explícitos: `src/sdk/search/tests.rs:1363,1405`, `vantadb-mcp/tests/mcp_tests.rs:1487-1494` — deben seguir pasando: el perfil explícito gana siempre.
- Baseline de recall `09029e78e3467e6d` (`evals/find906_equivalence_probe.py`): no se re-corre porque el camino default no cambia (el router está apagado por default y hay test byte-idéntico); es el invariante que el reviewer debe cuidar si se activara.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 6 |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

No aplica: no es un bug (feature-add).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — sí aplica en forma: el texto de query es input del usuario (no confiable). El clasificador solo itera `char`s (sin índices de byte, sin slicing, sin `unwrap`, sin `unsafe`), así que es panic-free por construcción. Sin auth, sin datos persistidos, sin FFI, sin dependencias nuevas.
- [x] **PERFORMANCE** — sí aplica: `search_mode` corre una vez por request de búsqueda (no por fila). El clasificador es O(len(query)) sobre la query ya en memoria, sin allocaciones (el chequeo temporal usa `eq_ignore_ascii_case`, no lowercase). El env se lee solo cuando el caller no pasa perfil y fuera de builds de test. No cambia el hot loop de scoring/fusión. Sin bench: no hay claim numérico y el camino default corre la MISMA expresión de hoy (short-circuit del flag).

## Steps

### Step 1: RED — tabla de routing testeada (search_profile.rs)
- **Archivos:** `src/search_profile.rs`
- **Acción:** escribir los tests de la tabla (por feature + orden de reglas + default) ANTES de la implementación.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(search_profile)'` → falla (símbolos inexistentes = RED).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — QueryFeatures + route_search_mode
- **Archivos:** `src/search_profile.rs`
- **Acción:** `QueryFeatures` (tokens, quoted_phrase, numeric, cjk, entity, has_vector) + `from_query` + `route_search_mode` con la tabla ordenada; `is_cjk`, `contains_temporal_word`, `has_entity_like_token` privadas. La regla CJK es terminal (una regla corta falló el RED: CJK sin vector caía en `Keyword` por la regla de query corta; corregida a `Vector` con vector / `Hybrid` sin él).
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(search_profile)'` → 23/23 ✅.
- **Estado:** ✅ COMPLETED

### Step 3: RED/GREEN — fallback opt-in en fusion::search_mode
- **Archivos:** `src/sdk/search/fusion.rs`
- **Acción:** `search_mode` delega en `search_mode_with_router(request, router_enabled())`; flag `VANTADB_SEARCH_ROUTER` parseado por `parse_router_flag` (puro, `Option<bool>`: valores on/off documentados, desconocido → WARN + off). Tests: default byte-idéntico, perfil explícito nunca se pisa, router solo sin perfil, parseo del flag.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(fusion)'` → 43/43 ✅.
- **Estado:** ✅ COMPLETED

### Step 4: Verify del contrato
- **Archivos:** zona completa
- **Acción:** `cargo nextest run --profile audit -p vantadb -E 'test(search)'` + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check`.
- **Verify:** `test(search)` 325/325 ✅ · clippy sin warnings ✅ · fmt ✅.
- **Estado:** ✅ COMPLETED

### Step 5: Review P2-01 (agente distinto, tier adversarial)
- **Archivos:** task file §Review
- **Acción:** `vanta-review` sobre el diff (src/sdk/** = adversarial); veredicto ✅ approve con 10 findings non-blocking, 5 arreglados en ronda post-review (ver §Review). El pin del reviewer falló por límite del modelo; se relanzó UNA vez con el modelo de la sesión (fallback declarado → veredicto "no independiente por modelo").
- **Verify:** veredicto ✅ registrado en §Review.
- **Estado:** ✅ COMPLETED

### Step 6: Commit local
- **Archivos:** `src/search_profile.rs`, `src/sdk/search/fusion.rs`, `docs/dev/tasks/FIND-122.md`
- **Acción:** `git-commit-isolated.ps1 -Message "feat: FIND-122 - router opt-in de perfiles de busqueda" -Paths ... -ExpectPresent ...` (nunca push).
- **Verify:** commit con el contenido releído del HEAD.
- **Estado:** ⏳ IN PROGRESS — el hash no puede vivir en el commit que lo crea: se reporta en el RESULTADO.

## Dependencias
- Task N-1: ninguna (wave 5, zona exclusiva propia)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente en sesión propia, contexto distinto; tier adversarial por `src/sdk/**`).
- **Premisa (H-07):** **confirmada** por el revisor, que re-ejecutó la Medición: `rg -n 'SearchProfileMode|RRF_K|CANDIDATE_MULTIPLIER' src/search_profile.rs` → `20:pub const RRF_K`, `23:pub const CANDIDATE_MULTIPLIER`, `35:pub enum SearchProfileMode` (+ usos nuevos); `rg -n 'classify\(' src --glob '!*tests*'` → matchea `planner.rs:147` (definición sin caller de producción) y homónimos ajenos con callers reales (`migration.rs:155`, `utils/duplicate_prevention.rs:375`, `sdk/api/memory.rs:1594`) → el "0" del plan aplica a `planner::classify`, no literalmente al comando. Matiz, no refutación.
- **Enfoque:** aprobado — tabla pura `features → SearchProfileMode` en el leaf (solo std), aplicada solo como fallback sin `search_profile` y con el flag opt-in; default `Hybrid` intacto con el flag apagado; perfil explícito nunca reescrito; sin API pública nueva (`public_api` 8/8).
- **Cómo se probó:** re-ejecutado por el revisor (no auto-reporte): `test(search_profile)` 23/23 · `test(fusion)` 43/43 · `test(search)` 325/325 · clippy exit 0 · fmt exit 0 · `public_api` 8/8. Sonda hostil con `VANTADB_SEARCH_ROUTER=1`: 4 tests existentes fallaban → corregido en ronda post-review (disposición abajo) → re-medido 328/328.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · premisa re-medida · done contra acceptance criteria · fallos no ignorados (los 4 de la sonda hostil se arreglaron) · sin supuestos presentados como evidencia · sin reintentos en bucle · pasos conectados al objetivo · chequeo de errores intacto (no hay path de dinero/seguridad) · paradas explícitas · cobertura SDP (8 skills, `pinned: []`).
- **Findings (10, todos non-blocking) y disposición:**
  1. El env del flag no está en `PROVIDER_ENV_KEYS`/`EnvScope` (`src/test_env.rs` está fuera de zona) → **FIXED en zona:** `router_enabled` no lee el env en builds de test (`cfg!(test)`); sonda hostil `VANTADB_SEARCH_ROUTER=1` + `test(search)` → 328/328.
  2. La regla de query corta descarta el brazo denso → **DECISIÓN del Spec (fila 4)**, documentada; el gate de recall real es stop condition del experimento opt-in.
  3. La regla CJK terminal anula el brazo de texto en queries mixtas → **DECISIÓN del Spec (fila 4)**, documentada.
  4. Falsos positivos del proxy de entidad (title case, alemán, caps) → **TECHO declarado** (`ponytail:` en el código).
  5. Comilla tipográfica de cierre `”` no detectada → **FIXED** (+test).
  6. `numeric` incluye temporales y `MAÑANA` no matchea → **DOC:** campo documentado como bucket exact-token; case folding ASCII documentado.
  7. Rangos CJK faltantes (puntuación, fullwidth, jamo, katakana extendido) → **FIXED** (+test fullwidth/puntuación).
  8. `router_enabled` corría con perfil explícito y un env no-Unicode se ignoraba sin warn → **FIXED:** fast path sin leer el env + `var_os`/`to_str` con `warn!`.
  9. Gaps de cobertura → **PARCIAL:** `search_mode` público asserteado contra la expresión legacy y CJK por el seam; `router_enabled` sin test (mutar el env es el hazard del finding 1).
  10. Drift del task file (`router_flag`, allocación del lowercase) → **FIXED.**
- **Veredicto:** ✅ **approve** (ronda 1). **Caveat de independencia:** el pin del reviewer falló por límite de uso del modelo y se relanzó UNA vez con el modelo de esta sesión (fallback declarado, AGENTS.md §Fallback) → veredicto **no independiente por modelo**: exige segunda revisión con modelo distinto o revisión humana antes del cierre final (queda al orquestador).

## Notas
- `planner.rs` queda sin cambios: el contrato vive en `search_mode`; `classify` es semilla conceptual (otro eje: canales disponibles).
- El plan file NO se edita desde este carril (lo está escribiendo el orquestador; regla FIND-813 / índice compartido FIND-753): la fila FIND-122 del plan queda para el cierre del orquestador.
- Techo del proxy de entidad: proper-noun/acrónimo, no un diccionario; upgrade path: construir `QueryFeatures` con señales propias.
- **OCR delegation (advisory):** el spec agrupa `src/search_profile.rs` bajo las reglas Rust del sistema y `src/sdk/search/fusion.rs` bajo `src/{sdk/**,api/**}` + reglas API-contract del proyecto. Revisado contra esas checklists: sin Critical/High/Medium. Sin `unwrap`/`expect`/`unsafe` nuevos, sin locks, sin superficie pública, sin allocaciones en hot loop (env read = 1 vez por request, solo con el flag seteado).
- **Docs coverage:** `validate-docs-coverage.ps1` falla por otros carriles (`src/config.rs` de FIND-301, `src/error.rs` pre-existente, drift del espejo de skills); `src/sdk/**` sale ok y no hay API pública nueva que documentar.
