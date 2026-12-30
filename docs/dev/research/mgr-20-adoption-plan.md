---
title: "MGR-20 - Plan de adopción (3–5 design partners, owner-required)"
kind: research
status: active
description: "Plan ejecutable de adopción y validación externa con 3–5 design partners reales (enlazado a manual-estrategico.md §C11, M6 y L20 sin duplicarlo). Todo reclutamiento, tracking vivo y testimonio queda marcado owner-required; cero usuarios o métricas fabricados."
tags: [vantadb, adoption, design-partners, go-to-market, mgr-20, governance]
---

# MGR-20 - Plan de adopción (3–5 design partners)

> **Estado:** plan operativo y `Cierre MGR` (sin cambios de código Rust/Python).
> **Base medida:** rama `develop`, `HEAD` `b49cdca69` (2026-12-26).
> **Decisión de alcance (B6-A4, modo seguro):** este documento **no** contiene usuarios piloto, empresas, entrevistas, métricas de uso ni testimonios inventados. La evidencia externa real es estrictamente **`owner-required`**.
> **Fuente estratégica canónica (no duplicada):** [`docs/business/manual-estrategico.md`](../../business/manual-estrategico.md) — **§C11** (`:454`, plan 4 semanas), **M6** (`:145,207`, beta cerrado), **L20** (`:94`, acuerdo ligero de design partner) y **Anexo V** (`:1033`, plantilla de outreach EN/ES). Nota: `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md` está deprecado desde `GOV-05` (2026-12-22) y solo redirige allí.

## 1. Diagnóstico de premisa (H-02)

| Elemento | Evidencia verificada (2026-12-26) | Estado |
|---|---|---|
| Playbook de 4 semanas y plantilla de outreach | `docs/business/manual-estrategico.md` (§C11 `:454`, M6 `:145,207`, L20 `:94`, Anexo V `:1033`) | ✅ Existe (enlazado, no copiado) |
| Usuarios externos reales en producción | `rg -n "testimonio\|usuarios en producción" docs` → sin casos reales ni tracking vivo | ❌ **`owner-required`** |
| Tracking estructurado de pilotos | No existe carpeta/tabla de feedback de pilotos reales | 🟡 Plantilla definida en §4 (sin filas ficticias) |
| Bloqueos externos previos | Publicación en registries (`DIST-18` / `TOKEN-ROTATION.md`), dominio y contacto humano | ⏸️ **`owner-required`** |

## 2. Plan operativo ejecutable (enlazado a §C11)

No se duplica la receta de `§C11`. Esta tabla mapea cada fase de [`manual-estrategico.md` §C11](../../business/manual-estrategico.md#c11-validación-pre-lanzamiento-con-3-5-design-partners) al entregable verificable que cierra la medición real:

| Fase | Referencia canónica | Responsable | Entregable / gate de salida | Estado |
|---|---|---|---|---|
| 0. Prerrequisitos técnicos | `docs/dev/workflow/PUBLISH.md`, `TOKEN-ROTATION.md` | Owner | Instalación reproducible sin compilar (`pip install vantadb-py` o wheel verificado) y canal de soporte privado listo | `owner-required` |
| 1. Lista de 50 prospectos ICP | `manual-estrategico.md` §C11 paso 1 (`:462`) | Owner | Registro privado con nombre, rol, proyecto (LangGraph/CrewAI/LlamaIndex/agente local), dolor verificado y canal | `owner-required` |
| 2. Outreach (50 contactos) | `manual-estrategico.md` §C11 paso 2 (`:463`) + Anexo V (`:1033`) | Owner | Envíos reales y conteo honesto de respuestas (meta orientativa de §C11, no promesa medida) | `owner-required` |
| 3. Llamadas y acuerdo ligero (L20) | `manual-estrategico.md` §C11 paso 3 (`:464`) + L20 (`:94`) | Owner | 3–5 partners externos (no amigos ni equipo) con caso real y consentimiento L20 firmado | `owner-required` |
| 4. Onboarding y feedback en 3 puntos | `manual-estrategico.md` §C11 paso 4 (`:465`) | Owner + partner | 1 registro de feedback por partner: (a) qué funcionó, (b) qué se rompió, (c) qué falta para ser opción default | `owner-required` |
| 5. Testimonio / caso anonimizado | `manual-estrategico.md` §C11 paso 5 (`:466`) + M6 (`:145`) | Owner + partner | Aprobación explícita del partner antes de citarlo en Show HN, README o landing | `owner-required` |

## 3. Evidencia estrictamente `owner-required` (no sustituible por docs)

| Artefacto requerido | Por qué no puede cerrarlo un agente | Criterio de cierre verificable |
|---|---|---|
| 3–5 usuarios externos en producción | Requiere contacto humano, acuerdo real y tráfico de terceros | IDs/alias anonimizados + fecha de integración + confirmación del owner |
| Tracking vivo de uso / incidentes | Requiere telemetría opt-in consentida o reporte directo del partner | Al menos 1 sesión de seguimiento por partner documentada sin datos inventados |
| Feedback y bugs encontrados en campo | Solo nace de integraciones reales fuera de tests sintéticos | 3–5 notas con los 3 puntos de §C11 + tickets `FIND-*` abiertos si hay fallos |
| Testimonios citables | Requiere permiso expreso (y revisión de confidencialidad L20) | Cita literal + autorización escrita del partner (o marca `anonimizado`) |

## 4. Plantilla de tracking y ficha de piloto (sin datos ficticios)

Copiar una fila por partner real **únicamente** cuando exista confirmación del owner:

| Alias | Stack / framework | Fecha inicio | Caso de uso real | Acuerdo L20 | Qué funcionó | Qué se rompió (`FIND-*`) | Qué falta para default | Permiso testimonio |
|---|---|---|---|---|---|---|---|---|
| *(pendiente owner)* | — | — | — | — | — | — | — | — |

### Criterios objetivos de éxito (para evaluar cuando existan datos reales)

- **Adopción real:** ≥ 3 partners externos activos ≥ 14 días consecutivos en un flujo real (no demo descartable).
- **Fricción documentada:** 100% de errores de instalación/API reportados convertidos en tickets `FIND-*` reproducibles.
- **Honestidad de métricas:** no publicar cifras de retención, latencia ni "ahorro" que no provengan de mediciones consentidas y reproducibles.

## 5. Cierre MGR

### Resumen de alcance

- **Completado en `MGR-20`:** enlace al playbook canónico vigente (`docs/business/manual-estrategico.md`, evitando el puntero deprecado de `docs/dev/strategy/`), matriz fase→entregable, inventario de evidencia `owner-required` y plantilla de tracking lista para uso sin inventar ningún dato.
- **No completado (deliberadamente `owner-required`):** reclutamiento, llamadas, acuerdos L20, integraciones en producción y testimonios reales.

### Preguntas al owner (Gate D / seguimiento comercial)

1. **Q1 — Seguimiento en backlog:** dado que la medición real de `MGR-20` («3–5 usuarios en producción con tracking y testimonios») depende de humanos externos, ¿se abre una fila comercial dedicada en `docs/dev/Backlog-negocio.md` para no mezclarla con el backlog técnico? *Recomendado: sí* (split `RES-15-C`).
2. **Q2 — Versión objetivo de instalación para pilotos:** ¿se entrega a los pilotos la release `v0.10.0` una vez publicada (`DIST-18` / `TOKEN-ROTATION.md`) o wheels locales pre-release? *Recomendado: cerrar publicación de `v0.10.0` o fijar commit/artefacto exacto antes del primer onboarding.*
3. **Q3 — Acuerdo L20:** ¿existe ya el borrador legal mínimo (confidencialidad + feedback + permiso de testimonio) antes de la primera llamada? *Recomendado: completar L20 antes del paso 3 de §C11.*
4. **Q4 — Criterio de anonimización:** si un partner no autoriza nombre público, ¿se usará descripción anonimizada acordada (sector/tamaño) como propone §C11? *Recomendado: sí, con aprobación explícita.*
5. **Q5 — Canal de soporte:** ¿se usará canal privado de Discord (vinculado a `DISC-01` en `Backlog-negocio.md`) o correo/GitHub Issues privado? *Recomendado: fijar uno solo para evitar feedback disperso.*

### Follow-ups propuestos

| # | Follow-up | Qué entrega | Dueño |
|---|---|---|---|
| 1 | Fila en `Backlog-negocio.md` | Tracking comercial de los 3–5 design partners (sin mezclar con backlog técnico). | Owner |
| 2 | Acuerdo L20 | Documento ligero revisado de expectativas, confidencialidad y consentimiento de testimonio. | Owner |
| 3 | Evidencia de campo | Fichas §4 completadas con usuarios reales + tickets `FIND-*` por fricciones reales. | Owner + partners |

## Fuentes

- [`docs/business/manual-estrategico.md`](../../business/manual-estrategico.md) (`L20` `:94`, `M6` `:145,207`, `§C11` `:454-472`, plantilla de outreach Anexo V `:1033`).
- [`docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md`](../strategy/VantaDB_Manual_Estrategico_Unificado.md) (puntero deprecado `GOV-05` 2026-12-22).
- [`docs/dev/workflow/TOKEN-ROTATION.md`](../workflow/TOKEN-ROTATION.md) y [`docs/dev/workflow/PUBLISH.md`](../workflow/PUBLISH.md) (prerrequisitos de publicación).
- Decisión del owner `B6-A4` (`.opencode/task-system/memory/decisions.md`: modo seguro, cero usuarios beta inventados).
