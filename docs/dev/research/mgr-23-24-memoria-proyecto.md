---
title: "MGR-23/24 — Memoria de proyecto e ingeniería (spec + cierre)"
kind: research
description:
  "Spec de MGR-23 (detección de cambios significativos + ADRs MADR con aprobación humana + memoria
  de convenciones) y MGR-24 (linker issue↔commit↔test + post-mortems), con la taxonomía de lo
  memorable declarada y la industria validada (ICSA-2024, DRAFT-2025, LinkAnchor, KGCompass)"
---

# MGR-23/24 — Memoria de proyecto/ingeniería: taxonomía de lo memorable, ADRs/convenciones y linker decisión→código→test

- **Fecha:** 2026-10-05 · **Tipo:** research/spec (MEMG-09, Task 53; cero implementación en este run
  — specs + diseño verificable)
- **Contrato (plan Task 53 L1529):** "taxonomía de lo memorable declarada (mapa, convenciones, ADRs,
  historia, dependencias, deuda, patrones de fallo); grafo decisión→código→test (linker
  issue↔commit↔test) como diseño verificable"
- **Origen:** `../Backlog.md` filas MGR-23 (PI-2) y MGR-24 (PI-3); Notion track PI (no accesible a
  workers — el resumen del Backlog manda)
- **Estado:** spec ✅ por este doc · **Implementaciones:** fuera de este run (los MGR-23/24 son
  "investigación + spec" por contrato) · **Consume:** MGR-01, MGR-07 (skills), MGR-22 (repo-map —
  doc hermano `mgr-22-repo-map.md`), MGR-05 (entidades, dep declarada de MGR-24)

## §0. Resumen ejecutivo

La memoria de proyecto/ingeniería de VantaDB tiene hoy piezas reales pero **desconectadas**: los
ADRs viven como archivos MADR escritos a mano
([`../architecture/adr/`](../architecture/adr/README.md), 56 ADRs), las convenciones viven en
`AGENTS.md`/`rules` (docs vivos sin detector de deriva), los links issue↔commit viven como texto en
mensajes de commit (sin recuperación ni consulta) y los patrones de fallo viven en tests (`tests/`,
`vanta-memory/tests/`) y reviews, sin loop de post-mortem.

Este doc entrega lo que el contrato pide para el "track PI restante":

1. La **taxonomía de lo memorable declarada** (§1) — las 7 categorías y su
   superficie/mecanismo/estado.
2. La **spec de MGR-23** (§2): detección de cambios arquitectónicamente significativos (git diff →
   juez LLM), generación de ADRs en formato MADR con **aprobación humana** (patrón dream
   approve/reject), ventana de contexto 3–5 ADRs y supersession; memoria de convenciones versionada
   con detector de deriva.
3. La **spec de MGR-24** (§3): **linker issue↔commit↔test** con reglas de resolución ordenadas,
   modelo de grafo (edges `fixes`/`tested_by`), recuperación de links faltantes como asistencia (no
   auto-archivo) y loop de post-mortems — como **diseño verificable** (plan de validación con split
   temporal en §3.4).

## §1. Taxonomía de lo memorable (declarada)

| #   | Categoría             | Qué es memorable                                            | Superficie actual                                                                            | Mecanismo objetivo                                          | Estado                                       |
| --- | --------------------- | ----------------------------------------------------------- | -------------------------------------------------------------------------------------------- | ----------------------------------------------------------- | -------------------------------------------- |
| 1   | **Mapa**              | estructura del repo, stack, comandos, owners                | inexistente como artefacto                                                                   | `repo-map` (MGR-22): grafo file-per-node + scene `repo-map` | slice v0 ✅ (`code_index`); scene → FIND-299 |
| 2   | **Convenciones**      | estilo, lints, AGENTS.md, runbooks                          | `AGENTS.md`, `.opencode/rules/`, frontmatter de docs                                         | store versionado + detector de deriva (§2.4)                | spec ✅ · impl pendiente                     |
| 3   | **ADRs**              | decisiones arquitectónicas con alternativas y consecuencias | `docs/dev/architecture/adr/` (MADR, escritura humana)                                        | `adr_propose`/`adr_approve` + supersession (§2.1–2.3)       | spec ✅ · impl pendiente                     |
| 4   | **Historia**          | commits, issues, PRs, sesiones                              | git log + threads/scenes/dream (memoria)                                                     | linker issue↔commit↔test en el grafo (§3)                   | spec ✅ · impl pendiente                     |
| 5   | **Dependencias**      | grafo de módulos/crates/imports                             | `Cargo.toml`/`package.json` + edges `defines` (v0)                                           | edges `imports`/`calls` (MGR-22 v1) + manifests ingestados  | parcial · v1 pendiente                       |
| 6   | **Deuda**             | hallazgos, shortcuts, deuda diferida                        | `../Backlog.md` (FIND-*), comentarios `ponytail:`, skills `ponytail-debt`                    | deuda consultable por grafo (FIND→archivo→símbolo)          | parcial (texto) · wiring v2                  |
| 7   | **Patrones de fallo** | bugs, incidentes, regresiones, sus fixes+tests              | tests de caos (`tests/chaos_integrity.rs`, `vanta-memory/tests/scheduler_crash.rs`), reviews | post-mortem loop + edges `fixes`/`tested_by` (§3.3)         | spec ✅ · impl pendiente                     |

**Principio de arquitectura (transversal):** un hecho, un artefacto fuente. El grafo/memoria
**proyecta** (no duplica) lo que ya vive en git/docs; la fuente de verdad sigue siendo el
archivo/commit (patrón PROJECTMEM: log append-only + proyección regenerable).

## §2. MGR-23 — ADRs automáticas + memoria de convenciones

### 2.1 Detección de cambios significativos

- **Señales de candidatura (git diff → score):** cambios en `docs/api/**`, `src/sdk/**` (frontera
  pública), features Cargo con impacto de build, nuevas deps, cambios de schema/storage,
  migraciones, cambios en `AGENTS.md`/rules. La lista es configurable y **auditable** (cada ADR
  propuesto cita las señales que lo dispararon).
- **Juez LLM:** clasificador sobre el diff + contexto. Evidencia de industria: ICSA-2024 muestra
  GPT-4 0-shot **relevante pero sub-humano** para decidir "¿este cambio amerita ADR?"; few-shot/RAG
  (DRAFT-2025) mejora la generación. Conclusión: el juez **propone**, nunca archiva.
- **Trigger:** post-commit hook (batch nocturno como fallback); idempotente por
  `(commit_range, señal)`.

### 2.2 Generación y ventana de contexto

- **Ventana 3–5 ADRs previos** (localidad temporal + conceptual) para el prompt de generación —
  "Context Matters" (2026) midió Last_K 3–5 ≈ All_N para esta tarea; presupuesto acotado (spec
  MGR-22 §3.5).
- **Formato MADR** (el del repo: Contexto → Opciones consideradas (≥2) → Decisión + consecuencias
  positivas/negativas) — un ADR sin alternativas no es ADR (regla del repo).
- **Evidencia adjunta:** el draft cita archivos/símbolos del grafo MGR-22 (`code_index`) y los
  commits que lo dispararon.

### 2.3 Aprobación humana, archivo y supersession

- **Patrón `dream`:** `adr_propose` es read-only (preview, como `dream_promote` hoy:
  `vantadb-mcp/src/dreams.rs` `{preview_count, mutated:false}`) y `adr_approve` es el único path que
  muta — escribe el archivo en `docs/dev/architecture/adr/`, lo registra en el grafo y dispara
  `gen-index`. Nunca auto-archivo (mismo invariante que dream/approve).
- **Supersession:** un ADR nuevo nombra al reemplazado (`supersedes:`/`superseded_by:` frontmatter +
  edge `superseded_by`), inmutable una vez aceptado (regla MADR del repo).
- **API propuesta:** `adr_propose {diff_range, signals?}` → `{draft_id, madr_markdown, evidence[]}`
  · `adr_approve {draft_id, number?}` → `{path, adr_node_id}`. Perfil `full` (writer).

### 2.4 Memoria de convenciones + detector de deriva

- **Store versionado:** convenciones como records (namespace `conventions`; escrita por
  humano/agente aprobador) con `metadata.source={file}` y versión — reutiliza el mecanismo de
  memoria, sin store nuevo.
- **Detector de deriva:** diff programático entre convención declarada y artefacto (p. ej. regla de
  estilo ↔ lint/fmt config; "no unwrap en prod" ↔ grep; comando documentado ↔ Justfile) → reporte
  (read-only) con severidad. Las convenciones no se auto-modifican.
- **Consumo:** inyección en context (patrón OpenHands `repo.md`, ver doc MGR-22 §2).

## §3. MGR-24 — Trazabilidad bug→fix + minería de patrones

### 3.1 Linker issue↔commit↔test (reglas de resolución, ordenadas)

| Prioridad | Regla                                                                                         | Fuente                                                                                               | Confianza                                          |
| --------- | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| 1         | Trailers/body de commit: `Closes #N`, `Fixes #N`, `Refs #N`                                   | git log (offline)                                                                                    | alta (explícito)                                   |
| 2         | Convención de tests: archivo/nombre de test referencia el símbolo/módulo + edges tipo `TESTS` | repo + grafo MGR-22                                                                                  | media (heurística → validable)                     |
| 3         | PR body / metadata (GitHub API, opcional v2)                                                  | red (opt-in)                                                                                         | alta pero requiere red/credenciales                |
| 4         | **Recuperación de links faltantes** (candidatos ranked, asistida)                             | grafo commits+tests (patrón LinkAnchor: agente + búsqueda en grafo de commits; KGCompass: multi-hop) | **baja por diseño → requiere confirmación humana** |

- **Nunca auto-vincula** los casos 2/4: propone candidatos (Hit@1) que un humano/agente aprueba
  (mismo patrón propose/approve que MGR-23).
- **Split temporal obligatorio** para cualquier evaluación/minería aprendida (LinkFormer):
  train/eval por tiempo, nunca por random.

### 3.2 Modelo de grafo (decisión→código→test)

Records + edges en un namespace `history` (mecanismo MGR-22, sin core nuevo):

- Nodos: `issue:{n}`, `commit:{sha}`, `test:{path::test_name}`, `postmortem:{id}`.
- Edges: `fixes` (commit→issue), `tested_by` (código→test), `guards` (test→issue/bug),
  `superseded_by` (ADR), `postmortem_of` (postmortem→issue/commit).
- Anclaje a código: reutiliza los nodos de `code_index` (file/symbol) para unir decisión↔código (p.
  ej. `commit` → archivo tocado → símbolo MGR-22).

### 3.3 Loop de post-mortems

- Incidente/bug con fix → registro estructurado (qué se rompió, causa raíz, fix, test guard, tiempo
  a detección/MTTR) → record en `history` + edges `fixes`/`guards`.
- Retrieval: similitud + grafo (bug nuevo → fixes análogos y tests guard existentes) — el caso
  "soluciones de referencia" del Backlog.
- Alimenta "patrones de fallo" (§1 #7) y prioriza tests de caos dirigidos.

### 3.4 Plan de verificación (diseño verificable)

1. **Muestra etiquetada:** ≥50 links reales del historial del repo (tráilers parseados como ground
   truth parcial + revisión manual de una sub-muestra).
2. **Métricas:** precision/recall y Hit@1 por regla (1–4) y combinadas; baseline = solo regla 1.
3. **Criterio de aceptación:** reglas 1–2 con precision ≥0.95 (bajo costo de falso positivo: solo
   consulta); recuperación (4) reportada como asistencia (Hit@1@k), sin gate de precision.
4. **Reproducibilidad:** el harness de evaluación corre offline sobre el repo (sin red) para reglas
   1–2; cualquier componente con red o aprendido declara split temporal.

## §4. Interacciones y dependencias

- **MGR-22 → MGR-23/24:** el grafo file-per-node (`code_index`) es el anclaje "código" de ambos
  (evidencia de ADRs; símbolos tocados por commits).
- **MGR-07 (skills):** el store de convenciones reutiliza la forma `SkillRecord` (MCP `skill_*`)
  como precedente, sin acoplarse.
- **MGR-05 (entidades):** dep declarada de MGR-24 en Backlog; el linker no la requiere para v1
  (issues/commits/tests son nodos propios), la aprovecha cuando exista.
- **FIND-120:** la escena repo-map/onboarding consume MGR-22; los post-mortems consumen
  FIND-296/297-style rows como insumo (deuda/flujo ya registrado).

## §5. Cobertura del DoD y próximos pasos

| MGR    | DoD (Backlog)                                                                            | Este doc                                            |
| ------ | ---------------------------------------------------------------------------------------- | --------------------------------------------------- |
| MGR-23 | spec (`adr_propose`/`adr_approve`, convenciones versionadas) + research-doc + Cierre MGR | spec ✅ (§2) + research ✅ — Cierre MGR registrable |
| MGR-24 | spec (linker + grafo + post-mortem loop) + research-doc + Cierre MGR                     | spec ✅ (§3) + research ✅ — Cierre MGR registrable |

**Próximos pasos (implementación, orden sugerido):** (1) MGR-23 detección + `adr_propose`
(read-only) sobre el grafo MGR-22; (2) MGR-24 linker reglas 1–2 offline + métricas §3.4; (3)
post-mortem loop; (4) convenciones + deriva. Cada bloque, un task con tests (TDD) como cualquier
feature.

## §6. Límites declarados

- Sin cambio de core en este run; todo el diseño reutiliza mecanismos existentes (memoria + grafo +
  approve/reject).
- La calidad del juez LLM (MGR-23) se asume sub-humana 0-shot (ICSA-2024): el diseño lo compensa con
  aprobación humana obligatoria.
- `cADR` y `repo-rag` **NO verificados** (sin fuente canónica localizada 2026-10-05) — no se citan
  como base; candidato cercano ADR-context: arXiv 2604.03826 (no equivalente a cADR).

## §7. Fuentes

**Industria (verificadas 2026-10-05):**

1. ICSA-2024 — "Can LLMs Generate Architectural Design Decisions?" —
   https://doi.org/10.1109/icsa59870.2024.00016
2. DRAFT-2025 (ADR generation, RAG/few-shot) — https://arxiv.org/abs/2504.08207
3. Context Matters — context strategies for ADR generation (Last_K 3–5 ≈ All_N) —
   https://arxiv.org/abs/2604.03826
4. LinkAnchor (FSE 2026, commit-graph agent) — https://arxiv.org/abs/2508.12232 ·
   https://github.com/ISE-Research/LinkAnchor
5. LinkFormer — https://doi.org/10.5281/zenodo.6524460
6. KGCompass (KG multi-hop repair) — https://github.com/GLEAM-Lab/KGCompass · (candidato paper
   https://arxiv.org/abs/2503.21710, confianza media)
7. EALink (ASE 2023) — https://arxiv.org/abs/2308.10759

**Internas:** `../architecture/adr/README.md` (MADR del repo), `vanta-memory/src/core/dream/`
(patrón approve/reject), `vantadb-mcp/src/dreams.rs` (preview read-only), `../Backlog.md`
(MGR-23/24, FIND rows), `../tasks/MEMG-09.md`, `mgr-22-repo-map.md` (doc hermano).

## §8. Cierre MGR-24 (2026-12-12) — re-medición contra HEAD

> Este archivo estuvo fuera del árbol (movido a Notion en `7114ec20f`); se restaura desde
> `542b352a0` con el mismo criterio con el que se restauró `mgr-22-repo-map.md`. La fila MGR-23
> (PI-2) sigue abierta por separado; este cierre es solo de MGR-24 (PI-3).

### 8.1 Qué del diseño §3 ya existe en HEAD

| Pieza del diseño                                            | Estado hoy                                 | Evidencia                           |
| ----------------------------------------------------------- | ------------------------------------------ | ----------------------------------- |
| Grafo de código con `tested_by`                             | ✅ (dirección inversa a §3.2: test→código) | FIND-1077 (`vantadb-code`)          |
| `bugfix_record`/`bugfix_query` (loop de post-mortems, §3.3) | ✅ tools sobre `SkillStore`                | `vantadb-mcp/src/skills.rs:203,230` |
| Nodos `issue/commit/test/postmortem` en namespace `history` | ❌ no implementado                         | sin referencias en `src/`           |
| Linker reglas 1–2 (offline)                                 | ❌ no implementado                         | sin linker en el árbol              |
| Recuperación asistida (regla 4)                             | ❌ no implementado                         | ídem                                |

### 8.2 Evaluación de las opciones de literatura (§7) para este repo

| Opción                                                 | Qué aporta                                                                                  | Ajuste a este repo                                                                                                                               | Veredicto                                                    |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------ |
| LinkFormer (Transformer)                               | Ranking aprendido issue↔commit                                                              | Exige dataset etiquetado + pipeline de entrenamiento que el repo no tiene; su exigencia reusable es el **split temporal** de evaluación          | Descartar por ahora; medir primero el baseline determinista  |
| LinkAnchor (agente LLM + búsqueda en grafo de commits) | Recuperación de links faltantes con Hit@1 muy superior a baselines (fila MGR-24: +41-714 %) | Encaja con el patrón propose/approve ya usado en el repo (ADR-gate, dream approve/reject); necesita LLM en runtime → lado host, nunca en el core | Candidata para la regla 4 (v2, asistida, nunca auto-vincula) |
| KGCompass (reparación multi-hop sobre KG)              | Localiza sin hint explícito vía grafo (fila: 58.3 % repair, 89.7 % localizados)             | El grafo de código ya existe (MGR-22 + FIND-1098); es la continuación natural de la regla 4 si el baseline determinista no alcanza               | Segunda opción para la regla 4                               |
| EALink/BTLink (features clásicas)                      | Linking por similitud de texto/estructura                                                   | Las reglas 1–2 de §3.1 ya son su espíritu determinista                                                                                           | Cubierto por el diseño; sin pieza nueva                      |

### 8.3 Orden de implementación recomendado (sustituye al de §5)

1. **Records `history` desde `git log` (offline):** commits parseados por trailers de task-id
   (`FIND-####:` en el asunto — la convención real de este repo, no `Closes #N`).
2. **Linker reglas 1–2 + harness §3.4:** ≥50 links etiquetados del historial, split temporal
   obligatorio, precision ≥ 0.95 como puerta. Sin red ni modelo.
3. **Loop de post-mortems:** `bugfix_record` ya guarda el patrón; falta el record estructurado §3.3
   enlazado a `issue`/`commit`/`test` cuando (1)–(2) existan.
4. **Regla 4 (asistida):** solo si (2) mide recall insuficiente; LinkAnchor primero (patrón
   propose/approve existente), KGCompass como alternativa sobre el mismo grafo.

### 8.4 Cierre

MGR-24 (PI-3) queda **cerrada como investigación + spec**: la spec (§3) está en el árbol, la
evaluación de opciones (§8.2) fija el orden (8.3), y la implementación sigue el patrón del repo
(spec → plan propio). Nada de §3 se implementa en este cierre.

## §9. Cierre del Track PI (MEMG-09, 2026-12-22) — estado medido, gaps y preguntas al owner

> Alcance: este cierre es del **track** (taxonomía §1 y estado medido). **No reabre §8** (cierre de
> MGR-24) y **no cierra MGR-23**: PI-2 corre en su propia tarea
> (`docs/dev/plans/2026-12-21-batch-03-storage-e-indices.md:38,57`) y §2 sigue siendo su spec.
> El cierre operativo de esta fila está en [MEMG-09](../tasks/complete/MEMG-09.md).

### 9.1 Re-medición de las premisas de la fila MEMG-09 (HEAD 2026-12-22)

| # | Afirmación de la fila / del plan | Medición | Salida | Veredicto |
| - | -------------------------------- | -------- | ------ | --------- |
| 1 | «La spec citada ya no está en el árbol» (fila, 2026-11-27) | `git log --oneline --all -- docs/dev/research/mgr-23-24-memoria-proyecto.md` | `0c5b0dd74` la restaura · `15d78da93` añade §8 · `7114ec20f` la había borrado | ❌ REFUTADA — está en el árbol desde `0c5b0dd74` |
| 2 | «`code_files` sigue sin soporte» (`:19`, `:327`) | `rg -n "not supported" vantadb-mcp/src/code.rs` | 0 hits (exit 1) | ❌ REFUTADA |
| 3 | `code_files` tiene schema y dispatch | `rg -n -e '"name": "code_files"' -e '"code_files" =>' vantadb-mcp/src/code.rs` | `:189` (schema) · `:415` (dispatch) | ✅ CONFIRMADA |
| 4 | Lo implementaron FIND-1030/FIND-1072 | `git log --oneline -1 d3738ec63` · `68d920898` | `feat(code): R6 - code_files lista los archivos indexados de un namespace (FIND-1030)` · `feat: FIND-1072 - seleccion de tests por diff en code_files` | ✅ CONFIRMADA |
| 5 | Tiene tests | `rg -n "code_files" vantadb-mcp/tests/code_tests.rs` | `:118` (dispatch-only), `:309` (exige namespace) | ✅ CONFIRMADA |
| 6 | «`code_index.rs` 60 KB; tool `code_index` en `:69`» | `(Get-Item vantadb-mcp/src/code_index.rs).Length` · `rg -n '"name": "code_index"' vantadb-mcp/src/code_index.rs` | `9888` (211 líneas) · `:23` | ❌ REFUTADA la cifra |
| 7 | El indexador vive en el MCP | `git log --oneline -1 bb47e4a6c` + `vantadb-mcp/src/code_index.rs:3-7` | `refactor(code): extrae el indexador a un crate propio vantadb-code (publish=false)` | ❌ REFUTADA — vive en `vantadb-code` |
| 8 | «`code_tests.rs` 23 tests» (dato del dispatch de la tarea) | `(rg -n -e "#\[test\]" -e "#\[tokio::test\]" vantadb-mcp/tests/code_tests.rs | Measure-Object).Count` | 9 (`code_index_tests.rs`: 43) | ❌ REFUTADA la cifra |

Drift menor del propio módulo: `vantadb-mcp/src/code.rs:3` dice «Nine query-only tools» y su tabla
`:10-20` no lista `code_implementations`, pero `code_tool_definitions` define **10** tools
(`:60,79,97,115,133,153,171,189,211,229`). Estructura del fichero (1522 L): schemas (~190 L,
`:57-247`) + dispatch (~250 L, `:254-500`) + 4 áreas (`code_files`/affected `:502-747`, freshness
`:1016-1133`, implementations `:1189-1240`, cycles `:1241-1389`) + helpers compartidos + 6 unit tests
(`:1391+`).

### 9.2 Taxonomía de lo memorable (§1) re-medida

| # | Categoría | Estado declarado (2026-10-05) | Estado medido (2026-12-22) | Evidencia | Gap y dueño |
| - | --------- | ----------------------------- | ------------------------- | --------- | ----------- |
| 1 | **Mapa** | slice v0 ✅ (`code_index`); scene → FIND-299 | ✅ slice v0 + watcher + scene `repo-map` | `vantadb-mcp/src/code_index.rs:23` (`code_index`), `:51` (`code_watch`); scene en `vantadb-mcp/src/scenes.rs:136` (`code_repo_map_scene`); FIND-299 cerrada con los 4 slices de MGR-22 §3.7 | ninguno abierto |
| 2 | **Convenciones** | spec ✅ · impl pendiente | igual: sin store `conventions` ni detector de deriva | `rg -ln conventions vantadb-mcp/src vanta-memory/src` → solo `auto_recall.rs`, `context_engine/types.rs`, prompts de skill | §2.4 · dueño MGR-23 |
| 3 | **ADRs** | spec ✅ · impl pendiente | igual: `adr_propose`/`adr_approve` no existen | `rg --stats -e adr_propose -e adr_approve src vantadb-mcp vanta-memory` → 0 matches (11.097.403 bytes searched) | §2.1-2.3 · dueño MGR-23 |
| 4 | **Historia** | spec ✅ · impl pendiente | parcial: `tested_by` existe en dirección inversa (FIND-1077); linker issue↔commit↔test no | §8.1 de este doc | §3.1 · filas nuevas post-MGR-24 |
| 5 | **Dependencias** | parcial · v1 pendiente | ✅ edges `imports` y `calls` entregados | `vantadb-code` (FIND-1075/1076/1079, MGR-22 §3.7 v1) | manifests al grafo · v2 |
| 6 | **Deuda** | parcial (texto) · wiring v2 | igual | `../Backlog.md` (FIND-*), comentarios `ponytail:`, skill `ponytail-debt` | proyección deuda→archivo→símbolo |
| 7 | **Patrones de fallo** | spec ✅ · impl pendiente | parcial: `bugfix_record`/`bugfix_query` existen | `vantadb-mcp/src/skills.rs:203,230` (defs), `:277,322` (handlers); post-mortem estructurado §3.3 no | edges `fixes`/`guards` · filas nuevas |

### 9.3 Gaps ordenados por evidencia disponible

1. **Convenciones + ADR tools** (§2): sin código; el sustrato existe (`dream` approve/reject,
   `SkillStore`). Dueño: MGR-23.
2. **Linker `history` offline, reglas 1–2** (§8.3 orden 1–2): sin código; el grafo de código ya
   existe. Dueño: fila nueva.
3. **Post-mortem estructurado** (§8.3 orden 3): parcial vía `bugfix_*`. Dueño: fila nueva.
4. **Dependencias (manifests) y Deuda (wiring)**: sin fila dueña explícita hoy; la implementación
   abre su FIND al arrancar.
5. **Regla 4 asistida** (§8.3 orden 4): solo si (2) mide recall insuficiente.

Nada de esta lista se implementa en este cierre: la spec fija el estado y el dueño de cada gap.

### 9.4 Cierre MGR del Track PI — preguntas al owner

| # | Pregunta | Default recomendado | Qué desbloquea / qué cambia |
| - | -------- | ------------------- | --------------------------- |
| Q1 | ¿El Track PI se implementa antes de 1.0 o se congela? | implementar solo lo offline y sin LLM (linker reglas 1–2); ADR tools y convenciones, post-1.0 | si se congela, todos los gaps quedan `deferred` con esta pregunta como registro |
| Q2 | ¿MGR-23 se cierra como investigación+spec (patrón MGR-24) o se ejecuta su implementación? | cerrarla como research+spec; la implementación va en filas nuevas | su tarea del Plan 3 decide el cierre con esta respuesta |
| Q3 | ¿`history`/`conventions` viven en el engine principal como namespaces dedicados? | sí, sin core nuevo (§3.2) | si no, hace falta un ADR de placement (MGR-01) |
| Q4 | ¿Quién aprueba los ADRs propuestos? | el owner (humano), con `adr_propose` read-only (patrón `dream`) | define si `adr_approve` es tool del MCP o flujo del repo |
| Q5 | ¿Se parte `code.rs` (1522 L, 10 tools, header desactualizado)? | sí, follow-up con FIND propio; no en este batch | si se parte ahora, entra como tarea de refactor con su propio contrato |

Ninguna respuesta es prerequisito de este cierre: el estado medido no cambia con ellas.

## §10. Cierre MGR-23 (2026-12-23) — PI-2 medido: ADRs, convenciones y skills

> Alcance: cierra **MGR-23 (PI-2)** como investigación + spec (mismo patrón que §8.4 para MGR-24).
> **No reabre §8** (cierre de MGR-24) ni reescribe §9 (cierre del track por MEMG-09): las preguntas
> del track siguen en §9.4 y acá solo se añaden las de PI-2. §2 sigue siendo la spec de MGR-23.

### 10.1 Qué del diseño §2 ya existe en HEAD

| Pieza del diseño §2 | Estado hoy | Evidencia |
| ------------------- | ---------- | --------- |
| Inyección de ADRs/convenciones en el recall (§2.4 «consumo») | ✅ | `vanta-memory/src/core/hooks/auto_recall.rs:627-651`: namespaces `adr`, `conventions`, `architecture` con `exclude_superseded: true` (`rg -n "PI-2 / MGR-23"` → `:627` inyección, `:1029` priorización) |
| Prioridad de ADRs y exclusión de superseded (§2.3, lado lectura) | ✅ | `auto_recall.rs:1020-1093` (`priority_adrs`), `:1156` `is_adr_record`, `:1166-1181` `is_adr_superseded`, `:1184` `adr_matches_query` |
| Tests del slice | ✅ | `vanta-memory/tests/adr_bugfix_tests.rs:21,136` · `vantadb-mcp/tests/adr_bugfix_mcp_tests.rs:51,125,177` (commit `b977df56a`) |
| Colección MADR + índice generado | ✅ | 72 `ADR-NNNN-*.md` + `DECISIONS-NOT-TAKEN.md`; `README.md` lo genera `scripts/docs/gen-index.mjs` (`--check`: el README de ADRs no figura entre los stale) |
| Patrón approve/reject reutilizable (§2.3) | ✅ | `dream_promote_tool` (`vantadb-mcp/src/dreams.rs:261`): `dry_run` default `true` (`:270`), `mutated` solo cuando aplica (`:280`) |
| `adr_propose` (draft read-only) / `adr_approve` + detección de cambios significativos (§2.1-2.3) | ❌ | `rg -n -e adr_propose -e adr_approve -e significant_change -e change_signals src vantadb-mcp vanta-memory` → 0 matches (exit 1); coincide con §9.2 #3 |
| Store `conventions` versionado + detector de deriva (§2.4) | ❌ | el namespace solo se **lee** (`auto_recall.rs:628`); `rg -n '"conventions"' vanta-memory/src src vantadb-mcp --glob '*.rs'` → 1 hit (ese lector); sin writer ni detector; coincide con §9.2 #2 |

### 10.2 Re-medición de las cifras de la fila/plan

| Afirmación (fila del plan / Backlog) | Medición | Salida | Veredicto |
| ------------------------------------ | -------- | ------ | --------- |
| «la spec ya no está en el árbol» (fila, 2026-11-27) | `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md; $LASTEXITCODE` | `0` | ❌ REFUTADA — está desde `0c5b0dd74` (§8 por `15d78da93`, §9 por MEMG-09) |
| `auto_recall.rs:627-628` inyecta namespaces | `rg -n "PI-2 / MGR-23" vanta-memory/src/core/hooks/auto_recall.rs` | `:627` (bucle `:628-651`), `:1029` (priorización) | ✅ CONFIRMADA |
| `is_adr_superseded` en `:1166` | `rg -n "fn is_adr_superseded" vanta-memory/src/core/hooks/auto_recall.rs` | `:1166` | ✅ CONFIRMADA |
| «70 ADR + README por `gen-index.mjs`» | `(Get-ChildItem docs/dev/architecture/adr -Filter 'ADR-*.md').Count` · `node scripts/docs/gen-index.mjs --check` | `72` · exit 1, pero stale solo `docs/index.md`/`llms.txt` (task files nuevos); el README de ADRs no figura → al día | ⚠️ CIFRA STALE — 72, no 70 (entraron `ADR-0070`/`ADR-0071`); el README dice «73 ADRs» porque cuenta `DECISIONS-NOT-TAKEN.md` (kind `adr`) como entrada |
| `src/skills.rs` 1096 L | `(Get-Content src/skills.rs).Count` | `1100` | ⚠️ CIFRA STALE (1096 era la de ADR-0070) |
| `SkillRecord` en `src/sdk/types.rs:644` | `rg -n "pub struct SkillRecord" src/sdk/types.rs` | `:674` | ❌ LÍNEA STALE |
| `bugfix_record`/`bugfix_query` en `vantadb-mcp/src/skills.rs:203,230` | `rg -n '"name": "bugfix' vantadb-mcp/src/skills.rs` | `:203`, `:230` | ✅ CONFIRMADA |
| `vanta-memory.md:352-356`: TEC-19 «Resultado ✅» del Track PI integral | `git show --stat --oneline b977df56a` | «feat(memory): ADR/convention recall priority … Bug->Fix causal traceability» (7 files, +1003/−21) | ⚠️ PARCIAL — el ✅ cubre el slice de recall + tools `bugfix_*`; la generación de ADRs y el store de convenciones no están |

### 10.3 Skills (D4) — la tercera pata de PI-2

[ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) (accepted) fijó el dueño de D4:
política en `vanta-memory/core/skill/`, tipo en `src/skills.rs`, tool en `vantadb-mcp/skills.rs`.
Medido hoy:

- **tipo:** `SkillRecord` (12 campos, `src/sdk/types.rs:674`) + `SkillStore` (`src/skills.rs:72`), 1100 L en `src/skills.rs`;
- **política:** `vanta-memory/src/core/skill/` → 11 `.rs`, 1652 L;
- **tools MCP:** 9 definiciones (`skill_list`, `skill_view`, `skill_create`, `skill_update`, `skill_patch`, `skill_files_write`, `skill_extract`, `bugfix_record`, `bugfix_query`), `vantadb-mcp/src/skills.rs:50,71,91,114,136,159,184,203,230`;
- **curación:** la spec de `MGR-07` ([mgr-07-skill-curation.md](mgr-07-skill-curation.md)) decidió el modelo único (registro core + buffer de staging); el buffer sigue con deuda declarada (sin consumidor de producción, hash no comparable, sin retención).

MGR-23 no re-decide D4: consume la decisión de ADR-0070 y la spec de MGR-07.

### 10.4 Drift documental que este cierre registra (sin corregirlo acá)

1. `docs/dev/_templates/adr.md` **no existe** (ni el directorio `_templates/`), aunque `AGENTS.md`
   Regla 5 lo cita como plantilla. La plantilla real vive embebida en
   [ADR-0000](../architecture/adr/ADR-0000-adoptamos-adrs.md) §Template (`:84-143`).
2. `TEC-19` en [avance/activo/vanta-memory.md](../avance/activo/vanta-memory.md) (`:352-356`) afirma
   «Resultado ✅» de la «Implementación Integral del Track PI»: para PI-2 lo medido es el slice de
   recall (§10.1) + las tools `bugfix_*`; `adr_propose`/`adr_approve` y el store de convenciones no existen.
3. La skill `documentation-skill` §4 dice «54 ADRs» (hoy 72 `ADR-NNNN` + el registro de descartes).

### 10.5 Cierre MGR-23 y preguntas al owner

MGR-23 (PI-2) queda **cerrada como investigación + spec**: §2 es la spec, §10 el estado medido, y la
implementación de §2.1-2.4 se abre en fila nueva (default ya recomendado en §9.4 Q2; si el owner
responde que se implementa ahora, se planifica como tarea de código con TDD).

Preguntas nuevas (las del track siguen en §9.4, no se repiten):

| #  | Pregunta | Default recomendado | Qué desbloquea |
| -- | -------- | ------------------- | -------------- |
| Q6 | ¿Se crea `docs/dev/_templates/adr.md` (lo cita AGENTS.md Regla 5) o se corrige la Regla 5 para apuntar a ADR-0000 §Template? | corregir AGENTS.md: una fuente, no dos | elimina el path fantasma |
| Q7 | ¿Se corrige `TEC-19` (`vanta-memory.md:352-356`) a «slice de recall + bugfix tools»? | sí, citando este cierre | evita que un futuro agente crea implementada la generación de ADRs |
| Q8 | ¿Las tools de ADR se parten `adr_propose` (read-only, en `vanta-memory`) / `adr_approve` (escritura, gate humano) siguiendo la regla de 3 capas de ADR-0070? | sí: política en `vanta-memory`, tool MCP solo transporte | define la superficie antes de implementar |
| Q9 | ¿El detector de deriva de convenciones es read-only y reporta severidad, o puede bloquear CI? | read-only (§2.4); gate en CI solo tras medir falsos positivos | evita que un detector joven bloquee el repo |
