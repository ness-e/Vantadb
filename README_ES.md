<div align="center">
  <img src="assets/banner-v3.gif" alt="VantaDB — Motor embebido en Rust para memoria local duradera y recuperación híbrida de vectores.">
</div>

<div align="center">
  <a href="assets/demo.mp4"><img src="assets/demo-poster.png" alt="VantaDB demo — five-stage verified local run: health check, MCP handshake, memory capture, hybrid search and supersession, L2 scene." width="760"></a>
  <br>
  <sub>60 s silent demo (edited pacing of a verified local run) — <a href="assets/demo.mp4">watch MP4</a> · <a href="assets/demo.gif">animated GIF</a> (opt-in motion) · <a href="vhs/demo-transcript.txt">full transcript</a></sub>
</div>

<br>

<div align="left">
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/ci-rust.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/ci-rust.yml?label=Rust+CI" alt="Rust CI"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/docs-gates.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/docs-gates.yml?label=Docs" alt="Docs"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/platform-ops.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/platform-ops.yml?label=Security+Audit" alt="Security Audit"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/nightly.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/nightly.yml?label=Nightly" alt="Nightly"></a>

  <br>

  <a href="https://github.com/ness-e/Vantadb/releases"><img src="https://img.shields.io/github/v/release/ness-e/Vantadb?label=Release&logo=github&logoColor=white&color=FF5500" alt="Release"></a>
  <a href="https://pypi.org/project/vantadb-py/"><img src="https://img.shields.io/pypi/v/vantadb-py?label=pip&logo=python&logoColor=white&color=3775A9" alt="PyPI"></a>
  <a href="https://www.npmjs.com/package/vantadb"><img src="https://img.shields.io/npm/v/vantadb?label=npm&logo=npm&logoColor=white&color=CB3837" alt="npm"></a>

  <br>

  <a href="https://pypi.org/project/vantadb-py/"><img src="https://img.shields.io/badge/Python-3.11%2B-3776AB?logo=python&logoColor=white" alt="Python"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.95.0%2B-000000?logo=rust&logoColor=white" alt="Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-181717" alt="License"></a>

  <br>

  <a href="https://discord.gg/g8nqB3NtXt"><img src="https://img.shields.io/badge/Discord-VantaDB_Community-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://colab.research.google.com/github/ness-e/Vantadb/blob/main/examples/colab/vantadb_quickstart.ipynb"><img src="https://colab.research.google.com/assets/colab-badge.svg" alt="Open in Colab"></a>
</div>

<div align="center">
  <a href="README.md">🇺🇸 English</a>
</div>

VantaDB es el motor de memoria cognitiva embebido y local-first para agentes de IA ("SQLite para agentes"). **Un núcleo de motor, cuatro superficies** — el **motor** duradero (almacenamiento con WAL, recuperación híbrida BM25 + HNSW + RRF y el pipeline de memoria agéntica `vanta-memory` L0→L3: captura → dedup → escenas → persona + dream), la **puerta de agentes** (MCP para IDEs de IA como Claude Code, Cursor, OpenCode), el **estudio** (visor de escritorio) y el **laboratorio** (experimentos acotados) — entregando memoria de agente duradera y gobernada, con recuperación resistente a fallos vía WAL, ciclo de vida unificado (`forget()` con modos Soft, Hard y Certified) y búsqueda híbrida nativa que impulsa flujos de trabajo RAG locales. Un instalador, una CLI; sin necesidad de servicios externos, contenedores o dependencias de red.

---

## Instalación

VantaDB se distribuye como un paquete nativo de Python con wheels precompilados para Windows, macOS y Linux.

```bash
pip install vantadb-py
```

> **Nota:** El nombre de distribución es `vantadb-py`, y el import canónico es
> `import vantadb` (igual que el crate de Rust y el paquete de npm).
> `import vantadb_py` sigue funcionando pero emite un `DeprecationWarning`.
>
> **Nombres:** los nombres canónicos son `Client`, `Record`, `SearchHit`/`Hit`, `ListResult`, `Vector` (el SDK de TypeScript expone además un tipo `Config`). Los métodos de memoria viven en el sub-cliente `db.memory` (`memory.get` / `memory.list` / `memory.delete` / `memory.forget`); la búsqueda híbrida es `db.search(...)`, y la ANN vectorial pura es `db.search_vector(...)`.
>
> **Convención de nombres:** el producto es **VantaDB**; el crate de Rust es `vantadb`, el paquete de PyPI es `vantadb-py`, los paquetes de npm son `vantadb` (TypeScript/WASM) y `vantadb-node` (nativo), y el repositorio de GitHub es `ness-e/Vantadb`. Los tres conectores de lenguaje activos son **TypeScript/WASM** (`vantadb` en npm), **Node nativo** (`vantadb-node` en npm) y **Python** (`vantadb-py` en PyPI); el binding WASM crudo se publica bajo el SDK de TypeScript como `vantadb-wasm`.

Para desarrollo desde el código fuente:

```bash
pip install -e ./vantadb-python
```

Para integración nativa con Rust, añade el crate a tu `Cargo.toml`:

```toml
[dependencies]
vantadb = "0.9"
```

Los binarios `vanta-cli` / `vantadb-server` **no** los instala `pip` — vienen del instalador en una línea o de `cargo install` descritos en [CLI embebida](#cli-embebida).

### Comprueba que funcionó

```bash
vanta-cli --version        # el binario está en PATH y su versión resuelta
vanta-cli config doctor    # comprobaciones de salud y configuración pre-vuelo
vanta-cli status           # diagnóstico de salud y estado del sistema de la base de datos
```

`status` informa sobre la base de datos indicada por `--db` (por defecto `./db`), así que ejecútalo después de crear una o apuntándolo a un directorio existente.

---

## ⚡ Quickstart de 60 Segundos por IDE (Integración MCP)

La puerta MCP se lanza con `vanta-cli server --mcp`, con una ruta `--db` **absoluta**. Esta es la configuración canónica y funciona en el build publicado **0.9.0**:

```bash
vanta-cli server --mcp --db /ruta/absoluta/a/vantadb-data
```

Apunta `--db` a la base de datos que quieres: tu cliente MCP arranca el servidor desde su propio directorio de trabajo, no desde el de tu shell.

> **El perfil va sólo por entorno.** `server --mcp` no tiene flag `--profile` — la superficie de herramientas la selecciona la variable de entorno `VANTADB_MCP_PROFILE` (`brain` | `agent` | `dev` | `memory` | `full`), leída del entorno con el que el cliente arranca el servidor: el objeto `"env"` de abajo, o tu shell:
>
> ```bash
> VANTADB_MCP_PROFILE=brain vanta-cli server --mcp --db /ruta/absoluta/a/vantadb-data
> ```

> **Nota de versión — `brain` requiere >= 0.10.0.** En **0.9.0** el enum de perfiles no incluye `brain`, y la variable se parsea de forma laxa: definir `VANTADB_MCP_PROFILE=brain` ahí no falla — se **ignora en silencio** y aplica el default `agent` (39 herramientas). Deja la variable sin definir en 0.9.0, o actualiza a 0.10.0 para la superficie cognitiva de 16 herramientas.

Añade la entrada a la configuración de tu cliente — Cursor / Windsurf / OpenCode:

<details>
<summary><b>Ver bloque JSON para Cursor / Windsurf / OpenCode</b></summary>

```json
{
  "mcpServers": {
    "vantadb": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "/ruta/absoluta/a/vantadb-data"],
      "env": { "VANTADB_MCP_PROFILE": "brain" }
    }
  }
}
```

</details>

### Comodidad: deja que la CLI escriba la configuración (0.10.0+)

`vanta-cli mcp init` parchea el archivo de configuración de tu cliente, para que no tengas que editar el JSON de arriba a mano:

```bash
vanta-cli mcp init --client claude-code        # claude-code | cursor | windsurf | opencode
vanta-cli mcp init --client cursor --dry-run   # imprime el JSON, no escribe nada
```

| IDE / Cliente | Configuración en 1 Línea (CLI) | Archivo de Configuración que Escribe |
| :--- | :--- | :--- |
| **Claude Code** | `vanta-cli mcp init --client claude-code` | `~/.claude.json` (o el `.mcp.json` del proyecto si ya existe) |
| **Cursor** | `vanta-cli mcp init --client cursor` | `~/.cursor/mcp.json` |
| **Windsurf** | `vanta-cli mcp init --client windsurf` | `~/.codeium/windsurf/mcp_config.json` |
| **OpenCode** | `vanta-cli mcp init --client opencode` | `.opencode/opencode.json` (ámbito de proyecto) |

Añade el global `--db` para registrar la ruta de la base de datos en la configuración generada.

> **Nota de versión — `mcp init` es 0.10.0+.** El build publicado **0.9.0** no tiene ningún subcomando `mcp` (su namespace sólo lleva `mcp-call`), así que `vanta-cli mcp init …` falla ahí como subcomando desconocido. En 0.9.0 usa el bloque JSON de arriba: es la misma configuración, escrita a mano.

---

## Enlaces rápidos

| Necesidad | Empieza aquí |
| :--- | :--- |
| Configurar en 60s en tu IDE | [Quickstart de 60 Segundos](#-quickstart-de-60-segundos-por-ide-integración-mcp) |
| Comparar frente a otros motores | [Comparativa Arquitectónica (David vs. Goliat)](#️-comparativa-arquitectónica-david-vs-goliat) |
| Umbrales honestos de uso | [Cuándo Usar VantaDB](#cuándo-usar-vantadb-y-cuándo-no) |
| Comprender el límite del producto | [Límite del producto](#límite-del-producto--un-producto-cuatro-superficies) |
| Probar el MVP en cinco minutos | [Quickstart de 5 minutos](docs/user/QUICKSTART.md) |
| Instalar vía pip | [Instalación](#instalación) |
| Usar la CLI embebida | [Referencia de CLI](#cli-embebida) |
| Ejecutar como servidor local | [Modo servidor](#modo-servidor-y-demonio-self-healing) |
| Seguir un tutorial | [Tutoriales](docs/user/tutorials/) |
| Ejecutar ejemplos ejecutables | [Demo + Colab](examples/README.md) · [TypeScript](vantadb-ts/examples/) |
| Leer las FAQ | [FAQ](docs/user/FAQ.md) |
| Leer la documentación de arquitectura | [Documentación](#documentación) |
| Contribuir de forma segura | [CONTRIBUTING.md](.github/CONTRIBUTING.md) |
| Reportar una vulnerabilidad | [SECURITY.md](.github/SECURITY.md) |

---

## Quickstart en 5 minutos


Inicializa un almacén de memoria persistente, guarda registros estructurados con vectores y ejecuta recuperación en Python puro (híbrida BM25 + RRF en cuanto pases `text_query=`):

```python
import vantadb

# 1. Abre o crea una base de datos local (cero configuración)
db = vantadb.Client("./vanta_data", memory_limit_bytes=512_000_000)

# 2. Guarda un registro de memoria con payload, metadatos y embedding
record = db.put(
    "agent/main",
    "memory-001",
    "In-process execution minimizes latency for local AI agents.",
    metadata={"category": "architecture", "priority": 1},
    vector=[0.12, 0.88, 0.54],
)

# 3. Recupera el registro exacto por clave
stored = db.memory.get("agent/main", "memory-001")

# 4. Búsqueda vectorial (añade `text_query="..."` para híbrida BM25 + RRF)
hits = db.search("agent/main", query_vector=[0.11, 0.89, 0.55], top_k=5)

# 5. Búsqueda vectorial por lotes (evaluación paralela SIMD multi-consulta)
#    search_batch(vectors, top_k=10) -> list[list[tuple[int, float]]]: una lista
#    por consulta de pares (node_id, score). Devuelve ids y scores, NO registros
#    — sin key/payload. Emparéjalos con db.memory_node_id(ns, key) para mapear.
batch_hits = db.search_batch(
    [
        [0.11, 0.89, 0.55],
        [0.45, 0.22, 0.88],
    ],
    top_k=5,
)

# 6. Telemetría operativa y apagado seguro
caps = db.hardware_profile()
db.flush()
db.close()

print(record)
print(stored)
print(hits)
print(batch_hits)
print(caps)
```

---

## Integraciones

VantaDB incluye ejemplos Python ejecutables que conectan el motor embebido con frameworks populares de memoria / RAG para IA. Cada ejemplo define una clase envolvente ligera sobre el SDK Python estable (`vantadb`) y se ejercita de extremo a extremo por la suite de ejemplo de humo del CI (`ci-fleet.yml`).

### Mem0 — backend de persistencia

Usa VantaDB como backend de almacenamiento para las memorias de [Mem0](https://mem0.ai). [`VantaDBMem0Backend`](examples/python/mem0_integration.py) implementa la interfaz de CRUD/búsqueda de memoria (`add`, `get`, `search`, `update`, `delete`, `get_all`, `delete_all`) sobre un almacén híbrido con ámbito de namespace (`mem0/memories`):

```python
backend = VantaDBMem0Backend(namespace="mem0/memories")
backend.add(
    "User prefers dark mode in all applications",
    user_id="user-001",
    metadata={"category": "preference", "priority": "high"},
)
for r in backend.search("dark mode", user_id="user-001"):
    print(f"  Score: {r['score']:.3f}  Content: {r['content']}")
backend.close()
```

### Semantic Kernel — interfaz de memoria

Usa la recuperación híbrida de VantaDB para la superficie de memoria / contexto del **Microsoft Semantic Kernel**. [`VantaDBSemanticMemory`](examples/python/semantic_kernel_memory.py) expone las operaciones de almacén (`add`, `get`, `search`, `remove`) que usa un entorno aumentado por IA, todo respaldado por un motor embebido sin red:

```python
memory = VantaDBSemanticMemory(collection_name="demo-app")
memory.save_information(
    "User prefers concise technical answers with code examples",
    metadata={"category": "preference", "priority": "high"},
)
for r in memory.retrieve("Semantic Kernel", limit=5):
    print(f"  Relevance: {r['relevance']:.3f}  Text: {r['text'][:80]}...")
memory.close()
```

### DSPy — recuperador

Usa VantaDB como recuperador para los pipelines de [DSPy](https://github.com/stanfordnlp/dspy). [`VantaDBRetriever`](examples/python/dspy_retriever.py) implementa la interfaz recuperadora invocable (`__call__`) para encajar directamente en los pipelines de DSPy, respaldada por búsqueda híbrida de vectores + texto sobre `dspy/documents`:

```python
retriever = VantaDBRetriever(namespace="dspy/documents", k=3)
retriever.add([
    {"id": "doc-001", "text": "VantaDB is an embedded persistent memory and vector retrieval engine for local-first AI applications."},
    {"id": "doc-002", "text": "DSPy is a framework for algorithmically optimizing LM prompts and weights."},
])
for doc in retriever("vector database"):
    print(f"  Score: {doc['score']:.3f}  Text: {doc['text'][:80]}...")
retriever.close()
```

Ejecuta cualquiera de los ejemplos directamente (reflejan los comandos smoke del CI):

```bash
python examples/python/mem0_integration.py
python examples/python/semantic_kernel_memory.py
python examples/python/dspy_retriever.py
```

---

## Capacidades centrales

| Motor | Mecanismo | Detalles |
| :--- | :--- | :--- |
| **Núcleo persistente** | `StorageBackend` + VantaFile + WAL | Fjall (por defecto); RocksDB opt-in (feature Cargo `rocksdb` + `VANTADB_BACKEND=rocksdb`), in-memory vía `VANTADB_BACKEND=memory`. Recuperación automática de fallos mediante Write-Ahead Log con checksums CRC32C. |
| **Búsqueda híbrida** | BM25 + HNSW vía RRF | Fusiona la puntuación léxica y la similitud de vectores usando Reciprocal Rank Fusion. Se enruta automáticamente por el planificador de consultas. |
| **Recuperación vectorial** | HNSW nativo | Similitud del coseno. `M`, `ef_construction` y `ef_search` se ajustan a nivel de la API de Rust (`HnswParams`); la configuración de usuario expone `mmap_hnsw` y `flat_threshold` (`VANTADB_FLAT_THRESHOLD`). Validado en datasets sintéticos de 10 K–100 K. |
| **API de memoria** | Registros `namespace + key` | `put/get/delete/list/search` almacenan payloads UTF-8, metadatos escalares, vectores opcionales, marcas de tiempo, versiones e IDs de nodo deterministas. |
| **Índices estructurados** | Índices derivados por prefijo | Los filtros de igualdad usan índices de metadatos persistidos que pueden reconstruirse desde los registros canónicos. |
| **Aristas de grafo** | Listas de adyacencia locales | Aristas dirigidas con pesos opcionales almacenadas en el modelo de nodo interno. No pretende ser una base de datos de grafos. |
| **Flujos operativos** | Rebuild + JSONL + Métricas | Rebuild de ANN, export/import de memoria, reparación de índice de texto, reparación de índice derivado obsoleto y telemetría de proceso expuesta a través del límite del SDK. |
| **Superficie embebida** | Núcleo en Rust + Bindings PyO3 | Overhead de red cero. Los bindings de Python pasan por un límite estable `src/sdk/`. |

No se requiere clúster, daemon ni servicio externo. VantaDB se ejecuta en-proceso.

---

## Semántica de búsqueda

- El camino de ANN incluido usa **similitud de coseno**.
- `list/search` con ámbito de namespace usan índices derivados de namespace y metadatos escalares, y los registros canónicos siguen siendo la fuente de verdad.
- La **búsqueda híbrida** se soporta de forma nativa. El motor planifica y ejecuta consultas léxicas (BM25) y vectoriales (Coseno), fusionándolas con Reciprocal Rank Fusion (RRF).
- SIFT-1M sigue siendo útil como un escenario de estrés/recuperación mediante el workflow de [Certificación Pesada](https://github.com/ness-e/Vantadb/actions/workflows/certification.yml).

---

## ⚔️ Comparativa Arquitectónica: David vs. Goliat

Cómo se compara VantaDB frente a bases de datos vectoriales tradicionales y frameworks pesados de memoria para agentes:

| Característica / Métrica | VantaDB (v0.9.0+) | Mem0 OSS (`raw` local, §19) | Zep / Graphiti | Letta (MemGPT) | ChromaDB / sqlite-vec |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Arquitectura de Ejecución** | **In-process embebido en Rust (0 dependencias)** | SDK Python + Qdrant embebido / SaaS | Servicio externo + Neo4j / Postgres | Servidor Python de agentes stateful | Python embebido / Extensión C SQLite |
| **Latencia y QPS de Ingesta (§19 h2h)** | **0,65 ms p50 · 243,9 docs/s** (text-only) / **35,7 docs/s** (BGE en caché §23.3) | **550,0 ms p50 · 1,3 docs/s** (embed ONNX local + híbrido) | *No corrido en repo (API key / stack Neo4j — ver §19)* | *No corrido en repo (contrato de loop de agente — ver §19)* | Ver corridas embebidas en [§7 y §24](docs/user/operations/BENCHMARKS.md) |
| **Recall de Evidencia (`recall_all@5`)** | **0,8872** (500q `hybrid_rrf`, §23.3) · 0,7167 (60q text-only, §19) | **0,9333** (60q `raw` local, §19 — *supera a VantaDB 0.7.0 text-only*) | *No corrido en repo* | *No corrido en repo* | Primitivas vector/FTS (sin ciclo de vida de sesión) |
| **Llamadas LLM Obligatorias en Ingesta** | **0 (Cero)** — Compuerta determinista FastGate | 0 en modo `raw` (`infer=False`) · 1+ en modo LLM por defecto | Extracción de grafo con LLM | Razonamiento LLM multi-turno | 0 (Sin deduplicación semántica) |
| **Búsqueda Híbrida Nativa** | **BM25 + HNSW vía RRF** in-process | Semántico + BM25 vía Qdrant | Grafo + Vector vía Neo4j | Búsqueda texto o pgvector | Chroma vector/FTS o SQLite FTS5 (fusión manual) |
| **Durabilidad del Almacenamiento** | **WAL v4 + CRC32C** + txns batch atómicas (ADR-0061) | Qdrant local / Postgres Cloud | WAL de Postgres / Neo4j | Postgres / SQLite | SQLite WAL / Lance / Parquet |
| **Gobernanza / GDPR (Derecho al Olvido)** | **Recibo de Purga Criptográfica** (`forget(mode="certified")`) | Borrado lógico/store | Borrado lógico/grafo | Borrado en cascada (sin atestación) | Borrado manual (sin recibo criptográfico) |
| **Licencia** | **Apache-2.0** (Autoalojado y Local) | Apache-2.0 OSS + Nube gestionada | Apache-2.0 Graphiti + Nube comercial | Apache-2.0 + Nube gestionada | Apache-2.0 / MIT-MPL |

*Cada cifra anterior proviene de arneses reproducibles del propio repositorio sobre hardware declarado (Windows 11, Intel i5-1235U, 32 GB RAM): [`evals/runners/head_to_head.py`](evals/runners/README.md) (§19), [`evals/eval_longmemeval.py`](evals/eval_longmemeval.py) (§23.3) y [`benchmarks/competitive_bench.py`](benchmarks/competitive_bench.py) (§7). Conforme a la Regla 11, los competidores no ejecutados localmente registran su motivo de omisión en lugar de cifras externas no verificadas — ver [BENCHMARKS.md](docs/user/operations/BENCHMARKS.md) y [COMPARISON.md](docs/user/COMPARISON.md).*

### Cuándo Usar VantaDB (y Cuándo No)

Priorizamos la honestidad de ingeniería sobre promesas comerciales:

| Tamaño / Alcance del Conjunto de Datos | Herramienta Recomendada | Razón Arquitectónica |
| :--- | :--- | :--- |
| **< 1,000 fragmentos** | Archivos de texto plano, `grep` o diccionario en RAM | Sobrecarga cero; el escaneo lineal se completa en microsegundos. No necesitas un motor de base de datos. |
| **1,000 – 50,000 fragmentos** | **VantaDB Híbrido (BM25 + HNSW)** | Recuperación híbrida sub-milisegundo sin sobrecarga de red, persistencia determinista a prueba de fallos y deduplicación automática. |
| **50,000 – 500,000 fragmentos** | **VantaDB con GraphRAG + Consolidación L2/L3** | Escenas semánticas, recorrido de grafos relacionales, ventanas temporales bitemporales y decaimiento de memoria que evitan la deriva de contexto sin desbordar la memoria RAM. |
| **> 500,000 fragmentos / Distribuido** | Qdrant, Milvus o ClickHouse | Fragmentación distribuida masiva y escalabilidad horizontal multi-nodo en clústeres de servidores. VantaDB es intencionalmente embebido y local-first. |

---

## Límite del producto — un producto, cuatro superficies

VantaDB es **un producto** que se instala una vez (un instalador → una CLI → un wizard) con **cuatro superficies**:

| Superficie | Qué es | Estado hasta 1.0 |
| :--- | :--- | :--- |
| **Motor** (núcleo) | Memoria embebida: durabilidad con WAL, recuperación vectorial HNSW, BM25 + híbrida (RRF), namespaces, índices de metadatos, export/import — más el **motor de memoria agéntica `vanta-memory` (L0→L3)**: captura → dedup → escenas → persona + consolidación (dream). | **Activa** |
| **Agente** (MCP) | `vantadb-mcp` — la puerta para IDEs de IA y agentes ([guía de configuración](docs/api/MCP.md)). Aquí se mide el North Star: sesiones que combinan put + search. | **Activa** |
| **Estudio** (escritorio) | App Tauri, **reducida a visor** (inspeccionar memoria y sesiones). El resto de su superficie queda congelado. | **Congelado** (visor) |
| **Laboratorio** | Experimentos explícitamente acotados: `vanta-proxy` (gateway LLM — congelado, **sin publicar hasta 1.0.0**), consola web (repo aparte), providers LLM remotos, GraphRAG, extras de IQL. | **Congelado** |

> **MVP = memoria embebida + WAL + vectores/BM25/híbrida + export/import + CLI/Python** — más la capa agéntica (`vanta-memory` L0→L3) como motor diferenciador.

**Fuera del producto hasta 1.0** (lista cerrada): plataforma en la nube/empresa, HA/replicación/clúster, SQL/OLTP/warehouse/series temporales, plugins/marketplace, multimodal, índices ANN alternativos (IVF/DiskANN/ScaNN), RBAC/multi-tenencia, features de gateway del proxy. Ver la [Lista de congelados](docs/user/operations/EXPERIMENTAL_FEATURES.md) para el alcance aprobado por el owner.

*VantaDB es un motor de memoria para agentes — no una base de datos universal multimodelo ni una plataforma en la nube.*

### Continuidad del agente y retención de memoria

VantaDB está diseñado para maximizar la efectividad a largo plazo de los agentes a través de múltiples sesiones. Al capturar turnos conversacionales y eventos de memoria mediante sus capas cognitivas (`vanta-memory` L0→L3), los agentes mantienen contexto durable, preferencias de usuario y antecedentes relevantes entre sesiones sin saturar la ventana de contexto ni perder decisiones pasadas.

### Notas de plataforma

- **Windows**: motor, CLI, embeddings locales, MCP y SDK de Python soportados. Los providers LLM remotos (OpenAI/Ollama/litellm) todavía no compilan en Windows — fix en curso.
- **Linux / macOS / WSL**: soporte completo, incluidos providers remotos.

---

## CLI embebida

Para desarrollo local, depuración o automatización de pipelines sin Python.

### 📥 Instalación en una línea

Selecciona el método más rápido según tu entorno:

#### 1. Binario precompilado (recomendado)

Descarga e instala el binario de la CLI al instante en un solo comando, sin compilación:

- **Linux / macOS / WSL**:

  ```bash
  curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh | sh
  ```

- **Windows (PowerShell)**:

  ```powershell
  irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 | iex
  ```

> **Confianza (Trust):** ambos one-liners usan TLS contra el repo oficial `ness-e/Vantadb`,
> y el script verifica el `.sha256` del payload antes de instalar.
> La verificación es **fail-closed**: si el asset `.sha256` falta, no es un
> SHA-256 válido o no coincide con el payload, el instalador **aborta** con
> exit distinto de cero y no instala nada (`FIND-641` — ver la cabecera `Trust:`
> en `scripts/install.sh` / `scripts/install.ps1`).
> Para verificar manualmente, descarga el script y compara su hash contra el asset
> `.sha256` publicado en el release antes de pasarlo a un shell.
>
> **Qué ocurre después:** el instalador encadena al wizard interactivo de setup
> (`scripts/setup-embeddings.ps1`), que pregunta **qué módulos habilitar** — motor,
> MCP, server, proxy, visor de escritorio, embeddings, providers (cada uno con
> un estado declarado: instalable o congelado; el escritorio es un visor
> congelado).
> Selección por script: `--modules mcp,embeddings` (sh) /
> `-Modules mcp,embeddings` (PowerShell). Omitir con `--no-wizard` (sh) /
> `-NoWizard` (PowerShell). Previsualiza la cadena sin efectos con
> `--dry-run` / `-DryRun`.

#### 2. Vía Cargo (desarrolladores Rust)

Instala y registra `vanta-cli` directamente en tu directorio binario de Cargo:

```bash
cargo install --git https://github.com/ness-e/Vantadb.git --bin vanta-cli
```

> [!IMPORTANT]
> **Requisito del Toolchain C/C++:** Al compilar desde el código fuente o instalar mediante `cargo install`, el sistema requiere un compilador C/C++ (`gcc`, `clang` o MSVC en Windows) en el `PATH`. Esto es imprescindible para compilar `croaring-sys` (C Roaring Bitmaps), el cual impulsa las operaciones de conjuntos de ultra-baja latencia y el filtrado por bitsets de metadatos en VantaDB.

> [!NOTE]
> Fuente vigente: `README.md` § One-Line Installation y `docs/user/QUICKSTART.md` §0
> (instalación en una línea con verificación `.sha256` + wizard `--no-wizard`/`-NoWizard`
> + `--dry-run`/`-DryRun`). Si este bloque difiere, manda la fuente.
>
> Los binarios precompilados de [GitHub Releases](https://github.com/ness-e/Vantadb/releases) (y los scripts de instalación de arriba) ya incluyen la feature del servidor HTTP. Si instalas desde fuente con `cargo install` y necesitas `vanta-cli server --http`, actívala explícitamente:
>
> ```bash
> cargo install --git https://github.com/ness-e/Vantadb.git --bin vanta-cli --features server
> ```

---

### 🚀 Guía de uso

Una vez instalado y añadido a tu `PATH`, puedes usar el comando global `vanta-cli`:

```bash
# Configuración y Diagnóstico de Salud
vanta-cli config show              # Muestra la configuración efectiva de 5 capas
vanta-cli config doctor            # Pre-vuelo: storage, runtime ONNX, locks y memoria
vanta-cli config set port 8081     # Persiste ajustes en vanta.toml o ~/.vanta/config.toml

# Servidor In-Process y Puerta de Agentes MCP
vanta-cli server --http --port 8080 # Inicia el servidor unificado HTTP/REST con Self-Healing
vanta-cli server --mcp             # Inicia el servidor Model Context Protocol (MCP) vía Stdio

# Operaciones de Datos y Grafo de Conocimiento
vanta-cli put --db ./vanta_data --namespace agent/main --key mem-1 --payload "hello"
vanta-cli list --db ./vanta_data --namespace agent/main
vanta-cli export --db ./vanta_data --namespace agent/main --out ./memory.jsonl
vanta-cli rebuild-index --db ./vanta_data
vanta-cli audit-index --db ./vanta_data --namespace agent/main --json --deep
vanta-cli repair-text-index --db ./vanta_data
vanta-cli verify --db ./vanta_data
vanta-cli certificate verify --file ./cert.json --db ./vanta_data
```

*(Si estás desarrollando localmente dentro de este repositorio, también puedes ejecutar directamente con `cargo run --bin vanta-cli -- <comando>`).*

### Autocompletado de shell

Dos caminos complementarios — scripts estáticos para empaquetado y completado dinámico para valores vivos:

```bash
# Script estático (bash | zsh | fish | powershell) — se escribe una vez y se sourcea
vanta-cli completions --shell bash > ~/.local/share/bash-completion/completions/vanta-cli
vanta-cli completions --shell zsh  > ~/.zfunc/_vanta-cli

# Completado dinámico (clap CompleteEnv): el shell llama al binario al pulsar TAB,
# así subcomandos y flags siempre coinciden con la versión instalada. `--namespace`
# y `--key` completan valores vivos de la base resuelta (apertura solo-lectura;
# base vacía, backend bloqueado o `--namespace` ausente devuelven nada, nunca error).
# Re-sourcear al actualizar.
echo 'source <(COMPLETE=bash vanta-cli)' >> ~/.bashrc                     # bash
echo 'COMPLETE=fish vanta-cli | source' >> ~/.config/fish/config.fish    # fish
```

Homebrew instala las completions de bash/zsh/fish automáticamente. El snapshot
`completions/` del repo está verificado contra `src/cli.rs`
(`dev-tools/check_completions.ps1`), así que no puede quedar desactualizado.

---

## Modo Servidor y Demonio Self-Healing

Para exposición a la red o alojamiento de agentes sin bindings de Python, puedes ejecutar el servidor directamente vía `vanta-cli server --http` o mediante el binario independiente `vantadb-server`.

### Capacidades Principales:
- **Runtime Unificado In-Process:** Sirve APIs REST y herramientas MCP de forma nativa sin generar subprocesos externos.
- **Auto-Mantenimiento (Self-Healing):** Un demonio interno en segundo plano audita la actividad mediante `ActivityTracker`. En ventanas de inactividad, ejecuta `vacuum` y reconstrucción de índices HNSW con cancelación cooperativa inmediata si se reanudan las consultas del usuario.
- **Auto-Recuperación de Locks Huérfanos:** Detecta bloqueos stale tras fallos de energía o terminaciones abruptas mediante sondeos de PID activo en el SO (`OpenProcess` en Windows / `kill(pid, 0)` en Unix) y recupera el acceso al almacenamiento.
- **Modo Estricto de Embeddings:** Validación *fail-closed* activa por defecto en modelos de embeddings, impidiendo la degradación sintética silenciosa.

```bash
# Iniciar servidor con puerto y host personalizados
vanta-cli server --http --host 0.0.0.0 --port 8080

# O ejecutar el binario independiente (mismas features, sin el wrapper de la CLI)
./vantadb-server
```

`vantadb-server` no es una descarga aparte: el instalador en una línea lo deja
junto a `vanta-cli` en `~/.vanta/bin`, y desde un checkout del código
`cargo build -p vantadb-server --release` lo produce en
`target/release/vantadb-server`.

**Predeterminados:**

- **Directorio de datos**: crea una carpeta `vantadb_data` en el directorio actual de ejecución.
- **Dirección de bind**: escucha en `127.0.0.1:8080` (por defecto, localhost seguro).

**Exponer a la red:** sobrescribe el host mediante la variable de entorno o flag CLI:

```bash
export VANTADB_HOST=0.0.0.0
./vantadb-server
```

> [!WARNING]
> **Nota de Windows SmartScreen (binario sin firmar):** Al lanzar el binario de Windows (`vantadb-server.exe`), SmartScreen puede mostrar una advertencia de "Editor no reconocido". Esto es esperado porque los binarios de lanzamiento actuales aún no están firmados digitalmente. Sólo ejecuta binarios descargados de los [GitHub Releases](https://github.com/ness-e/Vantadb/releases) oficiales.

---

## Benchmarks y línea base de rendimiento

VantaDB incluye una suite formal de benchmarks nativos de Python para capturar la tasa de ingesta y los perfiles de latencia de consultas bajo cargas sintéticas de un solo hilo.

### Línea base de rendimiento en proceso (10K vectores, 128d, Coseno)

Las líneas base medidas se publican en [docs/user/operations/BENCHMARKS.md](docs/user/operations/BENCHMARKS.md): los resultados certificados del stress protocol Rust (10K–100K, recall, memoria, escalado — §1) y la tabla de operaciones del SDK de Python (`put`, rebuild, HNSW, híbrido — §2, corrida local única 2026-09-30 con entorno documentado). Los números dependen del hardware y del build — regenera localmente con la suite inferior para reproducirlos en tu máquina.

| Métrica | Línea base canónica (BENCHMARKS.md §1 — núcleo Rust 10K×128d, sin PyO3/GIL) |
| :--- | :--- |
| **Búsqueda (HNSW vectorial)** | p50 1,2 ms |
| **Escalado** (10K → 50K) | 4,88x sub-lineal (p50 6,1 ms @50K) |
| **Recall@10** | 0,9560 @50K (Bloque 1) / 0,9980 @10K y @100K (escalado) |

*Fuente: [BENCHMARKS.md §1](docs/user/operations/BENCHMARKS.md) — Stress Protocol en hardware CI con AVX2 (Regla 11: bench + entorno versionados en el repo).* Las latencias de alcance SDK (`put` p50 13,5 ms · HNSW p50 2,4 ms · híbrido RRF p50 5,6 ms — PyO3/GIL, un solo hilo) están publicadas en [§2](docs/user/operations/BENCHMARKS.md), regenerada 2026-09-30 con su entorno documentado; nunca comparar ni restar entre los alcances §1/§2. Regenera localmente con `python benchmarks/vantadb_local_bench.py --size 10000 --dim 128 --queries 1000` (la salida `metricas/benchmarks/vanta_benchmark_report.json` es gitignored — local a la máquina; los números publicados viven en §2 con su entorno). La latencia léxica BM25 no se reclama aquí: en este corpus sintético las consultas de la suite no matchean registros (ver la nota de §2).

### Benchmarks competitivos SIFT-1M (subconjunto 100K) — Fase 2

El motor HNSW de VantaDB se optimizó en la Fase 2 mediante prefetch estático, eliminación del cálculo de raíz cuadrada euclidiana en el recorrido caliente del grafo, cálculo SIMD puro para la similitud del coseno y la **optimización `select_neighbors` O(M²)** (que guarda referencias en caché para eliminar consultas a HashMap durante el bucle de diversidad).

Los resultados de rendimiento certificados en el dataset estándar de SIFT en modo optimizado son:

| Escala (vectores) | Configuración HNSW | Métrica | Tiempo de construcción (Antes) | Tiempo de construcción (Ahora) | Speedup | Latencia de búsqueda p99 | QPS promedio |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **100K** | Balanced Cos | Cosine | 139,4 s | **63,7 s** | **2,18×** | 441,2 µs | 3,636 |
| **100K** | High Recall Cos | Cosine | 390,8 s | **182,2 s** | **2,14×** | 1.231,8 µs | 1,379 |
| **100K** | Balanced L2 | Euclidiana | 191,4 s | **68,4 s** | **2,80×** | 671,4 µs | 3,270 |
| **100K** | High Recall L2 | Euclidiana | 462,2 s | **194,5 s** | **2,37×** | 1.183,6 µs | 1,353 |
| **100K** | High Recall L2 Mmap | Euclidiana Mmap | 411,2 s | **189,8 s** | **2,16×** | 1.094,8 µs | 1,438 |

*Hardware de certificación: AMD Ryzen 12-Core @ 3,5 GHz, compilado con `-C target-cpu=native`.*

*Fuente: [docs/user/operations/BENCHMARKS.md §5](docs/user/operations/BENCHMARKS.md) — "Impact of Loop and HNSW Distance Optimization (Phase 2)" (2026-07-21). Para la comparativa head-to-head contra LanceDB/ChromaDB/Qdrant (2026-10-30) ver [§7](docs/user/operations/BENCHMARKS.md).*

<p align="center">
  <img src="assets/benchmark-sift1m.svg" alt="Aceleración de construcción HNSW SIFT1M — Fase 1 vs Fase 2 (2,14×–2,80×)" width="760">
</p>

### Certificación de Recuperación de Evidencia en LongMemEval-S (500 preguntas, 0 llamadas LLM)

Medido sobre el split completo `xiaowu0162/longmemeval-cleaned` (500 preguntas = 470 no-abstención + 30 abstención, 23 867 sesiones ingeridas, embeddings locales `BAAI/bge-small-en-v1.5` 384d vía FastEmbed ONNX, `llm_tokens_consumed = 0`):

| Modo de ablación | Rol | `recall_all@5` | `recall_any@5` | Latencia de búsqueda (p50) | Gate (`>= 0.85`) |
| :--- | :--- | :---: | :---: | :---: | :---: |
| **`hybrid_rrf`** | **Híbrido nativo certificado (`HNSW + BM25 + RRF`)** | **0,8872** | **0,9787** | 33,79 ms | **PASS** |
| `vector_only` | Brazo denso HNSW (`query_embed` BGE) | **0,8830** | 0,9660 | 37,00 ms | **PASS** |
| `bm25_only` | Brazo léxico BM25 (sin embeddings) | 0,8000 | 0,9596 | 5,73 ms | Línea base (`< 0.85`) |
| `hybrid_graphrag` | Experimento de expansión Python en el arnés | 0,8489 | 0,9340 | 38,18 ms | Experimental |

*Fuente y reproducción: [docs/user/operations/BENCHMARKS.md §23.3](docs/user/operations/BENCHMARKS.md) y [`evals/results/longmemeval_ablation_all_fixed.json`](evals/results/longmemeval_ablation_all_fixed.json) (`python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings --ablation hybrid_rrf`). Nota de alcance: mide recuperación determinista de evidencia a nivel de sesión (`answer_session_ids` en top-5, 0 tokens LLM) — no es directamente comparable con leaderboards QA end-to-end evaluados con juez LLM.*

### Ejecutar la suite de benchmarks local

Para medir la línea base de rendimiento en tu hardware local:

1. **Instala los bindings Python en tu entorno activo:**

```bash
pip install maturin
maturin develop --release --manifest-path vantadb-python/Cargo.toml
```

2. **Ejecuta el script de benchmark:**

```bash
python benchmarks/vantadb_local_bench.py --size 10000 --dim 128 --queries 1000
```

Los resultados se imprimen en la consola y se escriben en `metricas/benchmarks/vanta_benchmark_report.json` (gitignored, local a la máquina — el registro publicado vive en [BENCHMARKS.md §2](docs/user/operations/BENCHMARKS.md)).

---

## Documentación

| Recurso | Descripción |
| :--- | :--- |
| [Arquitectura](docs/dev/architecture/ARCHITECTURE.md) | Motor central, modelo de durabilidad, mecanismos de recuperación y límites del SDK. |
| [Protocolo de Mutaciones y Recuperación](docs/dev/architecture/MUTATION_RECOVERY_PROTOCOL.md) | Orden canónico de mutaciones y comportamiento de recuperación del WAL. |
| [Diseño del índice de texto](docs/dev/architecture/TEXT_INDEX_DESIGN.md) | BM25, posiciones de frases, reparación del índice derivado y límites de la Recuperación Híbrida v1. |
| [Operaciones y Configuración](docs/user/operations/CONFIGURATION.md) | Parámetros en tiempo de ejecución y configuración del envoltorio del servidor. |
| [Telemetría de memoria](docs/user/operations/MEMORY_TELEMETRY.md) | Contrato de métricas de memoria del proceso y guía de interpretación. |
| [Estado del SDK Python](docs/api/PYTHON_SDK.md) | Límite estable, superficie de bindings actual y política de distribución. |
| [Política de release de Python](docs/user/operations/PYTHON_RELEASE_POLICY.md) | TestPyPI, publicación en producción, firmado, activos de release y rollback. |
| [Puerta de fiabilidad](docs/user/operations/RELIABILITY_GATE.md) | Políticas de estabilidad de memoria RSS, inyección de caos y durabilidad del WAL. |
| [Funcionalidades experimentales](docs/user/operations/EXPERIMENTAL_FEATURES.md) | Clasificación de superficie de producción, opcional, experimental y diferida. |
| [Benchmarks](docs/user/operations/BENCHMARKS.md) | Metodología y resultados del benchmark de rendimiento. |
| [Changelog](CHANGELOG.md) | Historial de versiones y notas de lanzamiento. |

---

## Contribución y Seguridad

- Las contribuciones deben seguir [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md).

---

## Licencia

VantaDB se distribuye bajo la **Licencia Apache 2.0**. Consulta [LICENSE](LICENSE) para más detalles.
