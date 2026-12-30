//! Python bindings for the VantaDB vector-graph database via PyO3.
//!
//! This crate exposes the [`Client`] class and a `connect` function
//! for in-process, zero-network-overhead access to VantaDB from Python.
#![warn(missing_docs)]
#![allow(deprecated)]

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{
    PyAnyMethods, PyDict, PyDictMethods, PyList, PyListMethods, PyModuleMethods, PyTuple,
};
use std::collections::HashMap;
use vantadb::config::Config;
use vantadb::index::IndexType;
use vantadb::metadata;
use vantadb::sdk::{
    Embedded, GroupByConfig, MemoryInput, MemoryListOptions, MemorySearchRequest, NodeInput,
    SearchProfileConfig, SearchProfileMode, ValidWindow,
};
// EGO-15: the GraphRAG knobs (`max_degree_per_node` / `min_edge_weight`) are
// core pipeline settings — the binding only forwards them.
use vantadb::graphrag::pipeline::GraphRagPipeline;
// FFI guards: single source of truth from core (WSM-09).
use vantadb::{DistanceMetric, MAX_K, MAX_VEC_DIM};
// Durability gate + ERR-022 clamp policy: shared std-only leaf (WIRE-07).
use vantadb_ffi_core::{OpGate, OpGuard};
// DIST-02: cognitive layer (L0 capture / recall) — all logic lives in the
// crate (api-contract R-8); this binding is glue + type mapping.
use vanta_memory::core::conversation::L0Error;
use vanta_memory::core::hooks::{
    perform_auto_recall, AutoCaptureConfig, AutoCaptureHook, AutoRecallParams, RawMessage,
    RecallConfig, RecallError, RecallMode, RecallResult, RecallScope,
};

mod convert;
use convert::parse_direction;
mod types;
mod vector;

use types::{FlatBufferView, VantaPyListResult, VantaPyMemoryRecord, VantaPySearchHit};

use vector::{Vector, VectorIter};

use crate::convert::{
    bulk_import_report_to_pydict, capabilities_to_pydict, check_lens, embed_texts_to_pydict,
    embedding_health_to_pydict, export_report_to_pydict, export_verification_to_pydict,
    extract_vector, format_query_result, import_report_to_pydict, map_vanta_error, node_to_pydict,
    operational_metrics_to_pydict, py_any_to_value, py_dict_to_filter_ops, py_dict_to_metadata,
    py_dict_to_sparse_vector, query_result_to_pydict, rebuild_report_to_pydict,
    runtime_profile_label, search_explanation_to_pydict, text_index_audit_report_to_pydict,
    text_index_repair_report_to_pydict, with_err_meta, BusyError, ConflictError, CorruptError,
    Error, NoVectorError, NotFoundError, ResourceLimitError, StorageError, TimeoutError,
    UnsupportedError, ValidationError,
};

/// Clamp `top_k`/`k` to [`MAX_K`], warning when the caller requested more than
/// the cap so silent truncation is observable (ERR-022). `MAX_K` is unified in
/// core (`vantadb::config::MAX_K`) — see WSM-09; the compare→cap policy lives
/// in `vantadb-ffi-core` (shared with node/wasm).
fn clamp_top_k(requested: usize) -> usize {
    let (effective, was_clamped) = vantadb_ffi_core::clamp_top_k(requested, MAX_K);
    if was_clamped {
        tracing::warn!("top_k={requested} exceeds MAX_K={MAX_K}; clamping to {MAX_K} (ERR-022)");
    }
    effective
}

// ── FIND-325: embedding surface (EMB-13 envelope, parity with MCP) ─────────
// `embed_texts` returns `(embeddings, fallback, warning)` — the same envelope
// the MCP `embed_texts` tool returns, so a Python agent and an MCP agent see
// one contract. Two hard rules inherited from the core (FIND-681/VB-6):
//   * synthetic vectors are NEVER served silently — `fallback: true` always
//     travels with a `warning`;
//   * in strict mode (`VANTADB_STRICT_EMBEDDINGS`, default true, FIND-692) a
//     degraded provider is an error, never a disguised dummy vector.

/// Same batch ceiling the MCP `embed_texts` tool enforces.
const MAX_EMBED_BATCH: usize = 128;

/// `(embeddings, fallback, warning)` — the EMB-13 envelope payload.
type EmbedTextsOutcome = (Vec<Vec<f32>>, bool, Option<String>);

/// Embed a batch through the provider selected by `VANTADB_EMBEDDING_PROVIDER`.
///
/// Only compiled when the crate is built with `--features embed-local` and/or
/// `--features remote-inference` (see `vantadb-python/Cargo.toml`); otherwise
/// `embed_texts` reports that this build has no provider instead of serving
/// deterministic dummy vectors (a default build must never fake semantic
/// signal).
#[cfg(any(feature = "embed-local", feature = "remote-inference"))]
fn embed_texts_via_provider(texts: &[String]) -> Result<EmbedTextsOutcome, String> {
    let cfg = vantadb::config::Config::default().llm_cfg();
    let provider_name =
        std::env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
    let provider = vantadb::llm::get_embedding_provider();
    let synthetic = provider.is_synthetic();
    let warning = || {
        format!(
            "Embedding provider '{provider_name}' is not serving real vectors in this build \
             (missing model files / ONNX Runtime dylib / unavailable remote endpoint). \
             Start the configured provider or set VANTADB_EMBEDDING_PROVIDER=local with the \
             model files present. [EMB-13 Q5]"
        )
    };
    match provider.embed_batch(texts) {
        Ok(vectors) => {
            if vectors.len() != texts.len() {
                return Err(format!(
                    "embedding provider '{provider_name}' returned {} vectors for {} texts",
                    vectors.len(),
                    texts.len()
                ));
            }
            if synthetic && cfg.strict_embeddings {
                Err(format!(
                    "strict embeddings mode: provider '{provider_name}' has no usable session"
                ))
            } else {
                Ok((vectors, synthetic, synthetic.then(warning)))
            }
        }
        Err(e) => {
            if cfg.strict_embeddings {
                Err(format!("embedding provider '{provider_name}' failed: {e}"))
            } else {
                Err(format!(
                    "embedding provider '{provider_name}' failed: {e} (this binding never \
                     substitutes deterministic dummy vectors — see FIND-681)"
                ))
            }
        }
    }
}

#[cfg(not(any(feature = "embed-local", feature = "remote-inference")))]
fn embed_texts_via_provider(_texts: &[String]) -> Result<EmbedTextsOutcome, String> {
    Err(
        "this vantadb_py build has no embedding provider compiled in. Rebuild with \
         `--features embed-local` (local ONNX) or `--features remote-inference` \
         (ollama/openai), then select one with VANTADB_EMBEDDING_PROVIDER. \
         Deterministic dummy vectors are never served (FIND-681)."
            .to_string(),
    )
}

#[pyclass]
/// Python-accessible embedded VantaDB engine.
/// Create or open a database with ``Client(db_path, ...)``:
///
/// Args:
///     db_path: Path to the database directory. Pass ``":memory:"`` (or an
///         empty string) to create an in-memory database that is discarded
///         when the connection closes.
///     memory_limit_bytes: Optional memory budget in bytes for the Rust engine.
///         Isolates the DB's memory from Python's heap. If None, uses hardware
///         detection or VANTADB_MEMORY_LIMIT env var.
///     read_only: If True, opens the DB in read-only mode. Safe for multi-process
///         access when another process holds the write lock.
///     backend: Storage backend to use — ``"memory"``, ``"rocksdb"``, or None
///         (None selects the default persistent backend, fjall). Unknown values
///         fall back to the default backend with a warning.
///
/// Returns:
///     Client: A connected VantaDB database handle.
///
/// Raises:
///     ValueError: If the database file has an incompatible format or the
///         configuration is invalid.
///     StorageError: If the database directory cannot be created or opened.
///     RuntimeError: For any other engine-level failure.
///
/// Example:
///     ```python
///     >>> from vantadb_py import Client
///     >>> db = Client(":memory:", backend="memory")  # in-memory engine
///     >>> db.put("agent/main", "task-1", "alpha")
///     >>> db.memory.get("agent/main", "task-1").payload
///     'alpha'
///     ```
pub struct Client {
    engine: Embedded,
    op_gate: OpGate,
}

/// Enter the gate for an engine operation, or fail with a descriptive error
/// if the database is closing.
fn enter(gate: &OpGate) -> PyResult<OpGuard> {
    gate.try_enter()
        .ok_or_else(|| PyRuntimeError::new_err("database is closing"))
}

/// Parse the Python `backend` argument into a `BackendKind`.
///
/// `None` selects the default persistent backend (fjall). Unknown values
/// raise `ValueError` instead of silently falling back (AUD-037).
fn parse_backend_kind(backend: Option<&str>) -> PyResult<vantadb::BackendKind> {
    match backend {
        None => Ok(vantadb::BackendKind::Fjall),
        Some("rocksdb") => Ok(vantadb::BackendKind::RocksDb),
        Some("memory") => Ok(vantadb::BackendKind::InMemory),
        Some(other) => Err(PyValueError::new_err(format!(
            "Unknown backend \"{other}\" — known values: rocksdb, memory (or None for the default, fjall)"
        ))),
    }
}

/// Parse the Python `distance_metric` argument into a `DistanceMetric`.
///
/// `None` (or explicit `"cosine"`) selects cosine. Unknown values raise
/// `ValueError` instead of silently falling back (D5b — same contract as
/// `parse_backend_kind` above).
fn parse_distance_metric(value: Option<&str>) -> PyResult<DistanceMetric> {
    match value {
        None | Some("cosine") => Ok(DistanceMetric::Cosine),
        Some("euclidean") => Ok(DistanceMetric::Euclidean),
        Some(other) => Err(PyValueError::new_err(format!(
            "Unknown distance_metric \"{other}\" — known values: cosine, euclidean"
        ))),
    }
}

/// Shared constructor: build the engine config and open the embedded database.
///
/// Both Python entry points (`Client.new` and `connect`) delegate here so
/// config construction stays in one place (AUD-037). The caller owns
/// `storage_path` normalization: `new` passes `db_path` verbatim, `connect`
/// maps `""`/`":memory:"` before calling.
fn open_vantadb(
    py: Python<'_>,
    storage_path: String,
    memory_limit: Option<u64>,
    read_only: bool,
    backend: Option<&str>,
) -> PyResult<Client> {
    let config = Config {
        storage_path,
        memory_limit,
        read_only,
        backend_kind: parse_backend_kind(backend)?,
        ..Default::default()
    };
    let engine = py
        .detach(move || Embedded::open_with_config(config))
        .map_err(map_vanta_error)?;
    Ok(Client {
        engine,
        op_gate: OpGate::new(),
    })
}

// ---------------------------------------------------------------------------
// Domain sub-clients (SDKB-03)
//
// Read-only grouping of ALREADY-EXPOSED flat methods by domain, per the
// canonical map `docs/api/BINDINGS_NAMESPACES.md`. Delegation only — zero new
// logic (D43). Each client holds a strong ref to its parent [`Client`]; a
// fresh instance is built on every property access, so no reference cycle
// outlives the reference the caller keeps.
// ---------------------------------------------------------------------------

/// Grouped memory-record operations (``db.memory.*``): namespace+key records,
/// hybrid and pure-ANN search, supersede, snippets, TTL housekeeping.
#[pyclass]
struct MemoryClient {
    /// Parent database handle every call is forwarded to.
    db: Py<Client>,
}

/// Grouped graph operations (``db.graph.*``): node/edge CRUD and traversals.
///
/// Node CRUD uses the canonical cross-binding names ``insert_node``/
/// ``get_node``/``delete_node`` (``id: u128``) — bare ``insert``/``get``/
/// ``delete`` are gone from the client surface (W1/API-02). Memory records
/// live at ``db.memory.get``/``db.memory.delete`` (namespace+key); see
/// ``docs/api/BINDINGS_NAMESPACES.md`` § naming hazard.
#[pyclass]
struct GraphClient {
    /// Parent database handle every call is forwarded to.
    db: Py<Client>,
}

/// Catch-all system operations (``db.system.*``): lifecycle, capabilities,
/// hardware profile, metrics, IQL query engine, index maintenance, import/export.
#[pyclass]
struct SystemClient {
    /// Parent database handle every call is forwarded to.
    db: Py<Client>,
}

/// Wiki summary-archive recovery (``db.wiki.*``).
#[pyclass]
struct WikiClient {
    /// Parent database handle every call is forwarded to.
    db: Py<Client>,
}

/// Generates pymethods that forward each listed call VERBATIM to the flat
/// method of the same name on the parent [`Client`]. The varargs/kwargs
/// pass-through makes the exposed signature identical by construction — the
/// flat method keeps doing all argument validation (single source of truth).
/// Entries shaped `alias => target` expose a clean anti-stutter name that
/// delegates to a differently-named flat method (AST-003).
macro_rules! forward_to_db {
    ($client:ident { $($method:ident),* $(,)? }) => {
        #[pymethods]
        impl $client {
            $(
                #[doc = concat!("Delegates to ``Client.", stringify!($method), "`` — same signature, same result.")]
                #[pyo3(signature = (*args, **kwargs))]
                fn $method<'py>(
                    &self,
                    py: Python<'py>,
                    args: &Bound<'py, PyTuple>,
                    kwargs: Option<&Bound<'py, PyDict>>,
                ) -> PyResult<Bound<'py, PyAny>> {
                    self.db.bind(py).call_method(stringify!($method), args, kwargs)
                }
            )*
        }
    };
    ($client:ident { $($method:ident),* $(,)? ; $($alias:ident => $target:ident),* $(,)? }) => {
        #[pymethods]
        impl $client {
            $(
                #[doc = concat!("Delegates to ``Client.", stringify!($method), "`` — same signature, same result.")]
                #[pyo3(signature = (*args, **kwargs))]
                fn $method<'py>(
                    &self,
                    py: Python<'py>,
                    args: &Bound<'py, PyTuple>,
                    kwargs: Option<&Bound<'py, PyDict>>,
                ) -> PyResult<Bound<'py, PyAny>> {
                    self.db.bind(py).call_method(stringify!($method), args, kwargs)
                }
            )*
            $(
                #[doc = concat!("Clean alias of ``Client.", stringify!($target), "`` — same signature, same result.")]
                #[pyo3(signature = (*args, **kwargs))]
                fn $alias<'py>(
                    &self,
                    py: Python<'py>,
                    args: &Bound<'py, PyTuple>,
                    kwargs: Option<&Bound<'py, PyDict>>,
                ) -> PyResult<Bound<'py, PyAny>> {
                    self.db.bind(py).call_method(stringify!($target), args, kwargs)
                }
            )*
        }
    };
    // AST-012: forwards + REAL methods in ONE #[pymethods] block (PyO3
    // rejects two #[pymethods] impls for the same type — E0119). The
    // `with { ... }` items are pasted verbatim: full-signature methods whose
    // bodies reach the engine via `self.db` (single implementation, no
    // string-dispatch hop, no logic duplication).
    ($client:ident { $($method:ident),* $(,)? } with { $($real:tt)* }) => {
        #[pymethods]
        impl $client {
            $(
                #[doc = concat!("Delegates to ``Client.", stringify!($method), "`` — same signature, same result.")]
                #[pyo3(signature = (*args, **kwargs))]
                fn $method<'py>(
                    &self,
                    py: Python<'py>,
                    args: &Bound<'py, PyTuple>,
                    kwargs: Option<&Bound<'py, PyDict>>,
                ) -> PyResult<Bound<'py, PyAny>> {
                    self.db.bind(py).call_method(stringify!($method), args, kwargs)
                }
            )*
            $($real)*
        }
    };
}

forward_to_db!(MemoryClient {
    put,
    put_batch,
    put_batch_raw,
    delete_by_filter,
    forget,
    count,
    similar_to_key,
    search,
    search_multi,
    search_vector,
    search_batch,
    search_batch_requests,
    explain_memory_search,
    supersede,
    generate_snippet,
    purge_expired,
    list_namespaces,
} with {
    // AST-012 (anti-stutter, paridad TS `MemoryClient.put/get/delete/search`):
    // `get`/`list`/`delete` son métodos REALES (cuerpos movidos desde el
    // flat — 1 sola implementación, sin duplicar lógica). Sin aliases.
    /// Get a namespace-scoped persistent memory record.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during storage read.
    ///
    /// Args:
    ///     namespace: Namespace the record belongs to.
    ///     key: Record key within the namespace.
    ///
    /// Returns:
    ///     The record, or None if no matching record exists.
    ///
    /// Raises:
    ///     StorageError: If the storage cannot be read.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.memory.put("agent/main", "task-1", "organize the backlog")
    ///     >>> record = db.memory.get("agent/main", "task-1")
    ///     >>> record.payload
    ///     'organize the backlog'
    ///     >>> db.memory.get("agent/main", "missing") is None
    ///     True
    ///     ```
    fn get(
        &self,
        py: Python,
        namespace: &str,
        key: &str,
    ) -> PyResult<Option<VantaPyMemoryRecord>> {
        let db = self.db.bind(py);
        let client = db.borrow();
        let _g = enter(&client.op_gate)?;
        let engine = client.engine.clone();
        let n = namespace.to_string();
        let k = key.to_string();
        let record = py.detach(move || engine.get(&n, &k)).map_err(map_vanta_error)?;
        match record {
            Some(record) => Ok(Some(VantaPyMemoryRecord::new(record))),
            None => Ok(None),
        }
    }

    /// Delete a namespace-scoped persistent memory record.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during storage delete.
    ///
    /// Args:
    ///     namespace: Namespace the record belongs to.
    ///     key: Record key within the namespace.
    ///
    /// Returns:
    ///     bool: True if a record was deleted, False if no matching record existed.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.memory.put("agent/main", "temp", "delete me")
    ///     >>> db.memory.delete("agent/main", "temp")
    ///     True
    ///     >>> db.memory.get("agent/main", "temp") is None
    ///     True
    ///     ```
    fn delete(&self, py: Python, namespace: &str, key: &str) -> PyResult<bool> {
        let db = self.db.bind(py);
        let client = db.borrow();
        let _g = enter(&client.op_gate)?;
        let engine = client.engine.clone();
        let namespace = namespace.to_string();
        let key = key.to_string();
        py.detach(move || engine.delete(&namespace, &key)).map_err(map_vanta_error)
    }

    /// List namespace-scoped persistent memory records.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during storage scan.
    ///
    /// Args:
    ///     namespace: Namespace to list records from.
    ///     filters: Optional dict of metadata field values to filter on.
    ///     limit: Maximum number of records to return (default 100).
    ///     cursor: Optional pagination cursor returned as ``next_cursor`` from a
    ///         previous page.
    ///
    /// Returns:
    ///     VantaListResult: A page of records with ``records``, ``total_count``,
    ///     and ``next_cursor`` properties. Iterate or index into the result to
    ///     access ``MemoryRecord`` items.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.memory.put("agent/main", "task-1", "alpha", metadata={"category": "task"})
    ///     >>> db.memory.put("agent/main", "task-2", "beta", metadata={"category": "task"})
    ///     >>> page = db.memory.list("agent/main", filters={"category": "task"})
    ///     >>> len(page)
    ///     2
    ///     >>> page[0].key
    ///     'task-1'
    ///     ```
    #[pyo3(signature = (namespace, filters=None, limit=100, cursor=None, exclude_superseded=false, as_of_ms=None, valid_window=None, include_quarantined=false, min_confidence=None))]
    fn list(
        &self,
        py: Python,
        namespace: &str,
        filters: Option<&Bound<'_, PyDict>>,
        limit: usize,
        cursor: Option<usize>,
        exclude_superseded: bool,
        as_of_ms: Option<u64>,
        valid_window: Option<&Bound<'_, PyDict>>,
        include_quarantined: bool,
        min_confidence: Option<f32>,
    ) -> PyResult<VantaPyListResult> {
        let db = self.db.bind(py);
        let client = db.borrow();
        let _g = enter(&client.op_gate)?;
        let namespace = namespace.to_string();
        let filters_meta = py_dict_to_metadata(filters)?;
        let valid_window = py_valid_window(valid_window)?;
        let engine = client.engine.clone();
        let page = py
            .detach(move || {
                engine.list(
                    &namespace,
                    MemoryListOptions {
                        #[allow(deprecated)]
                        filters: filters_meta,
                        filter_ops: None,
                        limit,
                        cursor,
                        exclude_superseded,
                        // SCH-07: temporal + quarantine + confidence params
                        // (ADR-046 §D2/§D3/§D5) — same wire names as the SDK.
                        as_of_ms,
                        valid_window,
                        include_quarantined,
                        min_confidence,
                    },
                )
            })
            .map_err(map_vanta_error)?;

        let records: Vec<VantaPyMemoryRecord> = page
            .records
            .into_iter()
            .map(VantaPyMemoryRecord::new)
            .collect();

        Ok(VantaPyListResult::new(records, page.next_cursor))
    }
});

forward_to_db!(GraphClient {
    // W1/API-02: canonical node-level names (WASM `insert_node`/`get_node`/
    // `delete_node`, TS `insertNode`/`getNode`/`deleteNode`). The former bare
    // `insert`/`get`/`delete` flat methods were removed (breaking rename).
    insert_node,
    get_node,
    delete_node,
    add_edge,
    graph_bfs,
    graph_bfs_filtered,
    graph_dfs,
    graph_topological_sort,
    graph_is_dag,
    graph_page_rank,
    graph_degree_centrality
});

forward_to_db!(SystemClient {
    capabilities,
    hardware_profile,
    operational_metrics,
    query,
    query_structured,
    flush,
    compact_wal,
    compact_layout,
    rebuild_index,
    reindex_hnsw_from_text,
    repair_text_index,
    audit_text_index,
    export_namespace,
    export_all,
    verify_export_integrity,
    embed_texts,
    embedding_health,
    import_file,
    bulk_import,
    bulk_import_bytes,
    close,
});

forward_to_db!(WikiClient {
    recover_archived_nodes
});

/// Parse one Python record object (dict) into a [`MemoryInput`].
///
/// W1/API-02 — the ``put_batch`` array-of-objects shape. Keys mirror the
/// ``put()`` keyword arguments:
///
/// - ``key`` (required, non-empty string)
/// - ``namespace`` (optional, defaults to ``"default"``)
/// - ``payload`` (optional, defaults to ``""``)
/// - ``metadata`` (optional dict; same scalar coercion as ``put()``)
/// - ``vector`` (optional list of floats or NumPy array)
/// - ``ttl_ms`` (optional int)
/// - ``sparse_vector`` (optional dict of ``u32`` dim → weight)
/// - ``confidence`` (optional float in ``[0,1]`` — declared confidence for
///   asserted records, ADR-046 §D4; range validated at the core boundary)
fn record_to_memory_input(py: Python<'_>, record: &Bound<'_, PyAny>) -> PyResult<MemoryInput> {
    let dict = record.cast::<PyDict>().map_err(|_| {
        PyTypeError::new_err(
            "put_batch: each record must be a dict, e.g. \
             {\"namespace\": \"ns\", \"key\": \"k\", \"payload\": \"p\"}",
        )
    })?;

    let key: String = dict
        .get_item("key")?
        .ok_or_else(|| PyValueError::new_err("put_batch: record is missing required key 'key'"))?
        .extract()?;

    let namespace: String = match dict.get_item("namespace")? {
        Some(v) if !v.is_none() => v.extract()?,
        _ => "default".to_string(),
    };
    let payload: String = match dict.get_item("payload")? {
        Some(v) if !v.is_none() => v.extract()?,
        _ => String::new(),
    };

    let mut input = MemoryInput::new(namespace, key, payload);

    if let Some(meta) = dict.get_item("metadata")? {
        if !meta.is_none() {
            let meta = meta
                .cast::<PyDict>()
                .map_err(|_| PyTypeError::new_err("put_batch: record 'metadata' must be a dict"))?;
            input.metadata = py_dict_to_metadata(Some(meta))?;
        }
    }
    if let Some(vec) = dict.get_item("vector")? {
        if !vec.is_none() {
            input.vector = Some(extract_vector(&vec, py)?);
        }
    }
    if let Some(ttl) = dict.get_item("ttl_ms")? {
        if !ttl.is_none() {
            input.ttl_ms = Some(ttl.extract::<u64>()?);
        }
    }
    if let Some(sparse) = dict.get_item("sparse_vector")? {
        if !sparse.is_none() {
            let sparse = sparse.cast::<PyDict>().map_err(|_| {
                PyTypeError::new_err("put_batch: record 'sparse_vector' must be a dict")
            })?;
            input.sparse_vector = py_dict_to_sparse_vector(Some(sparse))?;
        }
    }
    if let Some(conf) = dict.get_item("confidence")? {
        if !conf.is_none() {
            input.confidence = Some(conf.extract::<f32>().map_err(|_| {
                PyTypeError::new_err("put_batch: record 'confidence' must be a float in [0,1]")
            })?);
        }
    }

    Ok(input)
}

// ---------------------------------------------------------------------------
// Cognitive layer (DIST-02): vanta-memory glue
//
// Thin wrappers over `vanta-memory` (L0 capture + recall). All logic lives in
// the crate (api-contract R-8): this section parses Python arguments, releases
// the GIL, and maps the crate's result structs to plain dicts — the same
// mirror shape the desktop host consumes
// (`desktop/src-tauri/src/commands/memory.rs`).
// ---------------------------------------------------------------------------

/// Parse one Python message dict into a `RawMessage`.
fn parse_raw_message(index: usize, msg: &Bound<'_, PyAny>) -> PyResult<RawMessage> {
    let dict = msg.cast::<PyDict>().map_err(|_| {
        PyTypeError::new_err(format!(
            "messages[{index}] must be a dict with 'role' and 'content'"
        ))
    })?;
    let role = dict
        .get_item("role")?
        .ok_or_else(|| PyValueError::new_err(format!("messages[{index}] is missing 'role'")))?
        .extract::<String>()
        .map_err(|_| PyTypeError::new_err(format!("messages[{index}]['role'] must be a str")))?;
    let content = dict
        .get_item("content")?
        .ok_or_else(|| PyValueError::new_err(format!("messages[{index}] is missing 'content'")))?
        .extract::<String>()
        .map_err(|_| PyTypeError::new_err(format!("messages[{index}]['content'] must be a str")))?;
    let id = match dict.get_item("id")? {
        Some(value) if !value.is_none() => Some(value.extract::<String>().map_err(|_| {
            PyTypeError::new_err(format!("messages[{index}]['id'] must be a str or None"))
        })?),
        _ => None,
    };
    let timestamp_ms = match dict.get_item("timestamp_ms")? {
        Some(value) if !value.is_none() => Some(value.extract::<u64>().map_err(|_| {
            PyTypeError::new_err(format!(
                "messages[{index}]['timestamp_ms'] must be an int or None"
            ))
        })?),
        _ => None,
    };
    Ok(RawMessage {
        id,
        role,
        content,
        timestamp_ms,
    })
}

/// Parse the Python `scope` argument into a `RecallScope` (default: agent).
fn parse_recall_scope(value: Option<&str>) -> PyResult<RecallScope> {
    match value {
        None | Some("agent") => Ok(RecallScope::Agent),
        Some("session") => Ok(RecallScope::Session),
        Some("team") => Ok(RecallScope::Team),
        Some(other) => Err(PyValueError::new_err(format!(
            "Unknown recall scope \"{other}\" — known values: session, agent, team"
        ))),
    }
}

/// Map an L0 capture error into the Python exception hierarchy.
fn map_l0_error(err: L0Error) -> PyErr {
    match err {
        L0Error::Vanta(core) => map_vanta_error(core),
        L0Error::InvalidRole(role) => PyValueError::new_err(format!("invalid L0 role: {role}")),
        L0Error::Cursor(cursor) => with_err_meta(
            CorruptError::new_err(format!("malformed cursor payload: {cursor}")),
            "VANTADB_CORRUPT",
            false,
            Some("Repair or remove the malformed persisted L0 cursor, or restore from backup"),
        ),
    }
}

/// Map a recall error into the Python exception hierarchy.
///
/// FIND-258: the nested wrappers (`Persona`/`Scene`/`Profile`) also carry a
/// core `vantadb::error::Error` via `#[from]` chains (call-sites with `?` in
/// `perform_auto_recall_governed`). Delegating those to `map_vanta_error`
/// preserves the `VANTADB_*` `code`/`retriable`/`hint` contract instead of
/// collapsing to a bare `RuntimeError` — the same chain-walk precedent as
/// the desktop host (ERR-DESK-01, `desktop/src-tauri/src/commands/memory.rs`).
fn map_recall_error(err: RecallError) -> PyErr {
    use vanta_memory::core::persona::PersonaError;
    use vanta_memory::core::profile::ProfileSyncError;
    use vanta_memory::core::scene::SceneError;
    let msg = err.to_string();
    match err {
        // Chains that end in a core error delegate to `map_vanta_error` so the
        // typed subclass + `VANTADB_*` code cross the binding intact.
        RecallError::Vanta(core)
        | RecallError::Persona(PersonaError::Vanta(core))
        | RecallError::Scene(SceneError::Vanta(core))
        | RecallError::Profile(ProfileSyncError::Vanta(core))
        | RecallError::Profile(ProfileSyncError::Persona(PersonaError::Vanta(core))) => {
            map_vanta_error(core)
        }
        // A persisted payload that fails to deserialize is data corruption —
        // coherent with `L0Error::Cursor` → `CorruptError` (FIND-258).
        RecallError::MalformedRecord(_)
        | RecallError::Persona(PersonaError::Serde(_))
        | RecallError::Scene(SceneError::Serde(_))
        | RecallError::Profile(ProfileSyncError::Serde(_))
        | RecallError::Profile(ProfileSyncError::Persona(PersonaError::Serde(_))) => with_err_meta(
            CorruptError::new_err(format!("memory recall failed: {msg}")),
            "VANTADB_CORRUPT",
            false,
            Some("Repair or remove the malformed persisted memory record, or restore from backup"),
        ),
        #[allow(unreachable_patterns)]
        _ => with_err_meta(
            Error::new_err(format!("memory recall failed: {msg}")),
            "VANTADB_IO_ERROR",
            false,
            None,
        ),
    }
}

/// Effective recall mode as its wire tag (TDAM `cfg.recall.strategy`).
fn recall_mode_tag(mode: RecallMode) -> &'static str {
    match mode {
        RecallMode::Keyword => "keyword",
        RecallMode::Embedding => "embedding",
        RecallMode::Hybrid => "hybrid",
    }
}

/// Convert a recall result into a plain Python dict (mirror of the desktop
/// `RecallOutcome`; `RecallResult` is not `Serialize`).
fn recall_result_to_pydict(py: Python<'_>, result: RecallResult) -> PyResult<Py<PyAny>> {
    let dict = PyDict::new(py);
    dict.set_item("prepend_context", result.prepend_context)?;
    dict.set_item("append_system_context", result.append_system_context)?;
    let memories = PyList::empty(py);
    for memory in &result.recalled_memories {
        let entry = PyDict::new(py);
        entry.set_item("content", &memory.content)?;
        entry.set_item("score", memory.score)?;
        entry.set_item("type", &memory.memory_type)?;
        entry.set_item("source_namespace", &memory.source_namespace)?;
        entry.set_item("source_key", &memory.source_key)?;
        memories.append(entry)?;
    }
    dict.set_item("recalled_memories", memories)?;
    dict.set_item("persona", result.persona)?;
    dict.set_item("effective_mode", recall_mode_tag(result.effective_mode))?;
    Ok(dict.unbind().into())
}

#[pymethods]
impl Client {
    /// Create or open a VantaDB database.
    ///
    /// Args:
    ///     db_path: Path to the database directory. Pass ``":memory:"`` (or an
    ///         empty string) to create an in-memory database that is discarded
    ///         when the connection closes.
    ///     memory_limit_bytes: Optional memory budget in bytes for the Rust engine.
    ///         Isolates the DB's memory from Python's heap. If None, uses hardware
    ///         detection or VANTADB_MEMORY_LIMIT env var.
    ///     read_only: If True, opens the DB in read-only mode. Safe for multi-process
    ///         access when another process holds the write lock.
    ///     backend: Storage backend to use — ``"memory"``, ``"rocksdb"``, or None
    ///         (None selects the default persistent backend, fjall). Unknown values
    ///         raise ``ValueError``.
    ///
    /// Returns:
    ///     Client: A connected VantaDB database handle.
    ///
    /// Raises:
    ///     ValueError: If the database file has an incompatible format or the
    ///         configuration is invalid.
    ///     StorageError: If the database directory cannot be created or opened.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")  # in-memory engine
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> db.memory.get("agent/main", "task-1").payload
    ///     'alpha'
    ///     ```
    #[new]
    #[pyo3(signature = (db_path, memory_limit_bytes=None, read_only=false, backend=None))]
    fn new(
        py: Python<'_>,
        db_path: &str,
        memory_limit_bytes: Option<u64>,
        read_only: bool,
        backend: Option<&str>,
    ) -> PyResult<Self> {
        open_vantadb(
            py,
            db_path.to_string(),
            memory_limit_bytes,
            read_only,
            backend,
        )
    }

    /// Compute the deterministic 128-bit graph/storage node ID for a `(namespace, key)` pair.
    ///
    /// Use this ID when linking SDK memory records (`db.put(key, ..., namespace=ns)`)
    /// with graph edges (`db.add_edge(src_id, dst_id, ...)`).
    #[staticmethod]
    #[pyo3(signature = (namespace, key))]
    fn memory_node_id(namespace: &str, key: &str) -> u128 {
        vantadb::sdk::memory_node_id(namespace, key)
    }

    /// Insert a node with content and an optional embedding vector.
    ///
    /// Canonical name (W1/API-02): ``insert_node`` — same across WASM/TS/Node.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during node insert.
    ///
    /// Args:
    ///     id: Unique node identifier (u128).
    ///     content: Text content stored as a relational field.
    ///     vector: Embedding vector (list of floats). Pass empty list for no vector.
    ///     fields: Optional dict of additional relational fields.
    ///
    /// Returns:
    ///     None
    ///
    /// Raises:
    ///     TypeError: If ``vector`` is not a list of floats or ``fields`` contains
    ///         unsupported value types.
    ///     ValueError: If the node ID already exists, the vector dimension is
    ///         inconsistent, or another validation error occurs.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.insert_node(1, "first node", [0.1, 0.2, 0.3], {"kind": "note"})
    ///     >>> db.get_node(1)["fields"]["kind"]
    ///     'note'
    ///     ```
    #[pyo3(signature = (id, content, vector, fields=None))]
    fn insert_node(
        &self,
        py: Python,
        id: u128,
        content: &str,
        vector: &Bound<'_, PyAny>,
        fields: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let mut input = NodeInput::new(id);
        input.content = Some(content.to_string());
        let v = extract_vector(vector, py)?;
        input.vector = (!v.is_empty()).then_some(v);

        if let Some(extra) = fields {
            for (key, value) in extra.iter() {
                let k: String = key.extract()?;
                input.fields.insert(k, py_any_to_value(&value)?);
            }
        }

        let engine = self.engine.clone();
        // PERF-24: GIL RELEASED — pure Rust node insert + WAL write
        py.detach(move || engine.insert_node(input))
            .map_err(map_vanta_error)?;

        Ok(())
    }

    /// Insert or update multiple namespace-scoped records from a list of dicts.
    ///
    /// Canonical shape (W1/API-02): an **array of objects**, mirroring the WASM
    /// `put_batch` / TS `putBatch` / Node `putBatch` wire shape. Each dict
    /// mirrors the ``put()`` keyword arguments:
    ///
    /// ```
    /// db.put_batch([
    ///     {"namespace": "ns", "key": "k1", "payload": "p1",
    ///      "metadata": {"f": "v"}, "vector": [0.1]*384, "ttl_ms": None},
    ///     {"namespace": "ns", "key": "k2", "payload": "p2"},
    /// ])
    /// ```
    ///
    /// ``key`` is required; ``namespace`` defaults to ``"default"``,
    /// ``payload`` to ``""``, and ``metadata``/``vector``/``ttl_ms`` are
    /// optional (same scalar coercion as ``put()`` via ``py_dict_to_metadata``).
    /// Records of one batch may route into different namespaces by setting
    /// each dict's ``namespace`` (ERR-030 routing, per record).
    ///
    /// ``confidence`` (FIND-199) declares a batch-level confidence in ``[0,1]``
    /// for asserted records (ADR-046 §D4); a per-record ``"confidence"`` dict
    /// key takes precedence over the batch default. Range/finiteness are
    /// validated at the core boundary (``ValidationError``).
    ///
    /// For zero-copy ingestion of a 2D NumPy vector matrix, use
    /// ``put_batch_raw`` (PERF-15 buffer path, unchanged).
    ///
    /// Returns a list of ``MemoryRecord`` objects in input order.
    #[pyo3(signature = (records, confidence=None))]
    fn put_batch(
        &self,
        py: Python,
        records: Vec<Bound<'_, PyAny>>,
        confidence: Option<f32>,
    ) -> PyResult<Vec<VantaPyMemoryRecord>> {
        let _g = enter(&self.op_gate)?;

        let mut inputs = Vec::with_capacity(records.len());
        for record in records {
            let mut input = record_to_memory_input(py, &record)?;
            // Batch-level default: applies only where the record does not
            // declare its own "confidence" (FIND-199).
            if input.confidence.is_none() {
                input.confidence = confidence;
            }
            inputs.push(input);
        }

        let engine = self.engine.clone();
        let records = py
            .detach(move || engine.put_batch(inputs))
            .map_err(map_vanta_error)?;
        Ok(records.into_iter().map(VantaPyMemoryRecord::new).collect())
    }

    /// Insert or update multiple namespace-scoped records using a 2D NumPy array
    /// for zero-copy, per-row-avoidant vector input.
    ///
    /// Accepts `vectors` as a 2D PyBuffer (e.g. a NumPy float32 array of shape
    /// ``[N, D]``). ``keys`` is required; other fields are optional parallel Vecs.
    /// All Vecs must have length N matching ``vectors.shape[0]``.
    ///
    /// Returns a list of record dicts in the same order as inputs.
    // PyO3 keyword argument binding requires matching function parameters in Rust.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (vectors, keys, payloads = None, metadatas = None, namespaces = None, ttls = None))]
    fn put_batch_raw(
        &self,
        py: Python,
        vectors: &Bound<'_, PyAny>,
        keys: Vec<String>,
        payloads: Option<Vec<String>>,
        metadatas: Option<Vec<Option<Py<PyAny>>>>,
        namespaces: Option<Vec<String>>,
        ttls: Option<Vec<Option<u64>>>,
    ) -> PyResult<Vec<VantaPyMemoryRecord>> {
        let _g = enter(&self.op_gate)?;
        /// Build MemoryInput vector from per-row parameters and a vector getter.
        fn build_inputs(
            nrows: usize,
            _ndims: usize,
            keys: &[String],
            payloads: &Option<Vec<String>>,
            metadatas: &Option<Vec<Option<Py<PyAny>>>>,
            namespaces: &Option<Vec<String>>,
            ttls: &Option<Vec<Option<u64>>>,
            py: Python,
            get_vector: &dyn Fn(usize) -> Vec<f32>,
        ) -> PyResult<Vec<MemoryInput>> {
            let mut inputs = Vec::with_capacity(nrows);
            for i in 0..nrows {
                let namespace = match namespaces {
                    Some(ns) => ns[i].clone(),
                    None => "default".to_string(),
                };
                let key = keys[i].clone();
                let payload = match payloads {
                    Some(p) => p[i].clone(),
                    None => String::new(),
                };

                let mut input = MemoryInput::new(namespace, key, payload);

                if let Some(all_meta) = metadatas {
                    if let Some(meta_obj) = &all_meta[i] {
                        let any_bound = meta_obj.bind(py);
                        let dict: &Bound<'_, PyDict> = any_bound.cast::<PyDict>()?;
                        input.metadata = py_dict_to_metadata(Some(dict))?;
                    }
                }

                if let Some(ttl_list) = ttls {
                    input.ttl_ms = ttl_list[i];
                }

                input.vector = Some(get_vector(i));
                inputs.push(input);
            }
            Ok(inputs)
        }

        // PERF-15: zero-copy f32 buffer path — avoids intermediate Vec<f32> allocation
        if let Ok(buf) = PyBuffer::<f32>::get(vectors) {
            let shape: &[usize] = buf.shape();
            if shape.len() != 2 {
                return Err(PyValueError::new_err(
                    "vectors must be a 2D array (shape [N, D])",
                ));
            }
            let nrows = shape[0];
            let ndims = shape[1];

            if nrows != keys.len() {
                return Err(PyValueError::new_err(format!(
                    "vectors.shape[0] ({}) must equal keys.len() ({})",
                    nrows,
                    keys.len()
                )));
            }
            check_lens(&payloads, &metadatas, &namespaces, &ttls, nrows)?;

            if buf.is_c_contiguous() {
                if let Some(slice) = buf.as_slice(py) {
                    let view = FlatBufferView::new(slice, nrows, ndims);
                    let inputs = build_inputs(
                        nrows,
                        ndims,
                        &keys,
                        &payloads,
                        &metadatas,
                        &namespaces,
                        &ttls,
                        py,
                        &|i| view.row_to_vec(i),
                    )?;
                    let engine = self.engine.clone();
                    let records = py
                        .detach(move || engine.put_batch(inputs))
                        .map_err(map_vanta_error)?;
                    return Ok(records.into_iter().map(VantaPyMemoryRecord::new).collect());
                }
            }

            // Fallback: f32 buffer not contiguous or as_slice failed
            let flat = buf.to_vec(py)?;
            let inputs = build_inputs(
                nrows,
                ndims,
                &keys,
                &payloads,
                &metadatas,
                &namespaces,
                &ttls,
                py,
                &|i| {
                    let start = i * ndims;
                    flat[start..start + ndims].to_vec()
                },
            )?;
            let engine = self.engine.clone();
            let records = py
                .detach(move || engine.put_batch(inputs))
                .map_err(map_vanta_error)?;
            return Ok(records.into_iter().map(VantaPyMemoryRecord::new).collect());
        }

        // Fallback: f64 buffer — downcast to f32
        if let Ok(buf) = PyBuffer::<f64>::get(vectors) {
            let shape: &[usize] = buf.shape();
            if shape.len() != 2 {
                return Err(PyValueError::new_err(
                    "vectors must be a 2D array (shape [N, D])",
                ));
            }
            let nrows = shape[0];
            let ndims = shape[1];

            if nrows != keys.len() {
                return Err(PyValueError::new_err(format!(
                    "vectors.shape[0] ({}) must equal keys.len() ({})",
                    nrows,
                    keys.len()
                )));
            }
            check_lens(&payloads, &metadatas, &namespaces, &ttls, nrows)?;

            let flat_f64 = buf.to_vec(py)?;
            let flat: Vec<f32> = flat_f64.into_iter().map(|x| x as f32).collect();
            let inputs = build_inputs(
                nrows,
                ndims,
                &keys,
                &payloads,
                &metadatas,
                &namespaces,
                &ttls,
                py,
                &|i| {
                    let start = i * ndims;
                    flat[start..start + ndims].to_vec()
                },
            )?;
            let engine = self.engine.clone();
            let records = py
                .detach(move || engine.put_batch(inputs))
                .map_err(map_vanta_error)?;
            return Ok(records.into_iter().map(VantaPyMemoryRecord::new).collect());
        }

        Err(PyTypeError::new_err(
            "Expected a 2D NumPy array (buffer protocol)",
        ))
    }

    /// Put or update a namespace-scoped persistent memory record.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during storage write
    /// and index update.
    ///
    /// Args:
    ///     namespace: Namespace that groups related records.
    ///     key: Unique record key within the namespace. Reusing an existing key
    ///         updates the stored record.
    ///     payload: Text payload stored with the record.
    ///     metadata: Optional dict of scalar values (str, int, float, bool,
    ///         datetime, list, or None) used for filtering.
    ///     vector: Optional embedding vector (list of floats or NumPy array).
    ///     ttl_ms: Optional time-to-live in milliseconds; the record expires
    ///         after this duration.
    ///     sparse_vector: Optional dict of sparse term weights keyed by ``u32``
    ///         dimension id (``{7: 1.5, 42: 0.75}``); participates in sparse-dot
    ///         search alongside the dense vector. Empty/None skips sparse.
    ///     confidence: Optional declared confidence in ``[0,1]`` for asserted
    ///         records (ADR-046 §D4, FIND-199); ``None`` = default ``D_a``
    ///         (1.0). Out-of-range/non-finite values are rejected by the core
    ///         boundary (``ValidationError``), never clamped.
    ///
    /// Returns:
    ///     MemoryRecord: The stored record, exposing ``namespace``, ``key``,
    ///     ``payload``, ``metadata``, ``vector``, ``created_at_ms``,
    ///     ``updated_at_ms``, ``version``, ``node_id``, and ``expires_at_ms``.
    ///
    /// Raises:
    ///     TypeError: If ``vector`` is not a list of floats or ``metadata``
    ///         contains unsupported value types.
    ///     ValueError: If the vector dimension is inconsistent with the index or
    ///         validation fails.
    ///     StorageError: If the write cannot be persisted (WAL or storage I/O failure).
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> record = db.put("agent/main", "task-1", "organize the backlog",
    ///     ...                  metadata={"category": "task"}, vector=[1.0, 0.0, 0.0])
    ///     >>> record.key
    ///     'task-1'
    ///     >>> record["metadata"]["category"]
    ///     'task'
    ///     ```

    // PyO3 keyword argument binding requires matching function parameters in Rust.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (namespace, key, payload, metadata=None, vector=None, ttl_ms=None, sparse_vector=None, confidence=None))]
    fn put(
        &self,
        py: Python,
        namespace: &str,
        key: &str,
        payload: &str,
        metadata: Option<&Bound<'_, PyDict>>,
        vector: Option<&Bound<'_, PyAny>>,
        ttl_ms: Option<u64>,
        sparse_vector: Option<&Bound<'_, PyDict>>,
        confidence: Option<f32>,
    ) -> PyResult<VantaPyMemoryRecord> {
        let _g = enter(&self.op_gate)?;
        let mut input = MemoryInput::new(namespace, key, payload);
        input.metadata = py_dict_to_metadata(metadata)?;
        input.ttl_ms = ttl_ms;
        input.vector = match vector {
            Some(v) => {
                let vec = extract_vector(v, py)?;
                (!vec.is_empty()).then_some(vec)
            }
            None => None,
        };
        input.sparse_vector = py_dict_to_sparse_vector(sparse_vector)?;
        // FIND-199: opt-in declared confidence; the core boundary enforces
        // finite ∈ [0,1] (ADR-046 §D4 — ValidationError, never clamped).
        input.confidence = confidence;

        let engine = self.engine.clone();
        // PERF-24: GIL RELEASED — pure Rust storage write + index update
        let record = py
            .detach(move || engine.put(input))
            .map_err(map_vanta_error)?;
        Ok(VantaPyMemoryRecord::new(record))
    }

    /// Delete all memory records in a namespace matching a metadata filter.
    ///
    /// The filter follows the canonical cross-SDK operator format: a flat value
    /// is an implicit ``$eq`` (``{"lang": "en"}``), and a nested dict selects an
    /// operator per key (``{"score": {"$gte": 50}}``). Supported operators:
    /// ``$eq``, ``$neq``, ``$gt``, ``$gte``, ``$lt``, ``$lte``.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during deletion.
    ///
    /// Args:
    ///     namespace: Namespace to delete within.
    ///     filters: Metadata filter dict. Must not be empty — the core rejects
    ///         an empty filter to prevent accidental full-namespace deletion.
    ///
    /// Returns:
    ///     int: Number of records deleted.
    ///
    /// Raises:
    ///     ValueError: If ``filters`` is empty or contains an unknown operator.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> deleted = db.delete_by_filter("agent/main", {"category": "draft"})
    ///     >>> deleted
    ///     2
    ///     ```
    fn delete_by_filter(
        &self,
        py: Python,
        namespace: &str,
        filters: &Bound<'_, PyDict>,
    ) -> PyResult<u64> {
        let _g = enter(&self.op_gate)?;
        let (filter_ops, filter_any) = py_dict_to_filter_ops(Some(filters))?;
        let engine = self.engine.clone();
        let namespace = namespace.to_string();
        py.detach(move || engine.delete_by_filter_with_any(&namespace, filter_ops, filter_any))
            .map_err(map_vanta_error)
    }

    /// Unified memory forgetting API.
    ///
    /// Args:
    ///     namespace: Namespace to forget records from.
    ///     target: Key string, filter dict, or query dict ({"text": "...", "top_k": 10, "min_score": 0.5}).
    ///     mode: "soft" (default), "hard", or "certified".
    ///
    /// Returns:
    ///     dict: Summary with "mode", "forgotten_count", "keys", and "certificates".
    #[pyo3(signature = (namespace, target, mode="soft"))]
    fn forget<'py>(
        &self,
        py: Python<'py>,
        namespace: &str,
        target: &Bound<'py, PyAny>,
        mode: &str,
    ) -> PyResult<Bound<'py, PyDict>> {
        let _g = enter(&self.op_gate)?;
        let forget_mode = match mode.to_ascii_lowercase().as_str() {
            "soft" => vantadb::ForgetMode::Soft,
            "hard" => vantadb::ForgetMode::Hard,
            "certified" => vantadb::ForgetMode::Certified,
            other => {
                return Err(pyo3::exceptions::PyValueError::new_err(format!(
                    "unknown forget mode '{other}', expected 'soft', 'hard', or 'certified'"
                )))
            }
        };

        let forget_target = if let Ok(key) = target.extract::<String>() {
            vantadb::ForgetTarget::Key(key)
        } else if let Ok(dict) = target.cast::<PyDict>() {
            if dict.is_empty() {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "forget target dict cannot be empty",
                ));
            }
            if let Some(text_val) = dict.get_item("text")? {
                let text = text_val.extract::<String>()?;
                let top_k = match dict.get_item("top_k")? {
                    Some(v) if !v.is_none() => clamp_top_k(v.extract::<usize>()?),
                    _ => clamp_top_k(10),
                };
                let min_score = match dict.get_item("min_score")? {
                    Some(v) if !v.is_none() => v.extract::<f32>()?,
                    _ => 0.0,
                };
                vantadb::ForgetTarget::Query {
                    text,
                    top_k,
                    min_score,
                }
            } else if let Some(key_val) = dict.get_item("key")? {
                vantadb::ForgetTarget::Key(key_val.extract::<String>()?)
            } else {
                let meta = py_dict_to_metadata(Some(dict))?;
                vantadb::ForgetTarget::Filter(meta)
            }
        } else {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "target must be a str (key) or a dict (filter or query)",
            ));
        };

        let engine = self.engine.clone();
        let ns = namespace.to_string();
        let report = py
            .detach(move || engine.forget(&ns, forget_target, forget_mode))
            .map_err(map_vanta_error)?;

        let result = PyDict::new(py);
        let mode_str = match report.mode {
            vantadb::ForgetMode::Soft => "soft",
            vantadb::ForgetMode::Hard => "hard",
            vantadb::ForgetMode::Certified => "certified",
        };
        result.set_item("mode", mode_str)?;
        result.set_item("forgotten_count", report.forgotten_count)?;
        result.set_item("keys", report.keys)?;
        let certs_json: Vec<String> = report
            .certificates
            .iter()
            .filter_map(|c| serde_json::to_string(c).ok())
            .collect();
        result.set_item("certificates", certs_json)?;
        Ok(result)
    }

    /// Count memory records in a namespace, optionally filtered by metadata.
    ///
    /// The filter follows the canonical cross-SDK operator format (same as
    /// ``delete_by_filter``): flat value → implicit ``$eq``, or a nested dict of
    /// ``$op`` keys. Pass ``None`` (or omit) to count all records.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during the count.
    ///
    /// Args:
    ///     namespace: Namespace to count within.
    ///     filters: Optional metadata filter dict (default ``None`` = count all).
    ///
    /// Returns:
    ///     int: Number of matching records.
    ///
    /// Raises:
    ///     ValueError: If ``filters`` contains an unknown operator.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> db.count("agent/main")
    ///     3
    ///     >>> db.count("agent/main", {"category": "task"})
    ///     2
    ///     ```
    #[pyo3(signature = (namespace, filters=None))]
    fn count(
        &self,
        py: Python,
        namespace: &str,
        filters: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<u64> {
        let _g = enter(&self.op_gate)?;
        let (filter_ops, filter_any) = py_dict_to_filter_ops(filters)?;
        let filter_ops = if filter_ops.is_empty() {
            None
        } else {
            Some(filter_ops)
        };
        let engine = self.engine.clone();
        let namespace = namespace.to_string();
        py.detach(move || engine.count_with_filter_any(&namespace, filter_ops, filter_any))
            .map_err(map_vanta_error)
    }

    /// Index a source tree into ``namespace``.
    ///
    /// Walks ``path``, chunks each source file by symbol, and writes
    /// file-per-node memory records plus graph edges (``defines``,
    /// ``references``, ``calls``, ``imports``) into the target namespace so
    /// the ``code_*`` query surface can search and traverse the result.
    /// Idempotent by content hash; changed files reconcile stale symbols.
    ///
    /// GIL Policy: RELEASED - allows Python threads to run during indexing.
    ///
    /// Args:
    ///     namespace: Target memory namespace (dedicated, e.g. ``"code"``).
    ///     path: Root directory to scan.
    ///     max_files: Maximum files to index (default 200, capped at 2000).
    ///
    /// Returns:
    ///     `dict`: the index report (``indexed_files``, ``skipped_unchanged``,
    ///     ``symbols_indexed``, ``stale_symbols_removed``, ``files_skipped``,
    ///     ``truncated``, ``symbols_truncated``, ``orphans_removed``).
    ///
    /// Raises:
    ///     ValueError: if ``path`` is empty, contains NUL, escapes through
    ///         ``..`` or is not an existing directory.
    ///     RuntimeError: for engine-level failures.
    ///
    /// Example:
    ///     ```python
    ///     >>> db.code_index("code", ".")
    ///     {'indexed_files': 12, 'symbols_indexed': 90, ...}
    ///     ```
    #[pyo3(signature = (namespace, path, max_files=200))]
    fn code_index<'py>(
        &self,
        py: Python<'py>,
        namespace: &str,
        path: &str,
        max_files: usize,
    ) -> PyResult<Bound<'py, PyDict>> {
        let _g = enter(&self.op_gate)?;
        let root = vantadb::storage::validate_index_root(path).map_err(map_vanta_error)?;
        let max_files = max_files.clamp(1, vantadb_code::MAX_MAX_FILES);
        let engine = self.engine.clone();
        let namespace = namespace.to_string();
        let report = py
            .detach(move || vantadb_code::index_repo(&engine, &namespace, &root, max_files))
            .map_err(|e| match e {
                vantadb_code::IndexError::Engine(core) => map_vanta_error(core),
                vantadb_code::IndexError::Path(msg) => PyValueError::new_err(msg),
            })?;
        let out = PyDict::new(py);
        out.set_item("namespace", report.namespace)?;
        out.set_item("root", report.root)?;
        out.set_item("indexed_files", report.indexed_files)?;
        out.set_item("skipped_unchanged", report.skipped_unchanged)?;
        out.set_item("symbols_indexed", report.symbols_indexed)?;
        out.set_item("stale_symbols_removed", report.stale_symbols_removed)?;
        out.set_item("files_skipped", report.files_skipped)?;
        out.set_item("truncated", report.truncated)?;
        out.set_item("symbols_truncated", report.symbols_truncated)?;
        out.set_item("orphans_removed", report.orphans_removed)?;
        Ok(out)
    }

    /// Search namespace-scoped memory records by vector similarity from an
    /// existing key, without supplying a query vector.
    ///
    /// Resolves the record at ``key``, reads its embedding, and runs a vector
    /// search. The source record itself is excluded from the results.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during HNSW traversal.
    ///
    /// Args:
    ///     namespace: Namespace to search within.
    ///     key: Key of the source record whose vector seeds the search.
    ///     top_k: Maximum number of hits to return (default 10). Clamped to
    ///         ``MAX_K`` (1000) with a warning when larger.
    ///
    /// Returns:
    ///     `list[SearchHit]`: Hits ordered by similarity, each exposing
    ///     ``key``, ``payload``, ``metadata``, ``vector``, ``score``, and
    ///     ``node_id`` properties.
    ///
    /// Raises:
    ///     RuntimeError: If the source ``key`` does not exist or has no vector
    ///         (``NoVectorForKey``), or for any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> hits = db.similar_to_key("agent/main", "task-1", top_k=5)
    ///     >>> hits[0].key
    ///     'task-2'
    ///     ```
    #[pyo3(signature = (namespace, key, top_k=10))]
    fn similar_to_key(
        &self,
        py: Python,
        namespace: &str,
        key: &str,
        top_k: usize,
    ) -> PyResult<Vec<VantaPySearchHit>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let namespace = namespace.to_string();
        let key = key.to_string();
        let hits = py
            .detach(move || engine.similar_to_key(&namespace, &key, clamp_top_k(top_k)))
            .map_err(map_vanta_error)?;
        hits.into_iter()
            .map(|hit| {
                Ok(VantaPySearchHit {
                    inner: hit.record,
                    score: hit.score,
                })
            })
            .collect()
    }

    /// Search namespace-scoped persistent memory records by vector + filters.
    ///
    /// Combines ANN vector search with optional metadata filters and an optional
    /// lexical text query (hybrid search).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during distance
    /// computation and HNSW traversal.
    ///
    /// Args:
    ///     namespace: Namespace to search within.
    ///     query_vector: Query embedding vector (list of floats or NumPy array).
    ///     filters: Optional dict of metadata field values to filter on.
    ///     text_query: Optional full-text query to combine with the vector search.
    ///     top_k: Maximum number of hits to return (default 10). Clamped to
    ///         ``MAX_K`` (1000) with a warning when larger.
    ///     distance_metric: Distance metric — ``"cosine"`` (default) or
    ///         ``"euclidean"``. Unknown values fall back to cosine with a warning.
    ///     explain: If True, include search explanation data on each hit
    ///         (default False).
    ///     query_sparse: Optional dict of sparse query weights keyed by ``u32``
    ///         dimension id (``{7: 1.5}``); fused with dense/text scores.
    ///         Pass an empty ``query_vector`` with ``text_query`` for
    ///         text-only (BM25) search.
    ///     group_by: Optional dict ``{"field": str, "group_size": int}``
    ///         (WIRE-08): after ranking, keep at most ``group_size`` hits
    ///         (default 1) per value of the metadata ``field``. Omitted = no
    ///         grouping. ``top_k`` caps total hits, not group count.
    ///
    /// Returns:
    ///     `list[SearchHit]`: Search hits ordered by relevance, each exposing
    ///     ``key``, ``payload``, ``metadata``, ``vector``, ``score``, and
    ///     ``node_id`` properties.
    ///
    /// Raises:
    ///     TypeError: If ``query_vector`` is not a list of floats or ``filters``
    ///         contains unsupported value types.
    ///     ValueError: If the vector dimension is inconsistent with the index or
    ///         validation fails.
    ///     StorageError: If the storage cannot be read.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "organize the backlog",
    ///     ...          vector=[1.0, 0.0, 0.0])
    ///     >>> hits = db.search("agent/main", [0.9, 0.1, 0.0], top_k=5)
    ///     >>> hits[0].key
    ///     'task-1'
    ///     >>> hits[0].score > 0.0
    ///     True
    ///     ```
    // PyO3 keyword argument binding requires matching function parameters in Rust.
    #[pyo3(signature = (namespace, query_vector=None, filters=None, text_query=None, top_k=10, distance_metric=None, method=None, explain=false, exclude_superseded=false, query_sparse=None, min_confidence=None, as_of_ms=None, valid_window=None, include_quarantined=false, group_by=None))]
    #[allow(clippy::too_many_arguments)]
    fn search(
        &self,
        py: Python,
        namespace: &str,
        query_vector: Option<&Bound<'_, PyAny>>,
        filters: Option<&Bound<'_, PyDict>>,
        text_query: Option<String>,
        top_k: usize,
        distance_metric: Option<&str>,
        method: Option<&str>,
        explain: bool,
        exclude_superseded: bool,
        query_sparse: Option<&Bound<'_, PyDict>>,
        min_confidence: Option<f32>,
        as_of_ms: Option<u64>,
        valid_window: Option<&Bound<'_, PyDict>>,
        include_quarantined: bool,
        group_by: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Vec<VantaPySearchHit>> {
        let _g = enter(&self.op_gate)?;
        let metric = parse_distance_metric(distance_metric)?;
        let method = parse_search_method(method)?;

        let query_vector = match query_vector {
            Some(v) if !v.is_none() => extract_vector(v, py)?,
            _ => Vec::new(),
        };

        let request = MemorySearchRequest {
            namespace: namespace.to_string(),
            query_vector,
            query_sparse: py_dict_to_sparse_vector(query_sparse)?,
            filters: py_dict_to_metadata(filters)?,
            text_query,
            top_k: clamp_top_k(top_k),
            distance_metric: metric,
            explain,
            exclude_superseded,
            // SCH-04: opt-in confidence filter (ADR-046 §D2). Range/finiteness
            // validated at the core boundary (`SEARCH_OPTIONS_INVALID`).
            min_confidence,
            // SCH-07: temporal + quarantine query params (ADR-046 §D3/§D5) —
            // same wire names as the SDK JSON shape.
            as_of_ms,
            valid_window: py_valid_window(valid_window)?,
            include_quarantined,
            search_profile: None,
            range: None,
            group_by: py_group_by(group_by)?,
            mmr: None,
            cursor: None,
        };

        let engine = self.engine.clone();
        // PERF-24: GIL RELEASED — pure Rust distance computation + HNSW traversal
        let hits = py
            .detach(move || engine.search_with_method(request, method))
            .map_err(map_vanta_error)?;

        // Pure Rust struct wrapping — no Python objects created
        hits.into_iter()
            .map(|hit| {
                Ok(VantaPySearchHit {
                    inner: hit.record,
                    score: hit.score,
                })
            })
            .collect()
    }

    /// Hybrid memory search across multiple namespaces in a single call.
    ///
    /// Canonical W1/API-02 method (parity with WASM/TS `search_multi` and Node
    /// `searchMulti`). Results from each namespace are searched independently,
    /// merged by descending ``score`` and capped at ``top_k`` globally.
    ///
    /// GIL Policy: RELEASED — pure Rust distance computation + HNSW traversal.
    ///
    /// Args:
    ///     namespaces: Namespaces to search independently (must be non-empty).
    ///     query_vector: Query embedding vector.
    ///     filters: Optional dict of metadata field values to filter on.
    ///     text_query: Optional text query for hybrid search.
    ///     top_k: Maximum number of merged hits (default 10).
    ///     distance_metric: Optional ``"Cosine"`` | ``"Euclidean"``.
    ///     explain: Include per-hit explanation metadata.
    ///     exclude_superseded: Hide records marked as superseded (ADR-028).
    ///     query_sparse: Optional dict of sparse query weights (``u32`` dim →
    ///         weight); empty ``query_vector`` + ``text_query`` = text-only.
    ///     group_by: Optional dict ``{"field": str, "group_size": int}``
    ///         (WIRE-08); each per-namespace search applies it before the
    ///         merged top-k, so groups are per namespace.
    ///
    /// Returns:
    ///     `list[SearchHit]`: Hits ordered by descending relevance score.
    ///
    /// Raises:
    ///     ValueError: If ``namespaces`` is empty, a namespace is invalid, or
    ///         the request fails engine validation.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("docs", "a", "alpha", vector=[1.0, 0.0, 0.0])
    ///     >>> db.put("kb", "b", "beta", vector=[1.0, 0.0, 0.0])
    ///     >>> hits = db.search_multi(["docs", "kb"], [1.0, 0.0, 0.0], top_k=5)
    ///     >>> len(hits) >= 1
    ///     True
    ///     ```
    #[pyo3(signature = (namespaces, query_vector, filters=None, text_query=None, top_k=10, distance_metric=None, explain=false, exclude_superseded=false, query_sparse=None, min_confidence=None, as_of_ms=None, valid_window=None, include_quarantined=false, group_by=None))]
    #[allow(clippy::too_many_arguments)]
    fn search_multi(
        &self,
        py: Python,
        namespaces: Vec<String>,
        query_vector: &Bound<'_, PyAny>,
        filters: Option<&Bound<'_, PyDict>>,
        text_query: Option<String>,
        top_k: usize,
        distance_metric: Option<&str>,
        explain: bool,
        exclude_superseded: bool,
        query_sparse: Option<&Bound<'_, PyDict>>,
        min_confidence: Option<f32>,
        as_of_ms: Option<u64>,
        valid_window: Option<&Bound<'_, PyDict>>,
        include_quarantined: bool,
        group_by: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Vec<VantaPySearchHit>> {
        let _g = enter(&self.op_gate)?;
        if namespaces.is_empty() {
            return Err(PyValueError::new_err(
                "search_multi: namespaces must be a non-empty list",
            ));
        }
        let metric = parse_distance_metric(distance_metric)?;

        let request = MemorySearchRequest {
            // Routed via `namespaces`; the core validates each entry.
            namespace: String::new(),
            query_vector: extract_vector(query_vector, py)?,
            query_sparse: py_dict_to_sparse_vector(query_sparse)?,
            filters: py_dict_to_metadata(filters)?,
            text_query,
            top_k: clamp_top_k(top_k),
            distance_metric: metric,
            explain,
            exclude_superseded,
            // SCH-04: opt-in confidence filter (ADR-046 §D2).
            min_confidence,
            // SCH-07: temporal + quarantine query params (same wire names).
            as_of_ms,
            valid_window: py_valid_window(valid_window)?,
            include_quarantined,
            search_profile: None,
            range: None,
            group_by: py_group_by(group_by)?,
            mmr: None,
            cursor: None,
        };

        let engine = self.engine.clone();
        let hits = py
            .detach(move || {
                let ns_refs: Vec<&str> = namespaces.iter().map(String::as_str).collect();
                engine.search_multi(&ns_refs, request)
            })
            .map_err(map_vanta_error)?;

        hits.into_iter()
            .map(|hit| {
                Ok(VantaPySearchHit {
                    inner: hit.record,
                    score: hit.score,
                })
            })
            .collect()
    }

    /// Run the GraphRAG pipeline: seed → expand → retrieve → generate context.
    ///
    /// Exposes `Embedded::graphrag_search` with the default pipeline
    /// configuration (seed_k=10, expansion_hops=2, max_expansion_nodes=100,
    /// retrieval_top_k=20). At least one of ``query`` / ``query_vector``
    /// should be provided; both may be combined (hybrid seeds).
    ///
    /// GIL Policy: RELEASED — pure Rust search + BFS expansion + ranking.
    ///
    /// Args:
    ///     namespace: Namespace whose records seed the pipeline.
    ///     query: Optional text query for lexical (BM25) seeds.
    ///     query_vector: Optional dense vector for ANN seeds (list, NumPy
    ///         array, or ``Vector``).
    ///     max_degree_per_node: Optional cap on the edges followed out of each
    ///         visited node (EGO-15). Omitted ⇒ the core default (128);
    ///         ``0`` yields the seeds only. Same name and meaning as
    ///         `GraphRagPipeline::max_degree_per_node`.
    ///     min_edge_weight: Optional edge-weight floor — edges below it are
    ///         skipped during expansion. Omitted ⇒ no filter (every edge kept,
    ///         the pre-EGO-15 behavior).
    ///     group_by: Optional dict ``{"field": str, "group_size": int}``
    ///         (WIRE-08) applied to the seed search: at most ``group_size``
    ///         seeds (default 1) per value of the metadata ``field``, so a fixed
    ///         ``seed_k`` covers more distinct groups. Omitted ⇒ no grouping
    ///         (byte-identical to the previous behavior).
    ///     seed_k: Optional seed depth override (default: pipeline 10). Omitted
    ///         keeps the default; clamped to ``MAX_K`` by the core.
    ///     retrieval_top_k: Optional final node count override (default:
    ///         pipeline 20). Omitted keeps the default.
    ///
    /// Returns:
    ///     dict: ``{"nodes": [{"id", "content", "score", "hop_distance"}],
    ///     "edges": [{"source", "target", "label"}],
    ///     "context_text": str, "stats": {"seeds_found", "nodes_expanded",
    ///     "total_candidates", "expansion_hops_used"}}`` — the canonical wire
    ///     shape shared with the WASM/TS/Node bindings. u128 ids are native
    ///     ints here; JSON transports carry them as decimal strings.
    ///
    /// Raises:
    ///     ValidationError: The query vector exceeds the dimension cap.
    ///     StorageError: The underlying engine read failed.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("docs", "a", "vector database for agents", vector=[0.1, 0.2, 0.3])
    ///     >>> result = db.graphrag_search("docs", query="vector database")
    ///     >>> result["stats"]["seeds_found"] >= 1
    ///     True
    ///     ```
    #[pyo3(signature = (
        namespace,
        query=None,
        query_vector=None,
        max_degree_per_node=None,
        min_edge_weight=None,
        group_by=None,
        seed_k=None,
        retrieval_top_k=None,
    ))]
    fn graphrag_search(
        &self,
        py: Python<'_>,
        namespace: &str,
        query: Option<String>,
        query_vector: Option<&Bound<'_, PyAny>>,
        max_degree_per_node: Option<usize>,
        min_edge_weight: Option<f32>,
        group_by: Option<&Bound<'_, PyDict>>,
        seed_k: Option<usize>,
        retrieval_top_k: Option<usize>,
    ) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let vector = match query_vector {
            Some(v) => Some(extract_vector(v, py)?),
            None => None,
        };
        if let Some(v) = &vector {
            if v.len() > MAX_VEC_DIM {
                return Err(ValidationError::new_err(format!(
                    "graphrag_search: query_vector length {} exceeds max {MAX_VEC_DIM}",
                    v.len()
                )));
            }
        }
        let group_by = py_group_by(group_by)?;
        let namespace = namespace.to_string();
        let engine = self.engine.clone();
        // EGO-15 + WIRE-08: opt-in knobs. With none passed the call below is
        // byte-for-byte the previous `graphrag_search` (default pipeline).
        let pipeline = (max_degree_per_node.is_some()
            || min_edge_weight.is_some()
            || group_by.is_some()
            || seed_k.is_some()
            || retrieval_top_k.is_some())
        .then(|| {
            let pipeline = GraphRagPipeline::new();
            let pipeline = match max_degree_per_node {
                Some(max_degree_per_node) => pipeline.with_max_degree_per_node(max_degree_per_node),
                None => pipeline,
            };
            let pipeline = pipeline
                .with_min_edge_weight(min_edge_weight)
                .with_group_by(group_by);
            let pipeline = match seed_k {
                Some(seed_k) => pipeline.with_seed_k(seed_k),
                None => pipeline,
            };
            match retrieval_top_k {
                Some(retrieval_top_k) => pipeline.with_retrieval_top_k(retrieval_top_k),
                None => pipeline,
            }
        });
        // GIL RELEASED: pure Rust — seed search + graph expansion + ranking.
        let result = py
            .detach(move || match pipeline {
                Some(pipeline) => engine.graphrag_search_with_pipeline(
                    &namespace,
                    query.as_deref(),
                    vector.as_deref(),
                    &pipeline,
                ),
                None => engine.graphrag_search(&namespace, query.as_deref(), vector.as_deref()),
            })
            .map_err(map_vanta_error)?;

        let dict = PyDict::new(py);
        let nodes = PyList::empty(py);
        for node in &result.nodes {
            let node_dict = PyDict::new(py);
            node_dict.set_item("id", node.id)?;
            node_dict.set_item("content", &node.content)?;
            node_dict.set_item("score", node.score)?;
            node_dict.set_item("hop_distance", node.hop_distance)?;
            nodes.append(node_dict)?;
        }
        let edges = PyList::empty(py);
        for edge in &result.edges {
            let edge_dict = PyDict::new(py);
            edge_dict.set_item("source", edge.source)?;
            edge_dict.set_item("target", edge.target)?;
            edge_dict.set_item("label", &edge.label)?;
            edges.append(edge_dict)?;
        }
        let stats = PyDict::new(py);
        stats.set_item("seeds_found", result.stats.seeds_found)?;
        stats.set_item("nodes_expanded", result.stats.nodes_expanded)?;
        stats.set_item("total_candidates", result.stats.total_candidates)?;
        stats.set_item("expansion_hops_used", result.stats.expansion_hops_used)?;

        dict.set_item("nodes", nodes)?;
        dict.set_item("edges", edges)?;
        dict.set_item("context_text", &result.context_text)?;
        dict.set_item("stats", stats)?;
        Ok(dict.unbind().into())
    }

    /// Rebuild ANN and derived memory indexes from canonical storage.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during index rebuild.
    ///
    /// Args:
    ///     None
    ///
    /// Returns:
    ///     dict: Rebuild report with keys ``scanned_nodes``, ``indexed_vectors``,
    ///     ``skipped_tombstones``, ``duration_ms``, ``derived_rebuild_ms``,
    ///     ``index_path``, and ``success``.
    ///
    /// Raises:
    ///     StorageError: If the index cannot be written to disk.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha", vector=[1.0, 0.0, 0.0])
    ///     >>> report = db.rebuild_index()
    ///     >>> report["indexed_vectors"]
    ///     1
    ///     >>> report["success"]
    ///     True
    ///     ```
    fn rebuild_index(&self, py: Python) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let report = py
            .detach(move || engine.rebuild_index())
            .map_err(map_vanta_error)?;
        rebuild_report_to_pydict(py, &report)
    }

    /// Rebuild the HNSW vector index by paginating through text records.
    ///
    /// Paginates through memory records using cursor-based `list()` in
    /// batches of `page_size` (default 1000, max 1000) to prevent OOM
    /// on namespaces with 100K+ records.
    #[pyo3(signature = (namespace, page_size=1000))]
    fn reindex_hnsw_from_text(
        &self,
        py: Python,
        namespace: &str,
        page_size: usize,
    ) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let namespace = namespace.to_string();
        let report = py
            .detach(move || engine.reindex_hnsw_from_text(&namespace, Some(page_size)))
            .map_err(map_vanta_error)?;
        rebuild_report_to_pydict(py, &report)
    }

    /// Export one namespace as JSONL.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during export.
    ///
    /// Args:
    ///     path: Destination file path for the JSONL export.
    ///     namespace: Namespace to export.
    ///
    /// Returns:
    ///     dict: Export report with keys ``records_exported``, ``namespaces``,
    ///     ``path``, ``duration_ms``, ``sha256``, and ``manifest_path``.
    ///
    /// Raises:
    ///     StorageError: If the target directory does not exist.
    ///     StorageError: If the target path is not writable.
    ///     StorageError: For other file I/O failures.
    ///     ValueError: If the namespace does not exist or is invalid.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> import tempfile
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> with tempfile.TemporaryDirectory() as tmp:
    ///     ...     report = db.export_namespace(f"{tmp}/export.jsonl", "agent/main")
    ///     ...     report["records_exported"]
    ///     1
    ///     ```
    fn export_namespace(&self, py: Python, path: &str, namespace: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let path = path.to_string();
        let ns = namespace.to_string();
        let report = py
            .detach(move || engine.export_namespace(&path, &ns, None))
            .map_err(map_vanta_error)?;
        if report.records_exported == 0 {
            if let Ok(msg) = std::ffi::CString::new(format!(
                "export_namespace: namespace '{namespace}' exported 0 records (namespace is empty or does not exist)"
            )) {
                let _ = PyErr::warn(
                    py,
                    &py.get_type::<pyo3::exceptions::PyUserWarning>(),
                    msg.as_c_str(),
                    1,
                );
            }
        }
        export_report_to_pydict(py, &report)
    }

    /// Export all namespaces as JSONL.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during export.
    ///
    /// Args:
    ///     path: Destination file path for the JSONL export.
    ///
    /// Returns:
    ///     dict: Export report with keys ``records_exported``, ``namespaces``,
    ///     ``path``, ``duration_ms``, ``sha256``, and ``manifest_path``.
    ///
    /// Raises:
    ///     StorageError: If the target directory does not exist.
    ///     StorageError: If the target path is not writable.
    ///     StorageError: For other file I/O failures.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> import tempfile
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> with tempfile.TemporaryDirectory() as tmp:
    ///     ...     report = db.export_all(f"{tmp}/export.jsonl")
    ///     ...     report["records_exported"]
    ///     1
    ///     ```
    fn export_all(&self, py: Python, path: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let path = path.to_string();
        let report = py
            .detach(move || engine.export_all(&path))
            .map_err(map_vanta_error)?;
        export_report_to_pydict(py, &report)
    }

    /// Verify a JSONL export against its integrity manifest sidecar (MEMG-15).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during verification.
    ///
    /// Reads ``<path>.manifest.json`` when present and recomputes the sha256
    /// over the file bytes. ``status`` is ``"ok"`` (digest match),
    /// ``"mismatch"`` (digest diverged) or ``"no_manifest"`` (pre-manifest
    /// export — not verifiable, never reported as ``"ok"``). Integrity, not
    /// authenticity: an actor who edits the file and recomputes the manifest
    /// is not detected (see ``limits``).
    ///
    /// Args:
    ///     path: Path to a JSONL file previously produced by
    ///         ``export_namespace()`` or ``export_all()``.
    ///
    /// Returns:
    ///     dict: Verification report with keys ``schema_version``, ``path``,
    ///     ``status``, ``expected_sha256``, ``actual_sha256``, ``records``,
    ///     ``namespaces``, and ``limits``.
    ///
    /// Raises:
    ///     StorageError: If the export file cannot be read.
    ///     ValueError: If the sidecar is not a VantaDB export manifest.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> import tempfile
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> with tempfile.TemporaryDirectory() as tmp:
    ///     ...     path = f"{tmp}/export.jsonl"
    ///     ...     db.export_all(path)
    ///     ...     db.verify_export_integrity(path)["status"]
    ///     'ok'
    ///     ```
    fn verify_export_integrity(&self, py: Python, path: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let path = path.to_string();
        let verification = py
            .detach(move || engine.verify_export_integrity(&path))
            .map_err(map_vanta_error)?;
        export_verification_to_pydict(py, &verification)
    }

    /// Embed a batch of texts with the active embedding provider.
    ///
    /// GIL Policy: RELEASED — inference (local ONNX or HTTP) runs detached.
    ///
    /// Returns the same envelope as the MCP ``embed_texts`` tool:
    /// ``{embeddings, model, dim, dimensions, count, fallback}`` plus
    /// ``warning`` when ``fallback`` is true (a degraded provider is always
    /// announced, never silent).
    ///
    /// Args:
    ///     texts: Batch of non-empty strings (max 128 per call).
    ///
    /// Returns:
    ///     dict: ``embeddings`` (list of float lists), ``model`` (effective
    ///     provider name), ``dim``/``dimensions``, ``count``, ``fallback``
    ///     (bool, ``true`` = provider unavailable), and ``warning``.
    ///
    /// Raises:
    ///     UnsupportedError: This build has no embedding provider compiled in,
    ///         the provider is degraded while ``VANTADB_STRICT_EMBEDDINGS`` is
    ///         true (the default), or the provider call failed.
    ///     ValueError: ``texts`` is empty, has more than 128 items, or an item
    ///         is empty / contains a NUL byte.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.embed_texts(["hola"])  # doctest: +SKIP
    ///     {'embeddings': [[...]], 'model': 'local', 'dim': 384, ...}
    ///     ```
    fn embed_texts(&self, py: Python, texts: Vec<String>) -> PyResult<Py<PyAny>> {
        if texts.is_empty() {
            return Err(ValidationError::new_err("texts must not be empty"));
        }
        if texts.len() > MAX_EMBED_BATCH {
            return Err(ValidationError::new_err(format!(
                "texts exceeds the maximum of {MAX_EMBED_BATCH} items per call"
            )));
        }
        for (idx, text) in texts.iter().enumerate() {
            if text.trim().is_empty() {
                return Err(ValidationError::new_err(format!(
                    "texts[{idx}] must not be empty"
                )));
            }
            if text.contains('\0') {
                return Err(ValidationError::new_err(format!(
                    "texts[{idx}] contains a NUL byte"
                )));
            }
        }
        // No `op_gate` here: inference touches the process-global provider, not
        // this handle's engine, and holding the gate for seconds would make
        // every other call on the same client fail with a misleading
        // "database is closing" (review M3).
        let (embeddings, fallback, warning) = py
            .detach(move || embed_texts_via_provider(&texts))
            .map_err(UnsupportedError::new_err)?;
        // The reported model is the one the factory ACTUALLY built: an
        // `embed-local`-only build ignores `VANTADB_EMBEDDING_PROVIDER` and
        // always uses the local ONNX provider (`src/llm.rs:139-149`), so
        // echoing the env var there would name a different vector space
        // (review M5).
        #[cfg(all(feature = "embed-local", not(feature = "remote-inference")))]
        let model = "local".to_string();
        #[cfg(not(all(feature = "embed-local", not(feature = "remote-inference"))))]
        let model =
            std::env::var("VANTADB_EMBEDDING_PROVIDER").unwrap_or_else(|_| "ollama".to_string());
        embed_texts_to_pydict(py, embeddings, &model, fallback, warning)
    }

    /// Probe the embedding setup (DEF-08 visible-fallback probe).
    ///
    /// Returns the same snapshot the MCP ``capabilities`` tool exposes under
    /// ``embedding``: ``{provider, fallback, reason, detail, model_dir,
    /// model_present, notice, status, ready}``. ``fallback`` is ``None`` when
    /// not applicable (remote provider, or a build without ``embed-local``);
    /// ``status`` distinguishes ``Ready`` / ``StrictUnavailable`` /
    /// ``DegradedDummy`` / ``ModelUnusable`` / ``NotApplicable``.
    fn embedding_health(&self, py: Python) -> PyResult<Py<PyAny>> {
        let health = vantadb::embedding_health::embedding_health();
        embedding_health_to_pydict(py, &health)
    }

    /// Import records from a VantaDB memory JSONL export.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during import.
    ///
    /// Args:
    ///     path: Path to a JSONL file previously produced by ``export_namespace()``
    ///         or ``export_all()``.
    ///
    /// Returns:
    ///     dict: Import report with keys ``inserted``, ``updated``, ``skipped``,
    ///     ``errors``, and ``duration_ms``.
    ///
    /// Raises:
    ///     StorageError: If the import file does not exist.
    ///     ValueError: If the file is not a valid VantaDB JSONL export.
    ///     StorageError: If the file cannot be read.
    ///     StorageError: For other file I/O failures.
    ///     RuntimeError: For any other engine-level failure.
    ///
    /// Example:
    ///     ```python
    ///     >>> import tempfile
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> with tempfile.TemporaryDirectory() as tmp:
    ///     ...     export_path = f"{tmp}/export.jsonl"
    ///     ...     db.export_namespace(export_path, "agent/main")
    ///     ...     target = Client(":memory:", backend="memory")
    ///     ...     report = target.import_file(export_path)
    ///     ...     report["inserted"]
    ///     1
    ///     ...     target.memory.get("agent/main", "task-1").payload
    ///     'alpha'
    ///     ```
    fn import_file(&self, py: Python, path: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let path = path.to_string();
        let report = py
            .detach(move || engine.import_file(&path, false))
            .map_err(map_vanta_error)?;
        import_report_to_pydict(py, &report)
    }

    /// Bulk-import records from a binary .vdbdump file.
    /// Returns a dict with total_records, batches_committed, duration_ms.
    fn bulk_import(&self, py: Python, path: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let path = path.to_string();
        let report = py
            .detach(move || engine.bulk_import_file(&path))
            .map_err(map_vanta_error)?;
        bulk_import_report_to_pydict(py, &report)
    }

    /// Bulk-import records from binary bytes (.vdbdump format).
    /// Returns a dict with total_records, batches_committed, duration_ms.
    fn bulk_import_bytes(&self, py: Python, data: &[u8]) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let data = data.to_vec();
        let report = py
            .detach(move || {
                let mut cursor = std::io::Cursor::new(&data[..]);
                engine.bulk_import_stream(&mut cursor)
            })
            .map_err(map_vanta_error)?;
        bulk_import_report_to_pydict(py, &report)
    }

    /// Run a read-only structural audit of the derived text index.
    #[pyo3(signature = (namespace=None, deep=false))]
    fn audit_text_index(
        &self,
        py: Python,
        namespace: Option<&str>,
        deep: bool,
    ) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let namespace = namespace.map(|s| s.to_string());
        let report = py
            .detach(move || {
                let ns_ref = namespace.as_deref();
                if deep {
                    engine.audit_text_index_deep(ns_ref)
                } else {
                    engine.audit_text_index(ns_ref)
                }
            })
            .map_err(map_vanta_error)?;
        text_index_audit_report_to_pydict(py, &report)
    }

    /// Rebuild the text index from canonical storage as a repair primitive.
    fn repair_text_index(&self, py: Python) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let report = py
            .detach(move || engine.repair_text_index())
            .map_err(map_vanta_error)?;
        text_index_repair_report_to_pydict(py, &report)
    }

    /// Return operational metrics for startup, replay, rebuild, export, and import.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during metrics snapshot.
    ///
    /// Args:
    ///     None
    ///
    /// Returns:
    ///     dict: Operational counters and memory telemetry, including
    ///     ``startup_ms``, ``wal_replay_ms``, ``ann_rebuild_ms``,
    ///     ``records_exported``, ``records_imported``, ``process_rss_bytes``,
    ///     ``hnsw_nodes_count``, and jemalloc allocation counters.
    ///
    /// Raises:
    ///     RuntimeError: For any engine-level failure while snapshotting metrics.
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.put("agent/main", "task-1", "alpha")
    ///     >>> metrics = db.operational_metrics()
    ///     >>> metrics["startup_ms"] >= 0
    ///     True
    ///     ```
    fn operational_metrics(&self, py: Python) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let metrics = py.detach(move || engine.operational_metrics());
        operational_metrics_to_pydict(py, &metrics)
    }

    /// Retrieve a node by ID. Returns a dict or None.
    ///
    /// Canonical name (W1/API-02): ``get_node`` — memory records are
    /// ``db.memory.get`` (namespace+key).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during database retrieval.
    fn get_node(&self, py: Python, id: u128) -> PyResult<Option<Py<PyAny>>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let node = py
            .detach(move || engine.get_node(id))
            .map_err(map_vanta_error)?;
        match node {
            Some(node) => Ok(Some(node_to_pydict(py, &node)?)),
            None => Ok(None),
        }
    }

    /// Delete a node by ID with an auditable reason (tombstone).
    ///
    /// Canonical name (W1/API-02): ``delete_node`` — memory records are
    /// ``db.memory.delete`` (namespace+key).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during node deletion.
    #[pyo3(signature = (id, reason="manual deletion"))]
    fn delete_node(&self, py: Python, id: u128, reason: &str) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let reason_str = reason.to_string();
        py.detach(move || engine.delete_node(id, &reason_str))
            .map_err(map_vanta_error)
    }

    /// K-NN vector search. Returns a list of (node_id, distance) tuples.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during HNSW traversal.
    ///
    /// Args:
    ///     vector: Query embedding vector.
    ///     top_k: Number of nearest neighbors to return.
    #[pyo3(signature = (vector, top_k=10))]
    fn search_vector(
        &self,
        py: Python,
        vector: &Bound<'_, PyAny>,
        top_k: usize,
    ) -> PyResult<Vec<(u128, f32)>> {
        let _g = enter(&self.op_gate)?;
        // PERF-24: vector extraction (needs GIL) — done before detach
        let v = extract_vector(vector, py)?;
        let engine = self.engine.clone();
        // GIL RELEASED: only pure Rust — distance computation + graph traversal
        let hits = py
            .detach(move || engine.search_vector(&v, clamp_top_k(top_k)))
            .map_err(map_vanta_error)?;
        Ok(hits
            .into_iter()
            .map(|hit| (hit.node_id, hit.distance))
            .collect())
    }

    /// K-NN vector search for a batch of vectors.
    ///
    /// GIL Policy: RELEASED eager, runs search in parallel using Rayon.
    ///
    /// Args:
    ///     vectors: List of query embedding vectors.
    ///     top_k: Number of nearest neighbors to return per vector.
    #[pyo3(signature = (vectors, top_k=10))]
    fn search_batch(
        &self,
        py: Python,
        vectors: Vec<Bound<'_, PyAny>>,
        top_k: usize,
    ) -> PyResult<Vec<Vec<(u128, f32)>>> {
        let _g = enter(&self.op_gate)?;
        // PERF-24: vector extraction (needs GIL) — done before detach
        let parsed: PyResult<Vec<Vec<f32>>> =
            vectors.iter().map(|v| extract_vector(v, py)).collect();
        let parsed = parsed?;
        let engine = self.engine.clone();
        // GIL RELEASED: pure Rust — parallel graph traversal, no Python objects
        let results = py
            .detach(move || {
                use rayon::prelude::*;
                parsed
                    .into_par_iter()
                    .map(|vector| {
                        engine
                            .search_vector(&vector, clamp_top_k(top_k))
                            .map(|hits| {
                                hits.into_iter()
                                    .map(|hit| (hit.node_id, hit.distance))
                                    .collect()
                            })
                    })
                    .collect::<Result<Vec<Vec<(u128, f32)>>, _>>()
            })
            .map_err(map_vanta_error)?;
        Ok(results)
    }

    /// Hybrid memory search for a batch of full search requests.
    ///
    /// Each element is a [`SearchRequest`][1] dataclass or an equivalent
    /// ``dict`` with the same keys as ``search``: ``namespace``,
    /// ``query_vector``, ``filters``, ``text_query``, ``top_k``,
    /// ``distance_metric``, ``method``, ``explain``, ``query_sparse`` and —
    /// since FIND-578 — the parity fields ``exclude_superseded``,
    /// ``min_confidence``, ``as_of_ms``, ``valid_window``,
    /// ``include_quarantined`` and ``search_profile``; since FIND-656,
    /// ``group_by`` (same dict contract as ``search``).
    ///
    /// [1]: https://vantadb.github.io (see `vantadb_py.SearchRequest`)
    ///
    /// GIL Policy: RELEASED eager, runs searches in parallel using Rayon.
    /// Fail-fast: ``try_for_each`` aborts at the first failing request and the
    /// first error is raised to Python.
    ///
    /// Args:
    ///     requests: List of `SearchRequest` dataclass instances (or dicts).
    ///     top_k: Fallback `top_k` for requests that omit it (default 10).
    ///
    /// Returns:
    ///     `list[list[SearchHit]]`: One hit list per request, in input order.
    ///
    /// Raises:
    ///     ValueError: If a request fails engine validation (raised eagerly on
    ///         the first failing request).
    ///     RuntimeError: For internal failures or engine errors.
    #[pyo3(signature = (requests, top_k=10))]
    fn search_batch_requests(
        &self,
        py: Python,
        requests: Vec<Bound<'_, PyAny>>,
        top_k: usize,
    ) -> PyResult<Vec<Vec<VantaPySearchHit>>> {
        let _g = enter(&self.op_gate)?;
        // PERF-24: parse all requests (needs GIL) before detach
        let parsed: PyResult<Vec<(MemorySearchRequest, Option<IndexType>)>> = requests
            .iter()
            .map(|obj| self.parse_search_request(obj, py, top_k))
            .collect();
        let parsed = parsed?;
        let engine = self.engine.clone();
        // GIL RELEASED: pure Rust — parallel hybrid search, no Python objects
        let results: Result<Vec<Vec<_>>, _> = py.detach(move || {
            use rayon::prelude::*;
            parsed
                .into_par_iter()
                .map(|(request, method)| engine.search_with_method(request, method))
                .collect()
        });
        let raw_hits = results.map_err(map_vanta_error)?;
        Ok(raw_hits
            .into_iter()
            .map(|hits| {
                hits.into_iter()
                    .map(|hit| VantaPySearchHit {
                        inner: hit.record,
                        score: hit.score,
                    })
                    .collect()
            })
            .collect())
    }

    /// Execute an IQL or LISP query string. Returns a formatted result string.
    ///
    /// GIL Policy: RELEASED during Tokio execution — allows other Python
    /// threads to run while VantaDB processes the query.
    fn query(&self, py: Python, iql_query: &str) -> PyResult<String> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let query_str = iql_query.to_string();

        let result = py
            .detach(move || engine.query(&query_str))
            .map_err(map_vanta_error)?;
        Ok(format_query_result(&result))
    }

    /// Execute an IQL or LISP query string. Returns a structured dict (MOD-20)
    /// instead of a formatted string, so callers can consume the result as data.
    ///
    /// The returned dict has a ``kind`` discriminator:
    /// - ``{"kind": "read", "nodes": [{"id": str, "tier": str,
    ///   "confidence": float, "hits": int}, ...]}`` for ``SELECT``-style reads.
    /// - ``{"kind": "write", "affected_nodes": int, "message": str,
    ///   "node_id": str | None, "degraded": bool}`` for writes (``degraded``
    ///   is ``true`` when auto-embedding degraded, FIND-712).
    /// - ``{"kind": "stale_context", "node_id": str}`` when rehydration is needed.
    ///
    /// ``u128`` node ids are returned as strings to avoid precision loss.
    ///
    /// GIL Policy: RELEASED during Tokio execution — allows other Python
    /// threads to run while VantaDB processes the query.
    fn query_structured(&self, py: Python, iql_query: &str) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let query_str = iql_query.to_string();

        let result = py
            .detach(move || engine.query(&query_str))
            .map_err(map_vanta_error)?;
        query_result_to_pydict(py, &result)
    }

    /// Parse an IQL statement into its canonical AST JSON, without executing it.
    ///
    /// The projection is the core's own: ``serde_json`` over the ``Statement``
    /// returned by ``vantadb::parser::parse_statement`` — the shape documented
    /// in ``docs/api/IQL.md`` §AST JSON and pinned by
    /// ``src/parser/mod.rs::tests::test_ast_json_projection_shape``. Externally
    /// tagged enums (``{"Query": {...}}`` / ``{"Insert": {...}}``), tuple
    /// variants as arrays (``{"Relational": ["edad", "Eq", {"Int": 28}]}``).
    ///
    /// The method is pure: it never touches the engine, the graph or the WAL,
    /// so it is safe to call on a client whose database is already closed.
    ///
    /// Unlike the JS bindings, Python decodes with :mod:`json`, so ``u128`` node
    /// ids and ``Int`` literals keep arbitrary precision — the projection is
    /// exact on this platform.
    ///
    /// GIL Policy: HELD — parsing is a microsecond-scale in-memory computation
    /// and the result is built with CPython's own ``json`` (no I/O, no engine).
    ///
    /// Args:
    ///     query: IQL statement to parse.
    ///
    /// Returns:
    ///     dict: the AST as JSON-compatible data.
    ///
    /// Raises:
    ///     ValidationError: If ``query`` is not a valid IQL statement
    ///         (unexpected token, or trailing input after the statement). The
    ///         exception carries ``line`` and ``col`` (both 1-based) pointing
    ///         at the rejected token, and its message is the same
    ///         ``IQL parse error at line N, col M: ...`` the ``query()`` path
    ///         produces (FIND-722).
    ///
    /// Example:
    ///     ```python
    ///     >>> from vantadb_py import Client
    ///     >>> db = Client(":memory:", backend="memory")
    ///     >>> db.parse("FROM Person p FETCH name")["Query"]["from_entity"]
    ///     'Person'
    ///     ```
    fn parse(&self, py: Python<'_>, query: &str) -> PyResult<Py<PyAny>> {
        // Binding glue (api-contract R-8): the AST types, their serialization
        // and the parse-error formatting all live in the core. `parse_iql`
        // returns the same positioned `Error::IqlParse` the execution path
        // produces (FIND-722), so this surface never re-derives line/col.
        let statement =
            vantadb::executor::parse_iql(query.trim_start()).map_err(map_vanta_error)?;
        let json = serde_json::to_string(&statement).map_err(|e| {
            map_vanta_error(vantadb::Error::InvalidInput(format!(
                "AST JSON serialization failed: {e}"
            )))
        })?;
        Ok(py.import("json")?.call_method1("loads", (json,))?.unbind())
    }

    /// Flush WAL and HNSW index to disk for durability.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during disk sync.
    fn flush(&self, py: Python) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.flush()).map_err(map_vanta_error)
    }

    /// Compact the WAL: flush, archive ``vanta.wal`` as
    /// ``vanta.wal.<timestamp>``, and start a fresh WAL.
    #[pyo3(signature = ())]
    fn compact_wal(&self, py: Python) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.compact_wal())
            .map_err(map_vanta_error)
    }

    /// Scan all memory records and physically delete expired ones.
    /// Returns the number of records actually purged (a record re-written
    /// between the expiry scan and the delete is deferred to a later sweep).
    #[pyo3(signature = ())]
    fn purge_expired(&self, py: Python) -> PyResult<u64> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.purge_expired())
            .map_err(map_vanta_error)
    }

    /// Mark an existing record as superseded by another existing record
    /// (ADR-028). The old record keeps its data but gains
    /// ``superseded_by``/``superseded_at_ms`` and can be hidden from
    /// search/list with ``exclude_superseded=True``.
    ///
    /// Raises:
    ///     RuntimeError: If either key is missing, ``old_key == new_key``,
    ///         or the old record is already superseded.
    #[pyo3(signature = (namespace, old_key, new_key))]
    fn supersede(&self, py: Python, namespace: &str, old_key: &str, new_key: &str) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let namespace = namespace.to_string();
        let old_key = old_key.to_string();
        let new_key = new_key.to_string();
        let engine = self.engine.clone();
        py.detach(move || engine.supersede(&namespace, &old_key, &new_key))
            .map_err(map_vanta_error)
    }

    /// Introspect the stable runtime capabilities exposed by the SDK boundary.
    fn capabilities(&self, py: Python) -> PyResult<Py<PyAny>> {
        let capabilities = self.engine.capabilities();
        capabilities_to_pydict(py, &capabilities)
    }

    /// Return capabilities and system memory telemetry.
    fn hardware_profile(&self, py: Python) -> PyResult<Py<PyAny>> {
        let caps_obj = self.capabilities(py)?;
        let metrics_obj = self.operational_metrics(py)?;

        let caps_dict = caps_obj.bind(py).cast::<PyDict>()?;
        let metrics_dict = metrics_obj.bind(py).cast::<PyDict>()?;

        // CODE-004: create a NEW dict instead of shallow-cloning caps_dict
        let merged_dict = PyDict::new(py);
        for entry in caps_dict.iter() {
            let (key, value) = entry;
            merged_dict.set_item(key, value)?;
        }

        let memory_keys = [
            "process_rss_bytes",
            "process_virtual_bytes",
            "hnsw_nodes_count",
            "hnsw_logical_bytes",
            "mmap_resident_bytes",
            "volatile_cache_entries",
            "volatile_cache_cap_bytes",
        ];

        for &key in &memory_keys {
            if let Some(val) = metrics_dict.get_item(key)? {
                merged_dict.set_item(key, val)?;
            }
        }

        Ok(merged_dict.unbind().into())
    }

    /// Add a labeled edge between two nodes.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during edge insertion.
    ///
    /// Args:
    ///     source_id: Source node ID.
    ///     target_id: Target node ID.
    ///     label: Edge label (e.g., "belongs_to", "similar_to").
    ///     weight: Optional edge weight (default 1.0).
    ///     created_at_ms: Optional creation timestamp (Unix ms). Defaults to now.
    #[pyo3(signature = (source_id, target_id, label, weight=None, created_at_ms=None))]
    fn add_edge(
        &self,
        py: Python,
        source_id: u128,
        target_id: u128,
        label: &str,
        weight: Option<f32>,
        created_at_ms: Option<u64>,
    ) -> PyResult<()> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let label_str = label.to_string();
        py.detach(move || engine.add_edge(source_id, target_id, &label_str, weight, created_at_ms))
            .map_err(map_vanta_error)
    }

    /// Capture conversation turns into the L0 memory layer (LLM-free).
    ///
    /// Records each message through the idempotent L0 recorder (per-session
    /// cursor: a replayed turn is never duplicated). Roles other than
    /// ``user``/``assistant``, empty content and code-only assistant messages
    /// are filtered — never lost silently. No LLM is involved: capture can
    /// never block on a runner.
    ///
    /// GIL Policy: RELEASED — pure Rust role filtering, sanitizing and L0
    /// storage writes.
    ///
    /// Args:
    ///     session_id: Session whose turns are being captured.
    ///     messages: List of dicts with ``role`` (``"user"``/``"assistant"``)
    ///         and ``content``; optional ``id`` (str) and ``timestamp_ms``
    ///         (int, Unix ms — defaults to now).
    ///
    /// Returns:
    ///     dict: ``{"recorded_count": int, "filtered_messages": int,
    ///     "cursor_ms": int}``.
    ///
    /// Raises:
    ///     ValueError: A message is missing ``role``/``content``.
    ///     TypeError: ``messages`` is not a list of dicts, or a field has the
    ///         wrong type.
    ///     StorageError: The underlying engine write failed.
    #[pyo3(signature = (session_id, messages))]
    fn memory_capture(
        &self,
        py: Python<'_>,
        session_id: &str,
        messages: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let _g = enter(&self.op_gate)?;
        // Parse while the GIL is held; the detached closure only sees owned
        // Rust values (never Python objects).
        let parsed: PyResult<Vec<RawMessage>> = messages
            .iter()
            .enumerate()
            .map(|(index, msg)| parse_raw_message(index, msg))
            .collect();
        let parsed = parsed?;
        let session_id = session_id.to_string();
        let engine = self.engine.clone();
        // GIL RELEASED: pure Rust — filtering, sanitizing, L0 writes.
        let result = py
            .detach(move || {
                let hook = AutoCaptureHook::new(engine, AutoCaptureConfig::default());
                hook.capture(&session_id, parsed)
            })
            .map_err(map_l0_error)?;
        let dict = PyDict::new(py);
        dict.set_item("recorded_count", result.recorded_count)?;
        dict.set_item("filtered_messages", result.filtered_messages)?;
        dict.set_item("cursor_ms", result.cursor_ms)?;
        Ok(dict.unbind().into())
    }

    /// Recall memories for the current turn: relevant L1 memories + persona +
    /// scene navigation (LLM-free).
    ///
    /// Returns ``None`` when there is nothing to inject — never an empty
    /// block. Without an embedding provider attached, ``hybrid`` degrades to
    /// keyword overlap and ``effective_mode`` reports the degradation (D38).
    ///
    /// GIL Policy: RELEASED — pure Rust storage reads + scoring.
    ///
    /// Args:
    ///     user_text: Raw user text of the current turn (empty still injects
    ///         persona/scene navigation).
    ///     session_key: Session whose L1 records / scenes are searched.
    ///     scope: Cross-session reach — ``"session"``, ``"agent"`` (default)
    ///         or ``"team"``.
    ///     max_results: Maximum memories injected per turn (default 5).
    ///
    /// Returns:
    ///     dict | None: ``{"prepend_context", "append_system_context",
    ///     "recalled_memories", "persona", "effective_mode"}``, or ``None``
    ///     when nothing is available to inject.
    ///
    /// Raises:
    ///     ValueError: Unknown ``scope``.
    ///     StorageError: The underlying engine read failed.
    #[pyo3(signature = (user_text, session_key, scope=None, max_results=None))]
    fn memory_recall(
        &self,
        py: Python<'_>,
        user_text: &str,
        session_key: &str,
        scope: Option<&str>,
        max_results: Option<usize>,
    ) -> PyResult<Option<Py<PyAny>>> {
        let _g = enter(&self.op_gate)?;
        let mut config = RecallConfig {
            scope: parse_recall_scope(scope)?,
            ..RecallConfig::default()
        };
        if let Some(max_results) = max_results {
            config.max_results = max_results;
        }
        let user_text = user_text.to_string();
        let session_key = session_key.to_string();
        let engine = self.engine.clone();
        // GIL RELEASED: pure Rust — L1 scoring + persona/scene reads.
        let result = py
            .detach(move || {
                let params = AutoRecallParams {
                    user_text: &user_text,
                    session_key: &session_key,
                    isolation: None,
                    config,
                };
                // No embedding hook: hybrid/embedding degrade to keyword (D38).
                perform_auto_recall(&engine, params, None)
            })
            .map_err(map_recall_error)?;
        match result {
            Some(result) => Ok(Some(recall_result_to_pydict(py, result)?)),
            None => Ok(None),
        }
    }

    /// Flush and close the embedded engine handle.
    fn close(&self, py: Python) -> PyResult<()> {
        // Durability barrier: reject new ops and wait for in-flight ones to
        // finish BEFORE the engine is closed (see OpGate docs).
        //
        // MOD-17: drain waits on its condvar OUTSIDE the GIL — an in-flight
        // op returning from its own `py.detach` must be able to re-acquire
        // the GIL to drop its OpGuard, so waiting with the GIL held would
        // deadlock the whole interpreter. Source: PyO3 0.29 parallelism
        // guide (https://pyo3.rs/v0.29.0/parallelism): always detach when
        // blocked work needs the GIL back.
        let gate = self.op_gate.clone();
        py.detach(move || gate.drain());
        let engine = self.engine.clone();
        py.detach(move || engine.close()).map_err(map_vanta_error)
    }

    /// Enter the synchronous context manager.
    ///
    /// Returns the database handle itself, enabling the Python idiom:
    /// ```python
    ///     with Client(":memory:", backend="memory") as db:
    ///     db.put("ns", "key", "value")
    /// # WAL is flushed automatically on exit
    /// ```
    fn __enter__(self_: PyRef<'_, Self>) -> PyRef<'_, Self> {
        self_
    }

    /// Exit the synchronous context manager, closing the database for durability.
    ///
    /// Calls `close()` to ensure all pending writes are persisted and the
    /// engine is shut down cleanly. If an exception occurred, it is not
    /// suppressed (returns `Ok(())` to propagate the exception).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during disk sync.
    fn __exit__(
        &self,
        py: Python,
        _exc_type: Option<&Bound<'_, PyAny>>,
        _exc_val: Option<&Bound<'_, PyAny>>,
        _exc_tb: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.close(py)
    }

    /// String representation showing the stable runtime profile.
    fn __repr__(&self) -> String {
        let caps = self.engine.capabilities();
        format!(
            "Client(profile={}, read_only={}, vector_search={}, persistence={})",
            runtime_profile_label(caps.runtime_profile),
            caps.read_only,
            caps.vector_search,
            caps.persistence
        )
    }

    /// Breadth-First-Search starting from a designated set of root IDs,
    /// up to a maximum depth, returning the discovered distinct Node IDs.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during graph traversal.
    #[pyo3(signature = (roots, max_depth=999999, direction="Forward"))]
    fn graph_bfs(
        &self,
        py: Python,
        roots: Vec<u128>,
        max_depth: usize,
        direction: &str,
    ) -> PyResult<Vec<u128>> {
        let dir = parse_direction(direction)?;
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_bfs(&roots, max_depth, dir))
            .map_err(map_vanta_error)
    }

    /// Breadth-First-Search with optional edge label and time filtering.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during graph traversal.
    ///
    /// Args:
    ///     roots: Starting node IDs for traversal.
    ///     max_depth: Maximum traversal depth (default: effectively unlimited).
    ///     direction: Traversal direction — "Forward", "Reverse", or "Both" (default: "Forward").
    ///     labels: Edge label IDs to follow. Empty list disables label filtering.
    ///     time_range: Optional inclusive (from_ms, to_ms) window for edge creation time.
    ///
    /// Returns:
    ///     `list[int]`: Visited node IDs in BFS order.
    ///
    /// Raises:
    ///     ValueError: If direction is invalid or time_range is malformed.
    ///     RuntimeError: For any engine-level failure.
    #[pyo3(signature = (roots, max_depth=999999, direction="Forward", labels=None, time_range=None))]
    fn graph_bfs_filtered(
        &self,
        py: Python,
        roots: Vec<u128>,
        max_depth: usize,
        direction: &str,
        labels: Option<Vec<u32>>,
        time_range: Option<(u64, u64)>,
    ) -> PyResult<Vec<u128>> {
        let dir = parse_direction(direction)?;
        let labels = labels.unwrap_or_default();
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_bfs_filtered(&roots, max_depth, dir, &labels, time_range))
            .map_err(map_vanta_error)
    }

    /// Depth-First-Search starting from a designated set of root IDs,
    /// up to a maximum depth, returning the discovered distinct Node IDs.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during graph traversal.
    #[pyo3(signature = (roots, max_depth=999999, direction="Forward"))]
    fn graph_dfs(
        &self,
        py: Python,
        roots: Vec<u128>,
        max_depth: usize,
        direction: &str,
    ) -> PyResult<Vec<u128>> {
        let dir = parse_direction(direction)?;
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_dfs(&roots, max_depth, dir))
            .map_err(map_vanta_error)
    }

    /// Performs a topological sort on the subgraph reachable from the given roots.
    /// Returns an error if a cycle is detected.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during topological sort.
    fn graph_topological_sort(&self, py: Python, roots: Vec<u128>) -> PyResult<Vec<u128>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_topological_sort(&roots))
            .map_err(map_vanta_error)
    }

    /// Checks if the subgraph reachable from the given roots is a Directed Acyclic Graph (DAG).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during cycle detection.
    fn graph_is_dag(&self, py: Python, roots: Vec<u128>) -> PyResult<bool> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_is_dag(&roots))
            .map_err(map_vanta_error)
    }

    /// Compute PageRank for the subgraph reachable from the given roots.
    ///
    /// Args:
    ///     roots: Starting node IDs for edge discovery.
    ///     max_iterations: Maximum iterations (default: 100).
    ///     damping: PageRank damping factor (default: 0.85).
    ///     tolerance: Convergence threshold (default: 1e-6).
    ///
    /// Returns:
    ///     A dict mapping node_id → rank.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during PageRank computation.
    #[pyo3(signature = (roots, max_iterations=100, damping=0.85, tolerance=1e-6))]
    fn graph_page_rank(
        &self,
        py: Python,
        roots: Vec<u128>,
        max_iterations: usize,
        damping: f64,
        tolerance: f64,
    ) -> PyResult<HashMap<u128, f64>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_page_rank(&roots, max_iterations, damping, tolerance))
            .map_err(map_vanta_error)
    }

    /// Compute degree centrality (in/out degree counts) for the subgraph
    /// reachable from the given roots.
    ///
    /// Args:
    ///     roots: Starting node IDs for edge discovery.
    ///
    /// Returns:
    ///     A dict mapping node_id → (in_degree, out_degree).
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during centrality computation.
    fn graph_degree_centrality(
        &self,
        py: Python,
        roots: Vec<u128>,
    ) -> PyResult<HashMap<u128, (usize, usize)>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.graph_degree_centrality(&roots))
            .map_err(map_vanta_error)
    }

    /// Compact the storage layout: reorders nodes in BFS order to improve
    /// locality and free unused pages. Returns the number of nodes compacted.
    fn compact_layout(&self, py: Python) -> PyResult<u64> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.compact_layout())
            .map_err(map_vanta_error)
    }

    /// Recover shadow-archived nodes that belonged to a summary node.
    ///
    /// Scans TombstoneStorage for nodes with a `belonged_to` edge targeting
    /// `summary_id`, re-activates them, and inserts them back into the active store.
    ///
    /// GIL Policy: RELEASED — allows Python threads to run during tombstone scan.
    ///
    /// Args:
    ///     summary_id: The summary node ID as a decimal string (u128).
    ///
    /// Returns:
    ///     A list of recovered node dictionaries.
    #[pyo3(signature = (summary_id))]
    fn recover_archived_nodes(&self, py: Python, summary_id: &str) -> PyResult<Vec<Py<PyAny>>> {
        let sid: u128 = summary_id.parse().map_err(|_| {
            map_vanta_error(vantadb::Error::InvalidInput(format!(
                "Invalid summary_id: {summary_id}"
            )))
        })?;
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let nodes = py
            .detach(move || engine.recover_archived_nodes(sid))
            .map_err(map_vanta_error)?;
        nodes.into_iter().map(|n| node_to_pydict(py, &n)).collect()
    }

    /// List all namespaces currently registered in the database.
    fn list_namespaces(&self, py: Python) -> PyResult<Vec<String>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        py.detach(move || engine.list_namespaces())
            .map_err(map_vanta_error)
    }

    /// Generate a text snippet from a payload, highlighting matched query terms.
    #[pyo3(signature = (payload, text_query, with_highlighting=false))]
    fn generate_snippet(
        &self,
        py: Python,
        payload: &str,
        text_query: &str,
        with_highlighting: bool,
    ) -> PyResult<Option<String>> {
        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let payload = payload.to_string();
        let text_query = text_query.to_string();
        py.detach(move || {
            let result = engine.generate_snippet(&payload, &text_query, with_highlighting);
            Ok(result)
        })
    }

    /// Explain how a memory search arrives at its results — returns a detailed
    /// breakdown of the search route, fusion, and per-hit explanation.
    // PyO3 keyword argument binding requires matching function parameters in Rust.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (namespace, query_vector, filters=None, text_query=None, top_k=10, distance_metric=None, query_sparse=None))]
    fn explain_memory_search(
        &self,
        py: Python,
        namespace: &str,
        query_vector: &Bound<'_, PyAny>,
        filters: Option<&Bound<'_, PyDict>>,
        text_query: Option<String>,
        top_k: usize,
        distance_metric: Option<&str>,
        query_sparse: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Py<PyAny>> {
        let metric = parse_distance_metric(distance_metric)?;

        let request = MemorySearchRequest {
            namespace: namespace.to_string(),
            query_vector: extract_vector(query_vector, py)?,
            query_sparse: py_dict_to_sparse_vector(query_sparse)?,
            filters: py_dict_to_metadata(filters)?,
            text_query,
            top_k: clamp_top_k(top_k),
            distance_metric: metric,
            explain: true,
            exclude_superseded: false,
            // SCH-03 temporal params + SCH-04 filter: not exposed on the
            // explain path (parity with `exclude_superseded`) — placeholders.
            min_confidence: None,
            as_of_ms: None,
            valid_window: None,
            include_quarantined: false,
            search_profile: None,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
        };

        let _g = enter(&self.op_gate)?;
        let engine = self.engine.clone();
        let explanation = py
            .detach(move || engine.explain_memory_search(request))
            .map_err(map_vanta_error)?;

        search_explanation_to_pydict(py, &explanation)
    }

    // -- Domain sub-clients (SDKB-03) ----------------------------------------
    //
    // Grouped views over the flat methods above (delegation only, D43).
    // A fresh client is built on each access; it holds a strong ref to this
    // handle, so drop the client when done if you also dropped the DB.

    // NOTE: Rust fn names differ from the exposed property names so the
    // generated trampolines (`__pymethod_get_<fn>__`) never collide with flat
    // methods of the same shape (e.g. node-level `get`).
    #[getter]
    #[pyo3(name = "memory")]
    fn memory_client(slf: &Bound<'_, Self>) -> MemoryClient {
        MemoryClient {
            db: slf.clone().unbind(),
        }
    }

    /// Grouped graph operations (``db.graph.*``) — node/edge CRUD + traversals.
    #[getter]
    #[pyo3(name = "graph")]
    fn graph_client(slf: &Bound<'_, Self>) -> GraphClient {
        GraphClient {
            db: slf.clone().unbind(),
        }
    }

    /// Catch-all system operations (``db.system.*``): lifecycle, metrics,
    /// IQL, index maintenance, import/export.
    #[getter]
    #[pyo3(name = "system")]
    fn system_client(slf: &Bound<'_, Self>) -> SystemClient {
        SystemClient {
            db: slf.clone().unbind(),
        }
    }

    /// Wiki summary-archive recovery (``db.wiki.*``).
    #[getter]
    #[pyo3(name = "wiki")]
    fn wiki_client(slf: &Bound<'_, Self>) -> WikiClient {
        WikiClient {
            db: slf.clone().unbind(),
        }
    }
}

impl Client {
    /// Read a field from a batch search request element — either a ``dict``
    /// (mapping keys) or a ``SearchRequest`` dataclass (attribute access).
    fn request_field<'py>(
        obj: &Bound<'py, PyAny>,
        key: &str,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        if let Ok(dict) = obj.cast::<PyDict>() {
            match dict.get_item(key)? {
                Some(value) if value.is_none() => Ok(None),
                Some(value) => Ok(Some(value)),
                None => Ok(None),
            }
        } else if let Ok(value) = obj.getattr(key) {
            if value.is_none() {
                Ok(None)
            } else {
                Ok(Some(value))
            }
        } else {
            Ok(None)
        }
    }

    /// Convert a Python batch-search request element (dict or `SearchRequest`
    /// dataclass) into a [`MemorySearchRequest`]. Field access needs the
    /// GIL, so this runs before `py.detach` (PERF-24 pattern).
    fn parse_search_request(
        &self,
        obj: &Bound<'_, PyAny>,
        py: Python<'_>,
        default_top_k: usize,
    ) -> PyResult<(MemorySearchRequest, Option<IndexType>)> {
        let namespace: String = Self::request_field(obj, "namespace")?
            .ok_or_else(|| {
                PyValueError::new_err("search request missing required field 'namespace'")
            })?
            .extract()?;

        let query_vector = match Self::request_field(obj, "query_vector")? {
            Some(v) => extract_vector(&v, py)?,
            None => Vec::new(),
        };

        let filters = match Self::request_field(obj, "filters")? {
            Some(f) => py_dict_to_metadata(f.cast::<PyDict>().ok())?,
            None => Default::default(),
        };

        let query_sparse = match Self::request_field(obj, "query_sparse")? {
            Some(v) => {
                let dict = v.cast::<PyDict>().map_err(|_| {
                    PyTypeError::new_err(
                        "search request 'query_sparse' must be a dict of dimension→weight",
                    )
                })?;
                py_dict_to_sparse_vector(Some(dict))?
            }
            None => None,
        };

        let text_query: Option<String> = match Self::request_field(obj, "text_query")? {
            Some(v) => Some(v.extract()?),
            None => None,
        };

        let top_k: usize = match Self::request_field(obj, "top_k")? {
            Some(v) => clamp_top_k(v.extract::<usize>()?),
            None => clamp_top_k(default_top_k),
        };

        let distance_metric = match Self::request_field(obj, "distance_metric")? {
            Some(v) => Some(v.extract::<String>()?),
            None => None,
        };
        let distance_metric = parse_distance_metric(distance_metric.as_deref())?;

        let explain: bool = match Self::request_field(obj, "explain")? {
            Some(v) => v.extract()?,
            None => false,
        };

        let method = match Self::request_field(obj, "method")? {
            Some(v) => {
                let s: String = v.extract()?;
                parse_search_method(Some(s.as_str()))?
            }
            None => None,
        };

        // FIND-578: the batch path exposes the full `MemorySearchRequest`
        // parity surface — the same corpus must not return different rows
        // depending on the entry point. `search_profile` exists here even
        // though the `search()` kwargs do not carry it yet (batch requests
        // bind to the core wire shape, not to the `search()` signature).
        let exclude_superseded: bool = match Self::request_field(obj, "exclude_superseded")? {
            Some(v) => v.extract()?,
            None => false,
        };

        let min_confidence: Option<f32> = match Self::request_field(obj, "min_confidence")? {
            Some(v) => Some(v.extract()?),
            None => None,
        };

        let as_of_ms: Option<u64> = match Self::request_field(obj, "as_of_ms")? {
            Some(v) => Some(v.extract()?),
            None => None,
        };

        let valid_window = match Self::request_field(obj, "valid_window")? {
            Some(v) => {
                let dict = v.cast::<PyDict>().map_err(|_| {
                    PyTypeError::new_err(
                        "search request 'valid_window' must be a dict {from_ms, to_ms}",
                    )
                })?;
                py_valid_window(Some(dict))?
            }
            None => None,
        };

        let include_quarantined: bool = match Self::request_field(obj, "include_quarantined")? {
            Some(v) => v.extract()?,
            None => false,
        };

        let search_profile = match Self::request_field(obj, "search_profile")? {
            Some(v) => Some(py_search_profile(&v)?),
            None => None,
        };

        // WIRE-08: same `group_by` dict contract as `Client.search`.
        let group_by = match Self::request_field(obj, "group_by")? {
            Some(v) => {
                let dict = v.cast::<PyDict>().map_err(|_| {
                    PyTypeError::new_err(
                        "search request 'group_by' must be a dict {field, group_size}",
                    )
                })?;
                py_group_by(Some(dict))?
            }
            None => None,
        };

        Ok((
            MemorySearchRequest {
                namespace,
                query_vector,
                query_sparse,
                filters,
                text_query,
                top_k,
                distance_metric,
                explain,
                exclude_superseded,
                // SCH-04 confidence floor + SCH-07 temporal/quarantine params —
                // validated at the core boundary (same wire names as `search`).
                min_confidence,
                as_of_ms,
                valid_window,
                include_quarantined,
                search_profile,
                range: None,
                group_by,
                mmr: None,
                cursor: None,
            },
            method,
        ))
    }
}

/// Parse a per-search index backend override from a Python string.
///
/// `None` selects the engine's configured routing. Unknown values raise
/// `ValueError` instead of silently falling back (D5b — same contract as
/// `parse_backend_kind`).
fn parse_search_method(value: Option<&str>) -> PyResult<Option<IndexType>> {
    match value {
        None => Ok(None),
        Some("ivf") => Ok(Some(IndexType::Ivf)),
        Some("scann") => Ok(Some(IndexType::Scann)),
        Some("hnsw") => Ok(Some(IndexType::Hnsw)),
        Some("flat") => Ok(Some(IndexType::Flat)),
        Some(other) => Err(PyValueError::new_err(format!(
            "Unknown search method \"{other}\" — known values: ivf, scann, hnsw, flat"
        ))),
    }
}

/// SCH-07: parse the Python `valid_window` dict (`{"from_ms": int, "to_ms": int}`)
/// into the core [`ValidWindow`] — same wire names as the SDK/JSON shape
/// (ADR-046 §D3). Shape/type errors raise `ValueError`; the semantic boundary
/// (`from_ms < to_ms`) is validated by the core boundary.
fn py_valid_window(value: Option<&Bound<'_, PyDict>>) -> PyResult<Option<ValidWindow>> {
    let Some(dict) = value else { return Ok(None) };
    let from_ms = dict
        .get_item("from_ms")?
        .ok_or_else(|| PyValueError::new_err("valid_window requires 'from_ms'"))?
        .extract::<u64>()
        .map_err(|_| {
            PyValueError::new_err("valid_window.from_ms must be a non-negative integer")
        })?;
    let to_ms = dict
        .get_item("to_ms")?
        .ok_or_else(|| PyValueError::new_err("valid_window requires 'to_ms'"))?
        .extract::<u64>()
        .map_err(|_| PyValueError::new_err("valid_window.to_ms must be a non-negative integer"))?;
    Ok(Some(ValidWindow { from_ms, to_ms }))
}

/// WIRE-08: parse the Python `group_by` dict (`{"field": str, "group_size"?: int}`)
/// into the core [`GroupByConfig`] — same wire names as the SDK/JSON shape.
/// A non-dict value raises PyO3 `TypeError` at the call site, as does a
/// non-string key; malformed values raise `ValueError`; the semantic boundary
/// (non-empty `field`, `group_size >= 1`) is validated by the core boundary
/// (`SEARCH_OPTIONS_INVALID`), same contract as `valid_window`.
fn py_group_by(value: Option<&Bound<'_, PyDict>>) -> PyResult<Option<GroupByConfig>> {
    let Some(dict) = value else { return Ok(None) };

    const KNOWN_KEYS: [&str; 2] = ["field", "group_size"];
    for (key, _) in dict.iter() {
        let key: String = key.extract()?;
        if !KNOWN_KEYS.contains(&key.as_str()) {
            return Err(PyValueError::new_err(format!(
                "Unknown group_by key \"{key}\" — known values: {}",
                KNOWN_KEYS.join(", ")
            )));
        }
    }

    let field = dict
        .get_item("field")?
        .ok_or_else(|| PyValueError::new_err("group_by requires 'field'"))?
        .extract::<String>()
        .map_err(|_| PyValueError::new_err("group_by.field must be a string"))?;
    let group_size = match dict.get_item("group_size")? {
        Some(v) if !v.is_none() => v.extract::<usize>().map_err(|_| {
            PyValueError::new_err("group_by.group_size must be a non-negative integer")
        })?,
        _ => 1,
    };

    Ok(Some(GroupByConfig { field, group_size }))
}

/// FIND-578: parse a `search_profile` dict into the core
/// [`SearchProfileConfig`] — the per-request search profile (MEM-01). Shape:
/// `{"mode": "keyword"|"vector"|"hybrid", "rrf_k"?: int, "candidate_k"?: int,
/// "dense_weight"?: float, "lexical_weight"?: float, "sparse_weight"?: float}`.
/// Omitted fields stay `None` and delegate to the core defaults (`RRF_K`,
/// `hybrid_candidate_budget`, weight 1.0); unknown keys are rejected — never
/// silently ignored (same contract as `parse_search_method`/`valid_window`).
fn py_search_profile(value: &Bound<'_, PyAny>) -> PyResult<SearchProfileConfig> {
    let dict = value.cast::<PyDict>().map_err(|_| {
        PyTypeError::new_err(
            "search request 'search_profile' must be a dict, e.g. {\"mode\": \"hybrid\"}",
        )
    })?;

    const KNOWN_KEYS: [&str; 6] = [
        "mode",
        "rrf_k",
        "candidate_k",
        "dense_weight",
        "lexical_weight",
        "sparse_weight",
    ];
    for (key, _) in dict.iter() {
        let key: String = key.extract()?;
        if !KNOWN_KEYS.contains(&key.as_str()) {
            return Err(PyValueError::new_err(format!(
                "Unknown search_profile key \"{key}\" — known values: {}",
                KNOWN_KEYS.join(", ")
            )));
        }
    }

    let mode = match dict.get_item("mode")? {
        Some(v) if !v.is_none() => match v.extract::<String>()?.as_str() {
            "keyword" => SearchProfileMode::Keyword,
            "vector" => SearchProfileMode::Vector,
            "hybrid" => SearchProfileMode::Hybrid,
            other => {
                return Err(PyValueError::new_err(format!(
                "Unknown search_profile mode \"{other}\" — known values: keyword, vector, hybrid"
            )))
            }
        },
        _ => SearchProfileMode::default(),
    };

    let opt_usize = |key: &str| -> PyResult<Option<usize>> {
        match dict.get_item(key)? {
            Some(v) if !v.is_none() => Ok(Some(v.extract::<usize>().map_err(|_| {
                PyTypeError::new_err(format!(
                    "search_profile.{key} must be a non-negative integer"
                ))
            })?)),
            _ => Ok(None),
        }
    };
    let opt_f32 = |key: &str| -> PyResult<Option<f32>> {
        match dict.get_item(key)? {
            Some(v) if !v.is_none() => Ok(Some(v.extract::<f32>().map_err(|_| {
                PyTypeError::new_err(format!("search_profile.{key} must be a float"))
            })?)),
            _ => Ok(None),
        }
    };

    Ok(SearchProfileConfig {
        mode,
        rrf_k: opt_usize("rrf_k")?,
        candidate_k: opt_usize("candidate_k")?,
        dense_weight: opt_f32("dense_weight")?,
        lexical_weight: opt_f32("lexical_weight")?,
        sparse_weight: opt_f32("sparse_weight")?,
    })
}

/// Connect to a VantaDB database.
///
/// Args:
///     path: Filesystem path, empty string, or ":memory:" for in-memory.
///     memory_limit: Optional memory budget in bytes.
///         Sets an upper bound on heap usage; when exceeded, VantaDB triggers a
///         controlled flush and architection of cold data to stay within budget.
///     read_only: If True, opens the DB in read-only mode (default False).
///         Safe for multi-process access when another process holds the write lock.
///     backend: Storage backend — ``"memory"``, ``"rocksdb"``, or None
///         (None selects the default persistent backend, fjall).
#[pyfunction]
#[pyo3(signature = (path, memory_limit=None, read_only=false, backend=None))]
fn connect(
    py: Python<'_>,
    path: &str,
    memory_limit: Option<u64>,
    read_only: bool,
    backend: Option<&str>,
) -> PyResult<Client> {
    let storage_path = if path.is_empty() || path == ":memory:" {
        ":memory:".to_string()
    } else {
        path.to_string()
    };
    open_vantadb(py, storage_path, memory_limit, read_only, backend)
}

/// Compute the deterministic 128-bit graph/storage node ID for a `(namespace, key)` pair.
///
/// Use this ID when linking SDK memory records (`db.put(key, ..., namespace=ns)`)
/// with graph edges (`db.add_edge(src_id, dst_id, ...)`).
#[pyfunction]
#[pyo3(signature = (namespace, key))]
fn memory_node_id(namespace: &str, key: &str) -> u128 {
    vantadb::sdk::memory_node_id(namespace, key)
}

/// The Python module for VantaDB.
/// Usage: `import vantadb_py`
#[pymodule]
fn vantadb_py(_py: Python, m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_class::<Client>()?;
    m.add_class::<Vector>()?;
    m.add_class::<VectorIter>()?;
    m.add_class::<VantaPySearchHit>()?;
    m.add_class::<VantaPyMemoryRecord>()?;
    m.add_class::<VantaPyListResult>()?;
    m.add_function(wrap_pyfunction!(connect, m)?)?;
    m.add_function(wrap_pyfunction!(memory_node_id, m)?)?;
    // Typed exception hierarchy (MOD-20).
    m.add("Error", _py.get_type::<Error>())?;
    m.add("NotFoundError", _py.get_type::<NotFoundError>())?;
    m.add("ValidationError", _py.get_type::<ValidationError>())?;
    m.add("CorruptError", _py.get_type::<CorruptError>())?;
    m.add("StorageError", _py.get_type::<StorageError>())?;
    m.add("ConflictError", _py.get_type::<ConflictError>())?;
    m.add("UnsupportedError", _py.get_type::<UnsupportedError>())?;
    m.add("ResourceLimitError", _py.get_type::<ResourceLimitError>())?;
    m.add("BusyError", _py.get_type::<BusyError>())?;
    m.add("NoVectorError", _py.get_type::<NoVectorError>())?;
    m.add("TimeoutError", _py.get_type::<TimeoutError>())?;
    m.add("__version__", metadata::reported_version().into_owned())?;
    Ok(())
}
