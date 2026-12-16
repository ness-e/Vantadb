---
title: "FIND-311: conversores de frontera (AGENTS.md / AMP / ALF / AIMEM)"
kind: task
status: completed
description: "Implementa los conversores de los formatos de frontera que no exigen dependencias nuevas: AGENTS.md, AMP y AIMEM; ALF queda como FIND con evidencia (contenedor ZIP sin dep aprobada)"
tags: [importers, memory, aimem, amp, agents-md]
---

# FIND-311: conversores de frontera (AGENTS.md / AMP / ALF / AIMEM)

## Metadata
- **Plan file:** [2026-12-16-backlog-codigo-workspace-4.md](../plans/2026-12-16-backlog-codigo-workspace-4.md) (Task 6)
- **Fuente:** fila `FIND-311` del plan (Backlog.md, MEMG-15 restante)
- **Esfuerzo:** 🟢 2-4h (Appetite 3d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Rust (SDK) + Docs
- **Turns estimados:** 12
- **Medición:** `rg -n "pub mod" src/sdk/importers/mod.rs` → 3; `rg -n 'AGENTS.md|AMP|ALF|AIMEM' docs/api/MEMORY_INTERCHANGE_FORMAT.md` → 4 formatos
- **Creado:** 2026-12-16T12:00
- **last-synced:** 2026-12-16T13:25
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/mod.rs` (re-export del módulo), consumidores de `vantadb::sdk::importers::*` (0 fuera de tests hoy: `tests/importers.rs`) |
| Callees | `src/sdk/types.rs` (`MemoryExportLine`, `Value`), `src/sdk/serialization` (`record_from_export_line`), `serde_json`, `twox-hash`, `jiff`, `sha2` |
| Implicaciones | Superficie pública aditiva (`pub mod agents_md/amp/aimem` + `convert_str`/`convert_file`); no cambia firmas existentes; no toca wire format; `sha2` ya es dependencia regular de `vantadb` (no hay dep nueva); el contenedor ZIP de ALF queda sin converter |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/importers/mod.rs`, `mem0.rs`, `zep.rs`, `letta.rs`, `tests/importers.rs`, `docs/api/MEMORY_INTERCHANGE_FORMAT.md`, `vanta-memory/src/seed/md_import.rs`, `vanta-memory/src/bin/vanta-seed.rs`, `src/sdk/types.rs:110-190`, `src/sdk/types/record.rs:640-819`, `src/sdk/serialization/mod.rs:820-999`, `.opencode/rules/api-contract.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), `.opencode/references/task-system.md`
- **Archivos referenciados hacia dentro (imports/dependencias):** `crate::error`, `crate::sdk::types`, `crate::sdk::serialization`, `serde_json`, `twox_hash`, `jiff`, `sha2`
- **Archivos que referencian a los editados (referencias entrantes):** `src/sdk/mod.rs:9` (`pub mod importers;`), `tests/importers.rs`, `docs/api/MEMORY_INTERCHANGE_FORMAT.md`
- **Veredicto impacto:** bajo-medio — cambio aditivo en `src/sdk/**` (tier adversarial por path, no por tamaño): la superficie pública crece con 3 módulos y 6 funciones; nada existente cambia de firma ni de comportamiento.

## Contrato

"`cargo nextest run --profile audit -p vantadb --test importers` pasa y los conversores AGENTS.md / AMP / AIMEM mapean sus fixtures a líneas v2 con campos desconocidos preservados, checksum AIMEM verificado y roundtrip import→export estable; ALF queda declarado como no implementado (contenedor ZIP, sin dependencia aprobada)."

## Spec (SDD)

Feature-add (símbolos públicos nuevos: `pub mod agents_md`, `pub mod amp`, `pub mod aimem` + 6 `pub fn`).

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Alcance de ALF | A) agregar dep `zip` y parsear el contenedor (Gate D: dep nueva sin aprobar) / B) dejar ALF mapeado sin converter y declararlo con evidencia | B | ✅ decidido-por-evidencia: `zip` no está en el workspace (`rg '^name = "zip"' Cargo.lock` → 0) y el plan lo permite (`Task 6 §Risk Register`); la dep es decisión del owner |
| 2 | Mapeo AGENTS.md | A) un registro por archivo (blob) / B) un registro por sección de heading (recuperable, fence-aware) | B | ✅ decidido-por-evidencia: AGENTS.md es Markdown libre sin schema (agents.md FAQ "no required fields"); secciones = unidad de retrieval útil |
| 3 | Mapeo AMP | A) un nodo por archivo `.md` (frontmatter + body) / B) parsear el store completo `amp.yaml` (requiere directorio) | A | ✅ decidido-por-evidencia: la API de importers es `convert_str`/`convert_file` por archivo; el store se importa nodo a nodo |
| 4 | Embeddings AIMEM | A) decodificar base64 LE f32 (necesita `base64`, hoy solo feature `server`) / B) descartarlos contados con metadata del modelo | B | ✅ decidido-por-evidencia: la spec AIMEM §2.7 permite al Consumer descartarlos con warning estructurado; v2 no puede validar el modelo de embedding |
| 5 | Checksum AIMEM | A) verificar con JCS (RFC 8785) + sha256 / B) no verificar | A | ✅ decidido-por-evidencia: `sha2` ya es dep regular; canonicalización propia con límite declarado en números (documentado en `aimem.rs`) |
| 6 | Firma COSE | A) verificar / B) no verificar (delegado) | B | ✅ decidido-por-evidencia: FIND-309 difiere la firma; nunca se inventa una firma en el conversor |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** las firmas y el comportamiento de `mem0`/`zep`/`letta` no cambian; ningún conversor abre DB, red ni credenciales; todo campo fuente descartado queda contado en `ConversionStats::discarded`; `read_source_file` sigue siendo el único read (cap 64 MiB).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test importers` · `cargo clippy -p vantadb --lib --tests -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** ALF sin converter (contenedor ZIP requiere dep nueva → Gate D del owner). Firma COSE de AIMEM sigue delegada (FIND-309).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-311: conversores de frontera (AGENTS.md / AMP / ALF / AIMEM)` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS con steps pendientes |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-917 (siguiente del plan) |

## Deuda técnica

**Saldo neto de deuda por PR:** Deuda registrada (ALF sin converter: depende de aprobación de dep ZIP) | se paga cuando el owner apruebe `zip`. Firma COSE AIMEM ya estaba delegada (FIND-309), no es deuda nueva.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `cargo nextest run --profile audit -p vantadb --test importers` + clippy + fmt |
| **Commit** | Commit atómico, conventional (`feat:`), `git diff` limpio, verificación mecánica |
| **Release** | N/A en esta tarea (sin cambio de versión ni publish; lo cubre el release del workspace) |

## Herramientas necesarias
- Terminal Rust (`cargo nextest`, `cargo clippy`, `cargo fmt`)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `test-driven-development` (lógica nueva), `api-and-interface-design` (superficie pública nueva), `documentation-skill` (edición de `docs/api/MEMORY_INTERCHANGE_FORMAT.md`). SDP v3 devolvió además base (`campaign-executor`, `progreso`, `writing-guidelines`, `writing-plans`), pins `documentation-and-adrs` (no existe en el catálogo de esta sesión → se cubre con `documentation-skill`) y `systematic-debugging` (no aplica: no es bug); `incremental-implementation`/`context-engineering` son parte del prompt del rol.

## Investigation Notes

Specs primarias consultadas (2026-12-16):
- AIMEM: https://datatracker.ietf.org/doc/draft-vu-aimem-bundle/ (draft-vu-aimem-bundle-00, 2026-06-14, expira 2026-12-16). Bundle JSON: `format` `aimem-bundle` (legacy `memoryai-bundle`), `version` "1", `producer`, `tenant_id`, `scope`, `checksum` (JCS + sha256), `chunks[]` (`id` URN, `content`, `content_hash`, `memory_type`, `zone`, `is_pinned`, `created_at`, `tags`, `embedding`), `edges[]`, `entities[]`, `chunk_entities[]`.
- AMP: https://github.com/agentmemoryprotocol/agentmemoryprotocol (`spec/01-memory-store.md`, `spec/02-memory-nodes.md`). Nodo = Markdown + frontmatter YAML: `id`, `type`, `created`, `modified`, `author`, `status` requeridos; `source`, `confidence`, `tags`, `scope`, `superseded_by`, `ttl`, `links` opcionales; body libre con `[[wiki-links]]`.
- AGENTS.md: https://agents.md/ — Markdown estándar, sin campos requeridos.
- ALF: https://github.com/agent-life/agent-life-data-format — `.alf` es un ZIP (`manifest.json`, `memory/partitions/*.jsonl`, …), spec 1.0.0-rc.5.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** aplica de forma acotada — parseo de input externo (exports de terceros) en el SDK local: sin red, sin credenciales, cap de 64 MiB por `read_source_file`, errores tipados, sin `unsafe`, sin `unwrap` en producción. El checksum/content_hash de AIMEM se verifica (integridad). La firma COSE se difiere (FIND-309), declarado.
- **PERFORMANCE:** no aplica hot path (conversión offline de archivos; una pasada lineal). Sin bench.

## Steps

### Step 0: Task file + discovery
- **Archivos:** `docs/dev/tasks/FIND-311.md`
- **Acción:** SDP, lectura de references, specs primarias, task file creado.
- **Verify:** task file existe con Impacto mapeado, Spec y Contrato.
- **Estado:** ✅ COMPLETED

### Step 1: AGENTS.md converter (RED → GREEN)
- **Archivos:** `src/sdk/importers/agents_md.rs`, `src/sdk/importers/mod.rs`, `tests/importers.rs`, `tests/fixtures/importers/agents_md/agents-md-sample.md`
- **Acción:** fixture + tests (secciones, fences, breadcrumb, determinismo); implementar `convert_str`/`convert_file`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test importers -E 'test(agents_md)'`
- **Estado:** ✅ COMPLETED

### Step 2: AMP converter (RED → GREEN)
- **Archivos:** `src/sdk/importers/amp.rs`, `src/sdk/importers/mod.rs`, `tests/importers.rs`, `tests/fixtures/importers/amp/python-preferred.md`
- **Acción:** fixture de nodo AMP + tests (frontmatter, confidence, links, raw preservado); implementar.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test importers -E 'test(amp_)'`
- **Estado:** ✅ COMPLETED

### Step 3: AIMEM bundle converter (RED → GREEN)
- **Archivos:** `src/sdk/importers/aimem.rs`, `src/sdk/importers/mod.rs`, `tests/importers.rs`, `tests/fixtures/importers/aimem/bundle.aimem.json`
- **Acción:** fixture de bundle + tests (mapeo, checksum válido/alterado, content_hash, edges/entities, embedding descartado, versión rechazada); implementar con canonicalización JCS-like y sha256.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test importers -E 'test(aimem)'`
- **Estado:** ✅ COMPLETED

### Step 4: Docs + roundtrip suite
- **Archivos:** `docs/api/MEMORY_INTERCHANGE_FORMAT.md`, `tests/importers.rs`
- **Acción:** tablas de mapeo de los 3 formatos nuevos, frontera de adopción actualizada (ALF declarado), casos nuevos en `source_cases` (re-import + determinismo) y roundtrips.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test importers`
- **Estado:** ✅ COMPLETED

### Step 5: Verify + review + commit
- **Archivos:** los del slice
- **Acción:** clippy/fmt/nextest acotado, re-medición, review por agente distinto (P2-01), commit aislado.
- **Verify:** `cargo clippy -p vantadb --lib --tests -- -D warnings` + `cargo fmt --check` + nextest importers.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 1, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente en sesión/contexto distinto al implementador). Su pin original no estaba disponible por límite de uso → se relanzó UNA vez con el modelo de la sesión (fallback declarado, AGENTS.md §Fallback de modelo). En sentido estricto es `review no independiente` de modelo: exige una segunda revisión con modelo distinto o humana antes de mergear a `main`; válido para el commit local.
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `rg -n "pub mod" src/sdk/importers/mod.rs` → 6 (antes 3); `rg -n 'AGENTS.md|AMP|ALF|AIMEM' docs/api/MEMORY_INTERCHANGE_FORMAT.md` → tabla + secciones nuevas; `rg '^name = "zip"' Cargo.lock` → 0 (ALF declarado sin converter).
- **Enfoque:** aprobado. Un módulo por fuente, delgado sobre los helpers compartidos; campos desconocidos preservados y descartes contados; ALF diferido con evidencia está dentro de lo que el plan permite.
- **Cómo se probó:** el revisor re-ejecutó `cargo nextest run --profile audit -p vantadb --test importers` (30/30), `cargo clippy -p vantadb --lib --tests -- -D warnings` (0), `cargo fmt --check` (OK), `node scripts/docs/check-docs.mjs` (GATING all clear); verificó que los digests de los fixtures son reales (no placeholders).
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP: `SKILLS_CARGADAS` cubre el dominio (tests, API pública, docs).
- **Veredicto:** ✅ approve. Hallazgos Optional/Nit anotados y su resolución:
  1. *Límite JCS subdeclarado (`1.0` → `1`, `-0`):* **resuelto** — `es_number` normaliza a la forma ECMAScript y el límite residual queda declarado (mismo fallo cerrado).
  2. *Checksum ausente aceptado en silencio:* **resuelto** — se cuenta `bundle.checksum_missing`; un checksum no-string se rechaza. Los edges con target inexistente siguen preservados y contados (no 422: se elige preservar antes que rechazar un bundle parcial, declarado en docs).
  3. *Links-objeto de AMP no llegan a `amp.links`:* **resuelto en docs** — la fila ahora dice que solo las entradas parseadas como strings van a `amp.links`; las object/typed links quedan en `amp.frontmatter_raw`.
  4. *URN duplicado sobrecuenta `converted`:* **resuelto** — gana el primero y se cuenta `chunk.duplicate_id`.
  5. *Colisión de un campo fuente `edges`/`entities` con la metadata de grafo:* **resuelto** — la metadata de grafo usa `aimem.graph.edges` / `aimem.graph.entities`, sin colisión.
  Todo en un **commit de seguimiento** (historial append-only: nunca amend).

## Notas
- ALF no se implementa: `.alf` es un ZIP y no hay dependencia de ZIP en el workspace (`rg '^name = "zip"' Cargo.lock` → 0); agregarla exige Gate D (decisión del owner). Se documenta como límite declarado.
- Los formatos de frontera son drafts (AIMEM v00 expira 2026-12-16, AMP v0.1, ALF rc.5): el conversor preserva campos desconocidos y tolera campos nuevos.
- El fixture de AGENTS.md se llama `agents-md-sample.md` porque `.gitignore:217` ignora cualquier `AGENTS.md` (el fichero de instrucciones local), y un fixture ignorado no llegaría al commit.
- No se regeneró `docs/api/index.md` ni `docs/index.md`/`llms.txt`: el `description:` del frontmatter de MEMORY_INTERCHANGE_FORMAT.md se dejó intacto a propósito para no tocar índices generados fuera de la zona exclusiva del carril (los otros dos ya estaban stale por otros carriles). Se regeneran al cierre del plan.
- `node scripts/docs/check-links.mjs` falla por un enlace roto PRE-EXISTENTE en `docs/index.md:724` (`./dev/tasks/FIND-1058.md`, movido a `complete/` por otro carril); fuera de mi zona y de mi blast radius. `check-docs.mjs` GATING: all clear.

## Context Save Point

- Verificación mecánica (2026-12-16): `cargo nextest run --profile audit -p vantadb --test importers` → 30/30 ✅ · `cargo clippy -p vantadb --lib --tests -- -D warnings` → 0 warnings ✅ · `cargo fmt --check` → ✅ · `node scripts/docs/check-docs.mjs` → GATING all clear ✅ · `check-links.mjs` → 1 roto pre-existente ajeno (declarado).
- Re-medición al cierre: `rg -n "pub mod" src/sdk/importers/mod.rs` → 6 (antes 3) · `rg -n 'AGENTS.md|AMP|ALF|AIMEM' docs/api/MEMORY_INTERCHANGE_FORMAT.md | Measure-Object -Line` → 22 (antes 4).

