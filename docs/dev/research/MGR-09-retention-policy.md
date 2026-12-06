---
title: "MGR-09 — Retención por tipo y capa: sin horizonte de borrado por tipo, y es deliberado"
kind: research
status: active
description: "El pipeline L0→L3 no fija TTL por escritura (32 sitios con ttl_ms None, 0 con Some) y no hay horizonte de borrado por tipo. La retención es estructural (cursor de captura, consolidación, upsert por key) más decaimiento por tipo ya aprobado (DecayPolicy); el TTL semántico por tipo queda diferido a decisión del owner"
tags: [vantadb, memory, retention, ttl]
---

# MGR-09 — Retención por tipo y capa

> **Origen:** `FIND-279` (MEMG-12 · 2026-10-05) — «TTL semántico por tipo sin
> política en el pipeline». Este documento es la investigación que faltaba para
> que la ausencia de TTL por tipo sea una decisión escrita y no un hueco.

## Lo medido (2026-12-06, HEAD)

| Hecho | Comando | Resultado |
|---|---|---|
| Ningún sitio de esta crate fija un TTL por escritura | `rg -n "ttl_ms: None" vanta-memory/src` → **32** · `rg -n "ttl_ms: Some" vanta-memory/src` → **0** | 32 sitios declaran `None`; ninguno fija `Some` |
| El pipeline no barre por tiempo | `rg -n "purge_expired" vanta-memory/src` → 0 | el sweep lo corre el core/host, no el worker |
| **El TTL por defecto de namespace SÍ existe, en el core (WIRE-04)** | `src/config.rs:1104` (`memory_default_ttl_ms`, env `VANTADB_MEMORY_DEFAULT_TTL_MS`, keys por namespace exacto) · `src/sdk/api/memory.rs:449-450` (`effective_ttl_ms` = `ttl_ms` o el default del namespace) · sweep automático en `src/server/bootstrap.rs:452-462` (`ttl_sweep_interval_ms`) · `docs/user/operations/CONFIGURATION.md:76` | un operador puede hacer expirar `l0/<session>` o `context/<session>` **sin tocar esta crate**: `ttl_ms: None` significa «sin override por escritura», no «nunca expira» |
| **El decaimiento por tipo SÍ tiene números aprobados** | `vanta-memory/src/core/record/lifecycle.rs:146-164` (`DecayPolicy::default`, keyed por `MemoryType`) | semi-vidas por tipo (tabla abajo); es priorización read-side, no borrado |
| L0 se gobierna por cursor, no por tiempo | `l0_recorder.rs:325-378` (escritura), `:470-485` (marcador `l0_consolidated/`), `:540-554` (cursor `l0_cursor/`) | dos cursores: «registrado» y «extraído» avanzan por separado |
| Los artefactos de pipeline se sobreescriben por key | `services/pipeline_worker.rs:976` (`ASSEMBLED_KEY`), `:903-912` (upsert) | `context/<session>/__assembled` = 1 registro, contenido vigente |
| Las corridas de Dream son auditables, no efímeras | `core/dream/mod.rs:536-566` (`dream/<s>/<run_id>/run.json`) | un registro por corrida, sin expiración propia |
| Offload/spill tienen su propio GC por retención | `offload/reclaimer.rs:31-33` (`MIN_RETENTION_DAYS = 3`) | única ventana temporal dentro de la crate, y la invoca el host |

## Política vigente, por capa

| Capa / namespace | Horizonte de borrado propio | Mecanismo de retención / olvido | Motivo |
|---|---|---|---|
| `l0/<session>` | **No** (salvo default de namespace configurado) | cursor de captura + `l0_consolidated/` | el olvido de crudo se hace por consolidación, que conserva la semántica en L1; un TTL por tipo sobre L0 perdería el original antes de que el extractor lo lea |
| `l1/<session>` | **No** (salvo default de namespace) | supersesión (`superseded_by`), decaimiento por heat (MEMG-07), olvido explícito (`forget`/GDPR) | un horizonte por tipo corta cadenas de linaje: si el registro superseded desaparece, `superseded_by` apunta a un fantasma |
| `l2/`, `scene/` | **No** | regeneración por key (índice de escena) | artefactos derivados: se reemplazan, no envejecen |
| `l3/persona` | **No** | regeneración por key | ídem |
| `context/<session>/__assembled` | **No** | upsert por key (1 registro) | es una proyección del presente; el histórico vive en `CompactionReport` (append-only) |
| `dream/<s>/<run_id>/run.json` | **No** | una key por corrida | auditoría: una corrida no debe desaparecer sola |
| `offload/<session>`, `spill/<session>` | **Sí, opt-in** | reclaimer con `MIN_RETENTION_DAYS = 3`, solo pre-cursor | es el único contenido duplicado (el original vive en otra capa) |
| `task_checkpoints` | **No** | ciclo de vida `begin/advance/complete/fail` | un checkpoint que expira no reanuda nada |

## Política por tipo (lo que la fila pedía literalmente)

| `MemoryType` | Semi-vida de decaimiento (hoy) | Horizonte de borrado |
|---|---|---|
| `Persona` | 90 días | ninguno |
| `Episodic` | 7 días | ninguno |
| `WorkFact` | 30 días | ninguno |
| `WorkTask` | 14 días | ninguno |
| `WorkMethod` | 60 días | ninguno |
| `WorkArtifact` | 30 días | ninguno |
| `Instruction` | exenta (nunca decae) | ninguno |

Fuente: `DecayPolicy::default` (`core/record/lifecycle.rs:146-164`), override por
tipo con `set_half_life`. El decaimiento es **read-side**: deriva un heat efectivo
(`2^(−age/half_life)`) y prioriza; **nunca borra**. La mitad «por tipo» de la fila
ya estaba resuelta así; la que faltaba —y sigue faltando— es el **borrado** por tipo.

## Por qué el horizonte de BORRADO por tipo no está cableado

1. **No existe fórmula de borrado en ninguna spec.** MGR-09 nombra la retención
   por tipo; no fija horizontes de eliminación. Elegirlos sin decisión de producto
   es inventar política de borrado sobre datos de usuario. (Las semi-vidas del
   decaimiento **no** sirven como horizontes: son priorización reversible, no
   eliminación.)
2. **Un horizonte duro borra lo que la capa no puede resucitar.** `vanta-memory`
   no tiene soft-delete propio: expirar un L1 lo saca del recall para siempre,
   mientras `retention_factor` lo deprioriza de forma reversible.
3. **Colisiona con el linaje y con ADR-046.** El core sí tiene expiración +
   cuarentena (`src/sdk/api/memory.rs::purge_expired`, FIND-245/FIND-250); un
   horizonte por tipo se compondría con esa maquinaria (¿cuarentena antes de
   borrar?) y con `superseded_by`. Eso es un ADR, no un default.
4. **El único mecanismo que puede expirar estos registros hoy es del operador, no
   de la capa**: `Config::memory_default_ttl_ms` (namespace → ms) + el sweep del
   server. Es config, no política semántica: no distingue tipos, no tiene fórmula
   y no la escribe esta crate. Que exista cierra el «nada puede expirar», pero no
   responde MGR-09.

## Camino de upgrade (cuando el owner fije la política de borrado)

1. Decisión del owner: qué tipos retienen, qué horizonte, qué pasa con
   superseded y con cuarentena (§ADR nuevo si cambia el contrato de olvido).
2. Una única función `semantic_ttl_ms(MemoryType) -> Option<u64>` en
   `core/record/` — hoy devolvería `None` para todos, junto a `DecayPolicy` para
   que la política semántica viva en un solo sitio — cableada en los tres sitios
   de escritura del pipeline (`l0_recorder.rs:366`, `pipeline_worker.rs:903`,
   `dream/mod.rs:559`).
3. Tests espejo: registro de tipo A expira con reloj inyectado, tipo B no;
   `purge_expired` no toca L2/L3; el sweep no rompe cadenas de supersesión.

Hasta entonces no hay horizonte de borrado por tipo, y eso es la política.

## Invariantes que este documento fija

- Ningún **horizonte de borrado por tipo** se introduce sin ADR + fórmula + tests.
  Los defaults de namespace (`memory_default_ttl_ms`) son config del operador:
  fuera del alcance de esta crate y no los reemplaza esta política.
- El olvido por defecto es **semántico** (supersesión, heat, consolidación) y
  **explícito** (forget/GDPR), nunca temporal implícito por tipo.
- Offload/spill son la excepción declarada: ventana de retención propia, GC
  invocado por el host.
