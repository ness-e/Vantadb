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

> **Re-medido 2026-12-22 (HEAD):** los símbolos siguen; las líneas se movieron:
> `memory_default_ttl_ms` → `src/config.rs:1645` (default y env `:2318-2339`) ·
> `effective_ttl_ms` → `src/sdk/api/memory.rs:697-698` · sweep → `src/server/bootstrap.rs:457-469`.
> `purge_expired` sigue en `src/sdk/api/memory.rs:3941` y `expires_at_ms` en `src/sdk/types/record.rs:473`.
> `rg -n "audit_vigency" src vanta-memory` → exit 1 (0 hits).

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

---

## audit_vigency (medido 2026-12-22)

La fila pide diseñar `audit_vigency`. Estado medido: `rg -n "audit_vigency" src vanta-memory`
→ exit 1 (0 hits). Lo que ya existe:

| Pieza | Ubicación | Qué reporta / hace |
|---|---|---|
| `namespace_stats(window)` | `src/sdk/api/namespaces.rs:444-480` | por namespace: `count`, `expiring_soon`, `expired` (scan completo; incluye expirados no purgados) |
| `NamespaceStats` | `src/sdk/types/record.rs:716-729` | tipo del reporte anterior (público, serde) |
| `purge_expired()` | `src/sdk/api/memory.rs:3941` | borra por TTL, saltea cuarentenados, devuelve cuántos borró |
| `quarantine_counts(ns)` | `src/sdk/api/memory.rs:478` (`pub(crate)`) | cuarentena viva/vencida por índice escalar |
| sweep automático | `src/server/bootstrap.rs:457-469` + `src/gc.rs` | llama a `purge_expired` cada `ttl_sweep_interval_ms` |

Gaps para una auditoría: no hay eje `superseded`, no se detecta `superseded_by` colgado
(fantasma de linaje), no se separa el expirado-cuarentenado (que nunca se purga), y
`namespace_stats` no distingue qué cerró la vigencia (TTL, supersesión, cuarentena).

### Contrato propuesto (NO implementado — Gate D)

```rust
/// Read-only vigency audit, per namespace. Never deletes, never mutates.
#[non_exhaustive]
pub struct VigencyAudit {
    pub audited_at_ms: u64,
    pub window_ms: u64,                       // "expiring soon" window (default 24h)
    pub namespaces: BTreeMap<String, VigencyStats>,
}

/// Orthogonal counters: a record may count in several of them.
#[non_exhaustive]
pub struct VigencyStats {
    pub count: u64,                  // physical records (expired not yet purged included)
    pub expiring_soon: u64,           // now < expires_at_ms <= now + window
    pub expired: u64,                // expires_at_ms <= now (includes quarantined)
    pub expired_quarantined: u64,     // subset of expired: sticky quarantine, never TTL-purged
    pub superseded: u64,             // superseded_by.is_some()
    pub superseded_dangling: u64,    // superseded_by names a key absent in the namespace
    pub quarantined: u64,            // quarantined_at_ms.is_some(), any TTL state
}

impl Embedded {
    pub fn audit_vigency(&self, window_ms: Option<u64>) -> Result<VigencyAudit>;
}
```

Semántica:

- **Read-only por contrato:** solo lecturas del engine; sin `purge_lock`, sin deletes, sin
  escrituras de índice; corre también sobre engines `read_only`. La lista de `purge_expired`
  queda intacta como único camino de borrado por TTL.
- **Ejes ortogonales, no excluyentes:** un record puede estar expirado, superseded y
  cuarentenado a la vez. El core **no deriva `active`**: qué es «vigente» para recall es
  política de `vanta-memory` (ADR-0070: persistencia → core, política → memoria).
- **`expired`** replica el predicado de `namespace_stats` (`expires_at <= now`) para poder
  compararlos, incluido su quirk: `Some(0)` cuenta como expirado aunque lectura y purga
  tratan `0` como «sin TTL» (`deadline > 0`; `serialization:716`, `memory.rs:3993`). Hoy
  conviven tres predicados (§6-2): lectura lazy y purga usan `now > deadline`; stats e
  índice usan `expires_at <= now`.
- **`expired_quarantined ⊆ expired`:** son los que el sweep nunca va a borrar
  (ADR-0046 §D5, cuarentena sticky; `memory.rs:3997-4007` los saltea). Sin ese subset,
  `expired` promete un borrado que no ocurre.
- **`superseded_dangling`:** detección read-only (set de keys por namespace). La reparación
  del grafo de reemplazo es de MGR-08, no de la auditoría.
- **Snapshot best-effort:** no es transaccional; escrituras concurrentes pueden dejar los
  contadores de un namespace desalineados entre sí. Igual contrato que `namespace_stats`.
- **Costo:** un scan O(N) de nodos (el mismo de `namespace_stats`) + un set de keys por
  namespace para el linaje. `expired`/`expiring` podrían salir del índice escalar
  (`FIELD_EXPIRES_AT_MS`), pero `superseded` exige el scan igual.
- **Placement:** método en `src/sdk/api/namespaces.rs` (junto a `namespace_stats`, que es el
  scan real) y tipos en `src/sdk/types/record.rs`. La fila del plan nombra `memory.rs`, pero
  la superficie de stats ya vive en `namespaces.rs`: una sola implementación en el core;
  `vanta-memory`/server la consumen (ADR-0070).

No-goals: no borra; no fija TTL semántico por tipo; no hace ranking ni decay (MGR-11);
no consolida ni repara linaje (MGR-08); no decide duplicación semántica («0 vigentes
duplicados» de `gobernanza-validacion-proyecto.md:1520` requiere identidad de entidad,
MGR-05/MGR-08).

## Partición con MGR-11 y MGR-08

| Tema | Dueño | Evidencia |
|---|---|---|
| Ejes de vigencia persistidos (TTL, superseded, cuarentena, ventana) y su reporte read-only | **MGR-09** (este doc; core) | `record.rs:448-523`; `namespace_stats` en core |
| Decaimiento por tipo, `beta` y ranking temporal | **MGR-11** | fila MGR-11 (`fusion.rs`); `DecayPolicy` en `vanta-memory/core/record/lifecycle.rs` |
| Consolidación L2→L3, grafo de reemplazo y reparación de obsoletos | **MGR-08** | fila MGR-08 (`vanta-memory/core/dream/`, `supersede`) |
| Política de «qué es vigente» para recall (heat, freshness) | **vanta-memory** | ADR-0070 §Decision outcome |
| Borrado por TTL | **core** `purge_expired` (operador/sweep) | `memory.rs:3941`; ADR-0046 §D5 |

## §6 Preguntas al owner (Cierre MGR)

Cada pregunta con la recomendación que la evidencia sostiene.

1. **Gate D — ¿GO para `audit_vigency` como API pública del SDK core?** Opciones:
   (A) extender `NamespaceStats` con `superseded` (mínimo; reusa `namespace_stats`; rompe
   literales de struct de consumidores) · (B) `VigencyAudit`/`VigencyStats` +
   `audit_vigency(window)` (reporte propio, `#[non_exhaustive]`, no toca el wire existente) ·
   (C) no agregar API y dejar solo el contrato. *Recomendado: B*; si querés el mínimo, A.
2. **¿Se unifica el predicado de expiración?** Hoy lectura/purga usan `now > deadline` y
   stats/índice `expires_at <= now` (y stats cuenta `Some(0)` como expirado): en el
   milisegundo exacto discrepan. *Recomendado:
   `now >= expires_at` en los tres, documentado; si preferís no tocar lectura/purga, la
   auditoría hereda `<= now` y lo declara.*
3. **¿`expired` incluye a los cuarentenados?** *Recomendado: sí, con
   `expired_quarantined` como subset* (si no, el operador ve «expirados» que nunca se purgan
   sin saber por qué).
4. **¿El linaje colgado se detecta acá o se repara en MGR-08?** *Recomendado: detectar acá
   (read-only), reparar en MGR-08.*
5. **¿`audit_vigency` acepta un namespace opcional?** *Recomendado: no en el primer slice*
   (paridad con `namespace_stats(window)`); el caller indexa el map. Se agrega si el costo
   O(N) por audit de un solo namespace molesta.
6. **¿Se expone en bindings/MCP?** *Recomendado: no en el primer slice*
   (`namespace_stats` tampoco está expuesto); el core es la fuente y `vanta-memory`/server
   lo consumen cuando lo necesiten.
7. **TTL semántico por tipo (horizonte de borrado): ¿confirmás «ninguno» hasta que exista
   fórmula + ADR?** *Recomendado: sí* (ya es invariante de este doc).
8. **¿El TTL default del namespace aplica solo a escrituras nuevas?** *Recomendado: sí,
   documentarlo*: `effective_ttl_ms` estampa un deadline absoluto al escribir; cambiar
   `memory_default_ttl_ms` no re-escribe registros existentes.

## §7 Plan de implementación (Cierre MGR)

| # | Tarea | Qué haría | Criterio de éxito | Depende de |
|---|---|---|---|---|
| 1 | Respuestas del owner §6 | Resolver Gate D (forma A/B/C) y 2-8 | §6 sin preguntas abiertas | — |
| 2 | Tipos del reporte | `VigencyAudit`/`VigencyStats` en `src/sdk/types/record.rs` (`#[non_exhaustive]`, serde, `Default`) | `cargo check -p vantadb` | 1 |
| 3 | Clasificación única | Extraer el clasificador por record (`expired`, `expiring`, `superseded`, `quarantined`) y reusarlo en `namespace_stats` y `audit_vigency` (evita dos scans con reglas distintas) | `namespace_stats` devuelve los mismos valores que hoy | 1 |
| 4 | `audit_vigency` | Implementar en `src/sdk/api/namespaces.rs` sobre `scan_nodes` + `memory_record_from_node_include_expired`; set de keys por namespace para `superseded_dangling` | `cargo check -p vantadb` | 2, 3 |
| 5 | Tests | Unidad en `src/sdk/api.rs`: DB vacía, boundary expired/expiring, superseded, dangling, cuarentenado-expirado, engine `read_only` | `cargo nextest run --profile audit -p vantadb --lib` verde | 4 |
| 6 | Docs | `docs/api/EMBEDDED_SDK.md` (método + tipos) y `pwsh scripts/validate-docs-coverage.ps1` | gate verde | 4 |
| 7 | Bindings (opcional) | Exponer en Python/WASM/TS/MCP si el owner lo pide | suite de cada binding | 1 |

## §8 Fuentes

Internas (leídas en HEAD, 2026-12-22): `src/sdk/api/memory.rs:478,697-698,3466,3941-4240` ·
`src/sdk/api/namespaces.rs:23,444-480` · `src/sdk/types/record.rs:448-523,716-729` ·
`src/sdk/serialization/mod.rs:602-723` · `src/sdk/search/page.rs:455-476` ·
`src/scalar_index.rs:49` · `src/storage/engine/mod.rs:753` · `src/config.rs:1645,2318-2339` ·
`src/server/bootstrap.rs:457-469` · `src/server/ttl_tests.rs` · `src/sdk/api.rs:770-803` ·
[docs/api/EMBEDDED_SDK.md](../../api/EMBEDDED_SDK.md) (`namespace_stats` en `:96`, `purge_expired` en `:99`, `NamespaceStats` en `:271-283`) ·
[ADR-0046](../architecture/adr/ADR-0046-schema-v2-migracion-unica.md) §D5 ·
[ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) §Decision outcome ·
[mgr-03-governance-dimensions](./mgr-03-governance-dimensions.md) §6-§7 (formato de Cierre MGR).

Comandos: `rg -n "audit_vigency" src vanta-memory` → exit 1 · `rg -n "pub fn purge_expired" src/sdk/api/memory.rs` → `3941` ·
`rg -n "pub fn namespace_stats" src/sdk/api/namespaces.rs` → `444`.
