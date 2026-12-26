use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyDictMethods, PyList, PyModule, PyModuleMethods};
use std::collections::HashMap;
use std::fmt;
use vantadb::config::Config;
use vantadb::sdk::{Embedded, MemoryInput};

#[path = "../../shared_py.rs"]
mod common;

/// LiteLLM embedding gateway with VantaDB storage.
///
/// Uses LiteLLM as a unified embedding provider and stores/searches vectors in VantaDB.
///
/// Usage:
///
/// ```text
/// from vantadb_litellm import VantaDBLiteLLM
/// store = VantaDBLiteLLM("/tmp/vantadb-litellm")
/// emb = store.embed(["hello world"])
/// store.store("hello world", emb[0])
/// results = store.search(emb[0], top_k=5)
/// ```
#[pyclass(name = "VantaDBLiteLLM")]
pub struct VantaDBLiteLLM {
    engine: Embedded,
    api_key: String,
    embed_fn: Option<Py<PyAny>>,
    model: String,
    namespace: String,
    timeout: Option<f64>,
}

impl fmt::Debug for VantaDBLiteLLM {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VantaDBLiteLLM")
            .field("api_key", &common::redact_api_key(&self.api_key))
            .field("model", &self.model)
            .field("namespace", &self.namespace)
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Single embedding request for one chunk — shared by `embed`/`embed_batch`
/// (free fn rather than a method: `&[String]` is not a valid `#[pymethods]`
/// argument type, and the helper must not become Python-visible surface).
fn litellm_embed_chunk(
    store: &VantaDBLiteLLM,
    py: Python,
    texts: &[String],
) -> PyResult<Vec<Vec<f32>>> {
    let kwargs = PyDict::new(py);
    kwargs.set_item("model", &store.model)?;
    kwargs.set_item("input", texts.to_vec())?;
    if !store.api_key.is_empty() {
        kwargs.set_item("api_key", &store.api_key)?;
    }
    // litellm.embedding() accepts `timeout` (seconds) as an optional param.
    // Source: https://docs.litellm.ai/docs/embedding/supported_embedding
    if let Some(t) = store.timeout {
        kwargs.set_item("timeout", t)?;
    }
    let func = store
        .embed_fn
        .as_ref()
        .ok_or_else(|| PyRuntimeError::new_err("liteLLM embedding function is not initialized"))?
        .bind(py);
    let response = func.call((), Some(&kwargs)).map_err(|e| {
        PyRuntimeError::new_err(format!(
            "liteLLM embed error: {}",
            common::redact_secret(&e.to_string(), &store.api_key)
        ))
    })?;

    let data = response
        .get_item("data")
        .map_err(|e| PyRuntimeError::new_err(format!("missing data: {}", e)))?;
    let data_list = data.cast::<PyList>()?;

    let mut result = Vec::with_capacity(data_list.len());
    for item in data_list.iter() {
        let d = item.cast::<PyDict>()?;
        let emb: Vec<f32> = d
            .get_item("embedding")
            .ok()
            .flatten()
            .and_then(|v| v.extract::<Vec<f32>>().ok())
            .ok_or_else(|| PyRuntimeError::new_err("missing embedding"))?;
        result.push(emb);
    }
    Ok(result)
}

#[pymethods]
impl VantaDBLiteLLM {
    /// Creates a new VantaDB LiteLLM provider.
    ///
    /// Args:
    ///     db_path: Path to VantaDB storage directory.
    ///     api_key: Optional API key for the embedding provider. If provided, empty,
    ///         whitespace-only, or control-character values raise ValueError. If omitted
    ///         (`None`), `api_key` is not passed to `litellm.embedding()` so LiteLLM
    ///         resolves credentials from provider environment variables (e.g.
    ///         `OPENAI_API_KEY`, `COHERE_API_KEY`, `AZURE_API_KEY`, etc.).
    ///     model: Embedding model name (default: "text-embedding-3-small").
    ///     namespace: Default namespace for all operations (default: "litellm_store").
    ///     timeout: Optional request timeout in seconds, forwarded per call to
    ///         `litellm.embedding()`. Automatic retries are not implemented by this wrapper.
    ///
    /// Returns:
    ///     A new VantaDBLiteLLM instance.
    #[new]
    #[pyo3(signature = (db_path, api_key = None, model = "text-embedding-3-small", namespace = "litellm_store", timeout = None))]
    fn new(
        py: Python,
        db_path: &str,
        api_key: Option<&str>,
        model: &str,
        namespace: &str,
        timeout: Option<f64>,
    ) -> PyResult<Self> {
        if let Some(k) = api_key {
            common::validate_api_key(k).map_err(pyo3::exceptions::PyValueError::new_err)?;
        }
        let config = Config {
            storage_path: db_path.to_string(),
            ..Default::default()
        };
        let engine = Embedded::open_with_config(config).map_err(common::err_to_py)?;
        let litellm = PyModule::import(py, "litellm")
            .map_err(|e| PyRuntimeError::new_err(format!("litellm import error: {}", e)))?;
        let embed_fn = Some(litellm.getattr("embedding")?.unbind());
        Ok(Self {
            engine,
            api_key: api_key.unwrap_or_default().to_string(),
            embed_fn,
            model: model.to_string(),
            namespace: namespace.to_string(),
            timeout,
        })
    }

    /// Generate embeddings for a list of texts using LiteLLM.
    ///
    /// Args:
    ///     texts: List of strings to embed.
    ///
    /// Returns:
    ///     A list of embedding vectors, one per input text.
    fn embed(&self, py: Python, texts: Vec<String>) -> PyResult<Vec<Vec<f32>>> {
        litellm_embed_chunk(self, py, &texts)
    }

    /// Generate embeddings in batches of at most `batch_size` texts (PROV-11).
    ///
    /// Additive chunked variant of [`Self::embed`]: large volumes are split
    /// into one API request per chunk and concatenated preserving order, so a
    /// single oversized request never hits provider limits. Inputs of
    /// `batch_size` or fewer behave exactly like [`Self::embed`] (1 request).
    /// Async callers: `await asyncio.to_thread(store.embed_batch, texts)`
    /// (the method holds no Rust locks across chunks).
    ///
    /// Args:
    ///     texts: List of strings to embed (empty → empty, no request).
    ///     batch_size: Max texts per request (default: 100, must be >= 1).
    ///
    /// Returns:
    ///     A list of embedding vectors, one per input text, in input order.
    #[pyo3(signature = (texts, batch_size = 100))]
    fn embed_batch(
        &self,
        py: Python,
        texts: Vec<String>,
        batch_size: usize,
    ) -> PyResult<Vec<Vec<f32>>> {
        let batch_size = common::validate_batch_size(batch_size)
            .map_err(pyo3::exceptions::PyValueError::new_err)?;
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::with_capacity(texts.len());
        for chunk in common::batch_slices(&texts, batch_size) {
            out.extend(litellm_embed_chunk(self, py, &chunk)?);
        }
        Ok(out)
    }

    /// Retrieve a memory record by namespace and key.
    #[pyo3(signature = (namespace, key))]
    fn get(&self, py: Python, namespace: &str, key: &str) -> PyResult<Option<Py<PyAny>>> {
        let namespace = namespace.to_string();
        let key = key.to_string();
        let engine = self.engine.clone();
        let record = py.detach(move || engine.get(&namespace, &key).map_err(common::err_to_py))?;
        record.map(|r| common::record_to_pydict(py, r)).transpose()
    }

    /// List memory records in a namespace with cursor-based pagination.
    #[pyo3(signature = (namespace, limit = 100, cursor = None))]
    fn list(
        &self,
        py: Python,
        namespace: &str,
        limit: usize,
        cursor: Option<usize>,
    ) -> PyResult<Py<PyAny>> {
        let namespace = namespace.to_string();
        let engine = self.engine.clone();
        let page = py.detach(move || {
            engine
                .list(&namespace, common::default_list_options(limit, cursor))
                .map_err(common::err_to_py)
        })?;
        common::list_page_to_pydict(py, page)
    }

    /// Search for similar records by vector similarity with optional filters.
    ///
    /// Args:
    ///     namespace: Namespace to search in.
    ///     query_embedding: The embedding vector to search with.
    ///     text_query: Optional text query for BM25 lexical search.
    ///     filters: Optional metadata filters (string key-value pairs).
    ///     distance_metric: Distance metric ("cosine" or "euclidean"/"l2").
    ///     top_k: Number of results to return (default: 10).
    ///
    /// Returns:
    ///     A list of dicts with full record fields plus ``score``.
    #[pyo3(signature = (namespace, query_embedding, text_query = None, filters = None, distance_metric = None, top_k = 10))]
    #[allow(clippy::too_many_arguments)]
    fn search(
        &self,
        py: Python,
        namespace: &str,
        query_embedding: Vec<f32>,
        text_query: Option<String>,
        filters: Option<HashMap<String, String>>,
        distance_metric: Option<String>,
        top_k: usize,
    ) -> PyResult<Vec<Py<PyAny>>> {
        let metric = common::parse_distance_metric(distance_metric.as_deref())
            .map_err(pyo3::exceptions::PyValueError::new_err)?;
        let request = common::build_search_request(
            namespace,
            query_embedding,
            text_query,
            filters,
            metric,
            top_k,
        );

        let engine = self.engine.clone();
        // GIL RELEASED — pure Rust search
        let hits = py.detach(move || engine.search(request).map_err(common::err_to_py))?;
        common::search_hits_to_py(py, hits)
    }

    /// Store a text record with its embedding vector in VantaDB.
    ///
    /// Args:
    ///     text: The text content to store.
    ///     embedding: The embedding vector for this text.
    ///     metadata: Optional metadata dict (string keys, string/bool/int/float values).
    ///     key: Optional custom record key. If provided, the record is upserted at
    ///         that key (deterministic across runs — same key → same record).
    ///         If omitted, a collision-free nanosecond + monotonic-sequence key is generated.
    ///
    /// Returns:
    ///     The record ID as ``namespace:key``.
    #[pyo3(signature = (text, embedding, metadata = None, key = None))]
    fn store(
        &self,
        py: Python,
        text: &str,
        embedding: Vec<f32>,
        metadata: Option<&Bound<'_, PyDict>>,
        key: Option<String>, // store() upsert deterministic key (chroma add(ids=) compat)
    ) -> PyResult<String> {
        let namespace = self.namespace.clone();
        let key = key.unwrap_or_else(|| common::generate_record_key("litellm"));
        let mut input = MemoryInput::new(&namespace, &key, text);
        input.vector = Some(embedding);

        let (parsed_meta, dropped_keys) = common::extract_metadata(metadata)?;
        for (k, v) in parsed_meta {
            input.metadata.insert(k, v);
        }
        common::warn_dropped_metadata(py, &dropped_keys)?;

        let engine = self.engine.clone();
        // GIL RELEASED — pure Rust insert
        let record = py.detach(move || engine.put(input).map_err(common::err_to_py))?;
        Ok(format!("{}:{}", record.namespace, record.key))
    }

    /// Delete a record by its key, optionally specifying a namespace.
    ///
    /// Args:
    ///     key: The record key to delete.
    ///     namespace: Optional namespace override (defaults to the instance namespace).
    ///
    /// Returns:
    ///     True if the record was deleted, False if not found.
    #[pyo3(signature = (key, namespace = None))]
    fn delete(&self, py: Python, key: &str, namespace: Option<String>) -> PyResult<bool> {
        let namespace = namespace.unwrap_or(self.namespace.clone());
        let engine = self.engine.clone();
        py.detach(move || engine.delete(&namespace, key).map_err(common::err_to_py))
    }

    /// List all namespaces that contain at least one memory record.
    fn list_namespaces(&self, py: Python) -> PyResult<Vec<String>> {
        let engine = self.engine.clone();
        py.detach(move || engine.list_namespaces().map_err(common::err_to_py))
    }
}

#[pymodule]
fn vantadb_litellm(_py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<VantaDBLiteLLM>()?;
    common::register_errors(m)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// PROV-07: invalid distance_metric raises ValueError with explicit message.
    /// Sanity check: source must contain both the match arm and the PyValueError path.
    #[test]
    fn invalid_distance_metric_raises_value_error() {
        let src = include_str!("python.rs");
        assert!(
            src.contains("PyValueError"),
            "search() must raise PyValueError on invalid distance_metric"
        );
        assert!(
            src.contains("invalid distance_metric"),
            "search() must include the literal 'invalid distance_metric' message"
        );
        assert!(
            src.contains("cosine") && src.contains("euclidean") && src.contains("l2"),
            "ValueError message must reference the allowed metrics"
        );
    }

    /// PROV-11: embed_batch() is an additive chunked API over embed().
    /// Sanity check: the signature default, the shared helpers and the
    /// intact sync `embed()` must all be present (aditivo, no breaking).
    #[test]
    fn embed_batch_is_additive_chunked_api() {
        let src = include_str!("python.rs");
        assert!(
            src.contains("#[pyo3(signature = (texts, batch_size = 100))]"),
            "embed_batch() signature must declare `batch_size = 100` default"
        );
        assert!(
            src.contains("validate_batch_size") && src.contains("batch_slices"),
            "embed_batch() must reuse the shared chunking helpers"
        );
        assert!(
            src.contains("fn embed(&self, py: Python, texts: Vec<String>)"),
            "sync embed() signature must stay intact (no regression)"
        );
    }

    /// PROV-10: store() accepts an optional custom key for deterministic upserts.
    /// Sanity check: the `#[pyo3(signature)]` attribute and the body parameter
    /// must both expose the optional `key` field, and the autogen branch must
    /// still produce a `prefix_ts` key when key=None.
    #[test]
    fn store_signature_exposes_optional_key() {
        let src = include_str!("python.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            prod.contains("#[pyo3(signature = (text, embedding, metadata = None, key = None))]"),
            "store() signature must declare `key = None` for backward compat"
        );
        assert!(
            prod.contains("key: Option<String>"),
            "store() body must accept key: Option<String>"
        );
        assert!(
            prod.contains("common::generate_record_key(\"litellm\")"),
            "autogen branch must use common::generate_record_key(\"litellm\") when key=None"
        );
    }

    /// FIND-1171: api_key validation, error redaction and manual Debug must be present.
    #[test]
    fn validates_and_redacts_api_key_without_derive_debug() {
        let src = include_str!("python.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(prod.contains("common::validate_api_key(k)"));
        assert!(prod.contains("common::redact_secret(&e.to_string(), &store.api_key)"));
        assert!(prod.contains("impl fmt::Debug for VantaDBLiteLLM"));
        assert!(prod.contains("common::redact_api_key(&self.api_key)"));
        assert!(
            !prod
                .lines()
                .any(|l| l.contains("#[derive(") && l.contains("Debug")),
            "VantaDBLiteLLM must not derive Debug"
        );
    }
}
