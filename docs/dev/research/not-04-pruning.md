---
title: "NOT-04 — Poda por entropía L0→L1: criterio, métricas y calibración"
kind: research
status: active
description: "Spec de la poda por entropía semántica en el gate L0→L1, benchmark medido sobre corpus etiquetado (precisión/retención) que justifica los umbrales 15/2.5, y el bug bytes→chars corregido (el texto CJK/emoji corto nunca se podaba)."
tags: [vantadb, memory, pruning, entropy, benchmark]
---

# NOT-04 — Poda por entropía L0→L1

> **Origen:** `NOT-04` del Backlog (Bloque 4 §3.2; inspirado en REMem ICLR 2026 y
> MemGPT). Ejecutado en el plan `2026-12-21-batch-02-media-y-harness.md`, Task 9.
> Task file: [NOT-04](../tasks/complete/NOT-04.md).

## Qué existe hoy (verificado contra el código, no contra la fila)

La poda ya está implementada y cableada en
`vanta-memory/src/core/conversation/l0_recorder.rs`:

| Pieza | Lugar | Rol |
|---|---|---|
| `calculate_entropy` | `l0_recorder.rs:181` | Entropía de Shannon en bits/char sobre frecuencias de caracteres |
| `has_entities` | `l0_recorder.rs:202` | Dígitos, símbolos (`@ # $ % / : = < >`) o mayúscula no inicial |
| `is_trivial_noise` | `l0_recorder.rs:243` | Predicado: longitud + entidades + fillers + entropía |
| Metadata en captura | `l0_recorder.rs:432` | `is_trivial_noise` se persiste en el record L0 (no se borra nada) |
| Filtro L0→L1 | `l0_recorder.rs:559` (`read_indexable_messages`) | Única poda efectiva: lo que ve la extracción L1 / HNSW |
| Consumidores | `services/pipeline_worker.rs:485`, `core/conversation/consolidation.rs:88` | Pass L1 y backfill de consolidación (FIND-745) |
| Segunda puerta | `core/record/l1_extractor.rs:161,192` (`should_extract_l1`, `is_framework_noise`) | Ruido estructural inyectado por el framework, antes de extraer |

**Dos puertas de ruido, de propósito:** `is_trivial_noise` clasifica *mensajes*
conversacionales (charla trivial); `should_extract_l1`/`is_framework_noise`
descarta *contenido inyectado por el framework* (bootstrap, reset de sesión,
flush de memoria). Se solapan en intención pero operan en capas distintas; no se
fusionan sin una razón medida.

## Spec: criterio de poda

Un mensaje `m` **no se indexa en L1** (sigue viviendo en L0) si y solo si:

```
prune(m) ⇔ chars(m) < 15
        ∧ ¬entities(m)
        ∧ (filler(m) ∨ H(m) < 2.5)
```

- `chars(m)`: cantidad de **caracteres** (no bytes UTF-8).
- `entities(m)`: dígitos, símbolos o nombre propio no inicial.
- `filler(m)`: lista de 25 acks/frases conversacionales ("ok", "gracias", "vale", …).
- `H(m)`: entropía de Shannon (bits/char) sobre la frecuencia de caracteres.

**Invariante duro:** L0 es el buffer durable y nunca pierde mensajes; la poda
solo decide *indexabilidad* (`read_indexable_messages`). Si el predicado se
equivoca hacia "no podar", se paga contexto; si se equivoca hacia "podar", se
pierde memoria útil. Por eso la retención es el invariante y la precisión es
best-effort.

## Métrica de calidad

Corpus etiquetado a intención (¿un humano querría esto en L1?), fijado **antes**
de correr el clasificador: 37 mensajes (19 ruido, 18 útiles). Los útiles cubren
los riesgos de falso negativo: imperativos cortos ("deploy it"), español
acentuado ("¿por qué falla?"), CJK en el límite de longitud, referencias de
código y texto con entidades.

| Métrica | Definición | Gate |
|---|---|---|
| **Precisión** | ruido podado / ruido total | ≥ 0.85 (best-effort) |
| **Retención** | útiles conservados / útiles totales | = 1.0 (invariante) |

Reproducción:

```sh
cargo nextest run -p vanta-memory --lib -E 'test(trivial_noise)' --no-capture
```

## Lo medido

Barrido de umbrales sobre el corpus (`precision`/`retention`), **antes** del fix
(conteo en bytes) y **después** (conteo en chars):

| min_chars | entropía | antes (bytes) | después (chars) |
|---|---|---|---|
| 10 | 2.0 | 0.737 / 1.000 | 0.895 / 1.000 |
| 10 | 2.5 | 0.789 / 1.000 | 0.947 / 1.000 |
| 10 | 3.0 | 0.842 / 0.944 | 1.000 / 0.944 |
| **15** | 2.0 | 0.789 / 1.000 | 0.895 / 1.000 |
| **15** | **2.5 (vigente)** | **0.842 / 1.000** | **0.947 / 1.000** |
| 15 | 3.0 | 0.895 / 0.944 | 1.000 / 0.944 |
| 20 | 2.0 | 0.895 / 1.000 | 0.895 / 1.000 |
| 20 | 2.5 | 0.947 / 1.000 | 0.947 / 1.000 |
| 20 | 3.0 | 1.000 / 0.944 | 1.000 / 0.944 |

Lecturas:

1. **El fix sube la precisión de 0.842 a 0.947 sin tocar la retención**: los dos
   casos CJK de 6 caracteres / 18 bytes ("谢谢谢谢谢谢", "嗯嗯嗯嗯嗯嗯") pasan a podarse.
2. **2.5 es el máximo umbral de entropía con retención 1.0** en el corpus: con
   3.0 se poda "run tests" (H = 2.72) y la retención cae a 0.944. Con 2.0 se deja
   pasar "hmm ok" (H = 2.25) y la precisión cae a 0.895. 2.5 es el último punto
   antes de perder memoria útil.
3. **min_chars no discrimina en este corpus** (10/15/20 idénticos tras el fix):
   la entropía separa las clases, no la longitud. Se conserva **15** porque es
   la intención documentada y porque para ASCII `chars().count() == len()`: el
   fix no cambia una sola decisión sobre texto inglés. La ganancia aparente de
   `20/2.5` en el barrido *antes* del fix (0.947) era la sombra del bug (el ruido
   CJK entraba a la rama de entropía por su longitud en bytes), no una
   calibración mejor.

## El bug: `len()` cuenta bytes

- **Repro:** `is_trivial_noise("谢谢谢谢谢谢")` → `false` (18 bytes ≥ 15) aunque
  son 6 chars sin entidades y con H = 1.0. Igual con emoji (6 chars / 24 bytes).
- **Causa raíz:** `trimmed.len()` en el gate de longitud (`:234` y `:271`
  originales) es longitud UTF-8 en bytes; el umbral y el doc comment hablan de
  *chars*. Todo texto multi-byte cruza el umbral con pocos caracteres y nunca
  llega a la rama de entropía/fillers.
- **Fix:** `trimmed.chars().count()` (una variable, nada más). Sin cambio de
  contrato ni de firma.
- **Regresión:** `test_trivial_noise_multibyte_counts_chars` (CJK/emoji cortos se
  podan; 15 chars CJK se conservan) y el benchmark, que fallaba con precisión
  0.842 < 0.85 antes del fix.

## Limitaciones (medidas, no estimadas)

- La entropía deja pasar frases cortas con caracteres todos distintos ("ok then",
  H = 2.81): precisión 0.947, no 1.0. Bajar la entropía no ayuda sin perder
  retención; la dirección segura es la actual.
- El corpus es chico (37 ítems) y etiquetado por el autor, no por usuarios.
  Sirve como gate de regresión, no como estudio de calidad percibida.
- La lista de 25 fillers está hardcodeada (`is_trivial_noise`, V.4 🟡 > 20 líneas):
  una tabla de datos o un recurso externo la reduciría, fuera del appetite de
  NOT-04.
- `has_entities` no detecta entidades CJK (sin mayúsculas latinas ni dígitos):
  un mensaje CJK corto con un nombre propio puede podarse. El límite de 15 chars
  lo mitiga.

## Invariantes para el próximo agente

- L0 nunca pierde mensajes; la poda es solo del view indexable.
- FIND-745 (marcador `l0_consolidated/<session>`) no cambia de forma ni de punto
  de escritura: solo consume `read_indexable_messages`.
- Retención = 1.0 sobre el corpus es el gate; precisión ≥ 0.85 es best-effort.
- Para ASCII, el comportamiento es bit-idéntico al previo al fix.
