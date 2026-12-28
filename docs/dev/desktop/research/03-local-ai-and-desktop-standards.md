---
title: Local AI Desktop Apps — IA, UX and Desktop Engineering Standards (2026)
kind: research
status: active
description: "Teardown of 20+ local-first AI/RAG/memory desktop apps (IA, ingestion UX, retrieval explainability, memory management, local server exposure) plus desktop engineering standards for Tauri v2: windows, updates, signing, performance budgets, a11y, theming, motion, keyboard."
tags: [research, desktop, tauri, ux, information-architecture, rag, memory, accessibility]
---

# Local AI Desktop Apps — IA, UX and Desktop Engineering Standards (2026)

Research input for the **Vanta Studio** redesign — a Tauri v2 desktop app shipping an
embedded vector + graph + full-text memory engine for AI agents.

**Method.** Vendor docs and changelogs were read directly where available (LM Studio 0.4.0
release notes, AnythingLLM docs, RAGFlow 0.21 blog, Graphiti README, Jan/Reor READMEs, Tauri v2
docs). Behaviour that is not documented is marked **(inferred)** and derived from public
screenshots, issue threads and first-hand use. Complaint sourcing is Reddit/HN/GitHub issue text
and is quoted as *user-reported*, not as verified defect counts. Where a number is a
recommendation rather than a measurement, it is stated as a budget, not a fact.

Confidence markers used inline: **[D]** documented, **[O]** observed/inferred from product
behaviour, **[R]** recommendation from this research.

---

# PART A — Target products

## A.1 LM Studio

The reference implementation for "model manager + local server + chat" in one window. 0.4.0
(Jan 2026) split the product into a GUI and a headless daemon (`llmster`) — an architectural
decision every serious local-AI desktop app is now converging on.

**Navigation model.** Two-level: a persistent left rail (`Chat`, `Developer`, `My Models`,
`Discover`) plus a top-of-content segmented control; the primary navigation position is
user-configurable between `top` and `left` (Build 13). Chats are **tabs inside a pane**, capped at
one tab per pane, with **Split View** for two panes side by side; drag a tab to a half of the
window to split. Dismiss the model picker with `Cmd/Ctrl+L`; global model **search** is
`Cmd/Ctrl+Shift+M`, as a resizable modal that remembers its size across restarts. On narrow
windows the right sidebar degrades to an ephemeral overlay rather than collapsing to icons.

*Lesson:* they do not use a three-column fixed layout. They use **rail + pane(s) + ephemeral
inspector**, and the inspector becomes an overlay under width pressure. This is the single most
transferable IA decision in the whole survey.

**Model / provider management.** `My Models` is a *table*, not cards: right-click a column header
to show/hide columns; `Capabilities` and `Format` columns are first-class; selection state is
visible per row. Downloads get a dedicated panel with per-file progress and the ability to
download **additional quantisations of an already-downloaded model** (a bug fixed in Build 16
shows this mattered). Disk usage is implicit in the model table; empty folders left by cancelled
downloads were a tracked bug. Load parameters live in a **model loader dialog** (context length,
GPU offload, `n_cpu_moe` slider, `n_parallel` / Max Concurrent Predictions, Unified KV Cache),
with a "resolve conflicts" dialog when a saved preset disagrees with current settings. Hardware
detection gets its own **Hardware settings page** with a GPU section; `lms runtime survey` prints
GPUs from the CLI. Runtime updates are a separate **Runtime page** with release-notes viewer.

**Local server / MCP / API exposure.** `Developer` tab contains: server start/stop, port, "serve
on local network", just-in-time model loading, live per-model processing status (prompt-processing
% → token generation count), an in-app API reference, and a **permission-key** system (generate
keys scoped to which MCP permissions a client may use). Endpoints: OpenAI-compatible
`/api/v1`, plus a **stateful** `/v1/chat` that returns a `response_id` you continue with
`previous_response_id`, and `/v1/responses`. Every integration block offers a **copy-as-cURL**
button (with a bug fixed for embedding models — evidence the affordance is used constantly).

**Settings surface.** Settings is a separate window with sections: General, Chat, Developer,
Hardware, Server, Developer-mode toggle. Developer Mode collapses three previous "user modes"
into one reveal-all switch. Notably there is *no* theme section of consequence — they ship one
theme and do it well.

**Notable interactions.** Tray icon (experimental on macOS, added Build 13), `Cmd/Ctrl+N` new
chat, `Cmd/Ctrl+Shift+Option/Alt+D` clear chat with confirmation, chat export to PDF/Markdown/
text, `Cmd/Ctrl+L` model picker, `Cmd/Ctrl+Shift+M` model search, release notes in their own tab
after an update, in-app docs as a browsable sidebar.

**What users complain about.** *"LMStudio has functionality strewn throughout the interface.
settings can be overridden by global settings. the UI makes [it hard]…"* (r/LocalLLM). Concretely
recurring themes:

1. **Two competing sources of truth for settings** (global vs per-chat preset), resolved by a
   modal conflict dialog — a patch over an IA problem.
2. **UI transition/blur effects looping**, making text unreadable (issue #1536) — decorative
   motion in a data-dense tool is a liability.
3. **Whole-system sluggishness while a model runs** (issue #2090) and GUI failing to launch at
   all (issue #1702).
4. RAG is the weak leg: *"for the life of me I can't get it to read any documents"* — the model
   manager is excellent, the document/memory side is an afterthought.
5. Users perceive the product as pivoting to an agent (Bionic), away from the core
   local-model-serving job (r/LocalLLaMA thread "Is LM Studio abandoning their core product?").

Sources: <https://lmstudio.ai/blog/0.4.0>, <https://lmstudio.ai/changelog>,
<https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1536>,
<https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/2090>,
<https://www.reddit.com/r/LocalLLM/comments/1v07bcb/painpoints_with_lm_studio_or_similar_local_llm_app/>

---

## A.2 AnythingLLM Desktop

The best-documented RAG mental model in any desktop app, and the clearest example of a namespace
model that is *almost* right.

**Navigation model.** `Workspace` is the top container and is presented as a slug-like entity in a
sidebar; inside a workspace you have **threads**. Threads are not workspaces: an uploaded document
in a thread is **thread-scoped**, and only persists if embedded into the workspace. This
thread-vs-workspace distinction is the clearest articulation in the market of the difference
between *ephemeral context* and *durable memory* — and it is also the source of most confusion,
because users routinely expect an upload to persist.

**Ingestion.** Drag-and-drop into the chat window or the `+` on the prompt bar. Two modes, exposed
with an explicit comparison:

- **Attach** — full text into context. Best answers, highest cost, limited by the window.
- **RAG** — chunk + embed + retrieve.

The product is opinionated enough to *interrupt* you: on context overflow it offers `Cancel` /
`Continue Anyway` (with a warning that content will be silently pruned) / `Embed`. The `+` badge
shows attached-document count and context-window consumption on hover. Chunk size and overlap are
**global** embedder settings; reranking, max context snippets and similarity threshold are
**per-workspace*. Document **pinning** forces full-text insertion and excludes the doc from RAG.

**Vector DB selection.** Global per instance, not per workspace. Local options (LanceDB default,
Chroma, Milvus) or cloud (Pinecone, Qdrant, Weaviate, Astra, Zilliz). There are open issues asking
to manage/attach vector databases per workspace
(<https://github.com/Mintplex-Labs/anything-llm/issues/4967>) and users asking how to share one
vector DB across workspaces — i.e. the namespace model leaks.

**Tuning UX worth copying.** The docs are honest about failure: *"This setting is likely the cause
of the issue you are having"* next to the similarity threshold, with a recommended
`No Restriction` fallback and an explanation that defaults are `20%`, that scores depend on the
embedder (default `all-MiniLM-L6-v2`), on vector density, and on query vagueness. Reranking is
documented as costing **+100–500 ms**. Max context snippets guidance is **4–6** for most models.
This is exactly the kind of "explain the knob, give a default, tell me when to turn it off" copy
that retrieval playgrounds need.

**Also present.** Agents with built-in skills (RAG search, web browse/scrape, file system, SQL,
Gmail/Calendar/Outlook, scheduled jobs), custom skills via `plugin.json` + `handler.js`, MCP
(desktop + Docker), Agent Flows (node canvas), Model Router, deep links
(`anythingllm://`), embedded chat widgets, a "Memories & Personalization" feature, and per-feature
keyboard shortcut docs.

**What users complain about.** The single biggest: *the LLM does not use my documents*. Root
causes documented by the vendor are threshold filtering, too few snippets, and query vagueness —
which is a **UX failure, not a retrieval failure**: the app gave no per-query explanation of what
was filtered. Second: workspace/vector-DB coupling (one DB, many workspaces, no per-workspace
indexing control). Third: agents silently not working with a given local server.

Sources: <https://docs.anythingllm.com/chatting-with-documents/introduction>,
<https://docs.anythingllm.com/setup/embedder-configuration/text-splitting>,
<https://docs.anythingllm.com/features/vector-databases>,
<https://docs.anythingllm.com/installation-desktop/deep-links>

---

## A.3 Jan (jan.ai)

The most credible *open-source* Tauri desktop AI app, and a cautionary tale about architecture
churn.

**Navigation.** Left sidebar: `Assistants`, `Hub` (model downloads), `Threads`, `Settings`;
assistant is the primary object, thread secondary. Local server at **`localhost:1337`**
OpenAI-compatible; MCP support; cloud providers (OpenAI, Anthropic, Mistral, Groq, MiniMax…)
alongside local engines. Distribution via direct download **and** Microsoft Store and Flathub —
a packaging decision worth noting, since store distribution changes your updater story entirely.

**Engineering.** Tauri + Rust engine plugins (`tauri-plugin-llamacpp`), engine variants selected
at build time by token (`cpu`, `vulkan`, `metal`, `cuda12`, `cuda13`, `hip`/`rocm`). Their README
documents a real-world build hazard we should internalise: Windows `MAX_PATH` (260 chars) breaking
`nvcc`, worked around by relocating the build tree to `%LOCALAPPDATA%\jan-engine`. Also documents
hardware tiers honestly: 8 GB RAM → 3B, 16 GB → 7B, 32 GB → 13B.

**Weakness.** Jan has rewritten its extension/core architecture several times, and the user-visible
symptom is feature regressions and a UI that lags LM Studio in polish. Assistants are a good
primitive but the app never developed a credible **knowledge** story — no first-class knowledge
base, no chunk inspector, no retrieval explanation.

Sources: <https://github.com/janhq/jan>, <https://jan.ai/changelog>, <https://jan.ai/docs/desktop>

---

## A.4 Msty, Cherry Studio, Chatbox, Open WebUI, LibreChat

| Product | Shell | Primary object | Knowledge UX | Differentiator | Weakness |
|---|---|---|---|---|---|
| **Msty** | Electron | Workspace → "Knowledge Stack" | Stack = folder of docs, attached wholesale; no chunk inspector | **Side-by-side model comparison** on identical prompt; local+cloud in one thread; split chats | Opaque retrieval; stacks are coarse; paid tiers gate basics |
| **Cherry Studio** | Electron | Assistant / Agent | Multiple knowledge bases, per-KB embedding model | Breadth: multi-provider, agents, images, translation, mini-apps, MCP | Feature sprawl; settings density; inconsistent polish across modules |
| **Chatbox** | Electron/Tauri | Chat | Light file attach, no real RAG pipeline | Simplicity, artifacts, cross-platform, BYO-key | Not a knowledge tool; no memory model |
| **Open WebUI** | Self-hosted web | Knowledge base + Model + Workspace | **Best citations in class**: inline numbered citations, clickable to source, per-KB chunk size/overlap, folder tree, in-place preview | Pipelines/Tools/Functions plugin system, RBAC, multi-user | Server install burden; no true desktop shell; heavy |
| **LibreChat** | Self-hosted web | Conversation + Preset + Agent | File search via hosted vector store | Presets as shareable config, agents, code interpreter | Not local-first; weak offline story |

**The pattern.** The desktop apps with the widest feature sets (Cherry, Msty) have the *weakest*
retrieval transparency; the products with the best retrieval transparency (Open WebUI, RAGFlow)
are server apps with poor desktop craft. **Nobody owns both.** That is Vanta Studio's opening.

Sources: <https://msty.ai/>, <https://github.com/cherryhq/cherry-studio>,
<https://docs.openwebui.com/features/workspace/knowledge/>,
<https://github.com/open-webui/open-webui/discussions/20829>

---

## A.5 Ollama + its ecosystem

Ollama is the *runtime* standard, not a UI standard. `ollama run <model>` pulls and runs;
`Modelfile` is the packaging format (FROM, PARAMETER, TEMPLATE, SYSTEM); `/api/tags`,
`/api/ps`, `/api/show`, `/api/pull` with streamed progress; `OLLAMA_HOST` / `OLLAMA_MODELS` env
vars for network exposure and storage location; `ollama ps` shows loaded models and *when they
will unload* (keep-alive). The menubar/tray app is deliberately thin.

**What the ecosystem teaches.**

1. **A local runtime is a service, not a window.** Every app in this survey that succeeded at
   local models did so by treating the model server as a separate, restartable process with a
   documented HTTP surface.
2. **Pulling a model needs a resumable, pausable, per-layer progress UI.** Ollama's CLI stream
   (`pulling manifest`, `pulling <digest>: 45%`) is ugly but *truthful*; GUI apps that show a
   single fake percentage are consistently criticised.
3. **`keep-alive` / model unloading is a first-class user concern** — it is the local equivalent
   of a cloud cost meter, and most GUIs hide it.

---

## A.6 RAGFlow and Dify — knowledge-base and chunk UX

These two are the deepest sources for **ingestion and chunk-level UX**, which is exactly where
desktop AI apps are weakest.

**RAGFlow's model.**

- `Knowledge Base` → `Document` → `Chunk` is the object hierarchy. A chunk is explicitly
  documented as "the basic knowledge unit… the primary object used by RAGFlow".
- **Chunk templates per document type** (general, Q&A, paper, book, laws, manual, table, resume,
  picture…). You pick the template that matches the artefact, not a global chunk size.
- **Visual chunk editor**: parse, then inspect chunks as rendered cards with per-chunk
  enable/disable, edit, add-keyword, add-question, and a preview of the source region. You can
  re-parse with different settings and compare.
- **DeepDoc**: layout-aware parsing + OCR + table extraction, not naive text splitting.
- **Ingestion Pipeline (0.21.0)**: an orchestrated DAG on the agent canvas — Parser → Chunker →
  Transformer (summary, keywords, questions, metadata via LLM) → Indexer. Crucially it
  **decouples upload from cleansing**, supports batch execution of GraphRAG/RAPTOR (previously
  every new document triggered a full recompute), and is **fully observable**: complete
  processing logs per file.
- **Long-Context RAG / TOC extraction**: at index time the LLM attaches chapter/section context
  to each chunk; at retrieval time a matching chunk is expanded using the document's table of
  contents to repair fragmentation. Beta, but the idea — *chunks carry their location in a
  hierarchy* — is the right fix for the semantic-gap problem and it is cheap compared to GraphRAG.
- **Search settings page**: choice of knowledge sources, chunk metadata display toggle, similarity
  threshold, keyword-weight vs vector-weight sliders, rerank model, "show chunk metadata".

**Dify's model.** Knowledge → documents → chunk settings at KB level with **parent-child
chunking** and **Q&A mode**; metadata with filters; a **hit-testing / retrieval test** panel that
shows exactly which chunks come back for a query with scores; annotation replies for canned
answers.

**Transferable rules.**

1. **Every chunk must be inspectable, editable, individually disable-able** — and edits must be
   able to trigger re-embed of *that chunk only*.
2. **Chunking is a per-corpus decision, not a per-app setting.**
3. **Show the parse, not just the result**: a document's processing log is a feature, not debug
   output.
4. **A retrieval test panel with visible scores and the filter that removed a chunk** is the
   single highest-trust feature in the entire RAG category.

Sources: <https://ragflow.io/blog/ragflow-0.21.0-ingestion-pipeline-long-context-rag-and-admin-cli>,
<https://ragflow.io/docs/search_settings>, <https://ragflow.io/docs/glossary>

---

## A.7 Khoj, Reor, Pieces, Mem0/OpenMemory, Zep+Graphiti

### Khoj
Agents with custom knowledge + persona + tools; indexes Markdown/PDF/Word/Notion/org-mode;
accessible from browser, Obsidian, Emacs, desktop, phone, WhatsApp. Search exposes **query
filters** ("limit entries to…") and natural-language search over the corpus. The lesson: **one
index, many surfaces** — the desktop app is a view onto a shared index, not the owner of it.

Sources: <https://github.com/khoj-ai/khoj>, <https://docs.khoj.dev/features/search>

### Reor
Electron + LanceDB + Ollama/Transformers.js, AGPL. The cleanest statement of the
"AI-native notes" thesis:

> "One way to think about Reor is as a RAG app with two generators: the LLM and the human. In Q&A
> mode, the LLM is fed retrieved context… Similarly, in editor mode, the human can toggle the
> sidebar to reveal related notes 'retrieved' from the corpus."

That is the key IA insight for Vanta Studio: **retrieval is not a chat feature, it is a sidebar
available in the editor.** Related-note suggestions and Q&A share one retrieval path.

Constraints, honestly documented: a **single directory** chosen on first boot; import is "copy
markdown files in"; frontmatter "may not parse correctly"; no integrations. Their weakness is our
opportunity — ingestion and schema-aware parsing.

Sources: <https://github.com/reorproject/reor>, <https://news.ycombinator.com/item?id=39372159>

### Pieces for Developers
Passive capture of work across desktop apps → long-term memory → searchable timeline; on-device
storage; screenshot/OCR; "resume where you left off". The lesson is **automatic capture with a
review surface**, plus the fact that users tolerate capture only if there is a visible, editable
memory store and a clear "what did it see" log. Their weakness: capture without provenance is
creepy; the product leans hard on "on-device" as the trust answer.

Sources: <https://pieces.app/>, <https://github.com/pieces-app/pro_tips>

### Mem0 / OpenMemory
Memory as CRUD + MCP. OpenMemory MCP ships a **local dashboard at `localhost:3000`** where you
browse, add, delete memories and grant/revoke **per-client access**; storage local (SQLite);
categories; MCP server so multiple agents share one memory. The transferable pattern: **memory is
a first-class object with its own admin UI and per-client permission grants**, not a chat side
effect.

Sources: <https://github.com/mem0ai/mem0>,
<https://mem0.ai/library/coding-agents/how-to-make-your-clients-more-context-aware-with-openmemory-mcp>

### Zep / Graphiti — the temporal model
The most important architecture in this survey for a *graph* engine.

Components: **Entities** (nodes with evolving summaries), **Facts/Relationships** (edges as
triplets with **temporal validity windows** — `valid_at`, `invalid_at`), **Episodes** (raw ingested
data = provenance; every derived fact traces back), **Custom Types** (ontology via Pydantic).

Properties: *bi-temporal* tracking (when a fact was true in the world vs. when we learned it),
**automatic fact invalidation** when a contradicting fact arrives, incremental updates without
graph recomputation, and **hybrid retrieval = semantic + keyword (BM25) + graph traversal**. Explicit
design goal: "track what's true now and what was true before."

**UX consequences to design for, and nobody in the desktop market has built yet:**

- Every edge needs a **"valid from / until"** affordance and a **superseded-by** link.
- A **"what changed" timeline** per entity (`Kendra: Adidas → Nike, 2026-03-04`).
- A **contradiction review queue**: new fact invalidates old fact → show a diff and let the user
  accept/reject. This is the memory analogue of AnythingLLM's threshold problem, solved by review
  instead of a slider.
- **Episode provenance** must be one click from any node: "why do you believe this?" →
  the raw document + the extraction that produced it.

Sources: <https://github.com/getzep/graphiti>, <https://arxiv.org/abs/2501.13956>,
<https://www.getzep.com/ai-agents/temporal-knowledge-graph/>

---

## A.8 Obsidian (local-first knowledge base)

**Model.** A **vault is a folder** — no import, no database, no lock-in, sync is file sync. This
single decision is why the plugin ecosystem exists and why the app survives. Core plugins ship
with the app (graph, canvas, daily notes, backlinks, outline, workspaces, templates, command
palette, quick switcher); community plugins are arbitrary JS with full DOM access.

**Graph view.** Global and **local** graph (focused on current note, configurable depth). Filters
by search query, tags, attachments, orphans; **groups** colour nodes by query; force-directed
layout with a display/animate toggle. Canvas is a separate infinite whiteboard with cards, notes,
web embeds and edges.

**Performance reality.** There is **no hard node limit**, and the official position is that
"performance of graph view degrades with the number of notes… this is not a bug but a current
limitation". Users report ~39k–65k files still usable for *file operations* but graph view and
Dataview becoming impractical. The community workaround is universally **local graph instead of
global**.

**Transferable rules for our graph canvas:**

1. Never render the whole corpus by default. Default to a **neighbourhood** (1–2 hops around a
   focus node) with an explicit "expand" affordance.
2. Provide **filters as first-class controls** (by type, tag, confidence, validity window, source).
3. A force-directed layout is a *view*, not a *layout engine* — persist pinned positions or the
   user will lose their mental map on every re-layout.
4. Global graph is a **marketing screenshot**; local graph is the **working tool**.

Sources: <https://obsidian.md/help/plugins/graph>,
<https://forum.obsidian.md/t/obsidian-graph-view-doesnt-work-for-a-large-vault/106287>,
<https://www.reddit.com/r/ObsidianMD/comments/soyr4p/39000_file_graph_view_testing_the_limits_of/>

---

## A.9 Cursor, Windsurf, Claude Desktop, ChatGPT desktop — memory & settings benchmarks

**Cursor.** Context model: `Rules` (`.cursor/rules/*.mdc`, scoped by glob), `AGENTS.md`, and
`@`-mentions for files/folders/docs/web. **Memories** exist as an auto-generated, user-editable
list in Settings — but the widely reported reality is that *"Cursor doesn't remember past chats"*;
a new agent chat starts from prompt + codebase + rules. Settings is a **modal with a left nav of
~15 dense sections** and no search. MCP is configured per-server in a JSON/UI hybrid.

The complaint pattern is the important part: users do not trust a memory they cannot read, and
they do not trust rules they cannot scope. Community solutions are all the same shape — a
`HANDOFF.md` / memory-bank file in the repo, i.e. **explicit, greppable, diffable memory beats
implicit memory.** That is a direct design instruction for a memory engine: expose memory as
**files/records you can open in a text editor**.

Sources: <https://blog.memoryplugin.com/cursor-memory/>, <https://forum.cursor.com/t/how-are-people-handling-context-across-different-ai-coding-tools/159891>

**Claude Desktop.** For two years the MCP story was *"edit `claude_desktop_config.json` and
restart the app"* — a JSON file with absolute paths, no validation, no error surface, and a hard
restart. The 2025+ Connectors/Directory UI is the correction. **The lesson is worth more than any
feature list: JSON-config-then-restart is an anti-pattern. Any MCP/server configuration must be a
form with live validation, a "test connection" button, and a generated, copyable snippet for
other clients.**

**ChatGPT desktop.** Global hotkey launcher (`Option+Space` on macOS) opening a companion window
over any app, plus screen/context awareness. The lesson: **a desktop AI app's most valuable
surface is a summonable overlay**, not the main window. For a memory engine, the overlay is where
"recall" happens.

**Windsurf.** Cascade with implicit "memories" learned from the session, visible in a panel with
delete; the recurring complaint is the same as Cursor's — non-deterministic recall with no
explanation of why a memory was or wasn't used.

---

## A.10 Raycast, Alfred, Warp — command palette and native polish

**Raycast.** Root Search is the app; everything else is a command. Structure: `Search Bar` →
result list → **Actions panel (`Cmd+K`)** → argument form. Commands get **hotkeys** and
**aliases**; extensions are store-distributed. Clipboard history, snippets, quicklinks, window
management, AI commands. Keyboard-first means: `↑/↓` move, `↵` primary action, `Cmd+↵` secondary,
`Tab` into arguments, `Esc` back one level (never close the whole window from a sub-view), `⌘,`
settings.

**Alfred.** Keyword-triggered workflows (`keyword query`), file actions, fallback searches chained
in priority order. Lesson: **the palette is a router** — if the local index has no answer, chain to
web search, calculator, or the filesystem, and *tell the user which source answered*.

**Warp.** Blocks (command + output + metadata as one unit), command palette, themes, AI inline.
Lesson: **output is a structured object with metadata attached, not a text blob.** For Vanta
Studio: a retrieval result is a block — chunk + score + source + filters applied + latency.

**Concrete palette spec (distilled):**

- Opens in **< 100 ms** with focus already in the input; results are the *last* state, never a
  spinner.
- Fuzzy match on title + aliases + keywords; **recents first**, then frequency, then fuzzy score.
- Grouped sections with sticky headers; max ~9 visible rows before scroll; row height 32–36 px.
- Every row has a **right-aligned shortcut hint** and a secondary action on `Cmd+K`.
- Modes are entered by prefix (`>` commands, `@` entities, `#` tags, `/` saved queries), shown as
  a removable chip in the field — this is how you avoid mode-switching UI.
- Empty query shows: recent items, suggested commands, and **what is indexed** ("4,812 chunks ·
  last sync 2 min ago").

Sources: <https://manual.raycast.com/search-bar>, <https://manual.raycast.com/keyboard-shortcuts>,
<https://manual.raycast.com/settings>

---

## A.11 Cross-cutting synthesis

### Navigation models observed

| Model | Products | When it works | When it breaks |
|---|---|---|---|
| **Rail + panes + inspector** | LM Studio, Cherry | Chat-centric apps with parallel work | Rail items exceed ~7 |
| **Workspace → thread** | AnythingLLM, LibreChat, Msty | Multi-tenant corpora | Users can't tell if a doc is workspace- or thread-scoped |
| **Vault/folder as truth** | Obsidian, Reor | Local-first, plugin ecosystems | No schema, import pain |
| **Assistant/agent as primary** | Jan, Khoj, Cherry | Persona-driven work | Knowledge gets orphaned from agents |
| **Command-first** | Raycast, Warp, Khoj | Power users, large corpora | Discoverability for new users |
| **Knowledge-base as primary** | RAGFlow, Dify, Open WebUI | RAG as the product | Chat becomes secondary and feels bolted on |

**Conclusion for Vanta Studio.** The correct spine for a *memory engine* product is
**Space (namespace) → Entity/Document → Chunk/Fact**, with **Chat as a peer view, not the root**,
and a **palette + overlay** as the fast path. Chat-first IA makes the memory engine invisible,
which is precisely the failure of LM Studio and Cursor.

### Ingestion pipeline capabilities matrix

| Capability | LM Studio | AnythingLLM | Jan | Cherry | Open WebUI | RAGFlow | Obsidian | **Required?** |
|---|---|---|---|---|---|---|---|---|
| Drag-drop files | ✗ | ✓ | ✗ | ✓ | ✓ | ✓ | ✓ | **Yes** |
| Folder watch / live sync | ✗ | beta | ✗ | ✗ | ✗ | ✓ | ✓ (native) | **Yes** |
| Layout-aware parse (PDF tables/OCR) | ✗ | ✗ | ✗ | partial | ✗ | ✓ DeepDoc | ✗ | **Yes** |
| Visible chunk list | ✗ | ✗ | ✗ | partial | partial | ✓ | n/a | **Yes** |
| Edit a chunk + re-embed only that chunk | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | n/a | **Yes** |
| Per-chunk enable/disable | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | n/a | **Yes** |
| Per-document processing log | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ | n/a | **Yes** |
| Retrieval test panel with scores | ✗ | partial | ✗ | ✗ | partial | ✓ | ✗ | **Yes** |
| Show *why* a chunk was filtered | ✗ | ✗ | ✗ | ✗ | ✗ | partial | ✗ | **Differentiator** |

The last row is empty across the entire market. It is the feature.

### Retrieval explainability — what "why did this come back" needs

Evidence supports the pattern: a 2026 study on clinician trust found that combining RAG with
**in-line references and source-text previews** "markedly enhance[d] perceived source attribution
and verifiability" (<https://www.ejcancer.com/article/S0959-8049(25)01054-8/fulltext>).

Minimum viable explanation surface, per result:

1. **Rank and score**, decomposed: `vector 0.81 · bm25 12.4 · rrf 0.032 · graph hop 1 · rerank 0.66`.
2. **Match reason**: which query terms hit, which embedding neighbourhood, which graph path
   (`Kendra —works_at→ Acme —owns→ Project X`).
3. **Filters applied and filters that *removed* it** — "excluded: below threshold 0.42".
4. **Source preview** with the chunk highlighted in its original page, and the chunk's position in
   the document hierarchy (H2 › H3 › chunk 4/11).
5. **Provenance chain**: chunk → document → ingestion run → parser version → embedder version.
6. **Timing**: per-stage latency (query embed 12 ms · vector 8 ms · bm25 4 ms · rerank 61 ms).
7. **Cite-on-hover, pin-on-click**: clicking a citation opens a side panel without losing the
   conversation; the panel must support keyboard traversal (`[`/`]` between sources).

### Memory management UX

Observed primitives, in ascending order of sophistication:

| Primitive | Seen in | Missing everywhere |
|---|---|---|
| Namespaces / scopes | AnythingLLM workspaces, Mem0, Vanta | Inheritance and "move between namespaces" |
| TTL / expiry | Almost none | Visible countdown + "about to expire" digest |
| Decay scoring | Vanta (engine), Zep (validity) | Explaining *why* a memory ranked low |
| Dedupe / merge | Mem0 (automatic) | **Merge/split UI with diff** |
| Contradiction handling | Zep/Graphiti (automatic invalidation) | **Review queue** |
| Review / approval | Pieces (implicit), Mem0 (manual CRUD) | Batch triage with keyboard |
| Provenance / audit | Graphiti episodes | Per-memory "why do you believe this" |

**Design position:** memory must have a **list view that behaves like an inbox** — sortable,
filterable, with `J/K` navigation, `E` edit, `M` merge, `X` forget, `⏎` open provenance. Never a
black box, never a chat side effect.

### Local server / MCP / API exposure

Patterns to adopt:

- **Port + bind address + "expose on LAN" toggle**, with the current URL shown as a copyable chip.
- **Token management as keys, not one password**: create/name/revoke, per-key scopes (which tools,
  which namespaces). LM Studio's permission keys are the model to copy.
- **Copyable integration snippets per client** (Claude Desktop JSON, Cursor `mcp.json`, cURL for
  `/v1/chat/completions`, Python `openai` 3-liner, TypeScript). LM Studio's copy-as-cURL and
  AnythingLLM's API docs both exist because this is the #1 support burden.
- **Live request log**: method, path, status, latency, tokens, client key. LM Studio's
  `lms log stream` and Developer-page status are the closest thing in market.
- **Test button** next to every configurable endpoint — no "restart and pray".

### Settings surface

Universal failure: settings sprawl with no search. Best-in-class structure observed:

1. Left nav with **search across all settings** (nobody has this; it is cheap and high-value).
2. Sections: `General · Appearance · Editor · Models & Providers · Memory & Retrieval ·
   Server & MCP · Shortcuts · Storage · Privacy · Advanced · About`.
3. **Storage** must show: data directory (with "reveal in Finder/Explorer"), size breakdown
   (vectors / text index / graph / WAL / models / logs), and a "move data directory" action with
   progress.
4. **Privacy**: telemetry toggle (default off), crash reports toggle, "export diagnostic bundle",
   and a plain-language list of every outbound request the app can make.
5. **Updates**: channel (stable/beta), check now, last-checked, "what's new", auto-download
   toggle.
6. **Shortcuts**: searchable table, click-to-record, conflict detection, reset-per-scope.

### Onboarding / first run

Observed good: LM Studio's first-run is model-search-first with hardware-recommended picks;
AnythingLLM's is provider-first with a "just works" default embedder; Obsidian's is
"open folder / create vault" — a single decision.

Recommended first run (5 steps, skippable, ≤ 90 s):

1. **Where does your data live?** → default path shown, changeable; states "nothing leaves this
   machine".
2. **Pick a starting corpus** → drag files, point at a folder, or *load the sample corpus*
   (non-negotiable: a demo dataset so every screen has content).
3. **Hardware check** → detected GPU/VRAM, recommended embedding model, explicit "this will
   download 87 MB".
4. **Index and watch it** → real progress with per-file counts and ETA; do not block the UI.
5. **First query** → land in the **retrieval playground**, not an empty chat, so the user sees
   scores and provenance on their own data immediately.

Empty states must **teach the next action**, never say "No results". Include the sample corpus,
a "reset to sample" action, and a demonstration memory with a contradiction so the review queue is
not empty on day one.

### Notable interactions

- **Command palette**: `Cmd/Ctrl+K` (commands) + `Cmd/Ctrl+P` (quick open entities/docs).
- **Global hotkey** for an overlay recall window (ChatGPT desktop model). Default `Ctrl+Space` /
  `⌥Space`; must be rebindable and must not collide with IME switching.
- **Tray/menubar**: server status dot, active model, "open", "pause indexing", "quit". Tray is
  where local-first apps prove they are running.
- **Notifications**: only for terminal states of long jobs (index complete, model downloaded,
  error). Never for progress. macOS: `tauri-plugin-notification` + user permission prompt;
  Windows: toast; Linux: `notify-send` fallback.
- **Background tasks / progress center**: a single, persistent **Activity** surface (popover from
  a status icon in the titlebar) listing every job with state, %, ETA, cancel and "show log".
  LM Studio's Downloads panel and Developer processing status are two halves of the same thing;
  merge them.
- **Reveal-in-place**: every object has "reveal in graph", "open source file", "copy id",
  "copy as Markdown".

### What users complain about (recurring, cross-product)

1. **"It doesn't use my documents"** — no explanation of filtering; thresholds are invisible
   (AnythingLLM's most-answered FAQ).
2. **Settings that override each other** with no indication of precedence (LM Studio).
3. **Decorative motion in data-dense views** causing unreadable states and jank (LM Studio #1536).
4. **The app freezes the whole machine** while a model loads or runs (LM Studio #2090).
5. **Model downloads break / leave garbage** (partial folders, missing quantisations).
6. **Config-by-JSON-and-restart** for MCP/servers (Claude Desktop legacy).
7. **Memory you cannot see or audit** (Cursor/Windsurf).
8. **Workspace/namespace ambiguity** — did that document persist? (AnythingLLM threads).
9. **Graph view that dies at scale** (Obsidian).
10. **Rebuild/re-embed the world** after changing a setting, with no per-item control (RAGFlow
    pre-0.21; every small RAG app).
11. **Onboarding that dumps you into an empty chat** with no corpus and no sample data.
12. **No server log / no way to know if the API is actually up** — port printed as
    `[object Object]` was a real LM Studio bug (0.4.0 Build 4).

---

# PART B — Desktop engineering standards (2026)

## B.1 Window management

**Decision: hybrid decorations.** Native frame on macOS is not acceptable for a product like this
(you lose the integrated titlebar), but fully custom on Windows costs you Snap Layouts unless you
handle hit-testing.

**macOS.**

- Use `titleBarStyle: "Overlay"` + `hiddenTitle: true` (Tauri `TitleBarStyle::Overlay`), keep the
  native traffic lights, inset them with `trafficLightPosition`, and put your own toolbar content
  in the overlay strip. Tauri's docs explicitly recommend the transparent-titlebar approach over
  `decorations: false` because the latter loses system window behaviour (window moving/aligning):
  <https://v2.tauri.app/learn/window-customization/>
- Traffic-light inset: **⌀12 px buttons, ~20 px pitch, ~20×16 px origin inset** from the top-left
  of the window. Content in the titlebar must not start before **x ≈ 78–80 px**.
- Titlebar strip height: **28 pt**; if you add a toolbar row, **52 pt** total (28 + 24) is the
  familiar ratio.
- **Sidebar width**: default **240 pt**, min **200 pt**, max **320 pt**; persist per window.
- Do not put interactive controls within ~40 px of the traffic lights — drag-region conflicts.

**Windows 11.**

- Custom titlebar height **32 px** (caption buttons 46×32 px, Close wider at 46 px). If you draw
  your own caption buttons you **must** implement `WM_NCHITTEST` returning `HTMAXBUTTON` over the
  maximize button, otherwise Snap Layouts on hover does not appear — this is the single most
  common regression in Tauri/Electron custom titlebars
  (<https://github.com/tauri-apps/tauri/issues/2663>).
- `data-tauri-drag-region` handles dragging but **not** Snap Layouts, and it applies only to the
  element it is set on, not children — set it on every child that should drag.
- **Mica**: apply DWM system backdrop (`Mica`, `Mica Alt` / `Tabbed`) and let the titlebar be
  transparent so the backdrop shows through the strip; Mica samples the desktop wallpaper once at
  startup, so it is cheap. Do not fake it with a blurred screenshot.
  <https://learn.microsoft.com/en-us/windows/apps/design/style/mica>
- Do **not** use `decorations: false` on Windows if you want system snap, shake-to-minimize,
  high-contrast frames and DWM animations for free. Prefer extending the frame.

**All platforms.**

- Persist `{x, y, width, height, maximized, fullscreen, monitor_id}` and restore **clamped to the
  current monitor set** — the classic bug is a window restored onto a disconnected display.
  `tauri-plugin-window-state` does this; store per-monitor-relative geometry yourself if you
  support multi-window.
- **DPI**: design at 1× logical px, use `rem`-free absolute px for chrome (titlebar, rows) but
  allow user UI scale; test at 100/125/150/200 %. On Windows, fractional scaling (125 %) is the
  norm, not the exception — never assume integer device pixels for 1 px borders; use
  `0.5px`-safe hairlines or `outline` with `1px` and accept sub-pixel.
- **Multi-monitor**: remember which monitor; do not animate window open across screens; the
  overlay/palette opens on the monitor with the pointer, the main window does not move.
- **Minimum size** must be a real constraint: **960×640** logical for an app with a rail + list +
  detail. Below that, drop to two columns, then one.
- **Drag regions**: anything inside the titlebar that is not a drag region must set
  `data-tauri-drag-region` off explicitly (buttons already excluded), and double-click on the drag
  region must toggle maximize (implement `e.detail === 2` per Tauri docs).

## B.2 Auto-update, signing, distribution

**Tauri updater — the contract.**

- Signing is **mandatory and cannot be disabled**. `tauri signer generate` creates a minisign
  keypair; the **private key must be backed up** — losing it means you can never ship an update to
  installed users again. <https://v2.tauri.app/plugin/updater/>
- `TAURI_SIGNING_PRIVATE_KEY` (+ optional password) must be an environment variable; **`.env` files
  do not work**.
- Artifacts: Windows → `setup.exe` + `.msi` and their `.sig`; macOS → `app.tar.gz` + `.sig`;
  Linux → `AppImage` + `.sig`. Set `bundle.createUpdaterArtifacts: true`.
- Endpoint supports `{{current_version}}`, `{{target}}`, `{{arch}}`; **TLS enforced** in production;
  server returns **204 No Content** when no update; Tauri only falls through to the next endpoint on
  non-2xx.
- **Windows quits the app during install** (installer limitation) — use `on_before_exit` to flush
  state, and never install while an indexing job is mid-write.
- `installMode`: `passive` (default, progress bar, no interaction) · `basicUi` · `quiet` (no admin
  elevation — avoid).
- Staged rollout is **server-side**: use the runtime `endpoints()` builder with a channel
  (`stable`/`beta`) and/or a bucketed custom target, e.g. `target: "windows-x86_64-canary"`.
  The `version_comparator` hook also allows **downgrades/rollback** — keep it available behind a
  server flag.

**Signing.**

- **Windows**: Authenticode (OV or EV) certificate; without it, SmartScreen shows "Windows protected
  your PC". Azure Trusted Signing is the 2026 practical path for small teams. Sign the **installer
  and the binary**; timestamp every signature. <https://v2.tauri.app/distribute/sign/windows/>
- **macOS**: Apple Developer Program, Developer ID Application certificate, **hardened runtime**,
  entitlements, then **notarytool** submission and stapling. Gatekeeper blocks unsigned/unnotarised
  apps on Catalina+. <https://v2.tauri.app/distribute/sign/macos/>
- **Linux**: sign the AppImage (or ship a `.deb` with a signed repo). Most users will not verify;
  still publish checksums.

**Installer formats.**

| Platform | Ship | Why |
|---|---|---|
| Windows | **NSIS** (`setup.exe`) for per-user + **MSI** for enterprise/GPO | NSIS supports the updater and no-admin install; MSI for managed fleets |
| macOS | **DMG** (drag-to-Applications) + **`app.tar.gz`** for the updater | Universal binary for Intel+ARM, or two arch builds |
| Linux | **AppImage** (portable, updater-compatible) + **`.deb`** (+ Flathub if you want a store channel) | |

**Portable mode** is a genuine differentiator for a local-first memory tool: `--portable` flag →
data directory next to the executable, no registry, no `%APPDATA%`. It must be documented and
tested; it also gives you a clean "run from a USB stick with your memory" demo.

**Deep links.** `myapp://` scheme registered by the installer (`tauri-plugin-deep-link`), plus
`tauri-plugin-single-instance` so a second launch forwards the URL to the running instance instead
of starting a second engine (critical: two processes on one embedded DB = corruption). Deep-link
targets worth supporting: `vanta://open?entity=<id>`, `vanta://search?q=…`,
`vanta://connect?host=…&token=…` (the "add this memory server to Cursor" flow).

**File associations**: `.vanta` (space export), plus optional `.md` if you want to be a Markdown
editor — but do not steal `.md` by default.

## B.3 Performance budgets

Concrete numbers to hold Vanta Studio to. These are **budgets**, chosen from RAIL/Nielsen
perceptual limits and from the Tauri-vs-Electron class of measurements; treat them as CI gates.

| Metric | Budget | Basis |
|---|---|---|
| Cold start → first meaningful paint | **≤ 1 200 ms** (p50), ≤ 2 000 ms (p95) | WebView init + Rust engine ready is the long pole; users compare to native |
| Window visible (splash or shell) | **≤ 300 ms** | Perceptual: beyond this the app feels broken |
| Time to interactive (palette usable) | **≤ 1 800 ms** | Shell must not wait for the engine |
| UI thread input → visible response | **≤ 100 ms**, handler **≤ 50 ms** | RAIL: <https://web.dev/articles/rail> |
| INP (field) | **≤ 200 ms** good | Core Web Vitals threshold |
| Animation frame | **16.7 ms** (60 fps); no frame > 50 ms | 60 Hz baseline |
| Idle memory (RSS, whole app) | **≤ 180 MB** with WebView; **≤ 120 MB** core-only | Tauri commonly 40–80 MB idle vs 150–400 MB Electron, plus your engine |
| Steady-state memory with 1 M chunks | **≤ 600 MB**; HNSW mmap, not heap | Vector index must be mmap'd |
| Installer size | **≤ 20 MB** (excluding models) | Tauri ~3–10 MB vs Electron ~120–200 MB |
| Model download | resumable, pausable, per-file progress, **±2 % ETA accuracy** | Ollama-class transparency |
| Indexing throughput | **≥ 60 chunks/s** text-only, **≥ 8 pages/s** PDF w/ OCR, engine off the UI thread | |
| Query latency (local, 100 k chunks) | **p50 ≤ 60 ms**, p95 ≤ 150 ms end-to-end for hybrid retrieval w/o rerank | Rerank adds 100–500 ms (AnythingLLM's own measurement) |
| Search-as-you-type debounce | **120–180 ms**; cancel in-flight queries | |
| Graph canvas | **≤ 2 000 rendered nodes / 5 000 edges** at 60 fps; LOD + cull beyond | Obsidian's graph degrades well before this |
| Table/list | virtualise at **> 100 rows**; render window ±10 | |

**Implementation rules.**

- **The engine is not the UI process.** Indexing, embedding and model inference run in Rust
  (or a sidecar) and communicate by events; the WebView never blocks on `invoke`.
- **Virtualise everything**: chat transcript, chunk list, memory inbox, logs. Use a windowed list
  with measured row heights; never render 5 000 DOM nodes.
- **Graph rendering**: canvas/WebGL, not SVG/DOM, above ~200 nodes. Instanced edges. Cap the
  physics simulation to a fixed budget (e.g. 1 500 ticks or 3 s), then freeze and persist
  positions.
- **Budget the shell**: initial JS ≤ 400 KB gzip for the main route, route-level code splitting,
  no icon-font blobs (inline SVG sprite), no moment/lodash-class payloads.
- **Never** show a spinner where a skeleton or last-known state would do. Never animate a
  determinate progress bar's value — update it in steps.

## B.4 Accessibility

Target: **WCAG 2.2 AA**, plus the platform HIG where they conflict on native chrome.
<https://www.w3.org/TR/WCAG22/> · <https://www.w3.org/WAI/standards-guidelines/wcag/new-in-22/>

**Hard requirements with numbers.**

- **Contrast**: 4.5:1 body text; 3:1 for ≥ 18.66 px bold / 24 px regular; **3:1 for UI components
  and graphical objects** (SC 1.4.11) — this includes input borders, toggles, chart lines, and
  graph edges.
- **Target size**: **24×24 CSS px** minimum, or sufficient spacing (SC 2.5.8, new in 2.2). Practical
  floor for desktop: **28×28** for icon buttons, **32 px** row height in dense lists.
- **Focus not obscured** (SC 2.4.11, new in 2.2): sticky headers, the command palette and toasts
  must not cover the focused element. This is a real bug class in apps with a floating overlay.
- **Focus visible**: 2 px ring + 2 px offset, **3:1 against both the component and the adjacent
  background**. Never `outline: none` without a replacement. Use `:focus-visible`, not `:focus`.
- **Reflow at 200 % zoom** without horizontal scroll (SC 1.4.10); test at **320 CSS px** width
  equivalent — for a desktop app, this means the shell must survive a 400 % zoom.
- **Reduced motion**: honour `prefers-reduced-motion: reduce` — replace translates/scales with a
  ≤ 100 ms opacity change; disable the graph physics animation and auto-layout transitions.
- **No keyboard traps**; `Esc` always exits a layer; modal focus is trapped *and restored* to the
  invoker on close.
- **Screen readers in a webview** — the awkward part:
  - **macOS / WKWebView**: VoiceOver works, but the accessibility tree is built lazily; heavy
    virtualised lists need `aria-setsize`/`aria-posinset`, and `aria-live` regions must be
    attached and populated *after* mount.
  - **Windows / WebView2**: NVDA and Narrator need the accessibility tree enabled; Chromium lazily
    enables it on first AT request, which can mean the *first* screen-reader interaction sees an
    incomplete tree. Verify with NVDA + Narrator on every release; consider launching with
    accessibility explicitly forced when an AT is detected.
  - Announce async job state with a **polite** `aria-live` region, throttled to ≥ 1 s, and never
    announce percentages continuously.
- **Semantics**: use the **ARIA APG** patterns verbatim — combobox + listbox for the palette,
  `grid` for data tables, `tree` for the space/namespace tree, `tablist` for pane tabs, `dialog`
  with `aria-modal` for modals. <https://www.w3.org/WAI/ARIA/apg/>
- **Colour is never the only signal**: status uses icon + label + colour. Use blue/orange or
  blue/red-orange instead of green/red for success/error; ~8 % of men have a red-green deficiency.

## B.5 Theme system

- Three-state control: **Light / Dark / System**, default **System**. Implement with
  `prefers-color-scheme` for the WebView *and* the Tauri `theme` window option so the native
  titlebar and scrollbars match; set `"theme": null` to follow the OS.
- React to OS changes **without a reload** (`matchMedia('(prefers-color-scheme: dark)').addEventListener`).
- **Do not use pure black or pure white.** Typical: dark canvas `#0E0E11`–`#141417`, light canvas
  `#FAFAF8`–`#F5F5F3`; surfaces step by ~4–6 % lightness. Pure `#000` on OLED causes smearing during
  scroll and makes elevation impossible; pure `#FFF` on LCD is fatiguing at 300+ nits.
- **Elevation in dark mode is lighter, not shadowed.** Shadows barely read on dark; use 1 px
  inner border (`rgba(255,255,255,0.06)`) + one surface step.
- Support `prefers-contrast: more` → raise borders to 3:1 and text to 7:1 rather than just
  thickening lines.
- Support Windows **forced-colors** mode (`@media (forced-colors: active)`) — do not fight it;
  use `system-color` keywords and let the OS win.
- Define tokens in **OKLCH** for perceptual uniformity of hover/active/disabled ramps
  (e.g. `--surface-1: oklch(0.22 0.006 265)`), and emit hex fallbacks only if your WebView floor
  demands it.
- Syntax highlighting, graph node colours and status colours are **one palette**, not three; export
  it as a JSON theme so users can ship a theme (Obsidian-style) and so the graph canvas can read
  the same tokens.

## B.6 Motion

**Rule: motion explains a spatial or state change, and nothing else.** A memory tool is a reading
and scanning tool; motion competes with comprehension.

| Context | Duration | Easing |
|---|---|---|
| Hover / press feedback | **80–120 ms** | `cubic-bezier(0.2, 0, 0, 1)` |
| Toggle / checkbox | 120–160 ms | same |
| Popover, tooltip, menu | **120–160 ms** in, 100 ms out | `cubic-bezier(0.16, 1, 0.3, 1)` |
| Panel / inspector slide | **180–240 ms** | `cubic-bezier(0.32, 0.72, 0, 1)` |
| Modal / palette | **140–180 ms** (opacity + 4 px translate + 0.98 scale) | `cubic-bezier(0.16, 1, 0.3, 1)` |
| Route / view change | **≤ 200 ms**, opacity-led | no shared-element hero unless it aids orientation |
| Toast in/out | 150 ms / 120 ms | |
| Stagger list entrance | **≤ 20 ms** per item, cap **8 items** | |

**Hard limits:** nothing user-blocking may animate longer than **400 ms**; no animation may delay
input handling; never animate `width`/`height`/`top`/`left` (compositor-only:
`transform`, `opacity`, `filter`).

**Springs vs curves.** Springs only for **direct manipulation** — dragging a node in the graph,
reordering a list, resizing a pane. Use a critically-damped spring (no visible overshoot, ~250 ms
settle). For everything else use cubic-bézier; overshoot on UI chrome reads as unserious.

**Where animation is inappropriate:**

- **Data tables** — no row entrance animation, no layout animation on sort/filter. It destroys
  scanability and makes comparison impossible.
- **Graph canvas** — the force simulation is *computation*, not decoration; it must be
  interruptible, pausable, and disabled under reduced motion. No pulsing nodes, no particle
  "data flow" edges.
- **Streaming tokens** — no per-token fade or slide; that is a readability tax. Append text.
- **Anything that loops** — LM Studio shipped a looping blur/transition bug that made text
  unreadable (#1536). No ambient/looping animation except a ≤ 1 Hz indeterminate spinner.

Under `prefers-reduced-motion: reduce`: keep opacity transitions at ≤ 100 ms, remove all
transforms/scales, freeze graph physics after initial layout, disable scroll-linked effects.

## B.7 Crash reporting, telemetry, offline, encryption

- **Offline-first is the product promise, so the default must be zero network egress.** Ship with
  telemetry **off**; ask once, non-modally, with a "what we collect" list.
- **Crash reporting** (Sentry/`tauri-plugin-log` + a reporter): opt-in, **PII-scrubbed** — never
  send document text, chunk content, queries, file paths, or API keys. Send: app version, OS,
  WebView version, backtrace, feature flags, redacted breadcrumbs (route names, command ids).
- **Diagnostic bundle**: a one-click export (`.zip`) with logs, config (redacted), hardware info,
  engine stats, and the last N job records. This replaces "send us your `claude_desktop_config.json`"
  support threads.
- **Local data encryption**: opt-in per space. Use SQLCipher (or app-level envelope encryption with
  a key in the OS keychain: Keychain / Credential Manager / libsecret; Tauri `stronghold` plugin is
  the built-in path). Be honest in the UI that **encryption disables mmap-based HNSW** and will cost
  query latency and memory. Never encrypt by default in a local-first tool — it breaks recovery.
- **Update checks are network requests too**: state them, and allow "never check" (manual only).
- **Backups**: a "snapshot space" action (copy-on-write or export bundle) before any destructive
  migration; migrations must be reversible or refuse to run without a snapshot.

## B.8 Keyboard standards

**Modifier convention.** `Ctrl` on Windows/Linux, `⌘` on macOS for app commands; `⌥`/`Alt` for
alternates; `⇧` for inverses/extensions. Never use `Ctrl` on macOS as the primary modifier — it is
the system's own (Mission Control, Emacs bindings).

**Reserved — never override:** `⌘Q/Alt+F4`, `⌘W/Ctrl+W`, `⌘M`, `⌘H`, `⌘,` (Preferences),
`⌘Tab/Alt+Tab`, `⌘Space`, `⌘C/V/X/A/Z/⇧Z/S/F/P/Q`, `F1/F5/F11/F12`, `Ctrl+Alt+Del`,
`Alt+F4`, `Super+L`. On macOS also avoid `⌃←/→` (spaces) and `⌘⌥Esc`.

**Recommended map (Vanta Studio).**

| Action | macOS | Win/Linux |
|---|---|---|
| Command palette | `⌘K` | `Ctrl+K` |
| Quick open (entity/doc) | `⌘P` | `Ctrl+P` |
| Global recall overlay | `⌥Space` | `Ctrl+Space` (rebindable) |
| New chat / new query | `⌘N` | `Ctrl+N` |
| Switch space (1–9) | `⌃1…9` | `Ctrl+1…9` |
| Search in current space | `⌘F` | `Ctrl+F` |
| Toggle inspector | `⌘I` | `Ctrl+I` |
| Toggle sidebar | `⌘B` | `Ctrl+B` |
| Open retrieval playground | `⌘⇧R` | `Ctrl+Shift+R` |
| Show provenance of selection | `⌘⇧Y` | `Ctrl+Shift+Y` |
| Activity / jobs | `⌘J` | `Ctrl+J` |
| Copy as citation | `⌘⇧C` | `Ctrl+Shift+C` |
| Settings | `⌘,` | `Ctrl+,` |
| Dismiss layer | `Esc` | `Esc` |
| Send message | `⏎` (⇧⏎ newline) | same |

**Rules.**

1. **Single-key shortcuts only inside a canvas/context that owns focus** (graph: `f` fit, `/`
   search, `Space` pan). Never global single letters.
2. **Every shortcut must be discoverable in three places**: the menu (with the accelerator
   rendered), the tooltip/menu item that owns the action, and a searchable Settings → Shortcuts
   table.
3. **Detect conflicts at record time** and offer to reassign; store user overrides as a sparse
   map, not a full copy, so new defaults ship to existing users.
4. **Do not intercept IME composition.** `Ctrl+Space` is the IME toggle on many Windows CJK
   setups — validate before claiming it, and provide an alternative.
5. **Menus carry the shortcut, not the tooltip alone.** macOS users read the menu bar.
6. **Tab order follows visual order**, and every custom control is reachable — including graph
   nodes (provide a list view as the accessible equivalent of the canvas).

---

# What every credible local AI desktop app has in 2026

The 20 non-negotiables. Absence of any one of these reads as "toy".

1. **A model manager with real progress** — per-file, resumable, pausable, cancellable, with disk
   usage and quantisation choice shown *before* the download.
2. **Hardware detection surfaced explicitly** — GPU name, VRAM, recommended model tier, and a
   warning when the pick will not fit.
3. **A local OpenAI-compatible server** on a visible port with a copyable base URL and a start/stop
   control.
4. **Scoped API tokens** — named keys with revocable, per-tool permissions (not one shared secret).
5. **Copy-paste integration snippets** per client: Claude Desktop, Cursor, VS Code, cURL, Python,
   TypeScript.
6. **MCP support**, configured through a form with validation and a test button — never
   JSON-then-restart.
7. **Drag-and-drop ingestion with a visible pipeline** — parse → chunk → embed → index, each stage
   observable.
8. **Folder / file watching** with live sync and a per-source status (watching, paused, error).
9. **A chunk inspector** — see, edit, disable, re-embed a single chunk, with the source region
   highlighted.
10. **Citations that are clickable to the exact source location**, with an in-place preview panel.
11. **A retrieval playground** showing ranked results with scores, and which filters removed what.
12. **Per-workspace/space retrieval tuning** (threshold, top-k, rerank) with sane defaults and
    in-context guidance.
13. **A memory namespace model** the user can see and move things between.
14. **A memory inbox**: review, edit, merge, forget, with provenance per item.
15. **Command palette** (`⌘K`) with fuzzy search, recents, and an actions panel.
16. **Full keyboard operability** with visible focus and a shortcut reference.
17. **A single Activity/progress centre** for every long-running job, persistent across views.
18. **Light / dark / system theming** that also themes native chrome.
19. **Signed, notarised installers with in-app auto-update** and a documented data directory.
20. **A first run that ends with the user's own data producing a real answer** — plus sample data
    so every screen has content.

---

# Where these apps fail

Ten recurring UX failures, each with the fix.

1. **Retrieval is a black box.** Users cannot tell why a document was ignored.
   → Always show the filter that removed a chunk, with a one-click "include anyway".
2. **Settings sprawl with invisible precedence.** Global overrides per-chat; two places to change
   one thing. → One settings object per scope, with an "inherited from Global" chip and a
   jump-to-source link.
3. **Memory you cannot read.** Auto-memories with no list, no edit, no delete.
   → A memory inbox, and memory stored as inspectable records (exportable to Markdown).
4. **Namespace ambiguity.** "Did my upload persist?" Thread vs workspace vs space is never
   explained in the moment. → Scope shown on the object itself, plus an explicit `Save to space`
   action rather than an implicit modal.
5. **Chat-first IA hides the engine.** The app looks like another ChatGPT clone, so the memory
   engine — the actual product — is invisible. → Make the corpus the root, chat a peer view.
6. **Whole-corpus rebuilds.** Changing chunk size or embedder nukes everything.
   → Staged, resumable re-index with per-document and per-chunk granularity, and a preview of which
   documents will be affected *before* it starts.
7. **Fake or coarse progress.** One percentage for a multi-file download; bars that jump backwards.
   → Per-item rows with bytes, speed and ETA; never decrease a determinate value.
8. **Decorative motion in dense views.** Looping transitions, animated tables, pulsing graphs.
   → Motion only for spatial/state change; none on data surfaces.
9. **Blocking the UI on the engine.** Indexing or model load freezes the window. → Engine off the
   UI thread, shell always interactive, jobs cancellable.
10. **Configuration as a text file.** JSON with absolute paths, no validation, requires restart.
    → Forms with validation, "test", and a diff view; hot-reload where possible.

---

# Distilled engineering standards for Vanta Studio

Opinionated, with numbers. Where a number is a judgement call it is marked *(budget)*.

**Windows**

- macOS: `titleBarStyle: Overlay`, `hiddenTitle: true`, native traffic lights inset
  **20×16 px**, content starts at **x ≥ 80 px**, titlebar **28 pt** (**52 pt** with toolbar).
  Never `decorations: false` on macOS.
- Windows: custom strip **32 px**, caption buttons **46×32 px**, implement `WM_NCHITTEST` →
  `HTMAXBUTTON` for Snap Layouts; Mica through DWM, not a blur hack.
- Sidebar: **240 px** default, **200–320 px** range, persisted per window.
- Window state persisted and clamped to the live monitor set; minimum **960×640** *(budget)*.
- Overlay/palette opens on the monitor under the pointer; the main window never jumps screens.

**Updates & signing**

- Tauri updater with a minisign keypair; **private key in a secrets vault with an offline backup**;
  signing is non-optional.
- `createUpdaterArtifacts: true`; `installMode: passive`; never install while a write job runs
  (use `on_before_exit`).
- Channels `stable`/`beta` via runtime `endpoints()`; server returns **204** for "no update";
  rollout by bucket, rollback via `version_comparator`.
- Authenticode (Azure Trusted Signing) on Windows; Developer ID + hardened runtime + notarytool +
  stapling on macOS; checksums published on Linux.
- NSIS + MSI (Windows), DMG + `app.tar.gz` (macOS), AppImage + deb (Linux). **Portable mode** as a
  first-class flag.

**Performance**

- Shell visible **≤ 300 ms**, first paint **≤ 1 200 ms**, palette interactive **≤ 1 800 ms**.
- Input → paint **≤ 100 ms** (handler ≤ 50 ms); INP **≤ 200 ms**; frames 16.7 ms, no frame > 50 ms.
- Idle RSS **≤ 180 MB**; 1 M chunks **≤ 600 MB** with mmap'd HNSW.
- Installer **≤ 20 MB**; initial JS **≤ 400 KB gzip**.
- Virtualise at **> 100 rows**; graph **≤ 2 000 nodes** at 60 fps with LOD; physics budget 1 500
  ticks / 3 s, then freeze.
- All engine work off the WebView thread; `invoke` never blocks paint.

**Accessibility**

- WCAG 2.2 **AA**: 4.5:1 text, 3:1 non-text/UI, **24×24 px** targets (use 28×28 icon buttons,
  32 px rows), focus ring **2 px + 2 px offset at 3:1**, focus never obscured, reflow at 200 %
  zoom, no keyboard traps.
- `prefers-reduced-motion`, `prefers-contrast`, `forced-colors` all honoured.
- ARIA APG patterns; `aria-live` polite for jobs, throttled ≥ 1 s.
- Screen-reader smoke test (VoiceOver + NVDA) in CI-adjacent release checklist.

**Theme**

- Light / Dark / System, default System, live OS switching, native chrome themed.
- No `#000`/`#FFF`; canvases `#0E0E11` / `#FAFAF8`; one shared token set for UI, syntax and graph.
- Status = icon + label + colour; blue/orange instead of green/red.

**Motion**

- 80–120 ms micro, 120–160 ms overlays, 180–240 ms panels, **≤ 400 ms** hard ceiling.
- `cubic-bezier(0.2, 0, 0, 1)` for state, `cubic-bezier(0.16, 1, 0.3, 1)` for entrances; springs
  only for direct manipulation.
- No motion on tables, graph canvas, or streaming text. No loops.

**Privacy & data**

- Zero network by default; telemetry **off**, opt-in, scrubbed; diagnostic-bundle export.
- Encryption opt-in per space, key in the OS keychain, with an explicit warning about mmap/HNSW
  latency cost.
- Snapshot before migrations; migrations reversible or refused.
- Single instance enforced (`single-instance` plugin) — two writers on one embedded DB is
  corruption.

**Keyboard**

- `⌘K` palette, `⌘P` quick open, `⌘,` settings, `⌘1…9` spaces, `Esc` back one layer.
- Never override OS-reserved chords; single-letter shortcuts only with canvas focus.
- Shortcuts discoverable in menu + tooltip + searchable settings table; conflicts detected at
  record time.

---

# Best-in-class examples (with URLs)

| Area | Exemplar | What to copy |
|---|---|---|
| Model manager / disk & quantisation UX | **LM Studio — My Models + Downloads** <https://lmstudio.ai/blog/0.4.0> | Table with capability/format columns, per-quantisation download, load-parameter dialog with conflict resolution |
| Local server + tokens + snippets | **LM Studio — Developer tab + permission keys** <https://lmstudio.ai/changelog> | Scoped keys, live request log, copy-as-cURL |
| Attach-vs-RAG mental model | **AnythingLLM** <https://docs.anythingllm.com/chatting-with-documents/introduction> | Explicit mode choice, context-overflow intervention, honest knob copy |
| Chunk-level editing & pipeline observability | **RAGFlow 0.21** <https://ragflow.io/blog/ragflow-0.21.0-ingestion-pipeline-long-context-rag-and-admin-cli> | Visual chunk editor, per-file processing logs, orchestratable ingestion |
| Retrieval testing with visible scores | **Dify knowledge hit-testing** <https://docs.dify.ai/> | Query → ranked chunks + scores, before you touch a prompt |
| Citations & source preview | **Open WebUI knowledge** <https://docs.openwebui.com/features/workspace/knowledge/> | Inline numbered citations, clickable to source, in-place preview |
| Temporal memory model | **Graphiti / Zep** <https://github.com/getzep/graphiti> | Bi-temporal edges, episodes as provenance, automatic invalidation, hybrid retrieval |
| Memory admin + per-client grants | **Mem0 OpenMemory** <https://github.com/mem0ai/mem0> | Local dashboard, grant/revoke per MCP client |
| Retrieval in the editor, not just chat | **Reor** <https://github.com/reorproject/reor> | Related-notes sidebar fed by the same retrieval path as Q&A |
| Local-first vault model | **Obsidian** <https://obsidian.md/help/plugins/graph> | Folder-as-truth, local graph over global graph, filters/groups |
| Command palette craft | **Raycast** <https://manual.raycast.com/search-bar> | Root search, `⌘K` actions panel, aliases, argument forms |
| Structured output blocks | **Warp** | Command + output + metadata as one unit — apply to retrieval results |
| Overlay summon | **ChatGPT desktop** | Global hotkey companion window for recall |
| Window/titlebar craft | **Tauri window customization + decorum plugin** <https://v2.tauri.app/learn/window-customization/> | Overlay titlebar with native traffic lights; Snap-Layout-preserving decorations |

---

# Implications for Vanta Studio (direct)

1. **Make the corpus the root of the IA**, not chat: `Space → Sources → Documents → Chunks/Facts`,
   with Chat, Graph, Playground and Memory Inbox as peer views of the same space.
2. **Ship the retrieval playground before the chat polish.** It is the only durable
   differentiator; every competitor's weakest surface.
3. **Build the "why" panel once** and reuse it in chat citations, playground, graph node inspector
   and memory provenance. One component, four entry points.
4. **A memory inbox with a contradiction queue** — this is the Graphiti/Zep advantage translated
   into UI, and literally nobody ships it.
5. **Copy LM Studio's server/token/snippet UX wholesale**; it is the most mature surface in the
   category and Vanta's MCP story depends on it.
6. **Copy RAGFlow's chunk inspector and per-document log**, adapted to a local app; it is the
   difference between a demo and a tool.
7. **Refuse decorative motion, animated tables and pulsing graphs.** The category's most-complained-
   about bug class is jank from ornament.
8. **Sample corpus + first query in the playground** on first run, so the product's thesis is
   provable in 90 seconds.

---

# Sources

**Products & docs**

- LM Studio 0.4.0 release notes — <https://lmstudio.ai/blog/0.4.0>
- LM Studio changelog — <https://lmstudio.ai/changelog>
- LM Studio bug tracker #1536 (glitched UI transitions) — <https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1536>
- LM Studio bug tracker #2090 (system lag while running) — <https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/2090>
- LM Studio bug tracker #1702 (GUI won't launch) — <https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1702>
- r/LocalLLM "Painpoints with LM Studio or similar" — <https://www.reddit.com/r/LocalLLM/comments/1v07bcb/painpoints_with_lm_studio_or_similar_local_llm_app/>
- r/LocalLLaMA "Is LM Studio abandoning their core product?" — <https://www.reddit.com/r/LocalLLaMA/comments/1vf2hhp/is_lm_studio_abandoning_their_core_product/>
- AnythingLLM — attaching vs RAG — <https://docs.anythingllm.com/chatting-with-documents/introduction>
- AnythingLLM — text splitting & chunking — <https://docs.anythingllm.com/setup/embedder-configuration/text-splitting>
- AnythingLLM — vector databases — <https://docs.anythingllm.com/features/vector-databases>
- AnythingLLM — deep links — <https://docs.anythingllm.com/installation-desktop/deep-links>
- AnythingLLM — memories & personalization — <https://docs.anythingllm.com/features/memories>
- AnythingLLM issue #4967 (manage vector DBs) — <https://github.com/Mintplex-Labs/anything-llm/issues/4967>
- r/Rag — sharing one vector DB across workspaces — <https://www.reddit.com/r/Rag/comments/1kek8x2/share_vector_db_across_anythingllm_workspaces/>
- Jan — <https://github.com/janhq/jan> · <https://jan.ai/changelog> · <https://jan.ai/docs/desktop>
- Cherry Studio — <https://github.com/cherryhq/cherry-studio>
- Msty — <https://msty.ai/>
- Open WebUI — knowledge bases — <https://docs.openwebui.com/features/workspace/knowledge/>
- Open WebUI — source-level citation deep-linking discussion — <https://github.com/open-webui/open-webui/discussions/20829>
- Ollama — <https://github.com/ollama/ollama>
- RAGFlow 0.21.0 — ingestion pipeline, long-context RAG — <https://ragflow.io/blog/ragflow-0.21.0-ingestion-pipeline-long-context-rag-and-admin-cli>
- RAGFlow — search settings — <https://ragflow.io/docs/search_settings>
- RAGFlow — glossary (chunk) — <https://ragflow.io/docs/glossary>
- Dify — <https://docs.dify.ai/>
- Khoj — <https://github.com/khoj-ai/khoj> · <https://docs.khoj.dev/features/search>
- Reor — <https://github.com/reorproject/reor> · HN thread — <https://news.ycombinator.com/item?id=39372159>
- Pieces — <https://pieces.app/> · <https://github.com/pieces-app/pro_tips>
- Mem0 — <https://github.com/mem0ai/mem0>
- Mem0 OpenMemory MCP — <https://mem0.ai/library/coding-agents/how-to-make-your-clients-more-context-aware-with-openmemory-mcp>
- Graphiti — <https://github.com/getzep/graphiti>
- Zep paper (arXiv 2501.13956) — <https://arxiv.org/abs/2501.13956>
- Zep — temporal knowledge graph — <https://www.getzep.com/ai-agents/temporal-knowledge-graph/>
- Obsidian — graph view — <https://obsidian.md/help/plugins/graph>
- Obsidian forum — graph view vs large vault — <https://forum.obsidian.md/t/obsidian-graph-view-doesnt-work-for-a-large-vault/106287>
- r/ObsidianMD — 39 000-file graph view — <https://www.reddit.com/r/ObsidianMD/comments/soyr4p/39000_file_graph_view_testing_the_limits_of/>
- Cursor memory (does it remember past chats) — <https://blog.memoryplugin.com/cursor-memory/>
- Cursor forum — context across AI tools — <https://forum.cursor.com/t/how-are-people-handling-context-across-different-ai-coding-tools/159891>
- Raycast — search bar — <https://manual.raycast.com/search-bar>
- Raycast — keyboard shortcuts — <https://manual.raycast.com/keyboard-shortcuts>
- Raycast — settings — <https://manual.raycast.com/settings>

**Desktop engineering**

- Tauri v2 — window customization — <https://v2.tauri.app/learn/window-customization/>
- Tauri v2 — updater — <https://v2.tauri.app/plugin/updater/>
- Tauri v2 — Windows code signing — <https://v2.tauri.app/distribute/sign/windows/>
- Tauri v2 — macOS code signing — <https://v2.tauri.app/distribute/sign/macos/>
- Tauri v2 — system tray — <https://v2.tauri.app/learn/system-tray/>
- Tauri v2 — deep linking — <https://v2.tauri.app/plugin/deep-linking/>
- Tauri v2 — window state — <https://v2.tauri.app/plugin/window-state/>
- Tauri v2 — single instance — <https://v2.tauri.app/plugin/single-instance/>
- Tauri issue #2663 — titlebar style with native window controls — <https://github.com/tauri-apps/tauri/issues/2663>
- tauri-plugin-decorum — <https://crates.io/crates/tauri-plugin-decorum>
- Microsoft — Mica material — <https://learn.microsoft.com/en-us/windows/apps/design/style/mica>
- Microsoft — title bar customization — <https://learn.microsoft.com/en-us/windows/apps/develop/title-bar>
- Apple — Human Interface Guidelines — <https://developer.apple.com/design/human-interface-guidelines>
- WCAG 2.2 — <https://www.w3.org/TR/WCAG22/>
- WAI — what's new in WCAG 2.2 — <https://www.w3.org/WAI/standards-guidelines/wcag/new-in-22/>
- WAI — SC 2.4.11 Focus Not Obscured — <https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html>
- WAI — SC 2.5.8 Target Size (Minimum) — <https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html>
- WAI-ARIA Authoring Practices Guide — <https://www.w3.org/WAI/ARIA/apg/>
- web.dev — RAIL performance model — <https://web.dev/articles/rail>
- web.dev — long tasks & 50 ms input budget — <https://web.dev/articles/long-tasks-devtools>
- Nielsen Norman — response time limits — <https://www.nngroup.com/articles/response-times-3-important-limits/>
- Tauri vs Electron — bundle & memory — <https://www.gethopp.app/blog/tauri-vs-electron>
- Tauri vs Electron — real-world app (installer sizes) — <https://www.levminer.com/blog/tauri-vs-electron>
- Trust & citations research — <https://www.ejcancer.com/article/S0959-8049(25)01054-8/fulltext>
