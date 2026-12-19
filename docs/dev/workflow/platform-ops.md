---
title: "`platform-ops.yml` — OPS: Platform - CodeQL"
kind: runbook
status: active
description: Ejecuta el análisis estático de seguridad CodeQL de GitHub sobre el código Rust, Python y JavaScript/TypeScript del proyecto para detectar vulnerabilidades
tags: [vantadb, ci, platform-ops]
---

# `platform-ops.yml` — OPS: Platform - CodeQL

> Este runbook se llamó `sec-codeql-30.md` y titulaba el workflow `sec-codeql.yml`; `sec-codeql.yml` no existe desde la consolidación CI-08 (`a4c290914`). El workflow real es `platform-ops.yml`.

## ¿Qué hace?

Ejecuta el análisis estático de seguridad CodeQL de GitHub sobre el código del proyecto para detectar vulnerabilidades.

## ¿Cómo lo hace?

Un solo job `analyze`:

1. `actions/checkout` del repositorio.
2. Inicializa CodeQL con `languages: rust, python, javascript-typescript` y `build-mode: none` (sin build manual: CodeQL extrae la base de datos sin compilar el workspace).
3. Ejecuta el análisis CodeQL: `github/codeql-action/analyze` con el mismo SHA pineado que `init` (un skew entre init y analyze rompe el post-action).

CodeQL aplica queries de seguridad predefinidas que buscan patrones de vulnerabilidades conocidas.

## ¿Qué tests usa?

No ejecuta tests. Usa el motor de análisis estático CodeQL.

## ¿Qué verifica?

- Vulnerabilidades de seguridad en Rust/Python/TypeScript: desbordamientos, inyecciones, uso de memoria insegura, etc.
- Bugs detectables mediante análisis estático
- Malas prácticas de seguridad

## Funcionalidad final

Detección automatizada de vulnerabilidades de seguridad en el código fuente mediante análisis estático semántico con CodeQL.

## ¿Cuándo se ejecuta?

- **Push** a `main`/`develop` con cambios en `src/**`, `vantadb-server/**`, `vantadb-python/**`, `vantadb/ts/**`, `vantadb-mcp/**`, `vanta-memory/**`, `Cargo.toml`, `Cargo.lock` o el propio workflow
- **Pull Request** a `main`/`develop` con los mismos paths
- **Semanal** (domingo 00:00 UTC) vía `schedule`
- **Workflow dispatch** manual
