---
title: "Anexo VI — Análisis del Estado Real del Proyecto"
kind: concept
status: active
description: "Diagnóstico técnico del repositorio al 2026-07-31, extraído verbatim del Manual Estratégico Unificado (Anexo VI)"
tags: [strategy, technical-state, snapshot]
---

# Anexo VI — Análisis del Estado Real del Proyecto

> **Extraído (GOV-05, 2026-12-22):** Anexo VI del
> [Manual Estratégico Unificado](../../business/manual-estrategico.md), movido
> aquí **verbatim**. Es un snapshot del 31 jul 2026: los números (LOC, commits,
> tests, estrellas) no fueron re-medidos y hoy están viejos. El estado actual
> vive en [`docs/dev/Backlog.md`](../Backlog.md), `docs/dev/avance/` y
> [`docs/user/operations/BENCHMARKS.md`](../../user/operations/BENCHMARKS.md).
> La ruta original (deprecada) es
> [`VantaDB_Manual_Estrategico_Unificado.md`](./VantaDB_Manual_Estrategico_Unificado.md).

Diagnóstico brutal basado en el repositorio clonado (https://github.com/ness-e/Vantadb) y la documentación interna extraída de docs.rar. Este anexo es lo que un inversor o asesor serio vería si abriera tu repo hoy. La intención no es desmotivar; es que veas tu proyecto con la mirada externa que tendrán Show HN, design partners, y eventuales inversores.
Fortalezas reales confirmadas
Lo que está sólido y puede usarse como prueba de credibilidad en conversaciones comerciales:
1. Escala y madurez del código: ~42.500 LOC Rust (32.440 core + 6.100 WASM + 2.000 Python + 2.000 adapters), 1.075 commits, 444 tests Rust. Esto NO es un side project de fin de semana; es un motor serio con meses de trabajo invertido.
2. Benchmarks competitivos reales y verificables: Recall 100% en GloVe-100-angular (vs. LanceDB 23.4% y ChromaDB 95.9%), 622 QPS en query, ACORN filtered search con 100% recall a 1% selectividad. Tienes COMPETITIVE_ANALYSIS.md que documenta metodología y resultados. Esto es oro para conversaciones con design partners e inversores.
3. Multiplataforma real: wheels precompilados para Linux x86_64/aarch64, macOS x86_64/arm64, Windows x86_64. npm package vantadb + vantadb-wasm. Rust crate en crates.io (v0.1.4). PyPI package vantadb-py. Esta amplitud de distribución es excepcional para un solo founder.
4. 9 adaptadores de framework publicados: LangChain, LlamaIndex, Haystack, Mem0, Letta, CrewAI, DSPy, OpenAI, LiteLLM. Cada uno es un canal potencial de distribución. Tienes ventaja sobre competidores que solo tienen SDK genérico.

## 5. Documentación técnica profunda: 10 ADRs públicos (Architecture Decision Records), docs de arquitectura detallados (TEXT_INDEX_DESIGN, MUTATION_RECOVERY_PROTOCOL, STORAGE_VERSIONING), blog posts técnicos, FAQ, benchmarks publicados. Esto señala madurez de ingeniería.

6. Calidad operacional CI/CD: 10+ workflows de GitHub Actions (CI Rust, CI Web, release wheels, release npm, release adapters, release SBOM, sec CodeQL, perf bench, heavy bench nightly, heavy certification, gate docs). SBOM (Software Bill of Materials) publicado. CodeQL security scanning. Esto es señales de madurez enterprise.
7. Decisión arquitectónica deliberada: Fjall como storage default (pure-Rust, fácil cross-plataforma) vs. RocksDB como feature flag (madurez enterprise). Esta elección muestra que entiendes trade-offs.
8. MCP server implementado: vantadb-server --mcp expone VantaDB a Cursor, Windsurf, Antigravity, Claude Code, OpenCode, Cline. Distribución a todos los IDEs de AI tooling simultáneamente. Estratégicamente potente.
Debilidades críticas para facturar
Lo que falta o está roto y BLOQUEA tu capacidad de cobrar USD 5.000 en 4 meses. Ordenado por severidad:
1. 2 estrellas en GitHub: esto NO es un problema técnico; es un problema de distribución. Significa que después de 1.075 commits y 9 adapters publicados, NADIE ha encontrado tu proyecto orgánicamente. Tu SEO es inexistente, tu contenido es inexistente, tu comunidad es inexistente. Show HN es tu primera oportunidad real de exposición.
2. Cero usuarios pagadores: no has validado una sola vez que alguien pagaría por VantaDB. Esto es lo que más le preocupa a un inversor. Antes de buscar capital, necesitas demostrar tracción mínima: USD 1.000-5.000 MRR.
3. Licencia Apache-2.0 sin protección competitiva: cualquier hyperscaler puede tomar tu código y empaquetarlo como servicio sin pagarte. Decisión consciente pendiente (C3): mantén Apache en core + features enterprise en repo separado propietario desde el día uno.
4. Web con claims falsos o no sustentados: tu ROADMAP.md lo documenta como riesgo R8: '50x' vs 40x real, 'SQL support' sin implementar, 'auto-embeddings' sin feature, 'cloud tiers' sin infra. Un comentarista de HN va a señalar esto en el primer comentario. CRÍTICO corregir WEB-02 antes del Show HN (Fase 0 del roadmap).
5. Demo WASM rota: ROADMAP.md lo documenta como riesgo R2: 80/219 tests WASM fallan en Node.js, /demo sin build funcional. Esto BLOQUEA el Show HN — los visitantes que clickeen el link de demo van a ver algo roto y se van. CRÍTICO fix MKT-13 antes del lanzamiento (Fase 0).
6. Backlog de 165 items sin priorización: ROADMAP.md lo documenta como riesgo R5: sin priorización estricta, el backlog es months de trabajo sin foco. CRÍTICO congelar nuevos items hasta reducir a ≤100 (Fase 0). Tu tentación será 'solo una feature más antes de lanzar'; RESISTE. El lanzamiento es más urgente que cualquier feature adicional.
7. Sin entidad legal: no tienes estructura legal para recibir pagos internacionalmente desde VE. Cubierto en C1 y Anexo III. Bloqueante para cobrar.
8. Sin ToS ni Privacy Policy: operar públicamente sin estos documentos es riesgo legal innecesario. Cubierto en C5. Una tarde de trabajo los resuelve.
9. bincode deprecated como dependencia crítica: ROADMAP.md lo documenta como riesgo R3: crate no mantenido desde 2021, toda serialización del engine depende de él. No es urgente para Show HN pero es deuda técnica que un inversor técnico va a notar en due diligence.
10. MSVC linker overflow: ROADMAP.md lo documenta como riesgo R4: no se puede build workspace completo en Windows con MSVC. Bloquea Windows build en CI. CRÍTICO fix DRV-115 (Fase 0) para que los wheels Windows se publiquen correctamente.
Brecha entre código y negocio
El diagnóstico más brutal de todos: VantaDB es un motor técnico serio que aún NO existe como producto comercial. La diferencia entre ambos: un motor técnico es código que funciona; un producto comercial es código que funciona + distribución + proposal de valor clara + canal de cobro + estructura legal + soporte definido + comunidad + tracción pagadora. Tienes el primer 30% (código); te falta el 70% (todo lo demás).
Esto NO es una crítica al trabajo que has hecho — 1.075 commits en 6 meses es productividad excepcional. Es una observación sobre qué necesitas hacer en los próximos 4 meses: dejar de construir código (temporalmente) y empezar a construir negocio. Si ejecutas el plan de 4 meses bien, en enero 2027 tendrás USD 5.000+ de validación comercial que convertirá tu motor técnico en un producto comercial serio.
Recomendación: NO construir más features hasta tener 3 usuarios pagadores
ACCIÓN CRÍTICA
Congela el backlog. NO agregues COMP-031+ ni nuevos items hasta tener 3 usuarios pagadores. Ejecuta solo Fase 0 del ROADMAP (estabilizar CI, fix claims WEB-02, publicar adapters, fix demo WASM, fix DRV-115 MSVC, bump v0.2.0). Todo lo demás (Fases 1-4: COMP-001 a COMP-030, ACID phases, etc.) se posterga hasta enero 2027. La justificación: ninguna feature adicional te va a conseguir los USD 5.000; la distribución y el outreach sí. 6 meses más de features sin distribución = mismo resultado que hoy: 2 estrellas en GitHub.
Esta recomendación va en contra del instinto de todo founder técnico. Tu instinto dice: 'si construyo COMP-001 (SQ8 quantization) o COMP-002 (HNSW persistence), el producto será mejor y más fácil de vender'. Parcialmente cierto, pero: (a) el producto YA es bueno — tienes Recall 100% y 622 QPS que son competitivos; (b) lo que falta NO es producto, es distribución; (c) cada semana que inviertas en features es una semana que NO inviertes en outreach, calls, contenido, design partners. La asimetría: una feature más te puede dar 0-2 nuevos usuarios; una semana de outreach bien ejecutada te puede dar 5-15 conversaciones y 1-3 design partners.
Excepción a la congelación: bugs críticos que bloquean Show HN (R1 CI, R2 WASM demo, R4 MSVC, R8 claims). Esos sí se fix este mes. Todo lo demás (COMP-001 a COMP-030, Fases 1-4 completas del ROADMAP) se posterga a enero 2027.

