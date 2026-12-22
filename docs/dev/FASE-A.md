---
title: Gate Fase A — kit del tester (stranger-test + checklist todo-SÍ)
kind: research
status: active
description: "Kit canónico de evaluación Stranger Test y Checklist de Salida Fase A para v0.10.0: fichas usuario-01..05 listas; ejecución diferida hasta publicar 0.10.0"
tags: [vantadb, fase-a, gate, early-access, stranger-test, dx10, v0100]
---

# Gate Fase A — kit del tester

> Kit fuente-única del gate que desbloquea el anuncio y lanzamiento público.
> Spec fuente: `docs/dev/research/archive/Investigacion-plan.md` Fase A (A.1/A.2/A.3) + fila `EXE-03` / `FASE-A` en `docs/dev/Backlog.md`.
> Anuncios y distribución pública pausados hasta certificación total de Fase A.

> **PREREQUISITO DE EJECUCIÓN (decisión del owner, 2026-12-22):** la prueba humana y las fichas se ejecutan **solo cuando `v0.10.0` esté publicado** en los registros públicos y sus assets estén en el release. Con `0.9.0` (lo publicado hoy) la corrida sería un **ensayo interno**, nunca el gate: los testers instalan de registros públicos y la superficie evaluada es la 0.10.0.
> **DX-10 no sustituye este paso** (§Estado 1): DX-10 certifica artefactos locales **sin red ni registro público**; el Stranger Test es, por definición, una instalación **desde registros públicos**.
> Verificación de que el prerequisito se cumplió: `pwsh scripts/verify-release.ps1 -Tag v0.10.0 -Smoke` (assets, checksums y liveness de registros; no instala) + el clean-machine smoke manual de [`PUBLISH.md`](workflow/PUBLISH.md) § Post-release verification §2 (el que instala de PyPI/npm).

---

## Estado del Gate Fase A (2026-11-07 — v0.10.0)

1. **Pre-validación Automatizada (`DX-10` — certificación offline de artefactos):**
   - **Estado:** ✅ **COMPLETADA (offline, 2026-12-15)**.
   - **Evidencia Técnica:** `scripts/verify_clean_installs.py` construye e instala los artefactos locales **sin red ni registro público**: el wheel del SDK de Python se instala en un venv limpio con `--no-index` (wheelhouse local) y los tarballs de npm se instalan con el registry inalcanzable. El reporte histórico `docs/dev/reviews/2026-11-06-dx10-clean-installs-report.json` era un smoke sobre el árbol fuente (`PYTHONPATH=vantadb-python`, `vantadb/ts/dist` y `vantadb/native/index.js` locales), **no** una instalación: quedó superseded por esta certificación.
   - **Canales cubiertos (offline):**
     1. **Python SDK:** wheel local → venv limpio → instalación `--no-index` → put/get/search/forget certificado, con `vantadb.__file__` bajo `site-packages` (no el árbol).
     2. **TypeScript/WASM SDK:** `npm pack` → instalación del tarball con npm offline → quickstart del backend WASM.
     3. **Node native SDK:** mismo tarball unificado `vantadb` → quickstart del backend nativo (`NativeVantaDB`, re-exportado por `vantadb`).
     4. **Instaladores CLI:** `install.ps1`/`install.sh` en `-DryRun` (parseo de la cadena, sin descarga) + CRUD del `vanta-cli` compilado local.
     5. **Servidor MCP:** binario local `--mcp` con perfil `brain` (initialize, tools/list, put/search/forget certificado).
   - **Lo que NO cubre:** instalación desde registros públicos (PyPI/npm/crates.io) ni descarga/checksum de los assets del release. Eso es post-release y son dos cosas distintas: `pwsh scripts/verify-release.ps1 -Tag v<versión> -Smoke` verifica assets, checksums y **liveness** de los registros (no instala), y el *clean-machine smoke* manual de `docs/dev/workflow/PUBLISH.md` § Post-release verification §2 es el que **instala** de PyPI/npm en una máquina limpia.

2. **Evaluación Externa Humana (Stranger Test con 2–3 desarrolladores externos sin contexto previo; 5 evaluadores en total, §0):**
   - **Estado:** ⏸️ **DIFERIDA AL CIERRE FINAL PREVIO AL ANUNCIO PÚBLICO** por requerir usuarios humanos externos sin contexto del equipo. Se ejecuta cuando `v0.10.0` esté publicado (prerequisito, decisión del owner 2026-12-22); antes de eso solo vale como ensayo interno.
   - **Fundamento Técnico:** El motor ha completado las Fases 1 a 5 y los 4 adelantos críticos de Fase 6 en el repo (modularización de `StorageEngine` en 3 coordinadores `Q8-A`, cifrado AES-256-GCM unificado, vacuum HNSW, `FastGate`, `group_commit` y `vantadb mcp init`). La compuerta final para autorizar el anuncio del release `v0.10.0` consiste en que 2–3 desarrolladores externos ejecuten el Quickstart sin asistencia y emitan veredicto GO.
   - **Preparación:** El protocolo de prueba, las instrucciones (§3) y las 5 fichas de evaluación (`usuario-01..05`, materializadas en [`fase-a/`](fase-a/), §1) quedan listos y congelados para ejecutarse de forma inmediata como compuerta previa al anuncio en Hacker News, Reddit y redes.

---

## 0. Objetivo medible (A.3)

> **Que 2–3 desarrolladores externos (stranger test) y 5 evaluadores en total instalen en limpio, entiendan la propuesta de valor ("SQLite for AI Agents"), completen un flujo real en menos de 60 segundos y documenten cualquier fricción.**

Los 60 segundos se cronometran del entorno ya instalado al primer resultado híbrido; instalación y lectura se registran por separado en la ficha (§1).

- **Stranger-test:** 2–3 desarrolladores siguiendo **únicamente** la documentación pública ([`docs/user/QUICKSTART.md`](../user/QUICKSTART.md) o `README.md`), con cero asistencia externa.
- **Flujo real:** Instalar en limpio → QUICKSTART (`put`/`get`/`list`) → búsqueda híbrida (`hybrid`) → export/inspección de atestación.
- **Salida requerida:** 5 fichas `usuario-01..05` cumplimentadas (§1; mínimo 2–3 de strangers sin asistencia) + veredicto GO/NO-GO registrado en la fila `FASE-A/R-05` de [`Backlog-negocio.md`](Backlog-negocio.md) (consolida `EXE-03` + `EST-12`).

---

## 1. Fichas por persona — `usuario-0N` (A.1, una ficha por evaluador)

5 evaluadores en total (§0) = 5 fichas, ya materializadas y listas para rellenar (mínimo 2–3 strangers sin asistencia):

- [`fase-a/usuario-01.md`](fase-a/usuario-01.md)
- [`fase-a/usuario-02.md`](fase-a/usuario-02.md)
- [`fase-a/usuario-03.md`](fase-a/usuario-03.md)
- [`fase-a/usuario-04.md`](fase-a/usuario-04.md)
- [`fase-a/usuario-05.md`](fase-a/usuario-05.md)

**Reglas de aplicación:** Sin ayuda del equipo core (solo documentación pública enlazada); cada ficha se rellena en su archivo y se envía completa; cada mensaje de error o advertencia se captura literal; tiempos cronometrados objetivamente (protocolo t0-t1 en [`DISTRIBUTION.md`](strategy/DISTRIBUTION.md)). La versión instalada debe ser la evaluada (v0.10.0 publicada, prerequisito).

---

## 2. Checklist Fase A — todo SÍ o no se anuncia (A.2)

### Producto
- [ ] Flujo principal desde cero reproducido por desarrolladores externos sin asistencia (mínimo 2–3 strangers; fichas `usuario-01..05`, §1).
- [x] Certificación offline de artefactos en los 5 canales (`DX-10`: wheel de Python en venv limpio `--no-index`, tarball npm instalado offline para WASM y native, dry-run de instaladores CLI + `vanta-cli` local, MCP `brain` local). La instalación desde registros públicos es post-release: `scripts/verify-release.ps1 -Tag v<versión> -Smoke` (liveness, no instala) + el clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2 (el que instala). El Stranger Test en sí instala de registros públicos: requiere v0.10.0 publicada (prerequisito, cabecera).
- [ ] [QUICKSTART](../user/QUICKSTART.md) ejecutado por desarrolladores externos (`get` confirma persistencia durable local; búsqueda híbrida §5).
- [x] 0 bugs críticos abiertos (suite core, integration tests y sanitizers en verde).
- [x] Versión idéntica en código, paquetes y documentación — verificado `2026-11-07`: `0.10.0` en `Cargo.toml`, `vantadb-python/pyproject.toml`, `vantadb/ts/package.json` y `vantadb/native/package.json` (superficie del repo; los artefactos publicados siguen en 0.9.0 hasta cortar el tag `v0.10.0`).

### Calidad
- [x] Unitarios en operaciones críticas + suite de integración en verde (`cargo nextest run -p vantadb --lib`).
- [x] CI en verde en limpio (Fast Gate, checks de linaje y compatibilidad).
- [x] Escaneo estricto de secretos en CI (`gitleaks` + `secretlint` integrados en workflow).
- [x] Licencia Apache-2.0 verificada + `docs/CHANGELOG.md` generado vía release-plz alineado a `v0.10.0`.

### Documentación
- [x] `README.md` y `README_ES.md` con paridad 1:1, quickstart de 60s, límites declarados, demo visual animada (VHS tape) sobre el fold y guía clara de reporte/contribución.
- [x] `docs/user/QUICKSTART.md` probado en limpio (ejemplos CLI, Python y TypeScript ejecutables).
- [x] Límites arquitectónicos explícitos (`Product Boundary` + `docs/user/operations/EXPERIMENTAL_FEATURES.md` purgado en Fase 2 `ACT-04`).
- [x] `SURFACE_MANIFEST.md` reconciliado automáticamente en CI contra registros públicos (npm, PyPI, crates.io).

### Comunidad
- [x] Canal de soporte técnico y bienvenida activo (Discord canónico `https://discord.gg/g8nqB3NtXt` verificado en READMEs).
- [x] Enlace de invitación verificado y permanente (`g8nqB3NtXt`).

### Comunicación
- [x] Kit de anuncios y notas de prensa listo en modo PREPARE-only (`docs/dev/strategy/LAUNCH_PLAYBOOK_AND_POSTS_KIT.md`), con publicación pausada hasta el gate final.
- [x] Cero funcionalidades no existentes prometidas (especificación estricta alineada con el código; purga `ACT-04`).
- [x] Cero métricas sin comando reproductor en el repositorio (Regla 11: benchmarks reproducibles en `BENCHMARKS.md` §24 vía `benchmarks/agent_memory_vs_sqlite_lancedb.py`).

---

## 3. Instrucciones para el tester (15 min)

0. **Versión evaluada: v0.10.0 publicada** (prerequisito, cabecera). Instalá la versión evaluada, no la última que aparezca en un doc: la ficha registra `Versión instalada`.
1. **Instalación limpia (elegir un canal, sin clonar el repositorio):**
   - **Python:** `pip install vantadb-py==0.10.0`
   - **TypeScript/JavaScript:** `npm install vantadb@0.10.0` (o `npm install vantadb-node@0.10.0` para aceleración nativa Fjall)
   - **CLI Standalone:**
     - Linux/macOS: `curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh | bash`
     - Windows PowerShell: `irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 | iex`
2. **Ejecución Quickstart** (el de `put`/`get`/búsqueda híbrida, **no** el de MCP):
   - Seguir [`docs/user/QUICKSTART.md`](../user/QUICKSTART.md): §0 instalación sin clonar · §3 `put`/`get`/`list` por CLI · §5 búsqueda vectorial, textual e híbrida (Python) · §6 export + `audit-index`.
   - El «60-Second Quickstart by IDE (MCP Integration)» del `README.md` es el camino MCP (otro door): evalualo solo si tu prueba cubre MCP y anotalo aparte.
3. **Reporte:**
   - Completar tu ficha `usuario-0N` (§1) y enviarla al canal de soporte o registrar issue con prefijo `[fase-a]`.

---

## 4. README — veredicto de honestidad (Auditado 2026-11-07 — v0.10.0)

**Veredicto General:** ✅ **HONESTO Y AUDITADO A v0.10.0**

| Dimensión Auditada | Evidencia en Repositorio (`2026-11-07`) | Veredicto |
| :--- | :--- | :--- |
| **Cero features no existentes / purga v0.10.0** | `EXPERIMENTAL_FEATURES.md` purgado en Fase 2 (`ACT-04`). Features diferidas (multi-tenancy nube, RBAC corporativo remoto) declaradas explícitamente fuera del core embebido Apache-2.0. | ✅ Verificado |
| **Superficie de herramientas MCP** | El servidor MCP expone exactamente **15 herramientas cognitivas** en su perfil `--profile brain` (`tools/list`), verificado en auditoría de Paso 23 (`FIND-623` documenta la actualización del operating manual estático). | ✅ Verificado |
| **Límites de producto declarados** | `Product Boundary` declara claramente el posicionamiento como motor embebido in-process (WAL local + vector HNSW + BM25 léxico + fusión RRF + grafos de decisión L1-L3), sin pretender ser un cluster distribuido. | ✅ Verificado |
| **Paridad de versiones** | `v0.10.0` coherente y fijada en `Cargo.toml`, `pyproject.toml`, `package.json` (TS y Node). | ✅ Verificado |
| **Benchmarks reproducibles** | Métricas respaldadas por scripts ejecutables: `benchmarks/agent_memory_vs_sqlite_lancedb.py` documentado en `BENCHMARKS.md` §24, `evals/bench_sequential_niah.py` en §25 y suite de latencia local. | ✅ Verificado |
| **Paridad y Experiencia de Usuario** | `README.md` y `README_ES.md` cuentan con paridad estructural 1:1, Quickstart unificado de 60s, tabla de compatibilidad por IDE y demo animada VHS sobre el fold. | ✅ Verificado |

---

## 5. Handoff de Salida y Siguientes Pasos

0. **Handoff al owner (kit listo, ejecución diferida):** cuando `v0.10.0` esté publicado, el owner ejecuta la prueba con §3, recoge las 5 fichas (`usuario-01..05`, §1) con un mínimo de 2–3 strangers sin asistencia, y registra el veredicto GO/NO-GO en la fila `FASE-A/R-05` ([`Backlog-negocio.md`](Backlog-negocio.md)). Ese veredicto cierra el gate y desbloquea `N-03` ([`backlog-notion.md`](backlog-notion.md)) y los anuncios (Hacker News, Reddit, redes). Antes de reclutar, actualizar los pins de versión en los docs públicos si siguen en una versión anterior ([`QUICKSTART.md`](../user/QUICKSTART.md), [`README.md`](../../README.md)).
1. **Pre-requisito Automatizado DX-10:** Certificación offline de artefactos completada con `scripts/verify_clean_installs.py`; el reporte `2026-11-06-dx10-clean-installs-report.json` quedó superseded (era smoke del árbol fuente, no una instalación). La cobertura de registros públicos es post-release: `verify-release.ps1 -Smoke` (assets + checksums + liveness) y el clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2 (instala de PyPI/npm).
2. **Cierre de Fases 1 a 5 y Adelantos Fase 6:** Modularización de `StorageEngine`, cifrado AES-256-GCM unificado, vacuum HNSW, `vantadb mcp init`, Soak test 1,000 turnos y Sequential-NIAH completados.
3. **Convocatoria del Stranger Test:** Con `v0.10.0` ya publicado y previo al anuncio público, se reclutan los 2–3 desarrolladores externos para completar las fichas `usuario-01..05` (mínimo 2–3 strangers). Su aprobación unánime constituirá el GO final previo al anuncio masivo del release `v0.10.0`.
